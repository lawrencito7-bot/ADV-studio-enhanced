//! Escucha de la predicación: transcripción, versículos sugeridos y subtítulos en vivo.

use super::*;
use crate::citas::encontrar;
use crate::voz::{Escucha, Evento, MODELO, descargar, modelo_listo, renglones};
use std::sync::atomic::Ordering;

/// Ancho de un renglón de subtítulo.
const ANCHO: usize = 42;
/// Silencio tras el que se quitan los subtítulos en vivo.
const CALLADO: Duration = Duration::from_secs(3);
/// Confianza mínima para mostrar un versículo sin preguntar (solo si el usuario lo pidió).
const SEGURO: f32 = 0.8;

impl Estudio {
    pub fn modelo_voz(&self) -> PathBuf {
        let propio = crate::config::carpeta_datos().join("modelos").join(MODELO);
        let otros = [
            self.cfg.otro("voice_model_dir").as_str().map(PathBuf::from),
            crate::config::carpeta_python().map(|d| d.join("models").join(MODELO)),
        ];
        otros.into_iter().flatten().find(|d| !modelo_listo(&propio) && modelo_listo(d)).unwrap_or(propio)
    }

    /// Un ajuste de la voz que es sí o no.
    pub fn voz_si(&self, k: &str) -> bool {
        self.cfg.otro(k).as_bool().unwrap_or(k != "voice_live_subs")
    }

    pub fn voz_sensibilidad(&self) -> u32 {
        self.cfg.otro("voice_sens").as_u64().map_or(50, |n| n.min(100) as u32)
    }

    pub fn poner_sensibilidad(&mut self, n: u32) {
        self.cfg.poner_otro("voice_sens", n.into());
        if let Some(e) = &self.voz.escucha {
            e.sensibilidad.store(n, Ordering::Relaxed);
        }
        self.cambio();
    }

    /// El canal que se escucha: el elegido o el primero del mezclador.
    pub fn voz_canal(&self) -> Option<u32> {
        let n = self.cfg.otro("voice_input").as_str().and_then(|t| t.strip_prefix("in:")).unwrap_or_default();
        let v = self.entradas.iter().filter(|e| e.audio);
        let hay = v.clone().find(|e| e.nombre == n).or_else(|| v.clone().find(|e| ["mic", "wifi"].contains(&e.tipo.clave)));
        hay.or_else(|| v.clone().next()).map(|e| e.uid)
    }

    pub fn elegir_voz(&mut self, uid: u32) {
        let Some(n) = self.entrada(uid).map(|e| format!("in:{}", e.nombre)) else { return };
        self.cfg.poner_otro("voice_input", n.into());
        self.cambio();
        if self.voz.escucha.is_some() {
            self.callar_voz();
            self.oir();
        }
    }

    pub fn oir(&mut self) {
        let Some(uid) = self.voz_canal() else { return self.avisar(t("Agrega primero un micrófono"), true) };
        let modelo = self.modelo_voz();
        if !modelo_listo(&modelo) {
            return self.avisar(t("Falta descargar el reconocimiento de voz"), true);
        }
        let f = self.fuente(uid);
        if let Some(m) = self.motor.as_ref().filter(|_| !f.is_null()) {
            self.voz.cargando = true;
            self.voz.escucha = Some(Escucha::nueva(m.api, f, uid, modelo, self.voz_sensibilidad()));
        }
    }

    pub fn callar_voz(&mut self) {
        self.voz.escucha = None;
        (self.voz.cargando, self.voz.nivel) = (false, 0.0);
        self.voz.ahora.clear();
        if self.voz.hablo.take().is_some() && !self.subtitulos.corre() {
            self.ocultar_letrero(Letrero::Subtitulos);
        }
    }

    pub fn bajar_modelo(&mut self) {
        if self.bajando.is_some() {
            return;
        }
        let (datos, (tx, fin)) = (Arc::<Descarga>::default(), std::sync::mpsc::channel());
        let (d, destino) = (datos.clone(), crate::config::carpeta_datos().join("modelos"));
        std::thread::spawn(move || tx.send(descargar(&destino, &d)));
        self.bajando = Some(Bajando { datos, fin });
    }

