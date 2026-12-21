//! Audio-only playback through a hidden webview.
//!
//! YouTube now hands out stream links only to clients that pass its bot check, and only its own web player does.
//! So lamp keeps everything else native (UI in GPUI, search/library/sign-in in Rust) and lets one hidden
//! YouTube Music page make the sound. The same shape will carry Apple Music (MusicKit JS) on Windows.

use serde::Deserialize;
use std::sync::Arc;
use wry::raw_window_handle::HasWindowHandle;
use wry::{WebView, WebViewBuilder};

const YTM_BRIDGE: &str = include_str!("ytm_bridge.js");
/// Google refuses sign-in from browsers it doesn't recognise, so the page introduces itself as Chrome.
const CHROME_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// What the page reports.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "ev", rename_all = "lowercase")]
pub enum Event {
    /// A YouTube Music page finished starting.
    Page { id: Option<String> },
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
        #[serde(default, rename = "signedIn")]
        signed_in: bool,
    },
    /// The song finished by itself.
    Ended { id: Option<String> },
}

pub struct YtmWebPlayer {
    webview: WebView,
}

pub struct Options {
    /// Where the page keeps its cookies (its YouTube Music sign-in), e.g. %APPDATA%\midnite lamp\webview
    pub data_dir: std::path::PathBuf,
}

impl YtmWebPlayer {
    /// Build the player inside `window`, which should be hidden (or shown, to sign in to YouTube Music).
    pub fn new<W: HasWindowHandle>(
        window: &W,
        opts: Options,
        on_event: impl Fn(Event) + 'static,
    ) -> anyhow::Result<(Self, wry::WebContext)> {
        let _ = std::fs::create_dir_all(&opts.data_dir);
        let mut context = wry::WebContext::new(Some(opts.data_dir));
        let on_event = Arc::new(on_event);
        let builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_url("https://music.youtube.com/")
            .with_user_agent(CHROME_UA)
            .with_initialization_script(YTM_BRIDGE)
            .with_autoplay(true)
            .with_ipc_handler(move |req| match serde_json::from_str::<Event>(req.body()) {
                Ok(ev) => on_event(ev),
                Err(e) => tracing::debug!("bridge message not understood: {e}"),
            });
        #[cfg(windows)]
        let builder = {
            use wry::WebViewBuilderExtWindows;
            builder.with_additional_browser_args(
                "--autoplay-policy=no-user-gesture-required --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection",
            )
        };
        let webview = builder.build(window)?;
        Ok((Self { webview }, context))
    }

    /// Start a song by its YouTube video id.
    pub fn load(&self, video_id: &str) -> anyhow::Result<()> {
        let id: String = video_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
        self.webview.load_url(&format!("https://music.youtube.com/watch?v={id}"))?;
        Ok(())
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

    fn cmd(&self, cmd: &str, value: Option<f64>) -> anyhow::Result<()> {
        let payload = serde_json::json!({ "cmd": cmd, "value": value });
        self.webview.evaluate_script(&format!("window.__lamp && window.__lamp({payload});"))?;
        Ok(())
    }
}
