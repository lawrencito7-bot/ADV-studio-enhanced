//! Los ajustes, por secciones.

use super::hojas::{SERVIDORES, columna, fila, opcion};
use super::ventanas::{CANTIDADES, Que, cantidad};
use super::*;
use crate::actualizar;
use crate::config::Config;
use crate::idioma;
use serde_json::json;
use std::path::Path;

pub(super) const SECCIONES: [(&str, &str); 9] = [
    ("Imagen y calidad", "pantalla"),
    ("Transmisión", "antena"),
    ("Grabación y clips", "clip"),
    ("Voz", "mic"),
    ("Celular", "celular"),
    ("Pantallas", "cuadricula"),
    ("Atajos", "teclado"),
    ("Preajustes", "guardar"),
    ("Acerca de", "ajustes"),
];
pub(super) const GRABACION: usize = 2;
pub(super) const VOZ: usize = 3;

/// En qué va la búsqueda de una versión nueva.
#[derive(Default)]
pub(super) enum Version {
    #[default]
    Nada,
    Buscando,
    AlDia,
    Nueva(actualizar::Version),
    Bajando(Arc<std::sync::atomic::AtomicU32>),
}

fn cambiar(v: &mut Ventana, cx: &mut Cx, f: &dyn Fn(&mut Config)) {
    v.hacer(cx, |e| {
        f(&mut e.cfg);
        e.cambio();
    });
}

fn nota(x: &'static str) -> Div {
    div().max_w(px(560.)).text_color(gris()).text_size(px(12.)).child(x)
}

impl Ventana {
    pub(super) fn abrir_ajustes(&mut self, n: usize, cx: &mut Cx) {
        self.ajuste = n;
        self.capturando = None;
        self.abrir_hoja(Hoja::Ajustes, cx);
    }

    pub(super) fn hoja_ajustes(&self, cx: &mut Cx) -> Div {
        let lista = columna(190.).gap_1().children(SECCIONES.into_iter().enumerate().map(|(i, (n, ic))| {
            div()
                .id(("ajuste", i))
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py(px(7.))
                .rounded(px(12.))
                .cursor_pointer()
                .font_weight(FontWeight::SEMIBOLD)
                .when(i == self.ajuste, |d| d.bg(blanco(0.2)))
                .hover(|s| s.bg(blanco(0.13)))
                .child(icono(ic, blanco(0.8)))
                .child(t(n))
                .on_click(cx.listener(move |v, _, _, cx| v.abrir_ajustes(i, cx)))
        }));
        let dentro = match self.ajuste {
            0 => self.aj_imagen(cx),
            1 => self.aj_transmision(cx),
            GRABACION => self.aj_grabacion(cx),
            VOZ => self.aj_voz(cx),
            4 => self.aj_celular(cx),
            5 => self.aj_pantallas(cx),
            6 => self.aj_atajos(cx),
            7 => self.aj_preajustes(cx),
            _ => self.aj_acerca(cx),
        };
        div().flex().gap_5().child(lista).child(div().flex_1().min_w_0().child(dentro))
    }

