//! Reconocimiento de voz en la propia PC con Vosk: nada sale a internet. Corre en su hilo; la interfaz solo lee eventos.
//! El modelo (español, 39 MB) no viene incluido: se descarga cuando el usuario lo pide.

use crate::biblia::simple;
use crate::citas::Sugerencias;
use crate::ffi::{Api, AudioData, Obj};
use crate::idioma::t;
use crate::tf;
use libloading::Library;
use serde_json::Value;
use std::collections::VecDeque;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const MODELO: &str = "vosk-model-small-es-0.42";
const DIRECCION: &str = "https://alphacephei.com/vosk/models/vosk-model-small-es-0.42.zip";
const HZ: u32 = 16_000;
/// El audio se junta en trozos de 60 ms, para no llamar al reconocedor cien veces por segundo.
const TROZO: usize = 960;
/// Por debajo de este pico es silencio, y tras `REPOSO` segundos así el reconocedor descansa (ahorra procesador).
const SILENCIO: f32 = 0.012;
const REPOSO: f32 = 0.8;
/// Trozos que se guardan en silencio, para no cortar la primera sílaba.
const ANTES: usize = 6;

// -- la librería ----------------------------------------------------------------------

type Ptr = *mut c_void;

struct Vosk {
    modelo_soltar: unsafe extern "C" fn(Ptr),
    soltar: unsafe extern "C" fn(Ptr),
    aceptar: unsafe extern "C" fn(Ptr, *const c_char, c_int) -> c_int,
    resultado: unsafe extern "C" fn(Ptr) -> *const c_char,
    parcial: unsafe extern "C" fn(Ptr) -> *const c_char,
    ultimo: unsafe extern "C" fn(Ptr) -> *const c_char,
    _lib: Library,
}

/// Un modelo cargado y escuchando.
pub struct Reconocedor {
    v: Vosk,
    modelo: NonNull<c_void>,
    r: NonNull<c_void>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Palabra {
    pub texto: String,
    pub desde: f32,
    pub hasta: f32,
}

impl Reconocedor {
    /// `carpeta` contiene `libvosk.dll` y lo que necesita.
    pub fn nuevo(carpeta: &Path, modelo: &Path) -> Result<Self, String> {
        if !modelo_listo(modelo) {
            return Err(t("Falta el modelo de voz. Descárgalo en las opciones de voz.").into());
        }
        let ruta = CString::new(modelo.to_string_lossy().into_owned()).map_err(|e| e.to_string())?;
        // SAFETY: es la librería que viaja con el programa; las firmas son las de vosk_api.h 0.3.45.
        unsafe {
            let lib = abrir(&carpeta.join(if cfg!(windows) { "libvosk.dll" } else { "libvosk.so" }))?;
            macro_rules! f {
                ($n:literal) => {
                    *lib.get(concat!($n, "\0").as_bytes()).map_err(|e| tf!("El componente de voz no trae {}: {}", $n, e))?
                };
            }
            let registro: unsafe extern "C" fn(c_int) = f!("vosk_set_log_level");
            let abrir_modelo: unsafe extern "C" fn(*const c_char) -> Ptr = f!("vosk_model_new");
            let crear: unsafe extern "C" fn(Ptr, f32) -> Ptr = f!("vosk_recognizer_new");
            let con_palabras: unsafe extern "C" fn(Ptr, c_int) = f!("vosk_recognizer_set_words");
            let v = Vosk {
                modelo_soltar: f!("vosk_model_free"),
                soltar: f!("vosk_recognizer_free"),
                aceptar: f!("vosk_recognizer_accept_waveform"),
                resultado: f!("vosk_recognizer_result"),
                parcial: f!("vosk_recognizer_partial_result"),
                ultimo: f!("vosk_recognizer_final_result"),
                _lib: lib,
            };
            registro(-1);
            let modelo = NonNull::new(abrir_modelo(ruta.as_ptr())).ok_or(t("El modelo de voz está dañado. Vuelve a descargarlo."))?;
            let Some(r) = NonNull::new(crear(modelo.as_ptr(), HZ as f32)) else {
                (v.modelo_soltar)(modelo.as_ptr());
                return Err(t("No se pudo iniciar el reconocimiento de voz.").into());
            };
            con_palabras(r.as_ptr(), 1);
            Ok(Self { v, modelo, r })
        }
    }

