//! El motor de OBS visto desde el programa: arranque, fuentes, En vivo, transiciones y grabación.
//! Todo se llama desde el hilo de la interfaz; solo los dibujos (`pantalla.rs`) corren en el hilo gráfico de libobs.

use crate::audio::Medidor;
use crate::config::Config;
use crate::ffi::{Api, AudioInfo, CallData, Obj, Vec2, VideoInfo};
use crate::idioma::t;
use crate::tf;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

static API: OnceLock<Api> = OnceLock::new();

pub(crate) fn cs(t: &str) -> CString {
    CString::new(t.replace('\0', "")).unwrap_or_default()
}

/// # Safety
/// `p` es NULL o un texto de libobs vivo.
pub(crate) unsafe fn texto(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

/// Ajustes para libobs; se sueltan solos.
pub(crate) struct Datos(pub(crate) &'static Api, pub(crate) Obj);

impl Datos {
    /// `null` u otra cosa que no sea un objeto = sin ajustes.
    pub(crate) fn nuevo(api: &'static Api, v: &Value) -> Self {
        let o = if v.is_object() { unsafe { (api.obs_data_create_from_json)(cs(&v.to_string()).as_ptr()) } } else { null_mut() };
        Self(api, o)
    }
}

impl Drop for Datos {
    fn drop(&mut self) {
        unsafe { (self.0.obs_data_release)(self.1) } // libobs acepta NULL
    }
}

fn enumerar(f: unsafe extern "C" fn(usize, *mut *const c_char) -> bool) -> HashSet<String> {
    let mut p: *const c_char = std::ptr::null();
    let mut repetidos = 0;
    let mut v = HashSet::new();
    // SAFETY: `p` queda apuntando a un texto fijo de libobs cada vez que responde `true`.
    while unsafe { f(v.len() + repetidos, &mut p) } {
        if !v.insert(unsafe { texto(p) }) {
            repetidos += 1;
        }
    }
    v
}

/// A cuántos servidores se puede transmitir a la vez.
const DESTINOS: usize = 2;
/// Mezclas de audio: Master, A y B.
pub const BUSES: usize = 3;
/// Overlays, en los canales de video 40 a 47: encima de lo que está en vivo.
pub const OVERLAYS: usize = 8;
const CANAL_OVERLAY: u32 = 40;
/// Micrófonos y audio de la computadora, en los canales 1 a 32.
pub const MAX_AUDIO: u32 = 32;

/// Clave guardada, nombre en pantalla y nombre interno de OBS. La primera siempre es el corte.
pub const EFECTOS: [(&str, &str, &str); 5] = [
    ("cut", "Corte", "cut_transition"),
    ("fade", "Fundido", "fade_transition"),
    ("swipe", "Barrido", "swipe_transition"),
    ("slide", "Deslizar", "slide_transition"),
    ("fade_black", "Fundido a negro", "fade_to_color_transition"),
];

pub fn nombre_efecto(clave: &str) -> &'static str {
    EFECTOS.iter().find(|e| e.0 == clave).map_or(t("Fundido"), |e| t(e.1))
}

/// Un aparato que se puede agregar: nombre e identificador de Windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aparato {
    pub nombre: String,
    pub id: String,
}

/// Una fuente abierta. Las de video tienen además su propia escena, para la miniatura y los overlays.
pub struct FuenteObs {
    pub fuente: Obj,
    escena: Obj,
    /// La escena vista como fuente. Es de la escena: no se suelta aparte.
    pub salida: Obj,
    canal: u32,
    pub medidor: Option<Medidor>,
    /// Solo el audio por WiFi.
    pub red: Option<crate::red_audio::Receptor>,
}

impl FuenteObs {
    /// Canal de salida que ocupa (0 = ninguno, es de video).
    pub fn canal(&self) -> u32 {
        self.canal
    }
}

/// Una escena (o un overlay por dentro): varias fuentes puestas una encima de otra.
#[derive(Clone, Copy)]
pub struct EscenaObs {
    escena: Obj,
    pub salida: Obj,
}

/// Dónde va una fuente dentro del lienzo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lugar {
    /// Entera y sin deformarse, al `pct` % de la pantalla y corrida `x`, `y` desde el centro.
    Ajustada { pct: f32, x: f32, y: f32 },
    /// Centro en `x`, `y` y escala propia.
    Libre { x: f32, y: f32, sx: f32, sy: f32 },
}

impl Lugar {
    pub const COMPLETA: Self = Self::Ajustada { pct: 100.0, x: 0.0, y: 0.0 };

    pub fn de_json(v: &Value) -> Self {
        let n = |k: &str, d: f64| v[k].as_f64().filter(|n| n.is_finite()).unwrap_or(d) as f32;
        if v["mode"] == "free" {
            Self::Libre { x: n("x", 0.0), y: n("y", 0.0), sx: n("sx", 1.0), sy: n("sy", 1.0) }
        } else {
            Self::Ajustada { pct: n("pct", 100.0).max(1.0), x: n("x", 0.0), y: n("y", 0.0) }
        }
    }

    pub fn a_json(self) -> Value {
        match self {
            Self::Ajustada { pct, x, y } => json!({"pct": pct, "x": x, "y": y}),
            Self::Libre { x, y, sx, sy } => json!({"mode": "free", "x": x, "y": y, "sx": sx, "sy": sy}),
        }
    }
}

pub struct OverlayObs {
    dentro: EscenaObs,
    vacia: EscenaObs,
    item: Obj,
    transicion: Obj,
}

/// Lo que el motor avisa de una salida, desde sus propios hilos. Conectarse a un servidor toma un rato y mientras tanto
/// la salida no figura como activa: solo estos avisos dicen si arrancó o si terminó.
struct Senales {
    empezo: AtomicBool,
    /// El código de OBS con que terminó (0 es bien), o `SIGUE`.
    fin: AtomicI32,
}

const SIGUE: i32 = i32::MAX;

unsafe extern "C" fn al_empezar(p: *mut c_void, _: *mut CallData) {
    // SAFETY: `p` son las `Senales` de la salida, que se desconectan antes de soltarlas.
    unsafe { &*p.cast::<Senales>() }.empezo.store(true, Ordering::Release);
}

