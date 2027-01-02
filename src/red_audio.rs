//! Audio por la red (VBAN): un input que recibe el sonido de otra PC o del celular sin instalar nada en OBS.
//! Compatible con VB-Audio y con WiFi Audio Sender (https://github.com/lawrencito7-bot/Wifiaudio), que usa la respuesta «WACK».

use crate::ffi::{Api, Obj, SourceAudio, SourceInfo};
use std::ffi::{c_char, c_void};
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const TIPO: &str = "adv_vban_input";
pub const PUERTO: u16 = 6980;

const HZ: [u32; 21] = [
    6000, 12000, 24000, 48000, 96000, 192_000, 384_000, 8000, 16000, 32000, 64000, 128_000, 256_000, 512_000, 11025, 22050, 44100, 88200,
    176_400, 352_800, 705_600,
];

/// Un paquete de audio listo para el motor. `formato`: 2 = 16 bits, 3 = 32 bits, 4 = decimal (como los numera OBS).
#[derive(Debug, PartialEq)]
pub struct Paquete {
    pub pcm: Vec<u8>,
    pub cuadros: u32,
    pub canales: u32,
    pub hz: u32,
    pub formato: i32,
    pub nombre: [u8; 16],
    pub contador: u32,
}

/// `None` si no es audio VBAN mono o estéreo.
pub fn leer(d: &[u8]) -> Option<Paquete> {
    let c = d.get(..28)?;
    if &c[..4] != b"VBAN" || c[4] & 0xE0 != 0 || c[7] & 0xF0 != 0 {
        return None;
    }
    let hz = *HZ.get(usize::from(c[4] & 0x1F))?;
    let (cuadros, canales) = (u32::from(c[5]) + 1, u32::from(c[6]) + 1);
    let (bytes, formato) = match c[7] & 7 {
        1 => (2, 2),
        2 => (3, 3), // 24 bits: se entrega ampliado a 32
        3 => (4, 3),
        4 => (4, 4),
        _ => return None,
    };
    if canales > 2 {
        return None;
    }
    let crudo = d.get(28..28 + (cuadros * canales) as usize * bytes)?;
    let pcm = if bytes == 3 { crudo.as_chunks::<3>().0.iter().flat_map(|m| [0, m[0], m[1], m[2]]).collect() } else { crudo.to_vec() };
    let mut nombre = [0; 16];
    nombre.copy_from_slice(&c[8..24]);
    Some(Paquete { pcm, cuadros, canales, hz, formato, nombre, contador: u32::from_le_bytes(c[24..28].try_into().ok()?) })
}

/// La respuesta que enciende la luz verde en WiFi Audio Sender.
fn respuesta(p: &Paquete) -> Vec<u8> {
    let mut r = b"WACK\x01\x01".to_vec();
    r.extend(p.nombre);
    r.extend(p.contador.to_le_bytes());
    r
}

/// Un hilo que escucha un puerto. Se detiene al soltarlo.
pub struct Receptor {
    parar: Arc<AtomicBool>,
    hilo: Option<JoinHandle<()>>,
    /// De qué dirección está llegando el sonido.
    pub origen: Arc<Mutex<Option<SocketAddr>>>,
}

impl Receptor {
    /// `entregar` recibe cada paquete y la hora (ns) en que debe sonar.
    pub fn nuevo(puerto: u16, entregar: impl FnMut(&Paquete, u64) + Send + 'static) -> Self {
        let (parar, origen) = (Arc::new(AtomicBool::new(false)), Arc::<Mutex<_>>::default());
        let (p, o) = (parar.clone(), origen.clone());
        let hilo = std::thread::Builder::new().name("vban".into()).spawn(move || escuchar(puerto, &p, &o, entregar)).ok();
        Self { parar, hilo, origen }
    }
}

impl Drop for Receptor {
    fn drop(&mut self) {
        self.parar.store(true, Ordering::Relaxed);
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
    }
}

fn escuchar(puerto: u16, parar: &AtomicBool, origen: &Mutex<Option<SocketAddr>>, mut entregar: impl FnMut(&Paquete, u64)) {
    // Si otro programa tiene el puerto se reintenta: el input sigue ahí y empieza a sonar cuando se libere.
    let s = loop {
        if parar.load(Ordering::Relaxed) {
            return;
        }
        match UdpSocket::bind(("0.0.0.0", puerto)) {
            Ok(s) => break s,
            Err(_) => std::thread::sleep(Duration::from_millis(500)),
        }
    };
    let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
    let inicio = Instant::now();
    let ahora = || inicio.elapsed().as_nanos() as u64 + 1_000_000_000;
    let (mut sonar, mut ultimo, mut respondido) = (0u64, 0u64, 0u64);
    let mut duenio: Option<(SocketAddr, [u8; 16])> = None;
    let mut buf = [0; 4096];
    while !parar.load(Ordering::Relaxed) {
        let Ok((n, de)) = s.recv_from(&mut buf) else { continue };
        let Some(p) = leer(&buf[..n]) else { continue };
        let t = ahora();
        if t - ultimo > 500_000_000 {
            (duenio, sonar) = (None, t); // hubo silencio: puede cambiar quién manda y el reloj empieza de nuevo
        }
        // Dos emisores a la vez se mezclarían a saltos: manda el primero.
        if duenio.is_some_and(|d| d != (de, p.nombre)) {
            continue;
        }
        if duenio.is_none() {
            duenio = Some((de, p.nombre));
            *origen.lock().unwrap_or_else(|e| e.into_inner()) = Some(de);
        }
        ultimo = t;
        if sonar.abs_diff(t) > 200_000_000 {
            sonar = t; // los relojes de las dos PC se separan poco a poco
        }
        entregar(&p, sonar);
        sonar += u64::from(p.cuadros) * 1_000_000_000 / u64::from(p.hz);
        if t - respondido > 500_000_000 {
            respondido = t;
            let _ = s.send_to(&respuesta(&p), de);
        }
    }
}

