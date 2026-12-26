//! Spotify for lamp, in pure Rust: one approval in the browser, then the library, search and playback all work.
//!
//! Everything goes through librespot, an open-source Spotify client, signed in as the listener. Nobody has to be a
//! Spotify developer. Playing music needs Premium; a free account still gets its library (lamp then plays the
//! songs from YouTube Music). The sign-in is remembered in `%APPDATA%\midnite lamp\spotify`.
//!
//! Lists come from the same service Spotify's own apps ask. If that ever fails, the public Web API is tried next.

mod browser;
mod out;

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
use librespot_playback::config::{Bitrate, PlayerConfig};
use librespot_playback::mixer::softmixer::SoftMixer;
use librespot_playback::mixer::{Mixer, MixerConfig};
use librespot_playback::player::{Player, PlayerEvent};
use librespot_protocol as proto;
use protobuf::{EnumOrUnknown, Message};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, Notify};

/// librespot's own client, and the address its sign-in comes back to.
const CLIENT_ID: &str = "65b708073fc0480ea92a077233ca87bd";
const PORT: u16 = 8898;
const SCOPES: &str = "streaming user-read-private user-library-read playlist-read-private playlist-read-collaborative";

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

/// Who signed in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Account {
    pub name: String,
    pub photo: Option<String>,
    /// without Premium, Spotify doesn't let lamp play its music
    pub premium: bool,
}

struct Live {
    session: Session,
    player: Arc<Player>,
    mixer: Arc<SoftMixer>,
}

pub struct Spotify {
    dir: PathBuf,
    live: Mutex<Option<Live>>,
    stop: Notify,
    volume: StdMutex<f64>,
    on_event: Arc<dyn Fn(Event) + Send + Sync>,
    /// the equalizer lamp wants, and what has been heard so far
    sound: Arc<out::Sound>,
    /// the public Web API said it was asked too often: not before then
    rest: Arc<StdMutex<Option<Instant>>>,
}

/// A playlist in the library.
#[derive(Debug, Clone, PartialEq)]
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

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn cover(id: &[u8]) -> String {
    format!("https://i.scdn.co/image/{}", hex(id))
}
fn id_in<'a>(uri: &'a str, kind: &str) -> Option<&'a str> {
    // "spotify:track:<id>", and the older "spotify:user:<name>:playlist:<id>"
    let mut parts = uri.rsplit(':');
    let id = parts.next()?;
    (parts.next()? == kind && id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(id)
}

fn from_meta(id: &str, t: proto::metadata::Track) -> Track {
    let covers = &t.album.cover_group.image;
    let covers = if covers.is_empty() { &t.album.cover } else { covers };
    Track {
        id: id.to_string(),
        service: Service::Spotify,
        title: t.name().to_string(),
        artists: t.artist.iter().map(|a| a.name().to_string()).collect(),
        album: Some(t.album.name().to_string()).filter(|a| !a.is_empty()),
        duration_ms: Some(t.duration().max(0) as u64),
        artwork: covers.iter().max_by_key(|i| i.width()).map(|i| cover(i.file_id())),
    }
}

fn from_web(t: &Value) -> Option<Track> {
    Some(Track {
        id: t["id"].as_str()?.to_string(),
        service: Service::Spotify,
        title: t["name"].as_str()?.to_string(),
        artists: t["artists"].as_array()?.iter().filter_map(|a| a["name"].as_str().map(|s| s.to_string())).collect(),
        album: t["album"]["name"].as_str().map(|s| s.to_string()),
        duration_ms: t["duration_ms"].as_u64(),
        artwork: widest(&t["album"]["images"]),
    })
}
fn widest(images: &Value) -> Option<String> {
    images.as_array()?.iter().max_by_key(|i| i["width"].as_u64().unwrap_or(0))?["url"].as_str().map(|s| s.to_string())
}

