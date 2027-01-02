# lamp: notes for the polishing pass (ChatGPT / Codex)

lamp is a native music player: Rust, GPUI, a little wgpu 3D. No JavaScript UI. Claude builds the features on
`main`. You look at the result, keep what's good, and polish what isn't.

## Each time
1. Start from the newest `main`: `git fetch && git switch -C chatgpt-polish origin/main`
2. Read `git log -5 --stat`, then run lamp and look at what changed: `cargo run --release -p lamp-app`
3. Decide. If it's good, change nothing and say so. Don't change things just to have changed something.
4. Otherwise polish, in small commits that each say what was wrong and what's better now.
5. `cargo test --release -p lamp-app -p lamp-shelf`, look at it again, then push `chatgpt-polish`.
   GitHub builds `lamp.exe` from that branch too (only `main` builds go out to people as updates). Never push to `main`, and never publish a release.
6. Finish with a short list: kept, changed (file and why), and anything you'd like Claude to do.

## Yours to polish
Spacing, type sizes, colours, motion timing, icons, empty and error states, wording, the ambient light
(`room.rs`), the pocket player's look (`pocket.wgsl`, `island.rs`), the record room (`scene.wgsl`).

## Leave to Claude (write it down instead)
Sign-in, playback and the page bridges (`connect.rs`, `lamp-webplay`, `lamp-spotify`), `ghost.rs`, `crash.rs`,
the workflows, and new dependencies.

## The owner's taste
- Text: as little as possible, plain words. No reassuring or explaining lines, no poetry. If a label is enough, stop there.
- No generic AI-looking UI: no pill badges with a coloured dot, no gradient-on-everything.
- lamp's own look stays: handwriting headings, warm dark room, light from the cover.
- The ambient colour stays behind the panels. Only the thin rim may be drawn over the app.

## Traps
- Anything that makes Windows send messages (creating a web page, SetWindowPos, focus, cookies) must run in `cx.spawn`,
  never inside `update` or a redraw. Otherwise lamp dies on Windows only.
- In shaders, never raise a value that can be negative to a power: black squares on real graphics cards.
- In shaders, `%` on f32 is off by a hair on Windows unless it's by a power of two. Compare or index with `rest(a, n)`.
- The pocket player must be stepped before it is placed, and hover must go by where it's headed (`zone`), not by its
  live shape. Otherwise it flickers while turning.
- Idle must stay idle: nothing may redraw when nothing moves.

Playing Spotify: librespot; if it can't, YouTube Music. All of it is silent: never name these parts or explain a switch in the UI. The small badge with the service that's really playing stays.