    fn aj_imagen(&self, cx: &mut Cx) -> Div {
        let c = &self.e.cfg;
        let distinto = self.e.motor.as_ref().is_some_and(|m| (m.cfg.ancho, m.cfg.alto, m.cfg.fps) != (c.ancho, c.alto, c.fps));
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(rotulo(t("Tamaño")))
            .child(fila().children([(1280, 720), (1920, 1080), (2560, 1440)].map(|(w, h)| {
                opcion(("res", w as usize), format!("{h}p"), c.ancho == w && c.alto == h)
                    .on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| (c.ancho, c.alto) = (w, h))))
            })))
            .child(rotulo(t("Cuadros por segundo")))
            .child(fila().children([25, 30, 50, 60].map(|f| {
                opcion(("fps", f as usize), format!("{f}"), c.fps == f)
                    .on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| c.fps = f)))
            })))
            .when(distinto, |d| {
                d.child(div().text_color(rgb(0xffbd2e)).child(t("La imagen cambia al cerrar y volver a abrir ADV Studio.")))
            })
            .child(rotulo(t("Calidad al grabar y transmitir (kbps)")))
            .child(fila().children([2500, 4000, 6000, 9000, 15_000].map(|k| {
                opcion(("kbps", k as usize), format!("{k}"), c.video_kbps == k)
                    .on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| c.video_kbps = k)))
            })))
            .child(nota(t("Para YouTube: 4000 en 720p y 6000 en 1080p. Necesitas que tu internet suba al menos el doble.")))
            .child(rotulo(t("Quién hace el trabajo")))
            .child(
                fila()
                    .child(
                        opcion("cpu", t("Procesador"), !c.gpu).on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| c.gpu = false))),
                    )
                    .child(
                        opcion("gpu", t("Tarjeta gráfica"), c.gpu)
                            .on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| c.gpu = true))),
                    ),
            )
            .when(!c.gpu, |d| {
                let ahora = c.otro("x264_preset").as_str().unwrap_or("veryfast").to_string();
                let modos = [("veryfast", t("Mejor imagen")), ("superfast", t("Trabaja menos")), ("ultrafast", t("Lo mínimo"))];
                d.child(rotulo(t("Esfuerzo del procesador"))).child(fila().children(modos.map(|(k, n)| {
                    opcion(k, n, ahora == k)
                        .on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| c.poner_otro("x264_preset", k.into()))))
                })))
            })
            .child(rotulo(t("Calidad del sonido (kbps)")))
            .child(fila().children([128, 160, 192, 256, 320].map(|k| {
                opcion(("audio-kbps", k as usize), format!("{k}"), c.audio_kbps == k)
                    .on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| c.audio_kbps = k)))
            })))
    }

    fn aj_transmision(&self, cx: &mut Cx) -> Div {
        let dos = self.e.cfg.otro("stream2_on") == true;
        // Servidores conocidos, dirección y clave de uno de los dos destinos.
        let destino = |n: usize, servidor: &Entity<Campo>, clave: &Entity<Campo>, cx: &mut Cx| {
            let actual = self.texto(servidor, cx);
            columna(400.)
                .child(rotulo(if n == 0 { t("Dónde transmites") } else { t("Segundo destino") }))
                .child(fila().children(SERVIDORES.iter().enumerate().map(|(i, (nombre, s))| {
                    let campo = servidor.clone();
                    opcion(("servidor", n * 10 + i), *nombre, actual == *s).on_click(cx.listener(move |_, _, _, cx| {
                        campo.update(cx, |c, cx| c.poner(s, cx));
                        cx.notify();
                    }))
                })))
                .child(servidor.clone())
                .child(rotulo(t("Clave de transmisión")))
                .child(clave.clone())
        };
        let uno = destino(0, &self.campos.servidor, &self.campos.clave, cx);
        let otro = dos.then(|| destino(1, &self.campos.servidor2, &self.campos.clave2, cx));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().flex().flex_wrap().gap_5().child(uno).children(otro))
            .child(
                fila()
                    .child(boton("guardar-transmision", Tono::Claro).child(t("Guardar")).on_click(cx.listener(move |v, _, _, cx| {
                        let x = |c: &Entity<Campo>, cx: &App| c.read(cx).texto().trim().to_string();
                        let c = &v.campos;
                        let (s, k, s2, k2) = (x(&c.servidor, cx), x(&c.clave, cx), x(&c.servidor2, cx), x(&c.clave2, cx));
                        v.e.avisar(t("Ajustes de transmisión guardados"), false);
                        cambiar(v, cx, &|c| {
                            (c.servidor, c.clave) = (s.clone(), k.clone());
                            c.poner_otro("stream2_url", s2.clone().into());
                            c.poner_otro("stream2_key", k2.clone().into());
                        });
                    })))
                    .child(
                        opcion("dos-destinos", t("Transmitir a dos lugares a la vez"), dos)
                            .on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| c.poner_otro("stream2_on", (!dos).into())))),
                    ),
            )
            .child(nota(t("La clave se guarda en esta computadora. No la compartas: con ella cualquiera puede transmitir en tu canal.")))
            .when(dos, |d| d.child(nota(t("Con dos destinos tu internet tiene que subir el doble."))))
    }

    fn aj_grabacion(&self, cx: &mut Cx) -> Div {
        let (s, siempre) = (self.e.clip_segundos(), self.e.clips_siempre());
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(rotulo(t("Carpeta de las grabaciones")))
            .child(self.e.cfg.carpeta.display().to_string())
            .child(
                fila()
                    .child(boton("carpeta", Tono::Vidrio).child(t("Cambiar carpeta")).on_click(cx.listener(move |v, _, _, cx| {
                        v.elegir_archivo(true, cx, move |v, r, cx| cambiar(v, cx, &|c| c.carpeta = r.clone()))
                    })))
                    .child(boton("ver-carpeta", Tono::Vidrio).child(t("Abrir carpeta")).on_click(cx.listener(|v, _, _, cx| {
                        let _ = std::fs::create_dir_all(&v.e.cfg.carpeta);
                        cx.open_with_system(&v.e.cfg.carpeta);
                    }))),
            )
            .child(rotulo(t("Cuánto guarda un clip")).pt_2())
            .child(fila().children([15, 30, 60, 120].map(|n| {
                opcion(("segundos", n as usize), tf!("{} segundos", n), s == n).on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.ajustar_clips(n, siempre))))
            })))
            .child(fila().child(opcion("siempre", t("Clips listos aunque no esté grabando"), siempre).on_click(
                cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.ajustar_clips(s, !siempre))),
            )))
            .child(nota(t("Un clip guarda lo que acaba de pasar: presiona el botón después del momento, no antes. Con esta opción encendida la computadora trabaja todo el tiempo.")))
    }

    fn aj_voz(&self, cx: &mut Cx) -> Div {
        let (canal, sens) = (self.e.voz_canal(), self.e.voz_sensibilidad());
        let canales: Vec<_> = self.e.entradas.iter().filter(|e| e.audio).map(|e| (e.uid, e.nombre.clone())).collect();
        let interruptor = |k: &'static str, x: &'static str, cx: &mut Cx| {
            let si = self.e.voz_si(k);
            opcion(k, x, si).on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| c.poner_otro(k, (!si).into()))))
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(rotulo(t("Qué micrófono escucha")))
            .when(canales.is_empty(), |d| d.child(nota(t("Agrega primero un micrófono."))))
            .child(fila().children(canales.into_iter().map(|(u, n)| {
                opcion(("voz-canal", u), n, canal == Some(u)).on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.elegir_voz(u))))
            })))
            .child(rotulo(tf!("Sensibilidad {}", sens)))
            .child(div().w(px(320.)).flex().child(self.deslizador("sensibilidad", sens as f32 / 100., cx, |v, p, cx| {
                v.e.poner_sensibilidad((p * 100.).round() as u32);
                cx.notify();
            })))
            .child(rotulo(t("Qué hace con lo que oye")).pt_1())
            .child(
                fila()
                    .child(interruptor("voice_detect", t("Sugerir versículos"), cx))
                    .child(interruptor("voice_confirm", t("Preguntar antes de mostrarlos"), cx))
                    .child(interruptor("voice_live_subs", t("Subtítulos en vivo"), cx)),
            )
            .child(nota(t("Si apagas «Preguntar antes de mostrarlos», los versículos que se oigan con claridad salen al aire solos.")))
    }

    fn aj_celular(&self, cx: &mut Cx) -> Div {
        let r = self.e.remoto.as_ref();
        let url = r.and_then(|r| r.direccion());
        let datos = columna(380.)
            .child(div().child(t("Cambia escenas, sube el volumen, muestra versículos y guarda clips desde tu celular.")))
            .child(rotulo(t("PIN")))
            .child(div().w(px(180.)).child(self.campos.pin.clone()))
            .child(rotulo(t("Puerto")))
            .child(div().w(px(180.)).child(self.campos.puerto.clone()))
            .child(
                fila()
                    .child(
                        boton("celular-si", if r.is_some() { Tono::Vidrio } else { Tono::Claro })
                            .child(if r.is_some() { t("Aplicar cambios") } else { t("Encender") })
                            .on_click(cx.listener(|v, _, _, cx| {
                                let (pin, puerto) = (v.texto(&v.campos.pin, cx), v.texto(&v.campos.puerto, cx));
                                v.hacer(cx, |e| {
                                    e.cfg.poner_otro("remote_pin", pin.trim().into());
                                    if let Ok(p) = puerto.trim().parse::<u16>() {
                                        e.cfg.poner_otro("remote_port", p.into());
                                    }
                                    e.encender_remoto(true);
                                });
                                let pin = v.e.pin();
                                v.campos.pin.update(cx, |c, cx| c.poner(&pin, cx));
                            })),
                    )
                    .when(r.is_some(), |d| {
                        d.child(
                            boton("celular-no", Tono::Vidrio)
                                .child(t("Apagar"))
                                .on_click(cx.listener(|v, _, _, cx| v.hacer(cx, |e| e.encender_remoto(false)))),
                        )
                    }),
            )
            .child(nota(t("El celular tiene que estar en la misma red WiFi. Si Windows pregunta, permite el acceso en redes privadas.")));
        let codigo = url.map(|u| {
            let q = crate::remoto::qr(&format!("{u}/#{}", r.map_or("", |r| &r.pin)));
            columna(240.)
                .items_center()
                .child(
                    div().size(px(220.)).rounded(px(14.)).overflow_hidden().bg(rgb(0xffffff)).child(
                        canvas(
                            |_, _, _| (),
                            move |b, _, w, _| {
                                let k = b.size.width / q.len().max(1) as f32;
                                for (y, f) in q.iter().enumerate() {
                                    for x in (0..f.len()).filter(|x| f[*x]) {
                                        w.paint_quad(fill(
                                            Bounds::new(
                                                point(b.left() + k * x as f32, b.top() + k * y as f32),
                                                size(k + px(0.4), k + px(0.4)),
                                            ),
                                            rgb(0x000000),
                                        ));
                                    }
                                }
                            },
                        )
                        .size_full(),
                    ),
                )
                .child(div().font_weight(FontWeight::SEMIBOLD).child(u))
                .child(rotulo(t("Escanéalo con la cámara del celular")))
        });
        div().flex().flex_wrap().gap_5().child(datos).children(codigo)
    }

    fn aj_pantallas(&self, cx: &mut Cx) -> Div {
        let (multi, limpia, n) = (self.abierta(Que::Multiview), self.abierta(Que::Limpia), cantidad(&self.e));
        let pantallas = cx.displays();
        let filas = pantallas.iter().enumerate().map(|(i, d)| {
            let (id, t2) = (d.id(), d.bounds().size);
            fila()
                .child(div().w(px(220.)).child(tf!("Pantalla {}  ({} × {})", i + 1, f32::from(t2.width), f32::from(t2.height))))
                .child(
                    boton(("limpia", i), Tono::Vidrio)
                        .child(t("Salida limpia"))
                        .on_click(cx.listener(move |v, _, _, cx| v.abrir_ventana(Que::Limpia, Some(id), cx))),
                )
                .child(
                    boton(("multi", i), Tono::Vidrio)
                        .child("Multiview")
                        .on_click(cx.listener(move |v, _, _, cx| v.abrir_ventana(Que::Multiview, Some(id), cx))),
                )
        });
        let filas: Vec<_> = filas.collect();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(rotulo(t("Abrir a pantalla completa")))
            .children(filas)
            .child(nota(t("La salida limpia muestra solo lo que está al aire: úsala en el proyector. Con Esc se cierra.")))
            .child(
                fila()
                    .child(
                        boton("limpia-ventana", Tono::Vidrio)
                            .child(t("Salida limpia en una ventana"))
                            .on_click(cx.listener(|v, _, _, cx| v.abrir_ventana(Que::Limpia, None, cx))),
                    )
                    .child(
                        boton("multi-ventana", Tono::Vidrio)
                            .child(t("Multiview en una ventana"))
                            .on_click(cx.listener(|v, _, _, cx| v.abrir_ventana(Que::Multiview, None, cx))),
                    )
                    .when(limpia, |d| {
                        d.child(
                            boton("cerrar-limpia", Tono::Rojo)
                                .child(t("Cerrar salida limpia"))
                                .on_click(cx.listener(|v, _, _, cx| v.cerrar_ventana(Que::Limpia, cx))),
                        )
                    })
                    .when(multi, |d| {
                        d.child(
                            boton("cerrar-multi", Tono::Rojo)
                                .child(t("Cerrar Multiview"))
                                .on_click(cx.listener(|v, _, _, cx| v.cerrar_ventana(Que::Multiview, cx))),
                        )
                    }),
            )
            .child(rotulo(t("Cuadros del Multiview")).pt_2())
            .child(fila().children(CANTIDADES.map(|c| {
                opcion(("cuadros", c), format!("{c}"), n == c)
                    .on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|x| x.poner_otro("mv_count", c.into()))))
            })))
    }

    fn aj_atajos(&self, cx: &mut Cx) -> Div {
        let v = self.e.cfg.otro("shortcuts");
        let una = |(k, n, _): (&'static str, &'static str, &'static str)| {
            let (espera, tecla) = (self.capturando == Some(k), atajos::tecla(v, k));
            let n = match k.strip_prefix("overlay") {
                Some(i) => tf!("Overlay {}", i),
                None => t(n).into(),
            };
            div().w(px(330.)).flex().items_center().gap_2().child(div().flex_1().child(n)).child(
                boton(k, if espera { Tono::Claro } else { Tono::Vidrio })
                    .h(px(28.))
                    .min_w(px(110.))
                    .child(if espera {
                        t("Presiona la tecla").to_string()
                    } else if tecla.is_empty() {
                        "—".into()
                    } else {
                        tecla.to_string()
                    })
                    .on_click(cx.listener(move |v, _, w, cx| {
                        v.capturando = Some(k);
                        w.focus(&v.foco, cx);
                        cx.notify();
                    })),
            )
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(nota(t("Haz clic en una acción y presiona su tecla nueva. Con Borrar la dejas sin tecla y con Esc no cambia nada. Los números del 1 al 9 eligen un input de la escena.")))
            .child(div().flex().flex_wrap().gap_x_5().gap_y(px(6.)).children(atajos::ACCIONES.map(una)))
            .child(fila().child(boton("atajos-base", Tono::Vidrio).child(t("Volver a los de siempre")).on_click(cx.listener(|v, _, _, cx| {
                cambiar(v, cx, &|c| c.poner_otro("shortcuts", serde_json::json!({})))
            }))))
    }

    fn aj_preajustes(&self, cx: &mut Cx) -> Div {
        let v = Estudio::preajustes();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(nota(t("Guarda cómo está todo ahora: volúmenes, silencios, mezclas y overlays. Después lo recuperas con un toque, por ejemplo uno para el domingo y otro para los jóvenes.")))
            .child(
                fila().child(div().w(px(260.)).child(self.campos.preajuste.clone())).child(boton("guardar-preajuste", Tono::Claro).child(t("Guardar")).on_click(
                    cx.listener(|v, _, _, cx| {
                        let n = v.texto(&v.campos.preajuste, cx);
                        v.hacer(cx, |e| e.guardar_preajuste(&n));
                    }),
                )),
            )
            .children(v.into_iter().enumerate().map(|(i, n)| {
                let (a, b) = (n.clone(), n.clone());
                fila()
                    .child(div().w(px(260.)).truncate().font_weight(FontWeight::SEMIBOLD).child(n))
                    .child(boton(("usar", i), Tono::Vidrio).child(t("Usar")).on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.usar_preajuste(&a)))))
                    .child(redondo(("borrar-pre", i), "cerrar", t("Borrar")).size(px(32.)).on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.borrar_preajuste(&b)))))
            }))
    }

    fn aj_acerca(&self, cx: &mut Cx) -> Div {
        let en = idioma::es_ingles();
        let version = match &self.version {
            Version::Nada => None,
            Version::Buscando => Some(t("Buscando").to_string()),
            Version::AlDia => Some(t("Tienes la versión más nueva").into()),
            Version::Nueva(v) => Some(tf!("Hay una versión nueva: {}", v.numero)),
            Version::Bajando(n) => Some(tf!("Descargando {} %", n.load(std::sync::atomic::Ordering::Relaxed))),
        };
        let nueva = matches!(self.version, Version::Nueva(_));
        let sola = self.e.cfg.otro("check_updates") != false;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(rotulo("Idioma / Language"))
            .child(fila().children([("es", "Español", false), ("en", "English", true)].map(|(k, n, ingles)| {
                opcion(k, n, en == ingles).on_click(cx.listener(move |v, _, _, cx| {
                    idioma::usar(ingles);
                    cambiar(v, cx, &|c| c.poner_otro("language", k.into()))
                }))
            })))
            .child(rotulo("ADV Studio").pt_2())
            .child(format!("{} {}", t("Versión"), env!("CARGO_PKG_VERSION")))
            .children(self.e.motor.as_ref().map(|m| div().text_color(gris()).child(tf!("Motor OBS {}", m.version))))
            .children(version)
            .child(
                fila()
                    .child(
                        boton("buscar-version", Tono::Vidrio)
                            .child(t("Buscar actualizaciones"))
                            .on_click(cx.listener(|v, _, _, cx| v.buscar_version(true, cx))),
                    )
                    .child(
                        opcion("buscar-sola", t("Buscar al abrir"), sola)
                            .on_click(cx.listener(move |v, _, _, cx| cambiar(v, cx, &|c| c.poner_otro("check_updates", (!sola).into())))),
                    )
                    .when(nueva, |d| {
                        d.child(
                            boton("instalar-version", Tono::Claro)
                                .child(t("Instalar y volver a abrir"))
                                .on_click(cx.listener(|v, _, _, cx| v.instalar_version(cx))),
                        )
                    })
                    .child(
                        boton("codigo", Tono::Vidrio)
                            .child(t("Ver el código"))
                            .on_click(|_, _, cx| cx.open_url(&format!("https://github.com/{}", actualizar::REPO))),
                    )
                    .child(
                        boton("registro", Tono::Vidrio)
                            .child(t("Abrir el registro de errores"))
                            .on_click(|_, _, cx| cx.reveal_path(&crate::registro::archivo())),
                    ),
            )
    }

    /// `avisa`: el usuario lo pidió, así que también se le dice si falla o si no hay nada.
    pub(super) fn buscar_version(&mut self, avisa: bool, cx: &mut Cx) {
        self.version = Version::Buscando;
        let tarea = cx.background_executor().spawn(async { actualizar::buscar() });
        cx.spawn(async move |this, cx| {
            let r = tarea.await;
            let _ = this.update(cx, |v, cx| {
                v.version = match r {
                    Ok(Some(n)) => {
                        v.e.avisar(tf!("Hay una versión nueva: {}", n.numero), false);
                        Version::Nueva(n)
                    }
                    Ok(None) => Version::AlDia,
                    Err(e) => {
                        if avisa {
                            v.e.avisar(e, true);
                        }
                        Version::Nada
                    }
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn instalar_version(&mut self, cx: &mut Cx) {
        if self.e.grabando().is_some() || self.e.transmitiendo().is_some() {
            self.e.avisar(t("Termina primero la grabación y la transmisión"), true);
            return cx.notify();
        }
        let Version::Nueva(n) = std::mem::take(&mut self.version) else { return };
        let avance = Arc::<std::sync::atomic::AtomicU32>::default();
        self.version = Version::Bajando(avance.clone());
        let tarea = cx.background_executor().spawn(async move {
            actualizar::descargar(&n, |p| {
                avance.store((p * 100.) as u32, std::sync::atomic::Ordering::Relaxed);
                true
            })
        });
        cx.spawn(async move |this, cx| {
            let r = tarea.await;
            let _ = this.update(cx, |v, cx| {
                v.version = Version::Nada;
                match r.and_then(|r| actualizar::instalar(&r)) {
                    Ok(()) => {
                        v.apagar();
                        cx.quit();
                    }
                    Err(e) => v.e.avisar(e, true),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    // -- diseños de versículos y títulos --------------------------------------------------------------------

    pub(super) fn refrescar_muestra(&mut self, l: Letrero) {
        let (w, h) = self.e.lienzo();
        let m = self.e.muestra(l, (640, (640. * h / w) as u32));
        self.muestra = m.map(|b| Arc::new(Image::from_bytes(ImageFormat::Png, b)));
    }

    fn cambiar_estilo(&mut self, l: Letrero, cx: &mut Cx, f: impl FnOnce(&mut crate::tarjeta::Estilo)) {
        self.hacer(cx, |e| e.cambiar_estilo(l, f));
        self.refrescar_muestra(l);
    }

    fn pintar_color(&mut self, l: Letrero, c: &str, cx: &mut Cx) {
        let n = self.color;
        self.cambiar_estilo(l, cx, |e| *[&mut e.texto, &mut e.caja, &mut e.acento][n] = c.into());
        self.campos.color.update(cx, |x, cx| x.poner(c, cx));
    }

    fn mover_titulo(&mut self, que: &str, valor: serde_json::Value, cx: &mut Cx) {
        self.hacer(cx, |e| e.mover_titulo(que, valor));
        self.refrescar_muestra(Letrero::Titulo);
    }

    fn elegir_fondo(&mut self, cx: &mut Cx) {
        self.elegir_archivo(false, cx, |v, r, cx| {
            if image::open(&r).is_ok() {
                v.mover_titulo("plate", r.to_string_lossy().into(), cx);
            } else {
                v.e.avisar(t("Esa imagen no se puede abrir. Usa un PNG o un JPG."), true);
                cx.notify();
            }
        });
    }

    pub(super) fn hoja_estilo(&self, l: Letrero, cx: &mut Cx) -> Div {
        let (d, e) = self.e.estilo(l);
        let clave = d.clave;
        let (w, h) = self.e.lienzo();
        let color = [&e.texto, &e.caja, &e.acento][self.color].clone();
        let muestra = div()
            .w(px(400.))
            .h(px(400. * h / w))
            .flex_none()
            .rounded(px(14.))
            .overflow_hidden()
            .bg(linear_gradient(160., linear_color_stop(rgb(0x6b6b70), 0.), linear_color_stop(rgb(0x2c2c2e), 1.)))
            .children(self.muestra.clone().map(|m| img(m).size_full()));
        let paso = |id: &'static str, x: &'static str, k: i32, cx: &mut Cx| {
            boton(id, Tono::Vidrio).size(px(28.)).px_0().child(x).on_click(
                cx.listener(move |v, _, _, cx| v.cambiar_estilo(l, cx, |e| e.tam = e.tam.saturating_add_signed(k).clamp(20, 200))),
            )
        };
        let mandos = div()
            .flex_1()
            .min_w(px(340.))
            .flex()
            .flex_col()
            .gap_2()
            .child(fila().children(Estudio::lista_disenos(l).iter().map(|x| {
                opcion(x.clave, t(x.nombre), x.clave == d.clave).on_click(cx.listener(move |v, _, _, cx| {
                    v.hacer(cx, |e| e.elegir_diseno(l, x.clave));
                    v.refrescar_muestra(l);
                    if x.clave == "imagen" && v.e.sitio_titulo().fondo.is_empty() {
                        v.elegir_fondo(cx);
                    }
                }))
            })))
            .when(l == Letrero::Titulo, |d| {
                let s = self.e.sitio_titulo();
                let lado = s.lado;
                let barra = |nombre: &'static str, k: &'static str, parte: f32, cx: &mut Cx| {
                    let d = div().flex().items_center().gap_3().max_w(px(420.)).child(rotulo(nombre).w(px(104.)));
                    d.child(self.deslizador(k, parte, cx, move |v, p, cx| v.mover_titulo(k, json!(p), cx)))
                };
                let (adentro, arriba) = (barra(t("Hacia el centro"), "in", s.adentro, cx), barra(t("Hacia arriba"), "up", s.arriba, cx));
                let archivo = Path::new(&s.fondo).file_name().map(|n| n.to_string_lossy().into_owned());
                d.when(clave == "imagen", |d| {
                    d.child(
                        fila()
                            .child(
                                boton("fondo-propio", Tono::Vidrio)
                                    .child(t("Elegir imagen"))
                                    .on_click(cx.listener(|v, _, _, cx| v.elegir_fondo(cx))),
                            )
                            .child(
                                div()
                                    .text_color(gris())
                                    .child(archivo.unwrap_or_else(|| t("PNG o JPG. Mejor con fondo transparente.").into())),
                            ),
                    )
                })
                .child(fila().children([(-1, "Izquierda"), (0, "Centro"), (1, "Derecha")].map(|(n, x)| {
                    opcion(x, t(x), lado == n).on_click(cx.listener(move |v, _, _, cx| {
                        v.mover_titulo("side", n.into(), cx);
                    }))
                })))
                .when(lado != 0, |d| d.child(adentro))
                .child(arriba)
            })
            .child(
                fila()
                    .child(rotulo(t("Letra")))
                    .child(boton("letra", Tono::Vidrio).child(e.letra.clone()).child(icono("flecha", gris())).on_click(cx.listener(
                        |v, _, _, cx| {
                            v.eligiendo_letra = !v.eligiendo_letra;
                            v.letras = v.e.letras();
                            cx.notify();
                        },
                    )))
                    .child(paso("tam-menos", "−", -2, cx))
                    .child(format!("{}", e.tam))
                    .child(paso("tam-mas", "+", 2, cx)),
            )
            .when(self.eligiendo_letra, |d| {
                d.child(div().id("letras").max_h(px(150.)).overflow_y_scroll().child(fila().gap_1().children(
                    self.letras.iter().enumerate().map(|(i, n)| {
                        let n = n.clone();
                        opcion(("familia", i), n.clone(), n == e.letra).h(px(26.)).on_click(cx.listener(move |v, _, _, cx| {
                            v.eligiendo_letra = false;
                            v.cambiar_estilo(l, cx, |e| e.letra = n.clone())
                        }))
                    }),
                )))
            })
            .child(fila().children([(0, "Color del texto"), (1, "Color de la caja"), (2, "Color del detalle")].map(|(n, x)| {
                opcion(x, t(x), self.color == n).h(px(28.)).on_click(cx.listener(move |v, _, _, cx| {
                    v.color = n;
                    let e = v.e.estilo(l).1;
                    let c = [&e.texto, &e.caja, &e.acento][n].clone();
                    v.campos.color.update(cx, |x, cx| x.poner(&c, cx));
                    cx.notify();
                }))
            })))
            .child(
                fila()
                    .child(self.colores("estilo", &color, cx, move |v, c, cx| v.pintar_color(l, c, cx)))
                    .child(div().w(px(104.)).child(self.campos.color.clone()))
                    .child(boton("color-aplicar", Tono::Vidrio).h(px(28.)).child(t("Aplicar")).on_click(cx.listener(
                        move |v, _, _, cx| {
                            let c = v.texto(&v.campos.color, cx);
                            if crate::propiedades::color_de_hex(&c).is_some() {
                                v.pintar_color(l, c.trim(), cx);
                            } else {
                                v.e.avisar(t("Ese color no se entiende. Ejemplo: #ff8800"), true);
                                cx.notify();
                            }
                        },
                    ))),
            )
            .when(clave != "imagen", |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .max_w(px(420.))
                        .child(rotulo(t("Fondo")))
                        .child(self.deslizador("opacidad", e.opacidad as f32 / 100., cx, move |v, p, cx| {
                            v.cambiar_estilo(l, cx, |e| e.opacidad = (p * 100.) as u32)
                        }))
                        .child(format!("{} %", e.opacidad)),
                )
            })
            .when(l == Letrero::Biblia, |d| {
                let r = self.e.rapidez();
                let paso = |id: &'static str, x: &'static str, k: f64, cx: &mut Cx| {
                    boton(id, Tono::Vidrio).size(px(28.)).px_0().child(x).on_click(cx.listener(move |v, _, _, cx| {
                        let n = ((v.e.rapidez() + k) * 10.).round().clamp(2., 20.) / 10.;
                        cambiar(v, cx, &|c| c.poner_otro("credits_speed", n.into()));
                    }))
                };
                let (menos, mas) = (paso("leer-menos", "−", -0.1, cx), paso("leer-mas", "+", 0.1, cx));
                d.child(fila().child(rotulo(t("Pasajes largos: renglones por segundo"))).child(menos).child(format!("{r:.1}")).child(mas))
            })
            .child(fila().child(boton("estilo-base", Tono::Vidrio).child(t("Volver al original")).on_click(cx.listener(
                move |v, _, _, cx| {
                    v.hacer(cx, |e| e.estilo_original(l));
                    v.refrescar_muestra(l);
                },
            ))));
        div().flex().flex_wrap().gap_5().child(muestra).child(mandos)
    }
}
