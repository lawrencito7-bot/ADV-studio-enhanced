//! La interfaz: negro sólido, vidrio gris y una luz que sigue al mouse por detrás. Rojo solo para lo que está al aire.
//! Nada se dibuja encima de los videos (son ventanas de OBS): los ajustes se abren como una hoja en la parte de abajo.

mod ajustes;
mod consola;
mod hojas;
mod opciones;
mod otras;
mod paneles;
mod produccion;
mod ventanas;

use crate::atajos;
use crate::audio::db_a_pos;
use crate::campo::{self, Campo};
use crate::config::Guardado;
use crate::equipo::{Equipo, Uso};
use crate::estudio::{Estudio, Letrero, reloj, tipo};
use crate::iconos::{Iconos, icono};
use crate::idioma::t;
use crate::motor::{Aparato, Lugar, Motor};
use crate::tf;
use gpui::{
    Animation, AnimationExt as _, AnyElement, AnyView, App, Bounds, BoxShadow, Canvas, Context, Div, ElementId, Entity, FocusHandle,
    FontWeight, Hsla, Image, ImageFormat, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, PathPromptOptions, Pixels, Point,
    ScrollHandle, SharedString, Stateful, TitlebarOptions, Window, WindowBounds, WindowControlArea, WindowOptions, canvas, div,
    ease_out_quint, fill, hsla, img, linear_color_stop, linear_gradient, point, prelude::*, px, rgb, size,
};
use hojas::Hoja;
use opciones::{Panel, Pestana};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[cfg(any(windows, feature = "revisar-windows"))]
use crate::pantalla::Pantalla;

pub struct Opciones {
    /// Interfaz sin video, con contenido de muestra.
    pub muestra: bool,
    /// Dos colores de prueba; no guarda nada.
    pub colores: bool,
}

/// Cada video que puede verse en la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Clave {
    Previa,
    Programa,
    Mini(u32),
    /// Una escena completa, en el Multiview.
    Escena(u32),
}

/// Las ventanas de video. Fuera de Windows no hay.
#[derive(Default)]
struct Videos {
    #[cfg(any(windows, feature = "revisar-windows"))]
    todas: Vec<(Clave, Pantalla)>,
    vistas: Vec<Clave>,
}

/// Lo que se puede arrastrar: los faders y la línea de tiempo del video.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Pista {
    Canal(u32),
    Maestro,
    Video,
    /// El recuadro de la Vista previa, para mover inputs.
    Previa,
    /// Cualquier deslizador; qué hace lo dice `al_arrastrar`.
    Libre(u64),
    /// La gráfica del ecualizador de la consola.
    Curva,
}

/// Una esquina del input elegido, agarrada para cambiar su tamaño.
struct Esquina {
    lugar: Lugar,
    caja: crate::estudio::Caja,
    lado: (f32, f32),
}

/// Dónde quedó cada pista la última vez que se pintó.
type Pistas = Rc<RefCell<HashMap<Pista, Bounds<Pixels>>>>;
type AlArrastrar = Rc<dyn Fn(&mut Ventana, f32, &mut Cx)>;

#[derive(Clone, Copy, PartialEq)]
enum Lado {
    Titulos,
    Biblia,
    Voz,
    Medios,
    Momentos,
}

struct Campos {
    nombre: Entity<Campo>,
    valor: Entity<Campo>,
    titulo: Entity<Campo>,
    cargo: Entity<Campo>,
    servidor: Entity<Campo>,
    clave: Entity<Campo>,
    servidor2: Entity<Campo>,
    clave2: Entity<Campo>,
    libro: Entity<Campo>,
    cita: Entity<Campo>,
    /// Nombre de una marca, de un preajuste...
    marca: Entity<Campo>,
    preajuste: Entity<Campo>,
    pin: Entity<Campo>,
    puerto: Entity<Campo>,
    ip: Entity<Campo>,
    color: Entity<Campo>,
}

const LETRA: &str = if cfg!(windows) { "Segoe UI Variable Text" } else { "Inter" };
const REPOSO: Duration = Duration::from_millis(1200);
const APAGADO: Duration = Duration::from_millis(600);
const LUZ: f32 = 460.;
const BORDE: f32 = 16.;

fn blanco(a: f32) -> Hsla {
    hsla(0., 0., 1., a)
}

fn rojo() -> Hsla {
    rgb(0xff453a).into()
}

fn gris() -> Hsla {
    rgb(0x98989d).into()
}

fn negro() -> Hsla {
    rgb(0x0b0b0c).into()
}

/// Pieza de vidrio: cuerpo que recoge luz arriba, filo claro y brillo hacia adentro.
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
    Apagado,
}

