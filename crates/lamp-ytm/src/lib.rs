//! YouTube Music for lamp, in pure Rust.
//!
//! The old lamp ran music.youtube.com in a hidden browser window and read the page. This talks to the same
//! YouTube Music API directly through rustypipe, so there is no browser, no page and no JavaScript.

use anyhow::{anyhow, Context};
use async_trait::async_trait;
use lamp_core::{Album, Artist, Service, Source, Stream, Track};
use rustypipe::client::{ClientType, RustyPipe, RustyPipeQuery};
use rustypipe::model::{AudioCodec, AudioFormat, TrackItem};
use rustypipe::param::{Country, StreamFilter};

mod feed;
pub use feed::{Chip, Feed, More};

/// lamp introduces itself the same way here and in its player page, because they share one sign-in.
pub const BROWSER: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub struct YouTubeMusic {
    rp: RustyPipe,
    /// albums seen on Home, by name: their own ids
    known: std::sync::Mutex<std::collections::HashMap<String, String>>,
    /// where you are, once YouTube Music's page has said: charts and Home are for that country
    country: std::sync::RwLock<Option<Country>>,
}

impl YouTubeMusic {
    /// `storage_dir` keeps rustypipe's cache (and, later, the sign-in) between runs.
    pub fn new(storage_dir: Option<&std::path::Path>) -> anyhow::Result<Self> {
        // (it would write a file for everything it can't read)
        let mut b = RustyPipe::builder().user_agent(BROWSER).no_reporter();
        if let Some(dir) = storage_dir {
            let _ = std::fs::remove_dir_all(dir.join("rustypipe_reports"));
            b = b.storage_dir(dir);
        }
        Ok(Self { rp: b.build().context("starting the YouTube Music client")?, known: Default::default(), country: Default::default() })
    }

    /// "AE", "US": as YouTube's own page has it. True if that's news.
    pub fn set_country(&self, code: &str) -> bool {
        let new = code.parse::<Country>().ok();
        let mut c = self.country.write().unwrap();
        let changed = new.is_some() && *c != new;
        if changed {
            *c = new;
        }
        changed
    }
    /// As you, when you're signed in, and from where you are.
    pub(crate) fn query(&self) -> RustyPipeQuery {
        let mut q = self.rp.query();
        if let Some(c) = *self.country.read().unwrap() {
            q = q.country(c);
        }
        if self.is_signed_in() { q.authenticated() } else { q }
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

    /// True if lamp can see the listener's own library.
    pub fn is_signed_in(&self) -> bool {
        self.rp.query().auth_enabled(ClientType::DesktopMusic)
    }

    /// Use the sign-in from lamp's player page (its cookies), so signing in there is signing in everywhere.
    /// It's kept in memory only; the page remembers it between runs.
    pub async fn share_sign_in(&self, cookies: String) -> anyhow::Result<()> {
        self.rp.user_auth_set_cookie(cookies).await.context("YouTube didn't recognise the sign-in")
    }
    pub async fn forget_sign_in(&self) {
        let _ = self.rp.user_auth_remove_cookie().await;
        let _ = self.rp.user_auth_logout().await;
    }

    /// For the test tool: sign in with a code (the TV client; it can play songs but not read a library).
    /// Show the user `url` and `code`, then call [`finish_sign_in`](Self::finish_sign_in).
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
    pub async fn has_code_sign_in(&self) -> bool {
        self.rp.user_auth_check_login().await.is_ok()
    }
}

impl YouTubeMusic {
    /// Get a song's streams. With a signed-in account, ask as that account first (the TV client carries the
    /// sign-in), because YouTube now refuses many songs to signed-out clients with "Please sign in" and
    /// rustypipe only retries signed-in for age limits and IP bans.
    async fn player(&self, id: &str) -> anyhow::Result<rustypipe::model::VideoPlayer> {
        let signed = self.rp.query().authenticated();
        let mut first_err = None;
        if signed.auth_enabled(ClientType::Tv) {
            match signed.player_from_client(id, ClientType::Tv).await {
                Ok(p) => return Ok(p),
                Err(e) => {
                    tracing::warn!("signed-in player failed for {id}: {e}");
                    first_err = Some(e);
                }
            }
        }
        match self.rp.query().player(id).await {
            Ok(p) => Ok(p),
            Err(e) => Err(match first_err {
                Some(f) => anyhow!("signed in: {f}; signed out: {e}"),
                None => e.into(),
            }),
        }
    }