/// The names of the lists in an answer about someone's playlists (folders and other things in it are left out).
fn lists_in(l: &proto::playlist4_external::SelectedListContent) -> Vec<PlaylistSummary> {
    let c = &l.contents;
    c.items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| {
            let id = id_in(item.uri(), "playlist")?;
            let m = c.meta_items.get(i);
            let a = m.map(|m| &m.attributes);
            let name = a.map(|a| a.name()).filter(|n| !n.is_empty())?;
            let art = a.and_then(|a| {
                let named = a.picture_size.iter().find(|p| p.target_name() == "large").or(a.picture_size.last()).map(|p| p.url().to_string());
                named.or_else(|| Some(a.picture()).filter(|p| p.len() == 20).map(cover))
            });
            Some(PlaylistSummary { id: id.into(), name: name.into(), artwork: art, track_count: m.filter(|m| m.has_length()).map(|m| m.length().max(0) as u64) })
        })
        .collect()
}

impl Spotify {
    /// `dir`: where the sign-in is kept. `on_event` is called from librespot's threads.
    pub fn new(dir: &Path, on_event: impl Fn(Event) + Send + Sync + 'static) -> Self {
        let on_event: Arc<dyn Fn(Event) + Send + Sync> = Arc::new(on_event);
        let _ = std::fs::create_dir_all(dir);
        // the older lamp kept a second sign-in here
        let _ = std::fs::remove_file(dir.join("web_token.json"));
        // and this one a player of Spotify's that lamp no longer uses
        let _ = std::fs::remove_dir_all(dir.join("player"));
        Self { dir: dir.to_path_buf(), live: Mutex::new(None), stop: Notify::new(), volume: StdMutex::new(1.), sound: Default::default(), rest: Default::default(), on_event }
    }

