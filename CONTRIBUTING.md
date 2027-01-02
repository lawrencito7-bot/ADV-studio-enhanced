# Contributing

Issues and pull requests are welcome in English or Spanish. / Puedes escribir en español o en inglés.

## Before you start

- For a bug, include your Windows version, the steps, and `%APPDATA%\ADV-Studio-Rust\registro.txt`. Remove anything private first.
- For a new feature, open an issue first so we can agree on how it should work.

## Working on the code

The code and its comments are in Spanish. Interface texts are written in Spanish inside `t("...")` or `tf!("...")`, and their English version goes in `assets/en.tsv`; a test fails if one is missing.

```sh
cargo run -- --muestra            # the interface with sample content, no video (Linux or Windows)
cargo test
cargo clippy --features revisar-windows   # also checks the Windows-only code from Linux
cargo fmt
```

On Linux you need the `libxkbcommon` development packages.

| File | What it does |
|---|---|
| `src/ffi.rs`, `src/motor.rs` | The OBS engine: sources, scenes, outputs, clips |
| `src/propiedades.rs` | Options and filters of any OBS source |
| `src/pantalla.rs` | The native windows where OBS draws the video |
| `src/estudio.rs`, `src/estudio/` | Program state and everything the user can do. Works without an engine, which is how it is tested |
| `src/ui.rs`, `src/ui/` | The interface |
| `src/biblia.rs`, `src/citas.rs`, `src/voz.rs` | Bible, spoken references, speech recognition |
| `src/tarjeta.rs` | Draws verses and titles |
| `src/momentos.rs` | Moments and YouTube chapters |
| `src/remoto.rs`, `assets/remoto.html` | Phone control |
| `src/xair.rs`, `src/red_audio.rs` | X Air mixers (OSC) and network audio (VBAN) |
| `tools/` | Builds the program folder and tests it on Windows |

Two rules keep the video safe:

1. OBS draws its video in child windows that sit on top of the interface, so nothing can be painted over them. Settings open as sheets in the lower half instead of popups.
2. Every change goes through `Ventana::hacer`, which updates the video windows before releasing anything they might still be drawing.

## Good places to help

- English speech recognition and spoken references (`src/citas.rs` only knows Spanish).
- Another interface language: `assets/en.tsv` shows what it takes.
- Trying it with your camera, graphics card or X Air mixer and reporting how it went.
