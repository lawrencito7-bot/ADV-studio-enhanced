//! Lo que se guarda entre una vez y otra. Usa el mismo formato que el ADV Studio en Python (config.json).
//! La primera vez copia de ahí los inputs, las escenas y los ajustes; ese archivo nunca se modifica.

use crate::tf;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub ancho: u32,
    pub alto: u32,
    pub fps: u32,
    pub video_kbps: i64,
    pub audio_kbps: i64,
    /// Codificar con la tarjeta gráfica si se puede.
    pub gpu: bool,
    pub carpeta: PathBuf,
    pub transicion: String,
    pub transicion_ms: u32,
    pub servidor: String,
    pub clave: String,
    pub maestro: f32,
    pub biblia: Option<PathBuf>,
    pub titulos: Vec<(String, String)>,
    /// Claves que este programa todavía no usa; se conservan al guardar.
    otros: Map<String, Value>,
}

/// Todo el archivo: ajustes e inputs tal como se guardaron.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Guardado {
    pub cfg: Config,
    pub inputs: Vec<Value>,
}

fn casa() -> PathBuf {
    std::env::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

impl Default for Config {
    fn default() -> Self {
        Self {
            ancho: 1280,
            alto: 720,
            fps: 30,
            video_kbps: 4000,
            audio_kbps: 160,
            gpu: false,
            carpeta: casa().join("Videos").join("Cultos"),
            transicion: "fade".into(),
            transicion_ms: 500,
            servidor: "rtmp://a.rtmp.youtube.com/live2".into(),
            clave: String::new(),
            maestro: 1.0,
            biblia: None,
            titulos: Vec::new(),
            otros: Map::new(),
        }
    }
}

pub fn carpeta_datos() -> PathBuf {
    std::env::var_os("APPDATA").map_or_else(|| casa().join(".adv-studio-rust"), |b| PathBuf::from(b).join("ADV-Studio-Rust"))
}

fn archivo() -> PathBuf {
    carpeta_datos().join("config.json")
}

fn respaldo(r: &Path) -> PathBuf {
    r.with_extension("anterior.json")
}

/// Espacio libre del disco donde está una carpeta, en bytes.
pub fn espacio_libre(carpeta: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let (r, mut libre) = (carpeta.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>(), 0);
        let nada = std::ptr::null_mut();
        // SAFETY: `r` termina en cero y vive durante la llamada.
        (unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(r.as_ptr(), &mut libre, nada, nada) } != 0).then_some(libre)
    }
    #[cfg(not(windows))]
    {
        let _ = carpeta;
        None
    }
}

/// Donde guarda sus cosas el ADV Studio en Python.
pub fn carpeta_python() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|b| PathBuf::from(b).join("ADV-Transmiter-Studio"))
}

impl Guardado {
    /// Lo propio si existe; si no, lo del ADV Studio actual; si no, lo de fábrica.
    pub fn cargar() -> Self {
        let python = carpeta_python().unwrap_or_else(|| casa().join(".adv-transmiter-studio"));
        Self::de(&[archivo(), respaldo(&archivo()), python.join("config.json")])
    }

    fn de(rutas: &[PathBuf]) -> Self {
        rutas.iter().find_map(|r| Self::de_json(&std::fs::read_to_string(r).ok()?)).unwrap_or_default()
    }

    /// Lo que falte o no tenga sentido se queda con el valor de fábrica. `None` si no es un archivo de ADV.
    pub fn de_json(texto: &str) -> Option<Self> {
        let raiz: Value = serde_json::from_str(texto.trim_start_matches('\u{feff}')).ok()?;
        let v = raiz.get("config")?.as_object()?.clone();
        let mut c = Config::default();
        let num = |k: &str, min: i64, max: i64| v.get(k)?.as_i64().filter(|n| (min..=max).contains(n));
        let txt = |k: &str| v.get(k)?.as_str().map(str::to_string);
        if let Some((w, h)) = txt("resolution").and_then(|r| {
            let (w, h) = r.split_once('x')?;
            Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))
        }) && (160..=7680).contains(&w)
            && (90..=4320).contains(&h)
        {
            (c.ancho, c.alto) = (w, h);
        }
        c.fps = num("fps", 1, 240).map_or(c.fps, |n| n as u32);
        c.video_kbps = num("video_bitrate", 100, 200_000).unwrap_or(c.video_kbps);
        c.audio_kbps = num("audio_bitrate", 32, 512).unwrap_or(c.audio_kbps);
        c.gpu = txt("video_encoder").is_some_and(|t| t == "gpu");
        c.transicion = txt("transition").filter(|t| t != "cut").unwrap_or(c.transicion);
        c.transicion_ms = num("transition_ms", 50, 10_000).map_or(c.transicion_ms, |n| n as u32);
        c.servidor = txt("stream_url").unwrap_or(c.servidor);
        c.clave = txt("stream_key").unwrap_or_default();
        c.maestro = v.get("master_volume").and_then(Value::as_f64).map_or(1.0, |n| n.clamp(0.0, 1.0) as f32);
        c.biblia = txt("bible_path").filter(|t| !t.is_empty()).map(Into::into);
        if let Some(d) = txt("record_dir").filter(|d| !d.trim().is_empty()) {
            c.carpeta = PathBuf::from(d);
        }
        if let Some(t) = v.get("titles").and_then(Value::as_array) {
            let par = |x: &Value| Some((x.get(0)?.as_str()?.to_string(), x.get(1)?.as_str()?.to_string()));
            c.titulos = t.iter().filter_map(par).collect();
        }
        c.otros = v;
        let inputs = raiz.get("inputs").and_then(Value::as_array).cloned().unwrap_or_default();
        Some(Self { cfg: c, inputs })
    }

    pub fn a_json(&self) -> Value {
        let c = &self.cfg;
        let mut v = c.otros.clone();
        let nuevo = json!({
            "resolution": format!("{}x{}", c.ancho, c.alto), "fps": c.fps, "video_bitrate": c.video_kbps,
            "audio_bitrate": c.audio_kbps, "video_encoder": if c.gpu { "gpu" } else { "x264" },
            "record_dir": c.carpeta, "transition": c.transicion, "transition_ms": c.transicion_ms,
            "stream_url": c.servidor, "stream_key": c.clave, "master_volume": c.maestro,
            "bible_path": c.biblia, "titles": c.titulos, "schema": 2,
        });
        v.extend(nuevo.as_object().cloned().unwrap_or_default());
        json!({ "config": v, "inputs": self.inputs })
    }

    /// Escribe primero un archivo aparte, para no dejar el bueno a medias si algo falla.
    pub fn guardar(&self) -> Result<(), String> {
        self.guardar_en(&archivo()).map_err(|e| tf!("No se pudieron guardar los cambios: {}", e))
    }

    fn guardar_en(&self, ruta: &Path) -> std::io::Result<()> {
        if let Some(d) = ruta.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = ruta.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&self.a_json())?)?;
        // El anterior queda de respaldo, por si este se daña.
        let _ = std::fs::copy(ruta, respaldo(ruta));
        std::fs::rename(tmp, ruta)
    }
}

