//! El estado del programa: inputs, escenas, overlays, mezclador, títulos y Biblia.
//! Con `motor: None` funciona igual pero sin video (sirve para ver la interfaz sin Windows y para las pruebas).

mod extras;
mod textos;
mod voces;

use crate::audio::{PISO, tras_fader};
use crate::biblia::{Biblia, Pasaje};
use crate::config::{Config, Guardado};
use crate::ffi::Obj;
use crate::idioma::t;
use crate::medios::{Lista, Subtitulos};
use crate::momentos::{Clase, Momentos};
use crate::motor::{Aparato, Aviso, EscenaObs, FuenteObs, Lugar, Motor, OVERLAYS, OverlayObs};
use crate::propiedades::Filtro;
use crate::remoto::Remoto;
use crate::tarjeta::Pincel;
use crate::tf;
use crate::voz::{Descarga, Sesion};
use crate::xair::Consola;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

pub use extras::{EFECTOS_AUDIO, Objetivo};

pub struct Tipo {
    /// Como se guarda en config.json.
    pub clave: &'static str,
    pub nombre: &'static str,
    /// Nombre con el que se numeran los nuevos.
    pub base: &'static str,
    /// Nombres internos de OBS, en orden de preferencia.
    obs: &'static [&'static str],
    pub video: bool,
    /// El ajuste que elige el aparato, si se elige de una lista.
    pub aparato: Option<&'static str>,
}

pub const TIPOS: [Tipo; 11] = [
    Tipo {
        clave: "camera",
        nombre: "Cámara o capturadora",
        base: "Cámara",
        obs: &["dshow_input"],
        video: true,
        aparato: Some("video_device_id"),
    },
    Tipo { clave: "screen", nombre: "Pantalla", base: "Pantalla", obs: &["monitor_capture"], video: true, aparato: Some("monitor_id") },
    Tipo {
        clave: "window",
        nombre: "Ventana de un programa",
        base: "Ventana",
        obs: &["window_capture"],
        video: true,
        aparato: Some("window"),
    },
    Tipo { clave: "image", nombre: "Imagen", base: "Imagen", obs: &["image_source"], video: true, aparato: None },
    Tipo { clave: "video", nombre: "Video", base: "Video", obs: &["ffmpeg_source"], video: true, aparato: None },
    Tipo { clave: "stream", nombre: "Stream por red", base: "Stream", obs: &["ffmpeg_source"], video: true, aparato: None },
    Tipo { clave: "text", nombre: "Texto", base: "Texto", obs: TEXTO, video: true, aparato: None },
    Tipo {
        clave: "mic",
        nombre: "Micrófono o consola",
        base: "Micrófono",
        obs: &["wasapi_input_capture"],
        video: false,
        aparato: Some("device_id"),
    },
    Tipo {
        clave: "desktop_audio",
        nombre: "Audio de la PC",
        base: "Audio PC",
        obs: &["wasapi_output_capture"],
        video: false,
        aparato: Some("device_id"),
    },
    Tipo { clave: "wifi", nombre: "Audio por WiFi", base: "WiFi", obs: &[crate::red_audio::TIPO], video: false, aparato: None },
    Tipo { clave: "color", nombre: "Color", base: "Color", obs: &["color_source_v3"], video: true, aparato: None },
];
const IMAGEN: &[&str] = &["image_source"];
const TEXTO: &[&str] = &["text_gdiplus_v3", "text_gdiplus_v2", "text_gdiplus"];

pub fn tipo(clave: &str) -> Option<&'static Tipo> {
    TIPOS.iter().find(|t| t.clave == clave)
}

/// Inputs internos del ADV en Python (Biblia, títulos...): aquí se hacen de otra manera.
const INTERNOS: [&str; 6] = ["Biblia (texto)", "Subtítulos (texto)", "Título (texto)", "Voz (texto)", "Título (fondo)", "Biblia (imagen)"];

pub struct Entrada {
    pub uid: u32,
    pub tipo: &'static Tipo,
    pub nombre: String,
    ajustes: Value,
    pub filtros: Vec<Filtro>,
    obs: Option<FuenteObs>,
    /// Puede sonar y su canal está en el mezclador.
    pub con_audio: bool,
    pub audio: bool,
    pub vol: f32,
    pub mudo: bool,
    pub solo: bool,
    pub mono: bool,
    /// Bit 0 = Master, 1 = A, 2 = B.
    pub rutas: u32,
    /// dB después del fader, con caída suave.
    pub nivel: f32,
}

impl Entrada {
    pub fn ajustes(&self) -> &Value {
        &self.ajustes
    }
}

pub struct Elemento {
    pub uid: u32,
    pub lugar: Lugar,
    pub visible: bool,
    bloqueado: bool,
    item: Obj,
}

pub struct Escena {
    pub uid: u32,
    pub nombre: String,
    /// De abajo hacia arriba.
    pub items: Vec<Elemento>,
    obs: Option<EscenaObs>,
}

/// Textos que el programa pone encima del video por su cuenta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Letrero {
    Biblia,
    Subtitulos,
    Titulo,
}

