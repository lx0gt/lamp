//! Apple Music: a hidden page running Apple's own music.apple.com. You sign in there, on Apple's page, and the page's
//! player makes the sound (Apple's songs are DRM-protected, and the page has the DRM they need). Search, library and
//! playback go to it as small messages, so lamp needs no developer key and never sees a password or a token.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use wry::raw_window_handle::HasWindowHandle;
use wry::{WebView, WebViewBuilder};

const BRIDGE: &str = concat!("(() => {\n", include_str!("sound.js"), include_str!("apple_bridge.js"), "\n})();");

#[derive(Debug, Clone, Deserialize)]
pub struct AmTrack {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub artists: Vec<String>,
    pub album: Option<String>,
    #[serde(rename = "durationMs")]
    pub duration_ms: Option<u64>,
    pub artwork: Option<String>,
    /// when you gave it a star, in thousandths since 1970
    #[serde(default)]
    pub added: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AmPlaylist {
    pub id: String,
    pub name: String,
    pub artwork: Option<String>,
}

/// An album or single, as a card.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AmAlbum {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub artist: String,
    pub artwork: Option<String>,
    pub year: Option<u16>,
    #[serde(default)]
    pub single: bool,
    #[serde(default)]
    pub tracks: Vec<AmTrack>,
}
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AmArtist {
    pub name: String,
    pub artwork: Option<String>,
    pub tracks: Vec<AmTrack>,
    pub albums: Vec<AmAlbum>,
}

/// A row Apple Music puts together for you.
#[derive(Debug, Clone, Deserialize)]
pub struct AmRow {
    pub title: String,
    #[serde(default)]
    pub over: String,
    pub items: Vec<AmPick>,
}
#[derive(Debug, Clone, Deserialize)]
pub struct AmPick {
    #[serde(flatten)]
    pub album: AmAlbum,
    /// a playlist, not an album
    #[serde(default)]
    pub list: bool,
    #[serde(default)]
    pub by: String,
}

/// What the page reports (besides answers to requests).
#[derive(Debug, Clone)]
pub enum AppleEvent {
    Ready { authorized: bool },
    Failed(String),
    Time { id: Option<String>, pos: f64, dur: f64, playing: bool, authorized: bool, asking: bool, preview: bool, active: Option<bool> },
    /// for the log: how the account and the page stand
    Note(String),
    /// `next`: the song lined up with `ahead` is already playing
    Ended { id: Option<String>, next: Option<String> },
    /// this song wouldn't play
    Trouble { id: Option<String>, error: String },
    /// the sign-in didn't happen
    Refused(String),
    /// how loud, a beat, and (while the visuals are on) bands and wave, as from YouTube Music
    Levels { e: f32, b: bool, s: Vec<u8>, w: Vec<u8>, p: Option<f32>, l: f32 },
    /// this PC doesn't let the page hear Apple's songs: no equalizer. `restarting`: the page starts over to get the sound back
    Deaf { restarting: bool },
    /// The page can hear the songs, or changed how it unlocks them, and why.
    Heard { way: String, why: String },
    /// The page needs this response.
    Want { id: u32 },
    /// see `Event::Last`
    Last { rate: u32, t: f64, pcm: String },
}

