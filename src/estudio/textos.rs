//! Lo que el programa escribe encima del video: versículos, títulos y subtítulos.

use super::*;
use crate::tarjeta::{Diseno, Estilo, Sitio, TITULOS, VERSICULOS, diseno};
use tiny_skia::Pixmap;

impl Estudio {
    fn mostrar_letrero(&mut self, l: Letrero, tipos: &[&str], ajustes: &Value, (pos, tam): (&str, f32), (efecto, ms): (&str, u32)) {
        let n = l.canal();
        match (self.letreros.iter().find(|x| x.0 == l), &mut self.motor) {
            (Some((_, f)), Some(m)) => m.actualizar(f.fuente, ajustes),
            (None, Some(m)) => match m.abrir(tipos, "letrero", ajustes, true, &[]) {
                Ok(f) => self.letreros.push((l, f)),
                Err(e) => return self.avisar(e, true),
            },
            _ => {}
        }
        if self.overlays[n].contenido != Some(Contenido::Letrero(l)) {
            self.vaciar_overlay(n);
            let a = &mut self.overlays[n].ajuste;
            (a.efecto, a.ms) = (efecto.into(), ms);
        }
        let a = &mut self.overlays[n].ajuste;
        (a.pos, a.tam) = (pos.into(), tam);
        self.asignar_overlay(n, Contenido::Letrero(l));
        self.acomodar_overlays();
        if !self.overlays[n].activo {
            self.alternar_overlay(n);
        }
    }

    pub fn letrero_visible(&self, l: Letrero) -> bool {
        let o = &self.overlays[l.canal()];
        o.activo && o.contenido == Some(Contenido::Letrero(l))
    }

    pub fn ocultar_letrero(&mut self, l: Letrero) {
        if self.letrero_visible(l) {
            self.alternar_overlay(l.canal());
        }
    }

    // -- diseños ------------------------------------------------------------------------------

    fn disenos(l: Letrero) -> (&'static [Diseno], &'static str, &'static str, &'static str) {
        match l {
            Letrero::Titulo => (&TITULOS, "title", "design", "designs"),
            _ => (&VERSICULOS, "bible", "look", "looks"),
        }
    }

