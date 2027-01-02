//! Audio-only playback through a hidden webview.
//!
//! YouTube now hands out stream links only to clients that pass its bot check, and only its own web player does.
//! So lamp keeps everything else native (UI in GPUI, search/library/sign-in in Rust) and lets one hidden
//! YouTube Music page make the sound. The same shape will carry Apple Music (MusicKit JS) on Windows.

use serde::Deserialize;
use std::sync::Arc;
use wry::raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, WindowHandle};
use wry::{WebView, WebViewBuilder};

pub mod apple;
pub use apple::{AmAlbum, AmArtist, AmPick, AmPlaylist, AmRow, AmTrack, AppleEvent, ApplePlayer};

const YTM_BRIDGE: &str = concat!("(() => {\n", include_str!("sound.js"), include_str!("ahead.js"), include_str!("smooth.js"), include_str!("picture.js"), include_str!("frames.js"), include_str!("ytm_bridge.js"), "\n})();");
/// Google refuses sign-in from browsers it doesn't recognise, so the page introduces itself as Chrome.
const CHROME_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// What the page reports.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "ev", rename_all = "lowercase")]
pub enum Event {
    /// A YouTube Music page finished starting. `took`: it was there already and only went to another song, in so many ms.
    Page {
        id: Option<String>,
        #[serde(default)]
        took: Option<f64>,
        /// which way of going there worked
        #[serde(default)]
        way: u8,
    },
    /// Twice a second.
    Time {
        id: Option<String>,
        pos: f64,
        dur: f64,
        playing: bool,
        #[serde(default)]
        ready: bool,
        #[serde(default)]
        ad: bool,
        /// None until the page knows
        #[serde(default, rename = "signedIn")]
        signed_in: Option<bool>,
        /// the account's picture
        #[serde(default)]
        photo: Option<String>,
        /// the country YouTube Music is showing: "AE"
        #[serde(default)]
        gl: Option<String>,
        /// "none" (no music video), "song" or "video": YouTube Music's Song/Video switch.
        #[serde(default)]
        av: String,
    },
    /// The song still hasn't started after a while: YouTube's own status and message, and details for the log.
    Stuck {
        id: Option<String>,
        status: String,
        says: String,
        more: String,
    },
    /// The page went somewhere: host and path only (sign-in addresses carry secrets after that).
    #[serde(skip)]
    At(String),
    /// How the song sounds further on, before it's played: from `at` seconds, 32 bands for every tenth of a second.
    Ahead {
        id: Option<String>,
        at: f32,
        s: Vec<u8>,
        /// the same up close (see lamp-core's fine.rs), from `n` seconds on
        #[serde(default)]
        n: f32,
        #[serde(default)]
        f: Vec<u8>,
    },
    /// The button on the video that makes it fill the screen.
    Grow,
    /// a side button of the mouse over the page while it only shows a picture: back, or (`on`) forward
    Thumb { on: bool },
    /// Going to a song without loading the page again didn't work; the page is loading now.
    Slow { why: String },
    /// The music video that shows is this many lines tall; lamp asked for `want`, and `best` is all YouTube has.
    Sharp { id: Option<String>, tall: u32, want: u32, best: u32 },
    /// How wide the picture is for its height, without any black bars that are part of the video.
    Shape { id: Option<String>, a: f32 },
    /// A small picture of the video as a JPEG, base64. See `frames`.
    Frame { j: String },
    /// The page needs this response (see `space`).
    Want { id: u32 },
    /// The last beat of a song that's being skipped, as loud as it was: 16 bits, stereo, base64. `t`: when it stopped, in ms since 1970.
    Last { rate: u32, t: f64, pcm: String },
    /// The song finished by itself.
    Ended { id: Option<String> },
    /// How loud the music is right now (0..1), whether a beat just hit, and, while someone is
    /// watching, 32 bands from bass to treble and the shape of the sound (both 0..255).
    Levels {
        e: f32,
        b: bool,
        #[serde(default)]
        s: Vec<u8>,
        /// seconds into the song
        #[serde(default)]
        p: Option<f32>,
        /// how long until this is heard, in seconds
        #[serde(default)]
        l: f32,
        #[serde(default)]
        w: Vec<u8>,
    },
}

