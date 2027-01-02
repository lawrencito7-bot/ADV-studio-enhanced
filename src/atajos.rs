//! Atajos de teclado que el usuario puede cambiar. Se guardan igual que en el ADV en Python («Ctrl+R», «Space»...).

use gpui::Keystroke;
use serde_json::Value;

/// Clave guardada, nombre y tecla de fábrica.
pub const ACCIONES: [(&str, &str, &str); 22] = [
    ("effect", "Transición", "Space"),
    ("cut", "Corte", "Return"),
    ("record", "Grabar o detener", "Ctrl+R"),
    ("stream", "Transmitir o detener", ""),
    ("clip", "Guardar clip", "Ctrl+G"),
    ("mark", "Marcar momento", "Ctrl+K"),
    ("title", "Mostrar u ocultar título", "Ctrl+L"),
    ("bible", "Mostrar u ocultar Biblia", "Ctrl+B"),
    ("subs", "Empezar o pausar subtítulos", "Ctrl+U"),
    ("playlist_next", "Lista: siguiente video", "Ctrl+Right"),
    ("multiview", "Abrir Multiview", "Ctrl+M"),
    ("see_bible", "Ir a Biblia", "F1"),
    ("see_production", "Ir a Producción", "F2"),
    ("see_audio", "Ir a Audio", "F3"),
    ("overlay1", "Overlay 1", "Ctrl+1"),
    ("overlay2", "Overlay 2", "Ctrl+2"),
    ("overlay3", "Overlay 3", "Ctrl+3"),
    ("overlay4", "Overlay 4", "Ctrl+4"),
    ("overlay5", "Overlay 5", "Ctrl+5"),
    ("overlay6", "Overlay 6", "Ctrl+6"),
    ("overlay7", "Overlay 7", "Ctrl+7"),
    ("overlay8", "Overlay 8", "Ctrl+8"),
];

/// Cómo se escribe una tecla. `None` si solo es Ctrl, Mayús o Alt.
pub fn escrita(k: &Keystroke) -> Option<String> {
    let n = match k.key.as_str() {
        "" | "control" | "shift" | "alt" | "platform" | "function" | "ctrl" | "win" => return None,
        "enter" => "Return".to_string(),
        n => {
            let mut c = n.chars();
            c.next().map(|p| p.to_uppercase().chain(c).collect()).unwrap_or_default()
        }
    };
    let m = &k.modifiers;
    let antes = [(m.control, "Ctrl+"), (m.alt, "Alt+"), (m.shift, "Shift+")];
    Some(antes.iter().filter(|a| a.0).map(|a| a.1).collect::<String>() + &n)
}

/// La tecla de una acción: la del usuario o la de fábrica. Vacía = ninguna.
pub fn tecla<'a>(v: &'a Value, accion: &str) -> &'a str {
    let base = ACCIONES.iter().find(|a| a.0 == accion).map_or("", |a| a.2);
    v[accion].as_str().unwrap_or(base)
}

pub fn accion(v: &Value, t: &str) -> Option<&'static str> {
    ACCIONES.iter().find(|a| tecla(v, a.0) == t).map(|a| a.0)
}

/// Pone una tecla a una acción y se la quita a la que la tuviera.
pub fn poner(v: &Value, para: &str, t: &str) -> Value {
    let mut n = if v.is_object() { v.clone() } else { serde_json::json!({}) };
    if let Some(otra) = accion(v, t).filter(|o| *o != para && !t.is_empty()) {
        n[otra] = "".into();
    }
    n[para] = t.into();
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_teclas_se_escriben_y_se_encuentran() {
        let k = |t: &'static str| escrita(&Keystroke::parse(t).unwrap()).unwrap();
        assert_eq!(
            (k("ctrl-r"), k("enter"), k("space"), k("ctrl-shift-f5")),
            ("Ctrl+R".into(), "Return".into(), "Space".into(), "Ctrl+Shift+F5".into())
        );
        let v = Value::Null;
        assert_eq!((accion(&v, "Ctrl+R"), accion(&v, "Ctrl+Right"), accion(&v, "Q")), (Some("record"), Some("playlist_next"), None));
    }

    #[test]
    fn una_tecla_es_de_una_sola_accion() {
        let v = poner(&Value::Null, "stream", "Ctrl+R");
        assert_eq!((tecla(&v, "stream"), tecla(&v, "record"), accion(&v, "Ctrl+R")), ("Ctrl+R", "", Some("stream")));
        assert_eq!(tecla(&poner(&v, "stream", ""), "stream"), "");
    }
}
