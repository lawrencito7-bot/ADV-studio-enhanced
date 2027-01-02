//! Español e inglés. En el código los textos se escriben en español; `assets/en.tsv` trae cada uno en inglés.
//! Una prueba revisa que no falte ninguno.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

static INGLES: AtomicBool = AtomicBool::new(false);
static PALABRAS: LazyLock<HashMap<&'static str, &'static str>> =
    LazyLock::new(|| include_str!("../assets/en.tsv").lines().filter_map(|l| l.split_once('\t')).collect());

pub fn usar(ingles: bool) {
    INGLES.store(ingles, Ordering::Relaxed);
}

pub fn es_ingles() -> bool {
    INGLES.load(Ordering::Relaxed)
}

/// ¿La computadora está en otro idioma que no es español?
pub fn sistema_en_ingles() -> bool {
    #[cfg(windows)]
    {
        // El idioma principal son los 10 bits de abajo; 0x0A es español.
        (unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() }) & 0x3FF != 0x0A
    }
    #[cfg(not(windows))]
    {
        std::env::var("LANG").is_ok_and(|l| l.starts_with("en"))
    }
}

/// El texto en el idioma elegido.
pub fn t(es: &'static str) -> &'static str {
    if es_ingles() { PALABRAS.get(es).copied().unwrap_or(es) } else { es }
}

/// Como `t`, pero cada `{}` se cambia por un valor.
pub fn formato(es: &'static str, v: &[&dyn Display]) -> String {
    let mut partes = t(es).split("{}");
    let mut s = partes.next().unwrap_or_default().to_string();
    for (i, p) in partes.enumerate() {
        if let Some(v) = v.get(i) {
            s += &v.to_string();
        }
        s += p;
    }
    s
}

/// `tf!("Grabando en {}", ruta)`
#[macro_export]
macro_rules! tf {
    ($t:literal $(, $v:expr)* $(,)?) => { $crate::idioma::formato($t, &[$(&$v as &dyn std::fmt::Display),*]) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    /// Todos los textos que pasan por `t("…")` o `tf!("…")` en el código.
    fn textos(d: &Path, v: &mut BTreeSet<String>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let r = e.path();
            if r.is_dir() {
                textos(&r, v);
                continue;
            }
            if r.ends_with("idioma.rs") {
                continue;
            }
            let c = std::fs::read_to_string(&r).unwrap().replace('\r', "");
            let c: String = c.split("\n#[cfg(test)]\nmod tests").next().unwrap().into();
            for (i, abre) in c.match_indices("t(").chain(c.match_indices("tf!(")) {
                let antes = c[..i].chars().next_back().unwrap_or(' ');
                let resto = c[i + abre.len()..].trim_start();
                if let Some(resto) = resto.strip_prefix('"').filter(|_| !antes.is_alphanumeric() && !"_.".contains(antes)) {
                    v.insert(resto[..resto.find('"').unwrap()].into());
                }
            }
        }
    }

    #[test]
    fn todo_esta_en_ingles() {
        let mut v = BTreeSet::new();
        textos(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut v);
        // Los que viven en tablas y se traducen al mostrarse.
        v.extend(crate::estudio::TIPOS.iter().flat_map(|t| [t.nombre, t.base]).map(String::from));
        v.extend(crate::estudio::EFECTOS_AUDIO.iter().map(|e| e.nombre.into()));
        v.extend(crate::motor::EFECTOS.iter().map(|e| e.1.into()));
        v.extend(crate::tarjeta::VERSICULOS.iter().chain(&crate::tarjeta::TITULOS).map(|d| d.nombre.into()));
        v.extend(crate::atajos::ACCIONES.iter().filter(|a| !a.0.starts_with("overlay")).map(|a| a.1.into()));
        v.extend(crate::ui::textos_de_tablas().map(String::from));
        let faltan: Vec<_> = v.iter().filter(|t| !PALABRAS.contains_key(t.as_str())).collect();
        assert!(faltan.is_empty(), "faltan en assets/en.tsv:\n{}", faltan.iter().map(|t| format!("{t}\n")).collect::<String>());
        for (es, en) in PALABRAS.iter() {
            assert_eq!(es.matches("{}").count(), en.matches("{}").count(), "{es}");
            assert!(v.contains(*es), "sobra en assets/en.tsv: {es}");
        }
    }

    #[test]
    fn pone_los_valores_en_su_sitio() {
        assert_eq!(formato("a {} b {}", &[&1, &"x"]), "a 1 b x");
        assert_eq!(formato("sin valores", &[]), "sin valores");
    }
}