/// The app window's handle, kept by value so a page can be made *outside* of a redraw. On Windows, making a page
/// runs the message loop until it's ready; doing that in the middle of a redraw re-enters the app and kills it.
#[derive(Clone, Copy)]
pub struct Parent(RawWindowHandle);

impl Parent {
    pub fn of<W: HasWindowHandle>(window: &W) -> Option<Self> {
        window.window_handle().ok().map(|h| Self(h.as_raw()))
    }

    /// Give the keyboard back to the app after a page had it. Like making a page, never call it during a redraw.
    pub fn take_keyboard(&self) {
        #[cfg(windows)]
        if let RawWindowHandle::Win32(h) = self.0 {
            // SAFETY: only passes a window handle; Windows ignores one that's gone or belongs to another thread.
            unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(h.hwnd.get() as _) };
        }
    }
}
impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: it's lamp's main window. lamp quits when that closes, and Windows refuses a handle that's gone.
        Ok(unsafe { WindowHandle::borrow_raw(self.0) })
    }
}

pub struct YtmWebPlayer {
    webview: WebView,
    /// Where it was put last, and when.
    put: std::cell::Cell<Option<([f64; 4], std::time::Instant)>>,
    /// it's on a song that plays, so the next one can come up in the same page
    warm: std::rc::Rc<std::cell::Cell<bool>>,
}

pub struct Options {
    /// Where the page keeps its cookies (its YouTube Music sign-in), e.g. %APPDATA%\midnite lamp\webview
    pub data_dir: std::path::PathBuf,
}

impl YtmWebPlayer {
    /// Build the player as a whole window of its own (test tools): hide the window, or show it to sign in.
    pub fn new<W: HasWindowHandle>(
        window: &W,
        opts: Options,
        on_event: impl Fn(Event) + 'static,
    ) -> anyhow::Result<(Self, wry::WebContext)> {
        Self::build(window, opts, on_event, false)
    }

    /// Build the player as a hidden child of an app window (lamp's GPUI window). It plays while hidden;
    /// [`show_at`](Self::show_at) puts it on screen over part of the window, to sign in.
    pub fn new_child<W: HasWindowHandle>(
        window: &W,
        opts: Options,
        on_event: impl Fn(Event) + 'static,
    ) -> anyhow::Result<(Self, wry::WebContext)> {
        #[cfg(not(any(windows, target_os = "macos")))]
        anyhow::bail!("the YouTube Music player needs Windows or macOS");
        #[allow(unreachable_code)]
        let (me, ctx) = Self::build(window, opts, on_event, true)?;
        me.hide()?;
        Ok((me, ctx))
    }

