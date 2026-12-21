//! YouTube Music for lamp, in pure Rust.
//!
//! The old lamp ran music.youtube.com in a hidden browser window and read the page. This talks to the same
//! YouTube Music API directly through rustypipe, so there is no browser, no page and no JavaScript.

use anyhow::{anyhow, Context};
use async_trait::async_trait;
use lamp_core::{Service, Source, Stream, Track};
use rustypipe::client::RustyPipe;
use rustypipe::model::{AudioCodec, AudioFormat, TrackItem};
use rustypipe::param::StreamFilter;

pub struct YouTubeMusic {
    rp: RustyPipe,
}

impl YouTubeMusic {
    /// `storage_dir` keeps rustypipe's cache (and, later, the sign-in) between runs.
    pub fn new(storage_dir: Option<&std::path::Path>) -> anyhow::Result<Self> {
        let mut b = RustyPipe::builder();
        if let Some(dir) = storage_dir {
            b = b.storage_dir(dir);
        }
        Ok(Self { rp: b.build().context("starting the YouTube Music client")? })
    }

    /// Where lamp keeps YouTube Music's cache and sign-in: %APPDATA%\\midnite lamp\\ytm on Windows,
    /// ~/Library/Application Support/midnite lamp/ytm on Mac, ~/.local/share/midnite lamp/ytm elsewhere.
    pub fn default_storage_dir() -> std::path::PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| {
                    let h = std::path::PathBuf::from(h);
                    if cfg!(target_os = "macos") { h.join("Library/Application Support") } else { h.join(".local/share") }
                })
            })
            .unwrap_or_else(|| ".".into());
        let dir = base.join("midnite lamp").join("ytm");
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    /// True if a Google account is signed in (kept between runs in the storage dir).
    pub async fn is_signed_in(&self) -> bool {
        self.rp.user_auth_check_login().await.is_ok()
    }

    /// Start signing in: show the user `url` and `code`, then call [`finish_sign_in`](Self::finish_sign_in).
    /// The user types the code on Google's own page, so lamp never sees their password.
    pub async fn begin_sign_in(&self) -> anyhow::Result<SignInCode> {
        let code = self.rp.user_auth_get_code().await.context("asking Google for a sign-in code")?;
        Ok(SignInCode { url: code.verification_url.clone(), code: code.user_code.clone(), inner: code })
    }

    /// Wait until the user has entered the code (or it expires).
    pub async fn finish_sign_in(&self, code: &SignInCode) -> anyhow::Result<()> {
        self.rp.user_auth_wait_for_login(&code.inner).await.context("waiting for the Google sign-in")?;
        Ok(())
    }

    pub async fn sign_out(&self) -> anyhow::Result<()> {
        self.rp.user_auth_logout().await?;
        Ok(())
    }
}

/// A pending Google sign-in.
pub struct SignInCode {
    pub url: String,
    pub code: String,
    inner: rustypipe::client::OauthDeviceCode,
}

fn to_track(t: TrackItem) -> Track {
    Track {
        artwork: t.cover.iter().max_by_key(|c| c.width).map(|c| c.url.clone()),
        id: t.id,
        service: Service::YouTubeMusic,
        title: t.name,
        artists: t.artists.into_iter().map(|a| a.name).collect(),
        album: t.album.map(|a| a.name),
        duration_ms: t.duration.map(|s| s as u64 * 1000),
    }
}

#[async_trait]
impl Source for YouTubeMusic {
    fn service(&self) -> Service {
        Service::YouTubeMusic
    }

    async fn search_tracks(&self, query: &str) -> anyhow::Result<Vec<Track>> {
        let res = self.rp.query().music_search_tracks(query).await?;
        Ok(res.items.items.into_iter().map(to_track).collect())
    }

    async fn stream(&self, track: &Track) -> anyhow::Result<Stream> {
        let player = self.rp.query().player(&track.id).await?;
        // m4a/AAC: symphonia decodes it natively. (Opus/webm can come later with an opus decoder.)
        let filter = StreamFilter::new()
            .no_video()
            .audio_formats([AudioFormat::M4a])
            .audio_codecs([AudioCodec::Mp4a]);
        let a = player
            .select_audio_stream(&filter)
            .ok_or_else(|| anyhow!("no m4a audio stream for {}", track.id))?;
        Ok(Stream::Url { url: a.url.clone(), mime: Some(a.mime.clone()), loudness_db: a.loudness_db })
    }

    async fn mix(&self, track: &Track) -> anyhow::Result<Vec<Track>> {
        let radio = self.rp.query().music_radio_track(&track.id).await?;
        Ok(radio.items.into_iter().map(to_track).collect())
    }
}
