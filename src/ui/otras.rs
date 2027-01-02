//! Las pantallas de Audio y de Biblia.

use super::*;
use crate::audio::{texto_db, vol_a_pos};
use crate::biblia::simple;
use crate::estudio::Entrada;

const MARCAS: [f32; 7] = [0., -5., -10., -20., -30., -40., -50.];

impl Ventana {
    // -- Audio ------------------------------------------------------------------------------

    pub(super) fn audio(&self, alto: f32, cx: &mut Cx) -> impl IntoElement {
        let canales: Vec<&Entrada> = self.e.entradas.iter().filter(|e| e.audio).collect();
        let todos_mudos = !canales.is_empty() && canales.iter().all(|e| e.mudo);
        let uids: Vec<u32> = canales.iter().map(|e| e.uid).collect();
        let pista = alto - 300.;
        let izquierda = match &self.hoja {
            Some(h) => self.hoja(h, cx),
            None => vidrio(22.)
                .flex_1()
                .min_w_0()
                .h_full()
                .p(px(14.))
                .flex()
                .flex_col()
                .gap_3()
                .child(titulo(t("Canales")))
                .child(
                    div()
                        .id("canales-grandes")
                        .flex_1()
                        .min_h_0()
                        .overflow_x_scroll()
                        .flex()
                        .gap(px(10.))
                        .children(canales.into_iter().map(|e| self.canal_grande(e, pista, cx)))
                        .child(
                            div()
                                .id("agregar-canal")
                                .w(px(150.))
                                .h_full()
                                .flex()
                                .flex_none()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .rounded(px(16.))
                                .border_1()
                                .border_dashed()
                                .border_color(blanco(0.18))
                                .text_color(gris())
                                .cursor_pointer()
                                .hover(|s| s.bg(blanco(0.07)).text_color(blanco(0.9)))
                                .child(icono("mas", gris()))
                                .child(t("Agregar audio"))
                                .on_click(cx.listener(|v, _, _, cx| v.abrir_agregar("mic", cx))),
                        ),
                )
                .into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .h(px(34.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .child(div().text_size(px(19.)).font_weight(FontWeight::BOLD).child(t("Audio")))
                    .child(div().flex_1().text_color(gris()).child(t("Canales y mezclas")))
                    .child(
                        boton("consola", Tono::Vidrio)
                            .child(icono("mezcla", blanco(0.95)))
                            .child(t("Consola X Air"))
                            .on_click(cx.listener(|v, _, _, cx| v.abrir_hoja(Hoja::Consola, cx))),
                    )
                    .child(
                        boton("silenciar-todo", if todos_mudos { Tono::Rojo } else { Tono::Vidrio })
                            .child(if todos_mudos { t("Activar todo") } else { t("Silenciar todo") })
                            .on_click(cx.listener(move |v, _, _, cx| {
                                let uids = uids.clone();
                                v.hacer(cx, |e| uids.into_iter().for_each(|u| e.canal(u, |c| c.mudo = !todos_mudos)))
                            })),
                    ),
            )
            .child(div().flex_1().min_h_0().flex().gap(px(14.)).child(izquierda).child(self.maestro(pista + 108., cx)))
    }

    /// Fader grande con su escala en dB y los medidores al lado.
    fn fader_grande(&self, p: Pista, vol: f32, niveles: &[f32], alto: f32, cx: &mut Cx) -> Div {
        const MANGO: f32 = 54.;
        let id = match p {
            Pista::Canal(u) => ElementId::from(("grande", u)),
            _ => "grande-maestro".into(),
        };
        div()
            .h(px(alto))
            .py(px(MANGO / 2.))
            .flex()
            .flex_none()
            .justify_between()
            .child(
                div()
                    .id(id)
                    .relative()
                    .w(px(100.))
                    .h_full()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, e, _, cx| v.agarrar(p, e, cx)))
                    .child(self.marcar_pista(p).absolute().size_full())
                    .children(MARCAS.map(|d| {
                        div()
                            .absolute()
                            .top(gpui::relative(1. - db_a_pos(d)))
                            .mt(px(-8.))
                            .h(px(16.))
                            .w(px(84.))
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_size(px(11.))
                            .text_color(gris())
                            .child(div().w(px(24.)).text_right().child(format!("{d:.0}")))
                            .child(div().flex_1().h(px(1.)).bg(blanco(0.25)))
                    }))
                    .child(
                        div()
                            .absolute()
                            .left(px(53.))
                            .top(px(-MANGO / 2. + 4.))
                            .bottom(px(-MANGO / 2. + 4.))
                            .w(px(6.))
                            .rounded(px(3.))
                            .bg(rgb(0x000000)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(41.))
                            .top(gpui::relative(1. - vol_a_pos(vol)))
                            .mt(px(-MANGO / 2.))
                            .w(px(30.))
                            .h(px(MANGO))
                            .rounded(px(9.))
                            .bg(linear_gradient(180., linear_color_stop(rgb(0xffffff), 0.), linear_color_stop(rgb(0xd9d9de), 1.)))
                            .flex()
                            .items_center()
                            .child(div().w_full().h(px(4.)).bg(rgb(0x000000))),
                    ),
            )
            .children(niveles.iter().map(|n| medidor(*n, true, 15.).w(px(10.)).h_full()))
    }

