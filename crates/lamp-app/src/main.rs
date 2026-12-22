//! midnite lamp: the GPUI app.
//!
//! Phase 1: search YouTube Music, play with an endless mix, and control it from a real now-playing bar.
//! Search and the song list come from Rust (rustypipe); the sound comes from a hidden YouTube Music page
//! inside this window (lamp-webplay), because YouTube only hands its streams to its own player.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod discord;
mod island;
mod lyrics;
mod media;
mod records;
mod settings;
mod textfield;
mod tick;
mod update;
/// The same critically damped spring the shelf moves with.
mod scene_spring {
    pub use lamp_shelf::Spring;
}
mod theme;

use gpui::{
    canvas, div, img, prelude::*, px, relative, rgb, rgba, size, App, Bounds, Context, FocusHandle, Hsla,
    KeyDownEvent, MouseButton, MouseDownEvent, Pixels, ScrollHandle, SharedString, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowControlArea, WindowDecorations, WindowHandle, WindowOptions,
};
use lamp_ytm::{Home, PlaylistSummary};
use textfield::{Outcome, TextField};
use gpui_platform::application;
use lamp_core::{Queue, Service, Source, Track};
use lamp_ytm::YouTubeMusic;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

/// rustypipe and the network run on tokio; GPUI has its own executor, so tokio lives on its own threads.
fn rt() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap())
}

const TITLE_H: f32 = 38.;
const SIDEBAR_W: f32 = 220.;
const BAR_H: f32 = 84.;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Page {
    Home,
    Search,
    Library,
    Records,
    Playlist,
    UpNext,
    Lyrics,
    Video,
    Account,
}

enum Msg {
    Web(lamp_webplay::Event),
    Sp(lamp_spotify::Event),
    Am(lamp_webplay::AppleEvent),
    Key(media::Key),
    Shelf(lamp_shelf::Event),
    Tick,
}

pub(crate) enum ArtSlot {
    Loading,
    Ready(Arc<gpui::Image>, u32),
    Failed,
}

pub(crate) struct Lamp {
    ytm: Arc<YouTubeMusic>,
    msg_tx: async_channel::Sender<Msg>,
    /// Where Search and Library look.
    source: Service,
    spotify: Option<Arc<lamp_spotify::Spotify>>,
    sp_signed_in: bool,
    sp_playback: bool,
    sp_connecting: bool,
    sp_error: Option<String>,
    sp_field: TextField,
    sp_focus: FocusHandle,
    /// Spotify reports the clock only when it changes state; lamp counts from here.
    sp_anchor: Option<(std::time::Instant, f64)>,
    apple: Option<lamp_webplay::ApplePlayer>,
    _apple_ctx: Option<lamp_webplay::WebContextHolder>,
    /// set when a token was saved; the page is made on the next render (it needs the window)
    apple_pending: bool,
    am_ready: bool,
    am_signed_in: bool,
    am_error: Option<String>,
    am_field: TextField,
    am_focus: FocusHandle,
    shelf: Option<records::ShelfThread>,
    recs: Vec<records::Rec>,
    /// what the shelf was last filled from, to know when to refill it
    recs_key: (usize, usize, bool, bool, Service),
    recs_art_sent: std::collections::HashSet<usize>,
    shelf_img: Option<Arc<gpui::RenderImage>>,
    shelf_size: (u32, u32),
    shelf_asked: (u32, u32),
    shelf_hover: Option<usize>,
    shelf_open: Option<usize>,
    shelf_deck: Option<usize>,
    shelf_told: (bool, Option<usize>),
    shelf_bounds: Rc<Cell<Bounds<Pixels>>>,
    shelf_on: bool,
    /// a second hidden player, for snippets, so the song you're playing keeps its place
    preview: Option<lamp_webplay::YtmWebPlayer>,
    _preview_ctx: Option<lamp_webplay::WebContextHolder>,
    preview_tried: bool,
    preview_rec: Option<usize>,
    /// snippet volume 0..1 and the level last sent
    preview_level: (f64, f64),
    duck_sent: f64,
    preview_at: std::time::Instant,
    update: Option<update::Update>,
    updating: Option<String>,
    settings: settings::Settings,
    discord: std::sync::mpsc::Sender<discord::Cmd>,
    discord_field: TextField,
    discord_focus: FocusHandle,
    island: Option<WindowHandle<island::Island>>,

    home: Option<Home>,
    home_error: Option<String>,
    signed_in: bool,
    signin_code: Option<(String, String)>,
    liked: Vec<Track>,
    playlists: Vec<PlaylistSummary>,
    library_loading: bool,
    library_error: Option<String>,
    open_playlist: Option<(PlaylistSummary, Vec<Track>)>,
    lyrics: Option<(String, lyrics::Lyrics)>,
    lyrics_scroll: ScrollHandle,
    last_lyric: Option<usize>,
    web_signin_open: bool,
    /// "none" / "song" / "video" from the page's Song/Video switch
    av: String,
    /// After flipping Song/Video the page plays a different video id for the same song.
    av_switched: bool,
    video_shown: bool,
    player: Option<lamp_webplay::YtmWebPlayer>,
    _web_ctx: Option<lamp_webplay::WebContextHolder>,
    player_error: Option<String>,
    media: Option<media::MediaKeys>,

    pub(crate) page: Page,
    query: TextField,
    search_focus: FocusHandle,
    results: Vec<Track>,
    searching: bool,
    search_error: Option<String>,

    pub(crate) queue: Queue,
    /// True while a mix request is out, so we don't ask twice.
    fetching_mix: bool,
    pub(crate) pos: f64,
    pub(crate) dur: f64,
    pub(crate) playing: bool,
    loading: bool,
    volume: f64,

    pub(crate) art: HashMap<String, ArtSlot>,
    pub(crate) accent: u32,
    seek_bounds: Rc<Cell<Bounds<Pixels>>>,
    vol_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl Lamp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let storage = YouTubeMusic::default_storage_dir();
        let ytm = Arc::new(YouTubeMusic::new(Some(&storage)).expect("starting YouTube Music"));

        let (tx, rx) = async_channel::unbounded::<Msg>();
        let web_tx = tx.clone();
        let (player, web_ctx, player_error) = match lamp_webplay::YtmWebPlayer::new_child(
            window,
            lamp_webplay::Options { data_dir: storage.with_file_name("webview") },
            move |ev| {
                let _ = web_tx.try_send(Msg::Web(ev));
            },
        ) {
            Ok((p, c)) => (Some(p), Some(lamp_webplay::WebContextHolder(c)), None),
            Err(e) => (None, None, Some(format!("couldn't start the audio page: {e}"))),
        };
        let key_tx = tx.clone();
        let media = media::MediaKeys::new(window, move |k| {
            let _ = key_tx.try_send(Msg::Key(k));
        });