fn boton(id: impl Into<ElementId>, tono: Tono) -> Stateful<Div> {
    let (encima, apretado): (Hsla, Hsla) = match tono {
        Tono::Vidrio | Tono::Apagado => (blanco(0.18), blanco(0.26)),
        Tono::Claro => (rgb(0xffffff).into(), rgb(0xd4d4d8).into()),
        Tono::Rojo => (rgb(0xff6159).into(), rgb(0xd9362c).into()),
    };
    vidrio(16.)
        .id(id)
        .h(px(32.))
        .px_3()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap_2()
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .when(tono == Tono::Claro, |b| b.bg(rgb(0xf4f4f5)).text_color(negro()))
        .when(tono == Tono::Rojo, |b| b.bg(rojo()))
        .when(tono == Tono::Apagado, |b| b.text_color(blanco(0.35)))
        .hover(move |s| s.bg(encima).border_color(blanco(0.34)))
        .active(move |s| s.bg(apretado))
}

/// Botón de un solo icono. `nota` dice qué hace al pasar el mouse.
fn redondo(id: impl Into<ElementId>, i: &'static str, nota: &'static str) -> Stateful<Div> {
    boton(id, Tono::Vidrio).size(px(34.)).rounded(px(17.)).px_0().child(icono(i, blanco(0.95))).tooltip(con_nota(nota))
}

/// El letrero que aparece al dejar el mouse sobre un botón.
struct Nota(SharedString);

impl Render for Nota {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded(px(9.))
            .border_1()
            .border_color(blanco(0.25))
            .bg(rgb(0x1c1c1e))
            .text_color(blanco(0.95))
            .text_size(px(12.))
            .font_family(LETRA)
            .child(self.0.clone())
    }
}

fn con_nota(x: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let x = x.into();
    move |_, cx| cx.new(|_| Nota(x.clone())).into()
}

fn titulo(t: impl Into<SharedString>) -> Div {
    div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(t.into())
}

fn rotulo(t: impl Into<SharedString>) -> Div {
    div().flex_none().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(gris()).child(t.into())
}

/// Medidor de barritas: verde, amarillo cerca del tope y rojo al llegar.
fn medidor(db: f32, curva: bool, paso: f32) -> Canvas<()> {
    let pos = move |d: f32| if curva { db_a_pos(d) } else { ((d + 60.) / 60.).clamp(0., 1.) };
    canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            let n = (f32::from(b.size.height) / paso).round().max(1.) as i32;
            let paso = f32::from(b.size.height) / n as f32;
            let (lleno, amarillo, tope) = (pos(db), pos(-6.), pos(-1.));
            for i in 0..n {
                let parte = (i as f32 + 0.5) / n as f32;
                let color: Hsla = match parte {
                    p if p > lleno || db <= -60. => blanco(0.13),
                    p if p > tope => rojo(),
                    p if p > amarillo => rgb(0xffbd2e).into(),
                    _ => rgb(0x32d074).into(),
                };
                let y = b.bottom() - px(paso * (i + 1) as f32) + px(1.);
                w.paint_quad(fill(Bounds::new(point(b.left(), y), size(b.size.width, px(paso - 2.))), color).corner_radii(px(1.5)));
            }
        },
    )
}

pub struct Ventana {
    e: Estudio,
    videos: Rc<RefCell<Videos>>,
    padre: Option<isize>,
    logo: Arc<Image>,
    mouse: Point<Pixels>,
    movido: Option<Instant>,
    foco: FocusHandle,
    /// 0 = Biblia, 1 = Producción, 2 = Audio.
    seccion: usize,
    anterior: usize,
    cambios: usize,
    hoja: Option<Hoja>,
    lado: Lado,
    campos: Campos,
    aparatos: Vec<Aparato>,
    pistas: Pistas,
    arrastre: Option<Pista>,
    /// Libro y capítulo abiertos en la pantalla de Biblia.
    libro: usize,
    capitulo: u32,
    pasaje: Option<crate::biblia::Pasaje>,
    /// Hasta dónde están corridas las listas de libros y de versículos.
    rollos: (ScrollHandle, ScrollHandle),
    equipo: Equipo,
    uso: Option<Uso>,
    segundo: u64,
    /// Sección abierta de los ajustes.
    ajuste: usize,
    pestana: Pestana,
    panel: Option<Panel>,
    al_arrastrar: Option<AlArrastrar>,
    esquina: Option<Esquina>,
    /// La acción que espera su tecla nueva.
    capturando: Option<&'static str>,
    /// Multiview y salidas limpias abiertas.
    ventanas: Vec<ventanas::Otra>,
    mesa: consola::Mesa,
    /// Cómo queda el diseño que se está cambiando.
    muestra: Option<Arc<Image>>,
    /// Cuál de los colores del diseño recibe el que se elija.
    color: usize,
    eligiendo_letra: bool,
    al_aire: bool,
    letras: Vec<String>,
    /// Dónde va el mouse mientras se arrastra algo.
    punto: Point<Pixels>,
    version: ajustes::Version,
}

type Cx<'a> = Context<'a, Ventana>;