    /// Procesa lo que oyó el reconocedor.
    pub(super) fn atender_voz(&mut self) -> bool {
        let mut pintar = self.bajando.is_some();
        if let Some(r) = self.bajando.as_ref().and_then(|b| b.fin.try_recv().ok()) {
            self.bajando = None;
            match r {
                Ok(_) => self.avisar(t("Reconocimiento de voz listo"), false),
                Err(e) => self.avisar(e, true),
            }
        }
        for e in self.voz.escucha.as_ref().map(Escucha::eventos).unwrap_or_default() {
            pintar = true;
            match e {
                Evento::Listo => self.voz.cargando = false,
                Evento::Nivel(n) => self.voz.nivel = n,
                Evento::Parcial(x) => {
                    if !x.is_empty() {
                        self.voz.hablo = Some(Instant::now());
                        self.en_vivo_dicho(&x);
                    }
                    self.voz.ahora = x;
                }
                Evento::Frase { texto, palabras, confianza } => {
                    self.voz.ahora.clear();
                    self.voz.hablo = Some(Instant::now());
                    let hora = chrono::Local::now().format("%H:%M:%S").to_string();
                    if self.voz.anotar(&texto, &palabras, hora) {
                        self.en_vivo_dicho(&texto);
                        self.detectar(&texto, confianza);
                    }
                }
                Evento::Error(e) => {
                    self.callar_voz();
                    self.avisar(e, true);
                    break;
                }
            }
        }
        if self.voz.hablo.is_some_and(|h| h.elapsed() > CALLADO) {
            self.voz.hablo = None;
            if self.voz_si("voice_live_subs") && !self.subtitulos.corre() {
                self.ocultar_letrero(Letrero::Subtitulos);
            }
            pintar = true;
        }
        pintar
    }

    /// Busca citas bíblicas en lo que se dijo.
    pub fn detectar(&mut self, texto: &str, confianza: f32) {
        let Some(b) = self.biblia.as_ref().filter(|_| self.voz_si("voice_detect")) else { return };
        for c in encontrar(b, texto, confianza) {
            let solo = !self.voz_si("voice_confirm") && c.confianza >= SEGURO;
            if self.voz.sugerencias.agregar(c, Instant::now()) && solo {
                self.sugerencia(0, true);
            }
        }
    }

    fn en_vivo_dicho(&mut self, texto: &str) {
        if self.voz_si("voice_live_subs") && !self.subtitulos.corre() {
            self.subtitulo(&renglones(texto, ANCHO));
        }
    }

    /// Muestra un versículo sugerido o lo descarta.
    pub fn sugerencia(&mut self, i: usize, mostrar: bool) -> bool {
        if i >= self.voz.sugerencias.citas.len() {
            return false;
        }
        let c = self.voz.sugerencias.citas.remove(i);
        if mostrar {
            self.pasaje = Some(c.pasaje);
            self.mostrar_biblia();
        }
        true
    }

    /// Guarda la transcripción: con tiempos si el archivo termina en .srt.
    pub fn guardar_transcripcion(&mut self, r: &Path) {
        let x = if r.extension().is_some_and(|e| e.eq_ignore_ascii_case("srt")) { self.voz.srt() } else { self.voz.texto() };
        match std::fs::write(r, x) {
            Ok(()) => self.avisar(tf!("Transcripción guardada en {}", r.display()), false),
            Err(e) => self.avisar(tf!("No se pudo guardar: {}", e), true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lo_que_se_predica_sugiere_y_muestra_el_versiculo() {
        let mut e = Estudio::nuevo(None, Guardado::default(), false);
        e.biblia = Some(Biblia::de_texto("Juan 3:16 Porque de tal manera\nJuan 3:17 Porque no envió\n"));
        e.detectar("busquemos juan tres dieciséis", 1.0);
        e.detectar("juan tres dieciséis", 1.0);
        assert_eq!(e.voz.sugerencias.citas.len(), 1, "no repite");
        assert!(!e.letrero_visible(Letrero::Biblia), "siempre pregunta antes");
        assert!(e.sugerencia(0, true) && e.letrero_visible(Letrero::Biblia));
        assert_eq!(e.pasaje.as_ref().unwrap().cita(), "Juan 3:16");
        assert!(!e.sugerencia(0, true));
        e.cfg.poner_otro("voice_confirm", false.into());
        e.detectar("leamos juan capítulo tres versículo diecisiete", 1.0);
        assert_eq!(e.pasaje.as_ref().unwrap().cita(), "Juan 3:17", "sin confirmación si el usuario lo pidió");
    }
}
