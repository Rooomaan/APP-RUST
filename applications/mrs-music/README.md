# MRS Music

MRS Music is a lightweight native desktop music player written in Rust.

## Current features

- Native Windows desktop interface (no Electron or embedded browser).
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
