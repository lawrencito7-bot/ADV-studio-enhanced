//! Pruebas del programa completo en Windows, sin nadie mirando (las usa `tools/probar_windows.py`).

use crate::biblia::Biblia;
use crate::config::Guardado;
use crate::estudio::{self, Contenido, Estudio, Objetivo, tipo};
use crate::motor::Motor;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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

fn empezar(carpeta: &Path) -> Result<Estudio, String> {
    let mut g = Guardado::default();
    g.cfg.carpeta = carpeta.into();
    let m = Motor::iniciar(&crate::carpeta(), g.cfg.clone())?;
    Ok(Estudio::nuevo(Some(m), g, false))
}

/// Deja pasar el tiempo atendiendo todo, como hace la ventana. Falla si aparece un problema.
/// Corre una prueba con el motor encendido y lo apaga siempre, también si falló.
fn con_motor(carpeta: &Path, f: impl FnOnce(&mut Estudio) -> Result<String, String>) -> Result<String, String> {
    let mut e = empezar(carpeta)?;
    let r = f(&mut e);
    e.apagar();
    r
}

fn esperar(e: &mut Estudio, s: f32) -> Result<(), String> {
    let fin = Instant::now() + Duration::from_secs_f32(s);
    while Instant::now() < fin {
        e.revisar();
        if e.mensaje.1 {
            return Err(e.mensaje.0.clone());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// Graba unos segundos con un fundido, un overlay, un filtro, audio por la red, un clip y un título.
fn grabar(e: &mut Estudio) -> Result<String, String> {
    let (version, faltan) = e.motor.as_ref().map(|m| (m.version.clone(), m.sin_cargar.join(", "))).unwrap_or_default();
    let aparatos: Vec<_> = estudio::TIPOS.iter().flat_map(|t| e.aparatos(t)).map(|a| a.nombre).collect();
    colores(e);
    let wifi =
        tipo("wifi").and_then(|t| e.agregar(t, "Consola", estudio::ajustes_de(t, "6980"))).ok_or("no se pudo abrir el audio por WiFi")?;
    let naranja = e.entradas[1].uid;
    let filtros = (e.filtros_posibles(naranja), e.filtros_posibles(wifi));
    // Una corrección de color que no cambia nada, puesta y ajustada como lo hace la interfaz.
    let n = e.agregar_filtro(naranja, "color_filter_v2", "Color").ok_or("sin filtros")?;
    let (props, _) = e.propiedades(Objetivo::Filtro(naranja, n));
    e.poner_propiedad(Objetivo::Filtro(naranja, n), &json!({"gamma": 0.0}));
    e.alternar_efecto(wifi, "limiter");
    e.poner_efecto(wifi, "eq", "low", 2.0);
    esperar(e, 1.0)?;
    e.grabar_o_parar();
    esperar(e, 2.0)?;
    e.pasar("fade");
    esperar(e, 1.5)?;
    e.alternar_overlay(1);
    e.mostrar_titulo("ADV Studio", "Prueba");
    esperar(e, 1.5)?;
    let nivel = e.entrada(wifi).map_or(-100., |e| e.nivel);
    e.marcar("Testimonio");
    e.guardar_clip();
    esperar(e, 3.0)?;
    let clip = e.momentos.lista.iter().any(|m| m.clase == crate::momentos::Clase::Clip);
    e.grabar_o_parar();
    esperar(e, 2.0)?;
    let fin = e.mensaje.0.clone();
    Ok(format!(
        "OBS {version}\nAparatos: {}\nMódulos sin cargar: {faltan}\nFiltros: {} de video, {} de audio; opciones del de color: {}\nNivel del audio por WiFi: {nivel:.0} dB\nClip: {clip}\n{fin}",
        aparatos.join(", "),
        filtros.0.len(),
        filtros.1.len(),
        props.len(),
    ))
}

/// Transmite a la vez por RTMP y por SRT a un servidor de la propia PC.
fn transmitir(e: &mut Estudio) -> Result<String, String> {
    colores(e);
    (e.cfg.servidor, e.cfg.clave) = ("rtmp://127.0.0.1:1935/live".into(), "uno".into());
    e.cfg.poner_otro("stream2_on", true.into());
    e.cfg.poner_otro("stream2_url", "srt://127.0.0.1:8890?streamid=publish:dos".into());
    esperar(e, 1.0)?;
    e.transmitir();
    esperar(e, 15.0)?;
    let (al_aire, salud) = (e.transmitiendo(), e.motor.as_ref().and_then(Motor::salud));
    e.parar_transmision();
    esperar(e, 4.0)?;
    let fin = e.mensaje.0.clone();
    // Un servidor que no existe: tiene que rendirse y decir por qué.
    e.cfg.poner_otro("stream2_on", false.into());
    e.cfg.servidor = "rtmp://127.0.0.1:9/live".into();
    e.transmitir();
    let limite = Instant::now() + Duration::from_secs(30);
    while e.transmitiendo().is_some() && Instant::now() < limite {
        e.revisar();
        std::thread::sleep(Duration::from_millis(50));
    }
    let fallo = e.mensaje.0.clone();
    Ok(format!("Al aire: {al_aire:?}\nCuadros, perdidos, congestión, reconectando: {salud:?}\n{fin}\nServidor que no existe: {fallo}"))
}

/// Escucha un audio con alguien citando un versículo y espera que lo sugiera. Descarga el modelo de verdad.
fn voz(e: &mut Estudio, audio: &Path) -> Result<String, String> {
    e.biblia = Some(Biblia::de_texto("Juan 3:16 Porque de tal manera\nJuan 3:17 Porque no envió\nSalmos 23:1 Jehová es mi pastor\n"));
    let t = tipo("video").ok_or("sin video")?;
    e.cfg.poner_otro("voice_input", json!("in:Predicación"));
    if !crate::voz::modelo_listo(&e.modelo_voz()) {
        e.bajar_modelo();
        while e.bajando.is_some() {
            esperar(e, 0.5)?;
        }
    }
    e.agregar(t, "Predicación", estudio::ajustes_de(t, &audio.to_string_lossy())).ok_or("no se pudo abrir el audio")?;
    e.cfg.poner_otro("voice_live_subs", true.into());
    e.oir();
    let fin = Instant::now() + Duration::from_secs(90);
    while e.voz.cargando && Instant::now() < fin {
        esperar(e, 0.2)?;
    }
    let listo = format!("Reconocedor listo: {}", !e.voz.cargando);
    e.video_reiniciar(); // desde el principio, ahora que ya escucha
    let fin = Instant::now() + Duration::from_secs(40);
    let (mut subtitulos, mut nivel, mut parcial) = (false, 0f32, String::new());
    while e.voz.sugerencias.citas.is_empty() && Instant::now() < fin {
        esperar(e, 0.1)?;
        subtitulos |= e.letrero_visible(crate::estudio::Letrero::Subtitulos);
        nivel = nivel.max(e.voz.nivel);
        if !e.voz.ahora.is_empty() {
            parcial.clone_from(&e.voz.ahora);
        }
    }
    let cita = e.voz.sugerencias.citas.first().map(|c| c.pasaje.cita());
    let texto = e.voz.texto();
    e.sugerencia(0, true);
    esperar(e, 0.5)?;
    let cita = cita.ok_or(format!("no sugirió ningún versículo. {listo}. Nivel más alto: {nivel:.3}. Parcial: {parcial}. Oyó: {texto}"))?;
    Ok(format!("Oyó: {texto}\nSugirió: {cita}\nSubtítulos en vivo: {subtitulos}"))
}

/// Corre la prueba pedida y deja el resultado en un archivo (en Windows el programa no tiene consola).
pub fn correr(modo: &str, ruta: PathBuf) -> i32 {
    let r = match modo {
        "--prueba-voz" => con_motor(&std::env::temp_dir(), |e| voz(e, &ruta)),
        "--prueba-transmitir" => con_motor(&ruta, transmitir),
        _ => con_motor(&ruta, grabar),
    };
    let (texto, codigo) = match r {
        Ok(t) => (t, 0),
        Err(t) => (format!("ERROR: {t}"), 1),
    };
    let salida = if ruta.is_dir() { ruta.join("prueba.txt") } else { ruta.with_extension("txt") };
    let _ = std::fs::write(salida, &texto);
    println!("{texto}");
    codigo
}