    /// `true` cuando terminó una frase.
    pub fn oir(&mut self, x: &[i16]) -> bool {
        let n = c_int::try_from(size_of_val(x)).unwrap_or(0);
        unsafe { (self.v.aceptar)(self.r.as_ptr(), x.as_ptr().cast(), n) == 1 }
    }

    fn leer(&self, f: unsafe extern "C" fn(Ptr) -> *const c_char) -> Value {
        // SAFETY: el texto vive hasta la próxima llamada; aquí se copia enseguida.
        let t = unsafe { CStr::from_ptr(f(self.r.as_ptr())) }.to_string_lossy().into_owned();
        serde_json::from_str(&t).unwrap_or_default()
    }

    pub fn parcial(&self) -> String {
        self.leer(self.v.parcial)["partial"].as_str().unwrap_or_default().into()
    }

    /// La frase terminada. `ya`: sin esperar a que haya silencio.
    pub fn frase(&self, ya: bool) -> Option<Evento> {
        frase(&self.leer(if ya { self.v.ultimo } else { self.v.resultado }))
    }
}

impl Drop for Reconocedor {
    fn drop(&mut self) {
        unsafe {
            (self.v.soltar)(self.r.as_ptr());
            (self.v.modelo_soltar)(self.modelo.as_ptr());
        }
    }
}

/// # Safety
/// `ruta` es una librería de confianza.
unsafe fn abrir(ruta: &Path) -> Result<Library, String> {
    let mal = |e| tf!("Falta el componente de voz ({})", e);
    #[cfg(windows)]
    unsafe {
        use libloading::os::windows::{LOAD_WITH_ALTERED_SEARCH_PATH, Library as L};
        // Así encuentra las otras librerías que están en su misma carpeta.
        L::load_with_flags(ruta, LOAD_WITH_ALTERED_SEARCH_PATH).map(Into::into).map_err(mal)
    }
    #[cfg(not(windows))]
    unsafe {
        Library::new(ruta).map_err(mal)
    }
}

fn frase(v: &Value) -> Option<Evento> {
    let texto = v["text"].as_str().filter(|t| !t.is_empty())?.to_string();
    let lista = v["result"].as_array().cloned().unwrap_or_default();
    let n = |p: &Value, k: &str, d: f64| p[k].as_f64().unwrap_or(d) as f32;
    let confianza = if lista.is_empty() { 1.0 } else { lista.iter().map(|p| n(p, "conf", 1.0)).sum::<f32>() / lista.len() as f32 };
    let palabras = lista.iter().map(|p| Palabra {
        texto: p["word"].as_str().unwrap_or_default().into(),
        desde: n(p, "start", 0.),
        hasta: n(p, "end", 0.),
    });
    Some(Evento::Frase { texto, palabras: palabras.collect(), confianza })
}

// -- el modelo ----------------------------------------------------------------------------

pub fn modelo_listo(d: &Path) -> bool {
    d.join("am").join("final.mdl").is_file()
}

/// Lo que va de la descarga, de 0 a 1000.
#[derive(Default)]
pub struct Descarga {
    pub avance: AtomicU32,
    pub cancelar: AtomicBool,
}

/// Descarga y descomprime el modelo dentro de `destino`. Tarda: se llama desde otro hilo.
pub fn descargar(destino: &Path, d: &Descarga) -> Result<PathBuf, String> {
    let mal = |e: &dyn std::fmt::Display| tf!("No se pudo descargar el modelo de voz: {}", e);
    std::fs::create_dir_all(destino).map_err(|e| mal(&e))?;
    let datos = crate::red::bajar(DIRECCION, 200_000_000, |parte| {
        d.avance.store((parte * 950.) as u32, Ordering::Relaxed);
        !d.cancelar.load(Ordering::Relaxed)
    })
    .map_err(|e| mal(&e))?;
    instalar_modelo(&datos, destino)?;
    d.avance.store(1000, Ordering::Relaxed);
    Ok(destino.join(MODELO))
}

fn instalar_modelo(zip: &[u8], destino: &Path) -> Result<(), String> {
    let mal = |e: &dyn std::fmt::Display| tf!("El modelo de voz descargado está dañado: {}", e);
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| mal(&e))?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| mal(&e))?;
        // Nunca fuera de la carpeta de destino.
        let Some(r) = f.enclosed_name().map(|n| destino.join(n)) else { return Err(mal(&t("tiene rutas que no corresponden"))) };
        if f.is_dir() {
            std::fs::create_dir_all(r).map_err(|e| mal(&e))?;
            continue;
        }
        if let Some(p) = r.parent() {
            std::fs::create_dir_all(p).map_err(|e| mal(&e))?;
        }
        let mut s = std::fs::File::create(r).map_err(|e| mal(&e))?;
        std::io::copy(&mut f, &mut s).map_err(|e| mal(&e))?;
    }
    if modelo_listo(&destino.join(MODELO)) { Ok(()) } else { Err(mal(&t("no trae lo esperado"))) }
}