impl Letrero {
    /// Overlay que usa (los mismos que el ADV en Python).
    pub fn canal(self) -> usize {
        match self {
            Self::Biblia => 5,
            Self::Subtitulos => 6,
            Self::Titulo => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contenido {
    Entrada(u32),
    Letrero(Letrero),
}

#[derive(Debug, Clone, PartialEq)]
pub struct AjusteOverlay {
    pub pos: String,
    /// Ancho, en % de la pantalla.
    pub tam: f32,
    pub efecto: String,
    pub ms: u32,
    x: f32,
    y: f32,
}

impl Default for AjusteOverlay {
    fn default() -> Self {
        Self { pos: "full".into(), tam: 40.0, efecto: "fade".into(), ms: 500, x: 0.5, y: 0.85 }
    }
}

impl AjusteOverlay {
    fn de_json(a: &Value) -> Self {
        let d = Self::default();
        let num = |k: &str, v: f32, min: f32, max: f32| a[k].as_f64().map_or(v, |x| (x as f32).clamp(min, max));
        Self {
            pos: a["pos"].as_str().unwrap_or(&d.pos).into(),
            tam: num("size", d.tam, 5.0, 100.0),
            efecto: a["key"].as_str().unwrap_or(&d.efecto).into(),
            ms: num("ms", 500.0, 0.0, 5000.0) as u32,
            x: num("x", d.x, 0.0, 1.0),
            y: num("y", d.y, 0.0, 1.0),
        }
    }
}

/// Posiciones en una cuadrícula de 3 × 3.
pub const POSICIONES: [(&str, &str); 9] = [
    ("tl", "Arriba izquierda"),
    ("t", "Arriba"),
    ("tr", "Arriba derecha"),
    ("l", "Izquierda"),
    ("center", "Centro"),
    ("r", "Derecha"),
    ("bl", "Abajo izquierda"),
    ("b", "Abajo"),
    ("br", "Abajo derecha"),
];

#[derive(Default)]
pub struct Overlay {
    pub contenido: Option<Contenido>,
    pub activo: bool,
    pub ajuste: AjusteOverlay,
    obs: Option<OverlayObs>,
    puesto: Option<Lugar>,
}

/// Centro x, centro y, ancho y alto, en píxeles del lienzo.
pub type Caja = (f32, f32, f32, f32);

/// Cosas de OBS que se sueltan cuando las pantallas ya no las dibujan.
enum Suelta {
    Fuente(FuenteObs),
    Escena(EscenaObs),
}

/// Un pasaje largo repartido en páginas: texto y cita de cada una, la que se ve y cuándo toca la siguiente.
struct Paginas {
    lista: Vec<(String, String)>,
    i: usize,
    cambia: Instant,
}

/// La descarga del modelo de voz, en otro hilo.
pub struct Bajando {
    pub datos: Arc<Descarga>,
    fin: Receiver<Result<PathBuf, String>>,
}

pub struct Estudio {
    pub motor: Option<Motor>,
    pub cfg: Config,
    pub entradas: Vec<Entrada>,
    pub escenas: Vec<Escena>,
    pub overlays: [Overlay; OVERLAYS],
    pub previa: Option<u32>,
    pub en_vivo: Option<u32>,
    /// El input elegido de la escena en Vista previa (se puede mover).
    pub elegido: Option<u32>,
    pub escucha: bool,
    /// Master, A y B.
    pub mezclas: [f32; 3],
    /// La última vez que al motor casi no le alcanzó el tiempo para cada cuadro.
    justa: Option<Instant>,
    vueltas: u32,
    pub biblia: Option<Biblia>,
    pub pasaje: Option<Pasaje>,
    pub mostrados: Vec<Pasaje>,
    paginas: Option<Paginas>,
    /// Dibuja versículos y títulos. Se crea la primera vez que hace falta.
    pincel: Option<Pincel>,
    /// Las imágenes se alternan en dos archivos: con la misma ruta el motor no vuelve a leer.
    turno: [bool; 2],
    /// El título que se ve: nombre y cargo.
    titulo: (String, String),
    pub subtitulos: Subtitulos,
    pub lista: Lista,
    lista_desde: Option<Instant>,
    pub momentos: Momentos,
    pub voz: Sesion,
    pub bajando: Option<Bajando>,
    pub remoto: Option<Remoto>,
    pub consola: Option<Consola>,
    /// Lo último que pasó, para la barra de arriba, y si es un problema.
    pub mensaje: (String, bool),
    letreros: Vec<(Letrero, FuenteObs)>,
    basura: Vec<Suelta>,
    /// Inputs guardados que este programa todavía no sabe abrir: se conservan al guardar.
    sin_abrir: Vec<Value>,
    siguiente: u32,
    guarda: bool,
    sucio: Option<Instant>,
    /// Cambió la medida de los clips: hay que volver a encenderlos en cuanto cierren.
    reponer_clips: bool,
    /// Última vez que se miró cuánto espacio queda en el disco.
    disco: Instant,
    demo: Option<Demo>,
}

/// Sin motor: la grabación, la transmisión y los niveles son de mentira, para ver la interfaz.
#[derive(Default)]
struct Demo {
    graba: Option<Instant>,
    transmite: Option<Instant>,
    desde: Option<Instant>,
}

const LADO: f32 = 0.03; // margen de un overlay con el borde

/// Dónde poner algo de `medida` en una de las POSICIONES. Sin medida todavía, a pantalla completa.
fn lugar_en(pos: &str, pct: f32, lienzo: (f32, f32), medida: (f32, f32), xy: (f32, f32)) -> Lugar {
    let ((w, h), (sw, sh)) = (lienzo, medida);
    if pos == "full" || sw <= 0.0 || sh <= 0.0 {
        return Lugar::COMPLETA;
    }
    let k = (w * pct / 100.0 / sw).min(h / sh);
    let (iw, ih, m) = (sw * k, sh * k, w * LADO);
    let (x, y) = match pos {
        "custom" => (xy.0 * w, xy.1 * h),
        p => (
            if p.ends_with('l') {
                m + iw / 2.0
            } else if p.ends_with('r') && p != "center" {
                w - m - iw / 2.0
            } else {
                w / 2.0
            },
            if p.starts_with('t') {
                m + ih / 2.0
            } else if p.starts_with('b') {
                h - m - ih / 2.0
            } else {
                h / 2.0
            },
        ),
    };
    Lugar::Libre { x, y, sx: k, sy: k }
}

/// La letra más grande (hasta `max`) con la que el texto cabe en la caja.
fn letra(t: &str, caja: (f32, f32), max: u32) -> u32 {
    (20..=max)
        .rev()
        .find(|s| {
            let s = *s as f32;
            let cols = (caja.0 / (s * 0.56)).floor().max(1.0);
            let filas: f32 = t.lines().map(|l| (l.chars().count() as f32 / cols).ceil().max(1.0)).sum();
            filas * s * 1.4 <= caja.1
        })
        .unwrap_or(20)
}

fn ajustes_texto(t: &str, caja: (f32, f32), max: u32, fondo: u32) -> Value {
    json!({
        "text": t,
        "font": {"face": "Segoe UI", "size": letra(t, caja, max), "style": "Bold", "flags": 1},
        "color": 0xFFFF_FFFFu32, "opacity": 100, "bk_color": 0, "bk_opacity": fondo, "align": "center", "valign": "center",
        "extents": true, "extents_cx": caja.0, "extents_cy": caja.1, "extents_wrap": true,
    })
}

/// Ajustes de OBS para lo que se escribe o se elige al agregar.
pub fn ajustes_de(tipo: &Tipo, valor: &str) -> Value {
    match tipo.clave {
        "image" => json!({"file": valor}),
        "video" => json!({"local_file": valor, "is_local_file": true, "looping": false, "clear_on_media_end": false,
                          "restart_on_activate": false, "close_when_inactive": false}),
        "stream" => {
            let url = valor.trim();
            let url = if url.contains("://") { url.to_string() } else { format!("srt://{url}") };
            let opciones = if url.starts_with("rtsp://") { "rtsp_transport=tcp" } else { "" };
            json!({"is_local_file": false, "input": url, "buffering_mb": 2, "ffmpeg_options": opciones, "hw_decode": true,
                   "restart_on_activate": false, "close_when_inactive": false})
        }
        "wifi" => json!({"port": valor.trim().parse::<u16>().unwrap_or(crate::red_audio::PUERTO)}),
        "text" => ajustes_texto(valor, (1600.0, 260.0), 90, 65),
        "color" => json!({"color": valor.parse::<u32>().unwrap_or(0xFF00_0000), "width": 1920, "height": 1080}),
        _ => tipo.aparato.map_or(json!({}), |p| json!({p: valor})),
    }
}

impl Estudio {
    /// `guarda`: escribir los cambios en el disco.
    pub fn nuevo(motor: Option<Motor>, g: Guardado, guarda: bool) -> Self {
        let demo = motor.is_none().then(Demo::default);
        let mut e = Self {
            motor,
            cfg: g.cfg,
            entradas: Vec::new(),
            escenas: Vec::new(),
            overlays: Default::default(),
            previa: None,
            en_vivo: None,
            elegido: None,
            escucha: false,
            mezclas: [PISO; 3],
            justa: None,
            vueltas: 0,
            biblia: None,
            pasaje: None,
            mostrados: Vec::new(),
            paginas: None,
            pincel: None,
            turno: [false; 2],
            titulo: Default::default(),
            subtitulos: Subtitulos::default(),
            lista: Lista::default(),
            lista_desde: None,
            momentos: Momentos::default(),
            voz: Sesion::default(),
            bajando: None,
            remoto: None,
            consola: None,
            mensaje: (t("Listo").into(), false),
            letreros: Vec::new(),
            basura: Vec::new(),
            sin_abrir: Vec::new(),
            siguiente: 1,
            guarda,
            sucio: None,
            reponer_clips: false,
            disco: Instant::now(),
            demo,
        };
        e.restaurar(&g.inputs);
        e.sucio = None;
        e
    }

    pub fn avisar(&mut self, t: impl Into<String>, problema: bool) {
        self.mensaje = (t.into(), problema);
    }

    fn uid(&mut self) -> u32 {
        self.siguiente += 1;
        self.siguiente - 1
    }

    pub fn entrada(&self, uid: u32) -> Option<&Entrada> {
        self.entradas.iter().find(|e| e.uid == uid)
    }

    fn entrada_mut(&mut self, uid: u32) -> Option<&mut Entrada> {
        self.entradas.iter_mut().find(|e| e.uid == uid)
    }

    pub fn escena(&self, uid: Option<u32>) -> Option<&Escena> {
        self.escenas.iter().find(|e| Some(e.uid) == uid)
    }

    fn escena_mut(&mut self, uid: Option<u32>) -> Option<&mut Escena> {
        self.escenas.iter_mut().find(|e| Some(e.uid) == uid)
    }

    /// Lo que dibuja la Vista previa (NULL si no hay nada).
    pub fn puntero_previa(&self) -> Obj {
        self.escena(self.previa).and_then(|e| e.obs.as_ref()).map_or(null_mut(), |o| o.salida)
    }

    /// Una escena completa, para el Multiview.
    pub fn puntero_escena(&self, uid: u32) -> Obj {
        self.escena(Some(uid)).and_then(|e| e.obs.as_ref()).map_or(null_mut(), |o| o.salida)
    }

    /// Lo que dibuja la miniatura de un input.
    pub fn puntero(&self, uid: u32) -> Obj {
        self.entrada(uid).and_then(|e| e.obs.as_ref()).map_or(null_mut(), |o| o.salida)
    }

    fn fuente(&self, uid: u32) -> Obj {
        self.entrada(uid).and_then(|e| e.obs.as_ref()).map_or(null_mut(), |o| o.fuente)
    }

    // -- inputs -------------------------------------------------------------------

    pub fn aparatos(&self, t: &Tipo) -> Vec<Aparato> {
        match (&self.motor, t.aparato) {
            (Some(m), Some(p)) => m.aparatos(t.obs[0], p),
            _ => Vec::new(),
        }
    }

    fn crear_entrada(&mut self, t: &'static Tipo, nombre: &str, ajustes: Value) -> Result<u32, String> {
        let nombre = match nombre.trim() {
            "" => (1..)
                .map(|n| format!("{} {n}", crate::idioma::t(t.base)))
                .find(|n| self.entradas.iter().all(|e| e.nombre != *n))
                .unwrap_or_default(),
            n => n.to_string(),
        };
        let canales: Vec<u32> = self.entradas.iter().filter_map(|e| e.obs.as_ref()).map(FuenteObs::canal).collect();
        let obs = match &mut self.motor {
            Some(m) => Some(m.abrir(t.obs, &nombre, &ajustes, t.video, &canales)?),
            None => None,
        };
        let con_audio = obs.as_ref().map_or(!t.video || t.clave == "video", |o| o.medidor.is_some());
        let uid = self.uid();
        self.entradas.push(Entrada {
            uid,
            tipo: t,
            nombre,
            ajustes,
            filtros: Vec::new(),
            obs,
            con_audio,
            audio: con_audio,
            vol: 1.0,
            mudo: false,
            solo: false,
            mono: false,
            rutas: 1,
            nivel: PISO,
        });
        self.aplicar_audio(uid);
        Ok(uid)
    }

    /// Agrega un input y, si es de video, lo pone en la escena de Vista previa.
    pub fn agregar(&mut self, t: &'static Tipo, nombre: &str, ajustes: Value) -> Option<u32> {
        match self.crear_entrada(t, nombre, ajustes) {
            Ok(uid) => {
                let n = self.entrada(uid).map_or(String::new(), |e| e.nombre.clone());
                if t.video {
                    self.poner_en_escena(self.previa, uid);
                }
                self.avisar(tf!("{} agregado", n), false);
                self.cambio();
                Some(uid)
            }
            Err(e) => {
                self.avisar(e, true);
                None
            }
        }
    }

    pub fn renombrar(&mut self, uid: u32, n: &str) {
        if let Some(e) = self.entrada_mut(uid).filter(|_| !n.trim().is_empty()) {
            e.nombre = n.trim().into();
            self.cambio();
        }
    }

    /// Vuelve a abrir el aparato o la dirección: recupera una cámara que se desconectó.
    pub fn reconectar(&mut self, uid: u32) {
        if let Some((m, e)) = self.motor.as_ref().zip(self.entrada(uid))
            && let Some(o) = &e.obs
        {
            m.actualizar(o.fuente, &e.ajustes);
        }
        self.avisar(t("Conectando de nuevo"), false);
    }

    /// Una cámara o dirección de red que todavía no entrega imagen.
    pub fn sin_senal(&self, e: &Entrada) -> bool {
        ["camera", "stream"].contains(&e.tipo.clave) && self.motor.is_some() && self.medida(e.uid).0 <= 0.0
    }

    pub fn esta_al_aire(&self, uid: u32) -> bool {
        self.escena(self.en_vivo).is_some_and(|s| s.items.iter().any(|i| i.uid == uid && i.visible))
            || self.overlays.iter().any(|o| o.activo && o.contenido == Some(Contenido::Entrada(uid)))
    }

    /// Cierra un input y lo saca de todas las escenas y overlays.
    pub fn eliminar(&mut self, uid: u32) {
        if self.esta_al_aire(uid) {
            return self.avisar(t("Ese input está al aire. Cambia a otra escena antes de quitarlo"), true);
        }
        for s in 0..self.escenas.len() {
            let escena = self.escenas[s].uid;
            self.sacar_de_escena(escena, uid);
        }
        for n in 0..OVERLAYS {
            if self.overlays[n].contenido == Some(Contenido::Entrada(uid)) {
                self.vaciar_overlay(n);
            }
        }
        if self.voz.escucha.as_ref().is_some_and(|v| v.uid == uid) {
            self.callar_voz();
        }
        if let Some(i) = self.entradas.iter().position(|e| e.uid == uid) {
            let mut e = self.entradas.remove(i);
            self.soltar_filtros(&mut e);
            self.basura.extend(e.obs.map(Suelta::Fuente));
            self.avisar(tf!("{} eliminado", e.nombre), false);
        }
        self.monitoreo();
        self.cambio();
    }

    /// Suelta lo quitado. Se llama cuando las pantallas ya no lo dibujan.
    pub fn limpiar(&mut self) {
        let basura = std::mem::take(&mut self.basura);
        if let Some(m) = &self.motor {
            for b in basura {
                match b {
                    Suelta::Fuente(f) => m.cerrar(f),
                    Suelta::Escena(e) => m.cerrar_escena(e),
                }
            }
        }
    }

    // -- escenas --------------------------------------------------------------------

    pub fn nueva_escena(&mut self, nombre: &str) -> u32 {
        let uid = self.uid();
        let nombre = match nombre.trim() {
            "" => (1..).map(|n| tf!("Escena {}", n)).find(|n| self.escenas.iter().all(|e| e.nombre != *n)).unwrap_or_default(),
            n => n.to_string(),
        };
        let obs = self.motor.as_mut().map(Motor::crear_escena);
        self.escenas.push(Escena { uid, nombre, items: Vec::new(), obs });
        self.cambio();
        uid
    }

    pub fn renombrar_escena(&mut self, uid: u32, n: &str) {
        if let Some(e) = self.escena_mut(Some(uid)).filter(|_| !n.trim().is_empty()) {
            e.nombre = n.trim().into();
            self.cambio();
        }
    }

    pub fn subir_escena(&mut self, uid: u32) {
        if let Some(i) = self.escenas.iter().position(|e| e.uid == uid).filter(|i| *i > 0) {
            self.escenas.swap(i, i - 1);
            self.cambio();
        }
    }

    pub fn duplicar_escena(&mut self, uid: u32) {
        let Some(s) = self.escena(Some(uid)) else { return };
        let (nombre, items) = (tf!("{} copia", s.nombre), s.items.iter().map(|i| (i.uid, i.lugar, i.visible)).collect::<Vec<_>>());
        let nueva = self.nueva_escena(&nombre);
        for (u, l, v) in items {
            self.poner(nueva, u, l, v, false);
        }
        self.ver(nueva);
    }

    pub fn eliminar_escena(&mut self, uid: u32) {
        if self.en_vivo == Some(uid) {
            return self.avisar(t("Esa escena está en vivo. Cambia a otra antes de quitarla"), true);
        }
        let Some(i) = self.escenas.iter().position(|e| e.uid == uid) else { return };
        let s = self.escenas.remove(i);
        self.basura.extend(s.obs.map(Suelta::Escena));
        if self.previa == Some(uid) {
            self.previa = self.en_vivo;
            self.elegido = None;
        }
        self.avisar(tf!("{} eliminada", s.nombre), false);
        self.cambio();
    }

    /// Lleva una escena a Vista previa.
    pub fn ver(&mut self, uid: u32) {
        if self.escena(Some(uid)).is_some() {
            self.previa = Some(uid);
            self.elegido = None;
        }
    }

    /// La primera fuente entra a pantalla completa; las demás, a la mitad y en el centro.
    pub fn poner_en_escena(&mut self, escena: Option<u32>, uid: u32) {
        let Some(s) = self.escena(escena) else { return };
        if s.items.iter().any(|i| i.uid == uid) {
            return self.avisar(t("Ese input ya está en esta escena"), true);
        }
        let lugar = if s.items.is_empty() { Lugar::COMPLETA } else { Lugar::Ajustada { pct: 50.0, x: 0.0, y: 0.0 } };
        let escena = s.uid;
        self.poner(escena, uid, lugar, true, false);
        self.elegido = Some(uid);
        self.monitoreo();
        self.cambio();
    }

    fn poner(&mut self, escena: u32, uid: u32, lugar: Lugar, visible: bool, bloqueado: bool) {
        let fuente = self.fuente(uid);
        let item = match (&self.motor, self.escena(Some(escena)).and_then(|s| s.obs)) {
            (Some(m), Some(o)) if !fuente.is_null() => {
                let i = m.poner(o, fuente);
                m.colocar(i, lugar);
                m.visible(i, visible);
                i
            }
            _ => null_mut(),
        };
        if let Some(s) = self.escena_mut(Some(escena)) {
            s.items.push(Elemento { uid, lugar, visible, bloqueado, item });
        }
    }

    pub fn sacar_de_escena(&mut self, escena: u32, uid: u32) {
        let Some(s) = self.escenas.iter_mut().find(|s| s.uid == escena) else { return };
        let Some(i) = s.items.iter().position(|i| i.uid == uid) else { return };
        let e = s.items.remove(i);
        if let Some(m) = self.motor.as_ref().filter(|_| !e.item.is_null()) {
            m.sacar(e.item);
        }
        if self.elegido == Some(uid) {
            self.elegido = None;
        }
        self.monitoreo();
        self.cambio();
    }

    /// Cambia algo de un input dentro de la escena de Vista previa y lo aplica.
    pub fn editar(&mut self, uid: u32, f: impl FnOnce(&mut Elemento)) {
        let previa = self.previa;
        let Some(s) = self.escenas.iter_mut().find(|s| Some(s.uid) == previa) else { return };
        let Some(i) = s.items.iter_mut().find(|i| i.uid == uid) else { return };
        f(i);
        if let Some(m) = self.motor.as_ref().filter(|_| !i.item.is_null()) {
            m.colocar(i.item, i.lugar);
            m.visible(i.item, i.visible);
        }
        self.monitoreo();
        self.cambio();
    }

    pub fn posicion(&mut self, uid: u32, pos: &str, pct: f32) {
        let (lienzo, medida) = (self.lienzo(), self.medida(uid));
        self.editar(uid, |i| i.lugar = lugar_en(pos, pct, lienzo, medida, (0.5, 0.5)));
    }

    /// Sube (+1) o baja (-1) una capa.
    pub fn capa(&mut self, uid: u32, delta: isize) {
        let previa = self.previa;
        let Some(s) = self.escenas.iter_mut().find(|s| Some(s.uid) == previa) else { return };
        let Some(i) = s.items.iter().position(|i| i.uid == uid) else { return };
        let j = i.saturating_add_signed(delta).min(s.items.len() - 1);
        let e = s.items.remove(i);
        s.items.insert(j, e);
        if let Some(m) = &self.motor {
            s.items.iter().enumerate().filter(|(_, i)| !i.item.is_null()).for_each(|(n, i)| m.orden(i.item, n));
        }
        self.cambio();
    }

    pub fn lienzo(&self) -> (f32, f32) {
        let c = self.motor.as_ref().map_or(&self.cfg, |m| &m.cfg);
        (c.ancho as f32, c.alto as f32)
    }

    fn medida(&self, uid: u32) -> (f32, f32) {
        let f = self.fuente(uid);
        self.motor.as_ref().filter(|_| !f.is_null()).map_or((1920.0, 1080.0), |m| m.medida(f))
    }

    /// (centro x, centro y, ancho, alto) de lo que se ve, en píxeles del lienzo.
    fn caja(&self, i: &Elemento) -> Option<Caja> {
        let ((w, h), (sw, sh)) = (self.lienzo(), self.medida(i.uid));
        (sw > 0.0 && sh > 0.0).then(|| match i.lugar {
            Lugar::Libre { x, y, sx, sy } => (x, y, sw * sx, sh * sy),
            Lugar::Ajustada { pct, x, y } => {
                let k = (w / sw).min(h / sh) * pct / 100.0;
                (w / 2.0 + x, h / 2.0 + y, sw * k, sh * k)
            }
        })
    }

    /// El recuadro del input elegido: (centro x, centro y, ancho, alto) en píxeles del lienzo.
    pub fn marco(&self) -> Option<Caja> {
        let s = self.escena(self.previa)?;
        s.items.iter().find(|i| Some(i.uid) == self.elegido && i.visible).and_then(|i| self.caja(i))
    }

    /// Si hay una esquina del elegido cerca del punto: su lugar y su recuadro de ahora, y qué esquina es.
    pub fn esquina(&self, x: f32, y: f32, margen: f32) -> Option<(Lugar, Caja, (f32, f32))> {
        let caja = self.marco()?;
        let i = self.escena(self.previa)?.items.iter().find(|i| Some(i.uid) == self.elegido && !i.bloqueado)?;
        let lado = [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)]
            .into_iter()
            .find(|(a, b)| (caja.0 + a * caja.2 / 2. - x).abs() <= margen && (caja.1 + b * caja.3 / 2. - y).abs() <= margen)?;
        Some((i.lugar, caja, lado))
    }

    /// Lleva una esquina a un punto sin deformar; la esquina contraria no se mueve.
    pub fn estirar(&mut self, lugar: Lugar, (cx, cy, w, h): Caja, (a, b): (f32, f32), (x, y): (f32, f32)) {
        let Some(uid) = self.elegido else { return };
        let fija = (cx - a * w / 2., cy - b * h / 2.);
        let k = ((x - fija.0) * a / w).max((y - fija.1) * b / h).max(24. / w);
        let (dx, dy) = (fija.0 + a * w * k / 2. - cx, fija.1 + b * h * k / 2. - cy);
        self.editar(uid, |i| {
            i.lugar = match lugar {
                Lugar::Libre { x, y, sx, sy } => Lugar::Libre { x: x + dx, y: y + dy, sx: sx * k, sy: sy * k },
                Lugar::Ajustada { pct, x, y } => Lugar::Ajustada { pct: pct * k, x: x + dx, y: y + dy },
            }
        });
    }

    /// Elige el input de más arriba bajo un punto de la Vista previa (en píxeles del lienzo).
    pub fn tocar(&mut self, x: f32, y: f32) -> bool {
        let hay = self.escena(self.previa).and_then(|s| {
            s.items
                .iter()
                .rev()
                .filter(|i| i.visible && !i.bloqueado)
                .find(|i| self.caja(i).is_some_and(|(cx, cy, w, h)| (x - cx).abs() <= w / 2.0 && (y - cy).abs() <= h / 2.0))
        });
        self.elegido = hay.map(|i| i.uid);
        self.elegido.is_some()
    }

    pub fn mover(&mut self, dx: f32, dy: f32) {
        let Some(uid) = self.elegido else { return };
        self.editar(uid, |i| match &mut i.lugar {
            Lugar::Libre { x, y, .. } | Lugar::Ajustada { x, y, .. } => (*x, *y) = (*x + dx, *y + dy),
        });
    }

    pub fn escalar(&mut self, k: f32) {
        let Some(uid) = self.elegido else { return };
        self.editar(uid, |i| match &mut i.lugar {
            Lugar::Libre { sx, sy, .. } if (0.01..=20.0).contains(&(*sx * k)) => (*sx, *sy) = (*sx * k, *sy * k),
            Lugar::Libre { .. } => {}
            Lugar::Ajustada { pct, .. } => *pct = (*pct * k).clamp(5.0, 500.0),
        });
    }

    // -- En vivo ------------------------------------------------------------------------

    fn mandar(&mut self, uid: u32, efecto: &str) -> bool {
        let ms = self.cfg.transicion_ms;
        match (self.escenas.iter().find(|e| e.uid == uid).and_then(|e| e.obs), &mut self.motor) {
            (Some(o), Some(m)) => m.pasar(o.salida, efecto, ms),
            _ => true,
        }
    }

    /// Lo de Vista previa pasa a En vivo, y lo que estaba En vivo vuelve a Vista previa.
    pub fn pasar(&mut self, efecto: &str) {
        let Some(uid) = self.previa.filter(|p| Some(*p) != self.en_vivo) else {
            return self.avisar(t("Esa escena ya está en vivo. Elige otra"), true);
        };
        if !self.mandar(uid, efecto) {
            return self.avisar(t("Espera a que termine la transición"), true);
        }
        self.previa = self.en_vivo.replace(uid).or(Some(uid));
        self.elegido = None;
        self.monitoreo();
        let n = self.escena(Some(uid)).map_or(String::new(), |e| e.nombre.clone());
        self.momento(Clase::Escena, &n);
        self.avisar(tf!("{} en vivo", n), false);
    }

    // -- overlays --------------------------------------------------------------------------

    fn fuente_de(&self, c: Contenido) -> Obj {
        match c {
            Contenido::Entrada(u) => self.fuente(u),
            Contenido::Letrero(l) => self.letreros.iter().find(|x| x.0 == l).map_or(null_mut(), |x| x.1.fuente),
        }
    }

    pub fn nombre_overlay(&self, n: usize) -> Option<String> {
        Some(match self.overlays[n].contenido? {
            Contenido::Entrada(u) => self.entrada(u)?.nombre.clone(),
            Contenido::Letrero(Letrero::Biblia) => t("Biblia").into(),
            Contenido::Letrero(Letrero::Subtitulos) => t("Subtítulos").into(),
            Contenido::Letrero(Letrero::Titulo) => t("Título").into(),
        })
    }

    pub fn vaciar_overlay(&mut self, n: usize) {
        let o = &mut self.overlays[n];
        (o.contenido, o.activo, o.puesto) = (None, false, None);
        if let (Some(m), Some(obs)) = (&self.motor, o.obs.take()) {
            m.cerrar_overlay(n, obs);
        }
        self.monitoreo();
        self.cambio();
    }

    pub fn asignar_overlay(&mut self, n: usize, c: Contenido) {
        if self.overlays[n].contenido == Some(c) {
            return;
        }
        self.vaciar_overlay(n);
        let (f, efecto) = (self.fuente_de(c), self.overlays[n].ajuste.efecto.clone());
        if let Some(m) = self.motor.as_mut().filter(|_| !f.is_null()) {
            match m.abrir_overlay(n, f, &efecto) {
                Ok(o) => self.overlays[n].obs = Some(o),
                Err(e) => return self.avisar(e, true),
            }
        }
        self.overlays[n].contenido = Some(c);
        self.acomodar_overlays();
        self.cambio();
    }

    /// Muestra u oculta un overlay. `false` si está vacío.
    pub fn alternar_overlay(&mut self, n: usize) -> bool {
        if self.overlays[n].contenido.is_none() {
            return false;
        }
        self.overlays[n].activo = !self.overlays[n].activo;
        self.acomodar_overlays();
        let o = &self.overlays[n];
        if let (Some(m), Some(obs)) = (&self.motor, &o.obs) {
            m.mostrar_overlay(obs, o.activo, &o.ajuste.efecto, o.ajuste.ms);
        }
        self.monitoreo();
        true
    }

    /// Cambia los ajustes de un overlay. Si cambia el efecto, se vuelve a crear.
    pub fn ajustar_overlay(&mut self, n: usize, f: impl FnOnce(&mut AjusteOverlay)) {
        let antes = self.overlays[n].ajuste.efecto.clone();
        f(&mut self.overlays[n].ajuste);
        if antes != self.overlays[n].ajuste.efecto
            && let Some(c) = self.overlays[n].contenido
        {
            let activo = self.overlays[n].activo;
            self.vaciar_overlay(n);
            self.asignar_overlay(n, c);
            if activo {
                self.alternar_overlay(n);
            }
        }
        self.acomodar_overlays();
        self.cambio();
    }

    /// Las cámaras, los videos y los textos conocen su tamaño tarde: se vuelve a acomodar cuando cambia.
    fn acomodar_overlays(&mut self) {
        let lienzo = self.lienzo();
        for n in 0..OVERLAYS {
            let Some(f) = self.overlays[n].contenido.map(|c| self.fuente_de(c)).filter(|f| !f.is_null()) else { continue };
            let o = &mut self.overlays[n];
            let (Some(m), Some(obs)) = (&self.motor, &o.obs) else { continue };
            let a = &o.ajuste;
            let l = lugar_en(&a.pos, a.tam, lienzo, m.medida(f), (a.x, a.y));
            if o.puesto != Some(l) {
                m.colocar_overlay(obs, l);
                o.puesto = Some(l);
            }
        }
    }

    // -- mezclador ------------------------------------------------------------------------------

    fn aplicar_audio(&mut self, uid: u32) {
        let maestro = self.cfg.maestro;
        let (Some(m), Some(e)) = (&self.motor, self.entradas.iter().find(|e| e.uid == uid)) else { return };
        let Some(o) = e.obs.as_ref().filter(|_| e.con_audio) else { return };
        m.volumen(o.fuente, e.vol * maestro, e.mudo || !e.audio);
        m.rutas(o.fuente, if e.audio { e.rutas } else { 0 });
        m.mono(o.fuente, e.mono);
    }

    /// Cambia algo del canal de un input (volumen, silencio, mezclas...) y lo aplica.
    pub fn canal(&mut self, uid: u32, f: impl FnOnce(&mut Entrada)) {
        if let Some(e) = self.entrada_mut(uid) {
            f(e);
            self.aplicar_audio(uid);
            self.monitoreo();
            self.cambio();
        }
    }

    pub fn maestro(&mut self, v: f32) {
        self.cfg.maestro = v;
        for uid in self.entradas.iter().map(|e| e.uid).collect::<Vec<_>>() {
            self.aplicar_audio(uid);
        }
        self.cambio();
    }

    pub fn escuchar(&mut self) {
        self.escucha = !self.escucha;
        self.monitoreo();
    }

    /// Lo que se oye es lo que sale; con algún Solo encendido, solo esos canales.
    fn monitoreo(&mut self) {
        let Some(m) = &self.motor else { return };
        let hay_solo = self.entradas.iter().any(|e| e.solo && e.audio);
        for e in self.entradas.iter().filter(|e| e.con_audio) {
            let sale = !e.tipo.video || self.esta_al_aire(e.uid);
            let si = e.audio && if hay_solo { e.solo } else { self.escucha && sale && !e.mudo };
            if let Some(o) = &e.obs {
                m.escuchar(o.fuente, si);
            }
        }
    }

    /// Lee los medidores. `true` si alguno cambió lo suficiente para volver a pintar.
    fn niveles(&mut self) -> bool {
        let caer = |antes: f32, ahora: f32| if ahora >= antes { ahora } else { (antes - 1.6).max(ahora) };
        let (maestro, mut cambio) = (self.cfg.maestro, false);
        let demo = self.demo.as_ref().and_then(|d| d.desde).map(|t| t.elapsed().as_secs_f32());
        for (i, e) in self.entradas.iter_mut().enumerate().filter(|(_, e)| e.audio) {
            let crudo = match (&e.obs, demo) {
                (Some(o), _) => o.medidor.as_ref().map_or(PISO, |m| m.leer()),
                (None, Some(t)) => -14.0 + 7.0 * (t * (2.1 + i as f32 * 0.7)).sin() + 4.0 * (t * 9.0 + i as f32).sin(),
                _ => PISO,
            };
            let n = caer(e.nivel, tras_fader(crudo, if e.mudo { 0.0 } else { e.vol * maestro }));
            cambio |= (n - e.nivel).abs() > 0.3 && n.max(e.nivel) > -60.0;
            e.nivel = n;
        }
        for b in 0..3 {
            let crudo = match &self.motor {
                Some(m) => m.mezclas.get(b).map_or(PISO, |m| m.leer()),
                None => self.entradas.iter().filter(|e| e.audio && e.rutas >> b & 1 == 1).map(|e| e.nivel).fold(PISO, f32::max),
            };
            let n = caer(self.mezclas[b], crudo);
            cambio |= (n - self.mezclas[b]).abs() > 0.3 && n.max(self.mezclas[b]) > -60.0;
            self.mezclas[b] = n;
        }
        // Si la PC va justa primero va el video: por un rato los medidores se pintan cuatro veces menos.
        if self.motor.as_ref().is_some_and(|m| m.fps().1 * f64::from(m.cfg.fps) > 800.0) {
            self.justa = Some(Instant::now());
        }
        self.vueltas = self.vueltas.wrapping_add(1);
        cambio && (self.vueltas.is_multiple_of(4) || self.justa.is_none_or(|t| t.elapsed() > Duration::from_secs(10)))
    }

    // -- videos -------------------------------------------------------------------------------------

    /// El video de la escena en Vista previa: el elegido o el primero que se ve.
    pub fn reproductor(&self) -> Option<&Entrada> {
        let s = self.escena(self.previa)?;
        let es = |u: u32| self.entrada(u).filter(|e| e.tipo.clave == "video");
        let elegido = self.elegido.filter(|u| s.items.iter().any(|i| i.uid == *u)).and_then(es);
        elegido.or_else(|| s.items.iter().filter(|i| i.visible).find_map(|i| es(i.uid)))
    }

    /// (segundo, duración, en pausa)
    pub fn tiempo_video(&self, e: &Entrada) -> (f64, f64, bool) {
        self.motor.as_ref().zip(e.obs.as_ref()).map_or((62.0, 184.0, false), |(m, o)| m.video(o.fuente))
    }

    pub fn video_pausa(&self) {
        if let Some((e, (m, o))) = self.reproductor().and_then(|e| Some((e, self.motor.as_ref().zip(e.obs.as_ref())?))) {
            m.video_pausa(o.fuente, !self.tiempo_video(e).2);
        }
    }

    pub fn video_reiniciar(&self) {
        if let Some((m, o)) = self.reproductor().and_then(|e| self.motor.as_ref().zip(e.obs.as_ref())) {
            m.video_reiniciar(o.fuente);
        }
    }

    pub fn video_ir(&self, parte: f32) {
        if let Some((e, (m, o))) = self.reproductor().and_then(|e| Some((e, self.motor.as_ref().zip(e.obs.as_ref())?))) {
            m.video_ir(o.fuente, self.tiempo_video(e).1 * f64::from(parte));
        }
    }

    // -- grabar y transmitir --------------------------------------------------------------------------

    pub fn grabando(&self) -> Option<Duration> {
        self.motor.as_ref().map_or_else(|| self.demo.as_ref()?.graba.map(|t| t.elapsed()), Motor::grabando)
    }

    pub fn transmitiendo(&self) -> Option<Duration> {
        self.motor.as_ref().map_or_else(|| self.demo.as_ref()?.transmite.map(|t| t.elapsed()), Motor::transmitiendo)
    }

    pub fn cerrando_archivo(&self) -> bool {
        self.motor.as_ref().is_some_and(Motor::cerrando_archivo)
    }

    pub fn grabar_o_parar(&mut self) {
        let Some(m) = self.motor.as_mut() else {
            if let Some(d) = &mut self.demo {
                d.graba = d.graba.map_or(Some(Instant::now()), |_| None);
            }
            return if self.grabando().is_some() { self.empezar_momentos(true) } else { self.atender_clips() };
        };
        if m.grabando().is_some() {
            m.parar_grabacion();
            self.atender_clips();
            return self.avisar(t("Guardando la grabación"), false);
        }
        m.cfg = ajustes_en_uso(&m.cfg, &self.cfg);
        let ruta = nombre_de_archivo(&self.cfg.carpeta, &chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string());
        match m.grabar(ruta.clone()) {
            Ok(()) => {
                self.avisar(tf!("Grabando en {}", ruta.display()), false);
                self.empezar_momentos(true);
            }
            Err(e) => self.avisar(e, true),
        }
    }

    pub fn transmitir(&mut self) {
        let Some(m) = self.motor.as_mut() else {
            if let Some(d) = &mut self.demo {
                d.transmite = Some(Instant::now());
            }
            return self.empezar_momentos(false);
        };
        m.cfg = ajustes_en_uso(&m.cfg, &self.cfg);
        let destinos = self.cfg.destinos();
        match m.transmitir(&destinos) {
            Ok(problemas) => match problemas.first() {
                Some(e) => self.avisar(tf!("Transmitiendo a un solo destino. El otro no arrancó: {}", e), true),
                None => self.avisar(t("Conectando con el servidor"), false),
            },
            Err(e) => self.avisar(e, true),
        }
    }

    pub fn parar_transmision(&mut self) {
        match (&mut self.motor, &mut self.demo) {
            (Some(m), _) => m.parar_transmision(),
            (_, Some(d)) => d.transmite = None,
            _ => {}
        }
        self.atender_clips();
    }

    /// Varias veces por segundo. Devuelve `true` si hay que volver a pintar.
    pub fn revisar(&mut self) -> bool {
        self.acomodar_overlays();
        let mut pintar = self.niveles();
        if self.sucio.is_some_and(|t| t.elapsed() > Duration::from_secs(1)) {
            self.guardar();
        }
        pintar |= self.pasar_pagina();
        pintar |= self.atender_subtitulos();
        pintar |= self.atender_lista();
        pintar |= self.atender_voz();
        pintar |= self.atender_remoto();
        pintar |= self.vigilar();
        if self.reponer_clips && !self.motor.as_ref().is_some_and(Motor::repeticion_ocupada) {
            self.reponer_clips = false;
            self.atender_clips();
        }
        let aviso = self.motor.as_mut().and_then(Motor::revisar);
        match aviso {
            Some(Aviso::Guardada(r)) => {
                let extra = if self.guardar_capitulos(&r) { t(" con sus capítulos") } else { "" };
                self.avisar(tf!("Grabación guardada en {}{}", r.display(), extra), false);
            }
            Some(Aviso::AlAire) => {
                self.empezar_momentos(false);
                self.avisar(t("La transmisión está al aire"), false);
            }
            Some(Aviso::TransmisionTerminada) => self.avisar(t("Transmisión terminada"), false),
            Some(Aviso::GrabacionCortada(e) | Aviso::TransmisionCortada(e) | Aviso::ClipFallo(e)) => self.avisar(e, true),
            Some(Aviso::Clip(r)) => {
                self.momento(Clase::Clip, &r.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()));
                self.avisar(tf!("Clip guardado en {}", r.display()), false);
            }
            None => return pintar,
        }
        self.atender_clips();
        true
    }

    /// Avisa si se acaba el disco o si la tarjeta gráfica no pudo codificar.
    fn vigilar(&mut self) -> bool {
        const POCO: f64 = 3.0;
        if self.motor.as_mut().is_some_and(|m| std::mem::take(&mut m.sin_gpu)) {
            self.avisar(t("La tarjeta gráfica no pudo con el video. Se está usando el procesador"), true);
            return true;
        }
        if self.grabando().is_none() || self.disco.elapsed() < Duration::from_secs(20) {
            return false;
        }
        self.disco = Instant::now();
        let gb = crate::config::espacio_libre(&self.cfg.carpeta).map(|b| b as f64 / 1e9).filter(|g| *g < POCO);
        if let Some(g) = gb {
            self.avisar(tf!("Queda poco espacio para grabar: {} GB", format!("{g:.1}")), true);
        }
        gb.is_some()
    }

    // -- guardar y recuperar ---------------------------------------------------------------------------

    /// Hay algo nuevo que guardar: se escribe al rato, no en cada movimiento.
    pub fn cambio(&mut self) {
        self.sucio = Some(Instant::now());
    }

    fn a_guardar(&self) -> Guardado {
        let indice = |u: u32| self.entradas.iter().position(|e| e.uid == u);
        let escenas: Vec<_> = self
            .escenas
            .iter()
            .map(|s| {
                let items = s.items.iter().filter_map(|i| {
                    Some(json!({"input": indice(i.uid)?, "transform": i.lugar.a_json(), "visible": i.visible, "locked": i.bloqueado}))
                });
                json!({"name": s.nombre, "items": items.collect::<Vec<_>>()})
            })
            .collect();
        let overlays: Vec<_> = self
            .overlays
            .iter()
            .map(|o| match o.contenido {
                Some(Contenido::Entrada(u)) => json!(self.entrada(u).map(|e| &e.nombre)),
                _ => Value::Null,
            })
            .collect();
        let ajustes: Vec<_> = self
            .overlays
            .iter()
            .map(|o| {
                let a = &o.ajuste;
                json!({"pos": a.pos, "size": a.tam.round() as i64, "key": a.efecto, "ms": a.ms, "x": a.x, "y": a.y})
            })
            .collect();
        let mut cfg = self.cfg.clone();
        cfg.poner_otro("scenes", escenas.into());
        cfg.poner_otro("overlays", overlays.into());
        cfg.poner_otro("overlay_cfg", ajustes.into());
        let inputs = self.entradas.iter().map(|e| {
            json!({"type": e.tipo.clave, "name": e.nombre, "settings": e.ajustes, "filters": self.filtros_json(e), "volume": e.vol,
                   "muted": e.mudo, "buses": e.con_audio.then_some(e.rutas), "mono": e.mono, "audio_enabled": e.audio,
                   "transform": Lugar::COMPLETA.a_json()})
        });
        Guardado { cfg, inputs: inputs.chain(self.sin_abrir.iter().cloned()).collect() }
    }

    fn guardar(&mut self) {
        self.sucio = None;
        if self.guarda
            && let Err(e) = self.a_guardar().guardar()
        {
            self.avisar(e, true);
        }
    }

    fn restaurar(&mut self, inputs: &[Value]) {
        let mut uids = vec![None; inputs.len()];
        let mut fallos = Vec::new();
        for (n, i) in inputs.iter().enumerate() {
            let nombre = i["name"].as_str().unwrap_or_default();
            if INTERNOS.contains(&nombre) {
                continue;
            }
            let Some(clase) = i["type"].as_str().and_then(tipo) else {
                self.sin_abrir.push(i.clone());
                fallos.push(nombre.to_string());
                continue;
            };
            match self.crear_entrada(clase, nombre, i["settings"].clone()) {
                Ok(uid) => {
                    uids[n] = Some(uid);
                    if let Some(e) = self.entrada_mut(uid) {
                        e.vol = i["volume"].as_f64().map_or(1.0, |v| v.clamp(0.0, 1.0) as f32);
                        e.mudo = i["muted"] == true;
                        e.mono = i["mono"] == true;
                        e.rutas = i["buses"].as_u64().map_or(1, |b| b as u32 & 7);
                        e.audio = e.con_audio && i["audio_enabled"] != false;
                    }
                    self.aplicar_audio(uid);
                }
                Err(_) => {
                    self.sin_abrir.push(i.clone());
                    fallos.push(nombre.to_string());
                }
            }
        }
        // Los filtros al final: uno puede depender de otro canal (bajar la música cuando alguien habla).
        for (n, i) in inputs.iter().enumerate() {
            if let Some(uid) = uids[n] {
                self.restaurar_filtros(uid, i["filters"].as_array().map_or(&[][..], Vec::as_slice));
            }
        }
        for s in self.cfg.otro("scenes").as_array().cloned().unwrap_or_default() {
            let escena = self.nueva_escena(s["name"].as_str().unwrap_or_default());
            for i in s["items"].as_array().into_iter().flatten() {
                if let Some(uid) = i["input"].as_u64().and_then(|n| *uids.get(n as usize)?) {
                    self.poner(escena, uid, Lugar::de_json(&i["transform"]), i["visible"] != false, i["locked"] == true);
                }
            }
        }
        if self.escenas.is_empty() {
            self.nueva_escena("");
        }
        let (ajustes, nombres) = (self.cfg.otro("overlay_cfg").clone(), self.cfg.otro("overlays").clone());
        for n in 0..OVERLAYS {
            self.overlays[n].ajuste = AjusteOverlay::de_json(&ajustes[n]);
            if let Some(e) = nombres[n].as_str().and_then(|x| self.entradas.iter().find(|e| e.nombre == x)) {
                self.asignar_overlay(n, Contenido::Entrada(e.uid));
            }
        }
        let primera = self.escenas[0].uid;
        if self.mandar(primera, "cut") {
            self.en_vivo = Some(primera);
        }
        self.previa = Some(self.escenas.get(1).map_or(primera, |e| e.uid));
        self.monitoreo();
        if let Some(r) = self.cfg.biblia.clone() {
            self.cargar_biblia(&r);
        }
        self.restaurar_extras();
        if fallos.is_empty() {
            self.avisar(t("Listo"), false);
        } else {
            self.avisar(tf!("No se pudieron abrir: {}", fallos.join(", ")), true);
        }
    }

    /// Llena el programa con contenido de muestra (solo sin motor).
    pub fn de_muestra(&mut self) {
        for (clase, n) in [
            ("camera", t("Cámara central")),
            ("camera", t("Cámara lateral")),
            ("image", "Logo"),
            ("video", t("Video de anuncios")),
            ("text", t("Letras")),
            ("mic", t("Púlpito")),
            ("mic", t("Alabanza")),
            ("desktop_audio", t("Audio de la PC")),
        ] {
            if let Some(c) = tipo(clase) {
                self.agregar(c, n, json!({}));
            }
        }
        if let Some(u) = self.escenas.first().map(|e| e.uid) {
            self.renombrar_escena(u, t("Alabanza"));
        }
        let u: Vec<_> = self.entradas.iter().map(|e| e.uid).collect();
        for (n, e) in [(t("Predicación"), u[0]), (t("Anuncios"), u[3]), (t("Bienvenida"), u[1])] {
            let s = self.nueva_escena(n);
            self.poner(s, e, Lugar::COMPLETA, true, false);
        }
        self.en_vivo = Some(self.escenas[1].uid);
        self.asignar_overlay(0, Contenido::Entrada(u[2]));
        self.alternar_overlay(0);
        self.asignar_overlay(2, Contenido::Entrada(u[4]));
        self.elegido = Some(u[0]);
        self.biblia = Some(Biblia {
            libros: (1..=6)
                .map(|l| {
                    (
                        tf!("Libro {}", l),
                        (1..=12)
                            .map(|c| {
                                (c, (1..=31).map(|v| {
            (v, tf!("Texto de muestra del capítulo {}, versículo {}. Aquí aparece el pasaje de la Biblia que cargues.", c, v))
        }).collect())
                            })
                            .collect(),
                    )
                })
                .collect(),
        });
        if let Some(d) = &mut self.demo {
            d.desde = Some(Instant::now());
        }
        self.avisar(t("Muestra sin video"), false);
    }

    /// Guarda, cierra la grabación, suelta todo y apaga el motor. Las pantallas ya tienen que estar soltadas.
    pub fn apagar(&mut self) {
        if self.sucio.is_some() {
            self.guardar();
        }
        (self.remoto, self.consola) = (None, None);
        self.voz.escucha = None; // antes que el micrófono que escucha
        for i in 0..self.entradas.len() {
            let mut e = self.entradas.remove(i);
            self.soltar_filtros(&mut e);
            self.entradas.insert(i, e);
        }
        if let Some(m) = self.motor.as_mut() {
            m.terminar_salidas();
            m.vaciar_en_vivo();
            for (n, o) in self.overlays.iter_mut().enumerate() {
                if let Some(o) = o.obs.take() {
                    m.cerrar_overlay(n, o);
                }
            }
            // Primero las escenas, que usan las fuentes.
            self.basura.extend(self.escenas.drain(..).filter_map(|s| s.obs).map(Suelta::Escena));
            self.basura.extend(self.entradas.drain(..).filter_map(|e| e.obs).map(Suelta::Fuente));
            self.basura.extend(self.letreros.drain(..).map(|l| Suelta::Fuente(l.1)));
        }
        self.limpiar();
        self.motor = None;
    }
}

/// Los ajustes nuevos, menos el tamaño y los cuadros por segundo: esos cambian al volver a abrir.
fn ajustes_en_uso(actual: &Config, nuevo: &Config) -> Config {
    let mut c = nuevo.clone();
    (c.ancho, c.alto, c.fps) = (actual.ancho, actual.alto, actual.fps);
    c
}

fn nombre_de_archivo(carpeta: &Path, fecha: &str) -> PathBuf {
    carpeta.join(format!("culto-{fecha}.mp4"))
}

pub fn reloj(d: Duration) -> String {
    let s = d.as_secs();
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn con(n: u32) -> Estudio {
        let mut e = Estudio::nuevo(None, Guardado::default(), false);
        for i in 0..n {
            e.agregar(tipo("camera").unwrap(), "", json!({"video_device_id": i.to_string()}));
        }
        e
    }

    #[test]
    fn lo_que_agregas_entra_a_la_escena_de_vista_previa() {
        let e = con(2);
        let s = e.escena(e.previa).unwrap();
        assert_eq!((e.escenas.len(), s.items.len()), (1, 2));
        assert_eq!(s.items[0].lugar, Lugar::COMPLETA);
        assert_eq!(s.items[1].lugar, Lugar::Ajustada { pct: 50.0, x: 0.0, y: 0.0 });
        assert_eq!(e.entradas[1].nombre, "Cámara 2");
    }

    #[test]
    fn pasar_intercambia_vista_previa_y_en_vivo() {
        let mut e = con(1);
        let (a, b) = (e.escenas[0].uid, e.nueva_escena("B"));
        e.ver(b);
        e.pasar("fade");
        assert_eq!((e.en_vivo, e.previa), (Some(b), Some(a)));
        e.ver(b);
        e.pasar("cut");
        assert!(e.mensaje.1, "pasar lo que ya está en vivo no hace nada");
        assert_eq!(e.en_vivo, Some(b));
    }

    #[test]
    fn lo_que_esta_al_aire_no_se_puede_eliminar() {
        let mut e = con(1);
        let (cam, escena) = (e.entradas[0].uid, e.escenas[0].uid);
        e.eliminar(cam);
        e.eliminar_escena(escena);
        assert_eq!((e.entradas.len(), e.escenas.len()), (1, 1));
        let b = e.nueva_escena("B");
        e.ver(b);
        e.pasar("cut");
        e.eliminar(cam);
        assert!(e.entradas.is_empty() && e.escenas[0].items.is_empty());
        e.eliminar_escena(escena);
        assert_eq!((e.escenas.len(), e.previa), (1, Some(b)));
    }

    #[test]
    fn un_overlay_al_aire_protege_su_input() {
        let mut e = con(1);
        let logo = e.agregar(tipo("image").unwrap(), "Logo", json!({})).unwrap();
        e.sacar_de_escena(e.escenas[0].uid, logo);
        assert!(!e.alternar_overlay(0), "vacío");
        e.asignar_overlay(0, Contenido::Entrada(logo));
        e.alternar_overlay(0);
        e.eliminar(logo);
        assert!(e.entrada(logo).is_some());
        e.alternar_overlay(0);
        e.eliminar(logo);
        assert_eq!((e.entrada(logo).is_none(), e.overlays[0].contenido), (true, None));
    }

    #[test]
    fn las_capas_suben_y_bajan_sin_salirse() {
        let mut e = con(3);
        let u: Vec<_> = e.entradas.iter().map(|x| x.uid).collect();
        e.capa(u[0], 1);
        e.capa(u[2], 1);
        let orden: Vec<_> = e.escenas[0].items.iter().map(|i| i.uid).collect();
        assert_eq!(orden, [u[1], u[0], u[2]]);
    }

    #[test]
    fn tocar_elige_el_de_mas_arriba_y_se_puede_mover() {
        let mut e = con(2);
        let (fondo, encima) = (e.entradas[0].uid, e.entradas[1].uid);
        assert!(e.tocar(640.0, 360.0));
        assert_eq!(e.elegido, Some(encima));
        e.mover(-320.0, -180.0);
        e.escalar(0.5);
        assert_eq!(e.escenas[0].items[1].lugar, Lugar::Ajustada { pct: 25.0, x: -320.0, y: -180.0 });
        e.tocar(900.0, 600.0);
        assert_eq!(e.elegido, Some(fondo));
    }

    #[test]
    fn estirar_una_esquina_deja_quieta_la_contraria() {
        let mut e = con(1);
        let cam = e.entradas[0].uid;
        e.elegido = Some(cam);
        assert!(e.esquina(640.0, 360.0, 20.0).is_none());
        let (l, c, lado) = e.esquina(1275.0, 715.0, 20.0).unwrap();
        assert_eq!(lado, (1.0, 1.0));
        e.estirar(l, c, lado, (640.0, 360.0));
        let m = e.marco().unwrap();
        assert!([(m.0, 320.0), (m.1, 180.0), (m.2, 640.0), (m.3, 360.0)].iter().all(|(a, b)| (a - b).abs() < 0.01), "{m:?}");
        e.estirar(l, c, lado, (-500.0, -500.0));
        assert!(e.marco().unwrap().2 >= 23.0, "nunca desaparece");
    }

    #[test]
    fn todo_vuelve_igual_despues_de_guardar() {
        let mut e = con(2);
        let (cam, mic) = (e.entradas[1].uid, e.agregar(tipo("mic").unwrap(), "Púlpito", json!({"device_id": "x"})).unwrap());
        e.posicion(cam, "br", 30.0);
        e.canal(mic, |m| (m.vol, m.mudo, m.rutas) = (0.5, true, 5));
        let b = e.nueva_escena("B");
        e.poner_en_escena(Some(b), cam);
        e.asignar_overlay(3, Contenido::Entrada(cam));
        e.ajustar_overlay(3, |a| a.pos = "tr".into());
        let g = Guardado::de_json(&e.a_guardar().a_json().to_string()).unwrap();
        let o = Estudio::nuevo(None, g, false);
        assert_eq!(o.escenas.iter().map(|s| (s.nombre.as_str(), s.items.len())).collect::<Vec<_>>(), [("Escena 1", 2), ("B", 1)]);
        assert_eq!(o.escenas[0].items[1].lugar, e.escenas[0].items[1].lugar);
        let m = &o.entradas[2];
        assert_eq!((m.nombre.as_str(), m.vol, m.mudo, m.rutas), ("Púlpito", 0.5, true, 5));
        assert_eq!((o.nombre_overlay(3).as_deref(), o.overlays[3].ajuste.pos.as_str()), (Some("Cámara 2"), "tr"));
    }

    #[test]
    fn abre_lo_guardado_por_el_adv_en_python() {
        let g = Guardado::de_json(
            r#"{"config":{"scenes":[{"name":"Culto","items":[{"input":2,"transform":{"mode":"free","x":1,"y":2,"sx":0.5,"sy":0.5},"visible":false}]}],
                "overlays":[null,"Logo"]},
                "inputs":[{"type":"text","name":"Biblia (texto)"},{"type":"ndi","name":"Consola"},{"type":"camera","name":"Cam","settings":{"video_device_id":"z"}},
                          {"type":"image","name":"Logo"}]}"#,
        )
        .unwrap();
        let e = Estudio::nuevo(None, g, false);
        let i = &e.escenas[0].items[0];
        assert_eq!((e.entrada(i.uid).unwrap().nombre.as_str(), i.visible), ("Cam", false));
        assert_eq!(i.lugar, Lugar::Libre { x: 1.0, y: 2.0, sx: 0.5, sy: 0.5 });
        assert_eq!(e.nombre_overlay(1).as_deref(), Some("Logo"));
        assert!(e.mensaje.0.contains("Consola"));
        assert!(e.a_guardar().inputs.iter().any(|i| i["type"] == "ndi"), "lo que no se abre no se pierde");
    }

    #[test]
    fn las_esquinas_dejan_margen_y_el_centro_centra() {
        let l = |p| match lugar_en(p, 25.0, (1280.0, 720.0), (1920.0, 1080.0), (0.0, 0.0)) {
            Lugar::Libre { x, y, .. } => (x.round(), y.round()),
            Lugar::Ajustada { .. } => panic!(),
        };
        assert_eq!(l("center"), (640.0, 360.0));
        assert_eq!(l("br"), (1082.0, 592.0));
        assert_eq!(l("tl"), (198.0, 128.0));
        assert_eq!((l("l").0, l("r").0, l("t").1, l("b").1), (198.0, 1082.0, 128.0, 592.0));
    }

    #[test]
    fn un_texto_largo_usa_letra_mas_chica() {
        let caja = (1700.0, 300.0);
        assert_eq!(letra("Corto", caja, 64), 64);
        assert!(letra(&"palabra ".repeat(60), caja, 64) < 40);
    }

    #[test]
    fn el_reloj_pasa_de_la_hora() {
        assert_eq!(reloj(Duration::from_secs(3725)), "01:02:05");
    }
}