    fn build<W: HasWindowHandle>(
        window: &W,
        opts: Options,
        on_event: impl Fn(Event) + 'static,
        child: bool,
    ) -> anyhow::Result<(Self, wry::WebContext)> {
        let _ = std::fs::create_dir_all(&opts.data_dir);
        let mut context = wry::WebContext::new(Some(opts.data_dir));
        let on_event = Arc::new(on_event);
        let at = {
            let f = on_event.clone();
            move |e| f(e)
        };
        let warm = std::rc::Rc::new(std::cell::Cell::new(false));
        let healthy = warm.clone();
        let idle = std::cell::Cell::new(0u32);
        let builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_url("https://music.youtube.com/")
            .with_user_agent(CHROME_UA)
            .with_on_page_load_handler(move |_, url| at(Event::At(url.trim_start_matches("https://").split(['?', '#']).next().unwrap_or_default().to_string())))
            .with_initialization_script(YTM_BRIDGE)
            .with_autoplay(true)
            // a hidden page must not swallow what you type in lamp
            .with_focused(false)
            .with_ipc_handler(move |req| match serde_json::from_str::<Event>(req.body()) {
                Ok(ev) => {
                    match &ev {
                        // a song plays in it: it can go to the next one by itself
                        Event::Time { ready: true, ad: false, .. } => healthy.set(true),
                        // YouTube Music's front page, and it has settled
                        Event::Time { id: None, .. } => {
                            idle.set(idle.get() + 1);
                            healthy.set(idle.get() > 6);
                        }
                        Event::Stuck { .. } | Event::Slow { .. } | Event::Page { took: None, .. } => {
                            idle.set(0);
                            healthy.set(false)
                        }
                        _ => {}
                    }
                    on_event(ev)
                }
                Err(e) => tracing::debug!("bridge message not understood: {e}"),
            });
        #[cfg(windows)]
        let builder = {
            use wry::WebViewBuilderExtWindows;
            builder.with_additional_browser_args(
                "--autoplay-policy=no-user-gesture-required --disable-background-timer-throttling --disable-backgrounding-occluded-windows --disable-renderer-backgrounding --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion,HardwareMediaKeyHandling",
            )
        };
        let builder = builder.with_bounds(wry::Rect {
            position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
            size: wry::dpi::LogicalSize::new(1.0, 1.0).into(),
        });
        let webview = if child { builder.build_as_child(window)? } else { builder.build(window)? };
        Ok((Self { webview, put: Default::default(), warm }, context))
    }

    /// Start a song by its YouTube video id.
    pub fn load(&self, video_id: &str) -> anyhow::Result<()> {
        let id: String = video_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
        if self.warm.get() || std::env::var_os("LAMP_TRY_GO").is_some() {
            let go = serde_json::json!({ "cmd": "go", "id": id });
            self.webview.evaluate_script(&format!("window.__lamp ? window.__lamp({go}) : location.assign('https://music.youtube.com/watch?v={id}');"))?;
            return Ok(());
        }
        self.webview.load_url(&format!("https://music.youtube.com/watch?v={id}"))?;
        Ok(())
    }

    /// Put the page out of sight (it keeps playing).
    pub fn hide(&self) -> anyhow::Result<()> {
        // The browser won't start media in a page that has never been visible, so on Windows it isn't hidden:
        // it's parked outside the window, where nothing of it can be seen or clicked.
        if cfg!(windows) {
            return self.show_at(-3000.0, -3000.0, 480.0, 320.0);
        }
        self.put.set(None);
        self.webview.set_visible(false)?;
        Ok(())
    }

    /// Show the page over this part of the parent window (logical pixels), e.g. to sign in to YouTube Music.
    pub fn show_at(&self, x: f64, y: f64, w: f64, h: f64) -> anyhow::Result<()> {
        // lamp asks on every frame it draws; moving the page each time makes the video stutter
        // (still once a second, for a screen with another scale)
        if self.put.get().is_some_and(|(b, t)| b == [x, y, w, h] && t.elapsed().as_secs_f32() < 1.) {
            return Ok(());
        }
        self.put.set(Some(([x, y, w, h], std::time::Instant::now())));
        self.webview.set_bounds(wry::Rect {
            position: wry::dpi::LogicalPosition::new(x, y).into(),
            size: wry::dpi::LogicalSize::new(w, h).into(),
        })?;
        self.webview.set_visible(true)?;
        Ok(())
    }

    /// Let the mouse through to lamp, which is drawing over the page. Never during a redraw.
    pub fn let_through(&self, on: bool) {
        #[cfg(windows)]
        {
            use wry::WebViewExtWindows;
            let c = self.webview.controller();
            let mut h = Default::default();
            // SAFETY: asks for the page's own window and switches its input off or on.
            unsafe {
                if c.ParentWindow(&mut h).is_ok() {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(h.0 as _, !on as i32);
                }
            }
        }
        let _ = on;
    }

