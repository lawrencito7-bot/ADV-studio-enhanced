//! Control remoto desde el celular: una página que sirve la propia app en la red local, con PIN.
//! El servidor corre en sus hilos, pero las órdenes se ejecutan en el hilo de la interfaz (el motor no admite otra cosa):
//! entran en una cola y `Estudio` las atiende en cada latido. El PIN viaja sin cifrar por esa red: no es para internet.

use crate::ffi::{Api, Escala, VideoData};
use crate::idioma::t;
use crate::tf;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::ffi::c_void;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response, Server};

pub const PUERTO: u16 = 8765;
const PAGINA: &str = include_str!("../assets/remoto.html");
/// Intentos de PIN fallidos que se permiten por dirección y por minuto.
const FALLOS: usize = 8;
const MINUTO: Duration = Duration::from_secs(60);
const TOPE: u64 = 4096;
const HILOS: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub enum Orden {
    Estado,
    /// El celular está mirando la transmisión: que sigan llegando cuadros.
    Mirar,
    Escena {
        i: Option<usize>,
        efecto: String,
    },
    Volumen {
        id: u32,
        valor: f32,
    },
    Mudo {
        id: u32,
        si: bool,
    },
    Verso {
        acto: String,
        cita: String,
    },
    Sugerencia {
        i: usize,
        acto: String,
    },
    Clip,
    Marca(String),
}

fn orden(ruta: &str, v: &Value) -> Option<Orden> {
    let c = |k: &str| v[k].as_str().unwrap_or_default().chars().take(80).collect::<String>();
    let n = |k: &str| v[k].as_u64().and_then(|n| u32::try_from(n).ok());
    Some(match ruta {
        "/api/scene" => Orden::Escena { i: n("i").map(|i| i as usize), efecto: c("mode") },
        "/api/volume" => Orden::Volumen { id: n("id")?, valor: v["value"].as_f64()?.clamp(0., 100.) as f32 / 100. },
        "/api/mute" => Orden::Mudo { id: n("id")?, si: v["on"].as_bool()? },
        "/api/verse" => Orden::Verso { acto: c("act"), cita: c("ref") },
        "/api/suggest" => Orden::Sugerencia { i: n("i").unwrap_or(u32::MAX) as usize, acto: c("act") },
        "/api/clip" => Orden::Clip,
        "/api/mark" => Orden::Marca(c("name")),
        _ => return None,
    })
}

/// Una orden esperando respuesta.
pub struct Pedido {
    pub orden: Orden,
    responder: SyncSender<Result<Value, String>>,
}

impl Pedido {
    pub fn responder(self, r: Result<Value, String>) {
        let _ = self.responder.send(r);
    }
}

// -- la imagen de lo que sale al aire ----------------------------------------------------------

struct Cuadro {
    bgra: Vec<u8>,
    ancho: u16,
    alto: u16,
    fila: usize,
    jpeg: Option<Vec<u8>>,
}

type Ultimo = Mutex<Option<Cuadro>>;

fn abierto<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// El último cuadro como JPEG, comprimido en el hilo del servidor y una sola vez.
fn jpeg(u: &Ultimo) -> Option<Vec<u8>> {
    let mut u = abierto(u);
    let c = u.as_mut()?;
    if c.jpeg.is_none() {
        let justo: Vec<u8> = c.bgra.chunks_exact(c.fila).flat_map(|f| &f[..usize::from(c.ancho) * 4]).copied().collect();
        let mut v = Vec::new();
        jpeg_encoder::Encoder::new(&mut v, 60).encode(&justo, c.ancho, c.alto, jpeg_encoder::ColorType::Bgra).ok()?;
        c.jpeg = Some(v);
    }
    c.jpeg.clone()
}

/// Pide a libobs cuadros ya reducidos. Solo existe mientras alguien mira.
struct Camara {
    api: &'static Api,
    datos: Box<(Arc<Ultimo>, u16, u16)>,
    pedido: Instant,
}

