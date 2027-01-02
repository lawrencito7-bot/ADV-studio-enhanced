<p align="center"><img src="assets/logo_icono.png" width="104" alt="ADV Studio"></p>
<h1 align="center">ADV Studio</h1>
<p align="center">
  Live production for churches and community events, in Rust.<br>
  Scenes, audio, on-screen Bible verses, clips and streaming in one window.
</p>
<p align="center">
  <a href="README.es.md">Español</a> ·
  <a href="docs/guide.md">User guide</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="LICENSE">GPL v3</a>
</p>

![Production screen](docs/img/production.jpg)

A volunteer should be able to run the Sunday stream without learning a broadcast suite first. ADV Studio puts everything a service needs on one screen, built with [GPUI](https://gpui.rs) on top of libobs 33, the engine inside OBS. You don't need OBS installed.

## What it does

**Production**
- Preview and Program, scenes with several inputs, drag and resize on the picture, five transitions and eight overlays.
- Cameras, capture cards, screens, windows, images, videos, text, and SRT, RTSP, RTMP or HLS sources, with every OBS filter.
- Record to MP4 and stream to YouTube, Facebook or any RTMP or SRT server, two of them at the same time if you want.
- Multiview with up to 16 tiles, and a clean full-screen output for the projector.

**Moments**
- Press one button and the last 30 seconds become a clip, even while you stream.
- Scene changes, verses and titles are noted on their own. When you finish, the chapters are already inside the MP4 and ready to paste into YouTube.

![Moments noted during a service](docs/img/moments.jpg)

**Bible and text**
- Load your own Bible and put verses on air in three designs you can restyle. Long passages turn their own pages.
- Speech recognition listens to the sermon and suggests the verse being quoted. It runs on your computer and works offline (Spanish for now).
- Titles, on your own artwork if you have it, `.srt` subtitles and live captions.

![Bible screen with a verse on air](docs/img/bible.jpg)

**Audio**
- Mixer with faders, mute, solo, mono and three mixes, so the stream can sound different from the recording.
- Noise reduction, gate, compressor, limiter, equalizer, delay, and music that lowers itself when someone talks.
- Audio over the network (VBAN), and full control of Behringer X Air mixers, with a draggable equalizer.

![Audio mixer](docs/img/audio.jpg)

**From your phone**
- Scan a QR code to switch scenes, move faders, show verses, save clips and watch what's on air. No app to install.

![Phone remote](docs/img/phone.jpg)

English and Spanish interface.

## Install

Windows 10 or 11, 64-bit.

There is no published release of the Rust version yet. Every commit is built and tested on Windows: open the latest run in [Actions](../../actions), download `instalador` and run `ADV-Studio-Rust-Setup.exe`, or download `ADV-Studio-Rust` for a portable copy.

If you used the Python version, your inputs, scenes and settings are copied the first time. The old files are never modified.

## Build it

You need [Rust](https://rustup.rs) (stable) and Python 3, used only to put the engine next to the program.

```powershell
cargo build --release
pip download --no-deps --require-hashes --only-binary=:all: -d motor -r tools/motor.txt
python tools/armar.py target/release/adv-studio.exe motor dist/ADV-Studio-Rust
dist\ADV-Studio-Rust\ADV-Studio.exe
```

To work on the interface you don't need Windows or cameras: `cargo run -- --muestra` opens it with sample content, on Linux too.

## How it is tested

Besides the unit tests, every commit starts the real program on Windows. It records a video and checks the pixels, the sound and the chapters; plays a voice quoting a verse and waits for the suggestion; streams to an RTMP and an SRT server at once and looks at what arrives; drives the window from the phone API; installs the installer. See [`tools/probar_windows.py`](tools/probar_windows.py).

Not covered by those tests, because they need the hardware: physical cameras, graphics-card encoders, and a real X Air mixer.

## Credits

Based on [ADV-studio](https://github.com/aamiso/ADV-studio) by aamiso. Video by [OBS](https://obsproject.com) (GPL v2+), packaged by [pylibobs](https://github.com/jonata/pylibobs). Speech by [Vosk](https://alphacephei.com/vosk/) (Apache 2.0). Interface by [GPUI](https://gpui.rs) (Apache 2.0).

Licensed under the [GNU GPL v3](LICENSE).