unsafe extern "C" fn al_terminar(p: *mut c_void, datos: *mut CallData) {
    let mut codigo = 0i64;
    // SAFETY: igual que arriba; `code` es un `long long`.
    unsafe {
        if let Some(a) = API.get() {
            (a.calldata_get_data)(datos, c"code".as_ptr(), (&raw mut codigo).cast(), size_of::<i64>());
        }
        (*p.cast::<Senales>()).fin.store(codigo as i32, Ordering::Release);
    }
}

/// Por qué terminó una salida, con las palabras de la interfaz. Vacío si el código no dice nada útil.
fn motivo(codigo: i32) -> &'static str {
    match codigo {
        -1 => t("La dirección del servidor no es válida."),
        -2 => t("No se pudo conectar con el servidor. Revisa el internet y la dirección."),
        -3 => t("El servidor no aceptó la clave. Cópiala otra vez."),
        -5 => t("Se perdió la conexión con el servidor."),
        -7 => t("No queda espacio en el disco."),
        -8 => t("El codificador falló. Prueba sin la tarjeta gráfica en Ajustes."),
        _ => "",
    }
}

struct Salida {
    obj: Obj,
    servicio: Obj,
    ruta: PathBuf,
    desde: Instant,
    senales: Box<Senales>,
    /// Ya se avisó que está al aire.
    al_aire: bool,
    cerrando: Option<Instant>,
    /// El motor puede tardar en parar si todavía se estaba conectando: se le pide desde otro hilo.
    parando: Option<std::thread::JoinHandle<()>>,
}

impl Salida {
    fn empezo(&self) -> bool {
        self.senales.empezo.load(Ordering::Acquire)
    }

    fn fin(&self) -> Option<i32> {
        Some(self.senales.fin.load(Ordering::Acquire)).filter(|c| *c != SIGUE)
    }
}

/// Lo que pasó con la grabación o la transmisión desde la última vez que se preguntó.
#[derive(Debug, PartialEq)]
pub enum Aviso {
    Guardada(PathBuf),
    GrabacionCortada(String),
    /// El primer servidor aceptó la conexión.
    AlAire,
    TransmisionTerminada,
    TransmisionCortada(String),
    Clip(PathBuf),
    ClipFallo(String),
}

#[derive(Clone, Copy)]
enum Cual {
    Grabacion,
    Transmision(usize),
    Repeticion,
}

pub struct Motor {
    pub api: &'static Api,
    pub cfg: Config,
    pub version: String,
    /// Módulos que no cargaron, con el código de error (algunos dependen de la tarjeta gráfica).
    pub sin_cargar: Vec<String>,
    tipos: HashSet<String>,
    pub(crate) tipos_filtro: HashSet<String>,
    codificadores: HashSet<String>,
    efectos: Vec<Obj>,
    activa: Obj,
    en_vivo: Obj,
    /// Un solo codificador de video para grabar y transmitir, y uno de audio por mezcla en uso.
    video: Obj,
    audios: [Obj; BUSES],
    grabacion: Option<Salida>,
    /// A uno o dos servidores a la vez, con el mismo video ya codificado.
    transmisiones: [Option<Salida>; DESTINOS],
    /// Los últimos segundos, siempre en memoria, para guardar clips.
    repeticion: Option<Salida>,
    clip_pedido: Option<(Instant, String)>,
    /// La tarjeta gráfica no pudo codificar y se está usando el procesador.
    pub sin_gpu: bool,
    /// Medidores de Master, A y B.
    pub mezclas: Vec<Medidor>,
    contador: u32,
}

/// Espera máxima para que OBS cierre el archivo o la conexión antes de forzarlo.
const CIERRE: Duration = Duration::from_secs(10);

impl Motor {
    /// Arranca libobs desde `dir`, la carpeta que contiene `obs.dll`, `data` y `core`.
    pub fn iniciar(dir: &Path, cfg: Config) -> Result<Self, String> {
        if API.get().is_none() {
            // SAFETY: es el obs.dll que viaja con el programa.
            let api = unsafe { Api::cargar(&dir.join("obs.dll")) }?;
            let _ = API.set(api);
        }
        let api = API.get().ok_or(t("No se pudo cargar el motor"))?;
        crate::registro::escuchar_motor(api);
        let base = dir.to_string_lossy().replace('\\', "/");
        let ajustes = std::env::var("APPDATA").map(|a| format!("{}/ADV-Studio-Rust/modulos", a.replace('\\', "/")));
        let ajustes = cs(&ajustes.unwrap_or_else(|_| format!("{base}/modulos")));
        // SAFETY: orden de arranque de OBS 33; los textos viven durante cada llamada y `graphics_module` para siempre.
        unsafe {
            if !(api.obs_startup)(c"es-ES".as_ptr(), ajustes.as_ptr(), null_mut()) {
                return Err(t("El motor de OBS no quiso arrancar.").into());
            }
            let version = texto((api.obs_get_version_string)());
            if (api.obs_get_version)() >> 24 != 33 {
                (api.obs_shutdown)();
                return Err(tf!("Se esperaba el motor de OBS 33 y está el {}.", version));
            }
            (api.obs_add_data_path)(cs(&format!("{base}/data/")).as_ptr());
            (api.obs_add_data_path)(cs(&format!("{base}/data/libobs/")).as_ptr());
            let mut vi = VideoInfo {
                graphics_module: c"libobs-d3d11".as_ptr(),
                fps_num: cfg.fps,
                fps_den: 1,
                base_width: cfg.ancho,
                base_height: cfg.alto,
                output_width: cfg.ancho,
                output_height: cfg.alto,
                output_format: 2, // NV12
                adapter: 0,
                gpu_conversion: true,
                colorspace: 2, // Rec. 709
                range: 1,      // parcial
                scale_type: 2, // bicúbico
            };
            let e = (api.obs_reset_video)(&mut vi);
            if e != 0 {
                (api.obs_shutdown)();
                return Err(tf!("La tarjeta gráfica no aceptó el video (código {}).", e));
            }
            if !(api.obs_reset_audio)(&AudioInfo { samples_per_sec: 48_000, speakers: 2 }) {
                (api.obs_shutdown)();
                return Err(t("No se pudo iniciar el audio del motor.").into());
            }
            let mut m = Self {
                api,
                cfg,
                version,
                sin_cargar: Vec::new(),
                tipos: HashSet::new(),
                tipos_filtro: HashSet::new(),
                codificadores: HashSet::new(),
                efectos: Vec::new(),
                activa: null_mut(),
                en_vivo: null_mut(),
                video: null_mut(),
                audios: [null_mut(); BUSES],
                grabacion: None,
                transmisiones: [None, None],
                repeticion: None,
                clip_pedido: None,
                sin_gpu: false,
                mezclas: Vec::new(),
                contador: 0,
            };
            m.cargar_modulos(dir, &base);
            crate::red_audio::registrar(api);
            m.tipos = enumerar(api.obs_enum_input_types);
            m.tipos_filtro = enumerar(api.obs_enum_filter_types);
            m.codificadores = enumerar(api.obs_enum_encoder_types);
            for (clave, _, tipo) in EFECTOS {
                let t = m.crear(tipo, clave, &Value::Null);
                if t.is_null() {
                    return Err(tf!("El motor no trae la transición {}.", tipo)); // Drop apaga libobs
                }
                m.efectos.push(t);
            }
            m.usar(m.efectos[0]);
            (api.obs_set_audio_monitoring_device)(c"Default".as_ptr(), c"default".as_ptr());
            m.mezclas = (0..BUSES).map(|n| Medidor::de_mezcla(api, n)).collect();
            Ok(m)
        }
    }

