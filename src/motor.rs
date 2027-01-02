//! El motor de OBS visto desde el programa: arranque, fuentes, En vivo, transiciones y grabación.
//! Todo se llama desde el hilo de la interfaz; solo los dibujos (`pantalla.rs`) corren en el hilo gráfico de libobs.

use crate::config::Config;
use crate::ffi::{Api, AudioInfo, Obj, Vec2, VideoInfo};
use std::ffi::{CStr, CString, c_char, c_int};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

static API: OnceLock<Api> = OnceLock::new();

fn cs(t: &str) -> CString {
    CString::new(t.replace('\0', "")).unwrap_or_default()
}

/// # Safety
/// `p` es NULL o un texto de libobs vivo.
unsafe fn texto(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

/// Ajustes para libobs; se sueltan solos.
struct Datos(&'static Api, Obj);

impl Datos {
    fn nuevo(api: &'static Api) -> Self {
        Self(api, unsafe { (api.obs_data_create)() })
    }
    fn t(self, k: &str, v: &str) -> Self {
        unsafe { (self.0.obs_data_set_string)(self.1, cs(k).as_ptr(), cs(v).as_ptr()) };
        self
    }
    fn n(self, k: &str, v: i64) -> Self {
        unsafe { (self.0.obs_data_set_int)(self.1, cs(k).as_ptr(), v) };
        self
    }
}

impl Drop for Datos {
    fn drop(&mut self) {
        unsafe { (self.0.obs_data_release)(self.1) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origen {
    /// Cámara o capturadora, por el identificador que da Windows.
    Camara(String),
    Pantalla(String),
    /// Color liso (0xAABBGGRR), para probar sin cámara.
    Color(u32),
}

/// Un aparato que se puede agregar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disponible {
    pub nombre: String,
    pub origen: Origen,
}

/// Una fuente ya abierta, en su propia escena (así entra a Vista previa o a En vivo como un bloque).
pub struct FuenteObs {
    fuente: Obj,
    escena: Obj,
    /// La escena vista como fuente. Es de la escena: no se suelta aparte.
    pub salida: Obj,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Efecto {
    Corte,
    Fundido,
}

struct Grabacion {
    salida: Obj,
    video: Obj,
    audio: Obj,
    ruta: PathBuf,
    desde: Instant,
    cerrando: Option<Instant>,
}

/// Lo que pasó con la grabación desde la última vez que se preguntó.
#[derive(Debug, PartialEq)]
pub enum Aviso {
    Guardada(PathBuf),
    Cortada(String),
}

pub struct Motor {
    pub api: &'static Api,
    pub cfg: Config,
    pub version: String,
    /// Módulos que no cargaron, con el código de error (algunos dependen de la tarjeta gráfica).
    pub sin_cargar: Vec<String>,
    corte: Obj,
    fundido: Obj,
    activa: Obj,
    en_vivo: Obj,
    grabacion: Option<Grabacion>,
    contador: u32,
}

/// Espera máxima para que OBS cierre el archivo antes de forzarlo.
const CIERRE: Duration = Duration::from_secs(10);

impl Motor {
    /// Arranca libobs desde `dir`, la carpeta que contiene `obs.dll`, `data` y `core`.
    pub fn iniciar(dir: &Path, cfg: Config) -> Result<Self, String> {
        if API.get().is_none() {
            // SAFETY: es el obs.dll que viaja con el programa.
            let api = unsafe { Api::cargar(&dir.join("obs.dll")) }?;
            let _ = API.set(api);
        }
        let api = API.get().ok_or("No se pudo cargar el motor")?;
        let base = dir.to_string_lossy().replace('\\', "/");
        let ajustes = std::env::var("APPDATA").map(|a| format!("{}/ADV-Studio-Rust/modulos", a.replace('\\', "/")));
        let ajustes = cs(&ajustes.unwrap_or_else(|_| format!("{base}/modulos")));
        // SAFETY: orden de arranque de OBS 33; los textos viven durante cada llamada y `graphics_module` para siempre.
        unsafe {
            if !(api.obs_startup)(c"es-ES".as_ptr(), ajustes.as_ptr(), null_mut()) {
                return Err("El motor de OBS no quiso arrancar.".into());
            }
            let version = texto((api.obs_get_version_string)());
            if (api.obs_get_version)() >> 24 != 33 {
                (api.obs_shutdown)();
                return Err(format!("Se esperaba el motor de OBS 33 y está el {version}."));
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
                return Err(format!("La tarjeta gráfica no aceptó el video (código {e})."));
            }
            if !(api.obs_reset_audio)(&AudioInfo { samples_per_sec: 48_000, speakers: 2 }) {
                (api.obs_shutdown)();
                return Err("No se pudo iniciar el audio del motor.".into());
            }
            let mut m = Self {
                api,
                cfg,
                version,
                sin_cargar: Vec::new(),
                corte: null_mut(),
                fundido: null_mut(),
                activa: null_mut(),
                en_vivo: null_mut(),
                grabacion: None,
                contador: 0,
            };
            m.cargar_modulos(dir, &base);
            m.corte = m.crear("cut_transition", "corte", None);
            m.fundido = m.crear("fade_transition", "fundido", None);
            if m.corte.is_null() || m.fundido.is_null() {
                return Err("El motor no trae las transiciones.".into()); // Drop apaga libobs
            }
            m.usar(m.corte);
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

    fn crear(&self, tipo: &str, nombre: &str, datos: Option<&Datos>) -> Obj {
        let d = datos.map_or(null_mut(), |d| d.1);
        unsafe { (self.api.obs_source_create)(cs(tipo).as_ptr(), cs(nombre).as_ptr(), d, null_mut()) }
    }

    /// Las cámaras y pantallas conectadas ahora mismo.
    pub fn disponibles(&self) -> Vec<Disponible> {
        let mut v = self.lista("dshow_input", "video_device_id", Origen::Camara);
        v.extend(self.lista("monitor_capture", "monitor_id", Origen::Pantalla));
        v
    }

    fn lista(&self, tipo: &str, prop: &str, hacer: fn(String) -> Origen) -> Vec<Disponible> {
        let a = self.api;
        let mut v = Vec::new();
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
                    v.push(Disponible { nombre: texto((a.obs_property_list_item_name)(p, i)), origen: hacer(id) });
                }
                (a.obs_properties_destroy)(props);
            }
            (a.obs_source_release)(f);
        }
        v
    }

    pub fn abrir(&mut self, d: &Disponible) -> Result<FuenteObs, String> {
        let a = self.api;
        let (w, h) = (self.cfg.ancho, self.cfg.alto);
        let (tipo, datos) = match &d.origen {
            Origen::Camara(id) => ("dshow_input", Datos::nuevo(a).t("video_device_id", id)),
            Origen::Pantalla(id) => ("monitor_capture", Datos::nuevo(a).t("monitor_id", id)),
            Origen::Color(c) => {
                ("color_source_v3", Datos::nuevo(a).n("color", i64::from(*c)).n("width", w.into()).n("height", h.into()))
            }
        };
        self.contador += 1;
        let fuente = self.crear(tipo, &format!("{} [{}]", d.nombre, self.contador), Some(&datos));
        if fuente.is_null() {
            return Err(format!("No se pudo abrir {}.", d.nombre));
        }
        // SAFETY: la escena guarda su propia referencia a la fuente.
        unsafe {
            let escena = (a.obs_scene_create_private)(cs(&format!("escena {}", self.contador)).as_ptr());
            let salida = (a.obs_scene_get_source)(escena);
            let item = (a.obs_scene_add)(escena, fuente);
            // Entera en pantalla, centrada y sin deformarse.
            (a.obs_sceneitem_set_alignment)(item, 0);
            (a.obs_sceneitem_set_bounds_alignment)(item, 0);
            (a.obs_sceneitem_set_bounds_type)(item, 2);
            (a.obs_sceneitem_set_bounds)(item, &Vec2 { x: w as f32, y: h as f32 });
            (a.obs_sceneitem_set_pos)(item, &Vec2 { x: w as f32 / 2.0, y: h as f32 / 2.0 });
            (a.obs_source_inc_showing)(salida); // sigue viva aunque no esté en vivo
            Ok(FuenteObs { fuente, escena, salida })
        }
    }

    /// Suelta una fuente. Antes hay que sacarla de En vivo y de la Vista previa.
    pub fn cerrar(&mut self, f: FuenteObs) {
        let a = self.api;
        // SAFETY: entrar y salir del contexto gráfico garantiza que ningún dibujo siga usando la escena.
        unsafe {
            (a.obs_enter_graphics)();
            (a.obs_leave_graphics)();
            (a.obs_source_dec_showing)(f.salida);
            (a.obs_scene_release)(f.escena);
            (a.obs_source_release)(f.fuente);
        }
    }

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

    /// Manda una fuente a En vivo. `false` si todavía corre la transición anterior.
    pub fn pasar(&mut self, f: &FuenteObs, e: Efecto) -> bool {
        let (t, ms) = match e {
            Efecto::Corte => (self.corte, 0),
            Efecto::Fundido => (self.fundido, self.cfg.transicion_ms),
        };
        self.usar(t);
        let ok = unsafe { (self.api.obs_transition_start)(t, 0, ms, f.salida) };
        if ok {
            self.en_vivo = f.salida;
        }
        ok
    }

    pub fn fps(&self) -> f64 {
        unsafe { (self.api.obs_get_active_fps)() }
    }

    pub fn grabando(&self) -> Option<Duration> {
        self.grabacion.as_ref().filter(|g| g.cerrando.is_none()).map(|g| g.desde.elapsed())
    }

    pub fn cerrando_archivo(&self) -> bool {
        self.grabacion.as_ref().is_some_and(|g| g.cerrando.is_some())
    }

    pub fn grabar(&mut self, ruta: PathBuf) -> Result<(), String> {
        if self.grabacion.is_some() {
            return Err("La grabación anterior todavía se está guardando.".into());
        }
        if let Some(c) = ruta.parent() {
            std::fs::create_dir_all(c).map_err(|e| format!("No se pudo crear {}: {e}", c.display()))?;
        }
        let a = self.api;
        let dv = Datos::nuevo(a)
            .t("rate_control", "CBR")
            .n("bitrate", self.cfg.video_kbps)
            .n("keyint_sec", 2)
            .t("profile", "high")
            .t("preset", "veryfast");
        let da = Datos::nuevo(a).n("bitrate", self.cfg.audio_kbps);
        let ds = Datos::nuevo(a).t("path", &ruta.to_string_lossy());
        // SAFETY: lo que se crea aquí se suelta en `soltar_grabacion`.
        unsafe {
            let g = Grabacion {
                video: (a.obs_video_encoder_create)(c"obs_x264".as_ptr(), c"adv_video".as_ptr(), dv.1, null_mut()),
                audio: (a.obs_audio_encoder_create)(c"ffmpeg_aac".as_ptr(), c"adv_audio".as_ptr(), da.1, 0, null_mut()),
                salida: (a.obs_output_create)(c"mp4_output".as_ptr(), c"adv_rec".as_ptr(), ds.1, null_mut()),
                ruta,
                desde: Instant::now(),
                cerrando: None,
            };
            if g.video.is_null() || g.audio.is_null() || g.salida.is_null() {
                self.soltar_grabacion(&g);
                return Err("Al motor le falta el codificador de video, el de audio o la salida MP4.".into());
            }
            (a.obs_encoder_set_video)(g.video, (a.obs_get_video)());
            (a.obs_encoder_set_audio)(g.audio, (a.obs_get_audio)());
            (a.obs_output_set_video_encoder)(g.salida, g.video);
            (a.obs_output_set_audio_encoder)(g.salida, g.audio, 0);
            if !(a.obs_output_start)(g.salida) {
                let e = texto((a.obs_output_get_last_error)(g.salida));
                self.soltar_grabacion(&g);
                return Err(if e.is_empty() { "No se pudo iniciar la grabación.".into() } else { e });
            }
            self.grabacion = Some(g);
        }
        Ok(())
    }

    /// Pide parar. El archivo se cierra solo; `revisar` avisa cuando ya está guardado.
    pub fn detener(&mut self) {
        if let Some(g) = self.grabacion.as_mut().filter(|g| g.cerrando.is_none()) {
            g.cerrando = Some(Instant::now());
            unsafe { (self.api.obs_output_stop)(g.salida) };
        }
    }

    /// Se llama varias veces por segundo: nota cuando la grabación terminó, pedida o no.
    pub fn revisar(&mut self) -> Option<Aviso> {
        let g = self.grabacion.as_ref()?;
        let viva = unsafe { (self.api.obs_output_active)(g.salida) };
        let (pedida, vencida) = (g.cerrando.is_some(), g.cerrando.is_some_and(|t| t.elapsed() > CIERRE));
        if viva && !vencida {
            return None;
        }
        let g = self.grabacion.take()?;
        let error = unsafe { texto((self.api.obs_output_get_last_error)(g.salida)) };
        if vencida {
            unsafe { (self.api.obs_output_force_stop)(g.salida) };
        }
        self.soltar_grabacion(&g);
        Some(if pedida && !vencida && error.is_empty() {
            Aviso::Guardada(g.ruta)
        } else if error.is_empty() {
            Aviso::Cortada(format!("La grabación se cortó. Revisa el archivo {}", g.ruta.display()))
        } else {
            Aviso::Cortada(error)
        })
    }

    fn soltar_grabacion(&self, g: &Grabacion) {
        unsafe {
            (self.api.obs_output_release)(g.salida); // libobs acepta NULL en los tres
            (self.api.obs_encoder_release)(g.video);
            (self.api.obs_encoder_release)(g.audio);
        }
    }

    /// Quita lo que esté en vivo (al cerrar el programa).
    pub fn vaciar_en_vivo(&mut self) {
        self.en_vivo = null_mut();
        unsafe {
            (self.api.obs_set_output_source)(0, null_mut());
            (self.api.obs_transition_clear)(self.corte);
            (self.api.obs_transition_clear)(self.fundido);
        }
    }
}

impl Drop for Motor {
    /// Apaga libobs. Las fuentes y las pantallas se sueltan antes (lo hace `Estudio::apagar`).
    fn drop(&mut self) {
        self.detener();
        while self.grabacion.is_some() {
            if self.revisar().is_none() {
                std::thread::sleep(Duration::from_millis(30));
            }
        }
        unsafe {
            (self.api.obs_set_output_source)(0, null_mut());
            (self.api.obs_source_release)(self.corte);
            (self.api.obs_source_release)(self.fundido);
            for _ in 0..10 {
                if !(self.api.obs_wait_for_destroy_queue)() {
                    break;
                }
            }
            (self.api.obs_shutdown)();
        }
    }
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
