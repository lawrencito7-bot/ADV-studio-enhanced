//! Una ventana hija de Windows dentro de la ventana de GPUI, donde libobs dibuja el video directo desde la gráfica.
//! GPUI pinta por debajo de las ventanas hijas, así que el video siempre queda encima de la interfaz.

use crate::ffi::{Api, InitData, Obj};
use crate::idioma::t;
use crate::motor::encajar;
use crate::tf;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BLACK_BRUSH, GetStockObject};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HTTRANSPARENT, RegisterClassW, SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOCOPYBITS,
    SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WM_NCHITTEST, WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_NOPARENTNOTIFY,
};

/// Lo que lee el hilo gráfico de libobs en cada cuadro.
struct Dibujo {
    api: &'static Api,
    lienzo: (u32, u32),
    /// `true`: la mezcla que sale al aire. `false`: la fuente de `fuente`.
    programa: bool,
    fuente: AtomicPtr<c_void>,
    /// Dónde empieza y cuánto mide el video completo respecto a la ventana, que puede mostrar solo un trozo.
    todo: [AtomicI32; 4],
    /// El recuadro del input elegido, en píxeles del lienzo (ancho 0 = ninguno).
    marco: [AtomicU32; 4],
}

pub struct Pantalla {
    hwnd: HWND,
    display: Obj,
    dibujo: Box<Dibujo>,
    lugar: Option<([i32; 4], [i32; 4])>,
    encendida: bool,
}

fn ancho(t: &str) -> Vec<u16> {
    t.encode_utf16().chain([0]).collect()
}

