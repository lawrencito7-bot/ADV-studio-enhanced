//! Consola Behringer X Air (XR12, XR16, XR18) por la red, con OSC sobre UDP.
//! La consola atiende en el puerto 10024 y contesta a quien le escribe. Para que avise de los cambios hechos en otro lado
//! hay que repetirle «/xremote» antes de que pasen 10 segundos.

use crate::idioma::t;
use crate::tf;
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const PUERTO: u16 = 10024;
pub const CANALES: usize = 16;
pub const BUSES: usize = 6;
pub const BANDAS: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Entero(i32),
    Decimal(f32),
    Texto(String),
}

impl Valor {
    pub fn numero(&self) -> f32 {
        match self {
            Self::Entero(n) => *n as f32,
            Self::Decimal(n) => *n,
            Self::Texto(_) => 0.,
        }
    }
}

fn relleno(v: &mut Vec<u8>) {
    v.push(0);
    while !v.len().is_multiple_of(4) {
        v.push(0);
    }
}

pub fn escribir(dir: &str, args: &[Valor]) -> Vec<u8> {
    let mut v = dir.as_bytes().to_vec();
    relleno(&mut v);
    v.push(b',');
    v.extend(args.iter().map(|a| match a {
        Valor::Entero(_) => b'i',
        Valor::Decimal(_) => b'f',
        Valor::Texto(_) => b's',
    }));
    relleno(&mut v);
    for a in args {
        match a {
            Valor::Entero(n) => v.extend(n.to_be_bytes()),
            Valor::Decimal(n) => v.extend(n.to_be_bytes()),
            Valor::Texto(t) => {
                v.extend(t.as_bytes());
                relleno(&mut v);
            }
        }
    }
    v
}

/// (dirección, valores), o `None` si no es un mensaje OSC.
pub fn leer(d: &[u8]) -> Option<(String, Vec<Valor>)> {
    let texto = |i: usize| {
        let n = d.get(i..)?.iter().position(|b| *b == 0)?;
        Some((String::from_utf8_lossy(&d[i..i + n]).into_owned(), (i + n + 4) & !3))
    };
    let (dir, i) = texto(0)?;
    if !dir.starts_with('/') {
        return None;
    }
    let mut v = Vec::new();
    let Some((tipos, mut i)) = texto(i) else { return Some((dir, v)) };
    for t in tipos.chars().skip(1) {
        let cuatro = d.get(i..i + 4).and_then(|b| b.try_into().ok());
        match t {
            'i' => v.push(Valor::Entero(i32::from_be_bytes(cuatro?))),
            'f' => v.push(Valor::Decimal(f32::from_be_bytes(cuatro?))),
            's' => {
                let (s, sigue) = texto(i)?;
                v.push(Valor::Texto(s));
                i = sigue;
                continue;
            }
            _ => break,
        }
        i += 4;
    }
    Some((dir, v))
}

pub fn canal(n: usize, resto: &str) -> String {
    format!("/ch/{n:02}/{resto}")
}

pub fn bus(n: usize, resto: &str) -> String {
    format!("/bus/{n}/{resto}")
}

pub fn envio(n: usize, bus: usize) -> String {
    canal(n, &format!("mix/{bus:02}/level"))
}

pub fn banda(n: usize, b: usize, que: &str) -> String {
    canal(n, &format!("eq/{b}/{que}"))
}

pub fn solo(n: usize) -> String {
    format!("/-stat/solosw/{n:02}")
}

pub const PRINCIPAL: &str = "/lr/mix";

/// Todo lo que se pide al conectar.
fn preguntas() -> Vec<String> {
    let mut v = vec![format!("{PRINCIPAL}/fader"), format!("{PRINCIPAL}/on")];
    for b in 1..=BUSES {
        v.extend(["mix/fader", "mix/on", "config/name", "config/color"].map(|r| bus(b, r)));
    }
    for n in 1..=CANALES {
        v.extend(["mix/fader", "mix/on", "config/name", "config/color"].map(|r| canal(n, r)));
        v.extend((1..=BUSES).map(|b| envio(n, b)));
    }
    v
}

pub fn preguntas_eq(n: usize) -> Vec<String> {
    let mut v = ["eq/on", "preamp/hpon", "preamp/hpf"].map(|r| canal(n, r)).to_vec();
    (1..=BANDAS).for_each(|b| v.extend(["type", "f", "g", "q"].map(|q| banda(n, b, q))));
    v
}

// -- curvas del ecualizador --------------------------------------------------------------

