//! Detecta citas bíblicas habladas («Juan tres dieciséis») en el texto que devuelve el reconocedor de voz.
//! Solo cuenta si hay un libro y después un capítulo y un versículo que existen en la Biblia cargada.
//! Siempre es una sugerencia: quien decide es el operador.

use crate::biblia::{Biblia, Pasaje, simple};
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

const SUELTOS: &str = "cero uno dos tres cuatro cinco seis siete ocho nueve diez once doce trece catorce quince dieciseis \
    diecisiete dieciocho diecinueve veinte veintiuno veintidos veintitres veinticuatro veinticinco veintiseis veintisiete \
    veintiocho veintinueve";
const DECENAS: [&str; 7] = ["treinta", "cuarenta", "cincuenta", "sesenta", "setenta", "ochenta", "noventa"];
const CIENTOS: [(&str, u32); 10] = [
    ("cien", 100),
    ("ciento", 100),
    ("dosciento", 200),
    ("tresciento", 300),
    ("cuatrociento", 400),
    ("quiniento", 500),
    ("seisciento", 600),
    ("seteciento", 700),
    ("ochociento", 800),
    ("noveciento", 900),
];
const DE_CAPITULO: [&str; 4] = ["capitulo", "capitulos", "cap", "numero"];
const DE_VERSO: [&str; 8] = ["versiculo", "versiculos", "verso", "versos", "vers", "vs", "punto", "puntos"];
const HASTA: [&str; 3] = ["al", "a", "hasta"];
/// Palabras que anuncian una lectura: suben la confianza.
const ANUNCIO: [&str; 12] =
    ["busquemos", "busquen", "vamos", "abramos", "abran", "leamos", "lean", "vayamos", "dirijamos", "lee", "lea", "pasemos"];
const ORDEN: [(&str, u32); 14] = [
    ("primera", 1),
    ("primero", 1),
    ("primer", 1),
    ("segunda", 2),
    ("segundo", 2),
    ("tercera", 3),
    ("tercero", 3),
    ("1", 1),
    ("2", 2),
    ("3", 3),
    ("i", 1),
    ("ii", 2),
    ("iii", 3),
    ("tercer", 3),
];
const ENLACES: [&str; 8] = ["", "de", "libro de", "carta de", "carta a", "carta a los", "epistola de", "epistola a los"];
const LIBROS: &str = "genesis exodo levitico numeros deuteronomio josue jueces rut ester esdras nehemias job salmos salmo \
    proverbios eclesiastes cantares isaias jeremias lamentaciones ezequiel daniel oseas joel amos abdias jonas miqueas nahum \
    habacuc sofonias hageo zacarias malaquias mateo marcos lucas juan hechos romanos galatas efesios filipenses colosenses \
    tito filemon hebreos santiago judas apocalipsis revelacion";
const NUMERADOS: [&str; 8] = ["samuel", "reyes", "cronicas", "corintios", "tesalonicenses", "timoteo", "pedro", "juan"];

/// Cómo se dice cada libro -> cómo se busca en la Biblia.
static DICHOS: LazyLock<HashMap<Vec<&'static str>, String>> = LazyLock::new(|| {
    let mut m: HashMap<Vec<&str>, String> = LIBROS.split_whitespace().map(|l| (vec![l], l.to_string())).collect();
    m.insert(vec!["cantar", "de", "los", "cantares"], "cantares".into());
    m.insert(vec!["hechos", "de", "los", "apostoles"], "hechos".into());
    m.insert(vec!["revelaciones"], "revelacion".into());
    for l in NUMERADOS {
        for (palabra, n) in ORDEN {
            for e in ENLACES {
                let dicho = std::iter::once(palabra).chain(e.split_whitespace()).chain([l]).collect();
                m.insert(dicho, format!("{n} {l}"));
            }
        }
    }
    m
});

fn palabras(t: &str) -> Vec<String> {
    t.split(|c: char| !c.is_alphanumeric()).map(simple).filter(|t| !t.is_empty()).collect()
}

fn suelto(t: &str) -> Option<u32> {
    let t = match t {
        "un" | "una" => "uno",
        "veintiun" => "veintiuno",
        t => t,
    };
    SUELTOS.split_whitespace().position(|x| x == t).map(|n| n as u32)
}