// -- el sonido -----------------------------------------------------------------------------

/// Pasa de la frecuencia del motor a 16 kHz, 16 bits, por interpolación y sin saltos entre trozos.
struct Muestreo {
    paso: f64,
    pos: f64,
    previo: f32,
}

impl Muestreo {
    fn nuevo(hz: u32) -> Self {
        Self { paso: f64::from(hz) / f64::from(HZ), pos: 0., previo: 0. }
    }

    fn pasar(&mut self, x: &[f32], ganancia: f32, sale: &mut Vec<i16>) {
        let Some(ultimo) = x.last() else { return };
        let en = |i: usize| if i == 0 { self.previo } else { x[i - 1] };
        while self.pos < x.len() as f64 {
            let (i, f) = (self.pos as usize, self.pos.fract() as f32);
            let v = en(i) * (1. - f) + en((i + 1).min(x.len())) * f;
            sale.push((v * ganancia * 32767.).clamp(-32768., 32767.) as i16);
            self.pos += self.paso;
        }
        self.pos -= x.len() as f64;
        self.previo = *ultimo;
    }
}

/// Sensibilidad de 0 a 100: 50 deja el sonido igual, 100 lo multiplica por 4 y 0 lo divide entre 4.
fn ganancia(sensibilidad: u32) -> f32 {
    2f32.powf((sensibilidad.min(100) as f32 - 50.) / 25.)
}

