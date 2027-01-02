//! ADV Studio en Rust: interfaz con GPUI y video con el motor de OBS (libobs 33).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod actualizar;
mod atajos;
mod audio;
mod biblia;
mod campo;
mod citas;
mod config;
mod estudio;
mod ffi;
mod iconos;
mod idioma;
mod medios;
mod momentos;
mod motor;
#[cfg(any(windows, feature = "revisar-windows"))]
mod pantalla;
mod propiedades;
mod prueba;
mod red;
mod red_audio;
mod registro;
mod remoto;
mod tarjeta;
mod ui;
mod voz;
mod xair;

use std::path::{Path, PathBuf};

/// La carpeta del programa, donde también viven `obs.dll` y sus módulos.
pub fn carpeta() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default()
}

/// Mientras algo sale al aire, la computadora no se duerme ni apaga la pantalla.
pub fn despierta(si: bool) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
        // SAFETY: solo cambia una preferencia de este hilo.
        unsafe { SetThreadExecutionState(if si { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
    }
    let _ = si;
}

fn main() {
    registro::empezar();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [modo, ruta] = args.as_slice()
        && modo.starts_with("--prueba")
    {
        std::process::exit(prueba::correr(modo, ruta.into()));
    }
    idioma::usar(if args.iter().any(|a| a == "--english") { true } else { idioma::sistema_en_ingles() });
    ui::abrir(ui::Opciones {
        muestra: args.iter().any(|a| a == "--muestra"),
        colores: args.iter().any(|a| a == "--colores"),
    });
}
