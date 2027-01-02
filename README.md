# ADV Studio en Rust

ADV Studio reescrito en Rust, con interfaz en [GPUI](https://gpui.rs) y el motor de OBS (libobs 33), el mismo que usa la versión en Python.

Basado en [ADV-studio](https://github.com/aamiso/ADV-studio) de aamiso. Licencia GPL v3.

## Estado: en desarrollo

Ya está:

- Producción: escenas con varios inputs, miniaturas, Vista previa y En vivo, cinco transiciones, 8 overlays, títulos y línea de tiempo de los videos.
- Inputs: cámaras, pantallas, imágenes, videos, streams por red, textos, micrófonos y audio de la PC.
- Audio: faders, medidores, Mute, Solo, Mono y mezclas Master, A y B.
- Biblia: desde un archivo JSON, TXT o el ZIP de BibleAquifer, en franja o a pantalla completa.
- Grabar en MP4 y transmitir por RTMP o SRT.

La primera vez copia los ajustes, inputs y escenas del ADV Studio en Python, sin modificar los de él. Lo suyo queda en `%APPDATA%\ADV-Studio-Rust`.

Falta: detección de voz, consola X Air, audio por WiFi (VBAN), control remoto, Multiview, subtítulos, lista de reproducción, editor de filtros, diseños de versículos, actualizaciones e instalador.

## Archivos

| Archivo | Qué hace |
|---|---|
| `src/ffi.rs` | Las funciones de `obs.dll` |
| `src/motor.rs` | El motor: fuentes, escenas, overlays, grabar y transmitir |
| `src/audio.rs` | Medidores y curva de los faders |
| `src/pantalla.rs` | Las ventanas donde OBS dibuja el video |
| `src/estudio.rs` | El estado del programa y lo que se guarda |
| `src/config.rs` | El archivo de configuración |
| `src/biblia.rs` | Lectura y búsqueda en la Biblia |
| `src/ui.rs`, `src/ui/` | La interfaz |
| `src/campo.rs` | Campo de texto, basado en un ejemplo de GPUI (Apache 2.0) |

## Probar

En Windows, GitHub Actions arma el programa y lo deja para descargar como `ADV-Studio-Rust`.

- `ADV-Studio.exe --colores` abre con dos colores, sin cámara.
- `ADV-Studio.exe --prueba video.mp4` graba seis segundos sin ventana.
- `cargo run -- --muestra` abre la interfaz con contenido de muestra y sin video, también en Linux.