impl Ventana {
    fn nueva(op: &Opciones, window: &mut Window, cx: &mut Cx) -> Self {
        let g = if op.muestra || op.colores { Guardado::default() } else { Guardado::cargar() };
        if let Some(l) = g.cfg.otro("language").as_str() {
            crate::idioma::usar(l == "en");
        }
        let (motor, fallo) = if op.muestra {
            (None, None)
        } else {
            match Motor::iniciar(&crate::carpeta(), g.cfg.clone()) {
                Ok(m) => (Some(m), None),
                Err(t) => (None, Some(t)),
            }
        };
        // Sin motor no se guarda: se perderían los inputs que no se pudieron abrir.
        let guarda = motor.is_some() && !op.colores;
        let campo = |t: &str, oculto: bool, cx: &mut Cx| cx.new(|cx| Campo::nuevo(t, oculto, cx));
        let campos = Campos {
            nombre: campo(t("Nombre"), false, cx),
            valor: campo("", false, cx),
            titulo: campo(t("Nombre"), false, cx),
            cargo: campo(t("Cargo o tema"), false, cx),
            servidor: campo(t("rtmp://servidor/app"), false, cx),
            clave: campo(t("Clave de transmisión"), true, cx),
            servidor2: campo(t("rtmp://servidor/app"), false, cx),
            clave2: campo(t("Clave de transmisión"), true, cx),
            libro: campo(t("Buscar libro"), false, cx),
            cita: campo(t("Juan 3:16"), false, cx),
            marca: campo(t("Nombre del momento"), false, cx),
            preajuste: campo(t("Nombre del preajuste"), false, cx),
            pin: campo("PIN", false, cx),
            puerto: campo("8765", false, cx),
            ip: campo("192.168.1.50", false, cx),
            color: campo("#ffffff", false, cx),
        };
        let mut v = Self {
            e: Estudio::nuevo(motor, g, guarda),
            videos: Rc::default(),
            padre: padre(window),
            logo: Arc::new(Image::from_bytes(ImageFormat::Png, include_bytes!("../assets/logo.png").to_vec())),
            mouse: Point::default(),
            movido: None,
            foco: cx.focus_handle(),
            seccion: 1,
            anterior: 1,
            cambios: 0,
            hoja: None,
            lado: Lado::Titulos,
            campos,
            aparatos: Vec::new(),
            pistas: Rc::default(),
            arrastre: None,
            libro: 0,
            capitulo: 1,
            pasaje: None,
            rollos: Default::default(),
            equipo: Equipo::default(),
            uso: None,
            segundo: 0,
            ajuste: 0,
            pestana: Pestana::Lugar,
            panel: None,
            al_arrastrar: None,
            esquina: None,
            capturando: None,
            ventanas: Vec::new(),
            mesa: consola::Mesa::default(),
            muestra: None,
            color: 0,
            eligiendo_letra: false,
            al_aire: false,
            letras: Vec::new(),
            punto: Point::default(),
            version: ajustes::Version::default(),
        };
        if let Some(t) = fallo {
            v.e.avisar(tf!("Sin motor de video. {}", t), true);
        }
        if op.muestra {
            v.e.de_muestra();
        }
        if op.colores {
            crate::prueba::colores(&mut v.e);
            v.e.cfg.poner_otro("remote_pin", "123456".into());
            v.e.encender_remoto(true); // la prueba maneja la ventana desde la red
        }
        v.sincronizar();
        window.focus(&v.foco, cx);
        if guarda && v.e.cfg.otro("check_updates") != false {
            v.buscar_version(false, cx);
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                if this.update(cx, |v, cx| v.latido(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        let yo = cx.entity();
        window.on_window_should_close(cx, move |_, cx| {
            yo.update(cx, |v, cx| {
                let al_aire = v.e.grabando().is_some() || v.e.transmitiendo().is_some();
                if al_aire && v.hoja != Some(Hoja::Salir) {
                    v.abrir_hoja(Hoja::Salir, cx);
                    return false;
                }
                v.apagar();
                cx.quit();
                true
            })
        });
        v
    }

    fn latido(&mut self, cx: &mut Cx) {
        let apagar_luz = self.movido.is_some_and(|t| t.elapsed() > REPOSO);
        // Una vez por segundo para los relojes y los cuadros por segundo.
        let segundo = chrono::Local::now().timestamp() as u64;
        let nuevo = std::mem::replace(&mut self.segundo, segundo) != segundo;
        if nuevo {
            self.uso = self.equipo.medir();
        }
        let al_aire = self.e.grabando().is_some() || self.e.transmitiendo().is_some();
        if al_aire != self.al_aire {
            self.al_aire = al_aire;
            crate::despierta(al_aire);
        }
        if self.e.pasaje != self.pasaje {
            // También cuando lo eligió el celular o la voz: la lista se abre en ese capítulo.
            self.pasaje = self.e.pasaje.clone();
            self.abrir_pasaje();
        }
        let consola = self.mesa.cambio(self.e.consola.as_ref());
        if self.e.revisar() || apagar_luz || nuevo || consola {
            self.sincronizar(); // lo que pasó solo (la lista, el celular...) también puede cambiar los videos
            self.e.limpiar();
            cx.notify();
        }
    }

    // -- videos ------------------------------------------------------------------------

    /// Deja una ventana de video por cada cosa que hay que ver, apuntando a lo que toca. También en las otras ventanas.
    #[cfg(any(windows, feature = "revisar-windows"))]
    fn sincronizar(&mut self) {
        let mut principal = vec![Clave::Previa, Clave::Programa];
        principal.extend(self.e.entradas.iter().filter(|e| e.tipo.video).map(|e| Clave::Mini(e.uid)));
        let Some(m) = self.e.motor.as_ref() else { return };
        let (api, lienzo, marco) = (m.api, (m.cfg.ancho, m.cfg.alto), self.e.marco());
        let otras = self.ventanas.iter().map(|o| (o.videos.clone(), o.padre, o.claves(&self.e)));
        let mut error = None;
        for (videos, padre, quiero) in std::iter::once((self.videos.clone(), self.padre, principal)).chain(otras) {
            let Some(padre) = padre else { continue };
            let todas = &mut videos.borrow_mut().todas;
            todas.retain(|(c, _)| quiero.contains(c));
            for c in quiero {
                if !todas.iter().any(|t| t.0 == c) {
                    match Pantalla::nueva(api, padre, lienzo, c == Clave::Programa) {
                        Ok(p) => todas.push((c, p)),
                        Err(e) => error = Some(e),
                    }
                }
            }
            for (c, p) in todas.iter() {
                match c {
                    Clave::Previa => {
                        p.mostrar(self.e.puntero_previa());
                        p.marcar(marco.filter(|_| padre == self.padre.unwrap_or_default()));
                    }
                    Clave::Mini(u) => p.mostrar(self.e.puntero(*u)),
                    Clave::Escena(u) => p.mostrar(self.e.puntero_escena(*u)),
                    Clave::Programa => {}
                }
            }
        }
        if let Some(e) = error {
            self.e.avisar(e, true);
        }
    }

    #[cfg(not(any(windows, feature = "revisar-windows")))]
    fn sincronizar(&mut self) {
        let _ = (self.padre, self.e.puntero_previa(), self.e.puntero(0), self.e.puntero_escena(0));
        let _ = self.ventanas.iter().map(|o| (o.padre, o.claves(&self.e).len())).count();
    }

    /// El hueco donde va un video.
    fn video(&self, c: Clave) -> Canvas<()> {
        hueco(&self.videos, Some(self.pistas.clone()), c)
    }

    fn apagar(&mut self) {
        // Las pantallas primero: dibujan con el motor.
        self.ventanas.iter().for_each(|o| *o.videos.borrow_mut() = Videos::default());
        *self.videos.borrow_mut() = Videos::default();
        self.e.apagar();
    }

    /// Todo cambio pasa por aquí: se aplica, se ponen al día los videos y solo entonces se suelta lo quitado.
    fn hacer(&mut self, cx: &mut Cx, f: impl FnOnce(&mut Estudio)) {
        f(&mut self.e);
        self.sincronizar();
        self.e.limpiar();
        cx.notify();
    }

    // -- acciones ----------------------------------------------------------------------------

    fn ir(&mut self, s: usize, cx: &mut Cx) {
        if s != self.seccion {
            self.anterior = std::mem::replace(&mut self.seccion, s);
            self.cambios += 1;
            self.hoja = None;
            cx.notify();
        }
    }

    fn texto(&self, c: &Entity<Campo>, cx: &App) -> String {
        c.read(cx).texto()
    }

    fn transmitir_o_parar(&mut self, cx: &mut Cx) {
        if self.e.transmitiendo().is_some() {
            self.abrir_hoja(Hoja::FinTransmision, cx);
        } else {
            self.hacer(cx, Estudio::transmitir);
        }
    }

    fn overlay(&mut self, n: usize, cx: &mut Cx) {
        if self.e.overlays[n].contenido.is_none() {
            self.abrir_hoja(Hoja::Overlay(n), cx);
        } else {
            self.hacer(cx, |e| {
                e.alternar_overlay(n);
            });
        }
    }

    fn titulo_o_nada(&mut self, cx: &mut Cx) {
        if self.e.letrero_visible(Letrero::Titulo) {
            return self.hacer(cx, |e| e.ocultar_letrero(Letrero::Titulo));
        }
        let (n, c) = (self.texto(&self.campos.titulo, cx), self.texto(&self.campos.cargo, cx));
        self.hacer(cx, |e| e.mostrar_titulo(&n, &c));
    }

    fn biblia_o_nada(&mut self, cx: &mut Cx) {
        self.hacer(cx, |e| if e.letrero_visible(Letrero::Biblia) { e.ocultar_letrero(Letrero::Biblia) } else { e.mostrar_biblia() });
    }

    fn citar(&mut self, cx: &mut Cx) {
        let c = self.texto(&self.campos.cita, cx);
        if self.e.citar(&c) {
            self.abrir_pasaje();
        }
        cx.notify();
    }

    /// Lleva la lista de versículos al pasaje elegido.
    fn abrir_pasaje(&mut self) {
        if let (Some(b), Some(p)) = (&self.e.biblia, &self.e.pasaje)
            && let Some(i) = b.libros.iter().position(|l| l.0 == p.libro)
        {
            (self.libro, self.capitulo) = (i, p.capitulo);
            self.rollos.0.scroll_to_item(i);
            let n = b.libros[i].1.get(&p.capitulo).and_then(|v| v.iter().position(|(n, _)| *n == p.desde));
            self.rollos.1.scroll_to_item(n.unwrap_or_default());
        }
    }

    /// Abre la ventana de Windows para elegir un archivo o una carpeta.
    fn elegir_archivo(&mut self, carpeta: bool, cx: &mut Cx, f: impl FnOnce(&mut Self, PathBuf, &mut Cx) + 'static) {
        self.elegir(carpeta, false, cx, |v, mut r, cx| {
            if let Some(r) = r.pop() {
                f(v, r, cx);
            }
        });
    }

    fn elegir(&mut self, carpeta: bool, varios: bool, cx: &mut Cx, f: impl FnOnce(&mut Self, Vec<PathBuf>, &mut Cx) + 'static) {
        let r = cx.prompt_for_paths(PathPromptOptions { files: !carpeta, directories: carpeta, multiple: varios, prompt: None });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(rutas))) = r.await {
                let _ = this.update(cx, |v, cx| f(v, rutas, cx));
            }
        })
        .detach();
    }

    /// Pregunta dónde guardar un archivo nuevo.
    fn guardar_como(&mut self, nombre: &str, cx: &mut Cx, f: impl FnOnce(&mut Self, PathBuf, &mut Cx) + 'static) {
        let r = cx.prompt_for_new_path(&self.e.cfg.carpeta, Some(nombre));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(r))) = r.await {
                let _ = this.update(cx, |v, cx| f(v, r, cx));
            }
        })
        .detach();
    }

    /// Con el cursor en un campo solo cuentan los atajos que llevan Ctrl, Alt o una tecla F.
    fn tecla(&mut self, k: &KeyDownEvent, window: &mut Window, cx: &mut Cx) {
        let Some(t) = atajos::escrita(&k.keystroke) else { return };
        if let Some(a) = self.capturando.take() {
            if t != "Escape" {
                let v = atajos::poner(self.e.cfg.otro("shortcuts"), a, if t == "Backspace" || t == "Delete" { "" } else { &t });
                self.e.cfg.poner_otro("shortcuts", v);
                self.e.cambio();
            }
            return cx.notify();
        }
        if t == "Escape" {
            self.hoja = None;
            window.focus(&self.foco, cx);
            return cx.notify();
        }
        let m = k.keystroke.modifiers;
        let segura = m.control || m.alt || (t.len() > 1 && t.starts_with('F'));
        if k.is_held || (!segura && !self.foco.is_focused(window)) {
            return;
        }
        if let Some(a) = atajos::accion(self.e.cfg.otro("shortcuts"), &t) {
            self.accion(a, cx);
        } else if let Some(n) = t.parse::<usize>().ok().filter(|n| (1..=9).contains(n)) {
            let uid = self.e.escena(self.e.previa).and_then(|s| s.items.get(n - 1)).map(|i| i.uid);
            self.e.elegido = uid.or(self.e.elegido);
            self.sincronizar();
            cx.notify();
        }
    }

    fn accion(&mut self, a: &str, cx: &mut Cx) {
        match a {
            "effect" => self.fundido(cx),
            "cut" => self.hacer(cx, |e| e.pasar("cut")),
            "record" => self.grabar_o_parar(cx),
            "stream" => self.transmitir_o_parar(cx),
            "clip" => self.hacer(cx, Estudio::guardar_clip),
            "mark" => self.marcar(cx),
            "title" => self.titulo_o_nada(cx),
            "bible" => self.biblia_o_nada(cx),
            "subs" => self.hacer(cx, Estudio::correr_subtitulos),
            "playlist_next" => self.hacer(cx, Estudio::lista_siguiente),
            "multiview" => self.abrir_multiview(cx),
            "see_bible" => self.ir(0, cx),
            "see_production" => self.ir(1, cx),
            "see_audio" => self.ir(2, cx),
            a => {
                if let Some(n) = a.strip_prefix("overlay").and_then(|n| n.parse::<usize>().ok()) {
                    self.overlay(n - 1, cx);
                }
            }
        }
    }

    fn grabar_o_parar(&mut self, cx: &mut Cx) {
        if !self.e.cerrando_archivo() {
            self.hacer(cx, Estudio::grabar_o_parar);
        }
    }

    fn marcar(&mut self, cx: &mut Cx) {
        let n = self.texto(&self.campos.marca, cx);
        self.campos.marca.update(cx, |c, cx| c.poner("", cx));
        self.hacer(cx, |e| e.marcar(&n));
    }

    fn fundido(&mut self, cx: &mut Cx) {
        let c = self.e.cfg.transicion.clone();
        self.hacer(cx, |e| e.pasar(&c));
    }

    // -- arrastrar --------------------------------------------------------------------------------

    /// Hueco que recuerda dónde está una pista, para saber cuánto vale cada punto.
    fn marcar_pista(&self, p: Pista) -> Canvas<()> {
        let pistas = self.pistas.clone();
        canvas(|_, _, _| (), move |b, _, _, _| _ = pistas.borrow_mut().insert(p, b))
    }

    fn agarrar(&mut self, p: Pista, ev: &MouseDownEvent, cx: &mut Cx) {
        if ev.click_count == 2 {
            // Doble clic: el fader vuelve a 0 dB.
            match p {
                Pista::Canal(u) => return self.hacer(cx, |e| e.canal(u, |c| c.vol = 1.0)),
                Pista::Maestro => return self.hacer(cx, |e| e.maestro(1.0)),
                _ => {}
            }
        }
        self.arrastre = Some(p);
        self.mouse = ev.position;
        self.esquina = None;
        if p == Pista::Previa {
            let (x, y, k) = self.en_lienzo(ev.position);
            self.esquina = self.e.esquina(x, y, k * 11.).map(|(lugar, caja, lado)| Esquina { lugar, caja, lado });
            if self.esquina.is_none() {
                self.e.tocar(x, y);
            }
            self.sincronizar();
            cx.notify();
        } else {
            self.llevar(ev.position, cx);
        }
    }

    /// Un punto de la ventana en píxeles del lienzo, y cuántos píxeles del lienzo hay por punto.
    fn en_lienzo(&self, p: Point<Pixels>) -> (f32, f32, f32) {
        let (w, h) = self.e.lienzo();
        let Some(b) = self.pistas.borrow().get(&Pista::Previa).copied() else { return (0., 0., 1.) };
        let k = (w / f32::from(b.size.width)).max(h / f32::from(b.size.height));
        let c = b.center();
        (w / 2. + f32::from(p.x - c.x) * k, h / 2. + f32::from(p.y - c.y) * k, k)
    }

    fn llevar(&mut self, a: Point<Pixels>, cx: &mut Cx) {
        let Some(p) = self.arrastre else { return };
        self.punto = a;
        let Some(b) = self.pistas.borrow().get(&p).copied() else { return };
        let sube = ((b.bottom() - a.y) / b.size.height).clamp(0., 1.);
        match p {
            Pista::Canal(u) => self.e.canal(u, |c| c.vol = crate::audio::pos_a_vol(sube)),
            Pista::Maestro => self.e.maestro(crate::audio::pos_a_vol(sube)),
            Pista::Video => self.e.video_ir(((a.x - b.left()) / b.size.width).clamp(0., 1.)),
            Pista::Libre(_) => {
                if let Some(f) = self.al_arrastrar.clone() {
                    f(self, ((a.x - b.left()) / b.size.width).clamp(0., 1.), cx);
                }
            }
            Pista::Curva => {
                let parte = ((a.x - b.left()) / b.size.width).clamp(0., 1.);
                self.mover_curva(parte, sube);
            }
            Pista::Previa if let Some(q) = &self.esquina => {
                let (x, y, _) = self.en_lienzo(a);
                self.e.estirar(q.lugar, q.caja, q.lado, (x, y));
                self.sincronizar();
            }
            Pista::Previa => {
                let k = self.en_lienzo(a).2;
                self.e.mover(f32::from(a.x - self.mouse.x) * k, f32::from(a.y - self.mouse.y) * k);
                self.sincronizar();
            }
        }
        cx.notify();
    }

    // -- barra de arriba ------------------------------------------------------------------------------

    fn barra(&self, window: &Window, cx: &mut Cx) -> impl IntoElement {
        let (graba, transmite) = (self.e.grabando(), self.e.transmitiendo());
        let cerrando = self.e.cerrando_archivo();
        let (texto, problema) = self.e.mensaje.clone();
        let mut estado = Vec::new();
        estado.extend(graba.map(|d| tf!("Grabando {}", reloj(d))));
        let conectando = self.e.motor.as_ref().is_some_and(crate::motor::Motor::conectando);
        estado.extend(transmite.map(|d| if conectando { t("Conectando").to_string() } else { tf!("EN VIVO {}", reloj(d)) }));
        let datos = self.e.motor.as_ref().map(|m| {
            let (fps, ms) = m.fps();
            let (mut x, mut mal) = (format!("{fps:.0} FPS   {ms:.0} ms"), false);
            if let Some((total, perdidos, congestion, reconectando)) = m.salud() {
                mal = reconectando || congestion > 0.5 || perdidos * 50 > total.max(1);
                x = if reconectando {
                    t("Reconectando").to_string()
                } else if perdidos > 0 {
                    format!("{x}   {}", tf!("{} cuadros perdidos", perdidos))
                } else {
                    x
                };
            }
            for (n, v) in self.uso.iter().flat_map(|u| [("CPU", u.cpu), ("RAM", u.memoria)]).filter(|u| u.1 > 92.) {
                (x, mal) = (format!("{x}   {n} {v:.0} %"), true);
            }
            (x, mal)
        });
        let uso = self.uso.map(|u| {
            tf!("CPU {} %, ADV Studio {} %", u.cpu.round(), u.cpu_programa.round())
                + "\n"
                + &tf!("RAM {} %, ADV Studio {} MB", u.memoria.round(), u.mb_programa.round())
        });
        let clips = self.e.clips_listos().then(|| self.e.clip_segundos());
        let max = if window.is_maximized() { t("Restaurar") } else { t("Maximizar") };
        div()
            .h(px(36.))
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .child(
                div()
                    .h_full()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_3()
                    .window_control_area(WindowControlArea::Drag)
                    .child(img(self.logo.clone()).h(px(28.)).w(px(28.)).flex_none())
                    .child(div().text_size(px(16.)).font_weight(FontWeight::BOLD).flex_none().child("ADV Studio"))
                    .children(estado.into_iter().map(|t| div().flex_none().font_weight(FontWeight::SEMIBOLD).child(t)))
                    .child(div().min_w_0().truncate().text_color(if problema { rojo() } else { gris() }).child(texto)),
            )
            .children(datos.map(|(d, mal)| {
                let d = div().id("marcha").flex_none().text_size(px(12.)).text_color(if mal { rojo() } else { gris() }).child(d);
                d.when_some(uso, |d, u| d.tooltip(con_nota(u)))
            }))
            .child(self.selector(cx))
            .child(redondo("multiview", "cuadricula", "Multiview").on_click(cx.listener(|v, _, _, cx| v.abrir_multiview(cx))))
            .child(redondo("ajustes", "ajustes", t("Ajustes")).on_click(cx.listener(|v, _, _, cx| v.abrir_hoja(Hoja::Ajustes, cx))))
            .children(clips.map(|s| {
                boton("clip", Tono::Vidrio)
                    .child(icono("clip", blanco(0.95)))
                    .child(tf!("Clip {} s", s))
                    .on_click(cx.listener(|v, _, _, cx| v.hacer(cx, Estudio::guardar_clip)))
            }))
            .child(
                boton("grabar", if graba.is_some() { Tono::Rojo } else { Tono::Vidrio })
                    .when(cerrando, |b| b.opacity(0.5))
                    .child(
                        div()
                            .size(px(9.))
                            .map(|d| if graba.is_some() { d.rounded(px(2.)).bg(blanco(1.)) } else { d.rounded_full().bg(rojo()) }),
                    )
                    .child(if graba.is_some() {
                        t("Detener grabación")
                    } else if cerrando {
                        t("Guardando")
                    } else {
                        t("Grabar")
                    })
                    .on_click(cx.listener(|v, _, _, cx| v.grabar_o_parar(cx))),
            )
            .child(
                boton("transmitir", if transmite.is_some() { Tono::Rojo } else { Tono::Vidrio })
                    .child(icono("antena", blanco(0.95)))
                    .child(if transmite.is_some() { t("Detener transmisión") } else { t("Transmitir") })
                    .on_click(cx.listener(|v, _, _, cx| v.transmitir_o_parar(cx))),
            )
            .children(
                [
                    ("minimizar", "Minimizar", WindowControlArea::Min),
                    ("maximizar", max, WindowControlArea::Max),
                    ("cerrar", "Cerrar", WindowControlArea::Close),
                ]
                .map(|(i, id, area)| {
                    let b = div().id(id).size(px(32.)).flex().flex_none().items_center().justify_center().rounded(px(10.));
                    b.hover(|s| s.bg(blanco(0.14))).window_control_area(area).child(icono(i, blanco(0.9)))
                }),
            )
    }

    /// Biblia, Producción y Audio: una gota de vidrio se desliza hasta la elegida.
    fn selector(&self, cx: &mut Cx) -> impl IntoElement {
        const ANCHO: f32 = 98.;
        let (de, a) = (self.anterior as f32 * ANCHO, self.seccion as f32 * ANCHO);
        let gota = vidrio(15.).absolute().top(px(2.)).h(px(30.)).w(px(ANCHO)).bg(blanco(0.2)).border_color(blanco(0.4));
        vidrio(18.)
            .relative()
            .flex()
            .flex_none()
            .h(px(36.))
            .w(px(ANCHO * 3. + 6.))
            .px(px(2.))
            .child(gota.with_animation(
                ("gota", self.cambios),
                Animation::new(Duration::from_millis(380)).with_easing(ease_out_quint()),
                move |g, t| g.left(px(2. + de + (a - de) * t)),
            ))
            .children([t("Biblia"), t("Producción"), t("Audio")].into_iter().enumerate().map(|(i, t)| {
                div()
                    .id(("seccion", i))
                    .relative()
                    .w(px(ANCHO))
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if i == self.seccion { blanco(1.) } else { gris() })
                    .child(t)
                    .on_click(cx.listener(move |v, _, _, cx| v.ir(i, cx)))
            }))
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
    fn render(&mut self, window: &mut Window, cx: &mut Cx) -> impl IntoElement {
        let (luz, m) = (self.luz(window), self.mouse);
        let t = window.viewport_size();
        let (ancho, alto) = (f32::from(t.width) - BORDE * 2., f32::from(t.height) - BORDE * 2. - 48.);
        let cuerpo: AnyElement = match self.seccion {
            0 => self.biblia(cx).into_any_element(),
            1 => self.produccion(ancho, alto, cx).into_any_element(),
            _ => self.audio(alto, cx).into_any_element(),
        };
        let lado = if self.seccion > self.anterior { 1. } else { -1. } * if self.cambios > 0 { 60. } else { 0. };
        div()
            .id("raiz")
            .track_focus(&self.foco)
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(rgb(0x000000))
            .text_color(rgb(0xf4f4f5))
            .text_size(px(13.))
            .font_family(LETRA)
            .on_key_down(cx.listener(Self::tecla))
            .on_mouse_move(cx.listener(|v, e: &MouseMoveEvent, _, cx| {
                if v.arrastre.is_some() {
                    if e.pressed_button == Some(MouseButton::Left) { v.llevar(e.position, cx) } else { v.arrastre = None }
                }
                v.mouse = e.position;
                v.movido = Some(Instant::now());
                cx.notify();
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|v, _, _, _| v.arrastre = None))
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
            .child(div().absolute().inset_0().p(px(BORDE)).flex().flex_col().gap_3().child(self.barra(window, cx)).child(
                div().relative().flex_1().min_h_0().w_full().child(cuerpo).with_animation(
                    ("seccion-entra", self.cambios),
                    Animation::new(Duration::from_millis(320)).with_easing(ease_out_quint()),
                    move |d, t| d.left(px(lado * (1. - t))).opacity(0.2 + 0.8 * t),
                ),
            ))
            .child(esconder_los_demas(&self.videos).absolute().size_0())
    }
}

