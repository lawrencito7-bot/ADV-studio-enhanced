//! La Biblia, desde un archivo que pone el usuario (el programa no trae ningún texto). JSON, TXT o el ZIP de BibleAquifer.

use crate::idioma::t;
use crate::tf;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::Path;

pub type Capitulos = BTreeMap<u32, BTreeMap<u32, String>>;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Biblia {
    /// En el orden del archivo.
    pub libros: Vec<(String, Capitulos)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pasaje {
    pub libro: String,
    pub capitulo: u32,
    pub desde: u32,
    pub hasta: u32,
    pub texto: String,
}

impl Pasaje {
    pub fn cita(&self) -> String {
        let fin = if self.hasta == self.desde { String::new() } else { format!("-{}", self.hasta) };
        format!("{} {}:{}{fin}", self.libro, self.capitulo, self.desde)
    }
}

const LIBROS: [&str; 66] = [
    "Génesis",
    "Éxodo",
    "Levítico",
    "Números",
    "Deuteronomio",
    "Josué",
    "Jueces",
    "Rut",
    "1 Samuel",
    "2 Samuel",
    "1 Reyes",
    "2 Reyes",
    "1 Crónicas",
    "2 Crónicas",
    "Esdras",
    "Nehemías",
    "Ester",
    "Job",
    "Salmos",
    "Proverbios",
    "Eclesiastés",
    "Cantares",
    "Isaías",
    "Jeremías",
    "Lamentaciones",
    "Ezequiel",
    "Daniel",
    "Oseas",
    "Joel",
    "Amós",
    "Abdías",
    "Jonás",
    "Miqueas",
    "Nahúm",
    "Habacuc",
    "Sofonías",
    "Hageo",
    "Zacarías",
    "Malaquías",
    "Mateo",
    "Marcos",
    "Lucas",
    "Juan",
    "Hechos",
    "Romanos",
    "1 Corintios",
    "2 Corintios",
    "Gálatas",
    "Efesios",
    "Filipenses",
    "Colosenses",
    "1 Tesalonicenses",
    "2 Tesalonicenses",
    "1 Timoteo",
    "2 Timoteo",
    "Tito",
    "Filemón",
    "Hebreos",
    "Santiago",
    "1 Pedro",
    "2 Pedro",
    "1 Juan",
    "2 Juan",
    "3 Juan",
    "Judas",
    "Apocalipsis",
];

const OTROS_NOMBRES: [(&str, &str); 5] = [
    ("salmo", "salmos"),
    ("cantaresdesalomon", "cantares"),
    ("cantardeloscantares", "cantares"),
    ("revelacion", "apocalipsis"),
    ("hechosdelosapostoles", "hechos"),
];

/// Minúsculas, sin acentos, espacios ni signos.
pub fn simple(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .filter_map(|c| match c {
            'á' | 'à' | 'ä' => Some('a'),
            'é' | 'è' | 'ë' => Some('e'),
            'í' | 'ì' | 'ï' => Some('i'),
            'ó' | 'ò' | 'ö' => Some('o'),
            'ú' | 'ù' | 'ü' => Some('u'),
            'ñ' => Some('n'),
            c => c.is_ascii_alphanumeric().then_some(c),
        })
        .collect()
}

fn numero(v: &Value) -> Option<u32> {
    v.as_u64().map(|n| n as u32).or_else(|| v.as_str()?.trim().parse().ok())
}

/// Lista u objeto numerado a partir de 1.
fn numerados(v: &Value) -> Vec<(u32, &Value)> {
    match v {
        Value::Array(a) => (1..).zip(a).collect(),
        Value::Object(o) => o.iter().filter_map(|(k, v)| Some((k.trim().parse().ok()?, v))).collect(),
        _ => Vec::new(),
    }
}

fn capitulos(v: &Value) -> Capitulos {
    let versos = |v| numerados(v).into_iter().filter_map(|(n, t)| Some((n, t.as_str()?.trim().to_string()))).collect();
    numerados(v).into_iter().map(|(n, c)| (n, versos(c))).collect()
}

impl Biblia {
    pub fn cargar(ruta: &Path) -> Result<Self, String> {
        let datos = std::fs::read(ruta).map_err(|e| tf!("No se pudo abrir la Biblia: {}", e))?;
        let b = if ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
            Self::de_zip(&datos)?
        } else {
            let t = String::from_utf8_lossy(&datos);
            let t = t.trim_start_matches('\u{feff}');
            serde_json::from_str(t).map_or_else(|_| Self::de_texto(t), |v| Self::de_json(&v))
        };
        if b.libros.iter().all(|(_, c)| c.is_empty()) {
            return Err(t("No se reconoció el formato. Usa un JSON, un TXT o el ZIP Spanish-json.zip de BibleAquifer.").into());
        }
        Ok(b)
    }

    fn poner(&mut self, libro: &str, c: u32, v: u32, t: &str) {
        let i = self.libros.iter().position(|l| l.0 == libro).unwrap_or_else(|| {
            self.libros.push((libro.into(), Capitulos::new()));
            self.libros.len() - 1
        });
        self.libros[i].1.entry(c).or_default().insert(v, t.trim().into());
    }

    fn de_json(raiz: &Value) -> Self {
        let mut b = Self::default();
        // scrollmapper: filas [id, libro, capítulo, versículo, texto]
        if let Some(filas) = raiz["resultset"]["row"].as_array() {
            for f in filas {
                let f = &f["field"];
                if let (Some(l), Some(c), Some(v), Some(t)) = (numero(&f[1]), numero(&f[2]), numero(&f[3]), f[4].as_str())
                    && let Some(l) = LIBROS.get(l.wrapping_sub(1) as usize)
                {
                    b.poner(l, c, v, t);
                }
            }
            return b;
        }
        let d = raiz.get("books").filter(|d| d.is_object() || d.is_array()).unwrap_or(raiz);
        match d {
            Value::Object(o) => {
                for (k, v) in o {
                    // un objeto de números llega desordenado ("1", "10", "2"): manda el número, no la posición
                    let n = k.parse::<usize>().ok().and_then(|n| LIBROS.get(n.wrapping_sub(1)));
                    b.libros.push((n.map_or(k.as_str(), |n| n).into(), capitulos(v)));
                }
                if o.keys().all(|k| k.parse::<u32>().is_ok()) {
                    b.libros.sort_by_key(|l| LIBROS.iter().position(|n| *n == l.0));
                }
            }
            // un renglón por versículo
            Value::Array(a) if a.first().is_some_and(|r| r.get("verse").is_some() && r.get("text").is_some()) => {
                for r in a {
                    let l = ["book", "book_name", "name"].iter().find_map(|k| r.get(*k)).unwrap_or(&Value::Null);
                    let nombre = match numero(l) {
                        Some(n) => LIBROS.get(n.wrapping_sub(1) as usize).copied(),
                        None => l.as_str(),
                    };
                    if let (Some(n), Some(c), Some(v), Some(t)) = (nombre, numero(&r["chapter"]), numero(&r["verse"]), r["text"].as_str()) {
                        b.poner(n, c, v, t);
                    }
                }
            }
            Value::Array(a) => {
                for (i, l) in a.iter().enumerate() {
                    let n = ["name", "book", "nombre", "libro", "title"].iter().find_map(|k| l[*k].as_str()).map(str::trim);
                    let conocido = n.filter(|n| LIBROS.iter().any(|x| simple(x) == simple(n)));
                    let nombre = conocido.or(if a.len() == 66 { Some(LIBROS[i]) } else { n.or(l["abbrev"].as_str()) });
                    if let (Some(n), Some(c)) = (nombre, l.get("chapters")) {
                        b.libros.push((n.into(), capitulos(c)));
                    }
                }
            }
            _ => {}
        }
        b
    }

    /// Renglones como "Juan 3:16 Porque de tal manera..."
    pub(crate) fn de_texto(t: &str) -> Self {
        let mut b = Self::default();
        for r in t.lines() {
            let renglon = || {
                let (antes, despues) = r.trim().split_once(':')?;
                let (libro, c) = antes.rsplit_once(char::is_whitespace)?;
                let fin = despues.find(|c: char| !c.is_ascii_digit())?;
                let texto = despues[fin..].trim_start_matches(|c: char| c.is_whitespace() || c == '|').trim();
                Some((libro.trim(), c.parse().ok()?, despues[..fin].parse().ok()?, texto))
            };
            if let Some((l, c, v, t)) = renglon().filter(|r| !r.3.is_empty()) {
                b.poner(l, c, v, t);
            }
        }
        b
    }

    fn de_zip(datos: &[u8]) -> Result<Self, String> {
        let mal = |_| t("El ZIP de la Biblia está dañado o no es válido.").to_string();
        let mut z = zip::ZipArchive::new(Cursor::new(datos)).map_err(mal)?;
        let es_libro = |n: &str| {
            let base = n.rsplit(['/', '\\']).next().unwrap_or(n);
            base.strip_suffix(".content.json").is_some_and(|b| b.len() == 2 && b.bytes().all(|c| c.is_ascii_digit()))
        };
        let mut nombres: Vec<String> = z.file_names().flatten().filter(|n| es_libro(n)).map(Into::into).collect();
        nombres.sort();
        if nombres.len() != 66 {
            return Err(tf!("El ZIP trae {} libros de 66. Descarga Spanish-json.zip de BibleAquifer.", nombres.len()));
        }
        let mut b = Self::default();
        for n in nombres {
            let mut t = String::new();
            z.by_name(&n).map_err(mal)?.take(50_000_000).read_to_string(&mut t).map_err(|_| tf!("No se pudo leer {}.", n))?;
            let v: Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|_| tf!("No se pudo leer {}.", n))?;
            for i in v.as_array().into_iter().flatten() {
                if let (Some((l, c, v, _)), Some(h)) = (i["title"].as_str().and_then(partes), i["content"].as_str()) {
                    let t = sin_html(h);
                    if !t.is_empty() {
                        b.poner(l.trim(), c, v, &t);
                    }
                }
            }
        }
        Ok(b)
    }

    /// El libro que mejor corresponde a lo escrito: exacto o, si solo hay uno, el que empieza así.
    pub fn libro(&self, t: &str) -> Option<usize> {
        let mut n = simple(t);
        // "II Reyes" = "2 Reyes"
        if let Some((i, resto)) = t.trim().split_once([' ', '.'])
            && ["i", "ii", "iii"].contains(&i.to_lowercase().as_str())
        {
            n = format!("{}{}", i.len(), simple(resto));
        }
        if let Some((_, v)) = OTROS_NOMBRES.iter().find(|o| o.0 == n) {
            n = (*v).into();
        }
        if n.is_empty() {
            return None;
        }
        let nombres: Vec<_> = self.libros.iter().map(|l| simple(&l.0)).collect();
        nombres.iter().position(|l| *l == n).or_else(|| {
            let mut hay = nombres.iter().enumerate().filter(|(_, l)| l.starts_with(&n));
            hay.next().filter(|_| hay.next().is_none()).map(|(i, _)| i)
        })
    }

    pub fn buscar(&self, cita: &str) -> Option<Pasaje> {
        let (l, c, v1, v2) = partes(cita)?;
        self.pasaje(self.libro(l)?, c, v1, v2)
    }

    pub fn pasaje(&self, libro: usize, c: u32, v1: u32, v2: u32) -> Option<Pasaje> {
        let (nombre, caps) = self.libros.get(libro)?;
        let hay: Vec<_> = caps.get(&c)?.range(v1..=v2.max(v1)).collect();
        let (primero, ultimo) = (hay.first()?, hay.last()?);
        let texto =
            if hay.len() == 1 { primero.1.clone() } else { hay.iter().map(|(v, t)| format!("{v} {t}")).collect::<Vec<_>>().join(" ") };
        Some(Pasaje { libro: nombre.clone(), capitulo: c, desde: *primero.0, hasta: *ultimo.0, texto })
    }

    /// El versículo siguiente o el anterior, pasando de capítulo si hace falta.
    pub fn vecino(&self, p: &Pasaje, adelante: bool) -> Option<Pasaje> {
        let i = self.libros.iter().position(|l| l.0 == p.libro)?;
        let caps = &self.libros[i].1;
        let este = caps.get(&p.capitulo)?;
        let (c, v) = if adelante {
            match este.range(p.hasta + 1..).next() {
                Some((v, _)) => (p.capitulo, *v),
                None => caps.range(p.capitulo + 1..).next().and_then(|(c, v)| Some((*c, *v.keys().next()?)))?,
            }
        } else {
            match este.range(..p.desde).next_back() {
                Some((v, _)) => (p.capitulo, *v),
                None => caps.range(..p.capitulo).next_back().and_then(|(c, v)| Some((*c, *v.keys().next_back()?)))?,
            }
        };
        self.pasaje(i, c, v, v)
    }
}

