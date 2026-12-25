# midnite lamp

A music player for YouTube Music, Spotify, Apple Music and your own files. Native, in Rust and GPUI. lx0's idea and look, first made as a Tauri app (in the history up to 5b91a9d).

**Get it:** [midnite-lamp-setup.exe for Windows](https://github.com/lx0gt/lamp/releases/download/rust-latest/midnite-lamp-setup.exe). It keeps itself up to date.

| Service | How it plays |
|---|---|
| YouTube Music | data: `rustypipe`, straight to YouTube Music's API · sound: a hidden page |
| Spotify | `librespot` (Premium) |
| Apple Music | a hidden music.apple.com page |

## Status
What's in it: `crates/lamp-app/src/notes.rs` (shown in the app under Settings → what's new).

Pure-Rust YouTube playback is blocked by YouTube's bot check, so a hidden page makes that sound (data is all Rust).

## Layout
```
crates/lamp-core    tracks, queue, the Source trait every service implements
crates/lamp-audio   fetch, decode (symphonia), play (cpal)
crates/lamp-ytm     YouTube Music: search, home, library, lyrics (rustypipe, vendored with a 2026 decoder fix)
crates/lamp-webplay hidden pages that make the sound: YouTube Music, Apple Music
crates/lamp-shelf   everything 3D (wgpu): record store (scene.wgsl), pocket player (pocket.wgsl), cover flow (flow.wgsl), and small drawings (canvas.rs)
crates/lamp-motion  artists' films and lettering, and moving album covers, from Apple Music's public pages (H.264 by openh264)
crates/lamp-spotify Spotify: one browser sign-in, then librespot for library, search and playback
crates/lamp-app     the GPUI app (binary: lamp)
  main, services, player     state, the three services behind one set of calls, playback
  connect                    signing in: the welcome and the one sheet for every service
  view, desk, stage, shelf   the pages: frame + lists, Home + Settings, Now playing, the record store
  find, clip                the one search + artist/album/mood pages; music videos beside any song
  island, rope, ghost        the pocket player, its cable, and the see-through layer they live on
  room, theme, ui, icons     lamp's look: light from the cover, colours, shared pieces
  hue, together, tray        lights, listening together, Windows tray
tools/ytm-probe     test: search and play YouTube Music
tools/apple-probe   test: can WebView2 play Apple Music's songs?
```

## Run it
```
cargo run --release -p lamp-app
cargo test --release -p lamp-core -p lamp-spotify -p lamp-app -p lamp-shelf -p lamp-audio
```

## Seeing it without a PC
The record store renders to PNGs: `cargo run --release -p lamp-shelf --example snap -- out_dir covers/*.jpg`
(`--example small` for the pocket player and covers). CI does the same on Windows: see the `shots-things` and `shots-visuals` artifacts. The app itself also runs on
Linux/X11 (no sound there: the web players need Windows or macOS), which is handy for checking the UI.

## Updates
lamp updates itself on Windows, without asking. Every push to `main` that builds and passes its tests on
Windows is put into the release `rust-latest` (`latest.json` says which build is newest). lamp looks there when it
opens and every ten minutes, checks the file's SHA-256, and swaps itself. It restarts by itself only right after
opening, or when it's silent and put away; otherwise the new one opens next time. Builds from other branches or your own
PC don't update themselves.

## Setting up each service (in lamp: your name at the bottom left)
- **YouTube Music:** works signed out. Connect opens Google's own sign-in inside lamp. That page is also the one that
  plays the music, and lamp's library requests share its sign-in (kept in memory, never in lamp's files).
- **Spotify:** Connect opens Spotify's approval in the browser, once. librespot, signed in as you, then does the
  library, search and playback, so nobody needs a Client ID. This isn't an official Spotify API. Playback needs
  Premium; free accounts keep their library and play the songs from YouTube Music.
- **Apple Music:** Connect opens Apple's own sign-in inside lamp (a hidden music.apple.com page, which also plays the
  music). No developer key. Without a subscription Apple only gives previews, so YouTube Music plays the songs.
- **Hue:** Settings → lights → press the button on the bridge → connect.

## Licence note
`vendor/rustypipe` holds a copy of rustypipe, which is GPL-3.0, so builds that include it have to be shared under
GPL-3.0 terms. Fonts and their licences are in `crates/lamp-app/assets/fonts`.
