//! El estado del programa: qué fuentes hay, cuál está en Vista previa y cuál En vivo.
//! Con `motor: None` funciona igual pero sin video (sirve para ver la interfaz sin Windows y para las pruebas).

use crate::config::Config;
use crate::motor::{Aviso, Disponible, Efecto, FuenteObs, Motor, Origen};
use std::path::PathBuf;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

pub struct Fuente {
    pub id: u32,
    pub nombre: String,
    pub origen: Origen,
    obs: Option<FuenteObs>,
}

pub struct Estudio {
    pub motor: Option<Motor>,
    pub cfg: Config,
    pub fuentes: Vec<Fuente>,
    pub previa: Option<u32>,
    pub en_vivo: Option<u32>,
    pub disponibles: Vec<Disponible>,
    /// Lo último que pasó, para la barra de arriba, y si es un problema.
    pub mensaje: (String, bool),
    siguiente: u32,
    demo_graba: Option<Instant>,
}

/// Colores para probar sin cámara (0xAABBGGRR).
const COLORES: [(&str, u32); 2] = [("Azul de prueba", 0xFF8A_4A1E), ("Naranja de prueba", 0xFF1E_78D2)];

impl Estudio {
    pub fn nuevo(motor: Option<Motor>, cfg: Config) -> Self {
        let mut e = Self {
            motor,
            cfg,
            fuentes: Vec::new(),
            previa: None,
            en_vivo: None,
            disponibles: Vec::new(),
            mensaje: ("Listo".into(), false),
            siguiente: 1,
            demo_graba: None,
        };
        e.buscar();
        e
    }

    pub fn avisar(&mut self, t: impl Into<String>, problema: bool) {
        self.mensaje = (t.into(), problema);
    }

    /// Vuelve a mirar qué cámaras y pantallas hay conectadas.
    pub fn buscar(&mut self) {
        self.disponibles = self.motor.as_ref().map(Motor::disponibles).unwrap_or_default();
        self.disponibles
            .extend(COLORES.map(|(n, c)| Disponible { nombre: n.into(), origen: Origen::Color(c) }));
    }

    pub fn fuente(&self, id: Option<u32>) -> Option<&Fuente> {
        self.fuentes.iter().find(|f| Some(f.id) == id)
    }

    /// Lo que debe dibujar la Vista previa (NULL si no hay nada).
    pub fn puntero_previa(&self) -> crate::ffi::Obj {
        self.fuente(self.previa).and_then(|f| f.obs.as_ref()).map_or(null_mut(), |o| o.salida)
    }

    /// Como en ADV: la primera fuente entra directo a En vivo y la segunda a Vista previa.
    pub fn agregar(&mut self, d: &Disponible) {
        if self.fuentes.iter().any(|f| f.origen == d.origen) {
            return self.avisar(format!("{} ya está agregada", d.nombre), true);
        }
        let obs = match self.motor.as_mut().map(|m| m.abrir(d)).transpose() {
            Ok(o) => o,
            Err(e) => return self.avisar(e, true),
        };
        let id = self.siguiente;
        self.siguiente += 1;
        self.fuentes.push(Fuente { id, nombre: d.nombre.clone(), origen: d.origen.clone(), obs });
        self.avisar(format!("{} agregada", d.nombre), false);
        if self.en_vivo.is_none() {
            if self.mandar(id, Efecto::Corte) {
                self.en_vivo = Some(id);
            }
        } else if self.previa.is_none() {
            self.previa = Some(id);
        }
    }

    fn mandar(&mut self, id: u32, e: Efecto) -> bool {
        let Some(f) = self.fuentes.iter().find(|f| f.id == id) else { return false };
        match (self.motor.as_mut(), f.obs.as_ref()) {
            (Some(m), Some(o)) => m.pasar(o, e),
            _ => true,
        }
    }

    pub fn elegir(&mut self, id: u32) {
        if self.en_vivo != Some(id) && self.fuente(Some(id)).is_some() {
            self.previa = Some(id);
        }
    }

    /// Lo de Vista previa pasa a En vivo, y lo que estaba En vivo vuelve a Vista previa.
    pub fn pasar(&mut self, e: Efecto) {
        let Some(id) = self.previa.filter(|p| Some(*p) != self.en_vivo) else {
            return self.avisar("Elige primero una fuente para la Vista previa", true);
        };
        if self.mandar(id, e) {
            self.previa = self.en_vivo.replace(id);
            let nombre = self.fuente(Some(id)).map_or(String::new(), |f| f.nombre.clone());
            self.avisar(format!("{nombre} en vivo"), false);
        } else {
            self.avisar("Espera a que termine la transición", true);
        }
    }

