//! Las hojas que se abren abajo: agregar un input, ajustes, overlays, escenas y confirmaciones.

use super::*;
use crate::estudio::{Contenido, Entrada, Objetivo, POSICIONES, TIPOS, Tipo, ajustes_de};
use crate::motor::{EFECTOS, Lugar};

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Hoja {
    /// Por tipo de input, o "abiertos" para usar uno que ya está abierto.
    Agregar(&'static str),
    Input(u32),
    Escena(u32),
    Overlay(usize),
    /// El diseño de los versículos o de los títulos.
    Estilo(Letrero),
    Consola,
    Ajustes,
    FinTransmision,
    Salir,
}

const ABIERTOS: &str = "abiertos";

pub(super) const SERVIDORES: [(&str, &str); 3] =
    [("YouTube", "rtmp://a.rtmp.youtube.com/live2"), ("Facebook", "rtmps://live-api-s.facebook.com:443/rtmp/"), ("SRT", "srt://")];

pub(super) fn opcion(id: impl Into<ElementId>, t: impl Into<SharedString>, si: bool) -> Stateful<Div> {
    boton(id, if si { Tono::Claro } else { Tono::Vidrio }).child(t.into())
}

pub(super) fn fila() -> Div {
    div().flex().flex_none().flex_wrap().items_center().gap_2()
}

pub(super) fn columna(ancho: f32) -> Div {
    div().w(px(ancho)).flex().flex_none().flex_col().gap_2()
}

impl Ventana {
    pub(super) fn abrir_hoja(&mut self, h: Hoja, cx: &mut Cx) {
        let poner = |c: &Entity<Campo>, t: &str, cx: &mut Cx| c.update(cx, |c, cx| c.poner(t, cx));
        match &h {
            Hoja::Input(u) => poner(&self.campos.nombre, self.e.entrada(*u).map_or("", |e| &e.nombre), cx),
            Hoja::Escena(u) => poner(&self.campos.nombre, self.e.escena(Some(*u)).map_or("", |e| &e.nombre), cx),
            Hoja::Ajustes => {
                poner(&self.campos.servidor, &self.e.cfg.servidor, cx);
                poner(&self.campos.clave, &self.e.cfg.clave, cx);
                poner(
                    &self.campos.servidor2,
                    self.e.cfg.otro("stream2_url").as_str().unwrap_or("rtmps://live-api-s.facebook.com:443/rtmp/"),
                    cx,
                );
                poner(&self.campos.clave2, self.e.cfg.otro("stream2_key").as_str().unwrap_or_default(), cx);
                poner(&self.campos.pin, &self.e.pin(), cx);
                poner(&self.campos.puerto, &self.e.puerto_remoto().to_string(), cx);
            }
            Hoja::Agregar(c) => poner(&self.campos.valor, if *c == "wifi" { "6980" } else { "" }, cx),
            Hoja::Consola => poner(&self.campos.ip, self.e.cfg.otro("xair_ip").as_str().unwrap_or_default(), cx),
            _ => {}
        }
        if let Hoja::Input(u) = h {
            self.e.elegido = Some(u);
            self.panel = None;
            let solo_audio = self.e.entrada(u).is_some_and(|e| !e.tipo.video);
            self.pestana = if solo_audio { Pestana::Audio } else { Pestana::Lugar };
        }
        if let Hoja::Estilo(l) = h {
            self.eligiendo_letra = false;
            self.refrescar_muestra(l);
            let c = self.e.estilo(l).1.texto;
            (self.color, self.capturando) = (0, None);
            self.campos.color.update(cx, |x, cx| x.poner(&c, cx));
        }
        self.hoja = Some(h);
        cx.notify();
    }

    pub(super) fn abrir_agregar(&mut self, clave: &'static str, cx: &mut Cx) {
        self.aparatos = tipo(clave).map(|t| self.e.aparatos(t)).unwrap_or_default();
        self.abrir_hoja(Hoja::Agregar(clave), cx);
    }

    fn cerrar_hoja(&mut self, cx: &mut Cx) {
        self.hoja = None;
        cx.notify();
    }

    pub(super) fn hoja(&self, h: &Hoja, cx: &mut Cx) -> AnyElement {
        let (nombre, dentro) = match h {
            Hoja::Agregar(c) => (t("Agregar input").to_string(), self.hoja_agregar(c, cx)),
            Hoja::Input(u) => (self.e.entrada(*u).map_or(String::new(), |e| e.nombre.clone()), self.hoja_input(*u, cx)),
            Hoja::Escena(u) => (t("Escena").into(), self.hoja_escena(*u, cx)),
            Hoja::Overlay(n) => {
                (tf!("Overlay {}  ·  {}", n + 1, self.e.nombre_overlay(*n).unwrap_or(t("vacío").into())), self.hoja_overlay(*n, cx))
            }
            Hoja::Estilo(l) => (
                (if *l == Letrero::Titulo { t("Diseño de los títulos") } else { t("Diseño de los versículos") }).into(),
                self.hoja_estilo(*l, cx),
            ),
            Hoja::Consola => (t("Consola X Air").into(), self.hoja_consola(cx)),
            Hoja::Ajustes => (t("Ajustes").into(), self.hoja_ajustes(cx)),
            Hoja::FinTransmision => (t("¿Terminar la transmisión en vivo?").into(), self.hoja_fin(cx)),
            Hoja::Salir => (t("Todavía se está grabando o transmitiendo").into(), self.hoja_salir(cx)),
        };
        vidrio(22.)
            .flex_1()
            .min_h_0()
            .w_full()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap_3()
            .border_color(blanco(0.3))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .child(titulo(nombre))
                    .child(redondo("cerrar-hoja", "cerrar", t("Cerrar")).on_click(cx.listener(|v, _, _, cx| v.cerrar_hoja(cx)))),
            )
            .child(div().id("hoja").flex_1().min_h_0().overflow_y_scroll().child(dentro))
            .into_any_element()
    }

    // -- agregar -----------------------------------------------------------------------------

    fn agregar(&mut self, t: &'static Tipo, nombre: &str, valor: &str, cx: &mut Cx) {
        let (nombre, ajustes) = (nombre.to_string(), ajustes_de(t, valor));
        let mut bien = false;
        self.hacer(cx, |e| bien = e.agregar(t, &nombre, ajustes).is_some());
        if bien {
            self.cerrar_hoja(cx);
        }
    }

    fn hoja_agregar(&self, clave: &'static str, cx: &mut Cx) -> Div {
        let grupo = TIPOS.iter().filter(|x| x.clave != "color").map(|x| (x.clave, t(x.nombre))).chain([(ABIERTOS, t("Ya abiertos"))]);
        let izquierda = columna(190.).gap_1().children(grupo.map(|(c, n)| {
            div()
                .id(c)
                .px_3()
                .py(px(7.))
                .rounded(px(12.))
                .cursor_pointer()
                .font_weight(FontWeight::SEMIBOLD)
                .when(c == clave, |d| d.bg(blanco(0.2)))
                .hover(|s| s.bg(blanco(0.13)))
                .child(n)
                .on_click(cx.listener(move |v, _, _, cx| v.abrir_agregar(c, cx)))
        }));
        let derecha = div().flex_1().min_w_0().flex().flex_col().gap_2();
        let derecha = match tipo(clave) {
            None => self.ya_abiertos(derecha, cx),
            Some(c) if c.aparato.is_some() => self.lista_aparatos(derecha, c, cx),
            Some(c) if c.clave == "image" || c.clave == "video" => derecha
                .child(div().text_color(gris()).child(if c.clave == "image" {
                    t("PNG, JPG o GIF. Los PNG conservan la transparencia.")
                } else {
                    t("MP4, MOV, MKV y otros. El video se maneja debajo de la Vista previa.")
                }))
                .child(fila().child(boton("archivo", Tono::Claro).child(t("Elegir archivo")).on_click(cx.listener(move |v, _, _, cx| {
                    v.elegir_archivo(false, cx, move |v, r, cx| {
                        let n = r.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        v.agregar(c, &n, &r.to_string_lossy(), cx);
                    })
                })))),
            Some(c) => derecha
                .child(div().text_color(gris()).child(match c.clave {
                    "text" => t("Escribe el texto. Después puedes moverlo en la Vista previa."),
                    "wifi" => t("Recibe el audio de la consola o de otra PC por la red, con WiFi Audio Sender o VBAN. Este es el puerto:"),
                    _ => t("Dirección SRT, RTSP, RTMP o HLS. Ejemplo: srt://192.168.1.20:9000"),
                }))
                .child(div().max_w(px(520.)).child(self.campos.valor.clone()))
                .when(c.clave == "stream", |d| {
                    d.child(rotulo(t("Para esperar a que se conecten contigo: srt://0.0.0.0:9000?mode=listener")))
                })
                .child(fila().when(c.clave == "text", |d| d.child(self.boton_renglon(&self.campos.valor, cx))).child(
                    boton("agregar-valor", Tono::Claro).child(t("Agregar")).on_click(cx.listener(move |v, _, _, cx| {
                        let valor = v.texto(&v.campos.valor, cx);
                        if valor.trim().is_empty() {
                            v.e.avisar(t("Falta escribir el texto o la dirección"), true);
                            return cx.notify();
                        }
                        let nombre: String = valor.lines().next().unwrap_or_default().chars().take(28).collect();
                        v.agregar(c, if c.clave == "text" { &nombre } else { "" }, &valor, cx);
                    })),
                )),
        };
        div().flex().gap_4().child(izquierda).child(derecha)
    }

    fn lista_aparatos(&self, d: Div, c: &'static Tipo, cx: &mut Cx) -> Div {
        let vacio = self.aparatos.is_empty();
        d.child(
            fila()
                .justify_between()
                .child(div().text_color(gris()).child(if vacio {
                    t("No se encontró ninguno conectado.")
                } else {
                    t("Haz clic en el que quieras agregar.")
                }))
                .child(
                    boton("buscar", Tono::Vidrio)
                        .child(t("Volver a buscar"))
                        .on_click(cx.listener(move |v, _, _, cx| v.abrir_agregar(c.clave, cx))),
                ),
        )
        .child(fila().children(self.aparatos.iter().enumerate().map(|(i, a)| {
            let a = a.clone();
            // El nombre de Windows es el que se reconoce; para las pantallas basta con numerarlas.
            let nombre = if c.clave == "screen" { String::new() } else { a.nombre.clone() };
            boton(("aparato", i), Tono::Vidrio)
                .h(px(40.))
                .max_w(px(420.))
                .child(div().truncate().child(a.nombre.clone()))
                .on_click(cx.listener(move |v, _, _, cx| v.agregar(c, &nombre, &a.id, cx)))
        })))
    }

    fn ya_abiertos(&self, d: Div, cx: &mut Cx) -> Div {
        let en_escena = |u: u32| self.e.escena(self.e.previa).is_some_and(|s| s.items.iter().any(|i| i.uid == u));
        let lista: Vec<_> =
            self.e.entradas.iter().filter(|e| e.tipo.video && !en_escena(e.uid)).map(|e| (e.uid, e.nombre.clone())).collect();
        d.child(div().text_color(gris()).child(if lista.is_empty() {
            t("Todos los inputs abiertos ya están en esta escena.")
        } else {
            t("El mismo input puede estar en varias escenas sin gastar más.")
        }))
        .child(fila().children(lista.into_iter().map(|(u, n)| {
            boton(("abierto", u), Tono::Vidrio).h(px(40.)).child(n).on_click(cx.listener(move |v, _, _, cx| {
                v.hacer(cx, |e| e.poner_en_escena(e.previa, u));
                v.cerrar_hoja(cx);
            }))
        })))
    }

    // -- un input de la escena --------------------------------------------------------------------

    /// Cuadrícula de 3 × 3 para elegir dónde va algo.
    fn posiciones(&self, actual: Option<&str>, cx: &mut Cx, f: impl Fn(&mut Self, &'static str, &mut Cx) + Clone + 'static) -> Div {
        div().w(px(116.)).flex().flex_none().flex_wrap().gap(px(4.)).children(POSICIONES.iter().map(|(p, nombre)| {
            let (p, f) = (*p, f.clone());
            boton(*nombre, if actual == Some(p) { Tono::Claro } else { Tono::Vidrio })
                .w(px(36.))
                .h(px(28.))
                .rounded(px(9.))
                .px_0()
                .child(div().size(px(6.)).rounded_full().bg(if actual == Some(p) { negro() } else { blanco(0.7) }))
                .on_click(cx.listener(move |v, _, _, cx| f(v, p, cx)))
        }))
    }

    fn hoja_input(&self, uid: u32, cx: &mut Cx) -> Div {
        let Some(e) = self.e.entrada(uid) else { return div() };
        let dentro = match self.pestana {
            Pestana::Lugar => self.colocar(e, cx),
            Pestana::Opciones => self.panel(Objetivo::Input(uid), cx),
            Pestana::Filtros => self.filtros(e, cx),
            Pestana::Audio => self.efectos(e, cx),
        };
        div().flex().flex_col().gap_3().child(self.pestanas(e, cx)).child(dentro)
    }

    fn colocar(&self, e: &Entrada, cx: &mut Cx) -> Div {
        let uid = e.uid;
        let s = self.e.escena(self.e.previa);
        let item = s.and_then(|s| s.items.iter().find(|i| i.uid == uid));
        let nombre = columna(250.)
            .child(rotulo(t("Nombre")))
            .child(self.campos.nombre.clone())
            .child(fila().child(boton("renombrar", Tono::Vidrio).child(t("Cambiar nombre")).on_click(cx.listener(move |v, _, _, cx| {
                let n = v.texto(&v.campos.nombre, cx);
                v.hacer(cx, |e| e.renombrar(uid, &n));
            }))))
            .when(e.tipo.aparato.is_some() || e.tipo.clave == "stream", |d| {
                d.child(
                    fila().child(
                        boton("reconectar", Tono::Vidrio)
                            .child(icono("reiniciar", blanco(0.9)))
                            .child(t("Volver a conectar"))
                            .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.reconectar(uid)))),
                    ),
                )
            })
            .when(e.con_audio && e.tipo.video, |d| {
                d.child(
                    fila().child(
                        opcion("audio-si", if e.audio { t("Con audio") } else { t("Sin audio") }, e.audio)
                            .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.canal(uid, |c| c.audio = !c.audio)))),
                    ),
                )
            });
        let lugar = item.map(|i| {
            let visible = i.visible;
            columna(230.)
                .child(rotulo(t("Posición en la escena")))
                .child(
                    div().flex().gap_3().child(self.posiciones(None, cx, move |v, p, cx| v.hacer(cx, |e| e.posicion(uid, p, 35.)))).child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                boton("completa", Tono::Vidrio).h(px(28.)).child(t("Completa")).on_click(
                                    cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.editar(uid, |i| i.lugar = Lugar::COMPLETA))),
                                ),
                            )
                            .child(boton("mas-chico", Tono::Vidrio).h(px(28.)).child(t("Más chico")).on_click(cx.listener(
                                move |v, _, _, cx| {
                                    v.e.elegido = Some(uid);
                                    v.hacer(cx, |e| e.escalar(1. / 1.1))
                                },
                            )))
                            .child(boton("mas-grande", Tono::Vidrio).h(px(28.)).child(t("Más grande")).on_click(cx.listener(
                                move |v, _, _, cx| {
                                    v.e.elegido = Some(uid);
                                    v.hacer(cx, |e| e.escalar(1.1))
                                },
                            ))),
                    ),
                )
                .child(
                    fila()
                        .child(
                            redondo("subir", "arriba", t("Traer al frente"))
                                .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.capa(uid, 1)))),
                        )
                        .child(
                            redondo("bajar", "abajo", t("Mandar atrás"))
                                .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.capa(uid, -1)))),
                        )
                        .child(
                            redondo("visible", if visible { "ojo" } else { "ojo-no" }, t("Mostrar u ocultar"))
                                .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.editar(uid, |i| i.visible = !i.visible)))),
                        ),
                )
                .child(
                    div()
                        .text_color(gris())
                        .text_size(px(12.))
                        .child(t("También puedes arrastrarlo en la Vista previa y cambiar su tamaño con la rueda del mouse.")),
                )
        });
        let quitar = columna(200.)
            .child(rotulo(t("Quitar")))
            .when_some(s.map(|s| s.uid).filter(|_| item.is_some()), |d, escena| {
                d.child(fila().child(boton("sacar", Tono::Vidrio).child(t("De esta escena")).on_click(cx.listener(move |v, _, _, cx| {
                    v.hacer(cx, |e| e.sacar_de_escena(escena, uid));
                    v.cerrar_hoja(cx);
                }))))
            })
            .child(fila().child(boton("eliminar", Tono::Vidrio).text_color(rojo()).child(t("Eliminar el input")).on_click(cx.listener(
                move |v, _, _, cx| {
                    v.hacer(cx, |e| e.eliminar(uid));
                    if v.e.entrada(uid).is_none() {
                        v.cerrar_hoja(cx);
                    }
                },
            ))));
        div().flex().flex_wrap().gap_5().child(nombre).children(lugar).child(quitar)
    }

    fn hoja_escena(&self, uid: u32, cx: &mut Cx) -> Div {
        columna(330.).child(rotulo(t("Nombre"))).child(self.campos.nombre.clone()).child(
            fila()
                .child(boton("nombre-escena", Tono::Claro).child(t("Guardar nombre")).on_click(cx.listener(move |v, _, _, cx| {
                    let n = v.texto(&v.campos.nombre, cx);
                    v.hacer(cx, |e| e.renombrar_escena(uid, &n));
                    v.cerrar_hoja(cx);
                })))
                .child(
                    redondo("escena-sube", "arriba", t("Subir en la lista"))
                        .size(px(32.))
                        .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.subir_escena(uid)))),
                )
                .child(boton("duplicar", Tono::Vidrio).child(t("Duplicar")).on_click(cx.listener(move |v, _, _, cx| {
                    v.hacer(cx, |e| e.duplicar_escena(uid));
                    v.cerrar_hoja(cx);
                })))
                .child(boton("eliminar-escena", Tono::Vidrio).text_color(rojo()).child(t("Eliminar")).on_click(cx.listener(
                    move |v, _, _, cx| {
                        v.hacer(cx, |e| e.eliminar_escena(uid));
                        if v.e.escena(Some(uid)).is_none() {
                            v.cerrar_hoja(cx);
                        }
                    },
                ))),
        )
    }

    fn hoja_overlay(&self, n: usize, cx: &mut Cx) -> Div {
        let (o, a) = (&self.e.overlays[n], self.e.overlays[n].ajuste.clone());
        let videos: Vec<_> = self.e.entradas.iter().filter(|e| e.tipo.video).map(|e| (e.uid, e.nombre.clone())).collect();
        let contenido = div()
            .flex_1()
            .min_w(px(220.))
            .flex()
            .flex_col()
            .gap_2()
            .child(rotulo(t("Qué muestra")))
            .when(videos.is_empty(), |d| d.child(div().text_color(gris()).child(t("Agrega primero un logo, un texto o una cámara."))))
            .child(fila().children(videos.into_iter().map(|(u, nombre)| {
                opcion(("contenido", u), nombre, o.contenido == Some(Contenido::Entrada(u)))
                    .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.asignar_overlay(n, Contenido::Entrada(u)))))
            })))
            .when(o.contenido.is_some(), |d| {
                d.child(
                    fila()
                        .child(
                            boton("mostrar-overlay", if o.activo { Tono::Rojo } else { Tono::Claro })
                                .child(if o.activo { t("Ocultar") } else { t("Mostrar al aire") })
                                .on_click(cx.listener(move |v, _, _, cx| v.overlay(n, cx))),
                        )
                        .child(
                            boton("vaciar", Tono::Vidrio)
                                .child(t("Vaciar"))
                                .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.vaciar_overlay(n)))),
                        ),
                )
            });
        let ajustar = move |v: &mut Self, cx: &mut Cx, f: &dyn Fn(&mut crate::estudio::AjusteOverlay)| {
            v.hacer(cx, |e| e.ajustar_overlay(n, |a| f(a)))
        };
        let lugar = columna(250.).child(rotulo(t("Dónde"))).child(
            div().flex().gap_3().child(self.posiciones(Some(&a.pos), cx, move |v, p, cx| ajustar(v, cx, &|a| a.pos = p.into()))).child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        opcion("full", t("Completa"), a.pos == "full")
                            .h(px(28.))
                            .on_click(cx.listener(move |v, _, _, cx| ajustar(v, cx, &|a| a.pos = "full".into()))),
                    )
                    .child(div().flex().gap(px(4.)).children([("tam-menos", "−", -5.), ("tam-mas", "+", 5.)].map(|(id, t, d)| {
                        boton(id, Tono::Vidrio)
                            .w(px(44.))
                            .h(px(28.))
                            .child(t)
                            .on_click(cx.listener(move |v, _, _, cx| ajustar(v, cx, &|a| a.tam = (a.tam + d).clamp(5., 100.))))
                    })))
                    .child(rotulo(tf!("Ancho {} %", a.tam.round()))),
            ),
        );
        let efecto = columna(240.).child(rotulo(t("Cómo entra"))).child(fila().children(EFECTOS.iter().map(|(c, nombre, _)| {
            opcion(*c, t(nombre), a.efecto == *c).on_click(cx.listener(move |v, _, _, cx| ajustar(v, cx, &|a| a.efecto = (*c).into())))
        })));
        div().flex().flex_wrap().gap_5().child(contenido).child(lugar).child(efecto)
    }

    // -- confirmaciones ----------------------------------------------------------------------------------

    fn hoja_fin(&self, cx: &mut Cx) -> Div {
        fila()
            .child(boton("si-terminar", Tono::Rojo).child(t("Terminar transmisión")).on_click(cx.listener(|v, _, _, cx| {
                v.hacer(cx, Estudio::parar_transmision);
                v.cerrar_hoja(cx);
            })))
            .child(boton("no-terminar", Tono::Vidrio).child(t("Seguir al aire")).on_click(cx.listener(|v, _, _, cx| v.cerrar_hoja(cx))))
    }

    fn hoja_salir(&self, cx: &mut Cx) -> Div {
        fila()
            .child(boton("si-salir", Tono::Rojo).child(t("Terminar todo y salir")).on_click(cx.listener(|v, _, _, cx| {
                v.apagar(); // espera a que el archivo quede bien cerrado
                cx.quit();
            })))
            .child(boton("no-salir", Tono::Vidrio).child(t("Seguir")).on_click(cx.listener(|v, _, _, cx| v.cerrar_hoja(cx))))
    }
}