#[derive(Deserialize)]
#[serde(tag = "ev", rename_all = "lowercase")]
enum Raw {
    Ready { authorized: bool },
    Failed { error: String },
    Time { id: Option<String>, pos: f64, dur: f64, playing: bool, #[serde(default)] authorized: bool, #[serde(default)] asking: bool, #[serde(default)] preview: bool, #[serde(default)] active: Option<bool> },
    Note { text: String },
    Ended { id: Option<String>, #[serde(default)] next: Option<String> },
    Trouble { id: Option<String>, error: String },
    Refused { error: String },
    Levels { e: f32, b: bool, #[serde(default)] s: Vec<u8>, #[serde(default)] w: Vec<u8>, #[serde(default)] p: Option<f32>, #[serde(default)] l: f32 },
    Deaf { #[serde(default)] restarting: bool },
    Heard { way: String, #[serde(default)] why: String },
    Want { id: u32 },
    Last { rate: u32, t: f64, pcm: String },
    Result { req: u64, ok: bool, data: Option<serde_json::Value>, error: Option<String> },
}

type Pending = Arc<Mutex<HashMap<u64, futures_oneshot::Sender<Result<serde_json::Value, String>>>>>;

pub struct ApplePlayer {
    webview: WebView,
    pending: Pending,
    next_req: std::cell::Cell<u64>,
}

/// A tiny oneshot so this crate needs no async runtime.
pub mod futures_oneshot {
    pub use async_channel::{bounded, Receiver, Sender};
}

impl ApplePlayer {
    /// A hidden child of the app window; [`show_at`](Self::show_at) puts it on screen to sign in.
    pub fn new_child<W: HasWindowHandle>(
        window: &W,
        data_dir: std::path::PathBuf,
        on_event: impl Fn(AppleEvent) + 'static,
    ) -> anyhow::Result<(Self, wry::WebContext)> {
        #[cfg(not(any(windows, target_os = "macos")))]
        anyhow::bail!("the Apple Music player needs Windows or macOS");
        #[allow(unreachable_code)]
        let _ = std::fs::create_dir_all(&data_dir);
        let mut context = wry::WebContext::new(Some(data_dir));
        let pending: Pending = Arc::default();
        let p2 = pending.clone();
        let builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_url("https://music.apple.com/")
            .with_initialization_script(BRIDGE)
            .with_autoplay(true)
            .with_focused(false)
            .with_bounds(wry::Rect {
                position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
                size: wry::dpi::LogicalSize::new(1.0, 1.0).into(),
            })
            // help pages from Apple's sign-in, and its window for when the panel isn't there
            .with_new_window_req_handler(|_url, _features| wry::NewWindowResponse::Allow)
            .with_ipc_handler(move |req| {
                let Ok(raw) = serde_json::from_str::<Raw>(req.body()) else { return };
                match raw {
                    Raw::Result { req, ok, data, error } => {
                        if let Some(tx) = p2.lock().unwrap().remove(&req) {
                            let _ = tx.try_send(if ok { Ok(data.unwrap_or(serde_json::Value::Null)) } else { Err(error.unwrap_or_default()) });
                        }
                    }
                    Raw::Ready { authorized } => on_event(AppleEvent::Ready { authorized }),
                    Raw::Failed { error } => on_event(AppleEvent::Failed(error)),
                    Raw::Time { id, pos, dur, playing, authorized, asking, preview, active } => on_event(AppleEvent::Time { id, pos, dur, playing, authorized, asking, preview, active }),
                    Raw::Note { text } => on_event(AppleEvent::Note(text)),
                    Raw::Trouble { id, error } => on_event(AppleEvent::Trouble { id, error }),
                    Raw::Refused { error } => on_event(AppleEvent::Refused(error)),
                    Raw::Levels { e, b, s, w, p, l } => on_event(AppleEvent::Levels { e, b, s, w, p, l }),
                    Raw::Deaf { restarting } => on_event(AppleEvent::Deaf { restarting }),
                    Raw::Last { rate, t, pcm } => on_event(AppleEvent::Last { rate, t, pcm }),
                    Raw::Want { id } => on_event(AppleEvent::Want { id }),
                    Raw::Heard { way, why } => on_event(AppleEvent::Heard { way, why }),
                    Raw::Ended { id, next } => on_event(AppleEvent::Ended { id, next }),
                }
            });
        #[cfg(windows)]
        let builder = {
            use wry::WebViewBuilderExtWindows;
            builder.with_theme(wry::Theme::Dark).with_additional_browser_args("--autoplay-policy=no-user-gesture-required --disable-background-timer-throttling --disable-backgrounding-occluded-windows --disable-renderer-backgrounding --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion,HardwareMediaKeyHandling")
        };
        let webview = builder.build_as_child(window)?;
        let me = Self { webview, pending, next_req: std::cell::Cell::new(1) };
        me.hide()?;
        Ok((me, context))
    }

    /// Out of sight, still playing: parked rather than hidden, see YtmWebPlayer::hide.
    pub fn hide(&self) -> anyhow::Result<()> {
        if cfg!(windows) {
            return self.show_at(-3000.0, -3000.0, 480.0, 560.0);
        }
        self.webview.set_visible(false)?;
        Ok(())
    }
    /// Show Apple's sign-in over this part of the window (logical pixels).
    pub fn show_at(&self, x: f64, y: f64, w: f64, h: f64) -> anyhow::Result<()> {
        self.webview.set_bounds(wry::Rect { position: wry::dpi::LogicalPosition::new(x, y).into(), size: wry::dpi::LogicalSize::new(w, h).into() })?;
        self.webview.set_visible(true)?;
        Ok(())
    }
    /// Give the page the keyboard. Never call it during a redraw.
    pub fn focus(&self) {
        let _ = self.webview.focus();
    }
    /// Start the page over, after it failed to start.
    pub fn restart(&self) -> anyhow::Result<()> {
        self.webview.load_url("https://music.apple.com/")?;
        Ok(())
    }

    fn cmd(&self, cmd: &str, id: Option<&str>, value: serde_json::Value, req: u64) -> anyhow::Result<()> {
        let payload = serde_json::json!({ "cmd": cmd, "id": id, "value": value, "req": req });
        self.webview.evaluate_script(&format!("window.__lamp && window.__lamp({payload});"))?;
        Ok(())
    }

    /// Ask the page something; await the answer from any executor.
    fn request(&self, cmd: &str, id: Option<&str>, value: serde_json::Value) -> futures_oneshot::Receiver<Result<serde_json::Value, String>> {
        let req = self.next_req.get();
        self.next_req.set(req + 1);
        let (tx, rx) = futures_oneshot::bounded(1);
        self.pending.lock().unwrap().insert(req, tx);
        if let Err(e) = self.cmd(cmd, id, value, req) {
            if let Some(tx) = self.pending.lock().unwrap().remove(&req) {
                let _ = tx.try_send(Err(e.to_string()));
            }
        }
        rx
    }

    pub fn search(&self, term: &str) -> impl std::future::Future<Output = Result<Vec<AmTrack>, String>> {
        decode(self.request("search", None, term.into()))
    }
    /// A song's lyrics as Apple keeps them (TTML), or nothing.
    pub fn lyrics(&self, id: &str) -> impl std::future::Future<Output = Result<String, String>> {
        decode(self.request("lyrics", Some(id), serde_json::Value::Null))
    }
    pub fn artist(&self, name: &str) -> impl std::future::Future<Output = Result<AmArtist, String>> {
        decode(self.request("artist", None, name.into()))
    }
    pub fn album(&self, name: &str, artist: &str) -> impl std::future::Future<Output = Result<AmAlbum, String>> {
        decode(self.request("album", None, serde_json::json!({ "name": name, "artist": artist })))
    }
    /// Line up the song after this one, so it starts without a gap. None: stop when this one ends.
    pub fn ahead(&self, id: Option<&str>) -> anyhow::Result<()> {
        self.cmd("ahead", id, serde_json::Value::Null, 0)
    }
    pub fn mix(&self, track_id: &str, artist: &str) -> impl std::future::Future<Output = Result<Vec<AmTrack>, String>> {
        decode(self.request("mix", Some(track_id), artist.into()))
    }
    pub fn liked(&self) -> impl std::future::Future<Output = Result<Vec<AmTrack>, String>> {
        decode(self.request("liked", None, serde_json::Value::Null))
    }
    pub fn playlists(&self) -> impl std::future::Future<Output = Result<Vec<AmPlaylist>, String>> {
        decode(self.request("playlists", None, serde_json::Value::Null))
    }
    pub fn picks(&self) -> impl std::future::Future<Output = Result<Vec<AmRow>, String>> {
        decode(self.request("picks", None, serde_json::Value::Null))
    }
    pub fn playlist_tracks(&self, id: &str) -> impl std::future::Future<Output = Result<Vec<AmTrack>, String>> {
        decode(self.request("playlistTracks", Some(id), serde_json::Value::Null))
    }
    /// Bring up Apple's sign-in inside the page. `Time { asking }` says when it's there to be shown.
    pub fn open_sign_in(&self) -> anyhow::Result<()> {
        self.cmd("signIn", None, serde_json::Value::Null, 0)
    }
    /// Put the sign-in away unfinished.
    pub fn leave_sign_in(&self) -> anyhow::Result<()> {
        self.cmd("leave", None, serde_json::Value::Null, 0)
    }
    pub fn sign_out(&self) -> impl std::future::Future<Output = Result<bool, String>> {
        decode(self.request("signOut", None, serde_json::Value::Null))
    }

    pub fn play(&self, id: &str) -> anyhow::Result<()> {
        self.cmd("play", Some(id), serde_json::Value::Null, 0)
    }
    pub fn pause(&self) -> anyhow::Result<()> {
        self.cmd("pause", None, serde_json::Value::Null, 0)
    }
    pub fn resume(&self) -> anyhow::Result<()> {
        self.cmd("resume", None, serde_json::Value::Null, 0)
    }
    pub fn seek(&self, secs: f64) -> anyhow::Result<()> {
        self.cmd("seek", None, secs.into(), 0)
    }
    pub fn eq(&self, gains: Option<[f32; 10]>, pre: f32) -> anyhow::Result<()> {
        self.webview.evaluate_script(&crate::eq_script(gains, pre))?;
        Ok(())
    }
    pub fn warp(&self, speed: f32, room: f32, voice: f32) -> anyhow::Result<()> {
        self.webview.evaluate_script(&crate::warp_script(speed, room, voice))?;
        Ok(())
    }
    pub fn space(&self, id: u32, lift: f32) -> anyhow::Result<()> {
        self.webview.evaluate_script(&crate::space_script(id, lift))?;
        Ok(())
    }
    pub fn space_is(&self, id: u32, wav: &str, gain: f32) -> anyhow::Result<()> {
        self.webview.evaluate_script(&crate::space_is_script(id, wav, gain))?;
        Ok(())
    }
    pub fn last(&self, secs: f32) -> anyhow::Result<()> {
        self.cmd("last", None, serde_json::json!(secs), 0)
    }
    pub fn look(&self, on: bool) -> anyhow::Result<()> {
        self.cmd("look", None, serde_json::json!(on), 0)
    }
    pub fn set_volume(&self, v: f64) -> anyhow::Result<()> {
        self.cmd("volume", None, v.clamp(0., 1.).into(), 0)
    }
}

async fn decode<T: serde::de::DeserializeOwned>(rx: futures_oneshot::Receiver<Result<serde_json::Value, String>>) -> Result<T, String> {
    let v = rx.recv().await.map_err(|_| "Apple Music page closed".to_string())??;
    serde_json::from_value(v).map_err(|e| e.to_string())
}