        // page and media-key messages back into the app
        cx.spawn(async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                if this.update(cx, |this, cx| this.on_msg(msg, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        let search_focus = cx.focus_handle();
        let settings = settings::Settings::load();
        let discord = discord::start();
        if settings.discord_on {
            let _ = discord.send(discord::Cmd::App(settings.discord_app_id.clone()));
        }
        // a clock for Spotify's position between its reports
        let tick_tx = tx.clone();
        let ex = cx.background_executor().clone();
        cx.background_executor()
            .spawn(async move {
                loop {
                    ex.timer(std::time::Duration::from_millis(500)).await;
                    if tick_tx.send(Msg::Tick).await.is_err() {
                        break;
                    }
                }
            })
            .detach();
        let source = if settings.source == "spotify" && !settings.spotify_client_id.is_empty() {
            Service::Spotify
        } else if settings.source == "apple" && !settings.apple_token.is_empty() {
            Service::AppleMusic
        } else {
            Service::YouTubeMusic
        };
        let spotify = (!settings.spotify_client_id.is_empty())
            .then(|| Arc::new(lamp_spotify::Spotify::new(&settings.spotify_client_id, &lamp_spotify::Spotify::default_dir())));
        let mut me = Self {
            ytm,
            msg_tx: tx.clone(),
            source,
            spotify,
            sp_signed_in: false,
            sp_playback: false,
            sp_connecting: false,
            sp_error: None,
            sp_field: TextField { text: settings.spotify_client_id.clone() },
            sp_focus: cx.focus_handle(),
            sp_anchor: None,
            apple: None,
            _apple_ctx: None,
            apple_pending: !settings.apple_token.is_empty(),
            am_ready: false,
            am_signed_in: false,
            am_error: None,
            am_field: TextField { text: settings.apple_token.clone() },
            am_focus: cx.focus_handle(),
            shelf: None,
            recs: Vec::new(),
            recs_key: (usize::MAX, 0, false, false, Service::YouTubeMusic),
            recs_art_sent: Default::default(),
            shelf_img: None,
            shelf_size: (1, 1),
            shelf_asked: (0, 0),
            shelf_hover: None,
            shelf_open: None,
            shelf_deck: None,
            shelf_told: (false, None),
            shelf_bounds: Rc::default(),
            shelf_on: false,
            preview: None,
            _preview_ctx: None,
            preview_tried: false,
            preview_rec: None,
            preview_level: (0., 0.),
            duck_sent: 1.,
            preview_at: std::time::Instant::now(),
            update: None,
            updating: None,
            discord_field: TextField { text: settings.discord_app_id.clone() },
            discord_focus: cx.focus_handle(),
            settings,
            discord,
            island: None,
            home: None,
            home_error: None,
            signed_in: false,
            signin_code: None,
            liked: Vec::new(),
            playlists: Vec::new(),
            library_loading: false,
            library_error: None,
            open_playlist: None,
            lyrics: None,
            lyrics_scroll: ScrollHandle::new(),
            last_lyric: None,
            web_signin_open: false,
            av: "none".into(),
            av_switched: false,
            video_shown: false,
            player,
            _web_ctx: web_ctx,
            player_error,
            media,
            page: Page::Home,
            query: TextField::default(),
            search_focus,
            results: Vec::new(),
            searching: false,
            search_error: None,
            queue: Queue::default(),
            fetching_mix: false,
            pos: 0.,
            dur: 0.,
            playing: false,
            loading: false,
            volume: 1.0,
            art: HashMap::new(),
            accent: theme::ACCENT,
            seek_bounds: Rc::default(),
            vol_bounds: Rc::default(),
        };
        me.volume = me.settings.volume;
        me.load_home(cx);
        me.check_sign_in(cx);
        me.check_spotify(cx);
        update::cleanup();
        let job = rt().spawn_blocking(update::check);
        cx.spawn(async move |this, cx| {
            if let Ok(Some(u)) = job.await {
                let _ = this.update(cx, |this, cx| {
                    this.update = Some(u);
                    cx.notify();
                });
            }
        })
        .detach();
        if me.settings.island_on {
            me.toggle_island(cx);
            me.settings.island_on = true;
        }
        let _ = window;
        me
    }

    // ---------- home, library, sign-in ----------

    fn load_home(&mut self, cx: &mut Context<Self>) {
        let ytm = self.ytm.clone();
        let job = rt().spawn(async move { ytm.home().await });
        cx.spawn(async move |this, cx| {
            let res = job.await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(Ok(h)) => {
                        for t in h.recent.iter().chain(&h.top).chain(&h.trending) {
                            if let Some(u) = t.artwork.clone() {
                                this.want_art(u, cx);
                            }
                        }
                        for p in &h.playlists {
                            if let Some(u) = p.artwork.clone() {
                                this.want_art(u, cx);
                            }
                        }
                        this.home = Some(h);
                        this.home_error = None;
                    }
                    Ok(Err(e)) => this.home_error = Some(e.to_string()),
                    Err(e) => this.home_error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn check_sign_in(&mut self, cx: &mut Context<Self>) {
        let ytm = self.ytm.clone();
        let job = rt().spawn(async move { ytm.is_signed_in().await });
        cx.spawn(async move |this, cx| {
            let ok = job.await.unwrap_or(false);
            let _ = this.update(cx, |this, cx| {
                this.signed_in = ok;
                if ok {
                    this.load_library(cx);
                    this.load_home(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The library sign-in: Google shows a code page; the user types the code there (lamp never sees a password).
    fn start_sign_in(&mut self, cx: &mut Context<Self>) {
        let ytm = self.ytm.clone();
        let job = rt().spawn(async move {
            let code = ytm.begin_sign_in().await?;
            Ok::<_, anyhow::Error>(code)
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(code)) = job.await else {
                let _ = this.update(cx, |this, cx| {
                    this.library_error = Some("couldn't get a sign-in code from Google".into());
                    cx.notify();
                });
                return;
            };
            let shown = (code.url.clone(), code.code.clone());
            let ytm = this.update(cx, |this, cx| {
                this.signin_code = Some(shown);
                cx.notify();
                this.ytm.clone()
            });
            let Ok(ytm) = ytm else { return };
            let wait = rt().spawn(async move { ytm.finish_sign_in(&code).await });
            let done = wait.await;
            let _ = this.update(cx, |this, cx| {
                this.signin_code = None;
                match done {
                    Ok(Ok(())) => {
                        this.signed_in = true;
                        this.load_library(cx);
                        this.load_home(cx);
                    }
                    _ => this.library_error = Some("sign-in didn't finish (the code may have expired)".into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn load_library(&mut self, cx: &mut Context<Self>) {
        self.library_loading = true;
        if self.source == Service::AppleMusic {
            let Some(a) = &self.apple else { return };
            let (fl, fp) = (a.liked(), a.playlists());
            cx.spawn(async move |this, cx| {
                let (liked, lists) = (fl.await, fp.await);
                let _ = this.update(cx, |this, cx| {
                    this.library_loading = false;
                    match liked {
                        Ok(l) => this.liked = l.into_iter().map(Self::am_to_track).collect(),
                        Err(e) => this.library_error = Some(format!("songs: {e}")),
                    }
                    match lists {
                        Ok(p) => this.playlists = p.into_iter().map(|p| PlaylistSummary { id: p.id, name: p.name, artwork: p.artwork, track_count: None }).collect(),
                        Err(e) => this.library_error = Some(format!("playlists: {e}")),
                    }
                    let urls: Vec<String> = this.playlists.iter().filter_map(|p| p.artwork.clone()).chain(this.liked.iter().take(60).filter_map(|t| t.artwork.clone())).collect();
                    for u in urls {
                        this.want_art(u, cx);
                    }
                    cx.notify();
                });
            })
            .detach();
            return;
        }
        let ytm = self.ytm.clone();
        let sp = (self.source == Service::Spotify).then(|| self.spotify.clone()).flatten();
        let job = rt().spawn(async move {
            if let Some(sp) = sp {
                let liked = sp.liked(500).await;
                let lists = sp.playlists().await.map(|v| {
                    v.into_iter()
                        .map(|p| PlaylistSummary { id: p.id, name: p.name, artwork: p.artwork, track_count: p.track_count })
                        .collect::<Vec<_>>()
                });
                return (liked, lists);
            }
            let liked = ytm.liked(500).await;
            let lists = ytm.playlists().await;
            (liked, lists)
        });
        cx.spawn(async move |this, cx| {
            let res = job.await;
            let _ = this.update(cx, |this, cx| {
                this.library_loading = false;
                match res {
                    Ok((liked, lists)) => {
                        match liked {
                            Ok(l) => this.liked = l,
                            Err(e) => this.library_error = Some(format!("liked songs: {e}")),
                        }
                        match lists {
                            Ok(p) => {
                                for pl in &p {
                                    if let Some(u) = pl.artwork.clone() {
                                        this.want_art(u, cx);
                                    }
                                }
                                this.playlists = p;
                            }
                            Err(e) => this.library_error = Some(format!("playlists: {e}")),
                        }
                        for t in this.liked.clone().iter().take(60) {
                            if let Some(u) = t.artwork.clone() {
                                this.want_art(u, cx);
                            }
                        }
                    }
                    Err(e) => this.library_error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn open_playlist(&mut self, p: PlaylistSummary, from: Service, cx: &mut Context<Self>) {
        self.open_playlist = Some((p.clone(), Vec::new()));
        self.page = Page::Playlist;
        if from == Service::AppleMusic {
            let Some(a) = &self.apple else { return };
            let fut = a.playlist_tracks(&p.id);
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    if let (Ok(list), Some((open, tracks))) = (res, this.open_playlist.as_mut()) {
                        if open.id == p.id {
                            *tracks = list.into_iter().map(Self::am_to_track).collect();
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
            cx.notify();
            return;
        }
        let ytm = self.ytm.clone();
        let sp = (from == Service::Spotify).then(|| self.spotify.clone()).flatten();
        let id = p.id.clone();
        let job = rt().spawn(async move {
            match sp {
                Some(sp) => sp.playlist_tracks(&id, 500).await,
                None => ytm.playlist_tracks(&id, 500).await,
            }
        });
        cx.spawn(async move |this, cx| {
            let res = job.await;
            let _ = this.update(cx, |this, cx| {
                if let (Ok(Ok(tracks)), Some((open, list))) = (res, this.open_playlist.as_mut()) {
                    if open.id == p.id {
                        *list = tracks;
                    }
                }
                let urls: Vec<String> = this.open_playlist.as_ref().map(|(_, l)| l.iter().take(80).filter_map(|t| t.artwork.clone()).collect()).unwrap_or_default();
                for u in urls {
                    this.want_art(u, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Play a list from one of its songs; when it runs out, the endless mix takes over.
    fn play_list(&mut self, tracks: Vec<Track>, i: usize, cx: &mut Context<Self>) {
        if tracks.is_empty() {
            return;
        }
        self.queue = Queue::new(tracks);
        self.queue.jump(i);
        self.start_current(cx);
    }

    // ---------- Spotify ----------

    fn check_spotify(&mut self, cx: &mut Context<Self>) {
        let Some(sp) = self.spotify.clone() else { return };
        let job = rt().spawn(async move { sp.library_signed_in().await });
        cx.spawn(async move |this, cx| {
            let ok = job.await.unwrap_or(false);
            let _ = this.update(cx, |this, cx| {
                this.sp_signed_in = ok;
                if ok && this.source == Service::Spotify {
                    this.load_library(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn set_spotify_id(&mut self, cx: &mut Context<Self>) {
        let id = self.sp_field.text.trim().to_string();
        self.settings.spotify_client_id = id.clone();
        self.settings.save();
        self.spotify = (!id.is_empty()).then(|| Arc::new(lamp_spotify::Spotify::new(&id, &lamp_spotify::Spotify::default_dir())));
        self.sp_signed_in = false;
        self.sp_playback = false;
        self.check_spotify(cx);
        cx.notify();
    }

    fn sign_in_spotify(&mut self, cx: &mut Context<Self>) {
        let Some(sp) = self.spotify.clone() else {
            self.sp_error = Some("Paste your Spotify Client ID first.".into());
            cx.notify();
            return;
        };
        self.sp_error = None;
        self.sp_connecting = true;
        let job = rt().spawn(async move { sp.sign_in_library().await });
        cx.spawn(async move |this, cx| {
            let res = job.await;
            let _ = this.update(cx, |this, cx| {
                this.sp_connecting = false;
                match res {
                    Ok(Ok(())) => {
                        this.sp_signed_in = true;
                        if this.source == Service::Spotify {
                            this.load_library(cx);
                        }
                    }
                    Ok(Err(e)) => this.sp_error = Some(e.to_string()),
                    Err(e) => this.sp_error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Playback has its own one-time approval; after it, songs play through librespot.
    fn connect_spotify_playback(&mut self, then_play: bool, cx: &mut Context<Self>) {
        let Some(sp) = self.spotify.clone() else { return };
        if self.sp_connecting {
            return;
        }
        self.sp_connecting = true;
        self.sp_error = None;
        let tx = self.msg_tx.clone();
        let job = rt().spawn(async move {
            sp.connect_playback(move |e| {
                let _ = tx.try_send(Msg::Sp(e));
            })
            .await
        });
        cx.spawn(async move |this, cx| {
            let res = job.await;
            let _ = this.update(cx, |this, cx| {
                this.sp_connecting = false;
                match res {
                    Ok(Ok(())) => {
                        this.sp_playback = true;
                        if let Some(sp) = this.spotify.clone() {
                            let v = this.volume;
                            rt().spawn(async move { sp.set_volume(v).await });
                        }
                        if then_play {
                            this.start_current(cx);
                        }
                    }
                    Ok(Err(e)) => {
                        this.sp_error = Some(e.to_string());
                        this.loading = false;
                    }
                    Err(e) => this.sp_error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn set_source(&mut self, s: Service, cx: &mut Context<Self>) {
        if self.source == s {
            return;
        }
        self.source = s;
        self.settings.source = match s {
            Service::Spotify => "spotify".into(),
            Service::AppleMusic => "apple".into(),
            Service::YouTubeMusic => "youtube".into(),
        };
        self.settings.save();
        self.results.clear();
        self.liked.clear();
        self.playlists.clear();
        self.library_error = None;
        let signed = match s {
            Service::Spotify => self.sp_signed_in,
            Service::AppleMusic => self.am_signed_in,
            Service::YouTubeMusic => self.signed_in,
        };
        if signed {
            self.load_library(cx);
        }
        cx.notify();
    }

    fn on_sp_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let clip = cx.read_from_clipboard().and_then(|c| c.text());
        match self.sp_field.key(e, || clip, false) {
            Outcome::Submit => self.set_spotify_id(cx),
            Outcome::Changed => cx.notify(),
            Outcome::Ignored => {}
        }
    }

    fn current_is_spotify(&self) -> bool {
        self.queue.current().is_some_and(|t| t.service == Service::Spotify)
    }

    fn current_is_apple(&self) -> bool {
        self.queue.current().is_some_and(|t| t.service == Service::AppleMusic)
    }

    // ---------- Apple Music ----------

    fn make_apple(&mut self, window: &mut Window) {
        self.apple_pending = false;
        self.apple = None;
        self._apple_ctx = None;
        self.am_ready = false;
        let token = self.settings.apple_token.clone();
        if token.is_empty() {
            return;
        }
        let tx = self.msg_tx.clone();
        let dir = YouTubeMusic::default_storage_dir().with_file_name("apple-webview");
        match lamp_webplay::ApplePlayer::new_child(window, &token, dir, move |e| {
            let _ = tx.try_send(Msg::Am(e));
        }) {
            Ok((p, c)) => {
                self.apple = Some(p);
                self._apple_ctx = Some(lamp_webplay::WebContextHolder(c));
            }
            Err(e) => self.am_error = Some(format!("couldn't start the Apple Music page: {e}")),
        }
    }

    fn am_to_track(t: lamp_webplay::AmTrack) -> Track {
        Track { id: t.id, service: Service::AppleMusic, title: t.title, artists: t.artists, album: t.album, duration_ms: t.duration_ms, artwork: t.artwork }
    }

    fn on_am_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let clip = cx.read_from_clipboard().and_then(|c| c.text());
        match self.am_field.key(e, || clip, false) {
            Outcome::Submit => self.save_apple_token(cx),
            Outcome::Changed => cx.notify(),
            Outcome::Ignored => {}
        }
    }

    fn save_apple_token(&mut self, cx: &mut Context<Self>) {
        self.settings.apple_token = self.am_field.text.trim().to_string();
        self.settings.save();
        self.am_error = None;
        self.apple_pending = true;
        cx.notify();
    }

    fn sign_in_apple(&mut self, cx: &mut Context<Self>) {
        let Some(a) = &self.apple else {
            self.am_error = Some("Save your Apple Developer token first.".into());
            cx.notify();
            return;
        };
        let fut = a.authorize();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(ok) => {
                        this.am_signed_in = ok;
                        if ok && this.source == Service::AppleMusic {
                            this.load_library(cx);
                        }
                    }
                    Err(e) => this.am_error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ---------- island, discord, lyrics ----------

    pub(crate) fn toggle_island(&mut self, cx: &mut Context<Self>) {
        if let Some(h) = self.island.take() {
            let _ = h.update(cx, |_, window, _| window.remove_window());
            self.settings.island_on = false;
            self.settings.save();
            cx.notify();
            return;
        }
        let lamp = cx.entity();
        let body = self.settings.pocket_body.clone();
        let task = island::open(lamp, &body, cx);
        cx.spawn(async move |this, cx| {
            if let Ok(h) = task.await {
                let _ = this.update(cx, |this, cx| {
                    this.island = Some(h);
                    this.settings.island_on = true;
                    this.settings.save();
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn tell_discord(&mut self) {
        if !self.settings.discord_on {
            return;
        }
        let cmd = match self.queue.current() {
            Some(t) if self.playing || self.loading => discord::Cmd::Set(discord::NowPlaying {
                title: t.title.clone(),
                artist: t.artist_line(),
                album: t.album.clone(),
                art: t.artwork.clone(),
                pos: self.pos,
                dur: self.dur,
            }),
            _ => discord::Cmd::Clear,
        };
        let _ = self.discord.send(cmd);
    }

    fn load_lyrics(&mut self, t: &Track, cx: &mut Context<Self>) {
        if self.lyrics.as_ref().is_some_and(|(id, _)| *id == t.id) {
            return;
        }
        self.lyrics = None;
        self.last_lyric = None;
        let (title, artist, album, secs) = (t.title.clone(), t.artists.first().cloned().unwrap_or_default(), t.album.clone(), t.duration_ms.map(|m| m as f64 / 1000.));
        let ytm = self.ytm.clone();
        let tr = t.clone();
        let job = rt().spawn(async move {
            let synced = tokio::task::spawn_blocking(move || lyrics::lrclib(&title, &artist, album.as_deref(), secs)).await.ok().flatten();
            if let Some(l @ lyrics::Lyrics::Synced(_)) = synced {
                return l;
            }
            match ytm.plain_lyrics(&tr).await {
                Ok(Some(p)) => lyrics::Lyrics::Plain(p),
                _ => synced.unwrap_or(lyrics::Lyrics::None),
            }
        });
        let id = t.id.clone();
        cx.spawn(async move |this, cx| {
            if let Ok(l) = job.await {
                let _ = this.update(cx, |this, cx| {
                    if this.queue.current().is_some_and(|c| c.id == id) {
                        this.lyrics = Some((id, l));
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    // ---------- actions ----------

    fn search(&mut self, cx: &mut Context<Self>) {
        let q = self.query.text.trim().to_string();
        if q.is_empty() {
            return;
        }
        self.searching = true;
        self.search_error = None;
        self.page = Page::Search;
        if self.source == Service::AppleMusic {
            let Some(a) = &self.apple else { return };
            let fut = a.search(&q);
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.searching = false;
                    match res {
                        Ok(list) => {
                            this.results = list.into_iter().map(Self::am_to_track).collect();
                            for u in this.results.iter().filter_map(|t| t.artwork.clone()).collect::<Vec<_>>() {
                                this.want_art(u, cx);
                            }
                        }
                        Err(e) => this.search_error = Some(e),
                    }
                    cx.notify();
                });
            })
            .detach();
            cx.notify();
            return;
        }
        let src: Arc<dyn Source> = match (&self.source, &self.spotify) {
            (Service::Spotify, Some(sp)) => sp.clone(),
            _ => self.ytm.clone(),
        };
        let job = rt().spawn(async move { src.search_tracks(&q).await });
        cx.spawn(async move |this, cx| {
            let res = job.await;
            let _ = this.update(cx, |this, cx| {
                this.searching = false;
                match res {
                    Ok(Ok(tracks)) => {
                        for t in &tracks {
                            if let Some(u) = t.artwork.clone() {
                                this.want_art(u, cx);
                            }
                        }
                        this.results = tracks;
                    }
                    Ok(Err(e)) => this.search_error = Some(e.to_string()),
                    Err(e) => this.search_error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Play a search result, then keep going with YouTube Music's endless mix from it.
    fn play_result(&mut self, i: usize, cx: &mut Context<Self>) {
        // a search result starts its own endless mix (not the rest of the results)
        let Some(t) = self.results.get(i).cloned() else { return };
        self.queue = Queue::new(vec![t]);
        self.start_current(cx);
        self.fetch_mix(cx);
    }

    fn fetch_mix(&mut self, cx: &mut Context<Self>) {
        let Some(seed) = self.queue.tracks().last().cloned() else { return };
        if self.fetching_mix {
            return;
        }
        self.fetching_mix = true;
        if seed.service == Service::AppleMusic {
            let Some(a) = &self.apple else {
                self.fetching_mix = false;
                return;
            };
            let fut = a.mix(&seed.id, seed.artists.first().map(|s| s.as_str()).unwrap_or(""));
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.fetching_mix = false;
                    if let Ok(list) = res {
                        let have: std::collections::HashSet<String> = this.queue.tracks().iter().map(|t| t.id.clone()).collect();
                        let fresh: Vec<Track> = list.into_iter().map(Self::am_to_track).filter(|t| !have.contains(&t.id)).collect();
                        for u in fresh.iter().filter_map(|t| t.artwork.clone()).collect::<Vec<_>>() {
                            this.want_art(u, cx);
                        }
                        this.queue.extend(fresh);
                        cx.notify();
                    }
                });
            })
            .detach();
            return;
        }
        let src: Arc<dyn Source> = match (&seed.service, &self.spotify) {
            (Service::Spotify, Some(sp)) => sp.clone(),
            _ => self.ytm.clone(),
        };
        let job = rt().spawn(async move { src.mix(&seed).await });
        cx.spawn(async move |this, cx| {
            let res = job.await;
            let _ = this.update(cx, |this, cx| {
                this.fetching_mix = false;
                if let Ok(Ok(mix)) = res {
                    let have: std::collections::HashSet<String> = this.queue.tracks().iter().map(|t| t.id.clone()).collect();
                    let fresh: Vec<Track> = mix.into_iter().filter(|t| !have.contains(&t.id)).collect();
                    for t in &fresh {
                        if let Some(u) = t.artwork.clone() {
                            this.want_art(u, cx);
                        }
                    }
                    this.queue.extend(fresh);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn start_current(&mut self, cx: &mut Context<Self>) {
        let Some(t) = self.queue.current().cloned() else {
            self.playing = false;
            cx.notify();
            return;
        };
        self.loading = true;
        self.av_switched = false;
        self.pos = 0.;
        self.dur = t.duration_ms.map(|ms| ms as f64 / 1000.).unwrap_or(0.);
        self.sp_anchor = None;
        if t.service != Service::AppleMusic {
            if let Some(a) = &self.apple {
                let _ = a.pause();
            }
        }
        if t.service == Service::AppleMusic {
            if let Some(p) = &self.player {
                let _ = p.pause();
            }
            if let (Some(sp), true) = (self.spotify.clone(), self.sp_playback) {
                rt().spawn(async move { sp.pause().await });
            }
            match &self.apple {
                Some(a) => {
                    let _ = a.set_volume(self.volume);
                    if let Err(e) = a.play(&t.id) {
                        self.player_error = Some(e.to_string());
                    }
                }
                None => self.player_error = Some("Apple Music isn't set up (Accounts & settings)".into()),
            }
        } else if t.service == Service::Spotify {
            if let Some(p) = &self.player {
                let _ = p.pause();
            }
            match self.spotify.clone() {
                Some(sp) if self.sp_playback => {
                    let id = t.id.clone();
                    rt().spawn(async move {
                        let _ = sp.load(&id).await;
                    });
                }
                Some(_) => {
                    // first Spotify song: connect playback (one-time approval), then play
                    self.connect_spotify_playback(true, cx);
                    cx.notify();
                    return;
                }
                None => self.player_error = Some("Spotify isn't set up (Accounts & settings)".into()),
            }
        } else {
            if let Some(sp) = self.spotify.clone() {
                if self.sp_playback {
                    rt().spawn(async move { sp.pause().await });
                }
            }
            if let Some(p) = &self.player {
                if let Err(e) = p.load(&t.id) {
                    self.player_error = Some(e.to_string());
                }
            }
        }
        if let Some(u) = t.artwork.clone() {
            self.want_art(u, cx);
        }
        self.refresh_accent();
        if let Some(m) = &mut self.media {
            m.now_playing(&t.title, &t.artist_line(), t.album.as_deref(), t.artwork.as_deref(), Some(self.dur));
        }
        self.load_lyrics(&t, cx);
        self.tell_discord();
        // keep the mix topped up
        let left = self.queue.len() - self.queue.current_index().unwrap_or(0);
        if left < 4 {
            self.fetch_mix(cx);
        }
        cx.notify();
    }

    pub(crate) fn next(&mut self, ended: bool, cx: &mut Context<Self>) {
        if self.queue.advance(ended).is_some() {
            self.start_current(cx);
        } else {
            self.playing = false;
            cx.notify();
        }
    }

    pub(crate) fn previous(&mut self, cx: &mut Context<Self>) {
        if self.pos > 3.0 {
            self.seek(0.0);
        } else if self.queue.back().is_some() {
            self.start_current(cx);
        }
    }

    pub(crate) fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.current_is_apple() {
            let Some(a) = &self.apple else { return };
            let _ = if self.playing { a.pause() } else { a.resume() };
            self.playing = !self.playing;
        } else if self.current_is_spotify() {
            let Some(sp) = self.spotify.clone() else { return };
            let play = !self.playing;
            rt().spawn(async move { if play { sp.play().await } else { sp.pause().await } });
            self.playing = play;
            self.sp_anchor = play.then(|| (std::time::Instant::now(), self.pos));
        } else {
            let Some(p) = &self.player else { return };
            if self.playing {
                let _ = p.pause();
                self.playing = false;
            } else {
                let _ = p.play();
                self.playing = true;
            }
        }
        if let Some(m) = &mut self.media {
            m.state(self.playing, self.pos);
        }
        self.tell_discord();
        cx.notify();
    }

    fn seek(&mut self, secs: f64) {
        if self.current_is_apple() {
            if let Some(a) = &self.apple {
                let _ = a.seek(secs);
            }
        } else if self.current_is_spotify() {
            if let Some(sp) = self.spotify.clone() {
                rt().spawn(async move { sp.seek(secs).await });
            }
            if self.playing {
                self.sp_anchor = Some((std::time::Instant::now(), secs));
            }
        } else if let Some(p) = &self.player {
            let _ = p.seek(secs);
        }
        self.pos = secs;
    }

    fn set_volume(&mut self, v: f64) {
        self.volume = v.clamp(0., 1.);
        self.settings.volume = self.volume;
        self.settings.save();
        self.send_volume(self.volume * self.duck_sent);
    }

    /// Tell every player how loud to be, without changing the volume you set.
    fn send_volume(&self, v: f64) {
        if let Some(p) = &self.player {
            let _ = p.set_volume(v);
        }
        if let (Some(sp), true) = (self.spotify.clone(), self.sp_playback) {
            rt().spawn(async move { sp.set_volume(v).await });
        }
        if let Some(a) = &self.apple {
            let _ = a.set_volume(v);
        }
    }

    fn want_art(&mut self, url: String, cx: &mut Context<Self>) {
        if self.art.contains_key(&url) {
            return;
        }
        self.art.insert(url.clone(), ArtSlot::Loading);
        let u = url.clone();
        let job = rt().spawn_blocking(move || art::fetch(&u));
        cx.spawn(async move |this, cx| {
            let res = job.await;
            let _ = this.update(cx, |this, cx| {
                this.art.insert(
                    url,
                    match res {
                        Ok(Ok(a)) => ArtSlot::Ready(a.image, a.accent),
                        _ => ArtSlot::Failed,
                    },
                );
                this.refresh_accent();
                cx.notify();
            });
        })
        .detach();
    }

    fn refresh_accent(&mut self) {
        if let Some(ArtSlot::Ready(_, a)) = self.queue.current().and_then(|t| t.artwork.as_ref()).and_then(|u| self.art.get(u)) {
            self.accent = *a;
        }
    }

    fn on_msg(&mut self, msg: Msg, cx: &mut Context<Self>) {
        match msg {
            Msg::Web(lamp_webplay::Event::Time { .. }) | Msg::Web(lamp_webplay::Event::Ended { .. }) if self.current_is_spotify() || self.current_is_apple() => {}
            Msg::Am(ev) => {
                match ev {
                    lamp_webplay::AppleEvent::Ready { authorized } => {
                        self.am_ready = true;
                        self.am_signed_in = authorized;
                        if authorized && self.source == Service::AppleMusic {
                            self.load_library(cx);
                        }
                    }
                    lamp_webplay::AppleEvent::Failed(e) => self.am_error = Some(e),
                    lamp_webplay::AppleEvent::Time { pos, dur, playing, authorized, .. } => {
                        self.am_signed_in = authorized;
                        if self.current_is_apple() {
                            if playing {
                                self.loading = false;
                            }
                            self.pos = pos;
                            if dur > 0. {
                                self.dur = dur;
                            }
                            if self.playing != playing {
                                self.playing = playing;
                                if let Some(m) = &mut self.media {
                                    m.state(playing, pos);
                                }
                                self.tell_discord();
                            }
                            self.follow_lyrics();
                        }
                    }
                    lamp_webplay::AppleEvent::Ended { .. } => {
                        if self.current_is_apple() {
                            self.next(true, cx);
                        }
                    }
                }
                cx.notify();
            }
            Msg::Sp(ev) => {
                let cur = self.queue.current().map(|t| t.id.clone()).unwrap_or_default();
                match ev {
                    lamp_spotify::Event::Playing { id, pos_ms } if id == cur => {
                        self.loading = false;
                        self.playing = true;
                        self.pos = pos_ms as f64 / 1000.;
                        self.sp_anchor = Some((std::time::Instant::now(), self.pos));
                        self.tell_discord();
                    }
                    lamp_spotify::Event::Paused { id, pos_ms } if id == cur => {
                        self.playing = false;
                        self.pos = pos_ms as f64 / 1000.;
                        self.sp_anchor = None;
                        self.tell_discord();
                    }
                    lamp_spotify::Event::Position { id, pos_ms } if id == cur => {
                        self.pos = pos_ms as f64 / 1000.;
                        if self.playing {
                            self.sp_anchor = Some((std::time::Instant::now(), self.pos));
                        }
                    }
                    lamp_spotify::Event::Ended { id } if id == cur => self.next(true, cx),
                    lamp_spotify::Event::Unavailable { id } if id == cur => {
                        self.player_error = Some("Spotify can't play this song here; skipping.".into());
                        self.next(false, cx);
                    }
                    _ => {}
                }
                if let Some(m) = &mut self.media {
                    m.state(self.playing, self.pos);
                }
                cx.notify();
            }
            Msg::Shelf(ev) => {
                match ev {
                    lamp_shelf::Event::Hover(Some(i)) => self.start_snippet(i, cx),
                    lamp_shelf::Event::Hover(None) => self.preview_rec = None,
                    lamp_shelf::Event::Opened(i) => {
                        self.shelf_open = Some(i);
                        self.preview_rec = None;
                        self.load_rec(i, false, cx);
                    }
                    lamp_shelf::Event::Closed => self.shelf_open = None,
                }
                cx.notify();
            }
            Msg::Tick => {
                if let (Some((at, from)), true) = (self.sp_anchor, self.current_is_spotify()) {
                    self.pos = (from + at.elapsed().as_secs_f64()).min(if self.dur > 0. { self.dur } else { f64::MAX });
                    self.follow_lyrics();
                    cx.notify();
                }
            }
            Msg::Web(lamp_webplay::Event::Time { id, pos, dur, playing, ready, av, .. }) => {
                // a report from a page that's already been replaced (after Song/Video the id changes on purpose)
                if !self.av_switched && id.is_some() && id.as_deref() != self.queue.current().map(|t| t.id.as_str()) {
                    return;
                }
                self.av = av;
                if ready && self.loading {
                    self.loading = false;
                    if let Some(p) = &self.player {
                        let _ = p.set_volume(self.volume);
                    }
                }
                self.pos = pos;
                if dur > 0. {
                    self.dur = dur;
                }
                if self.playing != playing {
                    self.playing = playing;
                    if let Some(m) = &mut self.media {
                        m.state(playing, pos);
                    }
                    self.tell_discord();
                }
                self.follow_lyrics();
                cx.notify();
            }
            Msg::Web(lamp_webplay::Event::Ended { id }) => {
                if self.av_switched || id.as_deref() == self.queue.current().map(|t| t.id.as_str()) {
                    self.next(true, cx);
                }
            }
            Msg::Web(lamp_webplay::Event::Page { .. }) => {}
            Msg::Key(k) => match k {
                media::Key::Toggle => self.toggle(cx),
                media::Key::Play if !self.playing => self.toggle(cx),
                media::Key::Pause if self.playing => self.toggle(cx),
                media::Key::Next => self.next(false, cx),
                media::Key::Previous => self.previous(cx),
                _ => {}
            },
        }
    }

    fn follow_lyrics(&mut self) {
        if let Some((_, l)) = &self.lyrics {
            let cur = l.current(self.pos);
            if cur != self.last_lyric {
                self.last_lyric = cur;
                if let Some(i) = cur {
                    // keep the sung line a few lines down from the top
                    self.lyrics_scroll.scroll_to_item(i.saturating_sub(3));
                }
            }
        }
    }

    fn on_search_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let clip = cx.read_from_clipboard().and_then(|c| c.text());
        match self.query.key(e, || clip, false) {
            Outcome::Submit => self.search(cx),
            Outcome::Changed => cx.notify(),
            Outcome::Ignored => {}
        }
    }

    fn on_discord_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let clip = cx.read_from_clipboard().and_then(|c| c.text());
        if let Outcome::Changed | Outcome::Submit = self.discord_field.key(e, || clip, true) {
            self.settings.discord_app_id = self.discord_field.text.clone();
            self.settings.save();
            if self.settings.discord_on {
                let _ = self.discord.send(discord::Cmd::App(self.settings.discord_app_id.clone()));
                self.tell_discord();
            }
            cx.notify();
        }
    }

    // ---------- views ----------

    fn title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, label: &'static str, area: WindowControlArea, hover: Hsla| {
            div()
                .id(id)
                .w(px(46.))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(theme::DIM))
                .hover(move |s| s.bg(hover).text_color(rgb(theme::TEXT)))
                .window_control_area(area)
                .child(label)
        };
        div()
            .h(px(TITLE_H))
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .pl(px(16.))
                    .gap(px(8.))
                    .window_control_area(WindowControlArea::Drag)
                    .child(div().text_sm().text_color(rgb(theme::DIM)).child("midnite lamp")),
            )
            .child(
                div()
                    .id("island-toggle")
                    .h_full()
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .text_sm()
                    .cursor_pointer()
                    .text_color(rgb(if self.island.is_some() { self.accent } else { theme::DIM }))
                    .hover(|s| s.text_color(rgb(theme::TEXT)))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_island(cx)))
                    .child("pocket player"),
            )
            .child(button("min", "—", WindowControlArea::Min, rgba(theme::LINE).into()))
            .child(button("max", "▢", WindowControlArea::Max, rgba(theme::LINE).into()))
            .child(button("close", "✕", WindowControlArea::Close, rgb(0xe81123).into()))
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let accent = self.accent;
        let nav = |this: &Self, id: &'static str, page: Page, label: SharedString, cx: &mut Context<Self>| {
            let active = this.page == page;
            div()
                .id(id)
                .px(px(12.))
                .py(px(8.))
                .rounded(px(8.))
                .cursor_pointer()
                .text_color(rgb(if active { theme::TEXT } else { theme::DIM }))
                .when(active, |d| d.bg(rgba(theme::LINE)))
                .hover(|s| s.text_color(rgb(theme::TEXT)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.page = page;
                    if page == Page::Search {
                        this.search_focus.focus(window, cx);
                    }
                    cx.notify();
                }))
                .child(label)
        };
        let up_next = match self.queue.len() {
            0 => "Up next".into(),
            n => format!("Up next · {}", n - self.queue.current_index().unwrap_or(0)).into(),
        };
        div()
            .w(px(SIDEBAR_W))
            .h_full()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(12.))
            .border_r_1()
            .border_color(rgba(theme::LINE))
            .child(nav(self, "home", Page::Home, "Home".into(), cx))
            .child(nav(self, "search", Page::Search, "Search".into(), cx))
            .child(nav(self, "library", Page::Library, "Library".into(), cx))
            .child(nav(self, "records", Page::Records, "Records".into(), cx))
            .child(nav(self, "upnext", Page::UpNext, up_next, cx))
            .child(nav(self, "lyrics", Page::Lyrics, "Lyrics".into(), cx))
            .child(nav(self, "video", Page::Video, "Video".into(), cx))
            .child(div().h(px(20.)))
            .child(div().px(px(12.)).text_xs().text_color(rgb(theme::DIM)).child("SOURCE"))
            .child(self.source_item("src-ytm", Service::YouTubeMusic, true, accent, cx))
            .child(self.source_item("src-sp", Service::Spotify, self.spotify.is_some(), accent, cx))
            .child(self.source_item("src-am", Service::AppleMusic, self.apple.is_some(), accent, cx))
            .child(div().flex_1())
            .child(nav(self, "account", Page::Account, "Accounts & settings".into(), cx))
    }

    fn source_item(&self, id: &'static str, s: Service, ready: bool, accent: u32, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.source == s;
        div()
            .id(id)
            .px(px(12.))
            .py(px(6.))
            .rounded(px(8.))
            .flex()
            .justify_between()
            .text_sm()
            .text_color(rgb(if active { accent } else { theme::DIM }))
            .when(ready, |d| d.cursor_pointer().hover(|h| h.text_color(rgb(theme::TEXT))).on_click(cx.listener(move |this, _, _, cx| this.set_source(s, cx))))
            .when(!ready, |d| {
                d.cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.page = Page::Account;
                    cx.notify();
                }))
            })
            .child(s.name())
            .when(!ready, |d| d.child(div().text_xs().child("set up")))
    }

    fn art_box(&self, url: Option<&String>, size_px: f32) -> gpui::AnyElement {
        let slot = url.and_then(|u| self.art.get(u));
        let base = div().size(px(size_px)).flex_none().rounded(px(6.)).overflow_hidden().bg(rgba(theme::LINE));
        match slot {
            Some(ArtSlot::Ready(image, _)) => base.child(img(image.clone()).size_full()).into_any_element(),
            _ => base.into_any_element(),
        }
    }

    fn track_row(&self, id: SharedString, t: &Track, current: bool) -> gpui::Stateful<gpui::Div> {
        let accent = self.accent;
        div()
            .id(id)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(|s| s.bg(rgba(theme::HOVER)))
            .child(self.art_box(t.artwork.as_ref(), 40.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().truncate().text_color(rgb(if current { accent } else { theme::TEXT })).child(t.title.clone()))
                    .child(div().truncate().text_sm().text_color(rgb(theme::DIM)).child(t.artist_line())),
            )
            .child(div().text_sm().text_color(rgb(theme::DIM)).child(t.duration_ms.map(|ms| clock(ms as f64 / 1000.)).unwrap_or_default()))
    }

    fn search_page(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.search_focus.is_focused(window);
        let accent = self.accent;
        let field = div()
            .id("search-field")
            .track_focus(&self.search_focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| this.on_search_key(e, cx)))
            .on_click(cx.listener(|this, _, window, cx| this.search_focus.focus(window, cx)))
            .h(px(44.))
            .w_full()
            .px(px(14.))
            .flex()
            .items_center()
            .rounded(px(10.))
            .bg(rgba(theme::HOVER))
            .border_1()
            .border_color(if focused { rgb(accent) } else { rgba(theme::LINE) })
            .cursor_text()
            .child(if self.query.text.is_empty() {
                div().text_color(rgb(theme::DIM)).child("Search songs, artists…")
            } else {
                div()
                    .text_color(rgb(theme::TEXT))
                    .flex()
                    .child(self.query.text.clone())
                    .when(focused, |d| d.child(div().w(px(1.5)).h(px(18.)).ml(px(1.)).bg(rgb(accent))))
            });

        let body: gpui::AnyElement = if self.searching {
            div().text_color(rgb(theme::DIM)).child("Searching…").into_any_element()
        } else if let Some(e) = &self.search_error {
            div().text_color(rgb(0xf87171)).child(format!("Search failed: {e}")).into_any_element()
        } else if self.results.is_empty() {
            div().text_color(rgb(theme::DIM)).child("Type a song and press Enter.").into_any_element()
        } else {
            let current = self.queue.current().map(|t| t.id.clone());
            div()
                .id("results")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .children(self.results.iter().enumerate().map(|(i, t)| {
                    self.track_row(format!("r{i}").into(), t, current.as_deref() == Some(t.id.as_str()))
                        .on_click(cx.listener(move |this, _, _, cx| this.play_result(i, cx)))
                }))
                .into_any_element()
        };
        div().flex_1().min_w_0().h_full().p(px(24.)).flex().flex_col().gap(px(16.)).child(field).child(body)
    }

    fn up_next_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cur = self.queue.current_index().unwrap_or(0);
        let list: gpui::AnyElement = if self.queue.is_empty() {
            div().text_color(rgb(theme::DIM)).child("Nothing queued yet. Play something from Search.").into_any_element()
        } else {
            div()
                .id("queue")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .children(self.queue.tracks().iter().enumerate().skip(cur).map(|(i, t)| {
                    self.track_row(format!("q{i}").into(), t, i == cur).on_click(cx.listener(move |this, _, _, cx| {
                        this.queue.jump(i);
                        this.start_current(cx);
                    }))
                }))
                .into_any_element()
        };
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(div().text_2xl().text_color(rgb(theme::TEXT)).child("Up next"))
            .child(div().text_sm().text_color(rgb(theme::DIM)).child("An endless mix from the song you picked. It keeps topping itself up."))
            .child(list)
    }

    fn heading(text: impl Into<SharedString>) -> gpui::Div {
        div().text_2xl().text_color(rgb(theme::TEXT)).child(text.into())
    }

    fn card(&self, id: SharedString, title: String, sub: String, art: Option<&String>) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .w(px(156.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(8.))
            .rounded(px(10.))
            .cursor_pointer()
            .hover(|s| s.bg(rgba(theme::HOVER)))
            .child(self.art_box(art, 140.))
            .child(div().truncate().text_sm().text_color(rgb(theme::TEXT)).child(title))
            .child(div().truncate().text_xs().text_color(rgb(theme::DIM)).child(sub))
    }

    /// A row of cards; clicking one plays the shelf from that song.
    fn shelf(&self, key: &'static str, title: &'static str, tracks: &[Track], cx: &mut Context<Self>) -> gpui::AnyElement {
        if tracks.is_empty() {
            return div().into_any_element();
        }
        let list = tracks.to_vec();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().text_lg().text_color(rgb(theme::TEXT)).child(title))
            .child(
                div()
                    .id(key)
                    .overflow_x_scroll()
                    .flex()
                    .flex_row()
                    .gap(px(4.))
                    .children(tracks.iter().enumerate().map(|(i, t)| {
                        let list = list.clone();
                        self.card(format!("{key}{i}").into(), t.title.clone(), t.artist_line(), t.artwork.as_ref())
                            .on_click(cx.listener(move |this, _, _, cx| this.play_list(list.clone(), i, cx)))
                    })),
            )
            .into_any_element()
    }

    fn home_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let body: gpui::AnyElement = match (&self.home, &self.home_error) {
            (Some(h), _) => {
                let lists = h.playlists.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(24.))
                    .when(!h.recent.is_empty(), |d| d.child(self.shelf("recent", "Recently played", &h.recent, cx)))
                    .when(!h.top.is_empty(), |d| d.child(self.shelf("top", "Top songs", &h.top, cx)))
                    .when(!h.trending.is_empty(), |d| d.child(self.shelf("trend", "Trending", &h.trending, cx)))
                    .when(!lists.is_empty(), |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .child(div().text_lg().text_color(rgb(theme::TEXT)).child("Chart playlists"))
                                .child(div().id("homelists").overflow_x_scroll().flex().flex_row().gap(px(4.)).children(lists.iter().enumerate().map(|(i, p)| {
                                    let pl = p.clone();
                                    self.card(format!("hp{i}").into(), p.name.clone(), p.track_count.map(|n| format!("{n} songs")).unwrap_or_default(), p.artwork.as_ref())
                                        .on_click(cx.listener(move |this, _, _, cx| this.open_playlist(pl.clone(), Service::YouTubeMusic, cx)))
                                }))),
                        )
                    })
                    .into_any_element()
            }
            (None, Some(e)) => div().text_color(rgb(0xf87171)).child(format!("Couldn't load Home: {e}")).into_any_element(),
            (None, None) => div().text_color(rgb(theme::DIM)).child("Loading…").into_any_element(),
        };
        div()
            .id("home")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(Self::heading("Home"))
            .when_some(self.update.clone(), |d, u| {
                d.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .p(px(14.))
                        .rounded(px(12.))
                        .bg(rgba(theme::HOVER))
                        .border_1()
                        .border_color(rgb(self.accent))
                        .child(div().text_color(rgb(theme::TEXT)).child(match &self.updating {
                            Some(s) => s.clone(),
                            None => format!("lamp {} is out (you have {}).", u.version, update::CURRENT),
                        }))
                        .child(text_button("do-update", "Update", cx.listener(move |this, _, _, cx| {
                            let u = u.clone();
                            this.updating = Some("Downloading the update…".into());
                            let job = rt().spawn_blocking(move || update::install(&u));
                            cx.spawn(async move |this, cx| {
                                let res = job.await;
                                let _ = this.update(cx, |this, cx| match res {
                                    Ok(Ok(())) if cfg!(windows) => cx.quit(),
                                    Ok(Ok(())) => this.updating = None,
                                    Ok(Err(e)) => this.updating = Some(format!("Update failed: {e}")),
                                    Err(e) => this.updating = Some(format!("Update failed: {e}")),
                                });
                            })
                            .detach();
                            cx.notify();
                        }))),
                )
            })
            .when(self.settings.seen_version != update::CURRENT, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .p(px(16.))
                        .rounded(px(12.))
                        .bg(rgba(theme::HOVER))
                        .child(div().text_lg().text_color(rgb(theme::TEXT)).child(format!("What's new in {}", update::CURRENT)))
                        .children(update::WHATS_NEW.iter().map(|l| div().text_sm().text_color(rgb(theme::DIM)).child(format!("– {l}"))))
                        .child(div().pt(px(6.)).flex().child(text_button("seen", "Got it", cx.listener(|this, _, _, cx| {
                            this.settings.seen_version = update::CURRENT.to_string();
                            this.settings.save();
                            cx.notify();
                        })))),
                )
            })
            .when(!self.signed_in, |d| d.child(div().text_sm().text_color(rgb(theme::DIM)).child("Connect your library in Accounts & settings to see what you played recently.")))
            .child(body)
    }

    fn track_list(&self, key: &'static str, tracks: &[Track], cx: &mut Context<Self>) -> gpui::AnyElement {
        let current = self.queue.current().map(|t| t.id.clone());
        let list = tracks.to_vec();
        div()
            .flex()
            .flex_col()
            .children(tracks.iter().enumerate().map(|(i, t)| {
                let list = list.clone();
                self.track_row(format!("{key}{i}").into(), t, current.as_deref() == Some(t.id.as_str()))
                    .on_click(cx.listener(move |this, _, _, cx| this.play_list(list.clone(), i, cx)))
            }))
            .into_any_element()
    }

    fn library_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div().id("library").flex_1().min_w_0().h_full().overflow_y_scroll().p(px(24.)).flex().flex_col().gap(px(16.)).child(Self::heading(format!("Library · {}", self.source.name())));
        if self.source == Service::Spotify && !self.sp_signed_in {
            return page
                .child(div().text_color(rgb(theme::DIM)).child("Connect Spotify in Accounts & settings to see your liked songs and playlists."))
                .child(text_button("lib-sp", "Open Accounts & settings", cx.listener(|this, _, _, cx| {
                    this.page = Page::Account;
                    cx.notify();
                })));
        }
        if self.source == Service::AppleMusic && !self.am_signed_in {
            return page
                .child(div().text_color(rgb(theme::DIM)).child("Sign in to Apple Music in Accounts & settings to see your songs and playlists."))
                .child(text_button("lib-am", "Open Accounts & settings", cx.listener(|this, _, _, cx| {
                    this.page = Page::Account;
                    cx.notify();
                })));
        }
        if self.source == Service::YouTubeMusic && !self.signed_in {
            return page
                .child(div().text_color(rgb(theme::DIM)).child("Connect your YouTube Music library to see your liked songs and playlists."))
                .child(text_button("lib-connect", "Connect library", cx.listener(|this, _, _, cx| {
                    this.page = Page::Account;
                    this.start_sign_in(cx);
                })));
        }
        let lists = self.playlists.clone();
        page.when(self.library_loading, |d| d.child(div().text_color(rgb(theme::DIM)).child("Loading your library…")))
            .when_some(self.library_error.clone(), |d, e| d.child(div().text_sm().text_color(rgb(0xf87171)).child(e)))
            .when(!lists.is_empty(), |d| {
                d.child(div().text_lg().text_color(rgb(theme::TEXT)).child("Playlists")).child(
                    div().id("libl").overflow_x_scroll().flex().flex_row().gap(px(4.)).children(lists.iter().enumerate().map(|(i, p)| {
                        let pl = p.clone();
                        self.card(format!("lp{i}").into(), p.name.clone(), p.track_count.map(|n| format!("{n} songs")).unwrap_or_default(), p.artwork.as_ref())
                            .on_click(cx.listener(move |this, _, _, cx| this.open_playlist(pl.clone(), this.source, cx)))
                    })),
                )
            })
            .child(div().text_lg().text_color(rgb(theme::TEXT)).child(format!("Liked songs · {}", self.liked.len())))
            .child(self.track_list("lk", &self.liked, cx))
    }

    fn playlist_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some((p, tracks)) = &self.open_playlist else {
            return div().into_any_element();
        };
        div()
            .id("playlist")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(20.))
                    .items_end()
                    .child(self.art_box(p.artwork.as_ref(), 160.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(Self::heading(p.name.clone()))
                            .child(div().text_sm().text_color(rgb(theme::DIM)).child(if tracks.is_empty() { "Loading…".to_string() } else { format!("{} songs", tracks.len()) }))
                            .when(!tracks.is_empty(), |d| {
                                let all = tracks.clone();
                                d.child(text_button("pl-play", "Play", cx.listener(move |this, _, _, cx| this.play_list(all.clone(), 0, cx))))
                            }),
                    ),
            )
            .child(self.track_list("pt", tracks, cx))
            .into_any_element()
    }

    fn lyrics_page(&self) -> impl IntoElement {
        let accent = self.accent;
        let page = div().flex_1().min_w_0().h_full().p(px(24.)).flex().flex_col().gap(px(12.)).child(Self::heading("Lyrics"));
        let Some(t) = self.queue.current() else {
            return page.child(div().text_color(rgb(theme::DIM)).child("Play a song to see its lyrics."));
        };
        let page = page.child(div().text_sm().text_color(rgb(theme::DIM)).child(format!("{} · {}", t.title, t.artist_line())));
        match self.lyrics.as_ref().filter(|(id, _)| *id == t.id).map(|(_, l)| l) {
            None => page.child(div().text_color(rgb(theme::DIM)).child("Looking for lyrics…")),
            Some(lyrics::Lyrics::None) => page.child(div().text_color(rgb(theme::DIM)).child("No lyrics for this one.")),
            Some(lyrics::Lyrics::Plain(text)) => page.child(
                div()
                    .id("lyr-plain")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .text_lg()
                    .text_color(rgb(theme::TEXT))
                    .children(text.lines().map(|l| div().child(l.to_string()))),
            ),
            Some(l @ lyrics::Lyrics::Synced(lines)) => {
                let cur = l.current(self.pos);
                page.child(
                    div()
                        .id("lyr-synced")
                        .track_scroll(&self.lyrics_scroll)
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .children(lines.iter().enumerate().map(|(i, line)| {
                            let now = Some(i) == cur;
                            let past = cur.is_some_and(|c| i < c);
                            div()
                                .text_2xl()
                                .text_color(if now { rgb(accent) } else if past { rgb(theme::DIM) } else { rgb(theme::TEXT) })
                                .child(if line.text.is_empty() { "♪".to_string() } else { line.text.clone() })
                        })),
                )
            }
        }
    }

    /// The picture itself is the hidden page, shown under this bar (see render).
    fn video_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let av = self.av.clone();
        let bar = div()
            .h(px(44.))
            .px(px(16.))
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(rgba(theme::LINE))
            .child(div().text_sm().text_color(rgb(theme::DIM)).child(match av.as_str() {
                "none" => "This song has no music video, so this shows its cover.",
                "video" => "Music video. Sound and picture come from the same player, so they stay in sync.",
                _ => "Playing the song. Switch to its music video:",
            }))
            .when(av != "none", |d| {
                let to_video = av != "video";
                d.child(text_button("av", if to_video { "Music video" } else { "Back to song" }, cx.listener(move |this, _, _, cx| {
                    if let Some(p) = &this.player {
                        let _ = p.switch_to_video(to_video);
                        this.av_switched = true;
                    }
                    cx.notify();
                })))
            });
        div().flex_1().h_full().flex().flex_col().child(bar)
    }

    fn account_page(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.web_signin_open {
            // The audio page is shown over the area under this bar (see render).
            return div()
                .flex_1()
                .h_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .h(px(44.))
                        .px(px(16.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .border_b_1()
                        .border_color(rgba(theme::LINE))
                        .child(div().text_sm().text_color(rgb(theme::DIM)).child("Sign in to YouTube Music on this page once. lamp remembers it."))
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(text_button("signin", "Open sign-in", cx.listener(|this, _, _, _| {
                                    if let Some(p) = &this.player {
                                        let _ = p.open_sign_in();
                                    }
                                })))
                                .child(text_button("done", "Done", cx.listener(|this, _, _, cx| {
                                    this.web_signin_open = false;
                                    cx.notify();
                                }))),
                        ),
                )
                .into_any_element();
        }
        let focused = self.discord_focus.is_focused(window);
        let accent = self.accent;
        let section = |title: &'static str, note: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(16.))
                .rounded(px(12.))
                .bg(rgba(theme::HOVER))
                .child(div().text_lg().text_color(rgb(theme::TEXT)).child(title))
                .child(div().text_sm().text_color(rgb(theme::DIM)).child(note))
        };
        let library = section("YouTube Music library", "For Home, liked songs and playlists. Google shows a code page; lamp never sees your password.");
        let library = if self.signed_in {
            library.child(div().flex().gap(px(8.)).items_center().child(div().text_sm().text_color(rgb(accent)).child("Connected")).child(text_button("signout", "Disconnect", cx.listener(|this, _, _, cx| {
                let ytm = this.ytm.clone();
                rt().spawn(async move {
                    let _ = ytm.sign_out().await;
                });
                this.signed_in = false;
                this.liked.clear();
                this.playlists.clear();
                cx.notify();
            }))))
        } else if let Some((url, code)) = &self.signin_code {
            library
                .child(div().text_color(rgb(theme::TEXT)).child(format!("1. Open {url}")))
                .child(div().text_color(rgb(theme::TEXT)).child("2. Enter this code:"))
                .child(div().text_3xl().text_color(rgb(accent)).child(code.clone()))
                .child(div().text_sm().text_color(rgb(theme::DIM)).child("Waiting for Google…"))
        } else {
            library.child(text_button("connect", "Connect library", cx.listener(|this, _, _, cx| this.start_sign_in(cx))))
        };
        let audio = section("YouTube Music player", "The hidden page that plays the sound has its own sign-in. Needed if songs won't play, or for Premium (no ads).")
            .child(text_button("web-signin", "Open the player page", cx.listener(|this, _, _, cx| {
                this.web_signin_open = true;
                cx.notify();
            })));
        let sp_focused = self.sp_focus.is_focused(window);
        let spotify = section("Spotify", "Premium needed to play. One-time setup: developer.spotify.com → Dashboard → Create app → Redirect URI http://127.0.0.1:8989/login, tick Web API → copy its Client ID here and press Enter.")
            .child(
                div()
                    .id("sp-id")
                    .track_focus(&self.sp_focus)
                    .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| this.on_sp_key(e, cx)))
                    .on_click(cx.listener(|this, _, window, cx| this.sp_focus.focus(window, cx)))
                    .h(px(38.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .bg(rgba(theme::LINE))
                    .border_1()
                    .border_color(if sp_focused { rgb(accent) } else { rgba(theme::LINE) })
                    .cursor_text()
                    .text_color(if self.sp_field.text.is_empty() { rgb(theme::DIM) } else { rgb(theme::TEXT) })
                    .child(if self.sp_field.text.is_empty() { "Client ID".to_string() } else { self.sp_field.text.clone() }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.))
                    .items_center()
                    .child(text_button("sp-save", "Save Client ID", cx.listener(|this, _, _, cx| this.set_spotify_id(cx))))
                    .when(self.spotify.is_some() && !self.sp_signed_in, |d| d.child(text_button("sp-lib", "Connect library", cx.listener(|this, _, _, cx| this.sign_in_spotify(cx)))))
                    .when(self.spotify.is_some() && !self.sp_playback, |d| d.child(text_button("sp-play", "Connect playback", cx.listener(|this, _, _, cx| this.connect_spotify_playback(false, cx)))))
                    .when(self.sp_signed_in, |d| d.child(div().text_sm().text_color(rgb(accent)).child("Library connected")))
                    .when(self.sp_playback, |d| d.child(div().text_sm().text_color(rgb(accent)).child("Playback connected")))
                    .when(self.sp_connecting, |d| d.child(div().text_sm().text_color(rgb(theme::DIM)).child("Waiting for the browser…")))
                    .when(self.sp_signed_in || self.sp_playback, |d| {
                        d.child(text_button("sp-out", "Disconnect", cx.listener(|this, _, _, cx| {
                            if let Some(sp) = this.spotify.clone() {
                                rt().spawn(async move { sp.sign_out().await });
                            }
                            this.sp_signed_in = false;
                            this.sp_playback = false;
                            cx.notify();
                        })))
                    }),
            )
            .when_some(self.sp_error.clone(), |d, e| d.child(div().text_sm().text_color(rgb(0xf87171)).child(e)));
        let am_focused = self.am_focus.is_focused(window);
        let apple = section("Apple Music", "Needs an Apple Developer account ($99/yr) for a MusicKit token: developer.apple.com → Keys → MusicKit, then make a developer token from it. Paste the token here and press Enter, then sign in.")
            .child(
                div()
                    .id("am-token")
                    .track_focus(&self.am_focus)
                    .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| this.on_am_key(e, cx)))
                    .on_click(cx.listener(|this, _, window, cx| this.am_focus.focus(window, cx)))
                    .h(px(38.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .rounded(px(8.))
                    .bg(rgba(theme::LINE))
                    .border_1()
                    .border_color(if am_focused { rgb(accent) } else { rgba(theme::LINE) })
                    .cursor_text()
                    .text_color(if self.am_field.text.is_empty() { rgb(theme::DIM) } else { rgb(theme::TEXT) })
                    .child(div().truncate().child(if self.am_field.text.is_empty() {
                        "Developer token".to_string()
                    } else {
                        // a token is a secret: show only its ends
                        let t = &self.am_field.text;
                        if t.len() > 16 { format!("{}…{}", &t[..6], &t[t.len() - 6..]) } else { "•".repeat(t.len()) }
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.))
                    .items_center()
                    .child(text_button("am-save", "Save token", cx.listener(|this, _, _, cx| this.save_apple_token(cx))))
                    .when(self.apple.is_some() && !self.am_signed_in, |d| d.child(text_button("am-signin", "Sign in to Apple Music", cx.listener(|this, _, _, cx| this.sign_in_apple(cx)))))
                    .when(self.am_signed_in, |d| {
                        d.child(div().text_sm().text_color(rgb(accent)).child("Signed in")).child(text_button("am-out", "Sign out", cx.listener(|this, _, _, cx| {
                            if let Some(a) = &this.apple {
                                let f = a.sign_out();
                                cx.spawn(async move |_, _| {
                                    let _ = f.await;
                                })
                                .detach();
                            }
                            this.am_signed_in = false;
                            cx.notify();
                        })))
                    })
                    .when(self.apple.is_some() && !self.am_ready && self.am_error.is_none(), |d| d.child(div().text_sm().text_color(rgb(theme::DIM)).child("Starting MusicKit…"))),
            )
            .when_some(self.am_error.clone(), |d, e| d.child(div().text_sm().text_color(rgb(0xf87171)).child(e)));
        let dc_on = self.settings.discord_on;
        let discord = section("Discord status", "Shows \"Listening to …\" on your profile. One-time setup: discord.com/developers/applications → New Application → name it lamp → copy its Application ID here.")
            .child(
                div()
                    .id("dc-id")
                    .track_focus(&self.discord_focus)
                    .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| this.on_discord_key(e, cx)))
                    .on_click(cx.listener(|this, _, window, cx| this.discord_focus.focus(window, cx)))
                    .h(px(38.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .bg(rgba(theme::LINE))
                    .border_1()
                    .border_color(if focused { rgb(accent) } else { rgba(theme::LINE) })
                    .cursor_text()
                    .text_color(if self.discord_field.text.is_empty() { rgb(theme::DIM) } else { rgb(theme::TEXT) })
                    .child(if self.discord_field.text.is_empty() { "Application ID (numbers)".to_string() } else { self.discord_field.text.clone() }),
            )
            .child(text_button("dc-toggle", if dc_on { "Turn off" } else { "Turn on" }, cx.listener(|this, _, _, cx| {
                this.settings.discord_on = !this.settings.discord_on;
                this.settings.save();
                let id = if this.settings.discord_on { this.settings.discord_app_id.clone() } else { String::new() };
                let _ = this.discord.send(discord::Cmd::App(id));
                this.tell_discord();
                cx.notify();
            })));
        div()
            .id("account")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(Self::heading("Accounts & settings"))
            .child(library)
            .child(audio)
            .child(spotify)
            .child(apple)
            .child(discord)
            .into_any_element()
    }

    fn now_playing(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let accent = self.accent;
        let t = self.queue.current();
        let frac = if self.dur > 0. { (self.pos / self.dur).clamp(0., 1.) } else { 0. };
        let seek_b = self.seek_bounds.clone();
        let vol_b = self.vol_bounds.clone();
        let icon = |id: &'static str, label: &'static str, big: bool| {
            div()
                .id(id)
                .size(px(if big { 40. } else { 32. }))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .text_color(rgb(theme::TEXT))
                .when(big, |d| d.bg(rgb(accent)).text_color(rgb(0x101015)))
                .when(!big, |d| d.hover(|s| s.bg(rgba(theme::HOVER))))
                .child(label)
        };
        let seek_bar = div()
            .id("seek")
            .relative()
            .flex_1()
            .h(px(14.))
            .flex()
            .items_center()
            .cursor_pointer()
            .child(canvas(move |b, _, _| seek_b.set(b), |_, _, _, _| {}).absolute().size_full())
            .child(
                div()
                    .w_full()
                    .h(px(4.))
                    .rounded_full()
                    .bg(rgba(theme::LINE))
                    .child(div().h_full().w(relative(frac as f32)).rounded_full().bg(rgb(accent))),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| {
                let f = fraction(this.seek_bounds.get(), e);
                if this.dur > 0. {
                    this.seek(f * this.dur);
                    cx.notify();
                }
            }));
        let vol_bar = div()
            .id("vol")
            .relative()
            .w(px(96.))
            .h(px(14.))
            .flex()
            .items_center()
            .cursor_pointer()
            .child(canvas(move |b, _, _| vol_b.set(b), |_, _, _, _| {}).absolute().size_full())
            .child(
                div()
                    .w_full()
                    .h(px(4.))
                    .rounded_full()
                    .bg(rgba(theme::LINE))
                    .child(div().h_full().w(relative(self.volume as f32)).rounded_full().bg(rgb(theme::TEXT))),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| {
                let f = fraction(this.vol_bounds.get(), e);
                this.set_volume(f);
                cx.notify();
            }));

        div()
            .h(px(BAR_H))
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(16.))
            .px(px(16.))
            .border_t_1()
            .border_color(rgba(theme::LINE))
            .bg(rgb(theme::PANEL_SOLID))
            // song
            .child(
                div()
                    .w(px(280.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.))
                    .child(self.art_box(t.and_then(|t| t.artwork.as_ref()), 56.))
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().truncate().text_color(rgb(theme::TEXT)).child(t.map(|t| t.title.clone()).unwrap_or_else(|| "Nothing playing".into())))
                            .child(div().truncate().text_sm().text_color(rgb(theme::DIM)).child(match t {
                                Some(t) if self.loading => format!("{} · loading…", t.artist_line()),
                                Some(t) => t.artist_line(),
                                None => self.player_error.clone().unwrap_or_else(|| "Pick a song to start".into()),
                            })),
                    ),
            )
            // controls + seek
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_center()
                            .items_center()
                            .gap(px(12.))
                            .child(icon("prev", "⏮", false).on_click(cx.listener(|this, _, _, cx| this.previous(cx))))
                            .child(icon("play", if self.playing { "⏸" } else { "▶" }, true).on_click(cx.listener(|this, _, _, cx| this.toggle(cx))))
                            .child(icon("next", "⏭", false).on_click(cx.listener(|this, _, _, cx| this.next(false, cx)))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.))
                            .text_xs()
                            .text_color(rgb(theme::DIM))
                            .child(div().w(px(36.)).child(clock(self.pos)))
                            .child(seek_bar)
                            .child(div().w(px(36.)).child(clock(self.dur))),
                    ),
            )
            // volume
            .child(div().w(px(160.)).flex().justify_end().items_center().gap(px(8.)).child(div().text_color(rgb(theme::DIM)).child("🔊")).child(vol_bar))
    }
}

impl Lamp {
    // ---------- Records (the 3D shelf) ----------

    fn shelf_look(&self) -> lamp_shelf::Look {
        match self.settings.shelf_look.as_str() {
            "clean" => lamp_shelf::Look::Clean,
            "digicam" => lamp_shelf::Look::Digicam,
            _ => lamp_shelf::Look::Vhs,
        }
    }

    /// Everything the shelf needs once per lamp frame: start and stop it, refill it, pass covers over, fade snippets.
    fn run_shelf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on = self.page == Page::Records;
        if on != self.shelf_on {
            self.shelf_on = on;
            if on && self.shelf.is_none() {
                let tx = self.msg_tx.clone();
                self.shelf = Some(records::ShelfThread::start(move |e| {
                    let _ = tx.try_send(Msg::Shelf(e));
                }));
            }
            if let Some(s) = &self.shelf {
                s.send(records::Cmd::Look(self.shelf_look()));
                s.send(records::Cmd::Input(lamp_shelf::Input::Leave));
                s.send(records::Cmd::Active(on));
            }
            if !on {
                self.preview_rec = None;
                self.fade_snippet(true);
            }
        }
        if !on {
            return;
        }
        if !self.preview_tried {
            self.preview_tried = true;
            let dir = YouTubeMusic::default_storage_dir().with_file_name("webview");
            if let Ok((p, c)) = lamp_webplay::YtmWebPlayer::new_child(window, lamp_webplay::Options { data_dir: dir }, |_| {}) {
                let _ = p.set_volume(0.);
                self.preview = Some(p);
                self._preview_ctx = Some(lamp_webplay::WebContextHolder(c));
            }
        }
        self.fill_shelf(cx);
        self.fade_snippet(false);

        // covers that have arrived since last time
        let mut art = Vec::new();
        for (i, r) in self.recs.iter().enumerate() {
            if self.recs_art_sent.contains(&i) {
                continue;
            }
            if let Some(ArtSlot::Ready(img, accent)) = r.art.as_ref().and_then(|u| self.art.get(u)) {
                let c = *accent;
                // the accent is lifted for text on dark; printed card is a deeper shade of it
                let d = |v: u32| ((v & 0xff) as f32 * 0.72) as u8;
                art.push((i, img.bytes.clone(), [d(c >> 16), d(c >> 8), d(c)]));
                if art.len() >= 6 {
                    break; // a few per frame keeps it smooth
                }
            }
        }
        let deck = self.shelf_deck.filter(|&i| {
            let cur = self.queue.current().map(|t| t.id.as_str());
            self.recs.get(i).is_some_and(|r| r.tracks.iter().any(|t| Some(t.id.as_str()) == cur))
        });
        let told = (self.playing && deck.is_some(), deck);
        let Some(sh) = &self.shelf else { return };
        for (i, bytes, color) in art {
            self.recs_art_sent.insert(i);
            sh.send(records::Cmd::Art { i, bytes, color });
        }
        if told != self.shelf_told {
            self.shelf_told = told;
            sh.send(records::Cmd::Playing(told.0));
            sh.send(records::Cmd::Deck(told.1));
        }
        if self.shelf_hover.is_some() && self.shelf_open.is_none() && !window.is_window_hovered() {
            sh.send(records::Cmd::Input(lamp_shelf::Input::Leave));
        }
        let b = self.shelf_bounds.get();
        let sf = window.scale_factor();
        let (w, h) = (f32::from(b.size.width) * sf, f32::from(b.size.height) * sf);
        let k = (1600. / w.max(1.)).min(1.);
        let want = (((w * k) as u32) & !1, ((h * k) as u32) & !1);
        if want.0 > 32 && want.1 > 32 && want != self.shelf_asked {
            self.shelf_asked = want;
            sh.send(records::Cmd::Size(want.0, want.1));
        }
        if let Some(f) = sh.take() {
            self.shelf_size = f.size;
            self.shelf_hover = f.hovered;
            if let Some(old) = self.shelf_img.replace(f.image) {
                let _ = window.drop_image(old); // frames live in GPU memory until dropped
            }
        }
        window.request_animation_frame();
    }

    /// Albums from your songs, then your playlists; charts and recent songs until you've connected a library.
    fn fill_shelf(&mut self, cx: &mut Context<Self>) {
        let key = (self.liked.len(), self.playlists.len(), self.home.is_some(), self.home.as_ref().is_some_and(|h| !h.recent.is_empty()), self.source);
        if key == self.recs_key || self.shelf_open.is_some() {
            return;
        }
        self.recs_key = key;
        let list = |p: &PlaylistSummary, service| records::Rec {
            title: p.name.clone(),
            artist: "Playlist".into(),
            art: p.artwork.clone(),
            tracks: Vec::new(),
            playlist: Some(p.clone()),
            service,
            failed: false,
        };
        let mut recs = records::albums_of(self.liked.iter());
        recs.extend(self.playlists.iter().map(|p| list(p, self.source)));
        if recs.len() < 20 {
            if let Some(h) = &self.home {
                recs.extend(records::albums_of(h.recent.iter().chain(&h.top).chain(&h.trending)));
                recs.extend(h.playlists.iter().map(|p| list(p, Service::YouTubeMusic)));
            }
        }
        recs.truncate(240);
        self.recs = recs;
        self.recs_art_sent.clear();
        self.shelf_deck = None;
        self.shelf_hover = None;
        for u in self.recs.iter().filter_map(|r| r.art.clone()).collect::<Vec<_>>() {
            self.want_art(u, cx);
        }
        if let Some(s) = &self.shelf {
            // until a cover arrives, sleeves wear a few quiet card colours
            const CARD: [[u8; 3]; 6] = [[64, 58, 52], [92, 40, 36], [38, 54, 70], [120, 98, 62], [46, 62, 48], [170, 160, 142]];
            s.send(records::Cmd::Albums(
                self.recs
                    .iter()
                    .enumerate()
                    .map(|(i, r)| lamp_shelf::Album { title: r.title.clone(), artist: r.artist.clone(), color: CARD[(i * 7 + r.title.len()) % CARD.len()] })
                    .collect(),
            ));
        }
    }

    /// Load a playlist record's songs. `snippet`: play a bit of it if the mouse is still there when they arrive.
    fn load_rec(&mut self, i: usize, snippet: bool, cx: &mut Context<Self>) {
        let Some(r) = self.recs.get(i) else { return };
        let (Some(p), true) = (r.playlist.clone(), r.tracks.is_empty()) else { return };
        type Fut = std::pin::Pin<Box<dyn std::future::Future<Output = Option<Vec<Track>>>>>;
        let id = p.id.clone();
        let fut: Fut = match r.service {
            Service::AppleMusic => {
                let Some(a) = &self.apple else { return };
                let f = a.playlist_tracks(&id);
                Box::pin(async move { f.await.ok().map(|l| l.into_iter().map(Self::am_to_track).collect()) })
            }
            Service::Spotify => {
                let Some(sp) = self.spotify.clone() else { return };
                let j = rt().spawn(async move { sp.playlist_tracks(&id, 300).await });
                Box::pin(async move { j.await.ok().and_then(|r| r.ok()) })
            }
            Service::YouTubeMusic => {
                let y = self.ytm.clone();
                let j = rt().spawn(async move { y.playlist_tracks(&id, 300).await });
                Box::pin(async move { j.await.ok().and_then(|r| r.ok()) })
            }
        };
        cx.spawn(async move |this, cx| {
            let tracks = fut.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                // the shelf may have been refilled meanwhile: match by playlist, not by place
                if let Some(r) = this.recs.get_mut(i).filter(|r| r.playlist.as_ref().is_some_and(|q| q.id == p.id)) {
                    r.failed = tracks.is_empty(); // opening it again tries again
                    r.tracks = tracks;
                    if snippet && !this.recs[i].failed && this.preview_rec == Some(i) {
                        this.start_snippet(i, cx);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// A few seconds from the middle of the record's first song, while the current song dips underneath.
    fn start_snippet(&mut self, i: usize, cx: &mut Context<Self>) {
        self.preview_rec = Some(i);
        let Some(t) = self.recs.get(i).and_then(|r| r.tracks.first()).cloned() else {
            self.load_rec(i, true, cx);
            return;
        };
        let start = t.duration_ms.map(|m| m as f64 / 1000. * 0.33).unwrap_or(45.);
        if t.service == Service::YouTubeMusic {
            if let Some(p) = &self.preview {
                let _ = p.snippet(&t.id, start);
            }
            return;
        }
        // Spotify and Apple don't give apps snippets: find the same song on YouTube Music
        let ytm = self.ytm.clone();
        let q = format!("{} {}", t.title, t.artist_line());
        let job = rt().spawn(async move { ytm.search_tracks(&q).await });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(found)) = job.await {
                let _ = this.update(cx, |this, _| {
                    if let (Some(m), Some(p), true) = (found.first(), &this.preview, this.preview_rec == Some(i)) {
                        let _ = p.snippet(&m.id, start);
                    }
                });
            }
        })
        .detach();
    }

    /// Fade the snippet in and out, and dip the current song under it. `now` skips the fade (leaving the page).
    fn fade_snippet(&mut self, now: bool) {
        let dt = self.preview_at.elapsed().as_secs_f64().min(0.1);
        self.preview_at = std::time::Instant::now();
        let target = if self.preview_rec.is_some() && self.preview.is_some() { 1. } else { 0. };
        let step = if now { 1. } else { dt / 0.45 };
        self.preview_level.0 += (target - self.preview_level.0).clamp(-step, step);
        let (lvl, sent) = self.preview_level;
        if (lvl - sent).abs() > 0.05 || (lvl != sent && (lvl == 0. || lvl == 1.)) {
            self.preview_level.1 = lvl;
            if let Some(p) = &self.preview {
                let _ = p.set_volume(lvl * lvl * self.volume);
                if lvl == 0. {
                    let _ = p.pause();
                }
            }
        }
        let duck = 1. - 0.8 * lvl;
        if (duck - self.duck_sent).abs() > 0.04 || (duck != self.duck_sent && (lvl == 0. || lvl == 1.)) {
            self.duck_sent = duck;
            self.send_volume(self.volume * duck);
        }
    }

    fn shelf_input(&self, pos: gpui::Point<Pixels>, make: impl Fn(f32, f32) -> lamp_shelf::Input) {
        let b = self.shelf_bounds.get();
        let (bw, bh) = (f32::from(b.size.width).max(1.), f32::from(b.size.height).max(1.));
        let x = f32::from(pos.x - b.origin.x) / bw * self.shelf_size.0 as f32;
        let y = f32::from(pos.y - b.origin.y) / bh * self.shelf_size.1 as f32;
        if let Some(s) = &self.shelf {
            s.send(records::Cmd::Input(make(x, y)));
        }
    }

    fn play_rec(&mut self, i: usize, from: usize, shuffle: bool, cx: &mut Context<Self>) {
        let Some(r) = self.recs.get(i).filter(|r| !r.tracks.is_empty()) else { return };
        let tracks = r.tracks.clone();
        self.shelf_deck = Some(i);
        self.queue = Queue::new(tracks);
        if shuffle {
            let n = self.queue.len();
            self.queue.jump((std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0) as usize) % n);
            self.queue.shuffle();
        } else {
            self.queue.jump(from);
        }
        self.start_current(cx);
    }

    fn records_page(&self, _window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bounds = self.shelf_bounds.clone();
        let accent = self.accent;
        let look = self.shelf_look();
        let mono = if cfg!(windows) { "Consolas" } else if cfg!(target_os = "macos") { "Menlo" } else { "DejaVu Sans Mono" };
        let now = chrono::Local::now();
        let stamp = |s: String, c: u32| div().absolute().font_family(mono).text_color(rgb(c)).child(s);

        let mut page = div()
            .id("records")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .bg(rgb(0x0a0908))
            .child(canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {}).absolute().size_full())
            .on_mouse_move(cx.listener(|this, e: &gpui::MouseMoveEvent, _, _| this.shelf_input(e.position, |x, y| lamp_shelf::Input::Move { x, y })))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, _| this.shelf_input(e.position, |x, y| lamp_shelf::Input::Click { x, y })))
            .on_scroll_wheel(cx.listener(|this, e: &gpui::ScrollWheelEvent, _, _| {
                let d = e.delta.pixel_delta(px(40.));
                let v = if f32::from(d.x).abs() > f32::from(d.y).abs() { f32::from(d.x) } else { f32::from(d.y) };
                if let Some(s) = &this.shelf {
                    s.send(records::Cmd::Input(lamp_shelf::Input::Scroll(-v)));
                }
            }))
            .on_hover(cx.listener(|this, over: &bool, _, _| {
                if let (false, Some(s)) = (*over, &this.shelf) {
                    s.send(records::Cmd::Input(lamp_shelf::Input::Leave));
                }
            }));
        if let Some(e) = self.shelf.as_ref().and_then(|s| s.error()) {
            return page.child(div().p(px(24.)).text_color(rgb(0xf87171)).child(format!("The 3D shelf can't run on this graphics card: {e}")));
        }
        if let Some(i) = &self.shelf_img {
            page = page.child(img(i.clone()).absolute().size_full().object_fit(gpui::ObjectFit::Fill));
        }
        // the camera's own lettering
        match look {
            lamp_shelf::Look::Vhs => {
                page = page
                    .child(stamp(if self.playing { "PLAY ▶".into() } else { "PAUSE ❚❚".into() }, 0xf2f2ee).top(px(26.)).left(px(34.)).text_2xl())
                    .child(stamp(format!("SP  {}", hms(self.pos)), 0xf2f2ee).bottom(px(54.)).left(px(34.)).text_xl())
                    .child(stamp(now.format("%b.%d %Y  %I:%M %p").to_string().to_uppercase(), 0xf2f2ee).bottom(px(26.)).left(px(34.)).text_xl());
            }
            lamp_shelf::Look::Digicam => page = page.child(stamp(now.format("'%y %m %d  %H:%M").to_string(), 0xff9a2e).bottom(px(24.)).right(px(34.)).text_xl()),
            lamp_shelf::Look::Clean => {}
        }
        // look switch
        let pick = |id: &'static str, label: &'static str, l: lamp_shelf::Look, name: &'static str| {
            div()
                .id(id)
                .px(px(12.))
                .py(px(6.))
                .rounded(px(7.))
                .text_sm()
                .cursor_pointer()
                .text_color(rgb(if look == l { theme::TEXT } else { theme::DIM }))
                .when(look == l, |d| d.bg(rgba(0xffffff26)))
                .hover(|s| s.text_color(rgb(theme::TEXT)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings.shelf_look = name.into();
                    this.settings.save();
                    if let Some(s) = &this.shelf {
                        s.send(records::Cmd::Look(l));
                    }
                    cx.notify();
                }))
                .child(label)
        };
        page = page.child(
            div()
                .absolute()
                .top(px(22.))
                .right(px(24.))
                .p(px(4.))
                .flex()
                .gap(px(2.))
                .rounded(px(10.))
                .bg(rgba(0x0c0c10b8))
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(pick("lk-vhs", "VHS", lamp_shelf::Look::Vhs, "vhs"))
                .child(pick("lk-digi", "Digicam", lamp_shelf::Look::Digicam, "digicam"))
                .child(pick("lk-clean", "Clean", lamp_shelf::Look::Clean, "clean")),
        );
        if self.recs.is_empty() {
            return page.child(
                div().absolute().bottom(px(90.)).w_full().flex().justify_center().text_color(rgb(theme::TEXT)).child("Your shelf fills up as your library loads."),
            );
        }
        if let Some((i, r)) = self.shelf_open.and_then(|i| self.recs.get(i).map(|r| (i, r))) {
            let cur = self.queue.current().map(|t| t.id.clone());
            let ready = !r.tracks.is_empty();
            let this_plays = self.playing && r.tracks.iter().any(|t| Some(&t.id) == cur.as_ref());
            page = page.child(
                div()
                    .absolute()
                    .right(px(28.))
                    .top(px(92.))
                    .bottom(px(92.))
                    .w(px(330.))
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .rounded(px(14.))
                    .bg(rgba(0x0c0c10d0))
                    .border_1()
                    .border_color(rgba(theme::LINE))
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(div().text_xl().text_color(rgb(theme::TEXT)).child(r.title.clone()))
                    .child(div().text_sm().text_color(rgb(theme::DIM)).child(if ready {
                        format!("{} · {} song{}", r.artist, r.tracks.len(), if r.tracks.len() == 1 { "" } else { "s" })
                    } else if r.failed {
                        "Couldn't load its songs. Put it back and try again.".into()
                    } else {
                        format!("{} · loading…", r.artist)
                    }))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(
                                div()
                                    .id("rec-play")
                                    .px(px(22.))
                                    .py(px(8.))
                                    .rounded(px(9.))
                                    .cursor_pointer()
                                    .bg(rgb(if ready { accent } else { 0x44444c }))
                                    .text_color(rgb(0x101015))
                                    .hover(|s| s.opacity(0.88))
                                    .active(|s| s.opacity(0.7))
                                    .on_click(cx.listener(move |this, _, _, cx| if this_plays { this.toggle(cx) } else { this.play_rec(i, 0, false, cx) }))
                                    .child(if this_plays { "Pause" } else { "Play" }),
                            )
                            .child(text_button("rec-shuffle", "Shuffle", cx.listener(move |this, _, _, cx| this.play_rec(i, 0, true, cx))))
                            .child(text_button("rec-back", "Put back", cx.listener(|this, _, _, _| {
                                if let Some(s) = &this.shelf {
                                    s.send(records::Cmd::Input(lamp_shelf::Input::Back));
                                }
                            }))),
                    )
                    .child(div().id("rec-tracks").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().children(r.tracks.iter().enumerate().map(|(n, t)| {
                        let on = cur.as_deref() == Some(t.id.as_str());
                        div()
                            .id(SharedString::from(format!("rt{n}")))
                            .flex()
                            .flex_none()
                            .gap(px(10.))
                            .px(px(8.))
                            .py(px(6.))
                            .rounded(px(7.))
                            .text_sm()
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(theme::HOVER)))
                            .on_click(cx.listener(move |this, _, _, cx| this.play_rec(i, n, false, cx)))
                            .child(div().w(px(20.)).flex_none().text_color(rgb(theme::DIM)).child(format!("{}", n + 1)))
                            .child(div().flex_1().min_w_0().truncate().text_color(rgb(if on { accent } else { theme::TEXT })).child(t.title.clone()))
                    }))),
            );
        } else if let Some(r) = self.shelf_hover.and_then(|i| self.recs.get(i)) {
            page = page.child(
                div().absolute().bottom(px(26.)).w_full().flex().justify_center().child(
                    div()
                        .px(px(16.))
                        .py(px(8.))
                        .rounded(px(10.))
                        .bg(rgba(0x0c0c10c8))
                        .flex()
                        .gap(px(8.))
                        .child(div().text_color(rgb(theme::TEXT)).child(r.title.clone()))
                        .child(div().text_color(rgb(theme::DIM)).child(r.artist.clone())),
                ),
            );
        }
        page
    }
}

fn hms(secs: f64) -> String {
    let s = secs.max(0.) as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn text_button(
    id: &'static str,
    label: &'static str,
    on: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .px(px(12.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(rgba(theme::LINE))
        .cursor_pointer()
        .hover(|s| s.bg(rgba(0xffffff22)))
        .text_sm()
        .text_color(rgb(theme::TEXT))
        .on_click(on)
        .child(label)
}

fn fraction(b: Bounds<Pixels>, e: &MouseDownEvent) -> f64 {
    let w = f32::from(b.size.width);
    if w <= 0. {
        return 0.;
    }
    ((f32::from(e.position.x - b.origin.x)) / w).clamp(0., 1.) as f64
}

fn clock(secs: f64) -> String {
    let s = secs.max(0.) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

impl Render for Lamp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.run_shelf(window, cx);
        if self.apple_pending {
            self.make_apple(window);
        }
        // The audio page sits hidden; on the account page it's shown over the content area.
        if let Some(p) = &self.player {
            let want_video = self.page == Page::Video;
            if want_video != self.video_shown {
                let _ = p.video_mode(want_video);
                self.video_shown = want_video;
            }
            if (self.page == Page::Account && self.web_signin_open) || want_video {
                let vp = window.viewport_size();
                let (w, h) = (f32::from(vp.width) - SIDEBAR_W, f32::from(vp.height) - TITLE_H - BAR_H - 44.);
                let _ = p.show_at(SIDEBAR_W as f64, (TITLE_H + 44.) as f64, w.max(1.) as f64, h.max(1.) as f64);
            } else {
                let _ = p.hide();
            }
        }
        let content: gpui::AnyElement = match self.page {
            Page::Home => self.home_page(cx).into_any_element(),
            Page::Search => self.search_page(window, cx).into_any_element(),
            Page::Library => self.library_page(cx).into_any_element(),
            Page::Records => self.records_page(window, cx).into_any_element(),
            Page::Playlist => self.playlist_page(cx).into_any_element(),
            Page::UpNext => self.up_next_page(cx).into_any_element(),
            Page::Lyrics => self.lyrics_page().into_any_element(),
            Page::Video => self.video_page(cx).into_any_element(),
            Page::Account => self.account_page(window, cx).into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgba(theme::PANEL))
            .text_color(rgb(theme::TEXT))
            .child(self.title_bar(cx))
            .child(div().flex_1().min_h_0().flex().flex_row().child(self.sidebar(cx)).child(content))
            .child(self.now_playing(cx))
    }
}

fn main() {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into())).with_ansi(false).init();
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("midnite lamp".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                window_background: WindowBackgroundAppearance::MicaBackdrop,
                window_decorations: Some(WindowDecorations::Client),
                window_min_size: Some(size(px(960.), px(600.))),
                app_id: Some("com.midnite.lamp".into()),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Lamp::new(window, cx)),
        )
;
        cx.spawn(async move |cx| {
            if let Err(e) = opened.await {
                tracing::error!("lamp couldn't open its window: {e:#}");
                eprintln!("lamp couldn't open its window: {e:#}");
                let _ = cx.update(|cx| cx.quit());
            }
        })
        .detach();
        // the island is a second window: quit only once lamp's main window is gone
        cx.on_window_closed(|cx, _| {
            if !cx.windows().iter().any(|w| w.downcast::<Lamp>().is_some()) {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
