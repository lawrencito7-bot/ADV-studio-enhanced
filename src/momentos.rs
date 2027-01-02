//! Momentos: lo que va pasando en la transmisión queda anotado solo (escenas, versículos, títulos y marcas a mano).
//! Con eso se arman los capítulos para la descripción de YouTube y los que van dentro del MP4.

use crate::idioma::t;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    Escena,
    Versiculo,
    Titulo,
    Marca,
    Clip,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Momento {
    pub cuando: Duration,
    pub clase: Clase,
    pub texto: String,
}

/// Lo anotado desde que empezó la grabación o la transmisión.
#[derive(Default)]
pub struct Momentos {
    desde: Option<Instant>,
    /// Cuándo empezó la grabación y cuándo la transmisión, contando desde `desde`.
    grabacion: Duration,
    transmision: Option<Duration>,
    pub lista: Vec<Momento>,
}

/// YouTube pide que cada capítulo dure al menos 10 segundos, que el primero sea 0:00 y que haya tres o más.
const MINIMO: Duration = Duration::from_secs(10);

impl Momentos {
    /// Empieza de cero si no estaba ya contando. Grabar y transmitir pueden empezar en momentos distintos.
    pub fn empezar(&mut self, escena: &str, grabacion: bool) {
        if self.desde.is_none() {
            *self = Self { desde: Some(Instant::now()), ..Self::default() };
            self.anotar(Clase::Escena, escena);
        }
        let ahora = self.desde.map_or(Duration::ZERO, |d| d.elapsed());
        if grabacion {
            self.grabacion = ahora;
        } else {
            self.transmision = Some(ahora);
        }
    }

    pub fn transmitio(&self) -> bool {
        self.transmision.is_some()
    }

    pub fn terminar(&mut self) {
        self.desde = None;
    }

    pub fn corre(&self) -> bool {
        self.desde.is_some()
    }

    /// `true` si se anotó (repetir lo último no cuenta).
    pub fn anotar(&mut self, clase: Clase, texto: &str) -> bool {
        let Some(d) = self.desde else { return false };
        let texto = texto.trim().replace('\n', ", ");
        if texto.is_empty()
            || (clase != Clase::Marca && self.lista.iter().rev().find(|m| m.clase == clase).is_some_and(|m| m.texto == texto))
        {
            return false;
        }
        self.lista.push(Momento { cuando: d.elapsed(), clase, texto });
        true
    }

    /// Los capítulos contados desde que empezó la grabación o la transmisión.
    pub fn capitulos(&self, grabacion: bool) -> String {
        capitulos(&desde(&self.lista, if grabacion { self.grabacion } else { self.transmision.unwrap_or_default() }))
    }
}

pub fn corto(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// La lista vista desde `inicio`: lo que ya estaba al aire en ese momento abre el primer capítulo.
fn desde(lista: &[Momento], inicio: Duration) -> Vec<Momento> {
    let antes = lista.iter().rev().find(|m| m.clase == Clase::Escena && m.cuando <= inicio);
    let primero = antes.map(|m| Momento { cuando: Duration::ZERO, ..m.clone() });
    let resto = lista.iter().filter(|m| m.cuando > inicio).map(|m| Momento { cuando: m.cuando - inicio, ..m.clone() });
    primero.into_iter().chain(resto).collect()
}

/// Texto listo para pegar en la descripción del video. Si dos momentos caen muy juntos gana el más importante.
pub fn capitulos(lista: &[Momento]) -> String {
    let peso = |c: Clase| match c {
        Clase::Marca => 3,
        Clase::Titulo => 2,
        Clase::Versiculo => 1,
        Clase::Escena | Clase::Clip => 0,
    };
    let mut v: Vec<Momento> = Vec::new();
    for m in lista.iter().filter(|m| m.clase != Clase::Clip) {
        match v.last_mut() {
            Some(u) if m.cuando.saturating_sub(u.cuando) < MINIMO => {
                if peso(m.clase) > peso(u.clase) {
                    *u = Momento { cuando: u.cuando, ..m.clone() };
                }
            }
            _ => v.push(m.clone()),
        }
    }
    if let Some(p) = v.first_mut() {
        if p.cuando < MINIMO {
            p.cuando = Duration::ZERO;
        } else {
            v.insert(0, Momento { cuando: Duration::ZERO, clase: Clase::Escena, texto: t("Inicio").into() });
        }
    }
    v.iter().map(|m| format!("{} {}\n", corto(m.cuando), m.texto)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(s: u64, clase: Clase, t: &str) -> Momento {
        Momento { cuando: Duration::from_secs(s), clase, texto: t.into() }
    }

    #[test]
    fn los_capitulos_cumplen_lo_que_pide_youtube() {
        let v = [
            m(0, Clase::Escena, "Bienvenida"),
            m(125, Clase::Escena, "Predicación"),
            m(128, Clase::Titulo, "Ana Pérez, Pastora"),
            m(130, Clase::Clip, "clip"),
            m(900, Clase::Versiculo, "Juan 3:16"),
            m(903, Clase::Escena, "Cámara lateral"),
            m(3725, Clase::Marca, "Testimonio"),
        ];
        assert_eq!(capitulos(&v), "0:00 Bienvenida\n2:05 Ana Pérez, Pastora\n15:00 Juan 3:16\n1:02:05 Testimonio\n");
        assert!(capitulos(&[m(60, Clase::Marca, "x")]).starts_with("0:00 Inicio\n1:00 x"));
        assert_eq!(capitulos(&[]), "");
    }

    #[test]
    fn una_grabacion_que_empieza_tarde_tiene_sus_propios_tiempos() {
        let v = [m(0, Clase::Escena, "Bienvenida"), m(600, Clase::Escena, "Predicación"), m(1000, Clase::Versiculo, "Juan 3:16")];
        assert_eq!(capitulos(&desde(&v, Duration::from_secs(900))), "0:00 Predicación\n1:40 Juan 3:16\n");
        assert_eq!(desde(&v, Duration::ZERO), v);
    }

    #[test]
    fn solo_anota_mientras_hay_algo_al_aire_y_no_repite() {
        let mut x = Momentos::default();
        assert!(!x.anotar(Clase::Escena, "A"));
        x.empezar("A", true);
        assert!(!x.anotar(Clase::Escena, "A") && x.anotar(Clase::Escena, "B") && x.anotar(Clase::Versiculo, "Juan\n3:16"));
        assert!(!x.anotar(Clase::Versiculo, "Juan, 3:16"));
        assert!(x.anotar(Clase::Marca, "Marca") && x.anotar(Clase::Marca, "Marca"), "las marcas a mano siempre cuentan");
        x.empezar("otra", false);
        assert_eq!(x.lista.len(), 5, "empezar de nuevo no borra lo que va corriendo");
        x.terminar();
        assert!(!x.corre() && x.lista.len() == 5);
    }
}