pub fn x_a_hz(x: f32) -> f32 {
    20. * 1000f32.powf(x.clamp(0., 1.))
}

pub fn hz_a_x(hz: f32) -> f32 {
    (hz.clamp(20., 20_000.) / 20.).ln() / 1000f32.ln()
}

pub fn x_a_db(x: f32) -> f32 {
    -15. + 30. * x.clamp(0., 1.)
}

pub fn x_a_q(x: f32) -> f32 {
    10. * 0.03f32.powf(x.clamp(0., 1.))
}

/// Corte de graves del preamplificador: de 20 a 400 Hz.
pub fn x_a_corte(x: f32) -> f32 {
    20. * 20f32.powf(x.clamp(0., 1.))
}

pub fn corte_a_x(hz: f32) -> f32 {
    (hz.clamp(20., 400.) / 20.).ln() / 20f32.ln()
}

/// Una banda: 0 corte de graves, 1 repisa de graves, 2 y 3 campana, 4 repisa de agudos, 5 corte de agudos.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Banda {
    pub tipo: i32,
    pub hz: f32,
    pub db: f32,
    pub q: f32,
}

impl Banda {
    /// Cuánto sube o baja la frecuencia `f`, en dB (filtros del «Audio EQ Cookbook»).
    pub fn respuesta(&self, f: f32) -> f32 {
        const FS: f64 = 48_000.;
        let (f, hz, db, q) = (f64::from(f), f64::from(self.hz).min(FS / 2.1), f64::from(self.db), f64::from(self.q).max(0.1));
        let w0 = std::f64::consts::TAU * hz / FS;
        let (c, s) = (w0.cos(), w0.sin());
        let (a, al) = (10f64.powf(db / 40.), s / (2. * q));
        let repisa = |sg: f64| {
            let (sq, m, n) = (2. * a.sqrt() * al, a + 1., a - 1.);
            (
                [a * (m - sg * n * c + sq), sg * 2. * a * (n - sg * m * c), a * (m - sg * n * c - sq)],
                [m + sg * n * c + sq, -sg * 2. * (n + sg * m * c), m + sg * n * c - sq],
            )
        };
        let (b, d) = match self.tipo {
            0 => ([(1. + c) / 2., -(1. + c), (1. + c) / 2.], [1. + al, -2. * c, 1. - al]),
            5 => ([(1. - c) / 2., 1. - c, (1. - c) / 2.], [1. + al, -2. * c, 1. - al]),
            1 => repisa(1.),
            4 => repisa(-1.),
            _ => ([1. + al * a, -2. * c, 1. - al * a], [1. + al / a, -2. * c, 1. - al / a]),
        };
        let w = std::f64::consts::TAU * f / FS;
        let largo = |p: [f64; 3]| {
            let re = p[0] + p[1] * w.cos() + p[2] * (2. * w).cos();
            let im = p[1] * w.sin() + p[2] * (2. * w).sin();
            re.hypot(im).max(1e-9)
        };
        (20. * (largo(b) / largo(d)).log10()) as f32
    }
}

// -- conexión --------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Conexion {
    Conectando,
    Lista(String),
    Fallo(String),
}

pub struct Consola {
    s: UdpSocket,
    destino: SocketAddr,
    estado: Arc<Mutex<HashMap<String, Valor>>>,
    conexion: Arc<Mutex<Conexion>>,
    /// Sube con cada aviso de la consola: sirve para saber cuándo volver a pintar.
    pub cambios: Arc<AtomicU64>,
    parar: Arc<AtomicBool>,
}