    /// Where lamp keeps Spotify's sign-in.
    pub fn default_dir() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(if cfg!(target_os = "macos") { "Library/Application Support" } else { ".local/share" })))
            .unwrap_or_else(|| ".".into());
        base.join("midnite lamp").join("spotify")
    }

    fn cache(&self) -> anyhow::Result<Cache> {
        Ok(Cache::new(Some(self.dir.join("playback")), None, None, None)?)
    }

    // ---------- signing in ----------

    /// Opens Spotify's approval page in the browser and waits for a yes. Ask again and the earlier try is dropped.
    pub async fn sign_in(&self) -> anyhow::Result<Account> {
        self.stop.notify_waiters();
        tokio::time::sleep(Duration::from_millis(60)).await; // an earlier try lets go of the address
        let a = browser::Attempt::new(CLIENT_ID, PORT);
        let on = a.listen().await?;
        open_in_browser(&a.url(SCOPES));
        let code = tokio::select! {
            r = a.wait(on, Duration::from_secs(600)) => r?,
            _ = self.stop.notified() => return Err(anyhow!("cancelled")),
        };
        let token = a.token(&code).await?;
        *self.live.lock().await = None;
        self.start(Credentials::with_access_token(token)).await?;
        self.account().await
    }

    /// Stop waiting for the browser.
    pub fn cancel(&self) {
        self.stop.notify_waiters();
    }

    /// Come back with the remembered sign-in.
    pub async fn resume(&self) -> anyhow::Result<Account> {
        self.session().await?;
        self.account().await
    }

    // ---------- when Spotify keeps the song keys to itself ----------

    /// Spotify lately doesn't give this account song keys. Tried again after a week, in case it changed its mind.
    pub fn refuses(&self) -> bool {
        std::fs::metadata(self.dir.join("refused")).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().unwrap_or_default() < Duration::from_secs(7 * 86400))
    }
    /// A song didn't play. Ask for its key by itself, to know if it's this song or the whole account.
    pub async fn look_into(&self, track_id: &str) -> bool {
        let refused = async {
            let s = self.session().await?;
            let raw = self.raw(&[track_id.to_string()]).await?;
            let t = raw.get(track_id).ok_or_else(|| anyhow!("no such song"))?;
            let f = t.file.iter().chain(t.alternative.iter().flat_map(|a| &a.file)).next().ok_or_else(|| anyhow!("no files here"))?;
            let id = SpotifyId::from_base62(track_id).map_err(|e| anyhow!("{e}"))?;
            anyhow::Ok(s.audio_key().request(id, librespot_core::FileId::from_raw(f.file_id())).await.is_err())
        }
        .await;
        match refused {
            Ok(true) => {
                tracing::warn!("Spotify doesn't give this account song keys");
                let _ = std::fs::write(self.dir.join("refused"), b"");
                true
            }
            Ok(false) => {
                let _ = std::fs::remove_file(self.dir.join("refused"));
                false
            }
            Err(e) => {
                tracing::info!("couldn't look into {track_id}: {e:#}");
                false
            }
        }
    }
    pub async fn sign_out(&self) {
        let _ = std::fs::remove_file(self.dir.join("refused"));
        if let Some(l) = self.live.lock().await.take() {
            l.player.stop();
            l.session.shutdown();
        }
        let _ = std::fs::remove_dir_all(self.dir.join("playback"));
    }

    async fn account(&self) -> anyhow::Result<Account> {
        let s = self.session().await?;
        // the kind of account arrives a moment after connecting
        let mut kind = None;
        for _ in 0..30 {
            kind = s.get_user_attribute("type");
            if kind.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let user = s.username();
        let profile: Value = match s.spclient().get_user_profile(&user, Some(0), Some(0)).await {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_default(),
            Err(_) => Value::Null,
        };
        Ok(Account {
            name: profile["name"].as_str().unwrap_or(&user).to_string(),
            photo: profile["image_url"].as_str().filter(|u| u.starts_with("https://")).map(|u| u.to_string()),
            premium: kind.as_deref().map(|k| k == "premium").unwrap_or(true),
        })
    }

    async fn start(&self, creds: Credentials) -> anyhow::Result<Session> {
        let session = Session::new(SessionConfig::default(), Some(self.cache()?));
        session.connect(creds, true).await.context("Spotify didn't let lamp in")?;
        let mixer = Arc::new(SoftMixer::open(MixerConfig::default()).map_err(|e| anyhow!("{e}"))?);
        mixer.set_volume((*self.volume.lock().unwrap() * u16::MAX as f64) as u16);
        let backend = audio_backend::find(None).ok_or_else(|| anyhow!("no audio output"))?;
        let player = Player::new(PlayerConfig { bitrate: Bitrate::Bitrate320, normalisation: true, ..Default::default() }, session.clone(), mixer.get_soft_volume(), {
            let (sound, volume) = (self.sound.clone(), mixer.get_soft_volume());
            move || Box::new(out::Tap::new(backend, sound, volume))
        });

        let mut events = player.get_player_event_channel();
        let on_event = self.on_event.clone();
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
        *self.live.lock().await = Some(Live { session: session.clone(), player, mixer });
        Ok(session)
    }

    /// The connection, made again if it was lost (sleep, Wi-Fi, Spotify hanging up).
    async fn session(&self) -> anyhow::Result<Session> {
        if let Some(l) = self.live.lock().await.as_ref().filter(|l| !l.session.is_invalid()) {
            return Ok(l.session.clone());
        }
        let creds = self.cache()?.credentials().ok_or_else(|| anyhow!("Spotify isn't connected"))?;
        self.start(creds).await
    }

    // ---------- library ----------

    /// Ask Spotify's public Web API.
    async fn web(&self, path: &str) -> anyhow::Result<Value> {
        // asking again and again only makes it last longer
        if self.rest.lock().unwrap().is_some_and(|t| t > Instant::now()) {
            anyhow::bail!("asked too often lately");
        }
        let rest = self.rest.clone();
        let token = self.session().await?.login5().auth_token().await.map_err(|e| anyhow!("{e}"))?.access_token;
        let url = if path.starts_with("https://api.spotify.com/") { path.to_string() } else { format!("https://api.spotify.com/v1/{path}") };
        tokio::task::spawn_blocking(move || {
            let mut r = ureq::get(&url).config().timeout_global(Some(Duration::from_secs(20))).http_status_as_error(false).build().header("Authorization", format!("Bearer {token}")).call()?;
            if r.status() == 429 {
                let secs = r.headers().get("Retry-After").and_then(|h| h.to_str().ok()?.parse::<u64>().ok()).unwrap_or(120).clamp(60, 3600);
                *rest.lock().unwrap() = Some(Instant::now() + Duration::from_secs(secs));
                anyhow::bail!("asked too often, not again for {secs} s");
            }
            anyhow::ensure!(r.status().is_success(), "http status: {}", r.status().as_u16());
            Ok(serde_json::from_str(&r.body_mut().with_config().limit(20_000_000).read_to_string()?)?)
        })
        .await?
    }
    async fn web_tracks(&self, first: &str, limit: usize) -> anyhow::Result<Vec<Track>> {
        let (mut out, mut next) = (Vec::new(), Some(first.to_string()));
        while let Some(url) = next.take().filter(|_| out.len() < limit) {
            let v = self.web(&url).await?;
            out.extend(v["items"].as_array().into_iter().flatten().filter_map(|i| from_web(if i["track"].is_object() { &i["track"] } else { &i["item"] })));
            next = v["next"].as_str().map(|s| s.to_string());
        }
        Ok(out)
    }

    /// Everything Spotify knows about these songs, by id.
    async fn raw(&self, ids: &[String]) -> anyhow::Result<HashMap<String, proto::metadata::Track>> {
        use proto::extended_metadata::{BatchedEntityRequest, EntityRequest, ExtensionQuery};
        use proto::extension_kind::ExtensionKind;
        let s = self.session().await?;
        let mut found: HashMap<String, proto::metadata::Track> = HashMap::new();
        for part in ids.chunks(300) {
            let mut req = BatchedEntityRequest::new();
            let mut head = proto::extended_metadata::BatchedEntityRequestHeader::new();
            head.country = s.country();
            head.catalogue = "premium".into();
            req.header = Some(head).into();
            req.entity_request = part
                .iter()
                .map(|id| EntityRequest { entity_uri: format!("spotify:track:{id}"), query: vec![ExtensionQuery { extension_kind: EnumOrUnknown::new(ExtensionKind::TRACK_V4), ..Default::default() }], ..Default::default() })
                .collect();
            let res = s.spclient().get_extended_metadata(req).await.map_err(|e| anyhow!("{e}"))?;
            for d in res.extended_metadata.iter().flat_map(|a| &a.extension_data) {
                if let (Some(id), Ok(t)) = (id_in(&d.entity_uri, "track"), proto::metadata::Track::parse_from_bytes(&d.extension_data.value)) {
                    found.insert(id.to_string(), t);
                }
            }
        }
        if found.is_empty() && !ids.is_empty() {
            anyhow::bail!("Spotify sent no song details");
        }
        Ok(found)
    }
    /// Titles, artists and covers for a list of songs, in the same order.
    async fn details(&self, ids: Vec<String>) -> anyhow::Result<Vec<Track>> {
        let mut found = self.raw(&ids).await?;
        Ok(ids.iter().filter_map(|id| found.remove(id).map(|t| from_meta(id, t))).filter(|t| !t.title.is_empty()).collect())
    }

    /// The songs of anything Spotify can play through: liked songs, a search, …
    async fn songs_of(&self, uri: &str, limit: usize) -> anyhow::Result<Vec<Track>> {
        let ids = self.ids_of(uri, limit).await?;
        self.details(ids).await
    }
    async fn ids_of(&self, uri: &str, limit: usize) -> anyhow::Result<Vec<String>> {
        let s = self.session().await?;
        let ctx = s.spclient().get_context(uri).await.map_err(|e| anyhow!("{e}"))?;
        let mut seen = HashSet::new();
        let mut ids: Vec<String> = Vec::new();
        for p in &ctx.pages {
            let mut page = p.clone();
            // long lists come in pieces
            for _ in 0..200 {
                ids.extend(page.tracks.iter().filter_map(|t| id_in(t.uri(), "track")).filter(|i| seen.insert(i.to_string())).map(|i| i.to_string()));
                if ids.len() >= limit || page.next_page_url().is_empty() {
                    break;
                }
                let b = s.spclient().get_next_page(page.next_page_url()).await.map_err(|e| anyhow!("{e}"))?;
                page = protobuf_json(&b)?;
            }
        }
        ids.truncate(limit);
        Ok(ids)
    }

    /// An artist's most played songs, by the artist's name.
    pub async fn artist_songs(&self, name: &str) -> anyhow::Result<Vec<Track>> {
        let ids = self.ids_of(&format!("spotify:search:{}", browser::enc(name).replace("%20", "+")), 20).await?;
        let want = name.to_lowercase();
        let raw = self.raw(&ids).await?;
        let gid = ids.iter().filter_map(|i| raw.get(i)).flat_map(|t| &t.artist).find(|a| a.name().to_lowercase() == want).map(|a| a.gid().to_vec()).ok_or_else(|| anyhow!("{name} isn't on Spotify"))?;
        let id = SpotifyId::from_raw(&gid).and_then(|i| i.to_base62()).map_err(|e| anyhow!("{e}"))?;
        self.songs_of(&format!("spotify:artist:{id}"), 20).await
    }

    /// An album's songs, by its name and artist.
    pub async fn album_songs(&self, name: &str, artist: &str) -> anyhow::Result<Vec<Track>> {
        let ids = self.ids_of(&format!("spotify:search:{}", browser::enc(&format!("{name} {artist}")).replace("%20", "+")), 30).await?;
        let (want, by) = (name.to_lowercase(), artist.to_lowercase());
        let raw = self.raw(&ids).await?;
        let of = |t: &&proto::metadata::Track| by.is_empty() || t.artist.iter().chain(&t.album.artist).any(|a| a.name().to_lowercase() == by);
        let all: Vec<_> = ids.iter().filter_map(|i| raw.get(i)).filter(of).collect();
        let hit = all.iter().find(|t| t.album.name().to_lowercase() == want).or_else(|| all.iter().find(|t| t.album.name().to_lowercase().starts_with(&want)));
        let gid = hit.map(|t| t.album.gid().to_vec()).ok_or_else(|| anyhow!("that album isn't on Spotify"))?;
        let id = SpotifyId::from_raw(&gid).and_then(|i| i.to_base62()).map_err(|e| anyhow!("{e}"))?;
        self.songs_of(&format!("spotify:album:{id}"), 200).await
    }

    pub async fn liked(&self, limit: u32) -> anyhow::Result<Vec<Track>> {
        let user = self.session().await?.username();
        match self.songs_of(&format!("spotify:user:{user}:collection"), limit as usize).await {
            Ok(t) => Ok(t),
            Err(e) => {
                tracing::warn!("Spotify liked songs, first way: {e:#}");
                self.web_tracks("me/tracks?limit=50", limit as usize).await
            }
        }
    }

    pub async fn playlists(&self) -> anyhow::Result<Vec<PlaylistSummary>> {
        match self.root_lists().await {
            Ok(l) => Ok(l),
            Err(e) => {
                tracing::warn!("Spotify playlists, first way: {e:#}");
                let (mut out, mut next) = (Vec::new(), Some("me/playlists?limit=50".to_string()));
                while let Some(url) = next.take().filter(|_| out.len() < 500) {
                    let v = self.web(&url).await?;
                    out.extend(v["items"].as_array().into_iter().flatten().filter_map(|p| {
                        let n = p["tracks"]["total"].as_u64().or(p["items"]["total"].as_u64());
                        Some(PlaylistSummary { id: p["id"].as_str()?.into(), name: p["name"].as_str()?.into(), artwork: widest(&p["images"]), track_count: n })
                    }));
                    next = v["next"].as_str().map(|s| s.to_string());
                }
                Ok(out)
            }
        }
    }
    async fn root_lists(&self) -> anyhow::Result<Vec<PlaylistSummary>> {
        let s = self.session().await?;
        let mut out = Vec::new();
        for page in 0..10 {
            let b = s.spclient().get_rootlist(page * 120, Some(120)).await.map_err(|e| anyhow!("{e}"))?;
            let l = proto::playlist4_external::SelectedListContent::parse_from_bytes(&b)?;
            out.extend(lists_in(&l));
            if l.contents.items.len() < 120 {
                break;
            }
        }
        Ok(out)
    }

    pub async fn playlist_tracks(&self, id: &str, limit: u32) -> anyhow::Result<Vec<Track>> {
        let first = async {
            let s = self.session().await?;
            let pid = SpotifyId::from_base62(id).map_err(|e| anyhow!("{e}"))?;
            let b = s.spclient().get_playlist(&pid).await.map_err(|e| anyhow!("{e}"))?;
            let l = proto::playlist4_external::SelectedListContent::parse_from_bytes(&b)?;
            let ids: Vec<String> = l.contents.items.iter().filter_map(|i| id_in(i.uri(), "track")).take(limit as usize).map(|i| i.to_string()).collect();
            self.details(ids).await
        };
        match first.await {
            Ok(t) => Ok(t),
            Err(e) => {
                tracing::warn!("Spotify playlist, first way: {e:#}");
                self.web_tracks(&format!("playlists/{id}/items?limit=100"), limit as usize).await
            }
        }
    }

    // ---------- playback ----------

    pub async fn load(&self, track_id: &str) -> anyhow::Result<()> {
        if self.refuses() {
            anyhow::bail!("refused");
        }
        self.session().await?;
        let live = self.live.lock().await;
        let l = live.as_ref().ok_or_else(|| anyhow!("Spotify isn't connected"))?;
        let id = SpotifyId::from_base62(track_id).map_err(|e| anyhow!("{e}"))?;
        l.player.load(SpotifyUri::Track { id }, true, 0);
        Ok(())
    }
    /// How loud a song is all along, before it's played: Spotify has measured every song. One number 0..1 for each
    /// tenth of a second, on about the scale lamp's own ear uses.
    pub async fn loudness(&self, track_id: &str) -> anyhow::Result<Vec<f32>> {
        let s = self.session().await?;
        let b = s.spclient().request_as_json(&http::Method::GET, &format!("/audio-attributes/v1/audio-analysis/{track_id}?format=json"), None, None).await.map_err(|e| anyhow!("{e}"))?;
        loudness(&serde_json::from_slice(&b)?).ok_or_else(|| anyhow!("no measurements in it"))
    }
    /// Fetch the song after this one early, so it starts without a wait.
    pub async fn preload(&self, track_id: &str) {
        if let (Some(l), Ok(id)) = (self.live.lock().await.as_ref(), SpotifyId::from_base62(track_id)) {
            l.player.preload(SpotifyUri::Track { id });
        }
    }
    pub async fn play(&self) {
        if let Some(l) = self.live.lock().await.as_ref() {
            l.player.play();
        }
    }
    pub async fn pause(&self) {
        if let Some(l) = self.live.lock().await.as_ref() {
            l.player.pause();
        }
    }
    pub async fn seek(&self, secs: f64) {
        let ms = (secs.max(0.) * 1000.) as u32;
        if let Some(l) = self.live.lock().await.as_ref() {
            l.player.seek(ms);
        }
    }
    /// Gains in dB for each band; None leaves the sound alone.
    pub fn set_eq(&self, gains: Option<[f32; 10]>) {
        self.sound.set_eq(gains);
    }
    /// The last beat that was heard, at 44.1 kHz and as loud as it was, if something is playing.
    pub fn last(&self) -> Option<Vec<[f32; 2]>> {
        self.sound.last()
    }
    /// How fast it plays (its pitch goes along), and how much of a room it rings in, 0..1.
    pub fn set_warp(&self, speed: f32, room: f32) {
        self.sound.set_warp(speed, room);
    }
    /// How loud the singer is, 0..1.
    pub fn set_voice(&self, v: f32) {
        self.sound.set_voice(v);
    }
    /// Where it seems to play (made for 44.1 kHz) and which one that is, 0 for none; how much its highs are filled in, 0..1.
    pub fn set_space(&self, id: u32, r: Option<Arc<lamp_core::space::Response>>, lift: f32) {
        self.sound.set_space(id, r, lift);
    }
    /// What is coming out of the speakers right now. A beat since the last look isn't lost.
    pub fn heard(&self) -> Option<lamp_core::sound::Heard> {
        self.sound.now()
    }
    pub async fn set_volume(&self, v: f64) {
        *self.volume.lock().unwrap() = v.clamp(0., 1.);
        if let Some(l) = self.live.lock().await.as_ref() {
            l.mixer.set_volume((v.clamp(0., 1.) * u16::MAX as f64) as u16);
        }
    }
}