    unsafe fn cargar_modulos(&mut self, dir: &Path, base: &str) {
        let mut nombres: Vec<String> = std::fs::read_dir(dir.join("core"))
            .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
            .unwrap_or_default();
        nombres.sort();
        for n in nombres {
            let dll = format!("{base}/core/{n}/{n}.dll");
            if !Path::new(&dll).is_file() {
                continue;
            }
            let mut modulo: Obj = null_mut();
            let (dll, datos) = (cs(&dll), cs(&format!("{base}/core/{n}/data")));
            // SAFETY: módulos del mismo paquete que obs.dll.
            unsafe {
                let e = (self.api.obs_open_module)(&mut modulo, dll.as_ptr(), datos.as_ptr());
                if e != 0 {
                    self.sin_cargar.push(format!("{n} ({e})"));
                } else if !(self.api.obs_init_module)(modulo) {
                    self.sin_cargar.push(n);
                }
            }
        }
        unsafe { (self.api.obs_post_load_modules)() }
    }

    fn crear(&self, tipo: &str, nombre: &str, ajustes: &Value) -> Obj {
        let d = Datos::nuevo(self.api, ajustes);
        unsafe { (self.api.obs_source_create)(cs(tipo).as_ptr(), cs(nombre).as_ptr(), d.1, null_mut()) }
    }

    /// Los aparatos de un tipo (cámaras, pantallas, micrófonos...) conectados ahora mismo.
    pub fn aparatos(&self, tipo: &str, prop: &str) -> Vec<Aparato> {
        let a = self.api;
        let mut v = Vec::new();
        if !self.tipos.contains(tipo) {
            return v;
        }
        // SAFETY: fuente temporal sin aparato elegido; `props` y `p` se usan antes de soltarlas.
        unsafe {
            let f = (a.obs_source_create_private)(cs(tipo).as_ptr(), c"lista".as_ptr(), null_mut());
            if f.is_null() {
                return v;
            }
            let props = (a.obs_source_properties)(f);
            if !props.is_null() {
                let p = (a.obs_properties_get)(props, cs(prop).as_ptr());
                let total = if p.is_null() { 0 } else { (a.obs_property_list_item_count)(p) };
                for i in 0..total {
                    let id = texto((a.obs_property_list_item_string)(p, i));
                    if id.is_empty() || id == "DUMMY" || (a.obs_property_list_item_disabled)(p, i) {
                        continue;
                    }
                    v.push(Aparato { nombre: texto((a.obs_property_list_item_name)(p, i)), id });
                }
                (a.obs_properties_destroy)(props);
            }
            (a.obs_source_release)(f);
        }
        v
    }

    /// Abre una fuente con el primero de `tipos` que exista en este equipo.
    pub fn abrir(&mut self, tipos: &[&str], nombre: &str, ajustes: &Value, video: bool, canales: &[u32]) -> Result<FuenteObs, String> {
        let tipo = tipos.iter().find(|t| self.tipos.contains(**t)).ok_or(t("Este tipo de input no está disponible en este equipo."))?;
        let a = self.api;
        self.contador += 1;
        let fuente = self.crear(tipo, &format!("{nombre} [{}]", self.contador), ajustes);
        if fuente.is_null() {
            return Err(tf!("No se pudo abrir {}.", nombre));
        }
        let mut f = FuenteObs { fuente, escena: null_mut(), salida: null_mut(), canal: 0, medidor: None, red: None };
        // SAFETY: la escena y el canal guardan su propia referencia a la fuente.
        unsafe {
            if video {
                let e = self.crear_escena();
                (f.escena, f.salida) = (e.escena, e.salida);
                let item = self.poner(e, fuente);
                self.colocar(item, Lugar::COMPLETA);
            } else {
                let Some(c) = (1..=MAX_AUDIO).find(|c| !canales.contains(c)) else {
                    (a.obs_source_release)(fuente);
                    return Err(tf!("Se permiten hasta {} canales de audio.", MAX_AUDIO));
                };
                f.canal = c;
                (a.obs_set_output_source)(c, fuente);
            }
            if (a.obs_source_get_output_flags)(fuente) & 2 != 0 {
                f.medidor = Some(Medidor::de_fuente(a, fuente));
            }
            if *tipo == crate::red_audio::TIPO {
                let p = ajustes["port"].as_u64().and_then(|p| u16::try_from(p).ok()).unwrap_or(crate::red_audio::PUERTO);
                f.red = Some(crate::red_audio::conectar(a, fuente, p));
            }
        }
        Ok(f)
    }

    pub fn cerrar(&self, mut f: FuenteObs) {
        let a = self.api;
        (f.medidor, f.red) = (None, None); // antes que la fuente que usan
        unsafe {
            if f.canal > 0 {
                (a.obs_set_output_source)(f.canal, null_mut());
            }
            if !f.escena.is_null() {
                self.cerrar_escena(EscenaObs { escena: f.escena, salida: f.salida });
            }
            (a.obs_source_release)(f.fuente);
        }
    }

    pub fn actualizar(&self, fuente: Obj, ajustes: &Value) {
        let d = Datos::nuevo(self.api, ajustes);
        unsafe { (self.api.obs_source_update)(fuente, d.1) };
    }

