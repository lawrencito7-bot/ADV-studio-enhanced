//! Lo que dicen el motor y los errores del programa, en un archivo: sirve para saber qué pasó cuando algo falla.

use crate::ffi::Api;
use std::ffi::{c_char, c_int, c_void};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static SALIDA: OnceLock<Mutex<File>> = OnceLock::new();

pub fn archivo() -> PathBuf {
    crate::config::carpeta_datos().join("registro.txt")
}

pub fn anotar(t: &str) {
    if let Some(f) = SALIDA.get() {
        let mut f = f.lock().unwrap_or_else(|e| e.into_inner());
        let _ = writeln!(f, "{} {}", chrono::Local::now().format("%H:%M:%S%.3f"), t.trim_end());
    }
}

/// Abre el registro (el anterior queda como `registro-anterior.txt`) y anota también los cierres inesperados.
pub fn empezar() {
    let r = archivo();
    let _ = r.parent().map(std::fs::create_dir_all);
    let _ = std::fs::rename(&r, r.with_file_name("registro-anterior.txt"));
    if let Ok(f) = File::create(&r) {
        let _ = SALIDA.set(Mutex::new(f));
    }
    anotar(concat!("ADV Studio ", env!("CARGO_PKG_VERSION")));
    let antes = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        anotar(&format!("CIERRE INESPERADO: {p}\n{}", std::backtrace::Backtrace::force_capture()));
        antes(p);
    }));
}

#[cfg(windows)]
unsafe extern "C" {
    fn __stdio_common_vsprintf(
        opciones: u64,
        b: *mut c_char,
        n: usize,
        formato: *const c_char,
        locale: *mut c_void,
        v: *mut c_void,
    ) -> c_int;
}

unsafe extern "C" fn del_motor(nivel: c_int, formato: *const c_char, valores: *mut c_void, _: *mut c_void) {
    // 100 error, 200 aviso, 300 información; el resto es ruido.
    if nivel > 300 {
        return;
    }
    let mut b = [0u8; 2048];
    #[cfg(windows)]
    // SAFETY: es el `vsnprintf` de Windows; la opción 2 es la que corta el texto si no cabe.
    unsafe {
        __stdio_common_vsprintf(2, b.as_mut_ptr().cast(), b.len(), formato, std::ptr::null_mut(), valores);
    }
    #[cfg(not(windows))]
    let _ = (formato, valores, &mut b);
    let n = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    let texto = String::from_utf8_lossy(&b[..n]);
    if texto.contains("without specifying a canvas") {
        return; // lo repite por cada escena y no importa
    }
    anotar(&format!("{}{}", if nivel <= 200 { "! " } else { "" }, texto));
}

/// Desde aquí el motor escribe en el registro.
pub fn escuchar_motor(api: &Api) {
    unsafe { (api.base_set_log_handler)(del_motor, std::ptr::null_mut()) };
}
