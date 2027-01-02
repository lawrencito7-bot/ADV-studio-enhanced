//! Los paneles de la derecha que acompañan al culto: voz, videos y subtítulos, y momentos.

use super::hojas::{fila, opcion};
use super::*;
use crate::momentos::{Clase, corto};
use gpui::ClipboardItem;
use std::sync::atomic::Ordering;

fn nota(x: &'static str) -> Div {
    div().flex_none().text_color(gris()).text_size(px(12.)).child(x)
}

fn corrido(d: Duration) -> String {
    let s = d.as_secs();
    format!("{:02}:{:02}", s / 60, s % 60)
}

impl Ventana {
    // -- voz ---------------------------------------------------------------------------------

    /// Versículos que se oyeron en la predicación.
    pub(super) fn sugeridos(&self, cx: &mut Cx) -> Vec<Div> {
        let uno = |(i, c): (usize, &crate::citas::Cita)| {
            vidrio(16.)
                .p(px(10.))
                .flex()
                .flex_none()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .child(div().font_weight(FontWeight::BOLD).child(c.pasaje.cita()))
                        .child(div().text_color(gris()).text_size(px(12.)).child(format!("{:.0} %", c.confianza * 100.))),
                )
                .child(div().max_h(px(54.)).overflow_hidden().text_size(px(12.)).child(c.pasaje.texto.clone()))
                .child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .child(boton(("sug-si", i), Tono::Claro).flex_1().h(px(28.)).child(t("Mostrar")).on_click(cx.listener(
                            move |v, _, _, cx| {
                                v.hacer(cx, |e| _ = e.sugerencia(i, true));
                                v.abrir_pasaje();
                            },
                        )))
                        .child(
                            boton(("sug-no", i), Tono::Vidrio)
                                .flex_1()
                                .h(px(28.))
                                .child(t("Descartar"))
                                .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| _ = e.sugerencia(i, false)))),
                        ),
                )
        };
        self.e.voz.sugerencias.citas.iter().enumerate().map(uno).collect()
    }

    fn bajar_voz(&self, cx: &mut Cx) -> Div {
        let d = div().flex().flex_none().flex_col().gap_2();
        match &self.e.bajando {
            Some(b) => {
                let parte = b.datos.avance.load(Ordering::Relaxed) as f32 / 1000.;
                d.child(tf!("Descargando {} %", format!("{:.0}", parte * 100.)))
                    .child(div().h(px(6.)).rounded(px(3.)).bg(blanco(0.15)).child(div().h_full().w(gpui::relative(parte)).rounded(px(3.)).bg(blanco(0.9))))
                    .child(boton("parar-descarga", Tono::Vidrio).child(t("Cancelar")).on_click(cx.listener(|v, _, _, _| {
                        if let Some(b) = &v.e.bajando {
                            b.datos.cancelar.store(true, Ordering::Relaxed);
                        }
                    })))
            }
            None => d
                .child(div().text_color(gris()).child(t("Escucha la predicación y te sugiere los versículos que se mencionan. Funciona sin internet: nada de lo que se dice sale de esta computadora.")))
                .child(boton("bajar-voz", Tono::Claro).child(t("Descargar (39 MB)")).on_click(cx.listener(|v, _, _, cx| {
                    v.e.bajar_modelo();
                    cx.notify();
                }))),
        }
    }

    pub(super) fn voz(&self, d: Div, cx: &mut Cx) -> Div {
        let v = &self.e.voz;
        if !crate::voz::modelo_listo(&self.e.modelo_voz()) && self.e.motor.is_some() || self.e.bajando.is_some() {
            return d.child(self.bajar_voz(cx));
        }
        let oye = v.escucha.is_some();
        let canal = self.e.voz_canal().and_then(|u| self.e.entrada(u)).map(|e| e.nombre.clone());
        let citas = self.sugeridos(cx);
        d.child(
            div()
                .flex()
                .flex_none()
                .gap(px(6.))
                .child(
                    boton("oir", if oye { Tono::Rojo } else { Tono::Claro })
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(if oye && v.cargando {
                            t("Preparando").into()
                        } else if oye {
                            t("Dejar de escuchar").into()
                        } else {
                            tf!("Escuchar {}", canal.unwrap_or_default())
                        }))
                        .on_click(
                            cx.listener(|v, _, _, cx| v.hacer(cx, |e| if e.voz.escucha.is_some() { e.callar_voz() } else { e.oir() })),
                        ),
                )
                .child(
                    redondo("ajustes-voz", "ajustes", t("Ajustes de voz"))
                        .size(px(32.))
                        .on_click(cx.listener(|v, _, _, cx| v.abrir_ajustes(ajustes::VOZ, cx))),
                ),
        )
        .when(oye, |d| {
            let n = (v.nivel.max(1e-4).log10() * 20. / 60. + 1.).clamp(0., 1.);
            d.child(
                div()
                    .h(px(4.))
                    .flex_none()
                    .rounded(px(2.))
                    .bg(blanco(0.15))
                    .child(div().h_full().w(gpui::relative(n)).rounded(px(2.)).bg(rgb(0x32d074))),
            )
        })
        .when(self.e.biblia.is_none(), |d| d.child(nota(t("Carga tu Biblia para que pueda sugerir versículos."))))
        .children(citas)
        .child(
            div()
                .id("dicho")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(5.))
                .when(!v.ahora.is_empty(), |d| d.child(div().text_color(gris()).child(v.ahora.clone())))
                .children(
                    v.frases
                        .iter()
                        .rev()
                        .take(40)
                        .map(|f| div().child(div().text_size(px(11.)).text_color(gris()).child(f.hora.clone())).child(f.texto.clone())),
                ),
        )
        .when(!v.frases.is_empty(), |d| {
            let copiar = boton("copiar-voz", Tono::Vidrio).h(px(28.)).child(t("Copiar")).on_click(cx.listener(|v, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(v.e.voz.texto()));
                v.e.avisar(t("Transcripción copiada"), false);
                cx.notify();
            }));
            d.child(div().flex().flex_none().gap(px(6.)).child(copiar).children(
                [("transcripcion.txt", "Guardar texto"), ("transcripcion.srt", "Guardar .srt")].map(|(n, x)| {
                    boton(n, Tono::Vidrio).flex_1().h(px(28.)).child(t(x)).on_click(
                        cx.listener(move |v, _, _, cx| v.guardar_como(n, cx, |v, r, cx| v.hacer(cx, |e| e.guardar_transcripcion(&r)))),
                    )
                }),
            ))
        })
    }

    // -- videos y subtítulos -------------------------------------------------------------------------

    pub(super) fn medios(&self, d: Div, cx: &mut Cx) -> Div {
        let (l, s) = (&self.e.lista, &self.e.subtitulos);
        let filas = l.archivos.iter().enumerate().map(|(i, r)| {
            let n = std::path::Path::new(r).file_stem().map_or(r.clone(), |n| n.to_string_lossy().into_owned());
            let chico = |id: (&'static str, usize), ic| {
                div().id(id).p(px(3.)).rounded(px(7.)).hover(|s| s.bg(blanco(0.2))).child(icono(ic, gris()).size(px(13.)))
            };
            div()
                .id(("video-lista", i))
                .flex()
                .flex_none()
                .items_center()
                .gap_1()
                .px_2()
                .py_1()
                .rounded(px(10.))
                .cursor_pointer()
                .when(l.actual == Some(i), |d| d.bg(blanco(0.2)))
                .hover(|s| s.bg(blanco(0.13)))
                .child(div().w(px(18.)).flex_none().text_color(gris()).child((i + 1).to_string()))
                .child(div().flex_1().min_w_0().truncate().child(n))
                .child(chico(("lista-sube", i), "arriba").on_click(cx.listener(move |v, _, _, cx| {
                    cx.stop_propagation();
                    v.e.lista.subir(i);
                    v.hacer(cx, Estudio::lista_cambio);
                })))
                .child(chico(("lista-fuera", i), "cerrar").on_click(cx.listener(move |v, _, _, cx| {
                    cx.stop_propagation();
                    v.e.lista.quitar(i);
                    v.hacer(cx, Estudio::lista_cambio);
                })))
                .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.lista_ir(i))))
        });
        let filas: Vec<_> = filas.collect();
        d.child(div().flex().flex_none().items_center().justify_between().child(titulo(t("Lista de videos"))).child(
            boton("agregar-videos", Tono::Vidrio).h(px(28.)).child(icono("mas", blanco(0.95))).child(t("Agregar")).on_click(cx.listener(
                |v, _, _, cx| {
                    v.elegir(false, true, cx, |v, rutas, cx| {
                        v.e.lista.archivos.extend(rutas.iter().map(|r| r.to_string_lossy().into_owned()));
                        v.hacer(cx, Estudio::lista_cambio);
                    })
                },
            )),
        ))
        .child(
            div()
                .id("lista-videos")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .when(filas.is_empty(), |d| d.child(nota(t("Se reproducen uno tras otro. Sirve para anuncios o música de espera."))))
                .children(filas),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .gap(px(6.))
                .child(
                    boton("lista-sigue", Tono::Claro)
                        .flex_1()
                        .h(px(30.))
                        .child(if l.actual.is_some() { t("Siguiente") } else { t("Reproducir") })
                        .on_click(cx.listener(|v, _, _, cx| v.hacer(cx, Estudio::lista_siguiente))),
                )
                .child(opcion("repetir", t("Repetir"), l.repetir).h(px(30.)).on_click(cx.listener(|v, _, _, cx| {
                    v.e.lista.repetir = !v.e.lista.repetir;
                    v.hacer(cx, Estudio::lista_cambio);
                }))),
        )
        .child(div().h(px(1.)).flex_none().bg(blanco(0.12)))
        .child(
            div().flex().flex_none().items_center().justify_between().gap_2().child(titulo(t("Subtítulos"))).child(
                boton("cargar-srt", Tono::Vidrio)
                    .h(px(28.))
                    .min_w_0()
                    .child(div().truncate().child(if s.archivo.is_empty() { t("Cargar .srt").to_string() } else { s.archivo.clone() }))
                    .on_click(cx.listener(|v, _, _, cx| v.elegir_archivo(false, cx, |v, r, cx| v.hacer(cx, |e| e.cargar_subtitulos(&r))))),
            ),
        )
        .when(!s.renglones.is_empty(), |d| {
            let mover = |id: &'static str, x: f64, cx: &mut Cx| {
                boton(id, Tono::Vidrio).h(px(30.)).px_2().child(if x < 0. { "−0.5 s" } else { "+0.5 s" }).on_click(cx.listener(
                    move |v, _, _, cx| {
                        v.e.subtitulos.mover(x);
                        cx.notify();
                    },
                ))
            };
            d.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(5.))
                    .child(
                        redondo("srt-corre", if s.corre() { "pausa" } else { "play" }, t("Empezar o pausar"))
                            .size(px(30.))
                            .on_click(cx.listener(|v, _, _, cx| v.hacer(cx, Estudio::correr_subtitulos))),
                    )
                    .child(
                        redondo("srt-para", "reiniciar", t("Volver al principio"))
                            .size(px(30.))
                            .on_click(cx.listener(|v, _, _, cx| v.hacer(cx, Estudio::parar_subtitulos))),
                    )
                    .child(mover("srt-menos", -0.5, cx))
                    .child(mover("srt-mas", 0.5, cx))
                    .child(div().flex_1().text_right().text_color(gris()).child(corrido(s.reloj()))),
            )
        })
    }

    // -- momentos --------------------------------------------------------------------------------------

    pub(super) fn momentos(&self, d: Div, cx: &mut Cx) -> Div {
        let (m, listos, s) = (&self.e.momentos, self.e.clips_listos(), self.e.clip_segundos());
        let filas: Vec<_> = m
            .lista
            .iter()
            .rev()
            .map(|x| {
                let ic = match x.clase {
                    Clase::Escena => "cuadricula",
                    Clase::Versiculo => "libro",
                    Clase::Titulo => "texto",
                    Clase::Marca => "marca",
                    Clase::Clip => "clip",
                };
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py(px(5.))
                    .child(icono(ic, if x.clase == Clase::Marca { blanco(1.) } else { gris() }).size(px(14.)))
                    .child(div().flex_1().min_w_0().truncate().child(x.texto.clone()))
                    .child(div().flex_none().text_color(gris()).child(corto(x.cuando)))
            })
            .collect();
        let vacio = filas.is_empty();
        d.child(
            div()
                .flex()
                .flex_none()
                .gap(px(6.))
                .child(
                    boton("guardar-clip", if listos { Tono::Claro } else { Tono::Apagado })
                        .flex_1()
                        .child(icono("clip", if listos { negro() } else { blanco(0.35) }))
                        .child(tf!("Guardar los últimos {} s", s))
                        .on_click(cx.listener(|v, _, _, cx| v.hacer(cx, Estudio::guardar_clip))),
                )
                .child(redondo("ajustes-clip", "ajustes", t("Ajustes de clips")).size(px(32.)).on_click(cx.listener(|v, _, _, cx| v.abrir_ajustes(ajustes::GRABACION, cx)))),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .gap(px(6.))
                .on_key_down(cx.listener(|v, k: &KeyDownEvent, _, cx| {
                    if k.keystroke.key == "enter" {
                        cx.stop_propagation();
                        v.marcar(cx);
                    }
                }))
                .child(div().flex_1().min_w_0().child(self.campos.marca.clone()))
                .child(boton("marcar", Tono::Vidrio).child(t("Marcar")).on_click(cx.listener(|v, _, _, cx| v.marcar(cx)))),
        )
        .child(
            div()
                .id("momentos")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .when(vacio, |d| {
                    d.child(nota(t("Mientras grabas o transmites, aquí se anotan solos los cambios de escena, los versículos y los títulos. Al final tienes los capítulos listos para YouTube.")))
                })
                .children(filas),
        )
        .when(!vacio, |d| {
            d.child(fila().child(boton("copiar-capitulos", Tono::Vidrio).flex_1().h(px(30.)).child(t("Copiar capítulos para YouTube")).on_click(cx.listener(
                |v, _, _, cx| {
                    // Los de la transmisión si la hubo; si no, los de la grabación.
                    let c = v.e.momentos.capitulos(!v.e.momentos.transmitio());
                    cx.write_to_clipboard(ClipboardItem::new_string(c));
                    v.e.avisar(t("Capítulos copiados. Pégalos en la descripción del video"), false);
                    cx.notify();
                },
            ))))
        })
    }
}