    /// For the test tool: try every YouTube client, signed in and out, and report what each says.
    pub async fn diagnose(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        for c in [ClientType::Tv, ClientType::Desktop, ClientType::DesktopMusic, ClientType::Mobile, ClientType::Android, ClientType::Ios] {
            for signed in [true, false] {
                let q = if signed { self.rp.query().authenticated() } else { self.rp.query().unauthenticated() };
                if signed && !q.auth_enabled(c) {
                    continue;
                }
                let r = match q.player_from_client(id, c).await {
                    Ok(p) => {
                        let m4a = p.audio_streams.iter().filter(|a| a.format == AudioFormat::M4a).count();
                        format!("OK ({} audio streams, {m4a} m4a)", p.audio_streams.len())
                    }
                    Err(e) => format!("fail: {e}"),
                };
                out.push(format!("{:<13} {:<10} {r}", format!("{c:?}"), if signed { "signed in" } else { "signed out" }));
            }
        }
        out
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
        let player = self.player(&track.id).await?;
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
        // signed in, YouTube Music already leans it toward what you listen to
        let mine = if self.is_signed_in() { self.rp.query().authenticated().music_radio_track(&track.id).await.ok().filter(|r| r.items.len() > 3) } else { None };
        let radio = match mine {
            Some(r) => r,
            None => self.rp.query().music_radio_track(&track.id).await?,
        };
        Ok(radio.items.into_iter().map(to_track).collect())
    }
}

/// A playlist in the user's library.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlaylistSummary {
    pub id: String,
    pub name: String,
    pub artwork: Option<String>,
    pub track_count: Option<u64>,
}

/// What the Home page shows.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Home {
    pub recent: Vec<Track>,
    pub top: Vec<Track>,
    pub trending: Vec<Track>,
    pub playlists: Vec<PlaylistSummary>,
}

fn to_album(a: rustypipe::model::AlbumItem) -> Album {
    Album { artwork: best_thumb(&a.cover), artist: a.artists.first().map(|x| x.name.clone()).unwrap_or_default(), year: a.year, single: a.album_type != rustypipe::model::AlbumType::Album, name: a.name }
}

fn album_songs(tracks: Vec<TrackItem>, card: &Album) -> Vec<Track> {
    let with = |t: TrackItem| {
        let mut t = to_track(t);
        (t.artwork, t.album) = (card.artwork.clone(), Some(card.name.clone()));
        if t.artists.is_empty() {
            t.artists = vec![card.artist.clone()];
        }
        t
    };
    tracks.into_iter().map(with).collect()
}

fn best_thumb(t: &[rustypipe::model::Thumbnail]) -> Option<String> {
    t.iter().max_by_key(|c| c.width).map(|c| c.url.clone())
}

impl YouTubeMusic {
    /// Charts for everyone, plus recently played when signed in.
    pub async fn home(&self) -> anyhow::Result<Home> {
        let q = self.rp.query();
        let here = *self.country.read().unwrap();
        let charts = q.music_charts(here).await?;
        let mut home = Home {
            top: charts.top_tracks.into_iter().map(to_track).collect(),
            trending: charts.trending_tracks.into_iter().map(to_track).collect(),
            playlists: charts
                .playlists
                .into_iter()
                .filter(|p| !p.is_podcast)
                .map(|p| PlaylistSummary { artwork: best_thumb(&p.thumbnail), id: p.id, name: p.name, track_count: p.track_count })
                .collect(),
            ..Default::default()
        };
        if self.is_signed_in() {
            if let Ok(h) = q.music_history().await {
                let mut seen = std::collections::HashSet::new();
                home.recent = h.items.into_iter().map(|i| to_track(i.item)).filter(|t| seen.insert(t.id.clone())).take(20).collect();
            }
        }
        Ok(home)
    }

    /// Artists and albums for a search.
    pub async fn faces(&self, query: &str) -> anyhow::Result<(Vec<(String, Option<String>)>, Vec<Album>)> {
        let q = self.rp.query();
        let (a, b) = tokio::join!(q.music_search_artists(query), q.music_search_albums(query));
        let artists = a.map(|a| a.items.items.into_iter().map(|a| (a.name, best_thumb(&a.avatar))).collect()).unwrap_or_default();
        let albums = b.map(|b| b.items.items.into_iter().map(to_album).collect()).unwrap_or_default();
        Ok((artists, albums))
    }

    /// The wide picture over an artist's page.
    pub async fn artist_wide(&self, name: &str) -> anyhow::Result<Option<String>> {
        let q = self.rp.query();
        let found = q.music_search_artists(name).await?.items.items;
        let Some(hit) = found.iter().find(|a| a.name.to_lowercase() == name.to_lowercase()) else { return Ok(None) };
        let a = q.music_artist(&hit.id, false).await?;
        Ok(a.header_image.iter().filter(|t| t.width * 2 >= t.height * 3).max_by_key(|t| t.width).map(|t| t.url.clone()))
    }
    pub async fn artist(&self, name: &str) -> anyhow::Result<Artist> {
        let q = self.rp.query();
        let found = q.music_search_artists(name).await?.items.items;
        let hit = found.iter().find(|a| a.name.to_lowercase() == name.to_lowercase()).or(found.first()).ok_or_else(|| anyhow!("{name} isn't on YouTube Music"))?;
        let a = q.music_artist(&hit.id, true).await?;
        // the page itself lists five songs; their playlist has the rest
        let mut tracks: Vec<Track> = Vec::new();
        if let Some(p) = &a.tracks_playlist_id {
            tracks = self.playlist_tracks(p, 30).await.unwrap_or_default();
        }
        if tracks.is_empty() {
            tracks = a.tracks.into_iter().map(to_track).collect();
        }
        Ok(Artist { artwork: best_thumb(&hit.avatar).or_else(|| best_thumb(&a.header_image)), name: a.name, tracks, albums: a.albums.into_iter().map(to_album).collect() })
    }

