//! Las otras ventanas: el Multiview y la salida limpia para un proyector o una segunda pantalla.

use super::*;
use gpui::{AnyWindowHandle, CursorStyle, DisplayId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Que {
    Multiview,
    /// Solo lo que está al aire, sin bordes ni textos.
    Limpia,
}

/// Una ventana extra abierta y sus videos.
pub(super) struct Otra {
    pub videos: Rc<RefCell<Videos>>,
    pub padre: Option<isize>,
    que: Que,
    ventana: AnyWindowHandle,
}

pub(super) const CANTIDADES: [usize; 5] = [4, 6, 9, 12, 16];

impl Otra {
    pub fn claves(&self, e: &Estudio) -> Vec<Clave> {
        if self.que == Que::Limpia { vec![Clave::Programa] } else { cuadros(e, cantidad(e)) }
    }
}

pub(super) fn cantidad(e: &Estudio) -> usize {
    e.cfg.otro("mv_count").as_u64().map(|n| n as usize).filter(|n| CANTIDADES.contains(n)).unwrap_or(9)
}

/// Qué va en el Multiview: En vivo, Vista previa, las escenas y después los inputs de video que quepan.
fn cuadros(e: &Estudio, n: usize) -> Vec<Clave> {
    let escenas = e.escenas.iter().map(|s| Clave::Escena(s.uid));
    let inputs = e.entradas.iter().filter(|e| e.tipo.video).map(|e| Clave::Mini(e.uid));
    [Clave::Programa, Clave::Previa].into_iter().chain(escenas).chain(inputs).take(n).collect()
}

/// (columnas, filas)
fn forma(n: usize) -> (usize, usize) {
    match n {
        0..=4 => (2, 2),
        5..=6 => (3, 2),
        7..=9 => (3, 3),
        10..=12 => (4, 3),
        _ => (4, 4),
    }
}

struct Vista {
    dueno: Entity<Ventana>,
    videos: Rc<RefCell<Videos>>,
    que: Que,
    foco: FocusHandle,
}

impl Ventana {
    pub(super) fn abierta(&self, q: Que) -> bool {
        self.ventanas.iter().any(|o| o.que == q)
    }

    pub(super) fn abrir_multiview(&mut self, cx: &mut Cx) {
        if self.abierta(Que::Multiview) { self.cerrar_ventana(Que::Multiview, cx) } else { self.abrir_ventana(Que::Multiview, None, cx) }
    }

    pub(super) fn cerrar_ventana(&mut self, q: Que, cx: &mut Cx) {
        for o in self.ventanas.extract_if(.., |o| o.que == q) {
            *o.videos.borrow_mut() = Videos::default(); // las pantallas antes que su ventana
            cx.defer(move |cx| _ = o.ventana.update(cx, |_, w, _| w.remove_window()));
        }
        cx.notify();
    }

    /// `pantalla`: a pantalla completa en ese monitor. `None`: una ventana normal.
    pub(super) fn abrir_ventana(&mut self, que: Que, pantalla: Option<DisplayId>, cx: &mut Cx) {
        self.cerrar_ventana(que, cx);
        let marco = match pantalla.and_then(|id| cx.displays().into_iter().find(|d| d.id() == id)) {
            Some(d) => WindowBounds::Fullscreen(d.bounds()),
            None => WindowBounds::Windowed(Bounds::centered(None, size(px(1100.), px(660.)), cx)),
        };
        let opciones = WindowOptions {
            window_bounds: Some(marco),
            display_id: pantalla,
            focus: que == Que::Multiview,
            titlebar: Some(TitlebarOptions {
                title: Some(if que == Que::Multiview { "Multiview".into() } else { t("Salida limpia").into() }),
                ..Default::default()
            }),
            ..Default::default()
        };
        let (dueno, videos) = (cx.entity(), Rc::<RefCell<Videos>>::default());
        let (d2, v2) = (dueno.clone(), videos.clone());
        let tarea = cx.open_window(opciones, move |w, cx| {
            let (d3, p) = (d2.clone(), padre(w));
            w.on_window_should_close(cx, move |_, cx| {
                d3.update(cx, |v, cx| v.cerrar_ventana(que, cx)); // suelta los videos y la cierra
                false
            });
            let foco = cx.focus_handle();
            w.focus(&foco, cx);
            let v = cx.new(|cx| {
                cx.observe(&d2, |_, _, cx| cx.notify()).detach();
                Vista { dueno: d2.clone(), videos: v2.clone(), que, foco }
            });
            let ventana = w.window_handle();
            let d4 = d2.clone();
            cx.defer(move |cx| {
                d4.update(cx, |v, cx| {
                    v.ventanas.push(Otra { videos: v2, padre: p, que, ventana });
                    v.sincronizar();
                    cx.notify();
                })
            });
            v
        });
        cx.spawn(async move |this, cx| {
            if let Err(e) = tarea.await {
                let _ = this.update(cx, |v, cx| {
                    v.e.avisar(tf!("No se pudo abrir la ventana: {}", e), true);
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

impl Vista {
    fn cuadro(&self, c: Clave, e: &Estudio) -> Stateful<Div> {
        let vivo = e.en_vivo;
        let (nombre, color) = match c {
            Clave::Programa => (tf!("EN VIVO  ·  {}", e.escena(vivo).map_or("", |s| &s.nombre)), Some(rojo())),
            Clave::Previa => (tf!("VISTA PREVIA  ·  {}", e.escena(e.previa).map_or("", |s| &s.nombre)), Some(blanco(0.9))),
            Clave::Escena(u) => {
                let color = if vivo == Some(u) { Some(rojo()) } else { (e.previa == Some(u)).then(|| blanco(0.9)) };
                (e.escena(Some(u)).map_or(String::new(), |s| s.nombre.clone()), color)
            }
            Clave::Mini(u) => (e.entrada(u).map_or(String::new(), |e| e.nombre.clone()), e.esta_al_aire(u).then(rojo)),
        };
        let dueno = self.dueno.clone();
        let id = match c {
            Clave::Programa => 0,
            Clave::Previa => 1,
            Clave::Escena(u) => 2 + u * 2,
            Clave::Mini(u) => 3 + u * 2,
        };
        div()
            .id(("cuadro", id))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .p(px(4.))
            .rounded(px(12.))
            .border_2()
            .border_color(color.unwrap_or(blanco(0.14)))
            .bg(blanco(0.06))
            .child(
                div()
                    .h(px(22.))
                    .px_1()
                    .truncate()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color.unwrap_or(blanco(0.85)))
                    .child(nombre),
            )
            .child(div().flex_1().min_h_0().bg(rgb(0x000000)).child(hueco(&self.videos, None, c).size_full()))
            .on_click(move |ev, _, cx| {
                // Un clic la lleva a Vista previa; dos, al aire.
                let doble = ev.click_count() == 2;
                dueno.update(cx, |v, cx| {
                    if let Clave::Escena(u) = c {
                        v.hacer(cx, |e| e.ver(u));
                        if doble {
                            v.fundido(cx);
                        }
                    }
                });
            })
    }
}

impl Render for Vista {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (dueno, que) = (self.dueno.clone(), self.que);
        let base = div()
            .id("otra")
            .track_focus(&self.foco)
            .size_full()
            .bg(rgb(0x000000))
            .text_color(rgb(0xf4f4f5))
            .font_family(if cfg!(windows) { "Segoe UI Variable Text" } else { "Inter" })
            .on_key_down(move |k: &KeyDownEvent, w, cx| match k.keystroke.key.as_str() {
                "escape" => dueno.update(cx, |v, cx| v.cerrar_ventana(que, cx)),
                "f11" => w.toggle_fullscreen(),
                _ => {}
            });
        let _ = window;
        let cuerpo = if que == Que::Limpia {
            base.cursor(CursorStyle::Arrow).child(hueco(&self.videos, None, Clave::Programa).size_full())
        } else {
            let e = &self.dueno.read(cx).e;
            let n = cantidad(e);
            let (columnas, filas) = forma(n);
            let c = cuadros(e, n);
            base.p(px(8.)).flex().flex_col().gap(px(8.)).children((0..filas).map(|f| {
                div().flex_1().min_h_0().flex().gap(px(8.)).children((0..columnas).map(|i| match c.get(f * columnas + i) {
                    Some(c) => self.cuadro(*c, e),
                    None => div().id(("vacio", f * columnas + i)).flex_1().h_full().rounded(px(12.)).border_1().border_color(blanco(0.08)),
                }))
            }))
        };
        cuerpo.child(esconder_los_demas(&self.videos).absolute().size_0())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_multiview_pone_primero_lo_importante() {
        let mut e = Estudio::nuevo(None, Guardado::default(), false);
        e.agregar(tipo("camera").unwrap(), "", serde_json::json!({}));
        e.agregar(tipo("mic").unwrap(), "", serde_json::json!({}));
        let (s, c) = (e.escenas[0].uid, e.entradas[0].uid);
        assert_eq!(cuadros(&e, 9), [Clave::Programa, Clave::Previa, Clave::Escena(s), Clave::Mini(c)], "el micrófono no tiene video");
        assert_eq!(cuadros(&e, 2).len(), 2);
        assert!(CANTIDADES.iter().all(|n| forma(*n).0 * forma(*n).1 >= *n));
    }
}
