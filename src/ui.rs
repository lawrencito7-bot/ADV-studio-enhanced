//! La interfaz: negro sólido, vidrio gris y una luz que sigue al mouse por detrás. Rojo solo para lo que está al aire.

use crate::config::Config;
use crate::estudio::{Estudio, reloj};
use crate::motor::{Disponible, Efecto, Motor, Origen};
use gpui::{
    App, Bounds, BoxShadow, Context, Div, ElementId, FontWeight, Hsla, Image, ImageFormat, MouseMoveEvent, Pixels,
    Point, Stateful, TitlebarOptions, Window, WindowBounds, WindowOptions, canvas, div, hsla, img,
    linear_color_stop, linear_gradient, prelude::*, px, rgb, size,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[cfg(any(windows, feature = "revisar-windows"))]
use crate::pantalla::Pantalla;

pub struct Opciones {
    pub sin_motor: bool,
    pub colores: bool,
}

/// Las dos ventanas de video (Vista previa y En vivo). Fuera de Windows no hay.
#[derive(Default)]
struct Videos {
    #[cfg(any(windows, feature = "revisar-windows"))]
    dos: Option<[Pantalla; 2]>,
}

const REPOSO: Duration = Duration::from_millis(1200);
const APAGADO: Duration = Duration::from_millis(600);
const LUZ: f32 = 460.;

fn blanco(a: f32) -> Hsla {
    hsla(0., 0., 1., a)
}

fn rojo() -> Hsla {
    rgb(0xff453a).into()
}

fn gris() -> Hsla {
    rgb(0x98989d).into()
}

/// Panel de vidrio: cuerpo que recoge luz arriba, filo claro y brillo hacia adentro.
fn vidrio(radio: f32) -> Div {
    div()
        .rounded(px(radio))
        .border_1()
        .border_color(blanco(0.17))
        .bg(linear_gradient(180., linear_color_stop(blanco(0.11), 0.), linear_color_stop(blanco(0.05), 1.)))
        .shadow(vec![
            BoxShadow::new(px(1.), px(1.), blanco(0.20)).blur_radius(px(2.)).inset(),
            BoxShadow::new(px(0.), px(0.), blanco(0.06)).blur_radius(px(16.)).inset(),
        ])
}

#[derive(Clone, Copy, PartialEq)]
enum Tono {
    Vidrio,
    Claro,
    Rojo,
}

fn boton(id: impl Into<ElementId>, tono: Tono) -> Stateful<Div> {
    let (encima, apretado): (Hsla, Hsla) = match tono {
        Tono::Vidrio => (blanco(0.18), blanco(0.26)),
        Tono::Claro => (rgb(0xffffff).into(), rgb(0xd4d4d8).into()),
        Tono::Rojo => (rgb(0xff6159).into(), rgb(0xd9362c).into()),
    };
    vidrio(17.)
        .id(id)
        .h(px(34.))
        .px_4()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap_2()
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .when(tono == Tono::Claro, |b| b.bg(rgb(0xf4f4f5)).text_color(rgb(0x0b0b0c)))
        .when(tono == Tono::Rojo, |b| b.bg(rojo()))
        .hover(move |s| s.bg(encima).border_color(blanco(0.34)))
        .active(move |s| s.bg(apretado))
}

pub struct Ventana {
    e: Estudio,
    videos: Rc<RefCell<Videos>>,
    logo: Arc<Image>,
    mouse: Point<Pixels>,
    movido: Option<Instant>,
}

impl Ventana {
    fn nueva(op: &Opciones, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cfg = Config::cargar();
        let (motor, fallo) = if op.sin_motor {
            (None, None)
        } else {
            match Motor::iniciar(&crate::carpeta(), cfg.clone()) {
                Ok(m) => (Some(m), None),
                Err(t) => (None, Some(t)),
            }
        };
        let mut v = Self {
            e: Estudio::nuevo(motor, cfg),
            videos: Rc::default(),
            logo: Arc::new(Image::from_bytes(ImageFormat::Png, include_bytes!("../assets/logo_icono.png").to_vec())),
            mouse: Point::default(),
            movido: None,
        };
        if let Some(t) = fallo {
            v.e.avisar(format!("Sin motor de video. {t}"), true);
        } else if let Err(t) = v.crear_videos(window) {
            v.e.avisar(t, true);
        }
        if op.colores {
            let d: Vec<_> = v.e.disponibles.iter().filter(|d| matches!(d.origen, Origen::Color(_))).cloned().collect();
            d.iter().for_each(|d| v.e.agregar(d));
            v.actualizar_previa();
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(200)).await;
                let sigue = this.update(cx, |v, cx| {
                    let luz = v.movido.is_some_and(|t| t.elapsed() > REPOSO);
                    if v.e.revisar() || luz {
                        cx.notify();
                    }
                });
                if sigue.is_err() {
                    break;
                }
            }
        })
        .detach();
        let yo = cx.entity();
        window.on_window_should_close(cx, move |_, cx| {
            yo.update(cx, |v, _| v.apagar());
            cx.quit();
            true
        });
        v
    }

    #[cfg(any(windows, feature = "revisar-windows"))]
    fn crear_videos(&mut self, window: &Window) -> Result<(), String> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Some(m) = self.e.motor.as_ref() else { return Ok(()) };
        let h = HasWindowHandle::window_handle(window).map_err(|e| e.to_string())?;
        let RawWindowHandle::Win32(h) = h.as_raw() else { return Ok(()) };
        let lienzo = (m.cfg.ancho, m.cfg.alto);
        let dos = [Pantalla::nueva(m.api, h.hwnd.get(), lienzo, false)?, Pantalla::nueva(m.api, h.hwnd.get(), lienzo, true)?];
        self.videos.borrow_mut().dos = Some(dos);
        Ok(())
    }

    #[cfg(not(any(windows, feature = "revisar-windows")))]
    fn crear_videos(&mut self, _: &Window) -> Result<(), String> {
        Ok(())
    }

    fn actualizar_previa(&self) {
        let _p = self.e.puntero_previa();
        #[cfg(any(windows, feature = "revisar-windows"))]
        if let Some([previa, _]) = &self.videos.borrow().dos {
            previa.mostrar(_p);
        }
    }

    fn apagar(&mut self) {
        *self.videos.borrow_mut() = Videos::default(); // las pantallas primero: dibujan con el motor
        self.e.apagar();
    }

    fn hacer(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Estudio)) {
        f(&mut self.e);
        self.actualizar_previa();
        cx.notify();
    }

    fn quitar(&mut self, id: u32, cx: &mut Context<Self>) {
        let f = self.e.quitar(id);
        self.actualizar_previa(); // deja de dibujarse antes de soltarla
        if let Some(f) = f {
            self.e.cerrar(f);
        }
        cx.notify();
    }

    fn barra(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let graba = self.e.grabando();
        let cerrando = self.e.cerrando_archivo();
        let (texto, problema) = self.e.mensaje.clone();
        let datos = self.e.motor.as_ref().map(|m| format!("OBS {} · {}×{} · {:.0} fps", m.version, m.cfg.ancho, m.cfg.alto, m.fps()));
        let etiqueta = match graba {
            Some(d) => reloj(d),
            None if cerrando => "Guardando".into(),
            None => "Grabar".into(),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .child(img(self.logo.clone()).size(px(28.)))
            .child(div().text_size(px(16.)).font_weight(FontWeight::BOLD).flex_none().child("ADV Studio"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(if problema { rojo() } else { gris() })
                    .child(texto),
            )
            .children(datos.map(|d| div().flex_none().text_color(gris()).child(d)))
            .child(
                div()
                    .flex_none()
                    .when(cerrando, |d| d.opacity(0.5))
                    .child(
                        boton("grabar", if graba.is_some() { Tono::Rojo } else { Tono::Vidrio })
                            .child(div().size(px(10.)).rounded_full().bg(if graba.is_some() { blanco(1.) } else { rojo() }))
                            .child(etiqueta)
                            .on_click(cx.listener(|v, _, _, cx| {
                                if !v.e.cerrando_archivo() {
                                    v.hacer(cx, Estudio::grabar_o_parar);
                                }
                            })),
                    ),
            )
    }

    fn monitor(&self, programa: bool) -> impl IntoElement {
        let f = self.e.fuente(if programa { self.e.en_vivo } else { self.e.previa });
        let nombre = f.map_or("Nada todavía".to_string(), |f| f.nombre.clone());
        let videos = self.videos.clone();
        let al_aire = programa && f.is_some();
        vidrio(22.)
            .flex_1()
            .min_w_0()
            .h_full()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .border_color(if al_aire { rojo() } else { blanco(0.17) })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_2()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(
                        div()
                            .flex_none()
                            .text_color(if al_aire { rojo() } else { gris() })
                            .child(if programa { "En vivo" } else { "Vista previa" }),
                    )
                    .child(div().min_w_0().truncate().child(nombre)),
            )
            .child(
                div().flex_1().min_h_0().rounded(px(6.)).bg(rgb(0x000000)).child(
                    canvas(
                        |_, _, _| (),
                        move |_lugar, _, _window, _| {
                            let _videos = &videos;
                            #[cfg(any(windows, feature = "revisar-windows"))]
                            if let Some(dos) = _videos.borrow_mut().dos.as_mut() {
                                let k = _window.scale_factor();
                                let p = |v: Pixels| (f32::from(v) * k).round() as i32;
                                let (x, y) = (p(_lugar.left()), p(_lugar.top()));
                                let lugar = [x, y, p(_lugar.right()) - x, p(_lugar.bottom()) - y];
                                dos[usize::from(programa)].colocar(lugar);
                            }
                        },
                    )
                    .size_full(),
                ),
            )
    }

    fn mandos(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let ms = self.e.cfg.transicion_ms;
        vidrio(22.)
            .flex_none()
            .w(px(132.))
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                boton("fundido", Tono::Claro)
                    .h(px(44.))
                    .rounded(px(22.))
                    .child("Fundido")
                    .on_click(cx.listener(|v, _, _, cx| v.hacer(cx, |e| e.pasar(Efecto::Fundido)))),
            )
            .child(boton("corte", Tono::Vidrio).child("Corte").on_click(cx.listener(|v, _, _, cx| v.hacer(cx, |e| e.pasar(Efecto::Corte)))))
            .child(div().text_center().text_color(gris()).child(format!("{ms} ms")))
    }

    fn fuentes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tarjetas: Vec<_> = self
            .e
            .fuentes
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let id = f.id;
                let (vivo, previa) = (self.e.en_vivo == Some(id), self.e.previa == Some(id));
                vidrio(16.)
                    .id(("fuente", id))
                    .w(px(210.))
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .cursor_pointer()
                    .when(vivo, |d| d.border_color(rojo()))
                    .when(previa, |d| d.border_color(blanco(0.9)).bg(blanco(0.17)))
                    .hover(|s| s.bg(blanco(0.15)))
                    .on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.elegir(id))))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(div().flex_none().text_color(gris()).child((i + 1).to_string()))
                            .child(div().min_w_0().truncate().child(f.nombre.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_color(if vivo { rojo() } else { gris() })
                            .child(if vivo {
                                "En vivo"
                            } else if previa {
                                "Vista previa"
                            } else {
                                "Lista"
                            })
                            .when(!vivo, |d| {
                                d.child(
                                    div()
                                        .id(("quitar", id))
                                        .px_2()
                                        .rounded(px(8.))
                                        .text_color(gris())
                                        .hover(|s| s.bg(blanco(0.16)).text_color(blanco(1.)))
                                        .child("Quitar")
                                        .on_click(cx.listener(move |v, _, _, cx| {
                                            cx.stop_propagation();
                                            v.quitar(id, cx);
                                        })),
                                )
                            }),
                    )
            })
            .collect();
        let vacio = tarjetas.is_empty();
        vidrio(22.)
            .flex_1()
            .min_w_0()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child("Fuentes"))
            .child(
                div()
                    .id("lista-fuentes")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_wrap()
                    .content_start()
                    .gap_3()
                    .when(vacio, |d| d.text_color(gris()).child("Agrega una cámara de la lista de la derecha."))
                    .children(tarjetas),
            )
    }

    fn agregar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let filas: Vec<_> = self
            .e
            .disponibles
            .iter()
            .enumerate()
            .map(|(i, d): (usize, &Disponible)| {
                let (d, ya) = (d.clone(), self.e.fuentes.iter().any(|f| f.origen == d.origen));
                let clase = match d.origen {
                    Origen::Camara(_) => "Cámara",
                    Origen::Pantalla(_) => "Pantalla",
                    Origen::Color(_) => "Color",
                };
                div()
                    .id(("aparato", i))
                    .flex_none()
                    .px_3()
                    .py_2()
                    .rounded(px(12.))
                    .flex()
                    .gap_2()
                    .when(ya, |s| s.opacity(0.4))
                    .when(!ya, |s| s.cursor_pointer().hover(|s| s.bg(blanco(0.14))))
                    .child(div().flex_1().min_w_0().truncate().child(d.nombre.clone()))
                    .child(div().flex_none().text_color(gris()).child(clase))
                    .when(!ya, |s| s.on_click(cx.listener(move |v, _, _, cx| v.hacer(cx, |e| e.agregar(&d)))))
            })
            .collect();
        vidrio(22.)
            .flex_none()
            .w(px(330.))
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child("Agregar"))
                    .child(boton("buscar", Tono::Vidrio).child("Actualizar").on_click(cx.listener(|v, _, _, cx| v.hacer(cx, Estudio::buscar)))),
            )
            .child(div().id("lista-aparatos").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().children(filas))
    }

    /// Fuerza de la luz: completa mientras el mouse se mueve, y se apaga al rato de detenerse.
    fn luz(&mut self, window: &Window) -> f32 {
        let Some(t) = self.movido.map(|t| t.elapsed()) else { return 0. };
        if t <= REPOSO {
            return 1.;
        }
        let k = 1. - (t - REPOSO).as_secs_f32() / APAGADO.as_secs_f32();
        if k <= 0. {
            self.movido = None;
            return 0.;
        }
        window.request_animation_frame();
        k
    }
}

