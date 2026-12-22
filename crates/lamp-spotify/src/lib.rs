//! Spotify for lamp, in pure Rust.
//!
//! Two sign-ins, the way Spotifast does it:
//! - **Library** (search, liked songs, playlists): the Spotify Web API with *your own* Client ID
//!   (developer.spotify.com → Create app, redirect URI `http://127.0.0.1:8989/login`, Web API ticked).
//!   Each user being their own developer sidesteps the 5-user cap on new apps.
//! - **Playback**: librespot plays the music itself (Premium only), after a one-time approval in the browser.
//!   Both sign-ins are remembered in `%APPDATA%\midnite lamp\spotify`.

use anyhow::{anyhow, Context};
use async_trait::async_trait;
use lamp_core::{Service, Source, Stream, Track};
use librespot_core::authentication::Credentials;
use librespot_core::cache::Cache;
use librespot_core::config::SessionConfig;
use librespot_core::session::Session;
use librespot_core::spotify_id::SpotifyId;
use librespot_core::SpotifyUri;
use librespot_playback::audio_backend;
use librespot_playback::config::{AudioFormat, PlayerConfig};
use librespot_playback::mixer::softmixer::SoftMixer;
use librespot_playback::mixer::{Mixer, MixerConfig};
use librespot_playback::player::{Player, PlayerEvent};
use rspotify::clients::{BaseClient, OAuthClient};
use rspotify::model::{PlayableItem, PlaylistId, SearchResult, SearchType};
use rspotify::prelude::Id;
use rspotify::{scopes, AuthCodePkceSpotify, Config, OAuth};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;

/// The redirect URI users register on their own Spotify app.
pub const REDIRECT_URI: &str = "http://127.0.0.1:8989/login";
/// librespot's own sign-in (its built-in client), for playback only.
const PLAYBACK_CLIENT_ID: &str = "65b708073fc0480ea92a077233ca87bd";
const PLAYBACK_REDIRECT: &str = "http://127.0.0.1:8898/login";

/// What playback reports, on librespot's thread.
#[derive(Debug, Clone)]
pub enum Event {
    Playing { id: String, pos_ms: u32 },
    Paused { id: String, pos_ms: u32 },
    Position { id: String, pos_ms: u32 },
    Ended { id: String },
    /// Spotify won't play this one here (region, removed, …)
    Unavailable { id: String },
}

struct Playback {
    player: Arc<Player>,
    mixer: Arc<SoftMixer>,
}

pub struct Spotify {
    api: Mutex<AuthCodePkceSpotify>,
    dir: PathBuf,
    playback: Mutex<Option<Playback>>,
}

fn to_track(t: rspotify::model::FullTrack) -> Option<Track> {
    Some(Track {
        id: t.id?.id().to_string(),
        service: Service::Spotify,
        artwork: t.album.images.iter().max_by_key(|i| i.width.unwrap_or(0)).map(|i| i.url.clone()),
        title: t.name,
        artists: t.artists.into_iter().map(|a| a.name).collect(),
        album: Some(t.album.name),
        duration_ms: Some(t.duration.num_milliseconds().max(0) as u64),
    })
}

/// A playlist in the library.
#[derive(Debug, Clone)]
pub struct PlaylistSummary {
    pub id: String,
    pub name: String,
    pub artwork: Option<String>,
    pub track_count: Option<u64>,
}

/// Open a link in the user's browser.
pub fn open_in_browser(url: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

/// Wait for the browser to come back to 127.0.0.1:<port>/login?code=… and return the code.
fn wait_for_code(port: u16) -> anyhow::Result<String> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", port)).with_context(|| format!("port {port} is busy"))?;
    for stream in listener.incoming() {
        let mut s = stream?;
        let mut buf = [0u8; 4096];
        let n = s.read(&mut buf)?;
        let req = String::from_utf8_lossy(&buf[..n]);
        let path = req.split_whitespace().nth(1).unwrap_or("");
        if !path.starts_with("/login") {
            let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
            continue;
        }
        let q = path.split_once('?').map(|(_, q)| q).unwrap_or("");
        let code = q.split('&').find_map(|kv| kv.strip_prefix("code=")).map(|c| c.to_string());
        let body = if code.is_some() {
            "<html><body style='background:#0b0b10;color:#e8e8ee;font:16px system-ui;padding:40px'>Spotify is connected to midnite lamp. You can close this tab.</body></html>"
        } else {
            "<html><body style='background:#0b0b10;color:#e8e8ee;font:16px system-ui;padding:40px'>Spotify sign-in was cancelled. You can close this tab.</body></html>"
        };
        let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes());
        return code.ok_or_else(|| anyhow!("Spotify sign-in was cancelled"));
    }
    Err(anyhow!("sign-in listener closed"))
}