    pub async fn album(&self, name: &str, artist: &str) -> anyhow::Result<(Album, Vec<Track>)> {
        let q = self.rp.query();
        let known = self.known.lock().unwrap().get(&feed::key(name, artist)).cloned();
        if let Some(id) = known {
            if let Ok(a) = q.music_album(&id).await {
                let card = Album { name: a.name.clone(), artist: a.artists.first().map(|x| x.name.clone()).unwrap_or_else(|| artist.into()), artwork: best_thumb(&a.cover), year: a.year, single: a.album_type != rustypipe::model::AlbumType::Album };
                return Ok((card.clone(), album_songs(a.tracks, &card)));
            }
        }
        let found = q.music_search_albums(format!("{name} {artist}")).await?.items.items;
        let (n, by) = (name.to_lowercase(), artist.to_lowercase());
        let of = |a: &&rustypipe::model::AlbumItem| by.is_empty() || a.artists.iter().any(|x| x.name.to_lowercase().contains(&by) || by.contains(&x.name.to_lowercase()));
        let hit = found.iter().filter(of).find(|a| a.name.to_lowercase() == n).or_else(|| found.iter().filter(of).find(|a| a.name.to_lowercase().starts_with(&n) || n.starts_with(&a.name.to_lowercase()))).ok_or_else(|| anyhow!("that album isn't on YouTube Music"))?;
        let a = q.music_album(&hit.id).await?;
        let mut card = to_album(hit.clone());
        card.artwork = best_thumb(&a.cover).or(card.artwork);
        let tracks = album_songs(a.tracks, &card);
        Ok((card, tracks))
    }

    /// Music videos for a song.
    pub async fn videos(&self, query: &str) -> anyhow::Result<Vec<Track>> {
        Ok(self.rp.query().music_search_videos(query).await?.items.items.into_iter().map(to_track).collect())
    }

    /// Liked songs (needs sign-in). Up to `limit`.
    pub async fn liked(&self, limit: usize) -> anyhow::Result<Vec<Track>> {
        self.liked_songs(limit).await
    }

    /// Playlists saved in the library (needs sign-in).
    pub async fn playlists(&self) -> anyhow::Result<Vec<PlaylistSummary>> {
        let q = self.rp.query();
        let mut p = q.music_saved_playlists().await?;
        p.extend_limit(&q, 200).await?;
        Ok(p
            .items
            .into_iter()
            .map(|p| PlaylistSummary { artwork: best_thumb(&p.thumbnail), id: p.id, name: p.name, track_count: p.track_count })
            .collect())
    }

    pub async fn playlist_tracks(&self, id: &str, limit: usize) -> anyhow::Result<Vec<Track>> {
        // private playlists only open for their owner
        let q = if self.is_signed_in() { self.rp.query().authenticated() } else { self.rp.query() };
        // rustypipe can't read this one any more, and tries three times first
        if id == "LM" {
            return self.liked_songs(limit).await;
        }
        let mut pl = match q.music_playlist(id).await {
            Ok(pl) if !pl.tracks.items.is_empty() => pl,
            other => {
                // endless mixes are asked for another way, and shows have a page of their own
                if id.starts_with("RD") {
                    if let Ok(r) = q.music_radio(id).await.map(|r| r.items.into_iter().map(to_track).collect::<Vec<_>>()) {
                        if !r.is_empty() {
                            return Ok(r);
                        }
                    }
                }
                for page in [format!("VL{id}"), format!("MPSP{id}")] {
                    if let Ok(t) = self.songs_on(&page, limit).await {
                        return Ok(t);
                    }
                }
                other?
            }
        };
        pl.tracks.extend_limit(&q, limit).await?;
        Ok(pl.tracks.items.into_iter().take(limit).map(to_track).collect())
    }

    /// One song or video by its id.
    pub async fn track(&self, id: &str) -> anyhow::Result<Track> {
        Ok(to_track(self.rp.query().music_details(id).await?.track))
    }
    /// What a playlist is called, and its picture.
    pub async fn playlist_name(&self, id: &str) -> anyhow::Result<(String, Option<String>)> {
        let q = if self.is_signed_in() { self.rp.query().authenticated() } else { self.rp.query() };
        let p = q.music_playlist(id).await?;
        Ok((p.name, best_thumb(&p.thumbnail)))
    }

    /// YouTube Music's own lyrics (plain text, no timing).
    pub async fn plain_lyrics(&self, track: &Track) -> anyhow::Result<Option<String>> {
        let q = self.rp.query();
        let d = q.music_details(&track.id).await?;
        let Some(lid) = d.lyrics_id else { return Ok(None) };
        Ok(Some(q.music_lyrics(&lid).await?.body))
    }
}
