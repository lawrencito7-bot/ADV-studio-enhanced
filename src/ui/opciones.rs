//! Las opciones de un input: dónde va, su configuración, sus filtros y sus efectos de audio.

use super::hojas::{columna, fila, opcion};
use super::*;
use crate::estudio::{EFECTOS_AUDIO, Entrada, Objetivo};
use crate::propiedades::{Clase, Propiedad, ajustar_numero, color_de_hex, hex_de_color};
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pestana {
    Lugar,
    Opciones,
    Filtros,
    Audio,
}

/// Las opciones que se están viendo, tal como las describió el motor.
pub(super) struct Panel {
    de: Objetivo,
    props: Vec<Propiedad>,
    valores: Value,
    campos: HashMap<String, Entity<Campo>>,
    /// La lista desplegada, si hay una.
    abierta: Option<String>,
}

const MUCHAS: usize = 5;
const COLORES: [&str; 12] =
    ["#ffffff", "#f8f4ec", "#98989d", "#17130a", "#0c0e14", "#000000", "#e8b04a", "#ff453a", "#8a4b1f", "#32d074", "#3b82f6", "#a855f7"];

fn huella(t: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    t.hash(&mut h);
    h.finish()
}

/// Las opciones sin transparencia a veces vienen con esa parte en cero.
fn hex(v: &Value, alfa: bool) -> String {
    let c = v.as_u64().unwrap_or(0xFFFF_FFFF) as u32;
    hex_de_color(if alfa { c } else { c | 0xFF00_0000 })
}

fn aplanar(v: &[Propiedad]) -> Vec<&Propiedad> {
    v.iter().flat_map(|p| if let Clase::Grupo(g) = &p.clase { [vec![p], aplanar(g)].concat() } else { vec![p] }).collect()
}

