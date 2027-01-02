//! Lee la configuración del ADV Studio actual (Python), para empezar con los mismos ajustes. No la modifica.

use serde_json::Value;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub ancho: u32,
    pub alto: u32,
    pub fps: u32,
    pub video_kbps: i64,
    pub audio_kbps: i64,
    pub carpeta: PathBuf,
    pub transicion_ms: u32,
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
            carpeta: casa().join("Videos").join("Cultos"),
            transicion_ms: 500,
        }
    }
}

impl Config {
    pub fn cargar() -> Self {
        let base = std::env::var_os("APPDATA").map(|b| PathBuf::from(b).join("ADV-Transmiter-Studio"));
        let ruta = base.unwrap_or_else(|| casa().join(".adv-transmiter-studio")).join("config.json");
        std::fs::read_to_string(ruta).map(|t| Self::de_json(&t)).unwrap_or_default()
    }

    /// Lo que falte o no tenga sentido se queda con el valor de fábrica.
    pub fn de_json(texto: &str) -> Self {
        let mut c = Self::default();
        let Ok(raiz) = serde_json::from_str::<Value>(texto) else { return c };
        let v = &raiz["config"];
        let num = |k: &str, min: i64, max: i64| v[k].as_i64().filter(|n| (min..=max).contains(n));
        if let Some((w, h)) = v["resolution"].as_str().and_then(|r| r.split_once('x'))
            && let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>())
            && (160..=7680).contains(&w)
            && (90..=4320).contains(&h)
        {
            (c.ancho, c.alto) = (w, h);
        }
        c.fps = num("fps", 1, 240).map_or(c.fps, |n| n as u32);
        c.video_kbps = num("video_bitrate", 100, 200_000).unwrap_or(c.video_kbps);
        c.audio_kbps = num("audio_bitrate", 32, 512).unwrap_or(c.audio_kbps);
        c.transicion_ms = num("transition_ms", 50, 10_000).map_or(c.transicion_ms, |n| n as u32);
        if let Some(d) = v["record_dir"].as_str().filter(|d| !d.trim().is_empty()) {
            c.carpeta = PathBuf::from(d);
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toma_los_ajustes_del_adv_actual() {
        let c = Config::de_json(r#"{"config":{"resolution":"1920x1080","fps":60,"record_dir":"D:\\Cultos","transition_ms":800}}"#);
        assert_eq!((c.ancho, c.alto, c.fps, c.transicion_ms), (1920, 1080, 60, 800));
        assert_eq!(c.carpeta, PathBuf::from("D:\\Cultos"));
        assert_eq!(c.video_kbps, 4000);
    }

    #[test]
    fn un_archivo_roto_o_absurdo_no_rompe_nada() {
        assert_eq!(Config::de_json("no es json"), Config::default());
        assert_eq!(Config::de_json(r#"{"config":{"resolution":"0x0","fps":0,"record_dir":" "}}"#), Config::default());
    }
}
