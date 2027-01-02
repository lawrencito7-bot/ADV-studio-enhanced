//! ADV Studio en Rust: interfaz con GPUI y video con el motor de OBS (libobs 33).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod config;
mod estudio;
mod ffi;
mod motor;
#[cfg(any(windows, feature = "revisar-windows"))]
mod pantalla;
mod ui;

use config::Config;
use estudio::Estudio;
use motor::{Efecto, Motor};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// La carpeta del programa, donde también viven `obs.dll` y sus módulos.
pub fn carpeta() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default()
}

/// `--prueba salida.mp4`: graba unos segundos sin ventana, pasando de un color a otro, y termina.
fn prueba(ruta: PathBuf) -> Result<String, String> {
    let cfg = Config::default();
    let mut e = Estudio::nuevo(Some(Motor::iniciar(&carpeta(), cfg.clone())?), cfg);
    let (version, faltan) = e.motor.as_ref().map(|m| (m.version.clone(), m.sin_cargar.join(", "))).unwrap_or_default();
    let aparatos: Vec<_> = e.disponibles.iter().map(|d| d.nombre.clone()).collect();
    let colores: Vec<_> = e.disponibles.iter().filter(|d| matches!(d.origen, motor::Origen::Color(_))).cloned().collect();
    for c in &colores {
        e.agregar(c);
    }
    std::thread::sleep(Duration::from_secs(1));
    e.motor.as_mut().ok_or("sin motor")?.grabar(ruta.clone())?;
    std::thread::sleep(Duration::from_secs(3));
    e.pasar(Efecto::Fundido);
    if e.en_vivo != Some(2) {
        return Err(format!("El fundido no arrancó: {}", e.mensaje.0));
    }
    std::thread::sleep(Duration::from_secs(3));
    e.motor.as_mut().ok_or("sin motor")?.detener();
    let fin = loop {
        if let Some(a) = e.motor.as_mut().and_then(Motor::revisar) {
            break a;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    e.apagar();
    match fin {
        motor::Aviso::Guardada(r) => Ok(format!(
            "OBS {version}\nAparatos: {}\nMódulos sin cargar: {faltan}\nGrabado: {}",
            aparatos.join(", "),
            r.display()
        )),
        motor::Aviso::Cortada(t) => Err(t),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [modo, ruta] = args.as_slice()
        && modo == "--prueba"
    {
        let (texto, codigo) = match prueba(ruta.into()) {
            Ok(t) => (t, 0),
            Err(t) => (format!("ERROR: {t}"), 1),
        };
        // Sin consola en Windows: el resultado queda junto al video.
        let _ = std::fs::write(Path::new(ruta).with_extension("txt"), &texto);
        println!("{texto}");
        std::process::exit(codigo);
    }
    ui::abrir(ui::Opciones {
        sin_motor: args.iter().any(|a| a == "--sin-motor"),
        colores: args.iter().any(|a| a == "--colores"),
    });
}
