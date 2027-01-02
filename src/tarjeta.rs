//! Versículos y títulos dibujados como una imagen transparente del tamaño del lienzo: mismas medidas que el ADV en Python.
//! Las medidas están pensadas para 1920 × 1080 y se escalan al tamaño real.

use crate::propiedades::color_de_hex;
use cosmic_text::{Align, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight};
use image::RgbaImage;
use serde_json::{Value, json};
use tiny_skia::{ColorU8, FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, PremultipliedColorU8, Rect, Transform};

/// Cómo se ve un diseño. El usuario puede cambiar todo.
#[derive(Debug, Clone, PartialEq)]
pub struct Estilo {
    pub letra: String,
    /// La letra más grande; si el texto no cabe se achica.
    pub tam: u32,
    pub texto: String,
    pub caja: String,
    pub acento: String,
    /// De la caja, en %.
    pub opacidad: u32,
}

/// Dónde va un título en la pantalla.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sitio {
    /// -1 izquierda, 0 centro, 1 derecha.
    pub lado: i32,
    /// Cuánto se mete hacia el centro y cuánto sube, de 0 a 1.
    pub adentro: f32,
    pub arriba: f32,
    /// La imagen del diseño «Tu imagen».
    pub fondo: String,
}

/// Clave guardada, nombre en pantalla y estilo de fábrica.
pub struct Diseno {
    pub clave: &'static str,
    pub nombre: &'static str,
    base: (&'static str, u32, &'static str, &'static str, &'static str, u32),
}

pub const VERSICULOS: [Diseno; 3] = [
    Diseno { clave: "franja", nombre: "Franja inferior", base: ("Segoe UI", 46, "#ffffff", "#0c0e14", "#e8b04a", 91) },
    Diseno { clave: "tarjeta", nombre: "Tarjeta lateral", base: ("Georgia", 54, "#221a14", "#f8f4ec", "#8a4b1f", 96) },
    Diseno { clave: "completa", nombre: "Pantalla completa", base: ("Georgia", 76, "#ffffff", "#080a10", "#e8b04a", 84) },
];

pub const TITULOS: [Diseno; 4] = [
    Diseno { clave: "barra", nombre: "Barra", base: ("Segoe UI", 62, "#ffffff", "#0c0e14", "#e8b04a", 90) },
    Diseno { clave: "etiqueta", nombre: "Etiqueta", base: ("Segoe UI", 54, "#17130a", "#0c0e14", "#f4f4f5", 92) },
    Diseno { clave: "linea", nombre: "Línea", base: ("Georgia", 64, "#ffffff", "#000000", "#e8b04a", 70) },
    // Sin imagen elegida se ve como la barra.
    Diseno { clave: "imagen", nombre: "Tu imagen", base: ("Segoe UI", 54, "#ffffff", "#0c0e14", "#ffffff", 90) },
];

