# ADV Studio en Rust

ADV Studio reescrito en Rust, con interfaz en [GPUI](https://gpui.rs) y el motor de OBS (libobs 33), el mismo que usa la versión en Python.

Basado en [ADV-studio](https://github.com/aamiso/ADV-studio) de aamiso. Licencia GPL v3.

## Estado: prueba mínima

Ya está: cámaras, pantallas, Vista previa, En vivo, Corte, Fundido y Grabar en MP4. Lee la resolución, los fps y la carpeta de grabación del ADV Studio actual, sin modificarlos.

Falta: escenas, overlays, mezclador, micrófonos, transmitir, Biblia, títulos, detección de voz, consola X Air, control remoto, actualizaciones e instalador.

## Archivos

| Archivo | Qué hace |
|---|---|
| `src/ffi.rs` | Las funciones de `obs.dll` |
| `src/motor.rs` | Arranque, fuentes, transiciones y grabación |
| `src/pantalla.rs` | Las ventanas donde OBS dibuja el video |
| `src/estudio.rs` | Qué está en Vista previa y qué En vivo |
| `src/ui.rs` | La interfaz |

## Probar

En Windows, GitHub Actions arma el programa y lo deja para descargar como `ADV-Studio-Rust`.

- `ADV-Studio.exe --colores` abre con dos colores, sin cámara.
- `ADV-Studio.exe --prueba video.mp4` graba seis segundos sin ventana.
- `cargo run -- --sin-motor --colores` muestra la interfaz sin video, también en Linux.