/// Número en palabras o cifras desde `t[i]`. Devuelve el valor y dónde sigue el texto.
fn numero(t: &[String], i: usize) -> Option<(u32, usize)> {
    let en = |j: usize| t.get(j).map(String::as_str);
    if let Ok(n) = en(i)?.parse() {
        return Some((n, i + 1));
    }
    let (mut total, mut j, mut hay) = (0, i, false);
    if let Some(c) = en(j).and_then(|p| {
        CIENTOS.iter().find(|c| {
            p == c.0 || p.strip_suffix(['s']).is_some_and(|q| q == c.0 || q.strip_suffix('a').is_some_and(|r| format!("{r}o") == c.0))
        })
    }) {
        (total, j, hay) = (c.1, j + 1, true);
    }
    // «treinta y dos», y también «diez y seis», «veinte y tres»
    let con_y = |j: usize| (en(j) == Some("y")).then(|| en(j + 1).and_then(suelto)).flatten().filter(|n| (1..10).contains(n));
    if let Some(d) = en(j).and_then(|p| DECENAS.iter().position(|d| *d == p)) {
        total += (d as u32 + 3) * 10;
        (j, hay) = (j + 1, true);
        if let Some(n) = con_y(j) {
            (total, j) = (total + n, j + 2);
        }
    } else if let Some(n) = en(j).and_then(suelto).filter(|n| !(*n == 0 && hay)) {
        total += n;
        (j, hay) = (j + 1, true);
        if (n == 10 || n == 20)
            && let Some(u) = con_y(j)
        {
            (total, j) = (total + u, j + 2);
        }
    }
    hay.then_some((total, j))
}

