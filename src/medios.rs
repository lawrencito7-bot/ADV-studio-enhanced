//! Subtítulos sincronizados (.srt) y lista de reproducción: solo el orden y los tiempos.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub struct Renglon {
    pub desde: f64,
    pub hasta: f64,
    pub texto: String,
}

/// «00:01:02,500» en segundos.
fn tiempo(t: &str) -> Option<f64> {
    let (hms, ms) = t.trim().split_once([',', '.']).unwrap_or((t.trim(), "0"));
    let mut p = hms.split(':').map(|n| n.parse::<f64>().ok());
    let (h, m, s) = (p.next()??, p.next()??, p.next()??);
    let ms: f64 = format!("0.{}", ms.split_whitespace().next()?).parse().ok()?;
    Some(h * 3600. + m * 60. + s + ms)
}

pub fn leer_srt(t: &str) -> Vec<Renglon> {
    let t = t.trim_start_matches('\u{feff}').replace('\r', "");
    let uno = |bloque: &str| {
        let lineas: Vec<_> = bloque.lines().filter(|l| !l.trim().is_empty()).collect();
        let i = lineas.iter().position(|l| l.contains("-->"))?;
        let (a, b) = lineas[i].split_once("-->")?;
        let mut texto = lineas[i + 1..].join("\n");
        while let Some((x, y)) = texto.find('<').and_then(|x| Some((x, x + texto[x..].find('>')?))) {
            texto.replace_range(x..=y, "");
        }
        let texto = texto.trim().to_string();
        (!texto.is_empty()).then_some(Renglon { desde: tiempo(a)?, hasta: tiempo(b)?, texto })
    };
    let mut v: Vec<_> = t.split("\n\n").filter_map(uno).collect();
    v.sort_by(|a, b| a.desde.total_cmp(&b.desde));
    v
}

/// Reloj que se puede pausar y mover.
#[derive(Default)]
pub struct Subtitulos {
    pub renglones: Vec<Renglon>,
    pub archivo: String,
    desde: Option<Instant>,
    llevaba: Duration,
    ultimo: String,
}

impl Subtitulos {
    pub fn cargar(&mut self, archivo: String, renglones: Vec<Renglon>) {
        *self = Self { renglones, archivo, ..Self::default() };
    }

    pub fn corre(&self) -> bool {
        self.desde.is_some()
    }

    pub fn reloj(&self) -> Duration {
        self.llevaba + self.desde.map_or(Duration::ZERO, |d| d.elapsed())
    }

    pub fn alternar(&mut self) {
        self.llevaba = self.reloj();
        self.desde = if self.desde.is_some() || self.renglones.is_empty() { None } else { Some(Instant::now()) };
    }

    pub fn detener(&mut self) {
        (self.desde, self.llevaba) = (None, Duration::ZERO);
        self.ultimo.clear();
    }

    /// Adelanta o atrasa, para cuadrarlos con lo que se oye.
    pub fn mover(&mut self, segundos: f64) {
        let t = (self.reloj().as_secs_f64() + segundos).max(0.);
        self.llevaba = Duration::from_secs_f64(t);
        self.desde = self.desde.map(|_| Instant::now());
    }

    pub fn en(&self, t: f64) -> &str {
        let i = self.renglones.partition_point(|r| r.desde <= t);
        self.renglones[..i].last().filter(|r| t < r.hasta).map_or("", |r| &r.texto)
    }

    /// El texto que toca, solo cuando cambia.
    pub fn nuevo(&mut self) -> Option<String> {
        self.desde?;
        let t = self.en(self.reloj().as_secs_f64()).to_string();
        (t != self.ultimo).then(|| {
            self.ultimo.clone_from(&t);
            t
        })
    }
}

#[derive(Default)]
pub struct Lista {
    pub archivos: Vec<String>,
    /// El que suena, si la lista está corriendo.
    pub actual: Option<usize>,
    pub repetir: bool,
}

impl Lista {
    pub fn poner(&mut self, i: usize) -> Option<&str> {
        self.actual = (i < self.archivos.len()).then_some(i);
        self.actual.map(|i| self.archivos[i].as_str())
    }

    /// El que sigue. `None` = se acabó.
    pub fn siguiente(&mut self) -> Option<&str> {
        let n = self.actual.map_or(0, |i| i + 1);
        let n = if n >= self.archivos.len() && self.repetir { 0 } else { n };
        self.poner(n)
    }

    pub fn quitar(&mut self, i: usize) {
        if i < self.archivos.len() {
            self.archivos.remove(i);
            self.actual = self.actual.filter(|a| *a != i).map(|a| if i < a { a - 1 } else { a });
        }
    }

    pub fn subir(&mut self, i: usize) {
        if i > 0 && i < self.archivos.len() {
            self.archivos.swap(i, i - 1);
            self.actual = self.actual.map(|a| {
                if a == i {
                    i - 1
                } else if a == i - 1 {
                    i
                } else {
                    a
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRT: &str =
        "1\r\n00:00:01,000 --> 00:00:02,500\r\n<i>Hola</i>\r\na todos\r\n\r\n2\r\n00:01:00,5 --> 00:01:02,000\r\nSegundo\r\n\r\nbasura";

    #[test]
    fn lee_el_srt_y_sabe_que_toca() {
        let mut s = Subtitulos::default();
        s.cargar("a.srt".into(), leer_srt(SRT));
        assert_eq!(s.renglones.len(), 2);
        assert_eq!((s.en(0.5), s.en(1.0), s.en(2.5), s.en(61.0)), ("", "Hola\na todos", "", "Segundo"));
        assert_eq!(s.renglones[1].desde, 60.5);
    }

    #[test]
    fn el_reloj_de_los_subtitulos_se_pausa_y_se_mueve() {
        let mut s = Subtitulos::default();
        s.alternar();
        assert!(!s.corre(), "sin archivo no arranca");
        s.cargar(String::new(), leer_srt(SRT));
        s.alternar();
        s.mover(1.2);
        assert_eq!(s.nuevo().as_deref(), Some("Hola\na todos"));
        assert_eq!(s.nuevo(), None, "solo avisa cuando cambia");
        s.alternar();
        let t = s.reloj();
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!((s.reloj(), s.corre()), (t, false));
        s.detener();
        assert_eq!(s.reloj(), Duration::ZERO);
    }

    #[test]
    fn la_lista_avanza_repite_y_aguanta_cambios() {
        let mut l = Lista { archivos: vec!["a".into(), "b".into(), "c".into()], ..Default::default() };
        assert_eq!(l.siguiente(), Some("a"));
        assert_eq!(l.siguiente(), Some("b"));
        l.quitar(0);
        assert_eq!(l.actual, Some(0));
        assert_eq!(l.siguiente(), Some("c"));
        assert_eq!(l.siguiente(), None);
        assert_eq!(l.actual, None);
        l.repetir = true;
        l.poner(1);
        assert_eq!(l.siguiente(), Some("b"));
        l.subir(1);
        assert_eq!((l.archivos.join(""), l.actual), ("cb".into(), Some(1)));
    }
}