    /// Open YouTube Music's sign-in page (show the player first).
    pub fn open_sign_in(&self) -> anyhow::Result<()> {
        self.warm.set(false);
        // the address YouTube Music's own "Sign in" button uses: Google first, then YouTube, then back to the music
        self.webview.load_url("https://accounts.google.com/ServiceLogin?service=youtube&passive=true&continue=https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue%26app%3Ddesktop%26next%3Dhttps%253A%252F%252Fmusic.youtube.com%252F")?;
        Ok(())
    }

    /// Give the page the keyboard. Like making a page, never call it during a redraw.
    pub fn focus(&self) {
        let _ = self.webview.focus();
    }

    /// Leave the sign-in page, back to YouTube Music.
    pub fn go_home(&self) -> anyhow::Result<()> {
        self.warm.set(false);
        self.webview.load_url("https://music.youtube.com/")?;
        Ok(())
    }

    /// The page's YouTube sign-in, for lamp's own requests to YouTube Music.
    /// On Windows this waits with the message loop running: never call it during a redraw or while lamp is busy.
    pub fn sign_in_cookies(&self) -> anyhow::Result<String> {
        let c = self.webview.cookies_for_url("https://music.youtube.com/")?;
        Ok(c.iter().map(|c| format!("{}={}", c.name(), c.value())).collect::<Vec<_>>().join("; "))
    }

    /// Sign out for real: forget everything the page knows.
    pub fn sign_out(&self) -> anyhow::Result<()> {
        self.webview.clear_all_browsing_data()?;
        self.go_home()
    }

    pub fn play(&self) -> anyhow::Result<()> {
        self.cmd("play", None)
    }
    pub fn pause(&self) -> anyhow::Result<()> {
        self.cmd("pause", None)
    }
    pub fn seek(&self, secs: f64) -> anyhow::Result<()> {
        self.cmd("seek", Some(secs))
    }
    pub fn set_volume(&self, v: f64) -> anyhow::Result<()> {
        self.cmd("volume", Some(v.clamp(0.0, 1.0)))
    }

    /// Jump into a song at `start` seconds, for a short listen.
    pub fn snippet(&self, video_id: &str, start: f64) -> anyhow::Result<()> {
        let payload = serde_json::json!({ "cmd": "snippet", "id": video_id, "value": start });
        self.webview.evaluate_script(&format!("window.__lamp && window.__lamp({payload});"))?;
        Ok(())
    }

    /// Show this music video, silent, beside a song that plays somewhere else. `at`: where in the video the song is now.
    pub fn clip(&self, video_id: &str, at: f64) -> anyhow::Result<()> {
        let payload = serde_json::json!({ "cmd": "clip", "id": video_id, "value": at });
        self.webview.evaluate_script(&format!("window.__lamp && window.__lamp({payload});"))?;
        Ok(())
    }
    /// Where the video should be by now.
    pub fn follow(&self, at: f64, playing: bool, rate: f64) -> anyhow::Result<()> {
        let payload = serde_json::json!({ "cmd": "follow", "value": at, "playing": playing, "rate": rate });
        self.webview.evaluate_script(&format!("window.__lamp && window.__lamp({payload});"))?;
        Ok(())
    }
    pub fn unfollow(&self) -> anyhow::Result<()> {
        self.cmd("unfollow", None)
    }

    /// Show only the picture (for the Video page), or go back to normal.
    pub fn video_mode(&self, on: bool) -> anyhow::Result<()> {
        self.cmd("video", Some(if on { 1.0 } else { 0.0 }))
    }