/// Salta palabras de relleno. Dice también si había alguna de `relleno`.
fn saltar(t: &[String], mut i: usize, relleno: &[&str]) -> (usize, bool) {
    let mut vista = false;
    while let Some(p) = t.get(i).map(String::as_str) {
        let es = relleno.contains(&p);
        if !es && !(["de", "el", "del", "la"].contains(&p) && i + 1 < t.len()) {
            break;
        }
        vista |= es;
        i += 1;
    }
    if t.get(i).is_some_and(|p| p == "dos") && t.get(i + 1).is_some_and(|p| p == "puntos") {
        i += 2; // «capítulo tres dos puntos dieciséis»
    }
    (i, vista)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cita {
    pub pasaje: Pasaje,
    /// 0 a 1.
    pub confianza: f32,
}

/// Las citas que existen en `b` dentro de `texto`. `oido` (0 a 1) es la confianza del reconocedor.
pub fn encontrar(b: &Biblia, texto: &str, oido: f32) -> Vec<Cita> {
    let t = palabras(texto);
    let (mut v, mut i) = (Vec::new(), 0);
    while i < t.len() {
        let hallado = (1..=5.min(t.len() - i)).rev().find_map(|n| {
            let trozo: Vec<&str> = t[i..i + n].iter().map(String::as_str).collect();
            DICHOS.get(&trozo).map(|l| (n, l))
        });
        let Some((n, libro)) = hallado else {
            i += 1;
            continue;
        };
        i = una_cita(b, &t, i, n, libro, oido, &mut v).unwrap_or(i + n);
    }
    v
}

fn una_cita(b: &Biblia, t: &[String], i: usize, n: usize, libro: &str, oido: f32, v: &mut Vec<Cita>) -> Option<usize> {
    let es = |i: usize, l: &[&str]| t.get(i).is_some_and(|p| l.contains(&p.as_str()));
    let (j, dijo_cap) = saltar(t, i + n, &DE_CAPITULO);
    let (cap, j) = numero(t, j)?;
    let (k, dijo_verso) = saltar(t, j, &DE_VERSO);
    let (desde, mut fin, mut hasta, supuesto) = match numero(t, k) {
        Some((d, f)) => (d, f, None, false),
        // «Génesis uno al doce»: capítulo 1, versículos 1 al 12
        None if es(k, &HASTA) => {
            let (h, f) = numero(t, saltar(t, k + 1, &DE_VERSO).0).filter(|h| h.0 > 1)?;
            (1, f, Some(h), true)
        }
        None => return None,
    };
    if !supuesto
        && es(fin, &HASTA)
        && let Some((h, f)) = numero(t, saltar(t, fin + 1, &DE_VERSO).0).filter(|h| h.0 > desde)
    {
        (hasta, fin) = (Some(h), f);
    }
    let p = b.pasaje(b.libro(libro)?, cap, desde, hasta.unwrap_or(desde)).filter(|p| p.desde == desde)?;
    let anuncio = t[i.saturating_sub(4)..i].iter().any(|p| ANUNCIO.contains(&p.as_str()));
    let puntos = [
        (true, 0.55),
        (dijo_cap, 0.15),
        (dijo_verso, 0.15),
        (libro.starts_with(|c: char| c.is_ascii_digit()), 0.1),
        (anuncio, 0.1),
        (hasta.is_some(), 0.05),
        (supuesto, -0.15),
    ];
    let suma: f32 = puntos.iter().filter(|p| p.0).map(|p| p.1).sum();
    v.push(Cita { pasaje: p, confianza: suma.min(1.0) * (0.5 + 0.5 * oido.clamp(0.0, 1.0)) });
    Some(fin.max(i + n))
}

/// Lista corta de citas pendientes. No repite una que se acaba de sugerir o descartar.
#[derive(Default)]
pub struct Sugerencias {
    pub citas: Vec<Cita>,
    vistas: HashMap<String, Instant>,
}

const SILENCIO: Duration = Duration::from_secs(90);

impl Sugerencias {
    pub fn agregar(&mut self, c: Cita, ahora: Instant) -> bool {
        let k = c.pasaje.cita();
        if self.vistas.get(&k).is_some_and(|t| ahora.duration_since(*t) < SILENCIO) {
            return false;
        }
        self.vistas.insert(k, ahora);
        self.citas.insert(0, c);
        self.citas.truncate(6);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b() -> Biblia {
        let mut t = String::new();
        for (l, c, n) in [
            ("Génesis", 1, 31),
            ("Génesis", 4, 26),
            ("Salmos", 23, 6),
            ("Salmos", 119, 176),
            ("Juan", 1, 5),
            ("Juan", 3, 20),
            ("Romanos", 8, 39),
            ("1 Corintios", 13, 13),
        ] {
            (1..=n).for_each(|v| t += &format!("{l} {c}:{v} texto\n"));
        }
        Biblia::de_texto(&t)
    }

    fn citas(t: &str) -> Vec<String> {
        encontrar(&b(), t, 1.0).iter().map(|c| c.pasaje.cita()).collect()
    }

    #[test]
    fn entiende_los_numeros_hablados() {
        let n = |t: &str| numero(&palabras(t), 0).map(|n| n.0);
        for (t, v) in [
            ("dieciséis", 16),
            ("treinta y dos", 32),
            ("ciento diecinueve", 119),
            ("veintitrés", 23),
            ("diez y seis", 16),
            ("doscientos cinco", 205),
            ("doscientas", 200),
            ("quinientos", 500),
            ("45", 45),
            ("cien", 100),
        ] {
            assert_eq!(n(t), Some(v), "{t}");
        }
        assert_eq!(n("hijos"), None);
    }

    #[test]
    fn encuentra_las_citas_como_se_dicen_en_el_culto() {
        for (t, c) in [
            ("Busquemos Juan tres dieciséis.", "Juan 3:16"),
            ("Vamos al libro de Génesis, capítulo uno, versículo uno.", "Génesis 1:1"),
            ("Primera de Corintios trece cuatro", "1 Corintios 13:4"),
            ("Salmos veintitrés, versículo uno.", "Salmos 23:1"),
            ("Juan tres dieciséis al dieciocho", "Juan 3:16-18"),
            ("primera carta a los corintios capítulo trece versículos cuatro al siete", "1 Corintios 13:4-7"),
            ("el salmo ciento diecinueve ciento cinco", "Salmos 119:105"),
            ("Génesis capítulo cuatro versículo doce", "Génesis 4:12"),
            ("génesis uno del uno al doce", "Génesis 1:1-12"),
            ("Génesis capítulo uno del versículo uno al versículo doce", "Génesis 1:1-12"),
            ("Génesis del uno al doce", "Génesis 1:1-12"),
            ("juan capítulo tres dos puntos dieciséis", "Juan 3:16"),
        ] {
            assert_eq!(citas(t), [c], "{t}");
        }
        assert_eq!(citas("juan tres dieciséis y en romanos ocho veintiocho"), ["Juan 3:16", "Romanos 8:28"]);
    }

    #[test]
    fn no_inventa_citas() {
        for t in [
            "juan tiene tres hijos",
            "génesis capítulo uno",
            "juan tres noventa",
            "son las ocho y veintiocho",
            "marcos llegó a las tres",
            "",
        ] {
            assert!(citas(t).is_empty(), "{t}");
        }
    }

    #[test]
    fn la_confianza_sube_con_las_pistas() {
        let c = |t, o| encontrar(&b(), t, o)[0].confianza;
        let clara = c("vamos al libro de génesis capítulo uno versículo uno", 1.0);
        assert!(clara > c("juan tres dieciséis", 1.0));
        assert!(clara > c("vamos al libro de génesis capítulo uno versículo uno", 0.3));
        assert!(c("génesis uno del uno al doce", 1.0) > c("génesis del uno al doce", 1.0));
    }

    #[test]
    fn no_repite_una_sugerencia_enseguida() {
        let (mut s, c, t) = (Sugerencias::default(), encontrar(&b(), "juan tres dieciséis", 1.0).remove(0), Instant::now());
        assert!(s.agregar(c.clone(), t));
        assert!(!s.agregar(c.clone(), t + Duration::from_secs(10)));
        s.citas.clear();
        assert!(!s.agregar(c.clone(), t + Duration::from_secs(20)), "descartada: no vuelve enseguida");
        assert!(s.agregar(c, t + Duration::from_secs(200)));
    }
}
