//! Las opciones de cualquier fuente o filtro, tal como las describe OBS: así sirven todas sin escribirlas una por una.

use crate::ffi::{Api, Obj};
use crate::motor::{Datos, Motor, cs, texto};
use serde_json::{Map, Value, json};
use std::ptr::null_mut;

#[derive(Debug, Clone, PartialEq)]
pub enum Clase {
    Si,
    /// Mínimo, máximo, paso y unidad. `true` si solo acepta enteros.
    Numero {
        min: f64,
        max: f64,
        paso: f64,
        unidad: String,
        entero: bool,
    },
    Texto {
        clave: bool,
        renglones: bool,
    },
    Nota,
    Ruta {
        carpeta: bool,
    },
    /// Nombre, valor y si se puede elegir.
    Lista(Vec<(String, Value, bool)>),
    Color {
        alfa: bool,
    },
    Letra,
    Boton,
    Grupo(Vec<Propiedad>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Propiedad {
    pub nombre: String,
    pub texto: String,
    pub activa: bool,
    pub clase: Clase,
}

/// Un filtro puesto en un input.
pub struct Filtro {
    pub tipo: String,
    pub nombre: String,
    pub encendido: bool,
    pub ajustes: Value,
    /// Con referencia propia (NULL sin motor).
    pub(crate) obs: Obj,
}

impl Filtro {
    pub fn a_json(&self) -> Value {
        json!({"kind": self.tipo, "name": self.nombre, "enabled": self.encendido, "settings": self.ajustes})
    }
}

/// # Safety
/// `p` es una propiedad viva.
unsafe fn leer_una(a: &Api, p: Obj) -> Option<Propiedad> {
    unsafe {
        if !(a.obs_property_visible)(p) {
            return None;
        }
        let clase = match (a.obs_property_get_type)(p) {
            1 => Clase::Si,
            2 => Clase::Numero {
                min: (a.obs_property_int_min)(p).into(),
                max: (a.obs_property_int_max)(p).into(),
                paso: f64::from((a.obs_property_int_step)(p)).max(1.0),
                unidad: texto((a.obs_property_int_suffix)(p)),
                entero: true,
            },
            3 => Clase::Numero {
                min: (a.obs_property_float_min)(p),
                max: (a.obs_property_float_max)(p),
                paso: Some((a.obs_property_float_step)(p)).filter(|n| *n > 0.0).unwrap_or(0.01),
                unidad: texto((a.obs_property_float_suffix)(p)),
                entero: false,
            },
            4 => match (a.obs_property_text_type)(p) {
                3 => Clase::Nota,
                t => Clase::Texto { clave: t == 1, renglones: t == 2 },
            },
            5 => Clase::Ruta { carpeta: (a.obs_property_path_type)(p) == 2 },
            6 => {
                let formato = (a.obs_property_list_format)(p);
                let valor = |i| match formato {
                    1 => json!((a.obs_property_list_item_int)(p, i)),
                    2 => json!((a.obs_property_list_item_float)(p, i)),
                    4 => json!((a.obs_property_list_item_bool)(p, i)),
                    _ => json!(texto((a.obs_property_list_item_string)(p, i))),
                };
                let total = (a.obs_property_list_item_count)(p);
                let una = |i| (texto((a.obs_property_list_item_name)(p, i)), valor(i), !(a.obs_property_list_item_disabled)(p, i));
                Clase::Lista((0..total).map(una).collect())
            }
            c @ (7 | 13) => Clase::Color { alfa: c == 13 },
            8 => Clase::Boton,
            9 => Clase::Letra,
            12 => {
                let dentro = leer_todas(a, (a.obs_property_group_content)(p));
                // Un grupo con casilla se muestra como la casilla y, debajo, lo suyo.
                let casilla = ((a.obs_property_group_type)(p) == 2).then(|| Propiedad {
                    nombre: texto((a.obs_property_name)(p)),
                    texto: texto((a.obs_property_description)(p)),
                    activa: true,
                    clase: Clase::Si,
                });
                Clase::Grupo(casilla.into_iter().chain(dentro).collect())
            }
            _ => return None,
        };
        let nombre = texto((a.obs_property_name)(p));
        let t = texto((a.obs_property_description)(p));
        Some(Propiedad { texto: if t.is_empty() { nombre.clone() } else { t }, nombre, activa: (a.obs_property_enabled)(p), clase })
    }
}

unsafe fn leer_todas(a: &Api, props: Obj) -> Vec<Propiedad> {
    let mut v = Vec::new();
    unsafe {
        let mut p = (a.obs_properties_first)(props);
        while !p.is_null() {
            v.extend(leer_una(a, p));
            if !(a.obs_property_next)(&mut p) {
                break;
            }
        }
    }
    v
}

impl Motor {
    /// Las opciones de una fuente o filtro y su valor actual (también los de fábrica).
    pub fn propiedades(&self, o: Obj) -> (Vec<Propiedad>, Value) {
        let a = self.api;
        unsafe {
            let props = (a.obs_source_properties)(o);
            if props.is_null() {
                return (Vec::new(), json!({}));
            }
            let v = leer_todas(a, props);
            (a.obs_properties_destroy)(props);
            (v, self.ajustes(o, true))
        }
    }

    /// Lo que tiene puesto una fuente. `todos` incluye lo que sigue como viene de fábrica.
    pub fn ajustes(&self, o: Obj, todos: bool) -> Value {
        let a = self.api;
        unsafe {
            let d = (a.obs_source_get_settings)(o);
            let t = texto(if todos { (a.obs_data_get_json_with_defaults)(d) } else { (a.obs_data_get_json)(d) });
            (a.obs_data_release)(d);
            serde_json::from_str(&t).unwrap_or_else(|_| json!({}))
        }
    }

    /// Aprieta un botón de las opciones (por ejemplo «Desactivar» de una cámara).
    pub fn apretar(&self, o: Obj, nombre: &str) {
        let a = self.api;
        unsafe {
            let props = (a.obs_source_properties)(o);
            let p = if props.is_null() { null_mut() } else { (a.obs_properties_get)(props, cs(nombre).as_ptr()) };
            if !p.is_null() {
                (a.obs_property_button_clicked)(p, o);
            }
            if !props.is_null() {
                (a.obs_properties_destroy)(props);
            }
        }
    }

    /// Los filtros que trae el motor para video o para audio: tipo y nombre. Si hay dos versiones queda la nueva.
    pub fn filtros(&self, video: bool) -> Vec<(String, String)> {
        let a = self.api;
        let mut v = std::collections::BTreeMap::new();
        let mut tipos: Vec<_> = self.tipos_filtro.iter().cloned().collect();
        tipos.sort();
        for t in tipos {
            let id = cs(&t);
            let b = unsafe { (a.obs_get_source_output_flags)(id.as_ptr()) };
            // 1 = video, 2 = audio, 256 = obsoleto
            if b & if video { 1 } else { 2 } != 0 && b & 256 == 0 {
                let n = unsafe { texto((a.obs_source_get_display_name)(id.as_ptr())) };
                v.insert(if n.is_empty() { t.clone() } else { n }, t);
            }
        }
        v.into_iter().map(|(n, t)| (t, n)).collect()
    }

    /// Crea un filtro y lo pone al final de la fuente. NULL si este equipo no lo tiene.
    pub fn poner_filtro(&self, fuente: Obj, tipo: &str, nombre: &str, ajustes: &Value, encendido: bool) -> Obj {
        if !self.tipos_filtro.contains(tipo) {
            return null_mut();
        }
        let d = Datos::nuevo(self.api, ajustes);
        unsafe {
            let o = (self.api.obs_source_create_private)(cs(tipo).as_ptr(), cs(nombre).as_ptr(), d.1);
            if !o.is_null() {
                (self.api.obs_source_filter_add)(fuente, o);
                (self.api.obs_source_set_enabled)(o, encendido);
            }
            o
        }
    }

    pub fn encender(&self, filtro: Obj, si: bool) {
        unsafe { (self.api.obs_source_set_enabled)(filtro, si) }
    }

    pub fn quitar_filtro(&self, fuente: Obj, filtro: Obj) {
        unsafe {
            (self.api.obs_source_filter_remove)(fuente, filtro);
            (self.api.obs_source_release)(filtro);
        }
    }

    pub fn orden_filtro(&self, fuente: Obj, filtro: Obj, n: usize) {
        unsafe { (self.api.obs_source_filter_set_index)(fuente, filtro, n) }
    }
}

/// Cambia un número dentro de sus límites y redondeado a su paso.
pub fn ajustar_numero(v: f64, min: f64, max: f64, paso: f64, entero: bool) -> Value {
    let v = ((v - min) / paso).round() * paso + min;
    let v = v.clamp(min, max);
    if entero { json!(v.round() as i64) } else { json!((v * 1e6).round() / 1e6) }
}

/// Mezcla cambios sobre unos ajustes.
pub fn con(ajustes: &Value, cambios: &Value) -> Value {
    let mut m: Map<String, Value> = ajustes.as_object().cloned().unwrap_or_default();
    m.extend(cambios.as_object().cloned().unwrap_or_default());
    m.into()
}

/// Color de OBS (0xAABBGGRR) desde «#rrggbb» o «#rrggbbaa», y al revés.
pub fn color_de_hex(t: &str) -> Option<u32> {
    let h = t.trim().trim_start_matches('#');
    let n = u32::from_str_radix(h, 16).ok()?;
    let (rgb, a) = match h.len() {
        6 => (n, 0xFF),
        8 => (n >> 8, n & 0xFF),
        _ => return None,
    };
    Some(a << 24 | (rgb & 0xFF) << 16 | (rgb & 0xFF00) | rgb >> 16)
}

pub fn hex_de_color(c: u32) -> String {
    let (r, g, b, a) = (c & 0xFF, c >> 8 & 0xFF, c >> 16 & 0xFF, c >> 24);
    if a == 0xFF { format!("#{r:02x}{g:02x}{b:02x}") } else { format!("#{r:02x}{g:02x}{b:02x}{a:02x}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_numeros_respetan_limites_y_paso() {
        assert_eq!(ajustar_numero(7.4, 0.0, 10.0, 1.0, true), json!(7));
        assert_eq!(ajustar_numero(99.0, 0.0, 10.0, 1.0, true), json!(10));
        assert_eq!(ajustar_numero(0.1234, 0.0, 1.0, 0.01, false), json!(0.12));
        assert_eq!(ajustar_numero(-3.0, -5.0, 5.0, 2.0, true), json!(-3));
    }

    #[test]
    fn los_colores_van_y_vuelven() {
        assert_eq!(color_de_hex("#ff8000"), Some(0xFF00_80FF));
        assert_eq!(hex_de_color(0xFF00_80FF), "#ff8000");
        assert_eq!(hex_de_color(color_de_hex("11223344").unwrap()), "#11223344");
        assert_eq!(color_de_hex("rojo"), None);
    }

    #[test]
    fn los_cambios_no_borran_lo_demas() {
        assert_eq!(con(&json!({"a": 1, "b": 2}), &json!({"b": 3})), json!({"a": 1, "b": 3}));
    }
}