    /// The equalizer: gains in dB, and how far to turn everything down first so nothing clips.
    pub fn eq(&self, gains: Option<[f32; 10]>, pre: f32) -> anyhow::Result<()> {
        self.webview.evaluate_script(&eq_script(gains, pre))?;
        Ok(())
    }
    /// How fast it plays (its pitch goes along), how much of a room it rings in, and how loud the singer is, 0..1.
    pub fn warp(&self, speed: f32, room: f32, voice: f32) -> anyhow::Result<()> {
        self.webview.evaluate_script(&warp_script(speed, room, voice))?;
        Ok(())
    }
    /// Where it seems to play, by number (0: nowhere), and how much its highs are filled in, 0..1. The page asks for what it doesn't have.
    pub fn space(&self, id: u32, lift: f32) -> anyhow::Result<()> {
        self.webview.evaluate_script(&space_script(id, lift))?;
        Ok(())
    }
    /// `wav`: four channels, base64; `gain`: how much louder it really is.
    pub fn space_is(&self, id: u32, wav: &str, gain: f32) -> anyhow::Result<()> {
        self.webview.evaluate_script(&space_is_script(id, wav, gain))?;
        Ok(())
    }
    /// This song is about to be left: ask for the last `secs` of it, and stop it.
    pub fn last(&self, secs: f32) -> anyhow::Result<()> {
        self.cmd("last", Some(secs as f64))
    }
    /// Send the bands and the wave too: the visuals are on.
    pub fn look(&self, on: bool) -> anyhow::Result<()> {
        self.cmd("look", Some(on as u8 as f64))
    }
    /// "noir", "tint:<hue in degrees>", "film", "vhs", "digicam", "dream", or "" for the picture as it is.
    /// `whole`: it fills its window, cropped if it has to be; `zoom`: closer than that, 1..2.
    /// `small`: nobody looks at the page itself, so the smallest picture will do.
    pub fn film(&self, look: &str, whole: bool, zoom: f32, small: bool) -> anyhow::Result<()> {
        let payload = serde_json::json!({ "cmd": "film", "look": look, "whole": whole, "zoom": zoom, "small": small });
        self.webview.evaluate_script(&format!("window.__lamp && window.__lamp({payload});"))?;
        Ok(())
    }

    /// Flip YouTube Music's Song/Video switch (for songs that have a music video).
    pub fn switch_to_video(&self, video: bool) -> anyhow::Result<()> {
        self.cmd("av", Some(if video { 1.0 } else { 0.0 }))
    }

    /// So many small pictures of the video a second (`Event::Frame`), or none.
    /// `sharp`: somebody looks at them from close by.
    pub fn frames(&self, a_second: u32, sharp: bool) -> anyhow::Result<()> {
        self.cmd(if sharp { "sharp" } else { "frames" }, Some(a_second as f64))
    }

    fn cmd(&self, cmd: &str, value: Option<f64>) -> anyhow::Result<()> {
        let payload = serde_json::json!({ "cmd": cmd, "value": value });
        self.webview.evaluate_script(&format!("window.__lamp && window.__lamp({payload});"))?;
        Ok(())
    }
}

fn eq_script(gains: Option<[f32; 10]>, pre: f32) -> String {
    let payload = serde_json::json!({ "cmd": "eq", "on": gains.is_some(), "gains": gains.unwrap_or_default(), "pre": pre });
    format!("window.__lamp && window.__lamp({payload});")
}

fn space_script(id: u32, lift: f32) -> String {
    let payload = serde_json::json!({ "cmd": "space", "id": id, "lift": lift });
    format!("window.__lamp && window.__lamp({payload});")
}
fn space_is_script(id: u32, wav: &str, gain: f32) -> String {
    let payload = serde_json::json!({ "cmd": "space", "id": id, "wav": wav, "gain": gain });
    format!("window.__lamp && window.__lamp({payload});")
}

fn warp_script(speed: f32, room: f32, voice: f32) -> String {
    let payload = serde_json::json!({ "cmd": "warp", "speed": speed, "room": room, "voice": voice });
    format!("window.__lamp && window.__lamp({payload});")
}

/// Keeps the page's browser profile alive for as long as the player lives. Hold it next to the player.
pub struct WebContextHolder(pub wry::WebContext);