/// "Juan 3:16-18" -> ("Juan", 3, 16, 18). También acepta punto o coma.
fn partes(t: &str) -> Option<(&str, u32, u32, u32)> {
    let t = t.trim();
    let i = t.rfind([':', '.', ','])?;
    let (antes, versos) = (t[..i].trim_end(), t[i + 1..].trim());
    let (libro, c) = antes.rsplit_once(char::is_whitespace)?;
    let (v1, v2) = versos.split_once(['-', '–']).map_or((versos, versos), |(a, b)| (a.trim(), b.trim()));
    let (v1, v2) = (v1.parse().ok()?, v2.parse().ok()?);
    Some((libro.trim(), c.parse().ok()?, v1, v2))
}

/// Quita las etiquetas y los números pequeños (`<sup>`).
fn sin_html(h: &str) -> String {
    let (mut s, mut resto) = (String::new(), h);
    while let Some(i) = resto.find('<') {
        s.push_str(&resto[..i]);
        s.push(' ');
        let fin = if resto[i..].starts_with("<sup") { "</sup>" } else { ">" };
        let Some(f) = resto[i..].find(fin) else {
            resto = "";
            break;
        };
        resto = &resto[i + f + fin.len()..];
    }
    s.push_str(resto);
    for (a, b) in [("&nbsp;", " "), ("&quot;", "\""), ("&#39;", "'"), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")] {
        s = s.replace(a, b);
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b() -> Biblia {
        Biblia::de_texto("Juan 3:15 quince\nJuan 3:16 dieciseis\nJuan 4:1 | otro\n1 Juan 1:1 carta\nJudas 1:1 judas\nsin cita")
    }

    #[test]
    fn busca_citas_escritas_de_varias_formas() {
        let b = b();
        assert_eq!(b.buscar("juan 3:16").unwrap().texto, "dieciseis");
        assert_eq!(b.buscar("Juan 3.15-16").unwrap().texto, "15 quince 16 dieciseis");
        assert_eq!(b.buscar("Juan 3:15 - 99").unwrap().cita(), "Juan 3:15-16");
        assert_eq!(b.buscar("I Juan 1:1").unwrap().libro, "1 Juan");
        assert_eq!(b.buscar("jud 1:1").unwrap().libro, "Judas");
        assert!(b.buscar("ju 1:1").is_none(), "hay dos que empiezan así");
        assert!(b.buscar("Juan 9:1").is_none() && b.buscar("hola").is_none());
    }

    #[test]
    fn el_siguiente_pasa_de_capitulo() {
        let b = b();
        let p = b.buscar("Juan 3:16").unwrap();
        let s = b.vecino(&p, true).unwrap();
        assert_eq!(s.cita(), "Juan 4:1");
        assert_eq!(b.vecino(&s, false).unwrap(), p);
        assert!(b.vecino(&s, true).is_none());
    }

    #[test]
    fn lee_los_formatos_json() {
        let esperado = Biblia { libros: vec![("Génesis".into(), [(1, [(1, "uno".into()), (2, "dos".into())].into())].into())] };
        for t in [
            r#"{"Génesis":{"1":{"1":"uno","2":"dos"}}}"#,
            r#"{"books":[{"name":"Génesis","chapters":[["uno","dos"]]}]}"#,
            r#"[{"book":1,"chapter":1,"verse":1,"text":"uno"},{"book":1,"chapter":"1","verse":2,"text":" dos "}]"#,
            r#"{"resultset":{"row":[{"field":[1001001,1,1,1,"uno"]},{"field":[1001002,1,1,2,"dos"]}]}}"#,
        ] {
            assert_eq!(Biblia::de_json(&serde_json::from_str(t).unwrap()), esperado, "{t}");
        }
    }

    #[test]
    fn limpia_el_html() {
        assert_eq!(sin_html("<p><sup>16</sup>Porque  de <b>tal</b> manera&nbsp;amó</p>"), "Porque de tal manera amó");
    }
}