fn protobuf_json(b: &[u8]) -> anyhow::Result<proto::context_page::ContextPage> {
    Ok(protobuf_json_mapping::parse_from_str_with_options(std::str::from_utf8(b)?, &protobuf_json_mapping::ParseOptions { ignore_unknown_fields: true, ..Default::default() })?)
}

#[async_trait]
impl Source for Spotify {
    fn service(&self) -> Service {
        Service::Spotify
    }

    async fn search_tracks(&self, query: &str) -> anyhow::Result<Vec<Track>> {
        let q = browser::enc(query.trim());
        // the public search ranks better, but it's rationed; the app's own is always there
        match self.web(&format!("search?type=track&limit=20&q={q}")).await {
            Ok(v) if v["tracks"]["items"].is_array() => return Ok(v["tracks"]["items"].as_array().into_iter().flatten().filter_map(from_web).collect()),
            Ok(_) => {}
            Err(e) if self.rest.lock().unwrap().is_some_and(|t| t > Instant::now()) => tracing::debug!("Spotify search, first way: {e:#}"),
            Err(e) => tracing::info!("Spotify search, first way: {e:#}"),
        }
        self.songs_of(&format!("spotify:search:{}", q.replace("%20", "+")), 20).await
    }

    async fn stream(&self, _track: &Track) -> anyhow::Result<Stream> {
        Ok(Stream::Managed)
    }

