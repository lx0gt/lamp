# lamp: Rust + GPUI rewrite

Work in progress on the `rust-rewrite` branch. The Tauri app in `src-tauri/` is untouched and still ships from `main`.

## Goal
One native Rust app: no JavaScript UI and no hidden YouTube Music window.

| Service | How it plays |
|---|---|
| YouTube Music | `rustypipe`, straight to YouTube Music's API |
| Spotify | `librespot` (Premium), each user brings their own Client ID |
| Apple Music | Windows: hidden audio-only WebView2 running MusicKit JS · Mac: native MusicKit |

## Status (Dec 2026)
| Phase | State |
|---|---|
| 0 · Tests | WebView2 DRM ✅ · YTM search ✅ · pure-Rust YTM playback blocked by YouTube's bot check → hybrid |
| 1 · Base app | built, untested on a PC |
| 2 · YouTube Music | built (Home, library, playlists, lyrics, island, Discord, video view), untested |
| 3 · Spotify | built (librespot + your own Client ID), untested |
| 4 · Apple Music | Windows built (MusicKit JS page), untested · Mac native MusicKit not started |
| 5 · Ship | updater (rust-v* pre-releases), manual release workflow, Mac CI build |

## Layout
```
crates/lamp-core    tracks, queue, the Source trait every service implements
crates/lamp-audio   fetch, decode (symphonia), play (cpal)
crates/lamp-ytm     YouTube Music: search, home, library, lyrics (rustypipe, vendored with a 2026 decoder fix)
crates/lamp-webplay hidden pages that make the sound: YouTube Music, Apple Music (MusicKit JS)
crates/lamp-shelf   the 3D record shelf (wgpu): room, sleeves, vinyl, VHS and digicam looks
crates/lamp-spotify Spotify: Web API with your own Client ID + librespot playback
crates/lamp-app     the GPUI app (binary: lamp)
tools/ytm-probe     Phase 0 test: search + play YouTube Music in pure Rust
tools/apple-probe   Phase 0 test: can WebView2 play Apple Music's DRM audio?
```

## Phase 0 tests (run on a real PC)
```
cargo run -p ytm-probe -- "midnight city m83"          # should search, then play through your speakers
cargo run -p ytm-probe -- --check "midnight city m83"  # same, but only downloads and decodes
cargo run -p apple-probe                               # lists the DRM systems WebView2 has
set APPLE_DEV_TOKEN=<token> && cargo run -p apple-probe   # signs in and plays a real song for 8s
cargo run -p lamp-app                                  # the app shell
```
Or grab the .exe files from the "rust rewrite (Windows)" workflow run on GitHub.

## Seeing it without a PC
The shelf renders to PNGs: `cargo run --release -p lamp-shelf --example snap -- out_dir`. The app itself also runs on
Linux/X11 (no sound there: the web players need Windows or macOS), which is handy for checking the UI.

## Releasing
Actions → **rust release** → Run workflow. It publishes `rust-v<version>` as a pre-release with `lamp.exe`;
Rust builds of lamp offer it as an update. Bump `version` in the root `Cargo.toml` first. The old Tauri lamp
(build-N releases) is never offered these.

## Setting up each service (in lamp: Accounts & settings)
- **YouTube Music:** works signed out. Connect library = Google code at google.com/device. If songs won't play,
  open the player page and sign in there too.
- **Spotify (Premium):** developer.spotify.com → Create app → redirect URI `http://127.0.0.1:8989/login`, Web API →
  paste the Client ID → Connect library → Connect playback (both open your browser once).
- **Apple Music:** Apple Developer account → MusicKit key → developer token → paste → Sign in to Apple Music.
