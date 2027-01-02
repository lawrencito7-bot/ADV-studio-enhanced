//! La consola X Air (XR12, XR16, XR18): mezclas, buses y el ecualizador de cada canal.

use super::hojas::{fila, opcion};
use super::*;
use crate::xair::{
    BANDAS, BUSES, Banda, CANALES, Conexion, Consola, PRINCIPAL, Valor, banda, bus, canal, corte_a_x, envio, hz_a_x, preguntas_eq, solo,
    x_a_corte, x_a_hz,
};
use gpui::PathBuilder;
use std::sync::atomic::Ordering;

/// Lo que se está viendo de la consola.
#[derive(Default)]
pub(super) struct Mesa {
    /// 0 = mezcla principal, 1 a 6 = buses.
    bus: usize,
    /// Canal con el ecualizador abierto.
    eq: Option<usize>,
    /// Banda agarrada en la gráfica: 0 es el corte de graves.
    agarrada: Option<usize>,
    hallazgos: Vec<(String, String)>,
    buscando: bool,
    visto: u64,
}

impl Mesa {
    /// `true` si la consola avisó de algo desde la última vez.
    pub fn cambio(&mut self, c: Option<&Consola>) -> bool {
        let n = c.map_or(0, |c| c.cambios.load(Ordering::Relaxed));
        std::mem::replace(&mut self.visto, n) != n
    }
}

const DB: f32 = 18.;
pub(super) const TIPOS: [(i32, &str); 6] =
    [(0, "Corte bajo"), (1, "Repisa baja"), (2, "Campana"), (3, "Campana suave"), (4, "Repisa alta"), (5, "Corte alto")];

/// Nivel del fader de la consola en dB, como lo escribe ella.
fn db(f: f32) -> String {
    if f <= 0. {
        return "-inf".into();
    }
    format!(
        "{:+.1}",
        match f {
            f if f < 0.0625 => f * 480. - 90.,
            f if f < 0.25 => f * 160. - 70.,
            f if f < 0.5 => f * 80. - 50.,
            f => f * 40. - 30.,
        }
    )
}

fn hercios(f: f32) -> String {
    if f >= 1000. { format!("{:.1} kHz", f / 1000.) } else { format!("{f:.0} Hz") }
}

impl Ventana {
    fn conectar_consola(&mut self, cx: &mut Cx) {
        let ip = self.texto(&self.campos.ip, cx);
        self.mesa.eq = None;
        self.hacer(cx, |e| e.conectar_consola(&ip));
    }