pub fn diseno(lista: &'static [Diseno], clave: &str) -> &'static Diseno {
    lista.iter().find(|d| d.clave == clave).unwrap_or(&lista[0])
}

impl Diseno {
    /// El de fábrica más lo que cambió el usuario.
    pub fn estilo(&self, v: &Value) -> Estilo {
        let (letra, tam, texto, caja, acento, opacidad) = self.base;
        let c = |k: &str, d: &str| v[k].as_str().filter(|t| !t.is_empty()).unwrap_or(d).to_string();
        let n = |k: &str, d: u32, min, max| v[k].as_u64().map_or(d, |n| (n as u32).clamp(min, max));
        Estilo {
            letra: c("face", letra),
            tam: n("size", tam, 20, 200),
            texto: c("text", texto),
            caja: c("box", caja),
            acento: c("accent", acento),
            opacidad: n("opacity", opacidad, 0, 100),
        }
    }
}

impl Estilo {
    pub fn a_json(&self) -> Value {
        json!({"face": self.letra, "size": self.tam, "text": self.texto, "box": self.caja, "accent": self.acento, "opacity": self.opacidad})
    }
}

/// Ancho del texto, alto máximo y letra más chica de cada diseño de versículo.
fn limites(clave: &str) -> (f32, f32, u32) {
    match clave {
        "tarjeta" => (620., 760., 34),
        "completa" => (1400., 780., 42),
        _ => (1600., 300., 32),
    }
}

const RENGLON: f32 = 1.28;

pub struct Pincel {
    letras: FontSystem,
    cache: SwashCache,
    /// La última imagen de fondo, ya abierta.
    fondo: Option<(String, RgbaImage)>,
}

/// Un texto ya medido.
struct Texto {
    b: Buffer,
    ancho: f32,
    alto: f32,
}

fn rgba(hex: &str, opacidad: u32) -> (u8, u8, u8, u8) {
    let c = color_de_hex(hex).unwrap_or(0xFFFF_FFFF);
    (c as u8, (c >> 8) as u8, (c >> 16) as u8, (opacidad * 255 / 100) as u8)
}

fn es_claro(hex: &str) -> bool {
    let (r, g, b, _) = rgba(hex, 100);
    u32::from(r) * 3 + u32::from(g) * 6 + u32::from(b) > 1150
}

fn caja(p: &mut Pixmap, k: f32, (x, y, w, h): (f32, f32, f32, f32), radio: f32, hex: &str, opacidad: u32) {
    let (r, g, b, a) = rgba(hex, opacidad);
    let mut pintura = Paint { anti_alias: true, ..Paint::default() };
    pintura.set_color_rgba8(r, g, b, a);
    let camino = if radio > 0. {
        // Esquinas redondas con cuatro curvas.
        let (c, mut t) = (radio * 0.5523, PathBuilder::new());
        t.move_to(x + radio, y);
        t.line_to(x + w - radio, y);
        t.cubic_to(x + w - radio + c, y, x + w, y + radio - c, x + w, y + radio);
        t.line_to(x + w, y + h - radio);
        t.cubic_to(x + w, y + h - radio + c, x + w - radio + c, y + h, x + w - radio, y + h);
        t.line_to(x + radio, y + h);
        t.cubic_to(x + radio - c, y + h, x, y + h - radio + c, x, y + h - radio);
        t.line_to(x, y + radio);
        t.cubic_to(x, y + radio - c, x + radio - c, y, x + radio, y);
        t.close();
        t.finish()
    } else {
        Rect::from_xywh(x, y, w, h).map(PathBuilder::from_rect)
    };
    if let Some(c) = camino {
        p.fill_path(&c, &pintura, FillRule::Winding, Transform::from_scale(k, k), None);
    }
}

/// Dibuja una imagen encima, achicada con cuidado para que no se vea dentada.
fn pegar(p: &mut Pixmap, f: &RgbaImage, (w, h): (u32, u32), (x, y): (i32, i32)) {
    let chica = image::imageops::resize(f, w, h, image::imageops::FilterType::Triangle);
    let Some(mut m) = Pixmap::new(w, h) else { return };
    for (d, c) in m.pixels_mut().iter_mut().zip(chica.pixels()) {
        *d = ColorU8::from_rgba(c[0], c[1], c[2], c[3]).premultiply();
    }
    p.draw_pixmap(x, y, m.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
}

impl Pincel {
    /// Lee las letras instaladas: tarda un momento, así que se crea una sola vez.
    pub fn nuevo() -> Self {
        Self { letras: FontSystem::new(), cache: SwashCache::new(), fondo: None }
    }

    /// Las familias instaladas, sin repetir.
    pub fn familias(&self) -> Vec<String> {
        let mut v: Vec<_> = self.letras.db().faces().filter_map(|f| f.families.first()).map(|f| f.0.clone()).collect();
        v.sort_by_key(|f| f.to_lowercase());
        v.dedup();
        v
    }

    fn medir(&mut self, t: &str, letra: &str, px: f32, peso: u16, ancho: f32, al: Align) -> Texto {
        let mut b = Buffer::new(&mut self.letras, Metrics::new(px, px * RENGLON));
        b.set_size(Some(ancho), None);
        let a = Attrs::new().family(Family::Name(letra)).weight(Weight(peso));
        b.set_text(t, &a, Shaping::Advanced, Some(al));
        b.shape_until_scroll(&mut self.letras, false);
        let (mut w, mut n) = (0f32, 0);
        for r in b.layout_runs() {
            (w, n) = (w.max(r.line_w), n + 1);
        }
        Texto { b, ancho: w, alto: n as f32 * px * RENGLON }
    }

    /// Escribe en (x, y) del lienzo de 1920 × 1080.
    fn escribir(&mut self, p: &mut Pixmap, k: f32, t: &mut Texto, x: f32, y: f32, hex: &str) {
        // Se vuelve a medir al tamaño real: la letra queda nítida en cualquier resolución.
        let m = t.b.metrics();
        let (ancho, _) = t.b.size();
        t.b.set_metrics_and_size(Metrics::new(m.font_size * k, m.line_height * k), ancho.map(|a| a * k + 1.), None);
        t.b.shape_until_scroll(&mut self.letras, false);
        let (r, g, b, _) = rgba(hex, 100);
        let (w, h, x0, y0) = (p.width() as i32, p.height() as i32, (x * k).round() as i32, (y * k).round() as i32);
        let px = p.pixels_mut();
        t.b.draw(&mut self.letras, &mut self.cache, Color::rgb(r, g, b), |dx, dy, dw, dh, c| {
            let a = u32::from(c.a());
            if a == 0 {
                return;
            }
            for yy in (y0 + dy).max(0)..(y0 + dy + dh as i32).min(h) {
                for xx in (x0 + dx).max(0)..(x0 + dx + dw as i32).min(w) {
                    let d = &mut px[(yy * w + xx) as usize];
                    let mezcla = |n: u8, v: u8| ((u32::from(n) * a + u32::from(v) * (255 - a)) / 255) as u8;
                    let al = mezcla(255, d.alpha());
                    let m = |n: u8, v: u8| mezcla(n, v).min(al);
                    *d = PremultipliedColorU8::from_rgba(m(c.r(), d.red()), m(c.g(), d.green()), m(c.b(), d.blue()), al).unwrap_or(*d);
                }
            }
        });
    }

    /// La letra más grande con la que cabe. `None` si ni con la más chica (pasaje muy largo).
    fn encajar(&mut self, clave: &str, cuerpo: &str, e: &Estilo) -> Option<Texto> {
        let (ancho, alto, chica) = limites(clave);
        let (peso, al) = (if clave == "franja" { 500 } else { 400 }, if clave == "completa" { Align::Center } else { Align::Left });
        let mut px = e.tam;
        loop {
            let t = self.medir(cuerpo, &e.letra, px as f32, peso, ancho, al);
            if t.alto <= alto {
                return Some(t);
            }
            if px <= chica {
                return None;
            }
            px = px.saturating_sub(2).max(chica);
        }
    }

    /// Un pasaje que no cabe se reparte en páginas, cada una con la cita y su número.
    pub fn paginas(&mut self, clave: &str, cuerpo: &str, cita: &str, e: &Estilo) -> Vec<(String, String)> {
        if self.encajar(clave, cuerpo, e).is_some() {
            return vec![(cuerpo.into(), cita.into())];
        }
        let (ancho, alto, _) = limites(clave);
        let palabras: Vec<_> = cuerpo.split_whitespace().collect();
        let mut trozos = Vec::new();
        let mut i = 0;
        while i < palabras.len() {
            // Búsqueda por mitades: cuántas palabras caben en esta página.
            let (mut lo, mut hi) = (1, palabras.len() - i);
            while lo < hi {
                let n = (lo + hi).div_ceil(2);
                if self.medir(&palabras[i..i + n].join(" "), &e.letra, e.tam as f32, 500, ancho, Align::Left).alto <= alto {
                    lo = n;
                } else {
                    hi = n - 1;
                }
            }
            trozos.push(palabras[i..i + lo].join(" "));
            i += lo;
        }
        let total = trozos.len();
        trozos.into_iter().enumerate().map(|(n, t)| (t, format!("{cita} ({}/{total})", n + 1))).collect()
    }

    /// Cuántos renglones ocupa, para calcular cuánto tarda en leerse.
    pub fn renglones(&mut self, clave: &str, cuerpo: &str, e: &Estilo) -> usize {
        self.encajar(clave, cuerpo, e).map_or(6, |t| t.b.layout_runs().count())
    }

    pub fn versiculo(&mut self, clave: &str, cuerpo: &str, cita: &str, e: &Estilo, (w, h): (u32, u32)) -> Option<Pixmap> {
        let mut t = self.encajar(clave, cuerpo, e)?;
        let (mut p, k) = (Pixmap::new(w, h)?, w as f32 / 1920.);
        let al = t.alto;
        match clave {
            "tarjeta" => {
                let y = (1080. - (al + 200.)) / 2.;
                caja(&mut p, k, (1130., y, 720., al + 200.), 16., &e.caja, e.opacidad);
                let mut c = self.medir(cita, "Segoe UI", 40., 700, 640., Align::Left);
                self.escribir(&mut p, k, &mut c, 1180., y + 48., &e.acento);
                caja(&mut p, k, (1180., y + 115., 90., 4.), 0., &e.acento, 100);
                self.escribir(&mut p, k, &mut t, 1180., y + 148., &e.texto);
            }
            "completa" => {
                let y = (1080. - al - 110.) / 2.;
                caja(&mut p, k, (0., 0., 1920., 1080.), 0., &e.caja, e.opacidad);
                self.escribir(&mut p, k, &mut t, 260., y, &e.texto);
                caja(&mut p, k, (910., y + al + 40., 100., 4.), 0., &e.acento, 100);
                let mut c = self.medir(cita, "Segoe UI", 40., 600, 1400., Align::Center);
                self.escribir(&mut p, k, &mut c, 260., y + al + 64., &e.acento);
            }
            _ => {
                let y = 1080. - 60. - (al + 96.);
                caja(&mut p, k, (100., y, 1720., al + 96.), 18., &e.caja, e.opacidad);
                if !cita.is_empty() {
                    let mut c = self.medir(cita, "Segoe UI", 32., 700, 1500., Align::Left);
                    let an = (c.ancho + 70.).max(270.);
                    caja(&mut p, k, (150., y - 30., an, 60.), 10., &e.acento, 100);
                    let color = if es_claro(&e.acento) { "#17130a" } else { "#ffffff" };
                    let (x, ty) = (150. + (an - c.ancho) / 2., y - 30. + (60. - c.alto) / 2.);
                    self.escribir(&mut p, k, &mut c, x, ty, color);
                }
                self.escribir(&mut p, k, &mut t, 160., y + 52., &e.texto);
            }
        }
        Some(p)
    }

    /// Abre la imagen de fondo, una sola vez. `None` si no hay o no se puede leer.
    fn fondo(&mut self, ruta: &str) -> Option<&RgbaImage> {
        if self.fondo.as_ref().is_none_or(|f| f.0 != ruta) {
            self.fondo = image::open(ruta).ok().map(|i| (ruta.to_string(), i.into_rgba8()));
        }
        self.fondo.as_ref().map(|f| &f.1)
    }

    /// Nombre y cargo.
    pub fn titulo(&mut self, clave: &str, nombre: &str, cargo: &str, e: &Estilo, s: &Sitio, (w, h): (u32, u32)) -> Option<Pixmap> {
        let lado = s.lado;
        let (mut p, k) = (Pixmap::new(w, h)?, w as f32 / 1920.);
        let (mut px, chico) = (e.tam as f32, (e.tam as f32 * 0.62).max(20.));
        let mut a = self.medir(nombre, &e.letra, px, 700, 3000., Align::Left);
        while a.ancho > 1480. && px > 28. {
            px -= 2.;
            a = self.medir(nombre, &e.letra, px, 700, 3000., Align::Left);
        }
        let mut b = self.medir(cargo, "Segoe UI", chico, 500, 1480., Align::Left);
        let hay = !cargo.is_empty();
        let (ab, hb) = if hay { (b.ancho, b.alto) } else { (0., 0.) };
        let (adentro, sube) = (s.adentro * 1100., s.arriba * 880.);
        let en = |ancho: f32| match lado {
            -1 => (110. + adentro).min(1900. - ancho).max(20.),
            0 => (1920. - ancho) / 2.,
            _ => (1810. - adentro - ancho).max(20.),
        };
        match clave {
            "imagen" if self.fondo(&s.fondo).is_some() => {
                let f = self.fondo(&s.fondo)?;
                let forma = f.width() as f32 / f.height() as f32;
                let (an, al) = (a.ancho.max(ab), a.alto + hb);
                // Una plantilla con la forma de la pantalla la cubre entera; una placa se acomoda al texto.
                let entera = (forma - w as f32 / h as f32).abs() < 0.03;
                let alto = if entera { 1920. / forma } else { (al / 0.62).max(an / 0.82 / forma) };
                let (x, y) = if entera { (0., 0.) } else { (en(alto * forma), (990. - alto - sube).max(20.)) };
                let medida = (((alto * forma * k).round() as u32).max(1), ((alto * k).round() as u32).max(1));
                pegar(&mut p, f, medida, ((x * k).round() as i32, (y * k).round() as i32));
                let (tx, ty) = if entera { (en(an), (990. - al - sube).max(20.)) } else { (x, y + (alto - al) / 2.) };
                let en_linea = |t: f32| match lado {
                    _ if !entera => tx + (alto * forma - t) / 2.,
                    -1 => tx,
                    0 => tx + (an - t) / 2.,
                    _ => tx + an - t,
                };
                let (xa, xb) = (en_linea(a.ancho), en_linea(ab));
                self.escribir(&mut p, k, &mut a, xa, ty, &e.texto);
                self.escribir(&mut p, k, &mut b, xb, ty + a.alto, &e.acento);
            }
            "etiqueta" => {
                let (wa, ha) = (a.ancho + 64., a.alto + 22.);
                let (wb, alto_b) = (ab + 52., if hay { hb + 20. } else { 0. });
                let (x, y) = (en(wa.max(wb)), (985. - ha - alto_b - sube).max(20.));
                caja(&mut p, k, (x, y, wa, ha), 12., &e.acento, 100);
                self.escribir(&mut p, k, &mut a, x + 32., y + 11., &e.texto);
                if hay {
                    caja(&mut p, k, (x, y + ha + 6., wb, alto_b), 10., &e.caja, e.opacidad);
                    self.escribir(&mut p, k, &mut b, x + 26., y + ha + 16., "#ffffff");
                }
            }
            "linea" => {
                let an = a.ancho.max(ab);
                let y = (960. - a.alto - hb - sube).max(20.);
                // Sombra suave de lado a lado para que se lea sobre cualquier video.
                for i in 0..12 {
                    let alto = 1080. - (y - 110.) - i as f32 * 20.;
                    caja(&mut p, k, (0., 1080. - alto, 1920., alto), 0., &e.caja, e.opacidad / 9);
                }
                let x = en(an);
                let centro = |t: f32| if lado == 0 { x + (an - t) / 2. } else { x };
                let xa = centro(a.ancho);
                self.escribir(&mut p, k, &mut a, xa, y, &e.texto);
                caja(&mut p, k, (centro(120.), y + a.alto + 8., 120., 5.), 2.5, &e.acento, 100);
                self.escribir(&mut p, k, &mut b, centro(ab), y + a.alto + 24., &e.texto);
            }
            _ => {
                let (an, al) = (a.ancho.max(ab) + 90., a.alto + hb + 44.);
                let (x, y) = (en(an), (990. - al - sube).max(20.));
                caja(&mut p, k, (x, y, an, al), 14., &e.caja, e.opacidad);
                caja(&mut p, k, (x + 22., y + 24., 7., al - 48.), 3.5, &e.acento, 100);
                self.escribir(&mut p, k, &mut a, x + 50., y + 20., &e.texto);
                self.escribir(&mut p, k, &mut b, x + 50., y + 22. + a.alto, &e.acento);
            }
        }
        Some(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LARGO: &str =
        "Porque de tal manera amó Dios al mundo, que ha dado a su Hijo unigénito, para que todo aquel que en él cree no se pierda. ";

    #[test]
    fn dibuja_los_disenos_donde_toca() {
        let mut p = Pincel::nuevo();
        for d in &VERSICULOS {
            let m = p.versiculo(d.clave, LARGO, "Juan 3:16", &d.estilo(&Value::Null), (1280, 720)).unwrap();
            let pinta = |x: u32, y: u32| m.pixel(x, y).unwrap().alpha() > 0;
            let (arriba, abajo, derecha) = (pinta(640, 20), pinta(640, 640), pinta(1100, 360));
            let esperado = match d.clave {
                "franja" => (false, true, false),
                "tarjeta" => (false, false, true),
                _ => (true, true, true),
            };
            assert_eq!((arriba, abajo, derecha), esperado, "{}", d.clave);
        }
        let izquierda = Sitio { lado: -1, ..Default::default() };
        for d in &TITULOS {
            let m = p.titulo(d.clave, "Ana Pérez", "Pastora", &d.estilo(&Value::Null), &izquierda, (1280, 720)).unwrap();
            assert!(m.pixels().iter().any(|x| x.alpha() > 200), "{}", d.clave);
            assert_eq!(m.pixel(1200, 100).unwrap().alpha(), 0, "{}", d.clave);
        }
    }

    #[test]
    fn la_imagen_propia_se_acomoda_al_texto_o_cubre_la_pantalla() {
        let (d, medida) = (&TITULOS[3], (1280, 720));
        let ruta = |n: &str, w, h| {
            let r = std::env::temp_dir().join(format!("adv-fondo-{n}-{}.png", std::process::id()));
            RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 30, 255])).save(&r).unwrap();
            r.to_string_lossy().into_owned()
        };
        let mut p = Pincel::nuevo();
        let mut pinta = |fondo: &str, lado, arriba| {
            let s = Sitio { lado, arriba, adentro: 0., fondo: fondo.into() };
            p.titulo(d.clave, "Ana Pérez", "Pastora", &d.estilo(&Value::Null), &s, medida).unwrap()
        };
        let roja = |m: &Pixmap, x, y| m.pixel(x, y).is_some_and(|c| (c.red(), c.green(), c.alpha()) == (200, 30, 255));
        let (placa, pantalla) = (ruta("placa", 800, 200), ruta("pantalla", 1920, 1080));
        let m = pinta(&placa, -1, 0.);
        assert!(roja(&m, 80, 655) && m.pixel(1200, 655).unwrap().alpha() == 0 && m.pixel(80, 100).unwrap().alpha() == 0);
        let m = pinta(&placa, 1, 1.);
        assert!(roja(&m, 1200, 60) && m.pixel(80, 655).unwrap().alpha() == 0, "a la derecha y arriba");
        let m = pinta(&pantalla, 0, 0.);
        assert!([(2, 2), (1277, 717), (2, 717)].iter().all(|(x, y)| roja(&m, *x, *y)), "la plantilla cubre todo");
        assert!(m.pixels().iter().any(|c| c.green() > 200), "y el texto va encima");
        [placa, pantalla].iter().for_each(|r| std::fs::remove_file(r).unwrap());
    }

    #[test]
    fn un_pasaje_largo_se_reparte_en_paginas_sin_perder_palabras() {
        let mut p = Pincel::nuevo();
        let e = VERSICULOS[0].estilo(&Value::Null);
        let t = LARGO.repeat(12);
        let v = p.paginas("franja", &t, "Juan 3:16-30", &e);
        assert!(v.len() > 1);
        assert_eq!(v[0].1, format!("Juan 3:16-30 (1/{})", v.len()));
        let junto = v.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(" ");
        assert_eq!(junto, t.trim());
        assert!(v.iter().all(|(c, r)| p.versiculo("franja", c, r, &e, (1280, 720)).is_some()));
    }

    #[test]
    fn el_estilo_guardado_cambia_solo_lo_suyo() {
        let e = VERSICULOS[1].estilo(&json!({"size": 40, "accent": "#ff0000"}));
        assert_eq!((e.tam, e.acento.as_str(), e.letra.as_str()), (40, "#ff0000", "Georgia"));
        assert_eq!(VERSICULOS[1].estilo(&e.a_json()), e);
    }
}