    /// Saca una fuente de la lista y la devuelve; quien llama limpia la Vista previa y después la cierra.
    pub fn quitar(&mut self, id: u32) -> Option<Fuente> {
        if self.en_vivo == Some(id) {
            self.avisar("Esa fuente está en vivo. Pasa a otra antes de quitarla", true);
            return None;
        }
        let i = self.fuentes.iter().position(|f| f.id == id)?;
        if self.previa == Some(id) {
            self.previa = None;
        }
        Some(self.fuentes.remove(i))
    }

    pub fn cerrar(&mut self, f: Fuente) {
        if let (Some(m), Some(o)) = (self.motor.as_mut(), f.obs) {
            m.cerrar(o);
        }
    }

    pub fn grabando(&self) -> Option<Duration> {
        self.motor.as_ref().map_or_else(|| self.demo_graba.map(|t| t.elapsed()), Motor::grabando)
    }

    pub fn cerrando_archivo(&self) -> bool {
        self.motor.as_ref().is_some_and(Motor::cerrando_archivo)
    }

    pub fn grabar_o_parar(&mut self) {
        let Some(m) = self.motor.as_mut() else {
            self.demo_graba = self.demo_graba.map_or(Some(Instant::now()), |_| None);
            return;
        };
        if m.grabando().is_some() {
            m.detener();
            return self.avisar("Guardando la grabación", false);
        }
        let ruta = nombre_de_archivo(&self.cfg.carpeta, &chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string());
        match m.grabar(ruta.clone()) {
            Ok(()) => self.avisar(format!("Grabando en {}", ruta.display()), false),
            Err(e) => self.avisar(e, true),
        }
    }

    /// Varias veces por segundo. Devuelve `true` si hay que volver a pintar.
    pub fn revisar(&mut self) -> bool {
        match self.motor.as_mut().and_then(Motor::revisar) {
            Some(Aviso::Guardada(r)) => self.avisar(format!("Grabación guardada en {}", r.display()), false),
            Some(Aviso::Cortada(e)) => self.avisar(e, true),
            None => return self.grabando().is_some() || self.cerrando_archivo(),
        }
        true
    }

    /// Cierra la grabación, suelta todo y apaga el motor. Las pantallas ya tienen que estar soltadas.
    pub fn apagar(&mut self) {
        (self.previa, self.en_vivo) = (None, None);
        if let Some(m) = self.motor.as_mut() {
            m.detener();
            let fin = Instant::now() + Duration::from_secs(12);
            while (m.cerrando_archivo() || m.grabando().is_some()) && Instant::now() < fin {
                if m.revisar().is_none() {
                    std::thread::sleep(Duration::from_millis(30));
                }
            }
            m.vaciar_en_vivo();
        }
        for f in std::mem::take(&mut self.fuentes) {
            self.cerrar(f);
        }
        self.motor = None;
    }
}

fn nombre_de_archivo(carpeta: &std::path::Path, fecha: &str) -> PathBuf {
    carpeta.join(format!("culto-{fecha}.mp4"))
}

pub fn reloj(d: Duration) -> String {
    let s = d.as_secs();
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn con(n: u32) -> Estudio {
        let mut e = Estudio::nuevo(None, Config::default());
        for i in 0..n {
            e.agregar(&Disponible { nombre: format!("Cámara {i}"), origen: Origen::Camara(i.to_string()) });
        }
        e
    }

    #[test]
    fn la_primera_va_en_vivo_y_la_segunda_a_vista_previa() {
        let e = con(3);
        assert_eq!((e.en_vivo, e.previa), (Some(1), Some(2)));
    }

    #[test]
    fn pasar_intercambia_vista_previa_y_en_vivo() {
        let mut e = con(3);
        e.elegir(3);
        e.pasar(Efecto::Fundido);
        assert_eq!((e.en_vivo, e.previa), (Some(3), Some(1)));
        e.pasar(Efecto::Corte);
        assert_eq!((e.en_vivo, e.previa), (Some(1), Some(3)));
    }

    #[test]
    fn lo_que_esta_en_vivo_no_se_puede_quitar_ni_poner_en_previa() {
        let mut e = con(2);
        e.elegir(1);
        assert_eq!(e.previa, Some(2));
        assert!(e.quitar(1).is_none());
        assert!(e.mensaje.1);
        assert!(e.quitar(2).is_some());
        assert_eq!((e.en_vivo, e.previa, e.fuentes.len()), (Some(1), None, 1));
    }

    #[test]
    fn la_misma_camara_no_se_agrega_dos_veces() {
        let mut e = con(1);
        e.agregar(&Disponible { nombre: "Cámara 0".into(), origen: Origen::Camara("0".into()) });
        assert_eq!(e.fuentes.len(), 1);
    }

    #[test]
    fn pasar_sin_vista_previa_no_cambia_lo_que_sale() {
        let mut e = con(1);
        e.pasar(Efecto::Corte);
        assert_eq!((e.en_vivo, e.previa), (Some(1), None));
    }

    #[test]
    fn el_reloj_pasa_de_la_hora() {
        assert_eq!(reloj(Duration::from_secs(3725)), "01:02:05");
    }
}