impl Config {
    /// Un ajuste que solo entiende otra parte del programa (escenas, overlays...).
    pub fn otro(&self, k: &str) -> &Value {
        self.otros.get(k).unwrap_or(&Value::Null)
    }

    /// A dónde se transmite: el principal y, si está encendido, el segundo.
    pub fn destinos(&self) -> Vec<(String, String)> {
        let x = |k: &str| self.otro(k).as_str().unwrap_or_default().to_string();
        let segundo = (self.otro("stream2_on") == true).then(|| (x("stream2_url"), x("stream2_key")));
        std::iter::once((self.servidor.clone(), self.clave.clone())).chain(segundo).collect()
    }

    pub fn poner_otro(&mut self, k: &str, v: Value) {
        self.otros.insert(k.into(), v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEJO: &str = r#"{"config":{"resolution":"1920x1080","fps":60,"record_dir":"D:\\Cultos","transition_ms":800,
        "titles":[["Lawrence","Pastor"]],"remote_pin":"1234","scenes":[{"name":"Uno","items":[]}]},"inputs":[{"type":"camera"}]}"#;

    #[test]
    fn toma_los_ajustes_del_adv_actual() {
        let g = Guardado::de_json(VIEJO).unwrap();
        let c = &g.cfg;
        assert_eq!((c.ancho, c.alto, c.fps, c.transicion_ms), (1920, 1080, 60, 800));
        assert_eq!(c.carpeta, PathBuf::from("D:\\Cultos"));
        assert_eq!(c.titulos, [("Lawrence".to_string(), "Pastor".to_string())]);
        assert_eq!((g.inputs.len(), c.video_kbps), (1, 4000));
    }

    #[test]
    fn guardar_conserva_lo_que_todavia_no_se_usa() {
        let g = Guardado::de_json(VIEJO).unwrap();
        let otra = Guardado::de_json(&g.a_json().to_string()).unwrap();
        assert_eq!(otra.cfg.otro("remote_pin"), "1234");
        assert_eq!(otra.cfg.otro("scenes")[0]["name"], "Uno");
        assert_eq!(otra.inputs, g.inputs);
    }

    #[test]
    fn el_segundo_destino_solo_cuenta_si_esta_encendido() {
        let mut c = Config { clave: "a".into(), ..Config::default() };
        c.poner_otro("stream2_url", "rtmp://b".into());
        assert_eq!(c.destinos().len(), 1);
        c.poner_otro("stream2_on", true.into());
        assert_eq!(c.destinos()[1], ("rtmp://b".to_string(), String::new()));
    }

    #[test]
    fn un_archivo_roto_o_absurdo_no_rompe_nada() {
        assert!(Guardado::de_json("no es json").is_none());
        let g = Guardado::de_json(r#"{"config":{"resolution":"0x0","fps":0,"record_dir":" "}}"#).unwrap();
        assert_eq!((g.cfg.ancho, g.cfg.fps, &g.cfg.carpeta), (1280, 30, &Config::default().carpeta));
    }

    #[test]
    fn lo_propio_va_antes_que_lo_del_python_y_el_python_no_se_toca() {
        let d = std::env::temp_dir().join(format!("adv-prueba-{}", std::process::id()));
        let (propio, python) = (d.join("rust/config.json"), d.join("python.json"));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(&python, VIEJO).unwrap();
        let mut g = Guardado::de(&[propio.clone(), python.clone()]);
        assert_eq!(g.cfg.fps, 60);
        g.cfg.fps = 25;
        g.guardar_en(&propio).unwrap();
        assert_eq!(Guardado::de(&[propio, python.clone()]).cfg.fps, 25);
        assert_eq!(std::fs::read_to_string(&python).unwrap(), VIEJO);
        // Si el archivo se daña, se recupera lo de la vez anterior.
        let propio = d.join("rust/config.json");
        g.cfg.fps = 50;
        g.guardar_en(&propio).unwrap();
        std::fs::write(&propio, "{dañado").unwrap();
        assert_eq!(Guardado::de(&[propio.clone(), respaldo(&propio), python]).cfg.fps, 25);
        std::fs::remove_dir_all(d).unwrap();
    }
}