impl Spotify {
    /// `client_id`: the user's own Spotify app. `dir`: where sign-ins are kept.
    pub fn new(client_id: &str, dir: &Path) -> Self {
        let _ = std::fs::create_dir_all(dir);
        let creds = rspotify::Credentials::new_pkce(client_id.trim());
        let oauth = OAuth {
            redirect_uri: REDIRECT_URI.into(),
            scopes: scopes!("user-library-read", "playlist-read-private", "playlist-read-collaborative", "user-read-private"),
            ..Default::default()
        };
        let config = Config { token_cached: true, token_refreshing: true, cache_path: dir.join("web_token.json"), ..Default::default() };
        Self { api: Mutex::new(AuthCodePkceSpotify::with_config(creds, oauth, config)), dir: dir.to_path_buf(), playback: Mutex::new(None) }
    }

    /// Where lamp keeps Spotify's sign-ins.
    pub fn default_dir() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(if cfg!(target_os = "macos") { "Library/Application Support" } else { ".local/share" })))
            .unwrap_or_else(|| ".".into());
        base.join("midnite lamp").join("spotify")
    }

    // ---------- library sign-in (your Client ID) ----------

    /// True if a library sign-in was saved (refreshes it if it expired).
    pub async fn library_signed_in(&self) -> bool {
        let api = self.api.lock().await;
        match api.read_token_cache(true).await {
            Ok(Some(tok)) => {
                let expired = tok.is_expired();
                *api.token.lock().await.unwrap() = Some(tok);
                !expired || api.refresh_token().await.is_ok()
            }
            _ => false,
        }
    }

    /// Opens Spotify's approval page in the browser and waits for the user to approve.
    pub async fn sign_in_library(&self) -> anyhow::Result<()> {
        let url = self.api.lock().await.get_authorize_url(None)?;
        open_in_browser(&url);
        let code = tokio::task::spawn_blocking(|| wait_for_code(8989)).await??;
        let api = self.api.lock().await;
        api.request_token(&code).await.context("Spotify didn't accept the sign-in")?;
        api.write_token_cache().await.ok();
        Ok(())
    }

    pub async fn sign_out(&self) {
        let _ = std::fs::remove_file(self.dir.join("web_token.json"));
        let _ = std::fs::remove_dir_all(self.dir.join("playback"));
        *self.playback.lock().await = None;
    }

    // ---------- library ----------

    pub async fn liked(&self, limit: u32) -> anyhow::Result<Vec<Track>> {
        let api = self.api.lock().await;
        let mut out = Vec::new();
        let mut offset = 0;
        while out.len() < limit as usize {
            let page = api.current_user_saved_tracks_manual(None, Some(50), Some(offset)).await?;
            let n = page.items.len();
            out.extend(page.items.into_iter().filter_map(|s| to_track(s.track)));
            if n < 50 {
                break;
            }
            offset += 50;
        }
        Ok(out)
    }

    pub async fn playlists(&self) -> anyhow::Result<Vec<PlaylistSummary>> {
        let api = self.api.lock().await;
        let mut out = Vec::new();
        let mut offset = 0;
        loop {
            let page = api.current_user_playlists_manual(Some(50), Some(offset)).await?;
            let n = page.items.len();
            out.extend(page.items.into_iter().map(|p| PlaylistSummary {
                id: p.id.id().to_string(),
                artwork: p.images.first().map(|i| i.url.clone()),
                track_count: Some(p.items.total as u64),
                name: p.name,
            }));
            if n < 50 || out.len() >= 500 {
                break;
            }
            offset += 50;
        }
        Ok(out)
    }

    pub async fn playlist_tracks(&self, id: &str, limit: u32) -> anyhow::Result<Vec<Track>> {
        let api = self.api.lock().await;
        let pid = PlaylistId::from_id(id.to_string())?;
        let mut out = Vec::new();
        let mut offset = 0;
        while out.len() < limit as usize {
            let page = api.playlist_items_manual(pid.as_ref(), None, None, Some(100), Some(offset)).await?;
            let n = page.items.len();
            out.extend(page.items.into_iter().filter_map(|i| match i.item {
                Some(PlayableItem::Track(t)) => to_track(t),
                _ => None,
            }));
            if n < 100 {
                break;
            }
            offset += 100;
        }
        Ok(out)
    }

    // ---------- playback (librespot) ----------

    /// Connect playback: reuses the saved approval, or opens the approval page once.
    /// `on_event` is called from librespot's threads.
    pub async fn connect_playback(&self, on_event: impl Fn(Event) + Send + 'static) -> anyhow::Result<()> {
        if self.playback.lock().await.is_some() {
            return Ok(());
        }
        let cache = Cache::new(Some(self.dir.join("playback")), None, None, None)?;
        let creds = match cache.credentials() {
            Some(c) => c,
            None => {
                let client = librespot_oauth::OAuthClientBuilder::new(PLAYBACK_CLIENT_ID, PLAYBACK_REDIRECT, vec!["streaming"])
                    .open_in_browser()
                    .with_custom_message("Spotify is connected to midnite lamp. You can close this tab.")
                    .build()
                    .map_err(|e| anyhow!("{e}"))?;
                let tok = client.get_access_token_async().await.map_err(|e| anyhow!("Spotify playback approval: {e}"))?;
                Credentials::with_access_token(tok.access_token)
            }
        };
        let session = Session::new(SessionConfig::default(), Some(cache));
        session.connect(creds, true).await.context("connecting to Spotify (playback needs Premium)")?;

        let mixer = Arc::new(SoftMixer::open(MixerConfig::default()).map_err(|e| anyhow!("{e}"))?);
        let backend = audio_backend::find(None).ok_or_else(|| anyhow!("no audio output"))?;
        let player = Player::new(PlayerConfig::default(), session, mixer.get_soft_volume(), move || backend(None, AudioFormat::default()));

        let mut events = player.get_player_event_channel();
        tokio::spawn(async move {
            let id_of = |u: &SpotifyUri| match u {
                SpotifyUri::Track { id } => id.to_base62().unwrap_or_default(),
                _ => String::new(),
            };
            while let Some(ev) = events.recv().await {
                let out = match ev {
                    PlayerEvent::Playing { track_id, position_ms, .. } => Some(Event::Playing { id: id_of(&track_id), pos_ms: position_ms }),
                    PlayerEvent::Paused { track_id, position_ms, .. } => Some(Event::Paused { id: id_of(&track_id), pos_ms: position_ms }),
                    PlayerEvent::PositionCorrection { track_id, position_ms, .. }
                    | PlayerEvent::PositionChanged { track_id, position_ms, .. }
                    | PlayerEvent::Seeked { track_id, position_ms, .. } => Some(Event::Position { id: id_of(&track_id), pos_ms: position_ms }),
                    PlayerEvent::EndOfTrack { track_id, .. } => Some(Event::Ended { id: id_of(&track_id) }),
                    PlayerEvent::Unavailable { track_id, .. } => Some(Event::Unavailable { id: id_of(&track_id) }),
                    _ => None,
                };
                if let Some(e) = out {
                    on_event(e);
                }
            }
        });
        *self.playback.lock().await = Some(Playback { player, mixer });
        Ok(())
    }

    pub async fn playback_ready(&self) -> bool {
        self.playback.lock().await.is_some()
    }

    pub async fn load(&self, track_id: &str) -> anyhow::Result<()> {
        let pb = self.playback.lock().await;
        let pb = pb.as_ref().ok_or_else(|| anyhow!("Spotify playback isn't connected"))?;
        let id = SpotifyId::from_base62(track_id).map_err(|e| anyhow!("{e}"))?;
        pb.player.load(SpotifyUri::Track { id }, true, 0);
        Ok(())
    }

    pub async fn play(&self) {
        if let Some(pb) = self.playback.lock().await.as_ref() {
            pb.player.play();
        }
    }
    pub async fn pause(&self) {
        if let Some(pb) = self.playback.lock().await.as_ref() {
            pb.player.pause();
        }
    }
    pub async fn seek(&self, secs: f64) {
        if let Some(pb) = self.playback.lock().await.as_ref() {
            pb.player.seek((secs.max(0.) * 1000.) as u32);
        }
    }
    pub async fn set_volume(&self, v: f64) {
        if let Some(pb) = self.playback.lock().await.as_ref() {
            pb.mixer.set_volume((v.clamp(0., 1.) * u16::MAX as f64) as u16);
        }
    }
}

