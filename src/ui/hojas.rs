//! Las hojas que se abren abajo: agregar un input, ajustes, overlays, escenas y confirmaciones.

use super::*;
use crate::estudio::{Contenido, POSICIONES, TIPOS, Tipo, ajustes_de};
use crate::motor::{EFECTOS, Lugar};

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Hoja {
    /// Por tipo de input, o "abiertos" para usar uno que ya está abierto.
    Agregar(&'static str),
    Input(u32),
    Escena(u32),
    Overlay(usize),
    Ajustes,
    FinTransmision,
    Salir,
}

const ABIERTOS: &str = "abiertos";

const SERVIDORES: [(&str, &str); 3] = [
    ("YouTube", "rtmp://a.rtmp.youtube.com/live2"),
    ("Facebook", "rtmps://live-api-s.facebook.com:443/rtmp/"),
    ("SRT", "srt://"),
];

fn opcion(id: impl Into<ElementId>, t: impl Into<SharedString>, si: bool) -> Stateful<Div> {
    boton(id, if si { Tono::Claro } else { Tono::Vidrio }).child(t.into())
}

fn fila() -> Div {
    div().flex().flex_none().flex_wrap().items_center().gap_2()
}

fn columna(ancho: f32) -> Div {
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
            }
            Hoja::Agregar(_) => poner(&self.campos.valor, "", cx),
            _ => {}
        }
        if let Hoja::Input(u) = h {
            self.e.elegido = Some(u);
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
        let (t, dentro) = match h {
            Hoja::Agregar(c) => ("Agregar input".to_string(), self.hoja_agregar(c, cx)),
            Hoja::Input(u) => (self.e.entrada(*u).map_or(String::new(), |e| e.nombre.clone()), self.hoja_input(*u, cx)),
            Hoja::Escena(u) => ("Escena".into(), self.hoja_escena(*u, cx)),
            Hoja::Overlay(n) => (
                format!("Overlay {}  ·  {}", n + 1, self.e.nombre_overlay(*n).unwrap_or("vacío".into())),
                self.hoja_overlay(*n, cx),
            ),
            Hoja::Ajustes => ("Ajustes".into(), self.hoja_ajustes(cx)),
            Hoja::FinTransmision => ("¿Terminar la transmisión en vivo?".into(), self.hoja_fin(cx)),
            Hoja::Salir => ("Todavía se está grabando o transmitiendo".into(), self.hoja_salir(cx)),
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
                    .child(titulo(t))
                    .child(redondo("cerrar-hoja", "cerrar").on_click(cx.listener(|v, _, _, cx| v.cerrar_hoja(cx)))),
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
        let grupo = TIPOS.iter().filter(|t| t.clave != "color").map(|t| (t.clave, t.nombre)).chain([(ABIERTOS, "Ya abiertos")]);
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
            Some(t) if t.aparato.is_some() => self.lista_aparatos(derecha, t, cx),
            Some(t) if t.clave == "image" || t.clave == "video" => derecha
                .child(div().text_color(gris()).child(if t.clave == "image" {
                    "PNG, JPG o GIF. Los PNG conservan la transparencia."
                } else {
                    "MP4, MOV, MKV y otros. El video se maneja debajo de la Vista previa."
                }))
                .child(fila().child(boton("archivo", Tono::Claro).child("Elegir archivo").on_click(cx.listener(move |v, _, _, cx| {
                    v.elegir_archivo(false, cx, move |v, r, cx| {
                        let n = r.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        v.agregar(t, &n, &r.to_string_lossy(), cx);
                    })
                })))),
            Some(t) => derecha
                .child(div().text_color(gris()).child(if t.clave == "text" {
                    "Escribe el texto. Después puedes moverlo en la Vista previa."
                } else {
                    "Dirección SRT, RTSP, RTMP o HLS. Ejemplo: srt://192.168.1.20:9000"
                }))
                .child(div().max_w(px(520.)).child(self.campos.valor.clone()))
                .child(fila().child(boton("agregar-valor", Tono::Claro).child("Agregar").on_click(cx.listener(move |v, _, _, cx| {
                    let valor = v.texto(&v.campos.valor, cx);
                    if valor.trim().is_empty() {
                        v.e.avisar("Falta escribir el texto o la dirección", true);
                        return cx.notify();
                    }
                    v.agregar(t, if t.clave == "text" { &valor } else { "" }, &valor, cx);
                })))),
        };
        div().flex().gap_4().child(izquierda).child(derecha)
    }

    fn lista_aparatos(&self, d: Div, t: &'static Tipo, cx: &mut Cx) -> Div {
        let vacio = self.aparatos.is_empty();
        d.child(
            fila()
                .justify_between()
                .child(div().text_color(gris()).child(if vacio { "No se encontró ninguno conectado." } else { "Haz clic en el que quieras agregar." }))
                .child(boton("buscar", Tono::Vidrio).child("Volver a buscar").on_click(cx.listener(move |v, _, _, cx| v.abrir_agregar(t.clave, cx)))),
        )
        .child(fila().children(self.aparatos.iter().enumerate().map(|(i, a)| {
            let a = a.clone();
            // El nombre de Windows es el que se reconoce; para las pantallas basta con numerarlas.
            let nombre = if t.clave == "screen" { String::new() } else { a.nombre.clone() };
            boton(("aparato", i), Tono::Vidrio)
                .h(px(40.))
                .max_w(px(420.))
                .child(div().truncate().child(a.nombre.clone()))
                .on_click(cx.listener(move |v, _, _, cx| v.agregar(t, &nombre, &a.id, cx)))
        })))
    }

    fn ya_abiertos(&self, d: Div, cx: &mut Cx) -> Div {
        let en_escena = |u: u32| self.e.escena(self.e.previa).is_some_and(|s| s.items.iter().any(|i| i.uid == u));
        let lista: Vec<_> = self.e.entradas.iter().filter(|e| e.tipo.video && !en_escena(e.uid)).map(|e| (e.uid, e.nombre.clone())).collect();
        d.child(div().text_color(gris()).child(if lista.is_empty() {
            "Todos los inputs abiertos ya están en esta escena."
        } else {
            "El mismo input puede estar en varias escenas sin gastar más."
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
        let s = self.e.escena(self.e.previa);
        let item = s.and_then(|s| s.items.iter().find(|i| i.uid == uid));
        let nombre = columna(250.)
            .child(rotulo("Nombre"))
            .child(self.campos.nombre.clone())
            .child(fila().child(boton("renombrar", Tono::Vidrio).child("Cambiar nombre").on_click(cx.listener(move |v, _, _, cx| {
                let n = v.texto(&v.campos.nombre, cx);
                v.hacer(cx, |e| e.renombrar(uid, &n));
            }))))
            .when(e.con_audio && e.tipo.video, |d| {
                d.child(fila().child(opcion("audio-si", if e.audio { "Con audio" } else { "Sin audio" }, e.audio).on_click(
                    cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.canal(uid, |c| c.audio = !c.audio))),
                )))
            });
        let lugar = item.map(|i| {
            let visible = i.visible;
            columna(230.)
                .child(rotulo("Posición en la escena"))
                .child(
                    div()
                        .flex()
                        .gap_3()
                        .child(self.posiciones(None, cx, move |v, p, cx| v.hacer(cx, |e| e.posicion(uid, p, 35.))))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .child(boton("completa", Tono::Vidrio).h(px(28.)).child("Completa").on_click(
                                    cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.editar(uid, |i| i.lugar = Lugar::COMPLETA))),
                                ))
                                .child(boton("mas-chico", Tono::Vidrio).h(px(28.)).child("Más chico").on_click(
                                    cx.listener(move |v, _, _, cx| {
                                        v.e.elegido = Some(uid);
                                        v.hacer(cx, |e| e.escalar(1. / 1.1))
                                    }),
                                ))
                                .child(boton("mas-grande", Tono::Vidrio).h(px(28.)).child("Más grande").on_click(
                                    cx.listener(move |v, _, _, cx| {
                                        v.e.elegido = Some(uid);
                                        v.hacer(cx, |e| e.escalar(1.1))
                                    }),
                                )),
                        ),
                )
                .child(
                    fila()
                        .child(redondo("subir", "arriba").on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.capa(uid, 1)))))
                        .child(redondo("bajar", "abajo").on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.capa(uid, -1)))))
                        .child(
                            redondo("visible", if visible { "ojo" } else { "ojo-no" })
                                .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.editar(uid, |i| i.visible = !i.visible)))),
                        ),
                )
                .child(div().text_color(gris()).text_size(px(12.)).child("También puedes arrastrarlo en la Vista previa y cambiar su tamaño con la rueda del mouse."))
        });
        let quitar = columna(200.)
            .child(rotulo("Quitar"))
            .when_some(s.map(|s| s.uid).filter(|_| item.is_some()), |d, escena| {
                d.child(fila().child(boton("sacar", Tono::Vidrio).child("De esta escena").on_click(cx.listener(move |v, _, _, cx| {
                    v.hacer(cx, |e| e.sacar_de_escena(escena, uid));
                    v.cerrar_hoja(cx);
                }))))
            })
            .child(fila().child(boton("eliminar", Tono::Vidrio).text_color(rojo()).child("Eliminar el input").on_click(cx.listener(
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
        columna(330.)
            .child(rotulo("Nombre"))
            .child(self.campos.nombre.clone())
            .child(
                fila()
                    .child(boton("nombre-escena", Tono::Claro).child("Guardar nombre").on_click(cx.listener(move |v, _, _, cx| {
                        let n = v.texto(&v.campos.nombre, cx);
                        v.hacer(cx, |e| e.renombrar_escena(uid, &n));
                        v.cerrar_hoja(cx);
                    })))
                    .child(boton("duplicar", Tono::Vidrio).child("Duplicar").on_click(cx.listener(move |v, _, _, cx| {
                        v.hacer(cx, |e| e.duplicar_escena(uid));
                        v.cerrar_hoja(cx);
                    })))
                    .child(boton("eliminar-escena", Tono::Vidrio).text_color(rojo()).child("Eliminar").on_click(cx.listener(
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
            .child(rotulo("Qué muestra"))
            .when(videos.is_empty(), |d| d.child(div().text_color(gris()).child("Agrega primero un logo, un texto o una cámara.")))
            .child(fila().children(videos.into_iter().map(|(u, nombre)| {
                opcion(("contenido", u), nombre, o.contenido == Some(Contenido::Entrada(u)))
                    .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.asignar_overlay(n, Contenido::Entrada(u)))))
            })))
            .when(o.contenido.is_some(), |d| {
                d.child(
                    fila()
                        .child(
                            boton("mostrar-overlay", if o.activo { Tono::Rojo } else { Tono::Claro })
                                .child(if o.activo { "Ocultar" } else { "Mostrar al aire" })
                                .on_click(cx.listener(move |v, _, _, cx| v.overlay(n, cx))),
                        )
                        .child(boton("vaciar", Tono::Vidrio).child("Vaciar").on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.vaciar_overlay(n))))),
                )
            });
        let ajustar = move |v: &mut Self, cx: &mut Cx, f: &dyn Fn(&mut crate::estudio::AjusteOverlay)| v.hacer(cx, |e| e.ajustar_overlay(n, |a| f(a)));
        let lugar = columna(250.)
            .child(rotulo("Dónde"))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(self.posiciones(Some(&a.pos), cx, move |v, p, cx| ajustar(v, cx, &|a| a.pos = p.into())))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(opcion("full", "Completa", a.pos == "full").h(px(28.)).on_click(cx.listener(move |v, _, _, cx| ajustar(v, cx, &|a| a.pos = "full".into()))))
                            .child(div().flex().gap(px(4.)).children([("tam-menos", "−", -5.), ("tam-mas", "+", 5.)].map(|(id, t, d)| {
                                boton(id, Tono::Vidrio).w(px(44.)).h(px(28.)).child(t).on_click(
                                    cx.listener(move |v, _, _, cx| ajustar(v, cx, &|a| a.tam = (a.tam + d).clamp(5., 100.))),
                                )
                            })))
                            .child(rotulo(format!("Ancho {:.0} %", a.tam))),
                    ),
            );
        let efecto = columna(240.).child(rotulo("Cómo entra")).child(fila().children(EFECTOS.iter().map(|(c, nombre, _)| {
            opcion(*c, *nombre, a.efecto == *c).on_click(cx.listener(move |v, _, _, cx| ajustar(v, cx, &|a| a.efecto = (*c).into())))
        })));
        div().flex().flex_wrap().gap_5().child(contenido).child(lugar).child(efecto)
    }

    // -- ajustes -------------------------------------------------------------------------------------

    fn hoja_ajustes(&self, cx: &mut Cx) -> Div {
        let c = &self.e.cfg;
        let cambiar = |v: &mut Self, cx: &mut Cx, f: &dyn Fn(&mut crate::config::Config)| {
            v.hacer(cx, |e| {
                f(&mut e.cfg);
                e.cambio();
            })
        };
        let distinto = self.e.motor.as_ref().is_some_and(|m| (m.cfg.ancho, m.cfg.alto, m.cfg.fps) != (c.ancho, c.alto, c.fps));
        let video = columna(300.)
            .child(rotulo("Imagen"))
            .child(fila().children([(1280, 720), (1920, 1080), (2560, 1440)].map(|(w, h)| {
                opcion(("res", w as usize), format!("{h}p"), c.ancho == w && c.alto == h)
                    .on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| (c.ancho, c.alto) = (w, h))))
            })))
            .child(fila().children([25, 30, 50, 60].map(|f| {
                opcion(("fps", f as usize), format!("{f} fps"), c.fps == f).on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| c.fps = f)))
            })))
            .when(distinto, |d| d.child(div().text_color(rgb(0xffbd2e)).child("La imagen cambia al cerrar y volver a abrir ADV Studio.")))
            .child(rotulo("Calidad al grabar y transmitir"))
            .child(fila().children([2500, 4000, 6000, 9000].map(|k| {
                opcion(("kbps", k as usize), format!("{k}"), c.video_kbps == k)
                    .on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| c.video_kbps = k)))
            })))
            .child(
                fila()
                    .child(opcion("cpu", "Procesador", !c.gpu).on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| c.gpu = false))))
                    .child(opcion("gpu", "Tarjeta gráfica", c.gpu).on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| c.gpu = true)))),
            );
        let servidor = self.texto(&self.campos.servidor, cx);
        let transmitir = columna(330.)
            .child(rotulo("Transmisión"))
            .child(fila().children(SERVIDORES.map(|(n, s)| {
                opcion(n, n, servidor == s).on_click(cx.listener(move |v, _, _, cx| {
                    v.campos.servidor.update(cx, |c, cx| c.poner(s, cx));
                    cx.notify();
                }))
            })))
            .child(self.campos.servidor.clone())
            .child(self.campos.clave.clone())
            .child(fila().child(boton("guardar-transmision", Tono::Claro).child("Guardar transmisión").on_click(cx.listener(
                move |v, _, _, cx| {
                    let (s, k) = (v.texto(&v.campos.servidor, cx), v.texto(&v.campos.clave, cx));
                    v.e.avisar("Ajustes de transmisión guardados", false);
                    cambiar(v, cx, &|c| (c.servidor, c.clave) = (s.trim().into(), k.trim().into()));
                },
            ))));
        let grabar = columna(260.)
            .child(rotulo("Carpeta de las grabaciones"))
            .child(c.carpeta.display().to_string())
            .child(fila().child(boton("carpeta", Tono::Vidrio).child("Cambiar carpeta").on_click(cx.listener(move |v, _, _, cx| {
                v.elegir_archivo(true, cx, move |v, r, cx| cambiar(v, cx, &|c| c.carpeta = r.clone()))
            }))))
            .child(rotulo("Atajos").pt_2())
            .child(div().text_color(gris()).child("Espacio: transición. Enter: corte. Ctrl+R: grabar. Ctrl+1 a 8: overlays. Ctrl+L: título. Ctrl+B: Biblia."))
            .children(self.e.motor.as_ref().map(|m| rotulo(format!("Motor OBS {}", m.version))));
        div().flex().flex_wrap().gap_5().child(video).child(transmitir).child(grabar)
    }

    // -- confirmaciones ----------------------------------------------------------------------------------

    fn hoja_fin(&self, cx: &mut Cx) -> Div {
        fila()
            .child(boton("si-terminar", Tono::Rojo).child("Terminar transmisión").on_click(cx.listener(|v, _, _, cx| {
                v.hacer(cx, Estudio::parar_transmision);
                v.cerrar_hoja(cx);
            })))
            .child(boton("no-terminar", Tono::Vidrio).child("Seguir al aire").on_click(cx.listener(|v, _, _, cx| v.cerrar_hoja(cx))))
    }

    fn hoja_salir(&self, cx: &mut Cx) -> Div {
        fila()
            .child(boton("si-salir", Tono::Rojo).child("Terminar todo y salir").on_click(cx.listener(|v, _, _, cx| {
                v.apagar(); // espera a que el archivo quede bien cerrado
                cx.quit();
            })))
            .child(boton("no-salir", Tono::Vidrio).child("Seguir").on_click(cx.listener(|v, _, _, cx| v.cerrar_hoja(cx))))
    }
}