/// Escucha un canal del mezclador con la misma toma de los medidores: no abre el micrófono otra vez.
struct Toma {
    api: &'static Api,
    fuente: Obj,
    tx: Box<(SyncSender<Vec<f32>>, &'static Api)>,
}

unsafe extern "C" fn captura(param: *mut c_void, fuente: Obj, audio: *const AudioData, _: bool) {
    // SAFETY: `Toma` quita este aviso antes de soltar el canal; libobs da audio válido.
    unsafe {
        let (Some(t), Some(a)) = (param.cast::<(SyncSender<Vec<f32>>, &'static Api)>().as_ref(), audio.as_ref()) else { return };
        let trozo = |i: usize| if a.data[i].is_null() { &[][..] } else { std::slice::from_raw_parts(a.data[i], a.frames as usize) };
        let izq = trozo(0);
        let mono = if (t.1.obs_source_get_speaker_layout)(fuente) >= 2 && !a.data[1].is_null() {
            izq.iter().zip(trozo(1)).map(|(i, d)| (i + d) / 2.).collect()
        } else {
            izq.to_vec()
        };
        let _ = t.0.try_send(mono); // si el reconocedor va atrasado se pierde un trozo; nunca se frena el audio
    }
}

impl Toma {
    fn nueva(api: &'static Api, fuente: Obj, tx: SyncSender<Vec<f32>>) -> Self {
        let t = Self { api, fuente, tx: Box::new((tx, api)) };
        unsafe { (api.obs_source_add_audio_capture_callback)(fuente, captura, t.param()) };
        t
    }

    fn param(&self) -> *mut c_void {
        (&raw const *self.tx).cast_mut().cast()
    }
}

impl Drop for Toma {
    fn drop(&mut self) {
        unsafe { (self.api.obs_source_remove_audio_capture_callback)(self.fuente, captura, self.param()) }
    }
}

// -- el hilo ------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Evento {
    Listo,
    Nivel(f32),
    Parcial(String),
    Frase { texto: String, palabras: Vec<Palabra>, confianza: f32 },
    Error(String),
}

pub struct Escucha {
    /// Primero se suelta la toma: deja de entrar sonido.
    _toma: Option<Toma>,
    parar: Arc<AtomicBool>,
    pub sensibilidad: Arc<AtomicU32>,
    rx: Receiver<Evento>,
    hilo: Option<JoinHandle<()>>,
    /// Input del que escucha.
    pub uid: u32,
}

impl Escucha {
    pub fn nueva(api: &'static Api, fuente: Obj, uid: u32, modelo: PathBuf, sensibilidad: u32) -> Self {
        let (entra, audio) = sync_channel(64);
        let mut e = Self::con(audio, uid, sensibilidad, move || Reconocedor::nuevo(&crate::carpeta().join("voz"), &modelo));
        e._toma = Some(Toma::nueva(api, fuente, entra));
        e
    }

    fn con<O: Oido>(audio: Receiver<Vec<f32>>, uid: u32, sens: u32, crear: impl FnOnce() -> Result<O, String> + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let (parar, sensibilidad) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(sens)));
        let (p, s) = (parar.clone(), sensibilidad.clone());
        let hilo = std::thread::Builder::new().name("voz".into()).spawn(move || match crear() {
            Ok(r) => {
                let _ = tx.send(Evento::Listo);
                trabajar(r, &audio, &tx, &p, &s);
            }
            Err(e) => drop(tx.send(Evento::Error(e))),
        });
        Self { _toma: None, parar, sensibilidad, rx, hilo: hilo.ok(), uid }
    }

    pub fn eventos(&self) -> Vec<Evento> {
        self.rx.try_iter().take(80).collect()
    }
}

impl Drop for Escucha {
    fn drop(&mut self) {
        self._toma = None;
        self.parar.store(true, Ordering::Relaxed);
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
    }
}

/// Lo que necesita el hilo de un reconocedor (las pruebas usan uno de mentira).
trait Oido {
    fn oir(&mut self, x: &[i16]) -> bool;
    fn parcial(&self) -> String;
    fn frase(&self, ya: bool) -> Option<Evento>;
}

impl Oido for Reconocedor {
    fn oir(&mut self, x: &[i16]) -> bool {
        Self::oir(self, x)
    }
    fn parcial(&self) -> String {
        Self::parcial(self)
    }
    fn frase(&self, ya: bool) -> Option<Evento> {
        Self::frase(self, ya)
    }
}

fn trabajar(mut r: impl Oido, audio: &Receiver<Vec<f32>>, tx: &Sender<Evento>, parar: &AtomicBool, sens: &AtomicU32) {
    const ESPERA: Duration = Duration::from_millis(200);
    let (mut muestreo, mut junto) = (Muestreo::nuevo(48_000), Vec::new());
    let mut antes: VecDeque<Vec<i16>> = VecDeque::new();
    let (mut despierto, mut callado, mut ultimo) = (false, 0., String::new());
    while !parar.load(Ordering::Relaxed) {
        match audio.recv_timeout(ESPERA) {
            Ok(x) => muestreo.pasar(&x, ganancia(sens.load(Ordering::Relaxed)), &mut junto),
            // Un video que termina o un audio por la red que se corta dejan de mandar: también es silencio.
            Err(RecvTimeoutError::Timeout) => junto.resize(junto.len() + (ESPERA.as_secs_f32() * HZ as f32) as usize, 0),
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if junto.len() < TROZO {
            continue;
        }
        let x = std::mem::take(&mut junto);
        let pico = x.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0) as f32 / 32768.;
        let _ = tx.send(Evento::Nivel(pico));
        if pico >= SILENCIO {
            callado = 0.;
            if !despierto {
                despierto = true;
                antes.drain(..).for_each(|a| _ = r.oir(&a));
            }
        } else if despierto {
            callado += x.len() as f32 / HZ as f32;
            if callado >= REPOSO {
                despierto = false;
                r.oir(&x);
                ultimo.clear();
                let _ = tx.send(r.frase(true).unwrap_or(Evento::Parcial(String::new())));
                continue;
            }
        }
        if !despierto {
            antes.push_back(x);
            if antes.len() > ANTES {
                antes.pop_front();
            }
        } else if r.oir(&x) {
            ultimo.clear();
            let _ = tx.send(r.frase(false).unwrap_or(Evento::Parcial(String::new())));
        } else {
            let p = r.parcial();
            if p != ultimo {
                ultimo.clone_from(&p);
                let _ = tx.send(Evento::Parcial(p));
            }
        }
    }
}