- `vendor/gpui_renderer_d3d11` is GPUI's Windows renderer with one change (see its LAMP.md): a window whose background is `Transparent` draws over its child windows. That's how lyrics and controls sit on a full-screen music video. Only `Lamp::run_film` switches it.
- Lyrics are drawn by `lamp-shelf/src/verse.rs` on their own thread (`lamp-app/src/sing.rs`). The pocket player's pictures are drawn on a thread too (`draw_apart` in `island.rs`): keep slow work out of `render`.
- `float.rs` is the line of lyrics over the whole screen, on a see-through window of its own (`ghost.rs`, like the pocket player). `phone.rs` serves `assets/phone.html` to a phone on the same network: off by default, only with the word in the address, and only POST does anything. `solo.rs` keeps it to one lamp at a time.
- YouTube Music's page goes from song to song by itself (`go` in `ytm_bridge.js`) and only loads again when that fails twice. lamp.log says which: "next song in the same page after ... ms".
- Every push to `main` that builds goes out to everyone's lamp by itself. lx0's first lamp (Tauri) is in the history, up to 5b91a9d.
- `moving.rs` and `lamp-motion`: the film and the lettering on top of an artist's page, and album covers that move. They come from the data in Apple Music's public pages, and simply don't show when that changes. The film's thread waits when nobody takes its pictures.
- `picture.js` keeps music videos sharp and takes the black bars off. lamp.log says how sharp: "the video ... is 1080 lines tall".
- `saved.rs`: looks you keep. `own_look` holds yours while an artist's look is on.
- A video never touches the song: it comes up silent in the second page (`clip.rs`) and shows once `film_ready`. Behind lamp, `film_open` opens the wall for it, and the wall is back before the page goes (`may_hide`). `LAMP_FILM=a.png` stands in for a video on Linux.
- `frames.js` sends small pictures of the video (256×144, 15 a second, only while `film_on_stage`) for the rave's big screen, or 432×243, 24 a second, for the pocket player (`film_in_pocket`); `Viz::film` takes them and `film_turn` says whose turn it is. `FILM=a.png` in the `walk` example shows how it looks. Call big shader functions from one place only: Windows compiles a copy per call, and four of `film_` more than doubled the rave's start.
- `sound.js` listens to every `<video>` a page plays on through one set of nodes: YouTube Music changes elements between songs, and goes back. After touching it: `CHROME=… python3 tools/sound/switch.py`.
- `setup.rs` is the installer: lamp.exe installs itself (`lamp-win/src/place.rs`), for one user, into `%LOCALAPPDATA%\Programs\midnite lamp`. `lamp-win` holds everything that asks Windows for something, so it can be checked from any machine: `cargo check --target x86_64-pc-windows-msvc -p lamp-win`. The logo is drawn by `tools/icon/make.py`.
- `tune.rs`: the sliders for the visuals (T), and J for "the beat drops here". A new knob is one line in `lamp-shelf/src/tune.rs`. When the owner sends values, they become the new `usual`.
- Timing: `lamp-core/src/grid.rs` has every beat and bar of a song before it plays (from `fine.rs`), `hear.rs` works it out on a thread. `Show::counted` in `viz.rs` follows it; `tempo.rs` is only for songs nothing is known of yet. Checked against another beat tracker with `cargo run --release -p lamp-core --example beats` (and `beats_tune`).
- The rave is fifteen places (`lamp-core/src/night.rs` picks one). Those without a stage are a file each in `lamp-shelf/src/viz` (`club`, `den`, `camp`, ...) on top of `folks.wgsl`; look at one with `NIGHT=lo-fi SCENE=rave SONG=x.f32 PLAN=1 AT="10 44" cargo run --release -p lamp-shelf --example walk -- out`.
- `sung.rs`: the hook on the rave's screen, and words that set something off. `rgb.rs` with `lamp-core/src/keys.rs`: SteelSeries and Razer lights.
- `hue.rs` + `lamp-light`: one show for the Hue lights (50 pictures a second over DTLS, `line.rs`) and, through `lamp-light/src/keys.rs`, the keyboard; the keys wait 60 ms for the bulbs. Without a bridge the keyboard draws its own (`lamp-core/src/keys.rs`). Try it without one: `phone/tools/pretend.py` on branch `phone`, then `PRETEND=127.0.0.1:8443:2100 cargo test --release -p lamp-app --bins hue::`. `SIGN_IN` is a page on midnite's server that presses the bridge's button for people; the button for it only shows once that page says it's ready.
- `steady.rs` is the song's clock: it never goes back unless somebody seeks. Never read a player's own position for drawing.
- `glide.rs` turns every wheel notch into small steps, caught at the root; `raw` is where the wheel stays as it is (the store). `dust.rs` is the dust in the library. `library.rs` keeps every cover's springs in `Lively`.
- `samples.rs` makes the pictures on the look buttons: the real covers from `flow.rs`, and the real video still through the same sums as the CSS filters in `ytm_bridge.js` (change them together).
- Settings are a sheet over the page (`settings_sheet` in `desk.rs`), not a page. `go`, `go_back`, `go_on` in `main.rs` are the history.
- `nook.rs`: the shelf with the lamp and the plant in the store. `LAMP_LIBRARY=a.json` is a library without an account (`lamp-ytm/examples/shelf.rs` makes one).