impl Ventana {
    /// Deslizador horizontal. `f` recibe de 0 a 1 mientras se arrastra.
    pub(super) fn deslizador(&self, id: &str, parte: f32, cx: &mut Cx, f: impl Fn(&mut Self, f32, &mut Cx) + 'static) -> Stateful<Div> {
        let (p, f, parte): (_, AlArrastrar, _) = (Pista::Libre(huella(id)), Rc::new(f), parte.clamp(0., 1.));
        div()
            .id(SharedString::from(id.to_string()))
            .flex_1()
            .min_w(px(80.))
            .h(px(24.))
            .relative()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |v, e, _, cx| {
                    v.al_arrastrar = Some(f.clone());
                    v.agarrar(p, e, cx);
                }),
            )
            .child(self.marcar_pista(p).absolute().size_full())
            .child(div().absolute().top(px(10.)).w_full().h(px(4.)).rounded(px(2.)).bg(blanco(0.2)))
            .child(div().absolute().top(px(10.)).w(gpui::relative(parte)).h(px(4.)).rounded(px(2.)).bg(blanco(0.9)))
            .child(div().absolute().top(px(4.)).left(gpui::relative(parte)).ml(px(-8.)).size(px(16.)).rounded(px(6.)).bg(blanco(1.)))
    }

    // -- cargar y cambiar ------------------------------------------------------------------------

    pub(super) fn cargar_panel(&mut self, de: Objetivo, cx: &mut Cx) {
        let (props, valores) = self.e.propiedades(de);
        let abierta = self.panel.take().filter(|p| p.de == de).and_then(|p| p.abierta);
        let mut campos = HashMap::new();
        for p in aplanar(&props) {
            let v = &valores[&p.nombre];
            let x = match &p.clase {
                Clase::Texto { .. } | Clase::Ruta { .. } => v.as_str().unwrap_or_default().to_string(),
                Clase::Color { alfa } => hex(v, *alfa),
                _ => continue,
            };
            let oculto = matches!(p.clase, Clase::Texto { clave: true, .. });
            campos.insert(
                p.nombre.clone(),
                cx.new(|cx| {
                    let mut c = Campo::nuevo("", oculto, cx);
                    c.poner(&x, cx);
                    c
                }),
            );
        }
        self.panel = Some(Panel { de, props, valores, campos, abierta });
        cx.notify();
    }

    /// `recargar`: el cambio puede mostrar u ocultar otras opciones.
    fn cambiar_opcion(&mut self, n: &str, v: Value, recargar: bool, cx: &mut Cx) {
        let Some(p) = &mut self.panel else { return };
        let de = p.de;
        p.valores[n] = v.clone();
        self.hacer(cx, |e| e.poner_propiedad(de, &json!({n: v})));
        if recargar {
            self.cargar_panel(de, cx);
        }
    }

    // -- dibujar las opciones ------------------------------------------------------------------------

    pub(super) fn panel(&self, de: Objetivo, cx: &mut Cx) -> Div {
        let d = div().flex().flex_col().gap_3().max_w(px(760.));
        if let Objetivo::Input(u) = de
            && let Some(origen) = self.e.origen_wifi(u)
        {
            let puerto = self.e.entrada(u).and_then(|e| e.ajustes()["port"].as_u64()).unwrap_or(6980);
            let ip = crate::remoto::mi_ip().map_or("?".into(), |ip| ip.to_string());
            return d.child(tf!("En la consola o en la otra PC escribe esta dirección: {}   Puerto: {}", ip, puerto)).child(
                div().text_color(gris()).child(match origen {
                    Some(o) => tf!("Recibiendo audio de {}", o),
                    None => t("Todavía no llega audio").into(),
                }),
            );
        }
        match self.panel.as_ref().filter(|p| p.de == de) {
            Some(p) if !p.props.is_empty() => d.children(p.props.iter().map(|x| self.propiedad(p, x, cx)).collect::<Vec<_>>()),
            _ => d.text_color(gris()).child(t("No tiene nada que configurar.")),
        }
    }

    fn propiedad(&self, panel: &Panel, p: &Propiedad, cx: &mut Cx) -> Div {
        let (n, v) = (p.nombre.clone(), &panel.valores[&p.nombre]);
        let nombre = || div().w(px(220.)).flex_none().text_color(gris()).child(p.texto.clone());
        let linea = || div().flex().items_center().gap_3();
        let d = match &p.clase {
            Clase::Grupo(g) => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(rotulo(p.texto.clone()).pt_1())
                .children(g.iter().map(|x| self.propiedad(panel, x, cx)).collect::<Vec<_>>()),
            Clase::Si => {
                let si = v == true;
                linea().child(nombre()).child(
                    opcion(SharedString::from(format!("si-{n}")), if si { t("Sí") } else { t("No") }, si)
                        .on_click(cx.listener(move |v, _, _, cx| v.cambiar_opcion(&n, (!si).into(), true, cx))),
                )
            }
            Clase::Numero { min, max, paso, unidad, entero } => {
                let (min, max, paso, entero) = (*min, *max, *paso, *entero);
                let x = v.as_f64().unwrap_or(min);
                let parte = if max > min { ((x - min) / (max - min)) as f32 } else { 0. };
                let escrito = if entero || paso >= 1. {
                    format!("{x:.0}")
                } else if paso >= 0.1 {
                    format!("{x:.1}")
                } else {
                    format!("{x:.2}")
                };
                let (n2, n3) = (n.clone(), n.clone());
                let paso_de = move |v: &mut Self, d: f64, cx: &mut Cx| {
                    let x = v.panel.as_ref().and_then(|p| p.valores[&n3].as_f64()).unwrap_or(min);
                    v.cambiar_opcion(&n3, ajustar_numero(x + d, min, max, paso, entero), false, cx);
                };
                let (a, b) = (paso_de.clone(), paso_de);
                let chico = |id: String, x: &'static str| boton(SharedString::from(id), Tono::Vidrio).size(px(28.)).px_0().child(x);
                linea()
                    .child(nombre())
                    .child(self.deslizador(&format!("prop-{n}"), parte, cx, move |v, k, cx| {
                        v.cambiar_opcion(&n2, ajustar_numero(min + f64::from(k) * (max - min), min, max, paso, entero), false, cx)
                    }))
                    .child(chico(format!("menos-{n}"), "−").on_click(cx.listener(move |v, _, _, cx| a(v, -paso, cx))))
                    .child(div().w(px(84.)).flex_none().text_center().font_weight(FontWeight::SEMIBOLD).child(format!("{escrito}{unidad}")))
                    .child(chico(format!("mas-{n}"), "+").on_click(cx.listener(move |v, _, _, cx| b(v, paso, cx))))
            }
            Clase::Texto { renglones, .. } => {
                let aplicar = self.aplicar_campo(&n, cx, |x| x.into());
                let nuevo = renglones.then(|| panel.campos.get(&n).map(|c| self.boton_renglon(c, cx))).flatten();
                linea()
                    .child(nombre())
                    .children(panel.campos.get(&n).map(|c| div().flex_1().min_w_0().child(c.clone())))
                    .children(nuevo)
                    .child(aplicar)
            }
            Clase::Nota => div().text_color(gris()).text_size(px(12.)).child(p.texto.clone()),
            Clase::Ruta { carpeta } => {
                let (carpeta, n2) = (*carpeta, n.clone());
                linea().child(nombre()).children(panel.campos.get(&n).map(|c| div().flex_1().min_w_0().child(c.clone()))).child(
                    boton(SharedString::from(format!("ruta-{n}")), Tono::Vidrio).child(t("Elegir")).on_click(cx.listener(
                        move |v, _, _, cx| {
                            let n = n2.clone();
                            v.elegir_archivo(carpeta, cx, move |v, r, cx| v.cambiar_opcion(&n, r.to_string_lossy().into(), true, cx))
                        },
                    )),
                )
            }
            Clase::Lista(l) => {
                let actual = l.iter().find(|x| x.1 == *v);
                let abierta = panel.abierta.as_ref() == Some(&n);
                let elegir = |(i, (texto, valor, si)): (usize, &(String, Value, bool)), cx: &mut Cx| {
                    let (n, valor, elegido, si) = (n.clone(), valor.clone(), actual.is_some_and(|a| a.1 == *valor), *si);
                    opcion(
                        SharedString::from(format!("op-{n}-{i}")),
                        if texto.is_empty() { t("Ninguno").into() } else { texto.clone() },
                        elegido,
                    )
                    .h(px(30.))
                    .max_w(px(480.))
                    .when(!si, |b| b.opacity(0.4))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if si {
                            v.panel.iter_mut().for_each(|p| p.abierta = None);
                            v.cambiar_opcion(&n, valor.clone(), true, cx);
                        }
                    }))
                };
                if l.len() <= MUCHAS || abierta {
                    let n2 = n.clone();
                    div().flex().items_start().gap_3().child(nombre().pt_1()).child(
                        fila().flex_1().min_w_0().children(l.iter().enumerate().map(|x| elegir(x, cx)).collect::<Vec<_>>()).when(
                            abierta,
                            |d| {
                                d.child(redondo(SharedString::from(format!("cerrar-{n2}")), "arriba", t("Cerrar")).size(px(30.)).on_click(
                                    cx.listener(|v, _, _, cx| {
                                        v.panel.iter_mut().for_each(|p| p.abierta = None);
                                        cx.notify();
                                    }),
                                ))
                            },
                        ),
                    )
                } else {
                    let n2 = n.clone();
                    linea().child(nombre()).child(
                        boton(SharedString::from(format!("abrir-{n}")), Tono::Vidrio)
                            .max_w(px(480.))
                            .child(div().truncate().child(actual.map_or(t("Elegir").into(), |a| a.0.clone())))
                            .child(icono("flecha", gris()))
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.panel.iter_mut().for_each(|p| p.abierta = Some(n2.clone()));
                                cx.notify();
                            })),
                    )
                }
            }
            Clase::Color { alfa } => {
                let hex = hex(v, *alfa);
                let n2 = n.clone();
                let aplicar = self.aplicar_campo(&n, cx, |x| color_de_hex(x).map_or(Value::Null, Into::into));
                div().flex().items_start().gap_3().child(nombre().pt_1()).child(
                    fila()
                        .flex_1()
                        .min_w_0()
                        .child(self.colores(&n, &hex, cx, move |v, c, cx| {
                            v.cambiar_opcion(&n2, color_de_hex(c).unwrap_or(0xFFFF_FFFF).into(), true, cx)
                        }))
                        .children(panel.campos.get(&n).map(|c| div().w(px(110.)).child(c.clone())))
                        .child(aplicar),
                )
            }
            Clase::Letra => {
                let (v, tam, abierta) = (v.clone(), v["size"].as_u64().unwrap_or(48), panel.abierta.as_ref() == Some(&n));
                let con = |k: &str, x: Value| {
                    let mut v = v.clone();
                    v[k] = x;
                    v
                };
                let paso = |id: &str, x: &'static str, t: u64, cx: &mut Cx| {
                    let (n, v) = (n.clone(), con("size", t.clamp(8, 400).into()));
                    boton(SharedString::from(format!("{id}-{n}")), Tono::Vidrio)
                        .size(px(28.))
                        .px_0()
                        .child(x)
                        .on_click(cx.listener(move |w, _, _, cx| w.cambiar_opcion(&n, v.clone(), true, cx)))
                };
                let n2 = n.clone();
                let arriba = linea()
                    .child(nombre())
                    .child(
                        boton(SharedString::from(format!("letra-{n}")), Tono::Vidrio)
                            .child(v["face"].as_str().unwrap_or("Segoe UI").to_string())
                            .child(icono("flecha", gris()))
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.letras = v.e.letras();
                                v.panel.iter_mut().for_each(|p| p.abierta = (!abierta).then(|| n2.clone()));
                                cx.notify();
                            })),
                    )
                    .child(paso("letra-menos", "−", tam.saturating_sub(4), cx))
                    .child(format!("{tam}"))
                    .child(paso("letra-mas", "+", tam + 4, cx))
                    .children([(1, t("Negrita")), (2, t("Cursiva"))].map(|(bit, x)| {
                        let puestas = v["flags"].as_u64().unwrap_or_default();
                        let (n, v) = (n.clone(), con("flags", (puestas ^ bit).into()));
                        opcion(SharedString::from(format!("{x}-{n}")), x, puestas & bit != 0)
                            .h(px(28.))
                            .on_click(cx.listener(move |w, _, _, cx| w.cambiar_opcion(&n, v.clone(), true, cx)))
                    }));
                let familias = abierta.then(|| {
                    div().id("familias").max_h(px(150.)).overflow_y_scroll().child(fila().gap_1().children(
                        self.letras.iter().enumerate().map(|(i, f)| {
                            let (n, v) = (n.clone(), con("face", f.clone().into()));
                            boton(("familia-op", i), Tono::Vidrio).h(px(26.)).child(f.clone()).on_click(cx.listener(move |w, _, _, cx| {
                                w.panel.iter_mut().for_each(|p| p.abierta = None);
                                w.cambiar_opcion(&n, v.clone(), true, cx);
                            }))
                        }),
                    ))
                });
                div().flex().flex_col().gap_2().child(arriba).children(familias)
            }
            Clase::Boton => {
                let n2 = n.clone();
                linea().child(boton(SharedString::from(format!("boton-{n}")), Tono::Vidrio).child(p.texto.clone()).on_click(cx.listener(
                    move |v, _, _, cx| {
                        let Some(de) = v.panel.as_ref().map(|p| p.de) else { return };
                        v.hacer(cx, |e| e.apretar(de, &n2));
                        v.cargar_panel(de, cx);
                    },
                )))
            }
        };
        d.when(!p.activa, |d| d.opacity(0.45))
    }

    /// Agrega un salto de línea donde está el cursor.
    pub(super) fn boton_renglon(&self, c: &Entity<Campo>, cx: &mut Cx) -> Stateful<Div> {
        let c = c.clone();
        boton("renglon", Tono::Vidrio)
            .child(t("Otro renglón"))
            .on_click(cx.listener(move |_, _, w, cx| c.update(cx, |c, cx| c.renglon_nuevo(w, cx))))
    }

    /// Muestras de color; la elegida lleva aro.
    pub(super) fn colores(
        &self,
        id: &str,
        actual: &str,
        cx: &mut Cx,
        f: impl Fn(&mut Self, &'static str, &mut Cx) + Clone + 'static,
    ) -> Div {
        div().flex().flex_none().flex_wrap().gap(px(5.)).children(COLORES.map(|c| {
            let (f, n) = (f.clone(), color_de_hex(c).unwrap_or_default());
            div()
                .id(SharedString::from(format!("{id}{c}")))
                .size(px(26.))
                .rounded_full()
                .border_2()
                .border_color(blanco(if c == actual { 1. } else { 0.25 }))
                .bg(gpui::Rgba { r: (n & 255) as f32 / 255., g: (n >> 8 & 255) as f32 / 255., b: (n >> 16 & 255) as f32 / 255., a: 1. })
                .cursor_pointer()
                .on_click(cx.listener(move |v, _, _, cx| f(v, c, cx)))
        }))
    }

    fn aplicar_campo(&self, n: &str, cx: &mut Cx, f: impl Fn(&str) -> Value + 'static) -> Stateful<Div> {
        let n = n.to_string();
        boton(SharedString::from(format!("aplicar-{n}")), Tono::Vidrio).child(t("Aplicar")).on_click(cx.listener(move |v, _, _, cx| {
            let Some(x) = v.panel.as_ref().and_then(|p| p.campos.get(&n)).map(|c| f(&c.read(cx).texto())) else { return };
            if x.is_null() {
                v.e.avisar(t("Ese color no se entiende. Ejemplo: #ff8800"), true);
                return cx.notify();
            }
            v.cambiar_opcion(&n, x, true, cx);
        }))
    }

    // -- pestañas de la hoja de un input ------------------------------------------------------------------

    pub(super) fn ver_pestana(&mut self, uid: u32, p: Pestana, cx: &mut Cx) {
        self.pestana = p;
        self.panel = None;
        if p == Pestana::Opciones {
            self.cargar_panel(Objetivo::Input(uid), cx);
        }
        cx.notify();
    }

    pub(super) fn pestanas(&self, e: &Entrada, cx: &mut Cx) -> Div {
        let uid = e.uid;
        let v = [
            (Pestana::Lugar, t("Colocar"), true),
            (Pestana::Opciones, t("Opciones"), true),
            (Pestana::Filtros, t("Filtros"), true),
            (Pestana::Audio, t("Audio"), e.con_audio),
        ];
        fila().gap_1().children(v.into_iter().filter(|x| x.2).map(|(p, n, _)| {
            boton(n, if self.pestana == p { Tono::Claro } else { Tono::Vidrio })
                .child(n)
                .on_click(cx.listener(move |v, _, _, cx| v.ver_pestana(uid, p, cx)))
        }))
    }

    pub(super) fn filtros(&self, e: &Entrada, cx: &mut Cx) -> Div {
        let uid = e.uid;
        let abierto = self.panel.as_ref().and_then(|p| if let Objetivo::Filtro(u, n) = p.de { (u == uid).then_some(n) } else { None });
        let puestos = e.filtros.iter().enumerate().map(|(n, f)| {
            let si = f.encendido;
            let nombre = f
                .nombre
                .strip_prefix("adv:")
                .and_then(|c| EFECTOS_AUDIO.iter().find(|e| e.clave == c))
                .map_or(f.nombre.clone(), |e| t(e.nombre).into());
            div()
                .id(("filtro", n))
                .flex()
                .items_center()
                .gap(px(5.))
                .p(px(5.))
                .pl_2()
                .rounded(px(14.))
                .cursor_pointer()
                .when(abierto == Some(n), |d| d.bg(blanco(0.2)))
                .hover(|s| s.bg(blanco(0.13)))
                .child(
                    div().flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).when(!si, |d| d.text_color(gris())).child(nombre),
                )
                .child(redondo(("filtro-si", n), if si { "ojo" } else { "ojo-no" }, t("Encender o apagar")).size(px(28.)).on_click(
                    cx.listener(move |v, _, _, cx| {
                        cx.stop_propagation();
                        v.hacer(cx, |e| e.encender_filtro(uid, n, !si))
                    }),
                ))
                .child(redondo(("filtro-sube", n), "arriba", t("Aplicar antes")).size(px(28.)).on_click(cx.listener(move |v, _, _, cx| {
                    cx.stop_propagation();
                    v.panel = None;
                    v.hacer(cx, |e| e.subir_filtro(uid, n))
                })))
                .child(redondo(("filtro-fuera", n), "cerrar", t("Quitar")).size(px(28.)).on_click(cx.listener(move |v, _, _, cx| {
                    cx.stop_propagation();
                    v.panel = None;
                    v.hacer(cx, |e| e.quitar_filtro(uid, n))
                })))
                .on_click(cx.listener(move |v, _, _, cx| v.cargar_panel(Objetivo::Filtro(uid, n), cx)))
        });
        let izquierda = columna(300.)
            .child(rotulo(t("Puestos")))
            .when(e.filtros.is_empty(), |d| d.child(div().text_color(gris()).child(t("Sin filtros. Elige uno de la lista."))))
            .children(puestos.collect::<Vec<_>>())
            .when(abierto.is_some(), |d| {
                d.child(fila().child(
                    boton("otro-filtro", Tono::Vidrio).child(icono("mas", blanco(0.9))).child(t("Agregar otro")).on_click(cx.listener(
                        |v, _, _, cx| {
                            v.panel = None;
                            cx.notify();
                        },
                    )),
                ))
            });
        let derecha = match abierto {
            Some(n) => self.panel(Objetivo::Filtro(uid, n), cx),
            None => div().flex().flex_col().gap_2().child(rotulo(t("Agregar"))).child(
                fila().children(
                    self.e
                        .filtros_posibles(uid)
                        .into_iter()
                        .enumerate()
                        .map(|(i, (tipo, nombre))| {
                            boton(("nuevo-filtro", i), Tono::Vidrio).child(nombre.clone()).on_click(cx.listener(move |v, _, _, cx| {
                                let mut n = None;
                                v.hacer(cx, |e| n = e.agregar_filtro(uid, &tipo, &nombre));
                                if let Some(n) = n {
                                    v.cargar_panel(Objetivo::Filtro(uid, n), cx);
                                }
                            }))
                        })
                        .collect::<Vec<_>>(),
                ),
            ),
        };
        div().flex().gap_5().child(izquierda).child(div().flex_1().min_w_0().child(derecha))
    }

    /// Los efectos de siempre, a un toque.
    pub(super) fn efectos(&self, e: &Entrada, cx: &mut Cx) -> Div {
        let uid = e.uid;
        let interruptores = columna(250.).child(rotulo(t("Efectos"))).child(fila().children(
            EFECTOS_AUDIO.iter().filter(|x| !["eq", "delay", "duck"].contains(&x.clave)).map(|x| {
                opcion(x.clave, t(x.nombre), self.e.efecto_si(uid, x.clave))
                    .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.alternar_efecto(uid, x.clave))))
            }),
        ));
        let barra = |clave: &'static str, k: &'static str, n: &'static str, (min, max): (f32, f32), u: &str, cx: &mut Cx| {
            let x = if self.e.efecto_si(uid, clave) { self.e.ajuste_efecto(uid, clave, k) } else { 0. };
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().w(px(64.)).flex_none().text_color(gris()).child(n))
                .child(self.deslizador(&format!("{clave}-{k}-{uid}"), (x - min) / (max - min), cx, move |v, p, cx| {
                    v.hacer(cx, |e| e.poner_efecto(uid, clave, k, min + p * (max - min)))
                }))
                .child(div().w(px(64.)).flex_none().text_right().child(format!("{x:.0} {u}")))
        };
        let tono = columna(320.)
            .child(
                div().flex().items_center().justify_between().child(rotulo(t("Ecualizador"))).child(
                    opcion("eq", if self.e.efecto_si(uid, "eq") { t("Sí") } else { t("No") }, self.e.efecto_si(uid, "eq"))
                        .h(px(26.))
                        .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.alternar_efecto(uid, "eq")))),
                ),
            )
            .child(barra("eq", "low", t("Graves"), (-20., 20.), "dB", cx))
            .child(barra("eq", "mid", t("Medios"), (-20., 20.), "dB", cx))
            .child(barra("eq", "high", t("Agudos"), (-20., 20.), "dB", cx))
            .child(rotulo(t("Retraso para cuadrar con el video")).pt_1())
            .child(barra("delay", "delay_ms", t("Retraso"), (0., 1000.), "ms", cx));
        let quien = self.e.baja_con(uid);
        let otros: Vec<_> = self.e.entradas.iter().filter(|x| x.audio && x.uid != uid).map(|x| (x.uid, x.nombre.clone())).collect();
        let bajar = columna(260.)
            .child(rotulo(t("Bajar este canal cuando suene")))
            .child(
                fila()
                    .child(
                        opcion("nadie", t("Ninguno"), quien.is_none())
                            .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.bajar_con(uid, None)))),
                    )
                    .children(otros.into_iter().map(|(u, n)| {
                        opcion(("baja", u), n, quien == Some(u))
                            .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.bajar_con(uid, Some(u)))))
                    })),
            )
            .child(div().text_color(gris()).text_size(px(12.)).child(t("Útil para la música: baja sola cuando alguien habla.")));
        div().flex().flex_wrap().gap_5().child(interruptores).child(tono).child(bajar)
    }
}
