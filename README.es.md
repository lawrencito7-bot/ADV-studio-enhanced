<p align="center"><img src="assets/logo_icono.png" width="104" alt="ADV Studio"></p>
<h1 align="center">ADV Studio</h1>
<p align="center">
  Producción en vivo para iglesias y eventos, en Rust.<br>
  Escenas, audio, versículos en pantalla, clips y transmisión en una sola ventana.
</p>
<p align="center">
  <a href="README.md">English</a> ·
  <a href="docs/guia.md">Guía de uso</a> ·
  <a href="CONTRIBUTING.md">Cómo ayudar</a> ·
  <a href="LICENSE">GPL v3</a>
</p>

![Pantalla de Producción](docs/img/produccion.jpg)

Un voluntario tiene que poder manejar la transmisión del domingo sin estudiar antes un programa de televisión. ADV Studio pone en una pantalla todo lo que necesita un culto. Está hecho con [GPUI](https://gpui.rs) sobre libobs 33, el motor de OBS. No hace falta tener OBS instalado.

## Qué hace

**Producción**
- Vista previa y En vivo, escenas con varios inputs que se arrastran y estiran sobre la imagen, cinco transiciones y ocho overlays.
- Cámaras, capturadoras, pantallas, ventanas, imágenes, videos, textos y fuentes SRT, RTSP, RTMP o HLS, con todos los filtros de OBS.
- Graba en MP4 y transmite a YouTube, Facebook o cualquier servidor RTMP o SRT, a dos a la vez si quieres.
- Multiview de hasta 16 cuadros y una salida limpia a pantalla completa para el proyector.

**Momentos**
- Presionas un botón y los últimos 30 segundos quedan guardados como clip, aunque estés transmitiendo.
- Los cambios de escena, los versículos y los títulos se anotan solos. Al terminar, los capítulos ya están dentro del MP4 y listos para pegar en YouTube.

![Momentos anotados durante un culto](docs/img/momentos.jpg)

**Biblia y textos**
- Cargas tu propia Biblia y muestras versículos con tres diseños que puedes cambiar. Los pasajes largos pasan de página solos.
- Escucha la predicación y sugiere el versículo que se está citando. Funciona en tu computadora, sin internet.
- Títulos, también sobre la imagen de tu iglesia, subtítulos `.srt` y subtítulos en vivo.

![Pantalla de Biblia con un versículo al aire](docs/img/biblia.jpg)

**Audio**
- Mezclador con faders, Mute, Solo, Mono y tres mezclas: la transmisión puede sonar distinta a la grabación.
- Reducción de ruido, puerta, compresor, limitador, ecualizador, retraso y música que baja sola cuando alguien habla.
- Audio por la red (VBAN) y control completo de las consolas Behringer X Air, con un ecualizador que se arrastra.

![Mezclador de audio](docs/img/audio-es.jpg)

**Desde el celular**
- Escaneas un código para cambiar escenas, mover volúmenes, mostrar versículos, guardar clips y ver lo que sale al aire. Sin instalar nada.

![Control desde el celular](docs/img/celular.jpg)

La interfaz está en español y en inglés.

## Instalar

Windows 10 u 11 de 64 bits.

La versión en Rust todavía no tiene un lanzamiento publicado. Cada cambio se arma y se prueba en Windows: abre la corrida más nueva en [Actions](../../actions), descarga `instalador` y ejecuta `ADV-Studio-Rust-Setup.exe`, o descarga `ADV-Studio-Rust` para usarlo sin instalar.

Si usabas la versión en Python, la primera vez se copian tus inputs, escenas y ajustes. Los archivos de antes no se modifican.

## Compilarlo

Necesitas [Rust](https://rustup.rs) y Python 3, que solo se usa para poner el motor junto al programa.

```powershell
cargo build --release
pip download --no-deps --require-hashes --only-binary=:all: -d motor -r tools/motor.txt
python tools/armar.py target/release/adv-studio.exe motor dist/ADV-Studio-Rust
dist\ADV-Studio-Rust\ADV-Studio.exe
```

Para trabajar en la interfaz no hace falta Windows ni cámaras: `cargo run -- --muestra` la abre con contenido de muestra, también en Linux.

## Cómo se prueba

Además de las pruebas del código, cada cambio abre el programa de verdad en Windows. Graba un video y revisa la imagen, el sonido y los capítulos; reproduce una voz que cita un versículo y espera la sugerencia; transmite a la vez a un servidor RTMP y a uno SRT y mira lo que llega; maneja la ventana como lo haría el celular; e instala el instalador. Está en [`tools/probar_windows.py`](tools/probar_windows.py).

Esas pruebas no cubren lo que necesita el aparato: cámaras físicas, codificar con la tarjeta gráfica y una consola X Air real.

## Créditos

Basado en [ADV-studio](https://github.com/aamiso/ADV-studio) de aamiso. Video: [OBS](https://obsproject.com) (GPL v2+), empaquetado por [pylibobs](https://github.com/jonata/pylibobs). Voz: [Vosk](https://alphacephei.com/vosk/) (Apache 2.0). Interfaz: [GPUI](https://gpui.rs) (Apache 2.0).

Licencia [GNU GPL v3](LICENSE).