    /// Only used when YouTube Music doesn't know the song (its radio is better): more by the same artist.
    async fn mix(&self, track: &Track) -> anyhow::Result<Vec<Track>> {
        let Some(artist) = track.artists.first() else { return Ok(Vec::new()) };
        let mut seen = HashSet::from([track.title.to_lowercase()]);
        Ok(self.search_tracks(artist).await?.into_iter().filter(|t| t.id != track.id && seen.insert(t.title.to_lowercase())).collect())
    }
}

fn loudness(v: &Value) -> Option<Vec<f32>> {
    let mut out: Vec<f32> = vec![];
    for g in v["segments"].as_array()? {
        let (at, long) = (g["start"].as_f64()?, g["duration"].as_f64()?);
        // it starts this loud and gets that loud: most of it is nearer the second
        let db = 0.35 * g["loudness_start"].as_f64()? + 0.65 * g["loudness_max"].as_f64()?;
        let l = (0.55 + (db as f32 + 6.) * 0.0275).clamp(0., 1.);
        let (a, b) = ((at * 10.) as usize, ((at + long) * 10.).ceil() as usize);
        if b > 60 * 60 * 10 {
            return None;
        }
        out.resize(out.len().max(b), 0.);
        out[a..b].iter_mut().for_each(|c| *c = c.max(l));
    }
    (out.len() > 100).then_some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_drop_can_be_seen_in_spotifys_numbers() {
        // quiet verse, a build that gets a little louder, a breath, and the drop at 40 seconds
        let db = |t: f64| match t { t if t < 25. => -17., t if t < 39.5 => -15.5 + (t - 25.) * 0.15, t if t < 40. => -30., t if t < 80. => -6., _ => -16. };
        let segments: Vec<_> = (0..480).map(|i| { let t = i as f64 * 0.25; serde_json::json!({ "start": t, "duration": 0.25, "loudness_start": db(t) - 4., "loudness_max": db(t) + (i % 3) as f64 }) }).collect();
        let l = super::loudness(&serde_json::json!({ "segments": segments })).unwrap();
        let mut s = lamp_core::shape::Shape::default();
        l.iter().enumerate().for_each(|(i, v)| s.put((i as f32 + 0.5) * lamp_core::shape::STEP, [*v; 3]));
        let p = s.plan();
        assert!(p.whole && p.drops.len() == 1 && (p.drops[0].at - 40.).abs() < 0.3, "{:?}", p.drops);
        assert!(super::loudness(&serde_json::json!({ "error": 404 })).is_none());
    }
    use super::*;
    use proto::playlist4_external::{Item, ListAttributes, ListItems, MetaItem, SelectedListContent};

    #[test]
    fn reads_the_playlists_and_skips_folders() {
        let mut l = SelectedListContent::new();
        let mut c = ListItems::new();
        for (uri, name) in [("spotify:start-group:abc:stuff", ""), ("spotify:playlist:37i9dQZF1DXcBWIGoYBM5M", "late"), ("spotify:user:me:playlist:0123456789abcdefABCDEF", "old"), ("spotify:end-group:abc", "")] {
            let mut i = Item::new();
            i.set_uri(uri.into());
            c.items.push(i);
            let mut a = ListAttributes::new();
            a.set_name(name.into());
            a.set_picture(vec![0xab; 20]);
            let mut m = MetaItem::new();
            m.attributes = Some(a).into();
            m.set_length(7);
            c.meta_items.push(m);
        }
        l.contents = Some(c).into();
        let l = SelectedListContent::parse_from_bytes(&{
            l.contents.as_mut().unwrap().set_pos(0);
            l.contents.as_mut().unwrap().set_truncated(false);
            l.write_to_bytes().unwrap()
        })
        .unwrap();
        let got = lists_in(&l);
        assert_eq!(got.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["late", "old"]);
        assert_eq!(got[0].artwork.as_deref(), Some("https://i.scdn.co/image/abababababababababababababababababababab"));
        assert_eq!(got[1].track_count, Some(7));
    }

    #[test]
    fn reads_songs_from_both_places() {
        let v = serde_json::json!({"id":"a","name":"Nights","duration_ms":307000,"artists":[{"name":"Frank Ocean"}],"album":{"name":"Blonde","images":[{"url":"s","width":64},{"url":"l","width":640}]}});
        let t = from_web(&v).unwrap();
        assert_eq!((t.artwork.as_deref(), t.artists.len()), (Some("l"), 1));
        assert_eq!(id_in("spotify:track:4uLU6hMCjMI75M1A2tKUQC", "track"), Some("4uLU6hMCjMI75M1A2tKUQC"));
        assert_eq!(id_in("spotify:local:x:y:z:1", "track"), None);
        let page = protobuf_json(br#"{"nextPageUrl":"hm://x","tracks":[{"uri":"spotify:track:4uLU6hMCjMI75M1A2tKUQC","brandNew":1}]}"#).unwrap();
        assert_eq!((page.tracks.len(), page.next_page_url()), (1, "hm://x"));
    }
}