    /// El nombre interno, único en el motor.
    pub fn nombre(&self, fuente: Obj) -> String {
        unsafe { texto((self.api.obs_source_get_name)(fuente)) }
    }

    pub fn medida(&self, fuente: Obj) -> (f32, f32) {
        unsafe { ((self.api.obs_source_get_width)(fuente) as f32, (self.api.obs_source_get_height)(fuente) as f32) }
    }

    // -- escenas ---------------------------------------------------------------

    pub fn crear_escena(&mut self) -> EscenaObs {
        self.contador += 1;
        unsafe {
            let escena = (self.api.obs_scene_create_private)(cs(&format!("escena {}", self.contador)).as_ptr());
            let salida = (self.api.obs_scene_get_source)(escena);
            (self.api.obs_source_inc_showing)(salida); // sigue viva aunque no esté en vivo
            EscenaObs { escena, salida }
        }
    }

    /// Suelta una escena que ya nadie dibuja ni tiene en vivo.
    pub fn cerrar_escena(&self, e: EscenaObs) {
        let a = self.api;
        // SAFETY: entrar y salir del contexto gráfico garantiza que ningún dibujo en curso siga usándola.
        unsafe {
            (a.obs_enter_graphics)();
            (a.obs_leave_graphics)();
            (a.obs_source_dec_showing)(e.salida);
            (a.obs_scene_release)(e.escena);
        }
    }

    pub fn poner(&self, e: EscenaObs, fuente: Obj) -> Obj {
        unsafe { (self.api.obs_scene_add)(e.escena, fuente) }
    }

    pub fn sacar(&self, item: Obj) {
        unsafe { (self.api.obs_sceneitem_remove)(item) }
    }

    pub fn visible(&self, item: Obj, si: bool) {
        unsafe { (self.api.obs_sceneitem_set_visible)(item, si) }
    }

    /// 0 = abajo del todo.
    pub fn orden(&self, item: Obj, n: usize) {
        unsafe { (self.api.obs_sceneitem_set_order_position)(item, n as c_int) }
    }

    pub fn colocar(&self, item: Obj, l: Lugar) {
        let a = self.api;
        let (w, h) = (self.cfg.ancho as f32, self.cfg.alto as f32);
        unsafe {
            (a.obs_sceneitem_set_alignment)(item, 0);
            (a.obs_sceneitem_set_bounds_alignment)(item, 0);
            match l {
                Lugar::Libre { x, y, sx, sy } => {
                    (a.obs_sceneitem_set_bounds_type)(item, 0);
                    (a.obs_sceneitem_set_scale)(item, &Vec2 { x: sx, y: sy });
                    (a.obs_sceneitem_set_pos)(item, &Vec2 { x, y });
                }
                Lugar::Ajustada { pct, x, y } => {
                    (a.obs_sceneitem_set_bounds_type)(item, 2);
                    (a.obs_sceneitem_set_bounds)(item, &Vec2 { x: w * pct / 100.0, y: h * pct / 100.0 });
                    (a.obs_sceneitem_set_pos)(item, &Vec2 { x: w / 2.0 + x, y: h / 2.0 + y });
                }
            }
        }
    }

    // -- En vivo -----------------------------------------------------------------

    fn usar(&mut self, t: Obj) {
        if t == self.activa {
            return;
        }
        let a = self.api;
        unsafe {
            if self.en_vivo.is_null() {
                (a.obs_transition_clear)(t);
            } else {
                (a.obs_transition_set)(t, self.en_vivo);
            }
            (a.obs_transition_set_size)(t, self.cfg.ancho, self.cfg.alto);
            (a.obs_set_output_source)(0, t);
        }
        self.activa = t;
    }

    fn efecto(&self, clave: &str) -> usize {
        EFECTOS.iter().position(|e| e.0 == clave).unwrap_or(0)
    }

    /// Manda una escena a En vivo. `false` si todavía corre la transición anterior.
    pub fn pasar(&mut self, salida: Obj, efecto: &str, ms: u32) -> bool {
        let i = self.efecto(efecto);
        let t = self.efectos[i];
        self.usar(t);
        let ok = unsafe { (self.api.obs_transition_start)(t, 0, if i == 0 { 0 } else { ms }, salida) };
        if ok {
            self.en_vivo = salida;
        }
        ok
    }

    // -- overlays ----------------------------------------------------------------

    pub fn abrir_overlay(&mut self, n: usize, fuente: Obj, efecto: &str) -> Result<OverlayObs, String> {
        let transicion = self.crear(EFECTOS[self.efecto(efecto)].2, &format!("overlay {}", n + 1), &Value::Null);
        if transicion.is_null() {
            return Err(t("El motor no pudo crear el overlay.").into());
        }
        let (dentro, vacia) = (self.crear_escena(), self.crear_escena());
        let item = self.poner(dentro, fuente);
        unsafe {
            (self.api.obs_transition_set_size)(transicion, self.cfg.ancho, self.cfg.alto);
            (self.api.obs_transition_set)(transicion, vacia.salida);
            (self.api.obs_set_output_source)(CANAL_OVERLAY + n as u32, transicion);
        }
        Ok(OverlayObs { dentro, vacia, item, transicion })
    }

    pub fn colocar_overlay(&self, o: &OverlayObs, l: Lugar) {
        self.colocar(o.item, l);
    }

    pub fn mostrar_overlay(&self, o: &OverlayObs, si: bool, efecto: &str, ms: u32) {
        let destino = if si { o.dentro.salida } else { o.vacia.salida };
        let ms = if efecto == "cut" { 0 } else { ms };
        unsafe {
            if !(self.api.obs_transition_start)(o.transicion, 0, ms, destino) {
                (self.api.obs_transition_set)(o.transicion, destino); // ya había una en curso: cambia sin efecto
            }
        }
    }

    pub fn cerrar_overlay(&self, n: usize, o: OverlayObs) {
        unsafe {
            (self.api.obs_set_output_source)(CANAL_OVERLAY + n as u32, null_mut());
            (self.api.obs_source_release)(o.transicion);
        }
        self.cerrar_escena(o.dentro);
        self.cerrar_escena(o.vacia);
    }

    // -- audio y videos ------------------------------------------------------------

    pub fn volumen(&self, f: Obj, v: f32, silencio: bool) {
        unsafe {
            (self.api.obs_source_set_muted)(f, silencio);
            (self.api.obs_source_set_volume)(f, if silencio { 0.0 } else { v });
        }
    }