#[async_trait]
impl Source for Spotify {
    fn service(&self) -> Service {
        Service::Spotify
    }

    async fn search_tracks(&self, query: &str) -> anyhow::Result<Vec<Track>> {
        let api = self.api.lock().await;
        let res = api.search(query, SearchType::Track, None, None, Some(20), None).await?;
        Ok(match res {
            SearchResult::Tracks(page) => page.items.into_iter().filter_map(to_track).collect(),
            _ => Vec::new(),
        })
    }

    async fn stream(&self, _track: &Track) -> anyhow::Result<Stream> {
        Ok(Stream::Managed)
    }

    /// Spotify closed recommendations (Nov 2024) and artist top tracks (Feb 2026) to apps like this, so the mix
    /// is more songs by the same artist, from search.
    async fn mix(&self, track: &Track) -> anyhow::Result<Vec<Track>> {
        let Some(artist) = track.artists.first() else { return Ok(Vec::new()) };
        let api = self.api.lock().await;
        let q = format!("artist:\"{}\"", artist.replace('"', ""));
        let res = api.search(&q, SearchType::Track, None, None, Some(30), None).await?;
        let SearchResult::Tracks(page) = res else { return Ok(Vec::new()) };
        let mut seen = std::collections::HashSet::new();
        seen.insert(track.title.to_lowercase());
        Ok(page.items.into_iter().filter_map(to_track).filter(|t| t.id != track.id && seen.insert(t.title.to_lowercase())).collect())
    }
}
