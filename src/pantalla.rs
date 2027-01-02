//! Una ventana hija de Windows dentro de la ventana de GPUI, donde libobs dibuja el video directo desde la gráfica.
//! GPUI pinta por debajo de las ventanas hijas, así que el video siempre queda encima de la interfaz.

use crate::ffi::{Api, InitData, Obj};
use crate::motor::encajar;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BLACK_BRUSH, GetStockObject};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HTTRANSPARENT, RegisterClassW, SW_HIDE, SWP_NOACTIVATE,
    SWP_NOCOPYBITS, SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WM_NCHITTEST, WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS,
    WS_EX_NOPARENTNOTIFY,
};

/// Lo que lee el hilo gráfico de libobs en cada cuadro.
struct Dibujo {
    api: &'static Api,
    lienzo: (u32, u32),
    /// `true`: la mezcla que sale al aire. `false`: la fuente de `fuente`.
    programa: bool,
    fuente: AtomicPtr<c_void>,
}

pub struct Pantalla {
    hwnd: HWND,
    display: Obj,
    dibujo: Box<Dibujo>,
    lugar: Option<[i32; 4]>,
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

unsafe extern "C" fn dibujar(param: *mut c_void, cx: u32, cy: u32) {
    // SAFETY: `Pantalla` quita este dibujo antes de soltar el `Dibujo`.
    let d = unsafe { &*param.cast::<Dibujo>() };
    let fuente = d.fuente.load(Ordering::Acquire);
    if !d.programa && fuente.is_null() {
        return;
    }
    let Some((x, y, w, h)) = encajar(d.lienzo, (cx, cy)) else { return };
    let a = d.api;
    unsafe {
        (a.gs_projection_push)();
        (a.gs_set_viewport)(x, y, w, h);
        (a.gs_ortho)(0.0, d.lienzo.0 as f32, 0.0, d.lienzo.1 as f32, -100.0, 100.0);
        if d.programa {
            (a.obs_render_main_texture)();
        } else {
            (a.obs_source_video_render)(fuente);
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
                return Err(format!("Windows no creó la ventana del video: {}", std::io::Error::last_os_error()));
            }
            let datos = InitData { hwnd, cx: 16, cy: 9, num_backbuffers: 1, format: 5, zsformat: 0, adapter: 0 };
            let display = (api.obs_display_create)(&datos, 0xFF00_0000);
            if display.is_null() {
                DestroyWindow(hwnd);
                return Err("El motor no pudo dibujar en la ventana del video.".into());
            }
            let dibujo = Box::new(Dibujo { api, lienzo, programa, fuente: AtomicPtr::new(null_mut()) });
            (api.obs_display_add_draw_callback)(display, dibujar, (&raw const *dibujo).cast_mut().cast());
            Ok(Self { hwnd, display, dibujo, lugar: None })
        }
    }

    /// Qué fuente se ve (solo en la Vista previa). NULL deja la pantalla en negro.
    pub fn mostrar(&self, fuente: Obj) {
        self.dibujo.fuente.store(fuente, Ordering::Release);
    }

    /// Pone el video en su sitio, en píxeles reales de la ventana.
    pub fn colocar(&mut self, lugar: [i32; 4]) {
        if self.lugar == Some(lugar) {
            return;
        }
        let [x, y, w, h] = lugar;
        unsafe {
            if w < 2 || h < 2 {
                ShowWindow(self.hwnd, SW_HIDE);
            } else {
                SetWindowPos(self.hwnd, null_mut(), x, y, w, h, SWP_NOACTIVATE | SWP_NOCOPYBITS | SWP_SHOWWINDOW);
                (self.dibujo.api.obs_display_resize)(self.display, w as u32, h as u32);
            }
        }
        self.lugar = Some(lugar);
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
