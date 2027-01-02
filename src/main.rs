//! ADV Studio en Rust: interfaz con GPUI y video con el motor de OBS (libobs 33).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod audio;
mod biblia;
mod campo;
mod config;
mod estudio;
mod ffi;
mod iconos;
mod motor;
#[cfg(any(windows, feature = "revisar-windows"))]
mod pantalla;
mod ui;

use config::Guardado;
use estudio::{Contenido, Estudio, tipo};
use motor::{Aviso, Motor};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// La carpeta del programa, donde también viven `obs.dll` y sus módulos.
pub fn carpeta() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default()
}

/// Azul en vivo y naranja en Vista previa, para probar sin cámara (0xAABBGGRR).
pub fn colores(e: &mut Estudio) {
    let Some(t) = tipo("color") else { return };
    let azul = e.agregar(t, "Azul", estudio::ajustes_de(t, &0xFF8A_4A1Eu32.to_string()));
    let b = e.nueva_escena("Naranja");
    e.ver(b);
    e.agregar(t, "Naranja", estudio::ajustes_de(t, &0xFF1E_78D2u32.to_string()));
    if let Some(u) = azul {
        e.asignar_overlay(1, Contenido::Entrada(u));
        e.ajustar_overlay(1, |a| (a.pos, a.tam, a.efecto) = ("tr".into(), 30.0, "cut".into()));
    }
}

/// `--prueba salida.mp4`: graba unos segundos sin ventana con un fundido, un overlay y un título, y termina.
fn prueba(ruta: PathBuf) -> Result<String, String> {
    let motor = Motor::iniciar(&carpeta(), config::Config::default())?;
    let mut e = Estudio::nuevo(Some(motor), Guardado::default(), false);
    let (version, faltan) = e.motor.as_ref().map(|m| (m.version.clone(), m.sin_cargar.join(", "))).unwrap_or_default();
    let aparatos: Vec<_> = estudio::TIPOS.iter().flat_map(|t| e.aparatos(t)).map(|a| a.nombre).collect();
    colores(&mut e);
    let esperar = |e: &mut Estudio, s: f32| {
        let fin = std::time::Instant::now() + Duration::from_secs_f32(s);
        while std::time::Instant::now() < fin {
            e.revisar();
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    esperar(&mut e, 1.0);
    e.motor.as_mut().ok_or("sin motor")?.grabar(ruta)?;
    esperar(&mut e, 2.0);
    e.pasar("fade");
    if e.mensaje.1 {
        return Err(format!("El fundido no arrancó: {}", e.mensaje.0));
    }
    esperar(&mut e, 1.5);
    e.alternar_overlay(1);
    e.mostrar_titulo("ADV Studio", "Prueba");
    esperar(&mut e, 2.5);
    if e.mensaje.1 {
        return Err(e.mensaje.0);
    }
    e.motor.as_mut().ok_or("sin motor")?.parar_grabacion();
    let fin = loop {
        if let Some(a) = e.motor.as_mut().and_then(Motor::revisar) {
            break a;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    e.apagar();
    match fin {
        Aviso::Guardada(r) => Ok(format!(
            "OBS {version}\nAparatos: {}\nMódulos sin cargar: {faltan}\nGrabado: {}",
            aparatos.join(", "),
            r.display()
        )),
        otro => Err(format!("{otro:?}")),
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
        muestra: args.iter().any(|a| a == "--muestra"),
        colores: args.iter().any(|a| a == "--colores"),
    });
}