    /// Bit 0 = Master, 1 = A, 2 = B.
    pub fn rutas(&self, f: Obj, mascara: u32) {
        unsafe { (self.api.obs_source_set_audio_mixers)(f, mascara) }
    }

    pub fn escuchar(&self, f: Obj, si: bool) {
        unsafe { (self.api.obs_source_set_monitoring_type)(f, if si { 2 } else { 0 }) }
    }

    pub fn mono(&self, f: Obj, si: bool) {
        unsafe {
            let b = (self.api.obs_source_get_flags)(f);
            (self.api.obs_source_set_flags)(f, if si { b | 2 } else { b & !2 });
        }
    }

    /// (segundo actual, duración, en pausa) de un video.
    pub fn video(&self, f: Obj) -> (f64, f64, bool) {
        let a = self.api;
        unsafe {
            let s = |ms: i64| ms.max(0) as f64 / 1000.0;
            // 1 = reproduciendo, 2 = abriendo, 3 = cargando
            let pausa = !(1..=3).contains(&(a.obs_source_media_get_state)(f));
            (s((a.obs_source_media_get_time)(f)), s((a.obs_source_media_get_duration)(f)), pausa)
        }
    }

    /// `true` si el video llegó al final.
    pub fn video_termino(&self, f: Obj) -> bool {
        unsafe { (self.api.obs_source_media_get_state)(f) == 6 }
    }

    pub fn video_pausa(&self, f: Obj, pausa: bool) {
        unsafe {
            if !pausa && (self.api.obs_source_media_get_state)(f) != 4 {
                (self.api.obs_source_media_restart)(f); // terminado o detenido: vuelve a empezar
            } else {
                (self.api.obs_source_media_play_pause)(f, pausa);
            }
        }
    }

    pub fn video_reiniciar(&self, f: Obj) {
        unsafe { (self.api.obs_source_media_restart)(f) }
    }

    pub fn video_ir(&self, f: Obj, segundo: f64) {
        unsafe { (self.api.obs_source_media_set_time)(f, (segundo * 1000.0) as i64) }
    }

    pub fn fps(&self) -> (f64, f64) {
        unsafe { ((self.api.obs_get_active_fps)(), (self.api.obs_get_average_frame_time_ns)() as f64 / 1e6) }
    }

    // -- grabar y transmitir ---------------------------------------------------------

    fn codificar(&mut self, bus: usize) -> Result<(), String> {
        let a = self.api;
        let c = &self.cfg;
        let base = |extra: Value| {
            let mut v = json!({"rate_control": "CBR", "bitrate": c.video_kbps, "keyint_sec": 2, "profile": "high"});
            if let (Some(v), Some(e)) = (v.as_object_mut(), extra.as_object()) {
                v.extend(e.clone());
            }
            v
        };
        let mut plan = Vec::new();
        if c.gpu {
            plan.push(("obs_nvenc_h264_tex", base(json!({"preset2": "p5"}))));
            plan.push(("obs_qsv11_v2", base(json!({"target_usage": "balanced"}))));
            plan.push(("h264_texture_amf", base(json!({"preset": "balanced"}))));
            plan.retain(|(t, _)| self.codificadores.contains(*t));
        }
        let preset = c.otro("x264_preset").as_str().filter(|p| ["veryfast", "superfast", "ultrafast"].contains(p));
        plan.push(("obs_x264", base(json!({"preset": preset.unwrap_or("veryfast")}))));
        unsafe {
            for (tipo, ajustes) in plan {
                if !self.video.is_null() {
                    break;
                }
                let d = Datos::nuevo(a, &ajustes);
                self.video = (a.obs_video_encoder_create)(cs(tipo).as_ptr(), c"adv_video".as_ptr(), d.1, null_mut());
            }
            if self.audios[bus].is_null() {
                let d = Datos::nuevo(a, &json!({"bitrate": c.audio_kbps}));
                self.audios[bus] = (a.obs_audio_encoder_create)(c"ffmpeg_aac".as_ptr(), c"adv_audio".as_ptr(), d.1, bus, null_mut());
            }
            if self.video.is_null() || self.audios[bus].is_null() {
                self.soltar_codificadores();
                return Err(t("Al motor le falta el codificador de video o el de audio.").into());
            }
            if !self.ocupado() {
                (a.obs_encoder_set_video)(self.video, (a.obs_get_video)());
            }
            (a.obs_encoder_set_audio)(self.audios[bus], (a.obs_get_audio)());
        }
        Ok(())
    }

    fn soltar_codificadores(&mut self) {
        if !self.ocupado() {
            unsafe {
                (self.api.obs_encoder_release)(self.video); // libobs acepta NULL
                self.audios.iter().for_each(|e| (self.api.obs_encoder_release)(*e));
            }
            self.video = null_mut();
            self.audios = [null_mut(); BUSES];
        }
    }

    fn bus(&self, clave: &str) -> usize {
        self.cfg.otro(clave).as_u64().map_or(0, |n| n as usize).min(BUSES - 1)
    }

    fn arrancar(&mut self, tipo: &str, nombre: &str, ajustes: &Value, bus: usize, servicio: Obj, ruta: PathBuf) -> Result<Salida, String> {
        let a = self.api;
        let d = Datos::nuevo(a, ajustes);
        unsafe {
            let obj = (a.obs_output_create)(cs(tipo).as_ptr(), cs(nombre).as_ptr(), d.1, null_mut());
            let senales = Box::new(Senales { empezo: false.into(), fin: SIGUE.into() });
            let s = Salida { obj, servicio, ruta, desde: Instant::now(), senales, al_aire: false, cerrando: None, parando: None };
            if obj.is_null() {
                self.soltar(s);
                return Err(tf!("Al motor le falta la salida {}.", tipo));
            }
            let (oidos, p) = ((a.obs_output_get_signal_handler)(obj), (&raw const *s.senales).cast_mut().cast());
            (a.signal_handler_connect)(oidos, c"start".as_ptr(), al_empezar, p);
            (a.signal_handler_connect)(oidos, c"stop".as_ptr(), al_terminar, p);
            (a.obs_output_set_video_encoder)(obj, self.video);
            (a.obs_output_set_audio_encoder)(obj, self.audios[bus], 0);
            if !servicio.is_null() {
                (a.obs_output_set_service)(obj, servicio);
                (a.obs_output_set_reconnect_settings)(obj, 20, 10);
            }
            if !(a.obs_output_start)(obj) {
                let e = texto((a.obs_output_get_last_error)(obj));
                self.soltar(s);
                return Err(if e.is_empty() { t("El motor no pudo empezar. Revisa los ajustes.").into() } else { e });
            }
            Ok(s)
        }
    }