impl Render for Ventana {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let luz = self.luz(window);
        let m = self.mouse;
        let alto = (window.viewport_size().height * 0.48).max(px(220.));
        div()
            .id("raiz")
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(rgb(0x000000))
            .text_color(rgb(0xf4f4f5))
            .text_size(px(13.))
            .font_family(if cfg!(windows) { "Segoe UI Variable Text" } else { "Inter" })
            .on_mouse_move(cx.listener(|v, e: &MouseMoveEvent, _, cx| {
                v.mouse = e.position;
                v.movido = Some(Instant::now());
                cx.notify();
            }))
            .when(luz > 0., |d| {
                d.child(
                    div()
                        .absolute()
                        .left(m.x - px(LUZ / 8.))
                        .top(m.y - px(LUZ / 8.))
                        .size(px(LUZ / 4.))
                        .rounded_full()
                        .shadow(vec![BoxShadow::new(px(0.), px(0.), blanco(0.20 * luz)).blur_radius(px(LUZ / 4.))]),
                )
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(self.barra(cx))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_start()
                            .h(alto)
                            .gap_3()
                            .child(self.monitor(false))
                            .child(self.mandos(cx))
                            .child(self.monitor(true)),
                    )
                    .child(div().flex_1().min_h_0().flex().gap_3().child(self.fuentes(cx)).child(self.agregar(cx))),
            )
    }
}

pub fn abrir(op: Opciones) {
    gpui_platform::application().run(move |cx: &mut App| {
        let marco = Bounds::centered(None, size(px(1280.), px(780.)), cx);
        let opciones = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(marco)),
            window_min_size: Some(size(px(960.), px(620.))),
            titlebar: Some(TitlebarOptions { title: Some("ADV Studio".into()), ..Default::default() }),
            ..Default::default()
        };
        let abierta = cx.open_window(opciones, move |window, cx| cx.new(|cx| Ventana::nueva(&op, window, cx)));
        cx.spawn(async move |cx| {
            if let Err(e) = abierta.await {
                eprintln!("No se pudo abrir la ventana: {e}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}