unsafe extern "C" fn cuadro(param: *mut c_void, v: *mut VideoData) {
    // SAFETY: `Camara` quita este aviso antes de soltar los datos; BGRA trae un solo plano de `alto` filas.
    unsafe {
        let (Some(d), Some(v)) = (param.cast::<(Arc<Ultimo>, u16, u16)>().as_ref(), v.as_ref()) else { return };
        let fila = v.linesize[0] as usize;
        if v.data[0].is_null() || fila < usize::from(d.1) * 4 {
            return;
        }
        let bgra = std::slice::from_raw_parts(v.data[0], fila * usize::from(d.2)).to_vec();
        *abierto(&d.0) = Some(Cuadro { bgra, ancho: d.1, alto: d.2, fila, jpeg: None });
    }
}

impl Camara {
    fn nueva(api: &'static Api, ultimo: Arc<Ultimo>, lienzo: (u32, u32), fps: u32) -> Self {
        let (w, h) = (480, (480 * lienzo.1 / lienzo.0.max(1) / 2 * 2).max(2));
        let c = Self { api, datos: Box::new((ultimo, w as u16, h as u16)), pedido: Instant::now() };
        // 7 = BGRA. Unos 3 cuadros por segundo bastan.
        let e = Escala { format: 7, width: w, height: h, range: 0, colorspace: 0 };
        unsafe { (api.obs_add_raw_video_callback2)(&e, (fps / 3).max(1), cuadro, c.param()) };
        c
    }

    fn param(&self) -> *mut c_void {
        (&raw const *self.datos).cast_mut().cast()
    }
}

impl Drop for Camara {
    fn drop(&mut self) {
        unsafe { (self.api.obs_remove_raw_video_callback)(cuadro, self.param()) };
        *abierto(&self.datos.0) = None;
    }
}

// -- el servidor ------------------------------------------------------------------------------

pub struct Remoto {
    servidor: Arc<Server>,
    pub puerto: u16,
    pub pin: String,
    rx: Receiver<Pedido>,
    ultimo: Arc<Ultimo>,
    camara: Option<Camara>,
}

struct Puerta {
    pin: String,
    fallos: Mutex<HashMap<IpAddr, Vec<Instant>>>,
}

/// Compara sin que el tiempo diga cuántos caracteres coinciden.
fn igual(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |n, (x, y)| n | (x ^ y)) == 0
}

impl Puerta {
    /// `Ok` o el código y el mensaje de error.
    fn abrir(&self, ip: IpAddr, pin: &str) -> Result<(), (u16, &'static str)> {
        let mut f = abierto(&self.fallos);
        let v = f.entry(ip).or_default();
        v.retain(|t| t.elapsed() < MINUTO);
        if v.len() >= FALLOS {
            return Err((429, t("Demasiados intentos. Espera un minuto.")));
        }
        if igual(pin, &self.pin) {
            return Ok(());
        }
        v.push(Instant::now());
        Err((401, t("PIN incorrecto")))
    }
}

impl Remoto {
    pub fn nuevo(puerto: u16, pin: &str) -> Result<Self, String> {
        let pin = pin.trim().to_string();
        if pin.chars().count() < 4 {
            return Err(t("El PIN debe tener al menos 4 caracteres").into());
        }
        let servidor = Server::http((Ipv4Addr::UNSPECIFIED, puerto))
            .map_err(|e| tf!("No se pudo abrir el puerto {}. Prueba con otro ({})", puerto, e))?;
        let puerto = servidor.server_addr().to_ip().map_or(puerto, |a| a.port());
        let (servidor, (tx, rx)) = (Arc::new(servidor), channel());
        let (ultimo, puerta) = (Arc::<Ultimo>::default(), Arc::new(Puerta { pin: pin.clone(), fallos: Mutex::default() }));
        for _ in 0..HILOS {
            let (s, tx, u, p) = (servidor.clone(), tx.clone(), ultimo.clone(), puerta.clone());
            std::thread::spawn(move || {
                while let Ok(r) = s.recv() {
                    atender(r, &p, &tx, &u);
                }
            });
        }
        Ok(Self { servidor, puerto, pin, rx, ultimo, camara: None })
    }

    pub fn pedidos(&self) -> Vec<Pedido> {
        self.rx.try_iter().take(40).collect()
    }

    /// El celular pidió la imagen: enciende los cuadros si estaban apagados.
    pub fn mirar(&mut self, api: &'static Api, lienzo: (u32, u32), fps: u32) {
        let c = self.camara.get_or_insert_with(|| Camara::nueva(api, self.ultimo.clone(), lienzo, fps));
        c.pedido = Instant::now();
    }

