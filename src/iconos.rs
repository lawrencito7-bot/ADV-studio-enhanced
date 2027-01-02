//! Los iconos del ADV en Python, como SVG de un solo trazo.

use gpui::{AssetSource, Hsla, SharedString, Svg, prelude::*, px, svg};
use std::borrow::Cow;

pub struct Iconos;

fn dibujo(n: &str) -> Option<&'static str> {
    Some(match n {
        "mas" => r#"<path d="M9 3.5V14.5M3.5 9H14.5"/>"#,
        "ajustes" => {
            r#"<circle cx="9" cy="9" r="2.3"/><path d="M9 1.8v2.4M9 13.8v2.4M1.8 9h2.4M13.8 9h2.4M3.9 3.9l1.7 1.7M12.4 12.4l1.7 1.7M14.1 3.9l-1.7 1.7M5.6 12.4l-1.7 1.7"/><circle cx="9" cy="9" r="4.9"/>"#
        }
        "antena" => {
            r#"<circle cx="9" cy="9" r="1.3"/><path d="M6 6a4.2 4.2 0 0 0 0 6M12 6a4.2 4.2 0 0 1 0 6M3.9 3.9a7.2 7.2 0 0 0 0 10.2M14.1 3.9a7.2 7.2 0 0 1 0 10.2"/>"#
        }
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
        "izquierda" => r#"<path d="M14.5 9h-11M8 4.5L3.5 9L8 13.5"/>"#,
        "derecha" => r#"<path d="M3.5 9h11M10 4.5L14.5 9L10 13.5"/>"#,
        "cuadricula" => {
            r#"<rect x="2.8" y="3.4" width="5" height="5" rx="1.2"/><rect x="10.2" y="3.4" width="5" height="5" rx="1.2"/><rect x="2.8" y="10.2" width="5" height="5" rx="1.2"/><rect x="10.2" y="10.2" width="5" height="5" rx="1.2"/>"#
        }
        "clip" => r#"<path d="M14.6 9A5.6 5.6 0 1 1 9 3.4h4M10.8 1.2L13 3.4L10.8 5.6"/><path fill="black" d="M7.6 6.8v4.4L11 9Z"/>"#,
        "libro" => {
            r#"<path d="M9 4.6C7.4 3.4 5 3.2 2.6 3.6v10.2c2.4-.4 4.8-.2 6.4 1c1.6-1.2 4-1.4 6.4-1V3.6C13 3.2 10.6 3.4 9 4.6ZM9 4.6v10.2"/>"#
        }
        "texto" => r#"<path d="M4 5.6V4h10v1.6M9 4v10.4M7 14.4h4"/>"#,
        "marca" => r#"<path d="M5 15.4V2.8h8.6l-2 3.2l2 3.2H5"/>"#,
        "pantalla" => r#"<rect x="2" y="3" width="14" height="9.4" rx="1.6"/><path d="M9 12.4v2.8M6 15.2h6"/>"#,
        "mic" => r#"<rect x="6.6" y="1.8" width="4.8" height="8.6" rx="2.4"/><path d="M3.8 8.6a5.2 5.2 0 0 0 10.4 0M9 13.8v2.4"/>"#,
        "celular" => r#"<rect x="5" y="1.8" width="8" height="14.4" rx="1.8"/><path d="M8 13.6h2"/>"#,
        "teclado" => {
            r#"<rect x="1.8" y="4.4" width="14.4" height="9.2" rx="1.6"/><path d="M4.6 7.4h.1M7.5 7.4h.1M10.4 7.4h.1M13.3 7.4h.1M6 10.8h6"/>"#
        }
        "guardar" => r#"<path d="M3.4 3.4h8.8l2.4 2.4v8.8H3.4ZM6 3.4v3.8h5V3.4M6 14.6v-4h6v4"/>"#,
        "mezcla" => r#"<path d="M4.5 2.6v12.8M9 2.6v12.8M13.5 2.6v12.8"/><path stroke-width="3" d="M3.4 11h2.2M7.9 5.6h2.2M12.4 9h2.2"/>"#,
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
        let d = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ui"));
        for r in std::fs::read_dir(d).unwrap().map(|e| e.unwrap().path()).chain([d.with_extension("rs")]) {
            let c = std::fs::read_to_string(r).unwrap();
            for trozo in c.split("icono(\"").skip(1) {
                let n = trozo.split('"').next().unwrap();
                assert!(super::dibujo(n).is_some(), "falta el icono {n}");
            }
        }
    }
}
