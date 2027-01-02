//! La pantalla de Producción: Vista previa, En vivo, transiciones, overlays, escenas, inputs, mezclador y títulos.

use super::*;
use crate::audio::{texto_db, vol_a_pos};
use crate::estudio::Entrada;
use crate::motor::{EFECTOS, OVERLAYS, nombre_efecto};

const DERECHA: f32 = 346.;
const MANDOS: f32 = 146.;
const ESCENAS: f32 = 232.;
const AIRE: f32 = 14.;

fn minutos(s: f64) -> String {
    reloj(Duration::from_secs_f64(s.max(0.)))
}

impl Ventana {
    pub(super) fn produccion(&self, ancho: f32, alto: f32, cx: &mut Cx) -> impl IntoElement {
        let izquierda = ancho - DERECHA - AIRE;
        let (w, h) = self.e.lienzo();
        let monitor = (izquierda - MANDOS - AIRE * 2.) / 2.;
        let alto_video = ((monitor - 12.) * h / w).min(alto * 0.5);
        let reproduce = self.e.reproductor().is_some();
        div()
            .size_full()
            .flex()
            .gap(px(AIRE))
            .child(
                div()
                    .w(px(izquierda))
                    .h_full()
                    .flex()
                    .flex_none()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_start()
                            .gap(px(AIRE))
                            .child(self.monitor(false, monitor, alto_video, cx))
                            .child(self.mandos(cx))
                            .child(self.monitor(true, monitor, alto_video, cx)),
                    )
                    .when(reproduce, |d| d.child(self.reproductor(monitor, cx)))
                    .child(match &self.hoja {
                        Some(h) => self.hoja(h, cx),
                        None => div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .gap(px(AIRE))
                            .child(self.escenas(cx))
                            .child(self.inputs(izquierda - ESCENAS - AIRE, cx))
                            .into_any_element(),
                    }),
            )
            .child(div().w(px(DERECHA)).h_full().flex().flex_none().flex_col().gap_3().child(self.mezclador(cx)).child(self.costado(cx)))
    }

    fn monitor(&self, programa: bool, ancho: f32, alto: f32, cx: &mut Cx) -> impl IntoElement {
        let s = self.e.escena(if programa { self.e.en_vivo } else { self.e.previa });
        let nombre = s.map_or(String::new(), |s| format!("  ·  {}", s.nombre));
        let color = if programa { rojo() } else { blanco(0.95) };
        vidrio(20.)
            .id(if programa { "programa" } else { "previa" })
            .w(px(ancho))
            .flex()
            .flex_none()
            .flex_col()
            .p(px(5.))
            .border_color(if programa { rojo() } else { blanco(0.45) })
            .child(
                div()
                    .h(px(28.))
                    .px_2()
                    .flex()
                    .items_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(color)
                    .child(if programa { t("EN VIVO") } else { t("VISTA PREVIA") })
                    .child(div().min_w_0().truncate().child(nombre)),
            )
            .child(
                div()
                    .id("video")
                    .h(px(alto))
                    .rounded(px(4.))
                    .bg(rgb(0x000000))
                    .relative()
                    .child(self.video(if programa { Clave::Programa } else { Clave::Previa }).size_full())
                    .when(!programa && self.e.motor.is_none(), |d| d.children(self.marco()))
                    .when(!programa, |d| {
                        d.cursor_move()
                            .on_mouse_down(MouseButton::Left, cx.listener(|v, e, _, cx| v.agarrar(Pista::Previa, e, cx)))
                            .on_scroll(cx.listener(|v, e: &gpui::ScrollEvent, _, cx| {
                                let y = f32::from(e.delta.pixel_delta(px(20.)).y);
                                if y != 0. {
                                    v.hacer(cx, |e| e.escalar(if y > 0. { 1.05 } else { 1. / 1.05 }));
                                }
                            }))
                    }),
            )
    }

    /// El recuadro del input elegido. Con motor lo dibuja OBS encima del video.
    fn marco(&self) -> Option<Div> {
        let ((w, h), (x, y, a, b)) = (self.e.lienzo(), self.e.marco()?);
        let caja = div()
            .absolute()
            .left(gpui::relative((x - a / 2.) / w))
            .top(gpui::relative((y - b / 2.) / h))
            .w(gpui::relative(a / w))
            .h(gpui::relative(b / h));
        let punta = || div().absolute().size(px(9.)).bg(blanco(1.));
        Some(
            caja.border_2()
                .border_color(blanco(1.))
                .child(punta().left(px(-5.)).top(px(-5.)))
                .child(punta().right(px(-5.)).top(px(-5.)))
                .child(punta().left(px(-5.)).bottom(px(-5.)))
                .child(punta().right(px(-5.)).bottom(px(-5.))),
        )
    }

    fn mandos(&self, cx: &mut Cx) -> impl IntoElement {
        let (c, ms) = (&self.e.cfg, self.e.cfg.transicion_ms);
        let al_aire = self.e.overlays.iter().filter(|o| o.activo).count();
        let siguiente = {
            let i = EFECTOS.iter().position(|e| e.0 == c.transicion).unwrap_or(1);
            EFECTOS[if i + 1 < EFECTOS.len() { i + 1 } else { 1 }].0
        };
        let tiempo = |id: &'static str, t: &'static str, d: i32, cx: &mut Cx| {
            let b = div().id(id).w(px(28.)).h_full().flex().items_center().justify_center().rounded(px(14.)).cursor_pointer();
            b.hover(|s| s.bg(blanco(0.16))).text_size(px(16.)).child(t).on_click(cx.listener(move |v, _, _, cx| {
                v.hacer(cx, |e| {
                    e.cfg.transicion_ms = e.cfg.transicion_ms.saturating_add_signed(d).clamp(100, 5000);
                    e.cambio();
                })
            }))
        };
        vidrio(20.)
            .flex_none()
            .w(px(MANDOS))
            .p(px(11.))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                boton("efecto", Tono::Claro)
                    .h(px(40.))
                    .rounded(px(20.))
                    .child(nombre_efecto(&c.transicion))
                    .on_click(cx.listener(|v, _, _, cx| v.fundido(cx))),
            )
            .child(boton("corte", Tono::Vidrio).child(t("Corte")).on_click(cx.listener(|v, _, _, cx| v.hacer(cx, |e| e.pasar("cut")))))
            .child(
                vidrio(16.)
                    .h(px(32.))
                    .px(px(3.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tiempo("menos", "−", -100, cx))
                    .child(format!("{ms} ms"))
                    .child(tiempo("mas-ms", "+", 100, cx)),
            )
            .child(boton("otro-efecto", Tono::Vidrio).h(px(28.)).child(t("Otro efecto")).on_click(cx.listener(move |v, _, _, cx| {
                v.hacer(cx, |e| {
                    e.cfg.transicion = siguiente.into();
                    e.cambio();
                })
            })))
            .child(rotulo(if al_aire > 0 { tf!("Overlays  ·  {} al aire", al_aire) } else { t("Overlays").into() }).pt_1())
            .child(div().flex().flex_wrap().gap(px(6.)).children((0..OVERLAYS).map(|n| {
                let o = &self.e.overlays[n];
                let tono = match (o.activo, o.contenido.is_some()) {
                    (true, _) => Tono::Rojo,
                    (_, true) => Tono::Vidrio,
                    _ => Tono::Apagado,
                };
                boton(("overlay", n), tono)
                    .size(px(26.))
                    .rounded(px(13.))
                    .px_0()
                    .text_size(px(12.))
                    .child((n + 1).to_string())
                    .on_click(cx.listener(move |v, _, _, cx| v.overlay(n, cx)))
                    .on_mouse_down(MouseButton::Right, cx.listener(move |v, _, _, cx| v.abrir_hoja(Hoja::Overlay(n), cx)))
            })))
    }

    fn reproductor(&self, ancho: f32, cx: &mut Cx) -> impl IntoElement {
        let (ahora, total, pausa) = self.e.reproductor().map_or((0., 0., true), |e| self.e.tiempo_video(e));
        let parte = if total > 0. { (ahora / total).clamp(0., 1.) as f32 } else { 0. };
        div()
            .w(px(ancho))
            .h(px(32.))
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .child(
                redondo("reiniciar", "reiniciar", t("Volver al principio"))
                    .size(px(32.))
                    .on_click(cx.listener(|v, _, _, cx| v.hacer(cx, |e| e.video_reiniciar()))),
            )
            .child(
                redondo("pausa", if pausa { "play" } else { "pausa" }, t("Reproducir o pausar"))
                    .size(px(32.))
                    .on_click(cx.listener(|v, _, _, cx| v.hacer(cx, |e| e.video_pausa()))),
            )
            .child(
                div()
                    .id("linea")
                    .flex_1()
                    .h(px(24.))
                    .relative()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(|v, e, _, cx| v.agarrar(Pista::Video, e, cx)))
                    .child(self.marcar_pista(Pista::Video).absolute().size_full())
                    .child(div().absolute().top(px(10.)).w_full().h(px(4.)).rounded(px(2.)).bg(blanco(0.2)))
                    .child(div().absolute().top(px(10.)).w(gpui::relative(parte)).h(px(4.)).rounded(px(2.)).bg(blanco(0.95)))
                    .child(
                        div()
                            .absolute()
                            .top(px(5.))
                            .left(gpui::relative(parte))
                            .ml(px(-10.))
                            .w(px(22.))
                            .h(px(14.))
                            .rounded(px(7.))
                            .bg(blanco(1.)),
                    ),
            )
            .child(div().flex_none().text_color(gris()).font_weight(FontWeight::SEMIBOLD).child(format!(
                "{} / {}",
                minutos(ahora),
                minutos(total)
            )))
    }

    fn escenas(&self, cx: &mut Cx) -> impl IntoElement {
        vidrio(22.)
            .flex_none()
            .w(px(ESCENAS))
            .h_full()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().flex().flex_none().items_center().justify_between().child(titulo(t("Escenas"))).child(
                redondo("nueva-escena", "mas", t("Nueva escena")).on_click(cx.listener(|v, _, _, cx| {
                    v.hacer(cx, |e| {
                        let n = e.nueva_escena("");
                        e.ver(n);
                    })
                })),
            ))
            .child(div().id("lista-escenas").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap_1().children(
                self.e.escenas.iter().map(|s| {
                    let (uid, vivo, previa) = (s.uid, self.e.en_vivo == Some(s.uid), self.e.previa == Some(s.uid));
                    div()
                        .id(("escena", uid))
                        .flex_none()
                        .h(px(36.))
                        .px_3()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(13.))
                        .border_1()
                        .border_color(blanco(if previa { 0.28 } else { 0. }))
                        .when(previa, |d| d.bg(blanco(0.17)))
                        .cursor_pointer()
                        .hover(|s| s.bg(blanco(0.13)))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(div().size(px(6.)).flex_none().rounded_full().bg(if vivo {
                            rojo()
                        } else {
                            blanco(if previa { 1. } else { 0.3 })
                        }))
                        .child(div().flex_1().min_w_0().truncate().child(s.nombre.clone()))
                        .when(vivo, |d| d.child(div().flex_none().text_size(px(12.)).text_color(rojo()).child(t("en vivo"))))
                        .child(
                            div()
                                .id(("escena-mas", uid))
                                .tooltip(con_nota(t("Opciones")))
                                .flex_none()
                                .p(px(3.))
                                .rounded(px(8.))
                                .hover(|s| s.bg(blanco(0.2)))
                                .child(icono("ajustes", gris()).size(px(14.)))
                                .on_click(cx.listener(move |v, _, _, cx| {
                                    cx.stop_propagation();
                                    v.abrir_hoja(Hoja::Escena(uid), cx);
                                })),
                        )
                        .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.ver(uid))))
                }),
            ))
    }

    fn inputs(&self, ancho: f32, cx: &mut Cx) -> impl IntoElement {
        const HUECO: f32 = 10.;
        let s = self.e.escena(self.e.previa);
        let util = ancho - 30.;
        let columnas = ((util + HUECO) / 190.).floor().max(1.);
        let w = ((util - HUECO * (columnas - 1.)) / columnas).floor();
        let (lw, lh) = self.e.lienzo();
        let tarjetas: Vec<_> = s
            .into_iter()
            .flat_map(|s| &s.items)
            .enumerate()
            .filter_map(|(n, i)| {
                let e = self.e.entrada(i.uid)?;
                let (uid, elegido, aire) = (i.uid, self.e.elegido == Some(i.uid), self.e.esta_al_aire(i.uid));
                let ancho_video = w - if e.audio { 44. } else { 32. };
                Some(
                    vidrio(16.)
                        .id(("input", uid))
                        .w(px(w))
                        .flex_none()
                        .p(px(9.))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .cursor_pointer()
                        .when(!i.visible, |d| d.opacity(0.45))
                        .when(aire, |d| d.border_color(rojo()))
                        .when(elegido, |d| d.border_color(blanco(0.95)).bg(blanco(0.18)))
                        .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.elegido = Some(uid))))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(div().flex_none().child((n + 1).to_string()))
                                .child(div().flex_1().min_w_0().truncate().child(e.nombre.clone()))
                                .when(self.e.sin_senal(e), |d| {
                                    d.child(div().flex_none().text_size(px(11.)).text_color(rojo()).child(t("sin señal")))
                                })
                                .child(
                                    div()
                                        .id(("input-mas", uid))
                                        .tooltip(con_nota(t("Opciones")))
                                        .flex_none()
                                        .p(px(3.))
                                        .rounded(px(8.))
                                        .hover(|s| s.bg(blanco(0.2)))
                                        .child(icono("ajustes", gris()))
                                        .on_click(cx.listener(move |v, _, _, cx| {
                                            cx.stop_propagation();
                                            v.abrir_hoja(Hoja::Input(uid), cx);
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_center()
                                .gap(px(5.))
                                .child(
                                    div()
                                        .w(px(ancho_video))
                                        .h(px(ancho_video * lh / lw))
                                        .bg(rgb(0x000000))
                                        .child(self.video(Clave::Mini(uid)).size_full()),
                                )
                                .when(e.audio, |d| d.child(medidor(e.nivel, false, 5.).w(px(7.)).h_full())),
                        ),
                )
            })
            .collect();
        let vacio = tarjetas.is_empty();
        vidrio(22.)
            .flex_1()
            .min_w_0()
            .h_full()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .child(titulo(s.map_or(t("Inputs").into(), |s| tf!("Inputs  ·  {}", s.nombre))))
                    .child(
                        boton("agregar", Tono::Vidrio)
                            .child(icono("mas", blanco(0.95)))
                            .child(t("Agregar input"))
                            .on_click(cx.listener(|v, _, _, cx| v.abrir_agregar("camera", cx))),
                    ),
            )
            .child(
                div()
                    .id("lista-inputs")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_wrap()
                    .content_start()
                    .gap(px(HUECO))
                    .when(vacio, |d| d.text_color(gris()).child(t("Esta escena está vacía. Agrega una cámara, una imagen o un video.")))
                    .children(tarjetas),
            )
    }

    fn mezclador(&self, cx: &mut Cx) -> impl IntoElement {
        let canales: Vec<&Entrada> = self.e.entradas.iter().filter(|e| e.audio).collect();
        let vacio = canales.is_empty();
        vidrio(22.)
            .flex_none()
            .h(px(300.))
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div().flex().flex_none().items_center().justify_between().child(titulo(t("Mezclador"))).child(
                    boton("mic", Tono::Vidrio)
                        .h(px(28.))
                        .child(t("Agregar audio"))
                        .on_click(cx.listener(|v, _, _, cx| v.abrir_agregar("mic", cx))),
                ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .id("canales")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_x_scroll()
                            .flex()
                            .gap(px(6.))
                            .when(vacio, |d| {
                                d.child(
                                    div()
                                        .w(px(200.))
                                        .text_color(gris())
                                        .child(t("Aquí aparecen los micrófonos y el audio de las cámaras.")),
                                )
                            })
                            .children(canales.into_iter().map(|e| self.canal_chico(e, cx))),
                    )
                    .child(
                        vidrio(14.)
                            .w(px(80.))
                            .h_full()
                            .flex()
                            .flex_none()
                            .flex_col()
                            .gap_1()
                            .p(px(6.))
                            .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child(t("Master")))
                            .child(self.fader(Pista::Maestro, self.e.cfg.maestro, self.e.mezclas[0], cx))
                            .child(rotulo(texto_db(self.e.cfg.maestro)).text_center())
                            .child(self.boton_escuchar(cx)),
                    ),
            )
    }

    pub(super) fn boton_escuchar(&self, cx: &mut Cx) -> Stateful<Div> {
        boton("escuchar", if self.e.escucha { Tono::Claro } else { Tono::Vidrio })
            .h(px(28.))
            .px_1()
            .text_size(px(12.))
            .child(t("Escuchar"))
            .on_click(cx.listener(|v, _, _, cx| v.hacer(cx, Estudio::escuchar)))
    }

    fn canal_chico(&self, e: &Entrada, cx: &mut Cx) -> Div {
        vidrio(14.)
            .w(px(74.))
            .h_full()
            .flex()
            .flex_none()
            .flex_col()
            .gap_1()
            .p(px(5.))
            .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).truncate().child(e.nombre.clone()))
            .child(self.fader(Pista::Canal(e.uid), e.vol, e.nivel, cx))
            .child(rotulo(texto_db(e.vol)).text_center())
            .child(div().flex().gap(px(3.)).child(self.mudo(e, cx)).child(self.solo(e, cx)))
    }

    pub(super) fn mudo(&self, e: &Entrada, cx: &mut Cx) -> Stateful<Div> {
        let uid = e.uid;
        boton(("mudo", uid), if e.mudo { Tono::Rojo } else { Tono::Vidrio })
            .flex_1()
            .h(px(28.))
            .px_0()
            .text_size(px(11.))
            .child("Mute")
            .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.canal(uid, |c| c.mudo = !c.mudo))))
    }

    pub(super) fn solo(&self, e: &Entrada, cx: &mut Cx) -> Stateful<Div> {
        let uid = e.uid;
        boton(("solo", uid), if e.solo { Tono::Claro } else { Tono::Vidrio })
            .flex_1()
            .h(px(28.))
            .px_0()
            .text_size(px(11.))
            .child("Solo")
            .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.canal(uid, |c| c.solo = !c.solo))))
    }

    /// Fader con su medidor al lado.
    fn fader(&self, p: Pista, vol: f32, nivel: f32, cx: &mut Cx) -> Div {
        let id = match p {
            Pista::Canal(u) => ElementId::from(("fader", u)),
            _ => "fader-maestro".into(),
        };
        div()
            .flex_1()
            .min_h_0()
            .py(px(8.))
            .flex()
            .justify_center()
            .gap(px(12.))
            .child(
                div()
                    .id(id)
                    .relative()
                    .w(px(26.))
                    .h_full()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, e, _, cx| v.agarrar(p, e, cx)))
                    .child(self.marcar_pista(p).absolute().size_full())
                    .child(div().absolute().left(px(11.)).w(px(4.)).h_full().rounded(px(2.)).bg(blanco(0.45)))
                    .child(
                        div()
                            .absolute()
                            .left(px(5.))
                            .top(gpui::relative(1. - vol_a_pos(vol)))
                            .mt(px(-8.))
                            .size(px(16.))
                            .rounded(px(5.))
                            .bg(blanco(1.)),
                    ),
            )
            .child(medidor(nivel, false, 6.).w(px(11.)).h_full())
    }

    /// Títulos y Biblia rápida, debajo del mezclador.
    fn costado(&self, cx: &mut Cx) -> impl IntoElement {
        let pestana = |t: &'static str, l: Lado, cx: &mut Cx| {
            let si = self.lado == l;
            boton(t, if si { Tono::Vidrio } else { Tono::Apagado })
                .h(px(28.))
                .px(px(9.))
                .text_size(px(12.))
                .when(!si, |b| b.border_color(blanco(0.)).bg(blanco(0.)))
                .child(t)
                .on_click(cx.listener(move |v, _, _, cx| {
                    v.lado = l;
                    cx.notify();
                }))
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_1()
                    .child(pestana(t("Títulos"), Lado::Titulos, cx))
                    .child(pestana(t("Biblia"), Lado::Biblia, cx))
                    .child(pestana(t("Voz"), Lado::Voz, cx))
                    .child(pestana(t("Videos"), Lado::Medios, cx))
                    .child(pestana(t("Momentos"), Lado::Momentos, cx)),
            )
            .child(vidrio(22.).flex_1().min_h_0().p_3().flex().flex_col().gap_2().map(|d| match self.lado {
                Lado::Titulos => self.titulos(d, cx),
                Lado::Biblia => self.biblia_rapida(d, cx),
                Lado::Voz => self.voz(d, cx),
                Lado::Medios => self.medios(d, cx),
                Lado::Momentos => self.momentos(d, cx),
            }))
    }

    fn titulos(&self, d: Div, cx: &mut Cx) -> Div {
        let visible = self.e.letrero_visible(Letrero::Titulo);
        d.child(self.campos.titulo.clone())
            .child(self.campos.cargo.clone())
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(6.))
                    .child(
                        boton("titulo", if visible { Tono::Rojo } else { Tono::Claro })
                            .flex_1()
                            .child(if visible { t("Ocultar título") } else { t("Mostrar título") })
                            .on_click(cx.listener(|v, _, _, cx| v.titulo_o_nada(cx))),
                    )
                    .child(
                        redondo("estilo-titulo", "ajustes", t("Cambiar el diseño"))
                            .size(px(32.))
                            .on_click(cx.listener(|v, _, _, cx| v.abrir_hoja(Hoja::Estilo(Letrero::Titulo), cx))),
                    ),
            )
            .child(rotulo(t("Guardados")))
            .child(div().id("titulos").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().children(
                self.e.cfg.titulos.iter().enumerate().map(|(i, (n, c))| {
                    let (a, b) = (n.clone(), c.clone());
                    div()
                        .id(("guardado", i))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded(px(10.))
                        .cursor_pointer()
                        .hover(|s| s.bg(blanco(0.13)))
                        .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(n.clone()))
                        .child(div().flex_1().min_w_0().truncate().text_color(gris()).child(c.clone()))
                        .child(
                            div()
                                .id(("borrar-titulo", i))
                                .p(px(2.))
                                .rounded(px(7.))
                                .hover(|s| s.bg(blanco(0.2)))
                                .child(icono("cerrar", gris()).size(px(13.)))
                                .on_click(cx.listener(move |v, _, _, cx| {
                                    cx.stop_propagation();
                                    v.hacer(cx, |e| {
                                        e.cfg.titulos.remove(i);
                                        e.cambio();
                                    })
                                })),
                        )
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.campos.titulo.update(cx, |c, cx| c.poner(&a, cx));
                            v.campos.cargo.update(cx, |c, cx| c.poner(&b, cx));
                            if v.e.letrero_visible(Letrero::Titulo) {
                                let (a, b) = (a.clone(), b.clone());
                                v.hacer(cx, |e| e.mostrar_titulo(&a, &b));
                            }
                        }))
                }),
            ))
    }

    fn biblia_rapida(&self, d: Div, cx: &mut Cx) -> Div {
        let d = d.child(self.campo_cita(cx)).child(
            div()
                .id("pasaje")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .when(self.e.biblia.is_none(), |d| d.text_color(gris()).child(t("Carga tu Biblia en la pantalla Biblia.")))
                .children(self.e.pasaje.as_ref().map(|p| {
                    div().flex().flex_col().gap_1().child(div().font_weight(FontWeight::BOLD).child(p.cita())).child(p.texto.clone())
                })),
        );
        self.mandos_biblia(d, cx)
    }
}