    /// Sin nadie mirando no se gasta nada.
    pub fn descansar(&mut self) {
        if self.camara.as_ref().is_some_and(|c| c.pedido.elapsed() > Duration::from_secs(8)) {
            self.camara = None;
        }
    }

    /// Lo que se escribe en el navegador del celular.
    pub fn direccion(&self) -> Option<String> {
        mi_ip().map(|ip| format!("http://{ip}:{}", self.puerto))
    }
}

impl Drop for Remoto {
    fn drop(&mut self) {
        self.camara = None;
        for _ in 0..HILOS {
            self.servidor.unblock();
        }
    }
}

/// La dirección de esta PC en la red.
pub fn mi_ip() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("10.255.255.255:1").ok()?; // no envía nada: solo averigua qué tarjeta usaría
    s.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
}

/// Seis cifras al azar.
pub fn pin_nuevo() -> String {
    use std::hash::{BuildHasher, Hasher};
    format!("{:06}", std::collections::hash_map::RandomState::new().build_hasher().finish() % 1_000_000)
}

fn cabecera(k: &str, v: &str) -> Header {
    Header::from_bytes(k, v).unwrap_or_else(|()| unreachable!("cabeceras fijas"))
}

fn contestar(r: Request, codigo: u16, tipo: &str, cuerpo: Vec<u8>) {
    let _ = r.respond(
        Response::from_data(cuerpo)
            .with_status_code(codigo)
            .with_header(cabecera("Content-Type", tipo))
            .with_header(cabecera("Cache-Control", "no-store"))
            .with_header(cabecera("X-Content-Type-Options", "nosniff")),
    );
}

fn contestar_json(r: Request, codigo: u16, v: &Value) {
    contestar(r, codigo, "application/json; charset=utf-8", v.to_string().into_bytes());
}

