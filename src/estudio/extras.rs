//! Lo que acompaña a la producción: opciones y filtros, efectos de audio, clips y momentos, lista de videos,
//! preajustes, control remoto y consola.

use super::*;
use crate::propiedades::{Propiedad, con};
use crate::remoto::{Orden, pin_nuevo};

/// Efectos de audio de un canal. Cada uno es un filtro de OBS llamado «adv:clave», igual que en el ADV en Python.
pub struct EfectoAudio {
    pub clave: &'static str,
    pub nombre: &'static str,
    tipos: &'static [&'static str],
    inicio: &'static str,
}

pub const EFECTOS_AUDIO: [EfectoAudio; 8] = [
    EfectoAudio { clave: "denoise", nombre: "Reducir ruido", tipos: &["noise_suppress_filter_v2", "noise_suppress_filter"], inicio: "{}" },
    EfectoAudio { clave: "gate", nombre: "Puerta de ruido", tipos: &["noise_gate_filter"], inicio: "{}" },
    EfectoAudio { clave: "compressor", nombre: "Compresor", tipos: &["compressor_filter"], inicio: "{}" },
    EfectoAudio { clave: "limiter", nombre: "Limitador", tipos: &["limiter_filter"], inicio: "{}" },
    EfectoAudio { clave: "gain", nombre: "Ganancia", tipos: &["gain_filter"], inicio: r#"{"db":6.0}"# },
    EfectoAudio { clave: "eq", nombre: "Ecualizador", tipos: &["basic_eq_filter"], inicio: r#"{"low":0.0,"mid":0.0,"high":0.0}"# },
    EfectoAudio { clave: "delay", nombre: "Retraso", tipos: &["async_delay_filter"], inicio: r#"{"delay_ms":100}"# },
    EfectoAudio {
        clave: "duck",
        nombre: "Bajar cuando hablan",
        tipos: &["compressor_filter"],
        inicio: r#"{"ratio":8.0,"threshold":-28.0,"attack_time":10,"release_time":800,"output_gain":0.0}"#,
    },
];
/// El ajuste del compresor que dice qué otro canal lo activa.
const VECINO: &str = "sidechain_source";

/// De quién son las opciones que se están viendo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Objetivo {
    Input(u32),
    Filtro(u32, usize),
}

impl Objetivo {
    pub fn input(self) -> u32 {
        match self {
            Self::Input(u) | Self::Filtro(u, _) => u,
        }
    }
}

impl Estudio {
    // -- opciones y filtros -------------------------------------------------------------------

    fn objeto(&self, o: Objetivo) -> Obj {
        match o {
            Objetivo::Input(u) => self.fuente(u),
            Objetivo::Filtro(u, n) => self.entrada(u).and_then(|e| e.filtros.get(n)).map_or(null_mut(), |f| f.obs),
        }
    }

    pub fn propiedades(&self, o: Objetivo) -> (Vec<Propiedad>, Value) {
        let x = self.objeto(o);
        match &self.motor {
            Some(m) if !x.is_null() => m.propiedades(x),
            None => self.propiedades_de_muestra(o),
            _ => (Vec::new(), json!({})),
        }
    }

    /// Sin motor: una opción de cada clase, para ver cómo se dibujan.
    fn propiedades_de_muestra(&self, o: Objetivo) -> (Vec<Propiedad>, Value) {
        use crate::propiedades::Clase as C;
        let p = |n: &str, clase| Propiedad { nombre: n.into(), texto: n.into(), activa: true, clase };
        let lista = |n: i32| C::Lista((1..=n).map(|i| (format!("Opción {i}"), json!(i), i != 3)).collect());
        let v = vec![
            p("Activar", C::Si),
            p("Similitud", C::Numero { min: 1., max: 1000., paso: 1., unidad: String::new(), entero: true }),
            p("Opacidad", C::Numero { min: 0., max: 1., paso: 0.01, unidad: " %".into(), entero: false }),
            p("Tipo de color", lista(4)),
            p("Resolución", lista(30)),
            p("Color clave", C::Color { alfa: false }),
            p("Archivo", C::Ruta { carpeta: false }),
            p("Opciones avanzadas", C::Grupo(vec![p("Texto", C::Texto { clave: false, renglones: true }), p("Reiniciar", C::Boton)])),
        ];
        let base =
            json!({"Activar": true, "Similitud": 400, "Opacidad": 0.8, "Tipo de color": 1, "Resolución": 2, "Color clave": 0xFF00_FF00u32});
        let puestos = match o {
            Objetivo::Input(u) => self.entrada(u).map(|e| &e.ajustes),
            Objetivo::Filtro(u, n) => self.entrada(u).and_then(|e| e.filtros.get(n)).map(|f| &f.ajustes),
        };
        (v, puestos.map_or(base.clone(), |x| con(&base, x)))
    }

    /// Cambia una o varias opciones y las guarda.
    pub fn poner_propiedad(&mut self, o: Objetivo, cambios: &Value) {
        let x = self.objeto(o);
        let puesto = self.motor.as_ref().filter(|_| !x.is_null()).map(|m| {
            m.actualizar(x, cambios);
            m.ajustes(x, false)
        });
        let Some(e) = self.entrada_mut(o.input()) else { return };
        let guardado = match o {
            Objetivo::Input(_) => &mut e.ajustes,
            Objetivo::Filtro(_, n) => match e.filtros.get_mut(n) {
                Some(f) => &mut f.ajustes,
                None => return,
            },
        };
        *guardado = puesto.unwrap_or_else(|| con(guardado, cambios));
        self.cambio();
    }

    /// Audio por WiFi: quién está mandando sonido. `None` si ese input es otra cosa.
    pub fn origen_wifi(&self, uid: u32) -> Option<Option<String>> {
        let e = self.entrada(uid).filter(|e| e.tipo.clave == "wifi")?;
        let origen = e.obs.as_ref().and_then(|o| o.red.as_ref()).and_then(|r| *r.origen.lock().unwrap_or_else(|e| e.into_inner()));
        Some(origen.map(|a| a.ip().to_string()))
    }

    pub fn apretar(&mut self, o: Objetivo, boton: &str) {
        let x = self.objeto(o);
        if let Some(m) = self.motor.as_ref().filter(|_| !x.is_null()) {
            m.apretar(x, boton);
        }
    }

    /// Los filtros que se le pueden poner a un input: tipo y nombre.
    pub fn filtros_posibles(&self, uid: u32) -> Vec<(String, String)> {
        let Some(e) = self.entrada(uid) else { return Vec::new() };
        let Some(m) = &self.motor else {
            return [
                ("chroma_key_filter_v2", "Clave cromática"),
                ("color_filter_v2", "Corrección de color"),
                ("crop_filter", "Recortar/Agregar margen"),
            ]
            .map(|(a, b)| (a.into(), b.into()))
            .into();
        };
        let mut v = if e.tipo.video { m.filtros(true) } else { Vec::new() };
        if e.con_audio {
            v.extend(m.filtros(false));
        }
        v
    }

    pub fn agregar_filtro(&mut self, uid: u32, tipo: &str, nombre: &str) -> Option<usize> {
        let veces = self.entrada(uid)?.filtros.iter().filter(|f| f.nombre.starts_with(nombre)).count();
        let nombre = if veces == 0 { nombre.to_string() } else { format!("{nombre} {}", veces + 1) };
        self.crear_filtro(uid, tipo, &nombre, &json!({}), true)
    }

    fn crear_filtro(&mut self, uid: u32, tipo: &str, nombre: &str, ajustes: &Value, si: bool) -> Option<usize> {
        let f = self.fuente(uid);
        let obs = match &self.motor {
            Some(m) if !f.is_null() => m.poner_filtro(f, tipo, nombre, &self.vecino(ajustes, true), si),
            _ => null_mut(),
        };
        if self.motor.is_some() && obs.is_null() {
            self.avisar(t("Este equipo no tiene ese filtro"), true);
        }
        let e = self.entrada_mut(uid)?;
        e.filtros.push(Filtro { tipo: tipo.into(), nombre: nombre.into(), encendido: si, ajustes: ajustes.clone(), obs });
        let n = e.filtros.len() - 1;
        self.cambio();
        Some(n)
    }

    pub fn encender_filtro(&mut self, uid: u32, n: usize, si: bool) {
        let Some(f) = self.entradas.iter_mut().find(|e| e.uid == uid).and_then(|e| e.filtros.get_mut(n)) else { return };
        f.encendido = si;
        if let Some(m) = self.motor.as_ref().filter(|_| !f.obs.is_null()) {
            m.encender(f.obs, si);
        }
        self.cambio();
    }

    pub fn quitar_filtro(&mut self, uid: u32, n: usize) {
        let fuente = self.fuente(uid);
        let Some(e) = self.entradas.iter_mut().find(|e| e.uid == uid).filter(|e| n < e.filtros.len()) else { return };
        let f = e.filtros.remove(n);
        if let Some(m) = self.motor.as_ref().filter(|_| !f.obs.is_null()) {
            m.quitar_filtro(fuente, f.obs);
        }
        self.cambio();
    }

    /// Sube un filtro: se aplica antes que el que tenía encima.
    pub fn subir_filtro(&mut self, uid: u32, n: usize) {
        let fuente = self.fuente(uid);
        let Some(e) = self.entradas.iter_mut().find(|e| e.uid == uid).filter(|e| n > 0 && n < e.filtros.len()) else { return };
        e.filtros.swap(n, n - 1);
        if let Some(m) = &self.motor {
            e.filtros.iter().filter(|f| !f.obs.is_null()).enumerate().for_each(|(i, f)| m.orden_filtro(fuente, f.obs, i));
        }
        self.cambio();
    }

    pub(super) fn soltar_filtros(&self, e: &mut Entrada) {
        let fuente = e.obs.as_ref().map_or(null_mut(), |o| o.fuente);
        for f in e.filtros.drain(..) {
            if let Some(m) = self.motor.as_ref().filter(|_| !f.obs.is_null()) {
                m.quitar_filtro(fuente, f.obs);
            }
        }
    }

    /// Un filtro puede nombrar a otro canal. El motor usa un nombre interno que cambia cada vez; en el disco va el visible.
    fn vecino(&self, ajustes: &Value, al_motor: bool) -> Value {
        let (Some(m), Some(n)) = (&self.motor, ajustes[VECINO].as_str()) else { return ajustes.clone() };
        let mut pares = self.entradas.iter().filter_map(|e| Some((e.nombre.clone(), m.nombre(e.obs.as_ref()?.fuente))));
        let otro = pares.find_map(|(a, b)| if al_motor { (a == n).then_some(b) } else { (b == n).then_some(a) });
        otro.map_or(ajustes.clone(), |o| con(ajustes, &json!({VECINO: o})))
    }

    pub(super) fn filtros_json(&self, e: &Entrada) -> Vec<Value> {
        let uno = |f: &Filtro| {
            let mut v = f.a_json();
            v["settings"] = self.vecino(&f.ajustes, false);
            v
        };
        e.filtros.iter().map(uno).collect()
    }

    pub(super) fn restaurar_filtros(&mut self, uid: u32, v: &[Value]) {
        for f in v {
            if let (Some(tipo), Some(n)) = (f["kind"].as_str(), f["name"].as_str()) {
                self.crear_filtro(uid, tipo, n, &f["settings"], f["enabled"] != false);
            }
        }
    }

    // -- efectos de audio ------------------------------------------------------------------------

    fn puesto_efecto(&self, uid: u32, clave: &str) -> Option<usize> {
        let n = format!("adv:{clave}");
        self.entrada(uid)?.filtros.iter().position(|f| f.nombre == n)
    }

    pub fn efecto_si(&self, uid: u32, clave: &str) -> bool {
        self.puesto_efecto(uid, clave).is_some_and(|n| self.entrada(uid).is_some_and(|e| e.filtros[n].encendido))
    }

    pub fn ajuste_efecto(&self, uid: u32, clave: &str, k: &str) -> f32 {
        self.puesto_efecto(uid, clave).and_then(|n| self.entrada(uid)?.filtros[n].ajustes[k].as_f64()).unwrap_or(0.0) as f32
    }

    fn asegurar_efecto(&mut self, uid: u32, clave: &str) -> Option<usize> {
        if let Some(n) = self.puesto_efecto(uid, clave) {
            return Some(n);
        }
        let e = EFECTOS_AUDIO.iter().find(|e| e.clave == clave)?;
        let tipo = match &self.motor {
            Some(m) => e.tipos.iter().find(|t| m.tipos_filtro.contains(**t)).copied()?,
            None => e.tipos[0],
        };
        self.crear_filtro(uid, tipo, &format!("adv:{clave}"), &serde_json::from_str(e.inicio).unwrap_or_default(), false)
    }

    pub fn alternar_efecto(&mut self, uid: u32, clave: &str) {
        let si = self.efecto_si(uid, clave);
        match self.asegurar_efecto(uid, clave) {
            Some(n) => self.encender_filtro(uid, n, !si),
            None => self.avisar(t("Este equipo no tiene ese filtro"), true),
        }
    }

    /// Cambia un número de un efecto y lo enciende.
    pub fn poner_efecto(&mut self, uid: u32, clave: &str, k: &str, v: f32) {
        if let Some(n) = self.asegurar_efecto(uid, clave) {
            let v = if k == "delay_ms" { json!(v.round() as i64) } else { json!((f64::from(v) * 10.).round() / 10.) };
            self.poner_propiedad(Objetivo::Filtro(uid, n), &json!({k: v}));
            self.encender_filtro(uid, n, true);
        }
    }

    /// El canal que hace bajar a este.
    pub fn baja_con(&self, uid: u32) -> Option<u32> {
        let n = self.puesto_efecto(uid, "duck")?;
        let f = &self.entrada(uid)?.filtros[n];
        let v = self.vecino(&f.ajustes, false);
        let quien = v[VECINO].as_str()?;
        self.entradas.iter().find(|e| f.encendido && e.nombre == quien).map(|e| e.uid)
    }

    pub fn bajar_con(&mut self, uid: u32, otro: Option<u32>) {
        let Some(n) = self.asegurar_efecto(uid, "duck") else { return };
        if let Some(x) = otro.and_then(|o| self.entrada(o)).map(|e| json!({VECINO: e.nombre})) {
            let x = self.vecino(&x, true);
            self.poner_propiedad(Objetivo::Filtro(uid, n), &x);
        }
        self.encender_filtro(uid, n, otro.is_some());
    }

    // -- clips y momentos -----------------------------------------------------------------------------

    /// Cuántos segundos guarda un clip.
    pub fn clip_segundos(&self) -> u32 {
        self.cfg.otro("clip_seconds").as_u64().map_or(30, |n| (n as u32).clamp(5, 300))
    }

    /// `true`: los clips están listos aunque no se esté grabando (gasta procesador todo el tiempo).
    pub fn clips_siempre(&self) -> bool {
        self.cfg.otro("clip_always") == true
    }

    pub fn clips_listos(&self) -> bool {
        self.motor.as_ref().map_or_else(|| self.grabando().is_some() || self.transmitiendo().is_some(), |m| m.repitiendo().is_some())
    }

    pub fn ajustar_clips(&mut self, segundos: u32, siempre: bool) {
        let cambia = segundos != self.clip_segundos();
        self.cfg.poner_otro("clip_seconds", segundos.into());
        self.cfg.poner_otro("clip_always", siempre.into());
        self.cambio();
        if cambia && let Some(m) = &mut self.motor {
            m.parar_repeticion(); // `atender_clips` la vuelve a encender con la medida nueva
        }
        self.atender_clips();
    }

    /// La memoria de clips se enciende al grabar o transmitir y se apaga al terminar todo.
    pub(super) fn atender_clips(&mut self) {
        let al_aire = self.grabando().is_some() || self.transmitiendo().is_some();
        if !al_aire && !self.cerrando_archivo() {
            self.momentos.terminar();
        }
        let (s, carpeta, quiero) = (self.clip_segundos(), self.cfg.carpeta.join("clips"), al_aire || self.clips_siempre());
        let Some(m) = &mut self.motor else { return };
        match (quiero, m.repitiendo().is_some()) {
            (true, false) => {
                if !m.ocupado() {
                    m.cfg = ajustes_en_uso(&m.cfg, &self.cfg);
                }
                if let Err(e) = m.repeticion(s, &carpeta) {
                    self.avisar(e, true);
                }
            }
            (false, true) => m.parar_repeticion(),
            _ => {}
        }
    }

    pub fn guardar_clip(&mut self) {
        let Some(m) = &mut self.motor else {
            self.momento(Clase::Clip, "clip.mp4");
            return self.avisar(t("Guardando el clip"), false);
        };
        match m.guardar_clip() {
            Ok(()) => self.avisar(t("Guardando el clip"), false),
            Err(e) => self.avisar(e, true),
        }
    }

    pub(super) fn empezar_momentos(&mut self, grabacion: bool) {
        let n = self.escena(self.en_vivo).map_or(String::new(), |e| e.nombre.clone());
        self.momentos.empezar(&n, grabacion);
        self.atender_clips();
    }

    /// Anota algo que pasó al aire y lo marca también dentro del MP4.
    pub(super) fn momento(&mut self, c: Clase, texto: &str) {
        if self.momentos.anotar(c, texto)
            && c != Clase::Clip
            && let Some(m) = &self.motor
        {
            m.capitulo(texto);
        }
    }

    pub fn marcar(&mut self, nombre: &str) {
        if !self.momentos.corre() {
            return self.avisar(t("Los momentos se anotan mientras grabas o transmites"), true);
        }
        let n = self.momentos.lista.iter().filter(|m| m.clase == Clase::Marca).count() + 1;
        let x = if nombre.trim().is_empty() { tf!("Momento {}", n) } else { nombre.trim().to_string() };
        self.momento(Clase::Marca, &x);
        self.avisar(tf!("Anotado: {}", x), false);
    }

    /// Deja los capítulos en un archivo junto a la grabación, listos para pegar en YouTube.
    pub(super) fn guardar_capitulos(&mut self, video: &Path) -> bool {
        let c = self.momentos.capitulos(true);
        c.lines().count() > 1 && std::fs::write(video.with_extension("capitulos.txt"), c).is_ok()
    }

    // -- lista de videos -----------------------------------------------------------------------------

    fn input_lista(&mut self) -> Option<u32> {
        const NOMBRE: &str = "Lista de reproducción";
        if let Some(e) = self.entradas.iter().find(|e| e.nombre == NOMBRE) {
            return Some(e.uid);
        }
        self.agregar(tipo("video")?, NOMBRE, json!({}))
    }

    fn sonar(&mut self, ruta: Option<String>) {
        let Some(r) = ruta else {
            self.lista_desde = None;
            return self.avisar(t("La lista terminó"), false);
        };
        if let (Some(u), Some(v)) = (self.input_lista(), tipo("video")) {
            self.poner_propiedad(Objetivo::Input(u), &ajustes_de(v, &r));
            self.lista_desde = Some(Instant::now());
        }
    }

    pub fn lista_ir(&mut self, i: usize) {
        let r = self.lista.poner(i).map(str::to_string);
        self.sonar(r);
    }

    pub fn lista_siguiente(&mut self) {
        if self.lista.archivos.is_empty() {
            return self.avisar(t("Agrega primero videos a la lista"), true);
        }
        let r = self.lista.siguiente().map(str::to_string);
        self.sonar(r);
    }

    pub fn lista_cambio(&mut self) {
        self.cfg.poner_otro("playlist", json!({"files": self.lista.archivos, "loop": self.lista.repetir}));
        self.cambio();
    }

    pub(super) fn atender_lista(&mut self) -> bool {
        // El motor tarda un momento en abrir el nuevo: antes de eso todavía dice que el anterior terminó.
        if self.lista_desde.is_none_or(|d| d.elapsed() < Duration::from_secs(2)) || self.lista.actual.is_none() {
            return false;
        }
        let Some(u) = self.input_lista() else { return false };
        let f = self.fuente(u);
        let fin = self.motor.as_ref().filter(|_| !f.is_null()).is_some_and(|m| m.video_termino(f));
        if fin {
            self.lista_siguiente();
        }
        fin
    }

    // -- preajustes ------------------------------------------------------------------------------------

    fn carpeta_preajustes() -> PathBuf {
        crate::config::carpeta_datos().join("preajustes")
    }

    pub fn preajustes() -> Vec<String> {
        let d = std::fs::read_dir(Self::carpeta_preajustes()).into_iter().flatten().flatten();
        let mut v: Vec<_> = d.map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
        v.sort();
        v.iter().filter_map(|p| Some(p.file_stem()?.to_string_lossy().into_owned())).collect()
    }

    fn archivo_preajuste(n: &str) -> Option<PathBuf> {
        let n: String = n.chars().filter(|c| c.is_alphanumeric() || " .-_".contains(*c)).take(60).collect();
        let n = n.trim().trim_matches('.');
        (!n.is_empty()).then(|| Self::carpeta_preajustes().join(format!("{n}.json")))
    }

    /// Volúmenes, mezclas, overlays y salidas, por nombre de input.
    fn preajuste(&self) -> Value {
        let g = self.a_guardar();
        let audio = self.entradas.iter().filter(|e| e.audio);
        json!({
            "master_volume": self.cfg.maestro, "stream_bus": self.cfg.otro("stream_bus"), "rec_bus": self.cfg.otro("rec_bus"),
            "overlay_cfg": g.cfg.otro("overlay_cfg"), "overlays": g.cfg.otro("overlays"),
            "audio": audio.map(|e| json!({"name": e.nombre, "volume": e.vol, "muted": e.mudo, "buses": e.rutas, "mono": e.mono})).collect::<Vec<_>>(),
        })
    }

    pub fn guardar_preajuste(&mut self, n: &str) {
        let Some(r) = Self::archivo_preajuste(n) else { return self.avisar(t("Escribe un nombre para el preajuste"), true) };
        let x = serde_json::to_string_pretty(&self.preajuste()).unwrap_or_default();
        match std::fs::create_dir_all(Self::carpeta_preajustes()).and_then(|()| std::fs::write(r, x)) {
            Ok(()) => self.avisar(tf!("Preajuste guardado: {}", n.trim()), false),
            Err(e) => self.avisar(tf!("No se pudo guardar: {}", e), true),
        }
    }

    pub fn borrar_preajuste(&mut self, n: &str) {
        let _ = Self::archivo_preajuste(n).map(std::fs::remove_file);
    }

    pub fn usar_preajuste(&mut self, n: &str) {
        let v = Self::archivo_preajuste(n).and_then(|r| serde_json::from_str(&std::fs::read_to_string(r).ok()?).ok());
        let Some(v) = v else { return self.avisar(t("No se pudo leer ese preajuste"), true) };
        let faltan = self.aplicar_preajuste(&v);
        if faltan.is_empty() {
            self.avisar(tf!("Preajuste aplicado: {}", n), false);
        } else {
            self.avisar(tf!("Preajuste aplicado. No están: {}", faltan.join(", ")), true);
        }
    }

    /// Lo aplica a lo que existe; nunca crea inputs. Devuelve los nombres que no encontró.
    fn aplicar_preajuste(&mut self, v: &Value) -> Vec<String> {
        let mut faltan = Vec::new();
        let uid = |e: &Self, n: &str| e.entradas.iter().find(|x| x.nombre == n).map(|x| x.uid);
        for k in ["stream_bus", "rec_bus"] {
            if let Some(b) = v[k].as_u64().filter(|b| *b < 3) {
                self.cfg.poner_otro(k, b.into());
            }
        }
        for a in v["audio"].as_array().into_iter().flatten() {
            let n = a["name"].as_str().unwrap_or_default();
            let Some(u) = uid(self, n) else {
                faltan.push(n.to_string());
                continue;
            };
            self.canal(u, |c| {
                c.vol = a["volume"].as_f64().map_or(c.vol, |v| v.clamp(0., 1.) as f32);
                c.mudo = a["muted"] == true;
                c.mono = a["mono"] == true;
                c.rutas = a["buses"].as_u64().map_or(c.rutas, |b| b as u32 & 7);
            });
        }
        if let Some(m) = v["master_volume"].as_f64() {
            self.maestro(m.clamp(0., 1.) as f32);
        }
        for n in 0..OVERLAYS {
            let a = AjusteOverlay::de_json(&v["overlay_cfg"][n]);
            self.ajustar_overlay(n, |x| *x = a);
            if let Some(nombre) = v["overlays"][n].as_str() {
                match uid(self, nombre) {
                    Some(u) => self.asignar_overlay(n, Contenido::Entrada(u)),
                    None => faltan.push(nombre.into()),
                }
            }
        }
        faltan
    }

    // -- control remoto ----------------------------------------------------------------------------------

    pub fn pin(&self) -> String {
        self.cfg.otro("remote_pin").as_str().filter(|p| p.len() >= 4).map_or_else(pin_nuevo, str::to_string)
    }

    pub fn puerto_remoto(&self) -> u16 {
        self.cfg.otro("remote_port").as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p >= 1024).unwrap_or(crate::remoto::PUERTO)
    }

    pub fn encender_remoto(&mut self, si: bool) {
        self.remoto = None;
        if si {
            let (pin, puerto) = (self.pin(), self.puerto_remoto());
            match Remoto::nuevo(puerto, &pin) {
                Ok(r) => self.remoto = Some(r),
                Err(e) => self.avisar(e, true),
            }
            self.cfg.poner_otro("remote_pin", pin.into());
        }
        self.cfg.poner_otro("remote_enabled", self.remoto.is_some().into());
        self.cambio();
    }

    pub(super) fn atender_remoto(&mut self) -> bool {
        let Some(r) = &mut self.remoto else { return false };
        r.descansar();
        let pedidos = r.pedidos();
        let mut cambio = false;
        for p in pedidos {
            cambio |= !matches!(p.orden, Orden::Estado | Orden::Mirar);
            let x = self.ordenar(p.orden.clone());
            p.responder(x);
        }
        cambio
    }

    /// Hace lo que pidió el celular y devuelve cómo quedó todo.
    fn ordenar(&mut self, o: Orden) -> Result<Value, String> {
        // Si la acción dejó un problema en la barra, ese es el error para el celular.
        let previo = std::mem::take(&mut self.mensaje);
        let canal = |e: &Self, id| e.entrada(id).filter(|e| e.audio).map(|e| e.uid).ok_or(t("Ese audio ya no existe").to_string());
        match o {
            Orden::Estado => {}
            Orden::Mirar => {
                let (w, h) = self.lienzo();
                if let (Some(m), Some(r)) = (&self.motor, &mut self.remoto) {
                    r.mirar(m.api, (w as u32, h as u32), m.cfg.fps);
                }
            }
            Orden::Escena { i, efecto } => {
                if let Some(i) = i {
                    let uid = self.escenas.get(i).map(|e| e.uid).ok_or(t("Esa escena ya no existe"))?;
                    self.ver(uid);
                }
                match efecto.as_str() {
                    "cut" => self.pasar("cut"),
                    "go" => self.pasar(&self.cfg.transicion.clone()),
                    _ => {}
                }
            }
            Orden::Volumen { id, valor } => {
                let u = canal(self, id)?;
                self.canal(u, |c| c.vol = crate::audio::pos_a_vol(valor));
            }
            Orden::Mudo { id, si } => {
                let u = canal(self, id)?;
                self.canal(u, |c| c.mudo = si);
            }
            Orden::Verso { acto, cita } => match acto.as_str() {
                "search" => _ = self.citar(&cita),
                "show" => self.mostrar_biblia(),
                "hide" => self.ocultar_letrero(Letrero::Biblia),
                "next" | "prev" => self.paso_biblia(acto == "next"),
                _ => return Err(t("Orden desconocida").into()),
            },
            Orden::Sugerencia { i, acto } => {
                if !self.sugerencia(i, acto == "show") {
                    return Err(t("Esa sugerencia ya no está").into());
                }
            }
            Orden::Clip => self.guardar_clip(),
            Orden::Marca(n) => self.marcar(&n),
        }
        if self.mensaje.0.is_empty() {
            self.mensaje = previo;
        } else if self.mensaje.1 {
            return Err(self.mensaje.0.clone());
        }
        Ok(self.estado())
    }

    fn estado(&self) -> Value {
        let p = self.pasaje.as_ref();
        let corto = |t: &str| if t.chars().count() > 160 { t.chars().take(157).chain("...".chars()).collect() } else { t.to_string() };
        let escenas = self
            .escenas
            .iter()
            .map(|s| json!({"name": s.nombre, "live": self.en_vivo == Some(s.uid), "preview": self.previa == Some(s.uid)}));
        let audio = self
            .entradas
            .iter()
            .filter(|e| e.audio)
            .map(|e| json!({"id": e.uid, "name": e.nombre, "vol": (crate::audio::vol_a_pos(e.vol) * 100.).round(), "muted": e.mudo}));
        let citas = self.voz.sugerencias.citas.iter().map(|c| json!({"ref": c.pasaje.cita(), "text": corto(&c.pasaje.texto)}));
        let momentos = self.momentos.lista.iter().rev().take(30).map(|m| json!({"at": crate::momentos::corto(m.cuando), "text": m.texto}));
        json!({
            "scenes": escenas.collect::<Vec<_>>(), "audio": audio.collect::<Vec<_>>(), "suggest": citas.collect::<Vec<_>>(),
            "bible": {"live": self.letrero_visible(Letrero::Biblia), "title": p.map_or(String::new(), Pasaje::cita), "text": p.map_or("", |p| &p.texto)},
            "streaming": self.transmitiendo().is_some(), "recording": self.grabando().is_some(),
            "clips": self.clips_listos().then(|| self.clip_segundos()), "moments": momentos.collect::<Vec<_>>(),
        })
    }

    // -- consola X Air --------------------------------------------------------------------------------------

    pub fn conectar_consola(&mut self, ip: &str) {
        self.consola = None;
        match Consola::conectar(ip) {
            Ok(c) => {
                self.consola = Some(c);
                self.cfg.poner_otro("xair_ip", ip.trim().into());
                self.cambio();
            }
            Err(e) => self.avisar(e, true),
        }
    }

    /// Lo que no son inputs ni escenas y también se guardó.
    pub(super) fn restaurar_extras(&mut self) {
        let l = self.cfg.otro("playlist");
        self.lista.archivos = l["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str().map(str::to_string)).collect();
        self.lista.repetir = l["loop"] == true;
        if self.cfg.otro("remote_enabled") == true && self.motor.is_some() {
            self.encender_remoto(true);
        }
        if self.clips_siempre() {
            self.atender_clips();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn con_audio() -> (Estudio, u32, u32) {
        let mut e = Estudio::nuevo(None, Guardado::default(), false);
        let a = e.agregar(tipo("mic").unwrap(), "Púlpito", json!({})).unwrap();
        let b = e.agregar(tipo("desktop_audio").unwrap(), "Música", json!({})).unwrap();
        (e, a, b)
    }

    #[test]
    fn los_filtros_se_guardan_con_su_orden_y_vuelven() {
        let (mut e, a, _) = con_audio();
        e.agregar_filtro(a, "gain_filter", "Ganancia");
        let n = e.agregar_filtro(a, "gain_filter", "Ganancia").unwrap();
        e.poner_propiedad(Objetivo::Filtro(a, n), &json!({"db": 3.5}));
        e.encender_filtro(a, n, false);
        e.subir_filtro(a, n);
        let g = Guardado::de_json(&e.a_guardar().a_json().to_string()).unwrap();
        let mut o = Estudio::nuevo(None, g, false);
        let f = &o.entradas[0].filtros;
        assert_eq!(f.iter().map(|f| (f.nombre.as_str(), f.encendido)).collect::<Vec<_>>(), [("Ganancia 2", false), ("Ganancia", true)]);
        assert_eq!(f[0].ajustes["db"], 3.5);
        let u = o.entradas[0].uid;
        o.quitar_filtro(u, 0);
        assert_eq!(o.entradas[0].filtros.len(), 1);
    }

    #[test]
    fn la_musica_baja_con_la_voz() {
        let (mut e, voz, musica) = con_audio();
        assert_eq!(e.baja_con(musica), None);
        e.bajar_con(musica, Some(voz));
        assert_eq!(e.baja_con(musica), Some(voz));
        e.bajar_con(musica, None);
        assert_eq!(e.baja_con(musica), None);
        e.poner_efecto(voz, "eq", "low", -4.0);
        assert!(e.efecto_si(voz, "eq") && e.ajuste_efecto(voz, "eq", "low") == -4.0);
        e.alternar_efecto(voz, "eq");
        assert!(!e.efecto_si(voz, "eq"));
        assert_eq!(e.ajuste_efecto(voz, "eq", "low"), -4.0, "apagarlo no borra sus ajustes");
    }

    #[test]
    fn un_preajuste_vuelve_a_dejar_todo_como_estaba() {
        let (mut e, a, b) = con_audio();
        let logo = e.agregar(tipo("image").unwrap(), "Logo", json!({})).unwrap();
        e.canal(a, |c| (c.vol, c.rutas) = (0.5, 3));
        e.asignar_overlay(2, Contenido::Entrada(logo));
        e.ajustar_overlay(2, |x| x.pos = "tr".into());
        let p = e.preajuste();
        e.canal(a, |c| (c.vol, c.rutas) = (1.0, 1));
        e.ajustar_overlay(2, |x| x.pos = "bl".into());
        e.vaciar_overlay(2);
        e.eliminar(b);
        assert_eq!(e.aplicar_preajuste(&p), ["Música"]);
        let c = e.entrada(a).unwrap();
        assert_eq!((c.vol, c.rutas), (0.5, 3));
        assert_eq!((e.nombre_overlay(2).as_deref(), e.overlays[2].ajuste.pos.as_str()), (Some("Logo"), "tr"));
        assert!(Estudio::archivo_preajuste("../../malo").unwrap().ends_with("preajustes/malo.json"));
        assert!(Estudio::archivo_preajuste(" ./ ").is_none());
    }

    #[test]
    fn el_celular_manda_y_recibe_el_estado() {
        let (mut e, a, _) = con_audio();
        e.nueva_escena("B");
        let s = e.ordenar(Orden::Escena { i: Some(1), efecto: "cut".into() }).unwrap();
        assert_eq!((&s["scenes"][1]["live"], &s["scenes"][0]["preview"]), (&json!(true), &json!(true)));
        assert!(e.ordenar(Orden::Escena { i: Some(9), efecto: String::new() }).is_err());
        let s = e.ordenar(Orden::Mudo { id: a, si: true }).unwrap();
        assert_eq!(s["audio"][0]["muted"], true);
        assert!(e.ordenar(Orden::Verso { acto: "search".into(), cita: "Juan 3:16".into() }).is_err(), "sin Biblia avisa");
        assert!(e.ordenar(Orden::Marca("x".into())).is_err(), "sin grabar no hay momentos");
        e.grabar_o_parar();
        let s = e.ordenar(Orden::Marca("Testimonio".into())).unwrap();
        assert_eq!(s["moments"][0]["text"], "Testimonio");
    }

    #[test]
    fn la_lista_de_videos_se_guarda_y_avanza() {
        let (mut e, ..) = con_audio();
        e.lista.archivos = vec!["a.mp4".into(), "b.mp4".into()];
        e.lista.repetir = true;
        e.lista_cambio();
        e.lista_siguiente();
        e.lista_siguiente();
        assert_eq!(e.lista.actual, Some(1));
        let v = e.entradas.iter().find(|e| e.nombre == "Lista de reproducción").unwrap();
        assert_eq!(v.ajustes["local_file"], "b.mp4");
        let g = Guardado::de_json(&e.a_guardar().a_json().to_string()).unwrap();
        let o = Estudio::nuevo(None, g, false);
        assert_eq!((o.lista.archivos.len(), o.lista.repetir), (2, true));
    }
}