fn abierto<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Consola {
    pub fn conectar(ip: &str) -> Result<Self, String> {
        let ip: Ipv4Addr = ip.trim().parse().map_err(|_| t("Escribe la IP de la consola, por ejemplo 192.168.1.50").to_string())?;
        Self::a(SocketAddr::from((ip, PUERTO)))
    }

    fn a(destino: SocketAddr) -> Result<Self, String> {
        let s = UdpSocket::bind("0.0.0.0:0").and_then(|s| {
            s.set_read_timeout(Some(Duration::from_millis(250)))?;
            Ok(s)
        });
        let s = s.map_err(|e| tf!("No se pudo abrir la red: {}", e))?;
        let c = Self {
            s,
            destino,
            estado: Arc::default(),
            conexion: Arc::new(Mutex::new(Conexion::Conectando)),
            cambios: Arc::default(),
            parar: Arc::default(),
        };
        let s2 = c.s.try_clone().map_err(|e| e.to_string())?;
        let (estado, conexion, cambios, parar) = (c.estado.clone(), c.conexion.clone(), c.cambios.clone(), c.parar.clone());
        std::thread::spawn(move || escuchar(&s2, destino, &estado, &conexion, &cambios, &parar));
        Ok(c)
    }

    pub fn conexion(&self) -> Conexion {
        abierto(&self.conexion).clone()
    }

    pub fn valor(&self, dir: &str) -> Option<Valor> {
        abierto(&self.estado).get(dir).cloned()
    }

    pub fn numero(&self, dir: &str) -> Option<f32> {
        self.valor(dir).map(|v| v.numero())
    }

    pub fn nombre(&self, dir: &str) -> Option<String> {
        match self.valor(dir) {
            Some(Valor::Texto(t)) if !t.trim().is_empty() => Some(t),
            _ => None,
        }
    }

    pub fn poner(&self, dir: &str, v: Valor) {
        self.enviar(dir, std::slice::from_ref(&v));
        abierto(&self.estado).insert(dir.into(), v);
    }

    pub fn preguntar(&self, dirs: &[String]) {
        dirs.iter().for_each(|d| self.enviar(d, &[]));
    }

    fn enviar(&self, dir: &str, args: &[Valor]) {
        let _ = self.s.send_to(&escribir(dir, args), self.destino);
    }

    /// Las bandas del ecualizador de un canal que la consola ya mandó, con su número.
    pub fn bandas(&self, n: usize) -> Vec<(usize, Banda)> {
        (1..=BANDAS)
            .filter_map(|b| {
                let v = |q| self.numero(&banda(n, b, q));
                Some((b, Banda { tipo: v("type")? as i32, hz: x_a_hz(v("f")?), db: x_a_db(v("g")?), q: x_a_q(v("q")?) }))
            })
            .collect()
    }
}

impl Drop for Consola {
    fn drop(&mut self) {
        self.parar.store(true, Ordering::Relaxed);
    }
}