    pub fn lista_disenos(l: Letrero) -> &'static [Diseno] {
        Self::disenos(l).0
    }

    /// El diseño elegido y cómo lo dejó el usuario.
    pub fn estilo(&self, l: Letrero) -> (&'static Diseno, Estilo) {
        let (lista, k, uno, todos) = Self::disenos(l);
        let v = &self.cfg.otro("text_style")[k];
        // El ADV anterior guardaba el fondo del título sin elegir diseño.
        let antes = if v["plate"].is_string() { "imagen" } else { "" };
        let d = diseno(lista, v[uno].as_str().unwrap_or(antes));
        (d, d.estilo(&v[todos][d.clave]))
    }

    fn guardar_estilo(&mut self, l: Letrero, clave: &str, e: Option<Value>) {
        let (_, k, uno, todos) = Self::disenos(l);
        let mut v = self.cfg.otro("text_style").clone();
        if !v.is_object() {
            v = json!({});
        }
        v[k][uno] = clave.into();
        if let Some(e) = e {
            v[k][todos][clave] = e;
        }
        self.cfg.poner_otro("text_style", v);
        self.cambio();
        self.repintar(l);
    }

    pub fn elegir_diseno(&mut self, l: Letrero, clave: &'static str) {
        self.guardar_estilo(l, clave, None);
    }

    /// Cambia algo del diseño elegido; si está al aire, se ve enseguida.
    pub fn cambiar_estilo(&mut self, l: Letrero, f: impl FnOnce(&mut Estilo)) {
        let (d, mut e) = self.estilo(l);
        f(&mut e);
        self.guardar_estilo(l, d.clave, Some(e.a_json()));
    }

    /// Vuelve al diseño de fábrica.
    pub fn estilo_original(&mut self, l: Letrero) {
        let d = self.estilo(l).0;
        self.guardar_estilo(l, d.clave, Some(Value::Null));
    }

    /// Dónde van los títulos.
    pub fn sitio_titulo(&self) -> Sitio {
        let v = &self.cfg.otro("text_style")["title"];
        let parte = |k: &str| v[k].as_f64().unwrap_or_default().clamp(0., 1.) as f32;
        Sitio {
            lado: v["side"].as_i64().map_or(-1, |n| n.clamp(-1, 1) as i32),
            adentro: parte("in"),
            arriba: parte("up"),
            fondo: v["plate"].as_str().unwrap_or_default().into(),
        }
    }

    /// Cambia una parte del sitio de los títulos: `side`, `in`, `up` o `plate`.
    pub fn mover_titulo(&mut self, que: &str, valor: Value) {
        let d = self.estilo(Letrero::Titulo).0.clave;
        self.guardar_estilo(Letrero::Titulo, d, None);
        let mut v = self.cfg.otro("text_style").clone();
        v["title"][que] = valor;
        self.cfg.poner_otro("text_style", v);
        self.cambio();
        self.repintar(Letrero::Titulo);
    }

    fn repintar(&mut self, l: Letrero) {
        if self.letrero_visible(l) {
            match l {
                Letrero::Titulo => {
                    let (a, b) = self.titulo.clone();
                    self.pintar_titulo(&a, &b);
                }
                Letrero::Biblia => self.pintar_biblia(),
                Letrero::Subtitulos => {}
            }
        }
    }

    pub fn letras(&mut self) -> Vec<String> {
        self.pincel.get_or_insert_with(Pincel::nuevo).familias()
    }

    /// Cómo queda el diseño, como PNG, para verlo antes de mostrarlo.
    pub fn muestra(&mut self, l: Letrero, medida: (u32, u32)) -> Option<Vec<u8>> {
        let ((d, e), sitio) = (self.estilo(l), self.sitio_titulo());
        let (a, b) = match (l, &self.pasaje) {
            (Letrero::Titulo, _) => ("Ana Pérez".to_string(), t("Pastora").to_string()),
            (_, Some(p)) => (p.texto.clone(), p.cita()),
            _ => (t("Porque de tal manera amó Dios al mundo, que ha dado a su Hijo unigénito.").into(), t("Juan 3:16").into()),
        };
        let p = self.pincel.get_or_insert_with(Pincel::nuevo);
        let dibujo = if l == Letrero::Titulo {
            p.titulo(d.clave, &a, &b, &e, &sitio, medida)
        } else {
            let (a, b) = p.paginas(d.clave, &a, &b, &e).swap_remove(0);
            p.versiculo(d.clave, &a, &b, &e, medida)
        };
        dibujo?.encode_png().ok()
    }

    /// Pone un dibujo a pantalla completa en el overlay de su letrero.
    fn imagen(&mut self, l: Letrero, p: Option<Pixmap>) {
        let Some(p) = p else { return self.avisar(t("No se pudo dibujar el texto"), true) };
        let mut ajustes = json!({});
        if self.motor.is_some() {
            let d = crate::config::carpeta_datos().join("temp");
            let n = &mut self.turno[usize::from(l == Letrero::Titulo)];
            *n = !*n;
            let r = d.join(format!("{}-{}.png", if l == Letrero::Titulo { "titulo" } else { "versiculo" }, u8::from(*n)));
            let guardado = std::fs::create_dir_all(&d).map_err(|e| e.to_string()).and_then(|()| p.save_png(&r).map_err(|e| e.to_string()));
            if let Err(e) = guardado {
                return self.avisar(tf!("No se pudo dibujar el texto: {}", e), true);
            }
            ajustes = json!({"file": r.to_string_lossy().replace('\\', "/"), "unload": false});
        }
        self.mostrar_letrero(l, IMAGEN, &ajustes, ("full", 100.0), ("fade", 300));
    }

    fn tamano(&self) -> (u32, u32) {
        let (w, h) = self.lienzo();
        (w as u32, h as u32)
    }

    // -- títulos -----------------------------------------------------------------------------------

    pub fn mostrar_titulo(&mut self, nombre: &str, cargo: &str) {
        let (a, b) = (nombre.trim().to_string(), cargo.trim().to_string());
        // Si solo hay cargo, ese es el texto principal.
        let (a, b) = if a.is_empty() { (b, a) } else { (a, b) };
        if a.is_empty() {
            return self.avisar(t("Escribe primero el nombre"), true);
        }
        let par = (a.clone(), b.clone());
        if !self.cfg.titulos.contains(&par) {
            self.cfg.titulos.push(par);
            self.cambio();
        }
        self.pintar_titulo(&a, &b);
        self.momento(Clase::Titulo, &if b.is_empty() { a } else { format!("{a}, {b}") });
    }

    fn pintar_titulo(&mut self, a: &str, b: &str) {
        self.titulo = (a.into(), b.into());
        let ((d, e), sitio, medida) = (self.estilo(Letrero::Titulo), self.sitio_titulo(), self.tamano());
        let p = self.pincel.get_or_insert_with(Pincel::nuevo).titulo(d.clave, a, b, &e, &sitio, medida);
        self.imagen(Letrero::Titulo, p);
    }

    // -- Biblia ------------------------------------------------------------------------------------

    pub fn cargar_biblia(&mut self, ruta: &Path) {
        match Biblia::cargar(ruta) {
            Ok(b) => {
                self.avisar(tf!("Biblia lista: {} libros", b.libros.len()), false);
                (self.biblia, self.pasaje) = (Some(b), None);
                self.cfg.biblia = Some(ruta.into());
                self.cambio();
            }
            Err(e) => self.avisar(e, true),
        }
    }

    pub fn citar(&mut self, cita: &str) -> bool {
        let Some(b) = &self.biblia else {
            self.avisar(t("Primero carga una Biblia"), true);
            return false;
        };
        let p = b.buscar(cita);
        let hay = p.is_some();
        if hay {
            self.elegir_pasaje(p);
        } else {
            self.avisar(t("No se encontró ese pasaje. Ejemplo: Juan 3:16"), true);
        }
        hay
    }

    pub fn elegir_pasaje(&mut self, p: Option<Pasaje>) {
        if p.is_some() {
            self.pasaje = p;
        }
    }

    pub fn paso_biblia(&mut self, adelante: bool) {
        let p = self.biblia.as_ref().zip(self.pasaje.as_ref()).and_then(|(b, p)| b.vecino(p, adelante));
        if p.is_some() {
            self.pasaje = p;
            if self.letrero_visible(Letrero::Biblia) {
                self.mostrar_biblia();
            }
        }
    }

    pub fn mostrar_biblia(&mut self) {
        let Some(p) = self.pasaje.clone() else { return self.avisar(t("Elige primero un versículo"), true) };
        self.pintar_biblia();
        self.momento(Clase::Versiculo, &p.cita());
        self.mostrados.retain(|m| *m != p);
        self.mostrados.insert(0, p);
        self.mostrados.truncate(20);
    }

    fn pintar_biblia(&mut self) {
        let Some(p) = &self.pasaje else { return };
        let (texto, cita) = (p.texto.clone(), p.cita());
        let (d, e) = self.estilo(Letrero::Biblia);
        let lista = self.pincel.get_or_insert_with(Pincel::nuevo).paginas(d.clave, &texto, &cita, &e);
        self.paginas = Some(Paginas { lista, i: 0, cambia: Instant::now() });
        self.pintar_pagina();
    }

    /// Renglones por segundo con que se leen los pasajes largos.
    pub fn rapidez(&self) -> f64 {
        self.cfg.otro("credits_speed").as_f64().filter(|v| (0.1..=10.).contains(v)).unwrap_or(0.7)
    }

    fn pintar_pagina(&mut self) {
        let ((d, e), medida) = (self.estilo(Letrero::Biblia), self.tamano());
        let rapidez = self.rapidez();
        let Some(p) = &mut self.paginas else { return };
        let pincel = self.pincel.get_or_insert_with(Pincel::nuevo);
        let (texto, cita) = &p.lista[p.i];
        // Se queda lo que tarda en leerse: 2.5 segundos más lo de cada renglón.
        p.cambia = Instant::now() + Duration::from_secs_f64(2.5 + pincel.renglones(d.clave, texto, &e) as f64 / rapidez);
        let dibujo = pincel.versiculo(d.clave, texto, cita, &e, medida);
        self.imagen(Letrero::Biblia, dibujo);
    }

    /// (página que se ve, total) de un pasaje largo.
    pub fn pagina(&self) -> Option<(usize, usize)> {
        self.paginas.as_ref().filter(|p| p.lista.len() > 1 && self.letrero_visible(Letrero::Biblia)).map(|p| (p.i + 1, p.lista.len()))
    }

    /// Pasa de página un pasaje largo; se queda en la última.
    pub(super) fn pasar_pagina(&mut self) -> bool {
        if !self.letrero_visible(Letrero::Biblia) {
            return false;
        }
        match &mut self.paginas {
            Some(p) if p.i + 1 < p.lista.len() && Instant::now() >= p.cambia => p.i += 1,
            _ => return false,
        }
        self.pintar_pagina();
        true
    }

    // -- subtítulos ----------------------------------------------------------------------------------

    pub fn subtitulo(&mut self, texto: &str) {
        if texto.trim().is_empty() {
            return self.ocultar_letrero(Letrero::Subtitulos);
        }
        let v = &self.cfg.otro("text_style")["subs"];
        let (max, fondo) = (v["size"].as_u64().unwrap_or(56).clamp(20, 120) as u32, v["bk_opacity"].as_u64().unwrap_or(65).min(100) as u32);
        let mut a = ajustes_texto(texto, (1600.0, 260.0), max, fondo);
        a["font"]["face"] = v["face"].as_str().unwrap_or("Segoe UI").into();
        self.mostrar_letrero(Letrero::Subtitulos, TEXTO, &a, ("b", 80.0), ("cut", 0));
    }

    pub fn cargar_subtitulos(&mut self, ruta: &Path) {
        // Los de Windows antiguo vienen en latín-1.
        let leido = std::fs::read(ruta).map(|b| String::from_utf8(b).unwrap_or_else(|e| e.as_bytes().iter().map(|b| *b as char).collect()));
        let r = leido.map(|t| crate::medios::leer_srt(&t)).unwrap_or_default();
        if r.is_empty() {
            return self.avisar(t("Ese archivo no tiene subtítulos .srt"), true);
        }
        self.avisar(tf!("Subtítulos listos: {} textos", r.len()), false);
        let n = ruta.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        self.subtitulos.cargar(n, r);
    }

    /// Empieza o pausa los subtítulos del archivo.
    pub fn correr_subtitulos(&mut self) {
        if self.subtitulos.renglones.is_empty() {
            return self.avisar(t("Primero carga un archivo .srt"), true);
        }
        self.subtitulos.alternar();
    }

    pub fn parar_subtitulos(&mut self) {
        self.subtitulos.detener();
        self.ocultar_letrero(Letrero::Subtitulos);
    }

    pub(super) fn atender_subtitulos(&mut self) -> bool {
        let Some(x) = self.subtitulos.nuevo() else { return false };
        self.subtitulo(&x);
        true
    }
}