    fn soltar(&self, mut s: Salida) {
        if let Some(h) = s.parando.take() {
            let _ = h.join();
        }
        unsafe {
            if !s.obj.is_null() {
                let (oidos, p) = ((self.api.obs_output_get_signal_handler)(s.obj), (&raw const *s.senales).cast_mut().cast());
                (self.api.signal_handler_disconnect)(oidos, c"start".as_ptr(), al_empezar, p);
                (self.api.signal_handler_disconnect)(oidos, c"stop".as_ptr(), al_terminar, p);
            }
            (self.api.obs_output_release)(s.obj);
            (self.api.obs_service_release)(s.servicio);
        }
    }

    /// Prepara el codificador y arranca una salida. Si la tarjeta gráfica no puede, sigue con el procesador.
    fn con_codificador(&mut self, bus: usize, salida: impl Fn(&mut Self) -> Result<Salida, String>) -> Result<Salida, String> {
        self.codificar(bus)?;
        let mut r = salida(self);
        if r.is_err() && self.cfg.gpu && !self.ocupado() {
            self.soltar_codificadores();
            self.cfg.gpu = false;
            r = self.codificar(bus).and_then(|()| salida(self));
            self.cfg.gpu = true;
            self.sin_gpu = r.is_ok();
        }
        r.inspect_err(|_| self.soltar_codificadores())
    }

    pub fn grabar(&mut self, ruta: PathBuf) -> Result<(), String> {
        if self.grabacion.is_some() {
            return Err(t("La grabación anterior todavía se está guardando.").into());
        }
        if let Some(c) = ruta.parent() {
            std::fs::create_dir_all(c).map_err(|e| tf!("No se pudo crear {}: {}", c.display(), e))?;
        }
        let bus = self.bus("rec_bus");
        let ajustes = json!({"path": ruta.to_string_lossy()});
        let s = self.con_codificador(bus, |m| m.arrancar("mp4_output", "adv_rec", &ajustes, bus, null_mut(), ruta.clone()))?;
        self.grabacion = Some(s);
        Ok(())
    }

    /// Empieza a transmitir a uno o dos servidores (dirección y clave). Devuelve los problemas de los que no arrancaron;
    /// falla solo si no arrancó ninguno.
    pub fn transmitir(&mut self, destinos: &[(String, String)]) -> Result<Vec<String>, String> {
        if self.transmisiones.iter().any(Option::is_some) {
            return Err(t("La transmisión anterior todavía se está cerrando.").into());
        }
        let bus = self.bus("stream_bus");
        let mut problemas = Vec::new();
        for (n, (url, clave)) in destinos.iter().take(DESTINOS).enumerate() {
            let (url, clave) = (url.trim(), clave.trim());
            let r = tipo_de_salida(url, clave).and_then(|tipo| {
                let d = Datos::nuevo(self.api, &json!({"server": url, "key": clave}));
                self.con_codificador(bus, |m| {
                    let servicio = unsafe { (m.api.obs_service_create)(c"rtmp_custom".as_ptr(), c"adv_service".as_ptr(), d.1, null_mut()) };
                    m.arrancar(tipo, "adv_stream", &json!({}), bus, servicio, PathBuf::new())
                })
            });
            match r {
                Ok(s) => self.transmisiones[n] = Some(s),
                Err(e) => problemas.push(e),
            }
        }
        if self.transmitiendo().is_none() {
            return Err(problemas.into_iter().next().unwrap_or_default());
        }
        Ok(problemas)
    }

    // -- clips y capítulos ---------------------------------------------------------

    /// Empieza a guardar en memoria los últimos `segundos`. Usa el mismo codificador que grabar y transmitir.
    pub fn repeticion(&mut self, segundos: u32, carpeta: &Path) -> Result<(), String> {
        if self.repeticion.is_some() {
            return Ok(());
        }
        std::fs::create_dir_all(carpeta).map_err(|e| tf!("No se pudo crear {}: {}", carpeta.display(), e))?;
        let bus = self.bus("rec_bus");
        // De sobra para los segundos pedidos: el límite de memoria solo protege de un error.
        let mb = (self.cfg.video_kbps + self.cfg.audio_kbps) * i64::from(segundos) / 8000 * 2 + 64;
        let ajustes = json!({"directory": carpeta.to_string_lossy().replace('\\', "/"), "format": "clip-%CCYY-%MM-%DD_%hh-%mm-%ss",
                             "extension": "mp4", "allow_spaces": true, "max_time_sec": segundos, "max_size_mb": mb});
        let s = self.con_codificador(bus, |m| m.arrancar("replay_buffer", "adv_clips", &ajustes, bus, null_mut(), PathBuf::new()))?;
        self.repeticion = Some(s);
        Ok(())
    }

    pub fn parar_repeticion(&mut self) {
        Self::parar(self.api, &mut self.repeticion);
    }

    /// `true` mientras la memoria de clips está encendida o terminando de cerrar.
    pub fn repeticion_ocupada(&self) -> bool {
        self.repeticion.is_some()
    }

    /// Desde cuándo hay segundos guardados.
    pub fn repitiendo(&self) -> Option<Duration> {
        self.repeticion.as_ref().filter(|g| g.cerrando.is_none()).map(|g| g.desde.elapsed())
    }

    /// Da una orden con nombre a una salida. Devuelve el texto de `sale`, si se pide.
    fn orden_salida(&self, s: &Salida, orden: &str, entra: Option<(&str, &str)>, sale: Option<&str>) -> Option<String> {
        let a = self.api;
        let mut cd = CallData { stack: null_mut(), size: 0, capacity: 0, fixed: false };
        unsafe {
            if let Some((k, v)) = entra {
                let v = cs(v);
                (a.calldata_set_data)(&mut cd, cs(k).as_ptr(), v.as_ptr().cast(), v.as_bytes_with_nul().len());
            }
            let bien = (a.proc_handler_call)((a.obs_output_get_proc_handler)(s.obj), cs(orden).as_ptr(), &mut cd);
            let mut p: *const c_char = std::ptr::null();
            let t = sale.filter(|k| (a.calldata_get_string)(&cd, cs(k).as_ptr(), &mut p)).map(|_| texto(p));
            (a.bfree)(cd.stack.cast());
            bien.then(|| t.unwrap_or_default())
        }
    }

