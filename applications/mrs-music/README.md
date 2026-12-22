# MRS Music

MRS Music is a lightweight native desktop music player written in Rust.

## Interface and performance

- Native egui desktop UI: no Electron, Chromium or embedded web runtime.
- Dark liquid-glass-inspired surfaces, restrained translucency, fine borders and a mint accent.
- No real-time blur, shader effects, animated backgrounds or always-running visualizer.
- Event-driven redraw while idle; low-frequency refresh only during playback.
- Release profile uses optimization, thin LTO, one codegen unit and stripped symbols.

## Features

- Add individual audio files or recursively scan a folder.
- Search the local library.
- Play, pause, next, previous and volume control.
- Audio decoding through Rodio/Symphonia.

Supported extensions currently advertised by the file picker: MP3, FLAC, WAV, OGG, Opus, M4A, AAC and AIFF. Actual codec support depends on the enabled Symphonia decoders.

## Build

Install the stable Rust toolchain, then run:

```powershell
cargo check
cargo run --release
```

The project currently plays local files only. It does not scrape Spotify, bypass Spotify access controls, or stream Spotify catalogue audio.