    fn buscar_consolas(&mut self, cx: &mut Cx) {
        self.mesa.buscando = true;
        let tarea = cx.background_executor().spawn(async { crate::xair::buscar() });
        cx.spawn(async move |this, cx| {
            let v = tarea.await;
            let _ = this.update(cx, |w, cx| {
                (w.mesa.buscando, w.mesa.hallazgos) = (false, v);
                if w.mesa.hallazgos.is_empty() {
                    w.e.avisar(t("No se encontró ninguna consola en esta red"), true);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn hoja_consola(&self, cx: &mut Cx) -> Div {
        let estado = self.e.consola.as_ref().map(Consola::conexion);
        let (texto, mal) = match &estado {
            None => (String::new(), false),
            Some(Conexion::Conectando) => (t("Conectando").into(), false),
            Some(Conexion::Lista(n)) => (tf!("Conectada: {}", n), false),
            Some(Conexion::Fallo(e)) => (e.clone(), true),
        };
        let arriba = fila()
            .child(div().w(px(170.)).child(self.campos.ip.clone()))
            .child(boton("conectar", Tono::Claro).child(t("Conectar")).on_click(cx.listener(|v, _, _, cx| v.conectar_consola(cx))))
            .child(
                boton("buscar-consola", Tono::Vidrio)
                    .child(if self.mesa.buscando { t("Buscando") } else { t("Buscar en la red") })
                    .on_click(cx.listener(|v, _, _, cx| v.buscar_consolas(cx))),
            )
            .children(self.mesa.hallazgos.iter().enumerate().map(|(i, (ip, n))| {
                let ip = ip.clone();
                boton(("hallazgo", i), Tono::Vidrio).child(format!("{n}  {ip}")).on_click(cx.listener(move |v, _, _, cx| {
                    v.campos.ip.update(cx, |c, cx| c.poner(&ip, cx));
                    v.conectar_consola(cx);
                }))
            }))
            .child(div().text_color(if mal { rojo() } else { gris() }).child(texto));
        let d = div().h_full().flex().flex_col().gap_3().child(arriba);
        match (&self.e.consola, estado) {
            (Some(c), Some(Conexion::Lista(_))) => match self.mesa.eq {
                Some(n) => d.child(self.ecualizador(c, n, cx)),
                None => d.child(self.faders(c, cx)),
            },
            _ => d.child(
                div()
                    .text_color(gris())
                    .max_w(px(560.))
                    .child(t("Maneja tu Behringer X Air desde aquí. La consola y esta computadora tienen que estar en la misma red.")),
            ),
        }
    }

    /// Un fader de la consola con su Mute.
    fn tira(&self, c: &Consola, id: usize, nombre: String, dir: String, mute: String, cx: &mut Cx) -> Div {
        // Los canales llevan ecualizador; las salidas, no.
        let abrir = (1..=CANALES).contains(&id).then_some(id);
        let x = c.numero(&dir);
        let (v, d2) = (x.unwrap_or(0.), dir.clone());
        let apagado = c.numero(&mute).is_some_and(|v| v < 0.5);
        let p = Pista::Libre(0x4000 + id as u64);
        let mover: AlArrastrar = Rc::new(move |w, _, cx| {
            let (Some(b), Some(c)) = (w.pistas.borrow().get(&p).copied(), &w.e.consola) else { return };
            let sube = ((b.bottom() - w.punto.y) / b.size.height).clamp(0., 1.);
            c.poner(&d2, Valor::Decimal(sube));
            cx.notify();
        });
        vidrio(14.)
            .w(px(68.))
            .h_full()
            .flex()
            .flex_none()
            .flex_col()
            .items_center()
            .gap_1()
            .p(px(5.))
            .when(x.is_none(), |d| d.opacity(0.4))
            .child(
                div()
                    .w_full()
                    .h(px(36.))
                    .overflow_hidden()
                    .text_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(nombre),
            )
            .child(
                div()
                    .id(("tira-fader", id))
                    .flex_1()
                    .min_h_0()
                    .my(px(8.))
                    .w(px(40.))
                    .relative()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |v, e, _, cx| {
                            v.al_arrastrar = Some(mover.clone());
                            v.agarrar(p, e, cx);
                        }),
                    )
                    .child(self.marcar_pista(p).absolute().size_full())
                    .child(div().absolute().left(px(18.)).w(px(4.)).h_full().rounded(px(2.)).bg(blanco(0.25)))
                    .child(div().absolute().left(px(10.)).top(gpui::relative(0.25)).w(px(20.)).h(px(1.)).bg(blanco(0.5))) // 0 dB
                    .child(
                        div()
                            .absolute()
                            .left(px(8.))
                            .top(gpui::relative(1. - v))
                            .mt(px(-9.))
                            .w(px(24.))
                            .h(px(18.))
                            .rounded(px(6.))
                            .bg(blanco(1.)),
                    ),
            )
            .child(rotulo(db(v)))
            .children(abrir.map(|n| {
                boton(("tira-eq", id), Tono::Vidrio).w_full().h(px(28.)).px_0().text_size(px(11.)).child("EQ").on_click(cx.listener(
                    move |v, _, _, cx| {
                        v.mesa.eq = Some(n);
                        if let Some(c) = &v.e.consola {
                            c.preguntar(&preguntas_eq(n));
                        }
                        cx.notify();
                    },
                ))
            }))
            .child(
                boton(("tira-mute", id), if apagado { Tono::Rojo } else { Tono::Vidrio })
                    .w_full()
                    .h(px(28.))
                    .px_0()
                    .text_size(px(11.))
                    .child("Mute")
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if let Some(c) = &v.e.consola {
                            c.poner(&mute, Valor::Entero(i32::from(apagado)));
                        }
                        cx.notify();
                    })),
            )
    }

    fn faders(&self, c: &Consola, cx: &mut Cx) -> Div {
        let b = self.mesa.bus;
        let nombre_bus = |n: usize| c.nombre(&bus(n, "config/name")).unwrap_or_else(|| tf!("Bus {}", n));
        let pestanas = fila().gap_1().children((0..=BUSES).map(|n| {
            opcion(("bus", n), if n == 0 { t("Principal").to_string() } else { nombre_bus(n) }, n == b).h(px(28.)).on_click(cx.listener(
                move |v, _, _, cx| {
                    v.mesa.bus = n;
                    cx.notify();
                },
            ))
        }));
        let canales: Vec<_> = (1..=CANALES)
            .map(|n| {
                let nombre = c.nombre(&canal(n, "config/name")).map_or(format!("{n}"), |x| format!("{n} {x}"));
                // En un bus se mueve cuánto manda cada canal; el Mute siempre es el del canal.
                let dir = if b == 0 { canal(n, "mix/fader") } else { envio(n, b) };
                self.tira(c, n, nombre, dir, canal(n, "mix/on"), cx)
            })
            .collect();
        let salida = if b == 0 {
            self.tira(c, 90, t("Principal").into(), format!("{PRINCIPAL}/fader"), format!("{PRINCIPAL}/on"), cx)
        } else {
            self.tira(c, 90 + b, nombre_bus(b), bus(b, "mix/fader"), bus(b, "mix/on"), cx)
        };
        div().flex_1().min_h(px(260.)).flex().flex_col().gap_2().child(pestanas).child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap_2()
                .child(div().id("tiras").flex_1().min_w_0().h_full().overflow_x_scroll().flex().gap(px(5.)).children(canales))
                .child(salida),
        )
    }

