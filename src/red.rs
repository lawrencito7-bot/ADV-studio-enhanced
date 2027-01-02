//! Descargas por https, con la seguridad y los certificados del propio Windows.

use crate::idioma::t;
use std::io::Read;
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

fn agente() -> ureq::Agent {
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(true)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .user_agent(concat!("ADV-Studio/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// Baja un archivo a memoria. `avance` recibe de 0 a 1 y responde `false` para cancelar.
pub fn bajar(url: &str, tope: u64, mut avance: impl FnMut(f32) -> bool) -> Result<Vec<u8>, String> {
    let mut r = agente().get(url).call().map_err(|e| e.to_string())?;
    let total = r.headers().get("content-length").and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    if total.is_some_and(|t| t > tope) {
        return Err(t("el archivo es mucho más grande de lo esperado").into());
    }
    let mut cuerpo = r.body_mut().as_reader().take(tope + 1);
    let (mut v, mut buf) = (Vec::with_capacity(total.unwrap_or(0) as usize), vec![0; 1 << 16]);
    loop {
        let n = cuerpo.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        v.extend_from_slice(&buf[..n]);
        if v.len() as u64 > tope {
            return Err(t("el archivo es mucho más grande de lo esperado").into());
        }
        if !avance(total.map_or(0., |t| v.len() as f32 / t as f32).min(1.)) {
            return Err(t("descarga cancelada").into());
        }
    }
    if total.is_some_and(|t| t != v.len() as u64) {
        return Err(t("la descarga se cortó").into());
    }
    Ok(v)
}