// -- lo que se dijo ---------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Frase {
    pub texto: String,
    /// Hora en que se dijo.
    pub hora: String,
    desde: f32,
    hasta: f32,
}

/// Estado de la escucha para la interfaz.
#[derive(Default)]
pub struct Sesion {
    pub escucha: Option<Escucha>,
    pub cargando: bool,
    pub nivel: f32,
    pub ahora: String,
    pub frases: Vec<Frase>,
    pub sugerencias: Sugerencias,
    /// Última vez que se oyó algo (para quitar los subtítulos en vivo).
    pub hablo: Option<Instant>,
}

impl Sesion {
    /// Guarda una frase. `false` si el reconocedor la repitió.
    pub fn anotar(&mut self, texto: &str, palabras: &[Palabra], hora: String) -> bool {
        let n = simple(texto);
        let repetida = |f: &Frase| {
            let v = simple(&f.texto);
            v == n || (n.len() > 12 && v.contains(&n))
        };
        if n.is_empty() || self.frases.iter().rev().take(2).any(repetida) {
            return false;
        }
        let (desde, hasta) = (palabras.first().map_or(0., |p| p.desde), palabras.last().map_or(0., |p| p.hasta));
        self.frases.push(Frase { texto: texto.into(), hora, desde, hasta });
        true
    }

    pub fn texto(&self) -> String {
        self.frases.iter().map(|f| f.texto.as_str()).collect::<Vec<_>>().join("\n")
    }

    pub fn srt(&self) -> String {
        let t = |s: f32| {
            let ms = (f64::from(s.max(0.)) * 1000.).round() as u64;
            format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
        };
        let una = |(i, f): (usize, &Frase)| format!("{}\n{} --> {}\n{}\n\n", i + 1, t(f.desde), t(f.hasta.max(f.desde + 0.5)), f.texto);
        self.frases.iter().enumerate().map(una).collect()
    }
}