    fn ultimo_clip(&self) -> String {
        let Some(s) = &self.repeticion else { return String::new() };
        self.orden_salida(s, "get_last_replay", None, Some("path")).unwrap_or_default()
    }

    /// Guarda en un archivo lo que hay en memoria. `revisar` avisa cuando está listo.
    pub fn guardar_clip(&mut self) -> Result<(), String> {
        if self.clip_pedido.is_some() {
            return Err(t("El clip anterior todavía se está guardando.").into());
        }
        let antes = self.ultimo_clip();
        let s = self.repeticion.as_ref().filter(|s| s.cerrando.is_none()).ok_or(t("Los clips están apagados."))?;
        self.orden_salida(s, "save", None, None).ok_or(t("El motor no pudo guardar el clip."))?;
        self.clip_pedido = Some((Instant::now(), antes));
        Ok(())
    }

    fn clip_listo(&mut self) -> Option<Aviso> {
        let (desde, antes) = self.clip_pedido.as_ref()?;
        let (vencido, ruta) = (desde.elapsed() > CIERRE, self.ultimo_clip());
        let listo = ruta != *antes && Path::new(&ruta).metadata().is_ok_and(|m| m.len() > 0);
        if listo || vencido {
            self.clip_pedido = None;
            return Some(if listo {
                Aviso::Clip(Path::new(&ruta).components().collect())
            } else {
                Aviso::ClipFallo(t("No se pudo guardar el clip").into())
            });
        }
        None
    }

    /// Marca un capítulo dentro del MP4 que se está grabando.
    pub fn capitulo(&self, nombre: &str) {
        if let Some(s) = self.grabacion.as_ref().filter(|s| s.cerrando.is_none()) {
            self.orden_salida(s, "add_chapter", Some(("chapter_name", nombre)), None);
        }
    }

    /// (cuadros enviados, perdidos, congestión de 0 a 1, reconectando) de la transmisión que va peor.
    pub fn salud(&self) -> Option<(i32, i32, f32, bool)> {
        let a = self.api;
        let una = |s: &Salida| unsafe {
            let (total, perdidos) = ((a.obs_output_get_total_frames)(s.obj), (a.obs_output_get_frames_dropped)(s.obj));
            (total, perdidos, (a.obs_output_get_congestion)(s.obj), (a.obs_output_reconnecting)(s.obj))
        };
        self.transmisiones
            .iter()
            .flatten()
            .map(una)
            .max_by(|x, y| (x.3, x.1, x.2).partial_cmp(&(y.3, y.1, y.2)).unwrap_or(std::cmp::Ordering::Equal))
    }

    fn parar(api: &Api, s: &mut Option<Salida>) {
        if let Some(s) = s.as_mut().filter(|s| s.cerrando.is_none()) {
            s.cerrando = Some(Instant::now());
            let (parar, obj) = (api.obs_output_stop, s.obj as usize);
            // SAFETY: `soltar` espera a este hilo antes de soltar la salida.
            s.parando = Some(std::thread::spawn(move || unsafe { parar(obj as Obj) }));
        }
    }

    /// Pide parar. El archivo se cierra solo; `revisar` avisa cuando ya está guardado.
    pub fn parar_grabacion(&mut self) {
        Self::parar(self.api, &mut self.grabacion);
    }

    pub fn parar_transmision(&mut self) {
        self.transmisiones.iter_mut().for_each(|s| Self::parar(self.api, s));
    }

    pub fn grabando(&self) -> Option<Duration> {
        self.grabacion.as_ref().filter(|g| g.cerrando.is_none()).map(|g| g.desde.elapsed())
    }

    pub fn transmitiendo(&self) -> Option<Duration> {
        self.transmisiones.iter().flatten().filter(|g| g.cerrando.is_none()).map(|g| g.desde.elapsed()).max()
    }

    /// Ya se pidió transmitir y ningún servidor contestó todavía.
    pub fn conectando(&self) -> bool {
        self.transmitiendo().is_some() && !self.transmisiones.iter().flatten().any(Salida::empezo)
    }

    pub fn cerrando_archivo(&self) -> bool {
        self.grabacion.as_ref().is_some_and(|g| g.cerrando.is_some())
    }

    pub fn ocupado(&self) -> bool {
        self.grabacion.is_some() || self.transmisiones.iter().any(Option::is_some) || self.repeticion.is_some()
    }

    /// Si la salida ya terminó, la suelta y dice si terminó bien (`Ok`) o por qué no.
    fn terminada(&mut self, cual: Cual) -> Option<(PathBuf, Result<(), String>)> {
        let a = self.api;
        let hueco = match cual {
            Cual::Grabacion => &mut self.grabacion,
            Cual::Transmision(n) => &mut self.transmisiones[n],
            Cual::Repeticion => &mut self.repeticion,
        };
        let s = hueco.as_ref()?;
        let vencida = s.cerrando.is_some_and(|t| t.elapsed() > CIERRE);
        let parada = s.parando.as_ref().is_none_or(|h| h.is_finished());
        if !vencida && (s.fin().is_none() || !parada || unsafe { (a.obs_output_active)(s.obj) }) {
            return None;
        }
        let s = hueco.take()?;
        let codigo = s.fin().unwrap_or_default();
        let error = unsafe { texto((a.obs_output_get_last_error)(s.obj)) };
        if vencida {
            unsafe { (a.obs_output_force_stop)(s.obj) };
        }
        let (bien, ruta) = (s.cerrando.is_some() && !vencida && codigo == 0, s.ruta.clone());
        self.soltar(s);
        self.soltar_codificadores();
        let error = Some(motivo(codigo)).filter(|m| !m.is_empty()).map_or(error, str::to_string);
        Some((ruta, if bien { Ok(()) } else { Err(error) }))
    }