// -- la fuente dentro de OBS -----------------------------------------------------------

unsafe extern "C" fn nombre(_: *mut c_void) -> *const c_char {
    c"Audio por WiFi".as_ptr()
}

unsafe extern "C" fn crear(_: Obj, _: Obj) -> *mut c_void {
    static MARCA: u8 = 0;
    (&raw const MARCA).cast_mut().cast() // no guarda nada, pero OBS necesita algo distinto de NULL
}

unsafe extern "C" fn soltar(_: *mut c_void) {}

/// Registra el tipo de fuente. Una vez, con el motor ya encendido.
pub fn registrar(api: &Api) {
    static INFO: OnceLock<usize> = OnceLock::new();
    INFO.get_or_init(|| {
        let i = SourceInfo {
            id: c"adv_vban_input".as_ptr(),
            tipo: 0,                       // input
            output_flags: 1 << 1 | 1 << 7, // audio, sin duplicar
            get_name: nombre,
            create: crear,
            destroy: soltar,
        };
        unsafe { (api.obs_register_source_s)(&i, size_of::<SourceInfo>()) }; // OBS se queda con una copia
        1
    });
}

/// Empieza a recibir y a entregar el sonido a `fuente`, que debe vivir más que el receptor.
pub fn conectar(api: &'static Api, fuente: Obj, puerto: u16) -> Receptor {
    struct Destino(Obj);
    // SAFETY: OBS permite entregar audio desde cualquier hilo.
    unsafe impl Send for Destino {}
    let d = Destino(fuente);
    Receptor::nuevo(puerto, move |p, cuando| {
        let d = &d;
        let mut a = SourceAudio {
            data: [std::ptr::null(); 8],
            frames: p.cuadros,
            speakers: p.canales as i32,
            format: p.formato,
            samples_per_sec: p.hz,
            timestamp: cuando,
        };
        a.data[0] = p.pcm.as_ptr();
        unsafe { (api.obs_source_output_audio)(d.0, &a) }; // copia el audio antes de volver
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paquete(tipo: u8, canales: u8, cuerpo: &[u8], n: u32) -> Vec<u8> {
        let mut d = b"VBAN\x03".to_vec();
        d.extend([1, canales - 1, tipo]); // 2 cuadros
        d.extend(*b"Consola\0\0\0\0\0\0\0\0\0");
        d.extend(n.to_le_bytes());
        d.extend(cuerpo);
        d
    }

    #[test]
    fn lee_16_y_24_bits() {
        let p = leer(&paquete(1, 2, &[1, 2, 3, 4, 5, 6, 7, 8], 9)).unwrap();
        assert_eq!((p.cuadros, p.canales, p.hz, p.formato, p.contador, p.pcm.len()), (2, 2, 48000, 2, 9, 8));
        let p = leer(&paquete(2, 1, &[1, 2, 3, 4, 5, 6], 0)).unwrap();
        assert_eq!((p.formato, p.pcm), (3, vec![0, 1, 2, 3, 0, 4, 5, 6]));
    }

    #[test]
    fn rechaza_lo_que_no_entiende() {
        assert!(leer(b"VBAN").is_none());
        assert!(leer(&paquete(1, 2, &[1, 2], 0)).is_none(), "incompleto");
        assert!(leer(&paquete(1, 3, &[0; 12], 0)).is_none(), "más de dos canales");
        assert!(leer(&[0; 64]).is_none());
    }

    #[test]
    fn recibe_por_la_red_y_contesta() {
        let (tx, rx) = std::sync::mpsc::channel();
        let puerto = UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let r = Receptor::nuevo(puerto, move |p, t| tx.send((p.contador, t)).unwrap_or_default());
        let s = UdpSocket::bind("127.0.0.1:0").unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        std::thread::sleep(Duration::from_millis(150));
        for n in 1..=2 {
            s.send_to(&paquete(1, 1, &[0; 4], n), ("127.0.0.1", puerto)).unwrap();
        }
        let (a, b) = (rx.recv_timeout(Duration::from_secs(3)).unwrap(), rx.recv_timeout(Duration::from_secs(3)).unwrap());
        assert_eq!((a.0, b.0), (1, 2));
        assert_eq!(b.1 - a.1, 2 * 1_000_000_000 / 48000, "sin huecos entre paquetes");
        let mut buf = [0; 64];
        let n = s.recv(&mut buf).unwrap();
        assert_eq!((&buf[..4], n), (&b"WACK"[..], 26));
        assert!(r.origen.lock().unwrap().is_some());
    }
}