fn atender(mut r: Request, puerta: &Puerta, tx: &Sender<Pedido>, ultimo: &Ultimo) {
    let (ruta, error) = (r.url().to_string(), |t: &str| json!({ "error": t }));
    if *r.method() == Method::Get && (ruta == "/" || ruta == "/index.html") {
        let lengua = if crate::idioma::es_ingles() { r#"lang="en""# } else { r#"lang="es""# };
        return contestar(r, 200, "text/html; charset=utf-8", PAGINA.replacen(r#"lang="es""#, lengua, 1).into_bytes());
    }
    let ip = r.remote_addr().map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |a| a.ip());
    let pin = r.headers().iter().find(|h| h.field.equiv("X-Pin")).map_or(String::new(), |h| h.value.as_str().to_string());
    if let Err((n, t)) = puerta.abrir(ip, &pin) {
        return contestar_json(r, n, &error(t));
    }
    let pedir = |orden| {
        let (responder, espera) = sync_channel(1);
        if tx.send(Pedido { orden, responder }).is_err() {
            return Err((504, t("La app se está cerrando").to_string()));
        }
        espera.recv_timeout(Duration::from_secs(4)).map_err(|_| (504, t("La app no respondió").to_string()))?.map_err(|e| (400, e))
    };
    let respuesta = match (r.method(), ruta.as_str()) {
        (Method::Get, "/api/state") => pedir(Orden::Estado),
        (Method::Get, "/api/frame") => match pedir(Orden::Mirar) {
            Ok(_) => {
                return match jpeg(ultimo) {
                    Some(j) => contestar(r, 200, "image/jpeg", j),
                    None => contestar(r, 204, "image/jpeg", Vec::new()),
                };
            }
            Err(e) => Err(e),
        },
        (Method::Post, _) => {
            let mut x = String::new();
            let leido = r.as_reader().take(TOPE + 1).read_to_string(&mut x);
            if leido.is_err() || x.len() as u64 > TOPE {
                return contestar_json(r, 413, &error(t("Pedido muy grande o inválido")));
            }
            match serde_json::from_str(if x.is_empty() { "{}" } else { &x }).ok().and_then(|v| orden(&ruta, &v)) {
                Some(o) => pedir(o),
                None => return contestar_json(r, 404, &error(t("No existe"))),
            }
        }
        _ => return contestar_json(r, 404, &error(t("No existe"))),
    };
    match respuesta {
        Ok(v) => contestar_json(r, 200, &v),
        Err((n, t)) => contestar_json(r, n, &error(&t)),
    }
}

/// Los cuadros de un código QR: `true` = negro. Incluye el borde claro que necesitan las cámaras.
pub fn qr(t: &str) -> Vec<Vec<bool>> {
    const BORDE: usize = 4;
    let Ok(c) = qrcode::QrCode::new(t) else { return Vec::new() };
    let (n, v) = (c.width(), c.to_colors());
    let uno = |x: usize, y: usize| {
        let (x, y) = (x.wrapping_sub(BORDE), y.wrapping_sub(BORDE));
        x < n && y < n && v[y * n + x] == qrcode::Color::Dark
    };
    (0..n + BORDE * 2).map(|y| (0..n + BORDE * 2).map(|x| uno(x, y)).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpStream;

    fn pedir(puerto: u16, metodo: &str, ruta: &str, pin: &str, cuerpo: &str) -> (u16, String) {
        let mut s = TcpStream::connect(("127.0.0.1", puerto)).unwrap();
        write!(s, "{metodo} {ruta} HTTP/1.0\r\nHost: x\r\nX-Pin: {pin}\r\nContent-Length: {}\r\n\r\n{cuerpo}", cuerpo.len()).unwrap();
        let mut t = Vec::new();
        s.read_to_end(&mut t).unwrap();
        let t = String::from_utf8_lossy(&t).into_owned();
        (t.split(' ').nth(1).unwrap().parse().unwrap(), t.split_once("\r\n\r\n").map_or(String::new(), |p| p.1.to_string()))
    }

    #[test]
    fn la_pagina_entra_sin_pin_y_las_ordenes_no() {
        assert!(Remoto::nuevo(0, "12").is_err());
        let r = Remoto::nuevo(0, "4321").unwrap();
        let p = r.puerto;
        assert!(pedir(p, "GET", "/", "", "").1.contains("<html"));
        assert_eq!(pedir(p, "GET", "/api/state", "0000", "").0, 401);
        let h = std::thread::spawn(move || pedir(p, "POST", "/api/scene", "4321", r#"{"i":2,"mode":"cut"}"#));
        let fin = Instant::now() + Duration::from_secs(3);
        let pedido = loop {
            if let Some(p) = r.pedidos().pop() {
                break p;
            }
            assert!(Instant::now() < fin, "no llegó la orden");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(pedido.orden, Orden::Escena { i: Some(2), efecto: "cut".into() });
        pedido.responder(Ok(json!({"ok": true})));
        assert_eq!(h.join().unwrap(), (200, r#"{"ok":true}"#.into()));
        assert_eq!(pedir(p, "POST", "/api/nada", "4321", "{}").0, 404);
        assert_eq!(pedir(p, "POST", "/api/mark", "4321", &"x".repeat(5000)).0, 413);
        for _ in 0..FALLOS {
            pedir(p, "GET", "/api/state", "9999", "");
        }
        assert_eq!(pedir(p, "GET", "/api/state", "4321", "").0, 429, "ni con el PIN bueno después de tantos intentos");
    }

    #[test]
    fn el_cuadro_sale_en_jpeg() {
        let (w, h, fila) = (16u16, 8u16, 80usize); // filas con relleno, como las entrega la gráfica
        let u = Mutex::new(Some(Cuadro { bgra: vec![200; fila * 8], ancho: w, alto: h, fila, jpeg: None }));
        let j = jpeg(&u).unwrap();
        assert_eq!(&j[..3], [0xFF, 0xD8, 0xFF]);
        assert_eq!(jpeg(&Mutex::new(None)), None);
    }

    #[test]
    fn el_qr_tiene_borde_claro_y_esquinas() {
        let q = qr("http://192.168.1.20:8765/#123456");
        assert!(q.len() > 25 && q[0].iter().all(|n| !n) && q[3].iter().all(|n| !n));
        assert!(q[4][4] && q[4][10]);
        let p = pin_nuevo();
        assert!(p.len() == 6 && p.bytes().all(|b| b.is_ascii_digit()));
    }
}