    /// Se llama varias veces por segundo: nota cuando algo terminó, pedido o no.
    pub fn revisar(&mut self) -> Option<Aviso> {
        if let Some((ruta, r)) = self.terminada(Cual::Grabacion) {
            return Some(match r {
                Ok(()) => Aviso::Guardada(ruta),
                Err(e) if e.is_empty() => Aviso::GrabacionCortada(tf!("La grabación se cortó. Revisa el archivo {}", ruta.display())),
                Err(e) => Aviso::GrabacionCortada(tf!("La grabación se cortó: {}", e)),
            });
        }
        if let Some((_, r)) = self.terminada(Cual::Repeticion) {
            self.clip_pedido = None;
            return r.err().map(|e| Aviso::ClipFallo(tf!("Los clips se apagaron. {}", e)));
        }
        if let Some(a) = self.clip_listo() {
            return Some(a);
        }
        let antes = self.transmisiones.iter().flatten().any(|s| s.al_aire);
        let mut nueva = false;
        for s in self.transmisiones.iter_mut().flatten().filter(|s| !s.al_aire && s.cerrando.is_none() && s.empezo()) {
            (s.al_aire, s.desde, nueva) = (true, Instant::now(), true);
        }
        if nueva && !antes {
            return Some(Aviso::AlAire);
        }
        for n in 0..DESTINOS {
            let Some((_, r)) = self.terminada(Cual::Transmision(n)) else { continue };
            let sigue = self.transmisiones.iter().any(Option::is_some);
            return match r {
                Ok(()) if sigue => None, // falta que cierre la otra
                Ok(()) => Some(Aviso::TransmisionTerminada),
                Err(e) if sigue => Some(Aviso::TransmisionCortada(tf!("Uno de los dos destinos se cortó y el otro sigue. {}", e))),
                Err(e) if e.is_empty() => {
                    Some(Aviso::TransmisionCortada(t("No se pudo transmitir. Revisa el internet, el servidor y la clave").into()))
                }
                Err(e) => Some(Aviso::TransmisionCortada(tf!("La transmisión se detuvo. {}", e))),
            };
        }
        None
    }

    /// Cierra la grabación y la transmisión y espera a que terminen.
    pub fn terminar_salidas(&mut self) {
        self.parar_grabacion();
        self.parar_transmision();
        self.parar_repeticion();
        while self.ocupado() {
            if self.revisar().is_none() {
                std::thread::sleep(Duration::from_millis(30));
            }
        }
    }

    /// Quita lo que esté en vivo (al cerrar el programa).
    pub fn vaciar_en_vivo(&mut self) {
        self.en_vivo = null_mut();
        unsafe {
            (self.api.obs_set_output_source)(0, null_mut());
            self.efectos.iter().for_each(|t| (self.api.obs_transition_clear)(*t));
        }
    }
}

impl Drop for Motor {
    /// Apaga libobs. Las fuentes y las pantallas se sueltan antes (lo hace `Estudio::apagar`).
    fn drop(&mut self) {
        self.terminar_salidas();
        self.mezclas.clear();
        unsafe {
            (self.api.obs_set_output_source)(0, null_mut());
            self.efectos.iter().for_each(|t| (self.api.obs_source_release)(*t));
            for _ in 0..10 {
                if !(self.api.obs_wait_for_destroy_queue)() {
                    break;
                }
            }
            (self.api.obs_shutdown)();
        }
    }
}

/// Qué salida de OBS corresponde a la dirección, o qué falta para transmitir.
fn tipo_de_salida(url: &str, clave: &str) -> Result<&'static str, String> {
    if url.is_empty() {
        return Err(t("Falta la dirección del servidor. Se pone en Ajustes.").into());
    }
    if url.starts_with("srt://") || url.starts_with("rist://") {
        return Ok("ffmpeg_mpegts_muxer");
    }
    if clave.is_empty() {
        return Err(t("Falta la clave de transmisión. Se pone en Ajustes.").into());
    }
    Ok("rtmp_output")
}

#[cfg_attr(not(windows), allow(dead_code))]
/// Dónde cae el lienzo dentro de una ventana, entero y centrado: (x, y, ancho, alto).
pub fn encajar(lienzo: (u32, u32), ventana: (u32, u32)) -> Option<(c_int, c_int, c_int, c_int)> {
    let ((lw, lh), (vw, vh)) = (lienzo, ventana);
    if lw == 0 || lh == 0 || vw == 0 || vh == 0 {
        return None;
    }
    let k = (f64::from(vw) / f64::from(lw)).min(f64::from(vh) / f64::from(lh));
    let (w, h) = ((f64::from(lw) * k).round() as c_int, (f64::from(lh) * k).round() as c_int);
    Some(((vw as c_int - w) / 2, (vh as c_int - h) / 2, w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_lienzo_cabe_entero_y_centrado() {
        assert_eq!(encajar((1280, 720), (640, 360)), Some((0, 0, 640, 360)));
        assert_eq!(encajar((1280, 720), (1000, 360)), Some((180, 0, 640, 360)));
        assert_eq!(encajar((1280, 720), (640, 480)), Some((0, 60, 640, 360)));
        assert_eq!(encajar((1280, 720), (0, 480)), None);
    }

    #[test]
    fn la_direccion_decide_como_se_transmite() {
        assert_eq!(tipo_de_salida("srt://1.2.3.4:9000", ""), Ok("ffmpeg_mpegts_muxer"));
        assert_eq!(tipo_de_salida("rtmp://a", "k"), Ok("rtmp_output"));
        assert!(tipo_de_salida("rtmp://a", "").is_err());
        assert!(tipo_de_salida("", "k").is_err());
    }

    #[test]
    fn el_lugar_se_guarda_y_se_recupera() {
        for l in [Lugar::COMPLETA, Lugar::Libre { x: 10.0, y: 20.5, sx: 0.5, sy: 0.25 }] {
            assert_eq!(Lugar::de_json(&l.a_json()), l);
        }
        assert_eq!(Lugar::de_json(&Value::Null), Lugar::COMPLETA);
    }

    /// Los tamaños que espera OBS 33 en Windows de 64 bits; si cambian, el motor leería basura.
    #[test]
    #[cfg(target_pointer_width = "64")]
    fn las_estructuras_miden_lo_que_espera_obs() {
        use crate::ffi::InitData;
        assert_eq!(size_of::<VideoInfo>(), 56);
        assert_eq!(std::mem::offset_of!(VideoInfo, colorspace), 44);
        assert_eq!(size_of::<InitData>(), 32);
        assert_eq!(size_of::<AudioInfo>(), 8);
    }
}
