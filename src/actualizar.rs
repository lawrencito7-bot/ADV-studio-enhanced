//! Actualizaciones desde GitHub. Solo se acepta el instalador de este repositorio, por https, y si su contenido coincide
//! con la huella SHA-256 que publica GitHub. Si algo no cuadra no se instala nada.

use crate::idioma::t;
use crate::red::bajar;
use crate::tf;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

pub const REPO: &str = "lawrencito7-bot/ADV-studio-enhanced";
const ARCHIVO: &str = "ADV-Studio-Rust-Setup.exe";
/// Las versiones en Rust llevan este prefijo, para no confundirlas con las de Python del mismo repositorio.
const PREFIJO: &str = "rust-v";

#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    pub numero: String,
    url: String,
    sha256: String,
}

fn partes(v: &str) -> Vec<u32> {
    v.split('.').map(|n| n.parse().unwrap_or(0)).collect()
}

/// La versión más nueva que la actual, si la hay y es de fiar.
fn elegir(lanzamientos: &Value, actual: &str) -> Option<Version> {
    let una = |r: &Value| {
        let numero = r["tag_name"].as_str()?.strip_prefix(PREFIJO)?.to_string();
        if r["draft"] == true || r["prerelease"] == true {
            return None;
        }
        let a = r["assets"].as_array()?.iter().find(|a| a["name"] == ARCHIVO)?;
        let (url, huella) = (a["browser_download_url"].as_str()?, a["digest"].as_str()?.strip_prefix("sha256:")?);
        let bien = url.starts_with(&format!("https://github.com/{REPO}/releases/download/")) && huella.len() == 64;
        bien.then(|| Version { numero, url: url.into(), sha256: huella.to_lowercase() })
    };
    let v = lanzamientos.as_array()?.iter().filter_map(una).max_by_key(|v| partes(&v.numero))?;
    (partes(&v.numero) > partes(actual)).then_some(v)
}

pub fn buscar() -> Result<Option<Version>, String> {
    let t = bajar(&format!("https://api.github.com/repos/{REPO}/releases?per_page=20"), 5_000_000, |_| true)
        .map_err(|e| tf!("No se pudo buscar actualizaciones: {}", e))?;
    Ok(elegir(&serde_json::from_slice(&t).unwrap_or_default(), env!("CARGO_PKG_VERSION")))
}

fn coincide(datos: &[u8], sha256: &str) -> bool {
    Sha256::digest(datos).iter().map(|b| format!("{b:02x}")).collect::<String>() == sha256
}

/// Descarga el instalador y lo comprueba. Devuelve dónde quedó.
pub fn descargar(v: &Version, avance: impl FnMut(f32) -> bool) -> Result<PathBuf, String> {
    let datos = bajar(&v.url, 1_000_000_000, avance).map_err(|e| tf!("No se pudo descargar la actualización: {}", e))?;
    if !coincide(&datos, &v.sha256) {
        return Err(t("La actualización descargada no coincide con la publicada. No se instaló nada.").into());
    }
    let r = std::env::temp_dir().join(ARCHIVO);
    std::fs::write(&r, datos).map_err(|e| tf!("No se pudo guardar la actualización: {}", e))?;
    Ok(r)
}

/// Abre el instalador en silencio; al terminar vuelve a abrir ADV Studio. Hay que cerrar el programa enseguida.
pub fn instalar(r: &std::path::Path) -> Result<(), String> {
    std::process::Command::new(r)
        .args(["/VERYSILENT", "/NORESTART", "/CLOSEAPPLICATIONS", "/ABRIR=si"])
        .spawn()
        .map(drop)
        .map_err(|e| tf!("No se pudo abrir el instalador: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn l(tag: &str, url: &str, huella: &str) -> Value {
        json!({"tag_name": tag, "assets": [{"name": ARCHIVO, "browser_download_url": url, "digest": huella}]})
    }

    #[test]
    fn solo_acepta_lo_mas_nuevo_y_de_fiar() {
        let bueno = |v: &str| format!("https://github.com/{REPO}/releases/download/rust-v{v}/{ARCHIVO}");
        let h = format!("sha256:{}", "a".repeat(64));
        let lista = json!([
            l("v9.0.0", &bueno("9.0.0"), &h), // la de Python
            l("rust-v0.9.0", &bueno("0.9.0"), &h),
            l("rust-v0.10.0", &bueno("0.10.0"), &h),
            l("rust-v0.11.0", "https://otro.sitio/x.exe", &h),
            l("rust-v0.12.0", &bueno("0.12.0"), ""),
        ]);
        assert_eq!(elegir(&lista, "0.9.0").unwrap().numero, "0.10.0");
        assert_eq!(elegir(&lista, "0.10.0"), None);
        assert_eq!(elegir(&json!({"message": "límite"}), "0.1.0"), None);
    }

    #[test]
    fn la_huella_tiene_que_coincidir() {
        assert!(coincide(b"abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
        assert!(!coincide(b"abd", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
    }
}