    fn canal_grande(&self, e: &Entrada, pista: f32, cx: &mut Cx) -> Div {
        let uid = e.uid;
        let fila = || div().flex().flex_none().gap(px(4.));
        let chico = |b: Stateful<Div>| b.flex_1().h(px(32.)).px_0().text_size(px(12.));
        vidrio(16.)
            .w(px(150.))
            .h_full()
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(5.))
            .p(px(7.))
            .child(
                div()
                    .h(px(42.))
                    .flex()
                    .items_start()
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .text_size(px(16.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .overflow_hidden()
                            .child(e.nombre.clone()),
                    )
                    .child(
                        div()
                            .id(("canal-mas", uid))
                            .tooltip(con_nota(t("Efectos")))
                            .flex_none()
                            .p(px(3.))
                            .rounded(px(8.))
                            .cursor_pointer()
                            .hover(|s| s.bg(blanco(0.2)))
                            .child(icono("ajustes", if e.filtros.iter().any(|f| f.encendido) { blanco(1.) } else { gris() }))
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.abrir_hoja(Hoja::Input(uid), cx);
                                v.ver_pestana(uid, Pestana::Audio, cx);
                            })),
                    ),
            )
            .child(self.fader_grande(Pista::Canal(uid), e.vol, &[e.nivel], pista, cx))
            .child(rotulo(texto_db(e.vol)).text_center())
            .child(div().flex_1())
            .child(
                fila().child(chico(self.mudo(e, cx))).child(chico(self.solo(e, cx))).child(
                    chico(boton(("mono", uid), if e.mono { Tono::Claro } else { Tono::Vidrio }))
                        .child("Mono")
                        .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.canal(uid, |c| c.mono = !c.mono)))),
                ),
            )
            .child(fila().children(["M", "A", "B"].into_iter().enumerate().map(|(b, t)| {
                let si = e.rutas >> b & 1 == 1;
                chico(boton((t, uid), if si { Tono::Claro } else { Tono::Vidrio }))
                    .child(t)
                    .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.canal(uid, |c| c.rutas ^= 1 << b))))
            })))
    }

    fn maestro(&self, pista: f32, cx: &mut Cx) -> impl IntoElement {
        let bus = |clave: &str| self.e.cfg.otro(clave).as_u64().unwrap_or(0) as usize;
        let elegir = |clave: &'static str, t: &'static str, cx: &mut Cx| {
            let actual = bus(clave);
            div().flex().flex_none().items_center().gap(px(4.)).child(div().flex_1().text_color(gris()).child(t)).children(
                ["M", "A", "B"].into_iter().enumerate().map(|(i, n)| {
                    boton((clave, i), if i == actual { Tono::Claro } else { Tono::Vidrio }).size(px(28.)).px_0().child(n).on_click(
                        cx.listener(move |v, _, _, cx| {
                            v.hacer(cx, |e| {
                                e.cfg.poner_otro(clave, i.into());
                                e.cambio();
                            })
                        }),
                    )
                }),
            )
        };
        vidrio(22.)
            .w(px(220.))
            .h_full()
            .flex()
            .flex_none()
            .flex_col()
            .gap_2()
            .p(px(14.))
            .child(titulo(t("Master y mezclas")))
            .child(self.fader_grande(Pista::Maestro, self.e.cfg.maestro, &self.e.mezclas, pista - 90., cx))
            .child(div().flex().justify_between().text_size(px(12.)).child(texto_db(self.e.cfg.maestro)).child(rotulo("M      A      B")))
            .child(div().flex_1())
            .child(elegir("rec_bus", t("Grabar"), cx))
            .child(elegir("stream_bus", t("Transmitir"), cx))
            .child(self.boton_escuchar(cx).h(px(32.)).text_size(px(13.)))
    }

    // -- Biblia -----------------------------------------------------------------------------------

    pub(super) fn campo_cita(&self, cx: &mut Cx) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .on_key_down(cx.listener(|v, k: &KeyDownEvent, _, cx| {
                if k.keystroke.key == "enter" {
                    cx.stop_propagation();
                    v.citar(cx);
                }
            }))
            .child(div().flex_1().min_w_0().child(self.campos.cita.clone()))
            .child(boton("buscar-cita", Tono::Vidrio).child(t("Buscar")).on_click(cx.listener(|v, _, _, cx| v.citar(cx))))
    }

    pub(super) fn mandos_biblia(&self, d: Div, cx: &mut Cx) -> Div {
        let visible = self.e.letrero_visible(Letrero::Biblia);
        let actual = self.e.estilo(Letrero::Biblia).0.clave;
        let pagina = self.e.pagina().map_or(String::new(), |(i, n)| format!("  ({i}/{n})"));
        d.child(
            div()
                .flex()
                .flex_none()
                .gap(px(6.))
                .children(Estudio::lista_disenos(Letrero::Biblia).iter().map(|x| {
                    boton(x.clave, if actual == x.clave { Tono::Claro } else { Tono::Vidrio })
                        .flex_1()
                        .min_w_0()
                        .px_1()
                        .text_size(px(12.))
                        .child(div().truncate().child(t(x.nombre)))
                        .on_click(cx.listener(|v, _, _, cx| v.hacer(cx, |e| e.elegir_diseno(Letrero::Biblia, x.clave))))
                }))
                .child(
                    redondo("estilo-biblia", "ajustes", t("Cambiar el diseño"))
                        .size(px(32.))
                        .on_click(cx.listener(|v, _, _, cx| v.abrir_hoja(Hoja::Estilo(Letrero::Biblia), cx))),
                ),
        )
        .child(
            boton("mostrar-biblia", if visible { Tono::Rojo } else { Tono::Claro })
                .child(if visible { format!("{}{pagina}", t("Ocultar versículo")) } else { t("Mostrar en vivo").into() })
                .on_click(cx.listener(|v, _, _, cx| v.biblia_o_nada(cx))),
        )
        .child(div().flex().flex_none().gap_2().children([(false, t("Anterior")), (true, t("Siguiente"))].map(|(a, t)| {
            boton(t, Tono::Vidrio).flex_1().child(t).on_click(cx.listener(move |v, _, _, cx| {
                v.hacer(cx, |e| e.paso_biblia(a));
                v.abrir_pasaje();
            }))
        })))
    }

    pub(super) fn biblia(&self, cx: &mut Cx) -> impl IntoElement {
        let b = self.e.biblia.as_ref();
        let filtro = simple(&self.texto(&self.campos.libro, cx));
        let capitulos = b.and_then(|b| b.libros.get(self.libro)).map(|l| &l.1);
        let caja = || div().rounded(px(14.)).border_1().border_color(blanco(0.1)).bg(blanco(0.05)).p(px(6.));
        let libros = b.into_iter().flat_map(|b| b.libros.iter().enumerate()).filter(|(_, l)| simple(&l.0).contains(&filtro));
        let izquierda = vidrio(22.)
            .w(px(250.))
            .h_full()
            .flex()
            .flex_none()
            .flex_col()
            .gap_2()
            .p(px(14.))
            .child(rotulo(t("LIBROS")))
            .child(self.campos.libro.clone())
            .child(caja().id("libros").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.rollos.0).children(libros.map(
                |(i, l)| {
                    div()
                        .id(("libro", i))
                        .px_2()
                        .py(px(5.))
                        .rounded(px(9.))
                        .cursor_pointer()
                        .font_weight(FontWeight::SEMIBOLD)
                        .when(i == self.libro, |d| d.bg(blanco(0.2)))
                        .hover(|s| s.bg(blanco(0.13)))
                        .child(l.0.clone())
                        .on_click(cx.listener(move |v, _, _, cx| {
                            (v.libro, v.capitulo) = (i, 1);
                            v.rollos.1.set_offset(point(px(0.), px(0.)));
                            cx.notify();
                        }))
                },
            )))
            .child(rotulo(t("CAPÍTULOS")))
            .child(
                caja().id("capitulos").h(px(190.)).flex_none().overflow_y_scroll().flex().flex_wrap().content_start().gap(px(3.)).children(
                    capitulos.into_iter().flat_map(|c| c.keys().copied()).map(|c| {
                        let d = div().id(("capitulo", c)).w(px(36.)).h(px(28.)).flex().items_center().justify_center().rounded(px(9.));
                        d.cursor_pointer()
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(c == self.capitulo, |d| d.bg(blanco(0.9)).text_color(negro()))
                            .hover(|s| s.bg(blanco(0.3)))
                            .child(c.to_string())
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.capitulo = c;
                                v.rollos.1.set_offset(point(px(0.), px(0.)));
                                cx.notify();
                            }))
                    }),
                ),
            )
            .child(boton("cargar-biblia", Tono::Vidrio).child(t("Cargar Biblia")).on_click(cx.listener(|v, _, _, cx| {
                v.elegir_archivo(false, cx, |v, r, cx| {
                    (v.libro, v.capitulo) = (0, 1);
                    v.hacer(cx, |e| e.cargar_biblia(&r));
                })
            })));
        let (libro, cita) = (self.libro, self.campo_cita(cx).into_any_element());
        let versos = capitulos.and_then(|c| c.get(&self.capitulo)).into_iter().flatten().map(|(n, t)| {
            let (c, n) = (self.capitulo, *n);
            let si = self.e.pasaje.as_ref().is_some_and(|p| {
                p.capitulo == c
                    && (p.desde..=p.hasta).contains(&n)
                    && b.is_some_and(|b| b.libros.get(libro).is_some_and(|l| l.0 == p.libro))
            });
            div()
                .id(("verso", n))
                .flex()
                .gap_3()
                .px_2()
                .py(px(7.))
                .rounded(px(10.))
                .cursor_pointer()
                .text_size(px(14.))
                .when(si, |d| d.bg(blanco(0.2)))
                .hover(|s| s.bg(blanco(0.12)))
                .child(div().w(px(22.)).flex_none().text_color(gris()).font_weight(FontWeight::BOLD).child(n.to_string()))
                .child(div().flex_1().min_w_0().child(t.clone()))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |v, e: &MouseDownEvent, _, cx| {
                        let desde = match &v.e.pasaje {
                            Some(p) if e.modifiers.shift && p.capitulo == c => p.desde.min(n),
                            _ => n,
                        };
                        let doble = e.click_count == 2;
                        v.hacer(cx, |e| {
                            let p = e.biblia.as_ref().and_then(|b| b.pasaje(libro, c, desde, n.max(desde)));
                            e.elegir_pasaje(p);
                            if doble {
                                e.mostrar_biblia();
                            }
                        });
                    }),
                )
        });
        let centro = vidrio(22.)
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .gap_2()
            .p(px(14.))
            .child(rotulo(t("VERSÍCULOS")))
            .child(cita)
            .child(
                caja()
                    .id(("versos", self.capitulo as usize * 100 + libro))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.rollos.1)
                    .when(b.is_none(), |d| {
                        d.p_3()
                            .text_color(gris())
                            .child(t("Carga tu Biblia con el botón de la izquierda: un archivo JSON, TXT o el ZIP de BibleAquifer."))
                    })
                    .children(versos),
            )
            .child(rotulo(t("Clic: elegir. Mayús + clic: varios seguidos. Doble clic: mostrar en vivo.")))
            .child(rotulo(t("YA MOSTRADOS")))
            .child(caja().id("mostrados").h(px(52.)).flex_none().overflow_x_scroll().flex().gap_1().children(
                self.e.mostrados.iter().enumerate().map(|(i, p)| {
                    let p2 = p.clone();
                    boton(("mostrado", i), Tono::Vidrio).child(p.cita()).on_click(cx.listener(move |v, _, _, cx| {
                        let p = p2.clone();
                        v.hacer(cx, |e| {
                            e.elegir_pasaje(Some(p));
                            e.mostrar_biblia();
                        });
                        v.abrir_pasaje();
                    }))
                }),
            ));
        let (w, h) = self.e.lienzo();
        let derecha = vidrio(22.)
            .w(px(414.))
            .h_full()
            .flex()
            .flex_none()
            .flex_col()
            .gap_2()
            .p(px(14.))
            .child(rotulo(t("EN VIVO")).text_color(rojo()))
            .child(div().w_full().h(px(384. * h / w)).flex_none().bg(rgb(0x000000)).child(self.video(Clave::Programa).size_full()))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::BOLD)
                    .child(self.e.pasaje.as_ref().map_or(t("Elige un versículo").into(), |p| p.cita())),
            )
            .children(self.e.pasaje.as_ref().map(|p| div().id("texto-pasaje").max_h(px(150.)).overflow_y_scroll().child(p.texto.clone())))
            .children(self.sugeridos(cx).into_iter().take(2));
        let centro = match &self.hoja {
            Some(h) => div().flex_1().min_w_0().h_full().flex().flex_col().child(self.hoja(h, cx)).into_any_element(),
            None => centro.into_any_element(),
        };
        div().size_full().flex().gap(px(14.)).child(izquierda).child(centro).child(self.mandos_biblia(derecha, cx))
    }
}