/// Los últimos dos renglones de lo que se va diciendo.
pub fn renglones(t: &str, ancho: usize) -> String {
    let mut v: Vec<String> = Vec::new();
    for p in t.split_whitespace() {
        match v.last_mut() {
            Some(r) if r.chars().count() + 1 + p.chars().count() <= ancho => *r += &format!(" {p}"),
            _ => v.push(p.into()),
        }
    }
    v[v.len().saturating_sub(2)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn el_muestreo_conserva_la_duracion_y_no_salta() {
        let onda: Vec<f32> = (0..48_000).map(|i| (i as f32 * 440. * std::f32::consts::TAU / 48_000.).sin() * 0.9).collect();
        let (mut m, mut v) = (Muestreo::nuevo(48_000), Vec::new());
        onda.chunks(479).for_each(|t| m.pasar(t, 1., &mut v));
        assert!((v.len() as i32 - 16_000).abs() <= 1, "{}", v.len());
        let salto = v.windows(2).map(|p| (i32::from(p[1]) - i32::from(p[0])).abs()).max().unwrap();
        assert!(salto < 5300, "{salto}");
    }

    #[test]
    fn la_sensibilidad_del_medio_no_cambia_nada() {
        assert_eq!((ganancia(50), ganancia(100), ganancia(0)), (1., 4., 0.25));
    }

    /// Termina una frase cada 5 trozos.
    struct Falso(Arc<Mutex<Vec<usize>>>);

    impl Oido for Falso {
        fn oir(&mut self, x: &[i16]) -> bool {
            let mut v = self.0.lock().unwrap();
            v.push(x.len());
            v.len() % 5 == 0
        }
        fn parcial(&self) -> String {
            format!("oyendo {}", self.0.lock().unwrap().len())
        }
        fn frase(&self, _: bool) -> Option<Evento> {
            Some(Evento::Frase { texto: "juan tres dieciséis".into(), palabras: vec![], confianza: 1. })
        }
    }

    #[test]
    fn en_silencio_el_reconocedor_descansa_y_no_se_pierde_el_principio() {
        let (tx, rx) = sync_channel(200);
        let oidos = Arc::<Mutex<Vec<usize>>>::default();
        let o = oidos.clone();
        let e = Escucha::con(rx, 1, 50, move || Ok(Falso(o)));
        let trozo = |v: f32| vec![v; 2880]; // 60 ms
        (0..20).for_each(|_| tx.send(trozo(0.)).unwrap());
        (0..3).for_each(|_| tx.send(trozo(0.5)).unwrap());
        (0..20).for_each(|_| tx.send(trozo(0.)).unwrap());
        drop(tx);
        std::thread::sleep(Duration::from_millis(300));
        let v = e.eventos();
        let n = oidos.lock().unwrap().len();
        assert!((ANTES + 3..=ANTES + 3 + 15).contains(&n), "oyó {n} trozos de 43");
        assert!(v.contains(&Evento::Listo) && v.iter().any(|e| matches!(e, Evento::Frase { .. })));
    }

    #[test]
    fn si_el_sonido_se_corta_la_frase_igual_termina() {
        let (tx, rx) = sync_channel(10);
        let e = Escucha::con(rx, 1, 50, move || Ok(Falso(Arc::default())));
        (0..3).for_each(|_| tx.send(vec![0.5; 2880]).unwrap()); // y después nada, sin cerrar el canal
        std::thread::sleep(Duration::from_millis(1500));
        assert!(e.eventos().iter().any(|e| matches!(e, Evento::Frase { .. })));
        drop(tx);
    }

    #[test]
    fn no_repite_frases_y_arma_el_srt() {
        let mut s = Sesion::default();
        let p = |t: &str, d, h| vec![Palabra { texto: t.into(), desde: d, hasta: h }];
        assert!(s.anotar("hola a todos", &p("hola", 0., 1.5), "10:00".into()));
        assert!(!s.anotar("Hola a todos", &[], "10:01".into()));
        assert!(s.anotar("bienvenidos", &p("bienvenidos", 3., 3.1), "10:02".into()));
        assert_eq!(s.srt(), "1\n00:00:00,000 --> 00:00:01,500\nhola a todos\n\n2\n00:00:03,000 --> 00:00:03,500\nbienvenidos\n\n");
        assert_eq!(s.texto(), "hola a todos\nbienvenidos");
    }

    #[test]
    fn los_subtitulos_muestran_lo_ultimo() {
        assert_eq!(renglones("uno dos tres cuatro cinco seis", 10), "cuatro\ncinco seis");
        assert_eq!(renglones("uno dos", 10), "uno dos");
        assert_eq!(renglones("", 10), "");
    }

    #[test]
    fn un_modelo_danado_o_peligroso_no_se_instala() {
        use std::io::Write;
        let d = std::env::temp_dir().join(format!("adv-modelo-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(instalar_modelo(b"no es zip", &d).is_err());
        let arma = |n: &str| {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"x").unwrap();
            z.finish().unwrap().into_inner()
        };
        assert!(instalar_modelo(&arma("../fuera.txt"), &d).is_err());
        assert!(!d.parent().unwrap().join("fuera.txt").exists());
        assert!(instalar_modelo(&arma(&format!("{MODELO}/am/final.mdl")), &d).is_ok());
        std::fs::remove_dir_all(d).unwrap();
    }
}