unsafe extern "system" fn mensajes(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_NCHITTEST {
        return HTTRANSPARENT as LRESULT; // el mouse es de la interfaz, no del video
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// Rectángulo de un color, en píxeles del lienzo.
unsafe fn tira(a: &Api, x: f32, y: f32, w: f32, h: f32) {
    unsafe {
        (a.gs_matrix_push)();
        (a.gs_matrix_translate3f)(x, y, 0.0);
        (a.gs_draw_sprite)(null_mut(), 0, w.max(1.0) as u32, h.max(1.0) as u32);
        (a.gs_matrix_pop)();
    }
}

/// El borde del input elegido y sus cuatro esquinas para estirarlo. `p`: píxeles del lienzo por cada uno de la ventana.
unsafe fn marcar(a: &Api, [cx, cy, w, h]: [f32; 4], p: f32) {
    unsafe {
        let solido = (a.obs_get_base_effect)(3);
        (a.gs_effect_set_color)((a.gs_effect_get_param_by_name)(solido, c"color".as_ptr()), 0xFFFF_FFFF);
        let (x, y, g, m) = (cx - w / 2.0, cy - h / 2.0, 2.0 * p, 10.0 * p);
        while (a.gs_effect_loop)(solido, c"Solid".as_ptr()) {
            tira(a, x, y, w, g);
            tira(a, x, y + h - g, w, g);
            tira(a, x, y, g, h);
            tira(a, x + w - g, y, g, h);
            for (ex, ey) in [(x, y), (x + w, y), (x, y + h), (x + w, y + h)] {
                tira(a, ex - m / 2.0, ey - m / 2.0, m, m);
            }
        }
    }
}

unsafe extern "C" fn dibujar(param: *mut c_void, _: u32, _: u32) {
    // SAFETY: `Pantalla` quita este dibujo antes de soltar el `Dibujo`.
    let d = unsafe { &*param.cast::<Dibujo>() };
    let fuente = d.fuente.load(Ordering::Acquire);
    if !d.programa && fuente.is_null() {
        return;
    }
    let [dx, dy, tw, th] = [0, 1, 2, 3].map(|i| d.todo[i].load(Ordering::Relaxed));
    let Some((x, y, w, h)) = encajar(d.lienzo, (tw.max(0) as u32, th.max(0) as u32)) else { return };
    let (x, y) = (x + dx, y + dy);
    let a = d.api;
    unsafe {
        (a.gs_projection_push)();
        (a.gs_set_viewport)(x, y, w, h);
        (a.gs_ortho)(0.0, d.lienzo.0 as f32, 0.0, d.lienzo.1 as f32, -100.0, 100.0);
        if d.programa {
            (a.obs_render_main_texture)();
        } else {
            (a.obs_source_video_render)(fuente);
            let m = [0, 1, 2, 3].map(|i| f32::from_bits(d.marco[i].load(Ordering::Relaxed)));
            if m[2] > 0.0 {
                marcar(a, m, d.lienzo.0 as f32 / w.max(1) as f32);
            }
        }
        (a.gs_projection_pop)();
    }
}

impl Pantalla {
    /// `padre` es el HWND de la ventana de GPUI.
    pub fn nueva(api: &'static Api, padre: isize, lienzo: (u32, u32), programa: bool) -> Result<Self, String> {
        static CLASE: OnceLock<Vec<u16>> = OnceLock::new();
        // SAFETY: hilo de la interfaz; el nombre de la clase vive para siempre.
        unsafe {
            let modulo = GetModuleHandleW(std::ptr::null());
            let clase = CLASE.get_or_init(|| {
                let n = ancho("AdvVideo");
                let c = WNDCLASSW {
                    style: 0,
                    lpfnWndProc: Some(mensajes),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: modulo,
                    hIcon: null_mut(),
                    hCursor: null_mut(),
                    hbrBackground: GetStockObject(BLACK_BRUSH),
                    lpszMenuName: std::ptr::null(),
                    lpszClassName: n.as_ptr(),
                };
                RegisterClassW(&c);
                n
            });
            let hwnd = CreateWindowExW(
                WS_EX_NOPARENTNOTIFY,
                clase.as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_CLIPSIBLINGS,
                0,
                0,
                16,
                9,
                padre as HWND,
                null_mut(),
                modulo,
                std::ptr::null(),
            );
            if hwnd.is_null() {
                return Err(tf!("Windows no creó la ventana del video: {}", std::io::Error::last_os_error()));
            }
            let datos = InitData { hwnd, cx: 16, cy: 9, num_backbuffers: 1, format: 5, zsformat: 0, adapter: 0 };
            let display = (api.obs_display_create)(&datos, 0xFF00_0000);
            if display.is_null() {
                DestroyWindow(hwnd);
                return Err(t("El motor no pudo dibujar en la ventana del video.").into());
            }
            let dibujo = Box::new(Dibujo {
                api,
                lienzo,
                programa,
                fuente: AtomicPtr::new(null_mut()),
                todo: Default::default(),
                marco: Default::default(),
            });
            (api.obs_display_set_enabled)(display, false);
            (api.obs_display_add_draw_callback)(display, dibujar, (&raw const *dibujo).cast_mut().cast());
            Ok(Self { hwnd, display, dibujo, lugar: None, encendida: false })
        }
    }

    /// Qué fuente se ve (solo en la Vista previa). NULL deja la pantalla en negro.
    pub fn mostrar(&self, fuente: Obj) {
        self.dibujo.fuente.store(fuente, Ordering::Release);
    }

    /// El recuadro que se dibuja encima: (centro x, centro y, ancho, alto).
    pub fn marcar(&self, m: Option<(f32, f32, f32, f32)>) {
        let (x, y, w, h) = m.unwrap_or_default();
        self.dibujo.marco.iter().zip([x, y, w, h]).for_each(|(a, v)| a.store(v.to_bits(), Ordering::Relaxed));
    }

    /// Pone el video en su sitio, en píxeles reales de la ventana. `visto` es el trozo que queda a la vista
    /// (una miniatura a medio desplazar en la lista se recorta).
    pub fn colocar(&mut self, todo: [i32; 4], visto: [i32; 4]) {
        let [x, y, w, h] = visto;
        if w < 2 || h < 2 {
            return self.ocultar();
        }
        if self.lugar != Some((todo, visto)) {
            for (a, v) in self.dibujo.todo.iter().zip([todo[0] - x, todo[1] - y, todo[2], todo[3]]) {
                a.store(v, Ordering::Relaxed);
            }
            unsafe {
                SetWindowPos(self.hwnd, null_mut(), x, y, w, h, SWP_NOACTIVATE | SWP_NOCOPYBITS | SWP_SHOWWINDOW);
                if self.lugar.is_none_or(|(_, v)| (v[2], v[3]) != (w, h)) {
                    (self.dibujo.api.obs_display_resize)(self.display, w as u32, h as u32);
                }
            }
            self.lugar = Some((todo, visto));
        }
        if !self.encendida {
            self.encendida = true;
            unsafe {
                (self.dibujo.api.obs_display_set_enabled)(self.display, true);
                ShowWindow(self.hwnd, SW_SHOWNA);
            }
        }
    }

    /// Fuera de la vista no gasta gráfica.
    pub fn ocultar(&mut self) {
        if std::mem::take(&mut self.encendida) {
            unsafe {
                (self.dibujo.api.obs_display_set_enabled)(self.display, false);
                ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }
}

impl Drop for Pantalla {
    fn drop(&mut self) {
        let a = self.dibujo.api;
        // SAFETY: quitar el dibujo espera al que esté en curso; después ya nadie usa `dibujo` ni la ventana.
        unsafe {
            (a.obs_display_remove_draw_callback)(self.display, dibujar, (&raw const *self.dibujo).cast_mut().cast());
            (a.obs_display_destroy)(self.display);
            DestroyWindow(self.hwnd);
        }
    }
}
