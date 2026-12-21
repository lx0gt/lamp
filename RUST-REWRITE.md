# lamp: Rust + GPUI rewrite

Work in progress on the `rust-rewrite` branch. The Tauri app in `src-tauri/` is untouched and still ships from `main`.

## Goal
One native Rust app: no JavaScript UI and no hidden YouTube Music window.

| Service | How it plays |
|---|---|
| YouTube Music | `rustypipe`, straight to YouTube Music's API |
| Spotify | `librespot` (Premium), each user brings their own Client ID |
| Apple Music | Windows: hidden audio-only WebView2 running MusicKit JS · Mac: native MusicKit |

## Layout
```
crates/lamp-core    tracks, queue, the Source trait every service implements
crates/lamp-audio   fetch, decode (symphonia), play (cpal)
crates/lamp-ytm     YouTube Music source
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