    // -- ecualizador --------------------------------------------------------------------------------

    fn ecualizador(&self, c: &Consola, n: usize, cx: &mut Cx) -> Div {
        let si = |r: &str| c.numero(&canal(n, r)).is_some_and(|v| v > 0.5);
        let (encendido, graves, en_solo) = (si("eq/on"), si("preamp/hpon"), c.numero(&solo(n)).is_some_and(|v| v > 0.5));
        let (bandas, corte) = (c.bandas(n), x_a_corte(c.numero(&canal(n, "preamp/hpf")).unwrap_or(0.)));
        let interruptor = |id: &'static str, x: &'static str, dir: String, si: bool, cx: &mut Cx| {
            opcion(id, x, si).h(px(28.)).on_click(cx.listener(move |v, _, _, cx| {
                if let Some(c) = &v.e.consola {
                    c.poner(&dir, Valor::Entero(i32::from(!si)));
                }
                cx.notify();
            }))
        };
        let nombre = c.nombre(&canal(n, "config/name")).unwrap_or_default();
        let ir = |id: &'static str, ic: &'static str, nota: &'static str, m: usize, cx: &mut Cx| {
            redondo(id, ic, nota).size(px(28.)).on_click(cx.listener(move |v, _, _, cx| {
                v.mesa.eq = Some(m);
                if let Some(c) = &v.e.consola {
                    c.preguntar(&preguntas_eq(m));
                }
                cx.notify();
            }))
        };
        let arriba = fila()
            .child(boton("volver", Tono::Vidrio).h(px(28.)).child(t("Volver a los canales")).on_click(cx.listener(|v, _, _, cx| {
                v.mesa.eq = None;
                cx.notify();
            })))
            .child(ir("canal-menos", "izquierda", t("Canal anterior"), if n > 1 { n - 1 } else { CANALES }, cx))
            .child(titulo(tf!("Canal {}  {}", n, nombre)))
            .child(ir("canal-mas", "derecha", t("Canal siguiente"), if n < CANALES { n + 1 } else { 1 }, cx))
            .child(interruptor("eq-si", t("Ecualizador"), canal(n, "eq/on"), encendido, cx))
            .child(interruptor("hp-si", t("Corte de graves"), canal(n, "preamp/hpon"), graves, cx))
            .child(interruptor("eq-solo", "Solo", solo(n), en_solo, cx));
        let puntos: Vec<(f32, f32)> =
            graves.then(|| (hz_a_x(corte), 0.5)).into_iter().chain(bandas.iter().map(|(_, b)| (hz_a_x(b.hz), altura(b)))).collect();
        let (b2, encendido2) = (bandas.iter().map(|b| b.1).collect::<Vec<_>>(), encendido);
        let curva = canvas(
            |_, _, _| (),
            move |b, _, w, _| {
                let en = |x: f32, y: f32| point(b.left() + b.size.width * x, b.bottom() - b.size.height * y);
                for hz in [50., 100., 200., 500., 1000., 2000., 5000., 10_000.] {
                    w.paint_quad(fill(Bounds::new(en(hz_a_x(hz), 1.), size(px(1.), b.size.height)), blanco(0.07)));
                }
                for d in [-12., -6., 0., 6., 12.] {
                    let y = (d + DB) / (2. * DB);
                    w.paint_quad(fill(Bounds::new(en(0., y), size(b.size.width, px(1.))), blanco(if d == 0. { 0.25 } else { 0.07 })));
                }
                let mut p = PathBuilder::stroke(px(2.5));
                for i in 0..=160 {
                    let x = i as f32 / 160.;
                    let hz = x_a_hz(x);
                    let mut d: f32 = if encendido2 { b2.iter().map(|b| b.respuesta(hz)).sum() } else { 0. };
                    if graves {
                        // El corte de graves de la consola cae 18 dB por octava: como un filtro y medio de los normales.
                        d += 1.5 * Banda { tipo: 0, hz: corte, db: 0., q: 0.707 }.respuesta(hz);
                    }
                    let q = en(x, ((d + DB) / (2. * DB)).clamp(0., 1.));
                    if i == 0 { p.move_to(q) } else { p.line_to(q) }
                }
                if let Ok(p) = p.build() {
                    w.paint_path(p, blanco(0.95));
                }
                for (x, y) in &puntos {
                    let c = en(*x, *y);
                    w.paint_quad(fill(Bounds::new(c - point(px(8.), px(8.)), size(px(16.), px(16.))), blanco(1.)).corner_radii(px(8.)));
                }
            },
        );
        let grafica = div()
            .id("curva")
            .relative()
            .h(px(230.))
            .flex_none()
            .rounded(px(14.))
            .border_1()
            .border_color(blanco(0.14))
            .bg(rgb(0x000000))
            .overflow_hidden()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|v, e: &MouseDownEvent, _, cx| {
                    v.mesa.agarrada = None;
                    v.agarrar(Pista::Curva, e, cx);
                }),
            )
            .child(self.marcar_pista(Pista::Curva).absolute().size_full())
            .child(curva.size_full());
        let detalle = bandas.iter().map(|(i, b)| {
            let (i, b) = (*i, *b);
            vidrio(14.)
                .flex_1()
                .min_w(px(190.))
                .p_2()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(tf!(
                    "Banda {}  ·  {}  ·  {} dB",
                    i,
                    hercios(b.hz),
                    format!("{:+.1}", b.db)
                )))
                .child(fila().gap_1().children(TIPOS.map(|(k, x)| {
                    opcion(("tipo-banda", i * 10 + k as usize), t(x), b.tipo == k).h(px(24.)).px_2().text_size(px(11.)).on_click(
                        cx.listener(move |v, _, _, cx| {
                            if let Some(c) = &v.e.consola {
                                c.poner(&banda(n, i, "type"), Valor::Entero(k));
                            }
                            cx.notify();
                        }),
                    )
                })))
                .child(div().flex().items_center().gap_2().child(rotulo(t("Ancho"))).child(self.deslizador(
                    &format!("q-{i}"),
                    1. - c.numero(&banda(n, i, "q")).unwrap_or(0.5),
                    cx,
                    move |v, p, cx| {
                        if let Some(c) = &v.e.consola {
                            c.poner(&banda(n, i, "q"), Valor::Decimal(p_inverso(p)));
                        }
                        cx.notify();
                    },
                )))
        });
        let detalle: Vec<_> = detalle.collect();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(arriba)
            .child(grafica)
            .child(rotulo(t("Arrastra los puntos: a los lados cambia la frecuencia; arriba y abajo, cuánto sube o baja.")))
            .child(div().flex().flex_wrap().gap_2().children(detalle))
    }

    /// Mueve en la gráfica la banda más cercana al punto donde se agarró.
    pub(super) fn mover_curva(&mut self, x: f32, y: f32) {
        let (Some(c), Some(n)) = (&self.e.consola, self.mesa.eq) else { return };
        let graves = c.numero(&canal(n, "preamp/hpon")).is_some_and(|v| v > 0.5);
        let corte = x_a_corte(c.numero(&canal(n, "preamp/hpf")).unwrap_or(0.));
        let cual = self.mesa.agarrada.or_else(|| {
            let corte = graves.then_some((0, hz_a_x(corte), 0.5));
            let v = corte.into_iter().chain(c.bandas(n).into_iter().map(|(i, b)| (i, hz_a_x(b.hz), altura(&b))));
            v.min_by(|a, b| (a.1 - x).hypot((a.2 - y) * 0.4).total_cmp(&(b.1 - x).hypot((b.2 - y) * 0.4))).map(|v| v.0)
        });
        self.mesa.agarrada = cual;
        match cual {
            Some(0) => c.poner(&canal(n, "preamp/hpf"), Valor::Decimal(corte_a_x(x_a_hz(x)))),
            Some(b) if b <= BANDAS => {
                c.poner(&banda(n, b, "f"), Valor::Decimal(x));
                // Los cortes no suben ni bajan.
                if c.numero(&banda(n, b, "type")).is_some_and(|k| (1. ..=4.).contains(&k)) {
                    let d = (y * 2. * DB - DB).clamp(-15., 15.);
                    c.poner(&banda(n, b, "g"), Valor::Decimal((d + 15.) / 30.));
                }
            }
            _ => {}
        }
    }
}

fn p_inverso(p: f32) -> f32 {
    1. - p
}

/// Altura de un punto en la gráfica, de 0 a 1.
fn altura(b: &Banda) -> f32 {
    let d = if (1..=4).contains(&b.tipo) { b.db } else { 0. };
    ((d + DB) / (2. * DB)).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xair::x_a_db;

    #[test]
    fn los_niveles_se_escriben_como_en_la_consola() {
        assert_eq!((db(0.75), db(1.), db(0.), db(0.5)), ("+0.0".into(), "+10.0".into(), "-inf".into(), "-10.0".into()));
        assert_eq!((hercios(80.), hercios(2500.)), ("80 Hz".into(), "2.5 kHz".into()));
        assert!((x_a_db(0.5)).abs() < 1e-6);
    }
}
