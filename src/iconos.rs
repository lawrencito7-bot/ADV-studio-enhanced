//! Los iconos del ADV en Python, como SVG de un solo trazo.

use gpui::{AssetSource, Hsla, SharedString, Svg, prelude::*, px, svg};
use std::borrow::Cow;

pub struct Iconos;

fn dibujo(n: &str) -> Option<&'static str> {
    Some(match n {
        "mas" => r#"<path d="M9 3.5V14.5M3.5 9H14.5"/>"#,
        "ajustes" => r#"<circle cx="9" cy="9" r="2.3"/><path d="M9 1.8v2.4M9 13.8v2.4M1.8 9h2.4M13.8 9h2.4M3.9 3.9l1.7 1.7M12.4 12.4l1.7 1.7M14.1 3.9l-1.7 1.7M5.6 12.4l-1.7 1.7"/><circle cx="9" cy="9" r="4.9"/>"#,
        "antena" => r#"<circle cx="9" cy="9" r="1.3"/><path d="M6 6a4.2 4.2 0 0 0 0 6M12 6a4.2 4.2 0 0 1 0 6M3.9 3.9a7.2 7.2 0 0 0 0 10.2M14.1 3.9a7.2 7.2 0 0 1 0 10.2"/>"#,
        "play" => r#"<path fill="black" d="M5.5 3.5L14.5 9L5.5 14.5Z"/>"#,
        "pausa" => r#"<path stroke-width="3.2" d="M6 4.5v9M12 4.5v9"/>"#,
        "reiniciar" => r#"<path d="M13.8 6.5A5.5 5.5 0 1 0 14.5 9M14 3v3.6h-3.6"/>"#,
        "minimizar" => r#"<path d="M4 9h10"/>"#,
        "maximizar" => r#"<rect x="4.2" y="4.2" width="9.6" height="9.6" rx="1.6"/>"#,
        "cerrar" => r#"<path d="M4.5 4.5l9 9M13.5 4.5l-9 9"/>"#,
        "flecha" => r#"<path d="M4.5 7L9 11.5L13.5 7"/>"#,
        "arriba" => r#"<path d="M9 14.5v-11M4.5 8L9 3.5L13.5 8"/>"#,
        "abajo" => r#"<path d="M9 3.5v11M4.5 10L9 14.5L13.5 10"/>"#,
        "ojo" => r#"<path d="M1.8 9S4.5 4.2 9 4.2S16.2 9 16.2 9S13.5 13.8 9 13.8S1.8 9 1.8 9Z"/><circle cx="9" cy="9" r="2"/>"#,
        "ojo-no" => r#"<path d="M1.8 9S4.5 4.2 9 4.2S16.2 9 16.2 9S13.5 13.8 9 13.8S1.8 9 1.8 9ZM3.5 14.5l11-11"/>"#,
        _ => return None,
    })
}

impl AssetSource for Iconos {
    fn load(&self, n: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(dibujo(n).map(|d| {
            let s = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" width="18" height="18" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{d}</svg>"#
            );
            Cow::Owned(s.into_bytes())
        }))
    }

    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

pub fn icono(n: &'static str, color: Hsla) -> Svg {
    svg().path(n).size(px(16.)).flex_none().text_color(color)
}

#[cfg(test)]
mod tests {
    #[test]
    fn estan_todos_los_iconos_que_se_usan() {
        let usados = [include_str!("ui.rs"), include_str!("ui/produccion.rs"), include_str!("ui/hojas.rs"), include_str!("ui/otras.rs")];
        for trozo in usados.iter().flat_map(|t| t.split("icono(\"").skip(1)) {
            let n = trozo.split('"').next().unwrap();
            assert!(super::dibujo(n).is_some(), "falta el icono {n}");
        }
    }
}
