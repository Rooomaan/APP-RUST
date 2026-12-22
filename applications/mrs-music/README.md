# MRS Music

MRS Music is a lightweight native desktop music player written in Rust.

## Core player features

- Persistent local library, restored on next launch.
- Import individual audio files or recursively scan a folder.
- Search the library, liked tracks, playlists and queue.
- Like/unlike tracks.
- Create playlists and add or remove tracks.
- Playback queue with enqueue and remove actions.
- Play, pause, previous, next, shuffle and repeat-off/repeat-all/repeat-one.
- Playback position and seeking when supported by the decoder.
- Volume control.
- Dark liquid-glass-inspired interface.
- Native desktop UI: no Electron or embedded Chromium runtime.

## Performance design

- No continuous blur, shader effects, animated backgrounds or visualizer.
- Event-driven redraw while idle; low-frequency refresh during playback.
- Release profile uses optimization, thin LTO, one codegen unit and stripped symbols.

## Supported audio

The file picker currently accepts MP3, FLAC, WAV, OGG, Opus, M4A, AAC and AIFF. Actual codec support depends on the enabled Symphonia decoders.

## Build

Install the stable Rust toolchain, then run:

```powershell
cargo check
cargo run --release
```

## Scope

This version is a local music player. It does not stream the Spotify catalogue, import Spotify playlists, or access Spotify account data. Those require supported Spotify platform access and are not simulated by this app.


## Metadata, artwork and queue

- Reads embedded audio tags for title, artist and album using Lofty; filenames remain a fallback when tags are missing.
- Extracts embedded cover artwork to the local MRS Music cache and displays the current track cover in the player bar.
- Search includes title, artist and album.
- Sort modes: title, artist, album, filename and full path.
- Queue entries can be moved up and down without changing the library order.
- Registers operating-system media controls through Souvlaki, including play, pause, next and previous; metadata is published to the OS media session.