fn escuchar(
    s: &UdpSocket,
    destino: SocketAddr,
    estado: &Mutex<HashMap<String, Valor>>,
    conexion: &Mutex<Conexion>,
    cambios: &AtomicU64,
    parar: &AtomicBool,
) {
    let (inicio, mut lista) = (Instant::now(), false);
    let mut aviso = Instant::now();
    let _ = s.send_to(&escribir("/info", &[]), destino);
    let mut buf = [0; 4096];
    while !parar.load(Ordering::Relaxed) {
        if !lista && inicio.elapsed() > Duration::from_secs(3) {
            *abierto(conexion) = Conexion::Fallo(t("La consola no contesta. Revisa la IP y que estés en su misma red.").into());
            cambios.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let cada = if lista { Duration::from_secs(8) } else { Duration::from_millis(400) };
        if aviso.elapsed() > cada {
            aviso = Instant::now();
            let _ = s.send_to(&escribir(if lista { "/xremote" } else { "/info" }, &[]), destino);
        }
        let Ok((n, de)) = s.recv_from(&mut buf) else { continue };
        let Some((dir, v)) = leer(&buf[..n]).filter(|_| de.ip() == destino.ip()) else { continue };
        if dir == "/info" {
            if !lista {
                lista = true;
                // versión, nombre, modelo y firmware
                let t = v.iter().skip(1).filter_map(|v| if let Valor::Texto(t) = v { Some(t.as_str()) } else { None });
                *abierto(conexion) = Conexion::Lista(t.take(2).collect::<Vec<_>>().join(" "));
                let _ = s.send_to(&escribir("/xremote", &[]), destino);
                for (i, p) in preguntas().iter().enumerate() {
                    let _ = s.send_to(&escribir(p, &[]), destino);
                    if i % 20 == 19 {
                        std::thread::sleep(Duration::from_millis(8)); // sin ahogar a la consola
                    }
                }
            }
        } else if let Some(v) = v.into_iter().next() {
            abierto(estado).insert(dir, v);
        }
        cambios.fetch_add(1, Ordering::Relaxed);
    }
}

/// Pregunta a toda la red qué consolas hay. Tarda un segundo. Devuelve (IP, nombre y modelo).
pub fn buscar() -> Vec<(String, String)> {
    let mut v = Vec::new();
    let Ok(s) = UdpSocket::bind("0.0.0.0:0") else { return v };
    let _ = s.set_broadcast(true);
    let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
    let _ = s.send_to(&escribir("/xinfo", &[]), (Ipv4Addr::BROADCAST, PUERTO));
    let (inicio, mut buf) = (Instant::now(), [0; 1024]);
    while inicio.elapsed() < Duration::from_secs(1) {
        let Ok((n, de)) = s.recv_from(&mut buf) else { continue };
        if let Some((d, t)) = leer(&buf[..n])
            && d == "/xinfo"
            && !v.iter().any(|(ip, _)| *ip == de.ip().to_string())
        {
            let t: Vec<_> = t.iter().skip(1).take(2).filter_map(|v| if let Valor::Texto(t) = v { Some(t.clone()) } else { None }).collect();
            v.push((de.ip().to_string(), t.join(" ")));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_mensajes_osc_van_y_vuelven() {
        let m = [Valor::Decimal(0.75), Valor::Entero(-1), Valor::Texto("Púlpito".into())];
        let d = escribir("/ch/01/mix/fader", &m);
        assert_eq!(d.len() % 4, 0);
        assert_eq!(leer(&d), Some(("/ch/01/mix/fader".into(), m.to_vec())));
        assert_eq!(&escribir("/info", &[])[..], b"/info\0\0\0,\0\0\0");
        assert_eq!(leer(b"basura"), None);
        assert_eq!(leer(b"/x\0\0,i\0\0\0"), None, "incompleto");
    }

    #[test]
    fn el_ecualizador_hace_lo_que_dice() {
        let b = |tipo, hz, db| Banda { tipo, hz, db, q: 0.7 };
        let cerca = |a: f32, b: f32| (a - b).abs() < 0.3;
        assert!(cerca(b(2, 1000., 6.).respuesta(1000.), 6.) && cerca(b(2, 1000., 6.).respuesta(30.), 0.));
        assert!(b(0, 100., 0.).respuesta(20.) < -20. && cerca(b(0, 100., 0.).respuesta(5000.), 0.));
        assert!(b(5, 1000., 0.).respuesta(12_000.) < -20.);
        assert!(cerca(b(1, 200., -6.).respuesta(20.), -6.) && cerca(b(1, 200., -6.).respuesta(8000.), 0.));
        assert!(cerca(b(4, 5000., 4.).respuesta(18_000.), 4.) && cerca(b(4, 5000., 4.).respuesta(100.), 0.));
        assert!(cerca(hz_a_x(x_a_hz(0.4)), 0.4) && cerca(corte_a_x(x_a_corte(0.6)), 0.6));
    }

    /// Una consola de mentira en la propia PC.
    #[test]
    fn se_conecta_lee_y_manda_cambios() {
        let falsa = UdpSocket::bind("127.0.0.1:0").unwrap();
        falsa.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let c = Consola::a(falsa.local_addr().unwrap()).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut buf = [0; 1024];
            while let Ok((n, de)) = falsa.recv_from(&mut buf) {
                let Some((d, v)) = leer(&buf[..n]) else { continue };
                let t = |t: &str| Valor::Texto(t.into());
                let r = match d.as_str() {
                    "/info" => vec![t("V0.04"), t("Iglesia"), t("XR18"), t("1.17")],
                    "/ch/03/mix/fader" if v.is_empty() => vec![Valor::Decimal(0.5)],
                    "/ch/03/config/name" => vec![t("Púlpito")],
                    _ => {
                        if !v.is_empty() {
                            tx.send((d, v)).unwrap();
                        }
                        continue;
                    }
                };
                falsa.send_to(&escribir(&d, &r), de).unwrap();
            }
        });
        let fin = Instant::now() + Duration::from_secs(3);
        while (c.numero("/ch/03/mix/fader").is_none() || c.nombre("/ch/03/config/name").is_none()) && Instant::now() < fin {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(c.conexion(), Conexion::Lista("Iglesia XR18".into()));
        assert_eq!((c.numero("/ch/03/mix/fader"), c.nombre("/ch/03/config/name").as_deref()), (Some(0.5), Some("Púlpito")));
        c.poner("/ch/03/mix/on", Valor::Entero(0));
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), ("/ch/03/mix/on".into(), vec![Valor::Entero(0)]));
    }

    #[test]
    fn avisa_si_no_contesta_o_la_ip_esta_mal() {
        assert!(Consola::conectar("no es una ip").is_err());
        let mudo = UdpSocket::bind("127.0.0.1:0").unwrap();
        let c = Consola::a(mudo.local_addr().unwrap()).unwrap();
        assert_eq!(c.conexion(), Conexion::Conectando);
        std::thread::sleep(Duration::from_millis(3600));
        assert!(matches!(c.conexion(), Conexion::Fallo(_)));
    }
}