/// El hueco donde va un video. `pistas`: recuerda dónde quedó la Vista previa, para poder mover cosas en ella.
fn hueco(videos: &Rc<RefCell<Videos>>, pistas: Option<Pistas>, c: Clave) -> Canvas<()> {
    let videos = videos.clone();
    canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            if let Some(p) = pistas.as_ref().filter(|_| c == Clave::Previa) {
                p.borrow_mut().insert(Pista::Previa, b);
            }
            let mut v = videos.borrow_mut();
            v.vistas.push(c);
            #[cfg(any(windows, feature = "revisar-windows"))]
            if let Some((_, p)) = v.todas.iter_mut().find(|t| t.0 == c) {
                let k = w.scale_factor();
                let en_pixeles = |b: Bounds<Pixels>| {
                    let p = |v: Pixels| (f32::from(v) * k).round() as i32;
                    let (x, y) = (p(b.left()), p(b.top()));
                    [x, y, p(b.right()) - x, p(b.bottom()) - y]
                };
                p.colocar(en_pixeles(b), en_pixeles(b.intersect(&w.content_mask().bounds)));
            }
            #[cfg(not(any(windows, feature = "revisar-windows")))]
            let _ = w;
        },
    )
}

/// Se pinta al final: esconde los videos que en este cuadro no tuvieron hueco.
fn esconder_los_demas(videos: &Rc<RefCell<Videos>>) -> Canvas<()> {
    let videos = videos.clone();
    canvas(
        |_, _, _| (),
        move |_, _, _, _| {
            let mut v = videos.borrow_mut();
            let vistas = std::mem::take(&mut v.vistas);
            #[cfg(any(windows, feature = "revisar-windows"))]
            v.todas.iter_mut().filter(|t| !vistas.contains(&t.0)).for_each(|t| t.1.ocultar());
            drop(vistas);
        },
    )
}

#[cfg(test)]
pub fn textos_de_tablas() -> impl Iterator<Item = &'static str> {
    ajustes::SECCIONES.iter().map(|s| s.0).chain(consola::TIPOS.iter().map(|t| t.1)).chain([
        "Izquierda",
        "Centro",
        "Derecha",
        "Color del texto",
        "Color de la caja",
        "Color del detalle",
        "Guardar texto",
        "Guardar .srt",
    ])
}

/// El HWND de la ventana de GPUI.
fn padre(window: &Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

pub fn abrir(op: Opciones) {
    gpui_platform::application().with_assets(Iconos).run(move |cx: &mut App| {
        campo::teclas(cx);
        let marco = Bounds::centered(None, size(px(1440.), px(860.)), cx);
        let opciones = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(marco)),
            window_min_size: Some(size(px(1180.), px(700.))),
            titlebar: Some(TitlebarOptions { title: Some("ADV Studio".into()), appears_transparent: true, ..Default::default() }),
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
