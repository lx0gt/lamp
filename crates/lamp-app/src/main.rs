//! midnite lamp: the GPUI app.
//!
//! `Shell` is the window: the lit wall behind, lamp's pages in front.
//! `Lamp` is everything else: what's playing, your libraries, and the pages. The light moves many times a second and
//! the pages don't, so they're separate views and the pages are only redrawn when something on them changed.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod card;
mod clip;
mod connect;
mod crash;
mod desk;
mod discord;
mod files;
mod find;
mod float;
mod ghost;
mod hear;
mod home;
mod dust;
mod glide;
mod hue;
mod steady;
mod icons;
mod immerse;
mod input;
mod island;
mod library;
mod looks;
mod lyrics;
mod matching;
mod moving;
mod media;
mod notes;
mod paste;
mod phone;
mod player;
mod records;
mod rgb;
mod room;
mod rope;
mod samples;
mod saved;
mod services;
mod settings;
mod setup;
mod sing;
mod shelf;
mod solo;
mod stage;
mod store;
mod theme;
mod tick;
mod together;
mod tray;
mod tune;
mod ui;
mod under;
mod upnext;
mod update;
mod view;
mod warp;

pub(crate) use gpui::{
    canvas, div, img, prelude::*, px, relative, rgb, rgba, size, App, Bounds, Context, Entity, FocusHandle, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, ScrollHandle, SharedString, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowControlArea,
    WindowDecorations, WindowHandle, WindowOptions,
};
use gpui_platform::application;
pub(crate) use lamp_core::{Queue, Service, Source, Track};
pub(crate) use lamp_ytm::{Home, PlaylistSummary, YouTubeMusic};
use serde::{Deserialize, Serialize};
pub(crate) use std::cell::{Cell, RefCell};
pub(crate) use std::collections::HashMap;
pub(crate) use std::rc::Rc;
pub(crate) use std::sync::{Arc, OnceLock};
pub(crate) use std::time::{Duration, Instant};

/// rustypipe and the network run on tokio; GPUI has its own executor, so tokio lives on its own threads.
pub(crate) fn rt() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum Page {
    Home,
    Search,
    Library,
    Records,
    Playlist,
    /// an artist, album or mood
    Place,
    /// the song playing now: covers and words
    Now,
    Stats,
}

/// Where a playlist lives.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) enum From {
    On(Service),
    /// made in lamp, kept on this PC
    Own,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) struct List {
    pub p: PlaylistSummary,
    pub from: From,
}
/// A page you left, as it was, so Back really goes back.
pub(crate) struct Been {
    page: Page,
    open: Option<Open>,
    spot: Option<find::Spot>,
}
/// The playlist page.
#[derive(Clone)]
pub(crate) struct Open {
    pub list: List,
    pub tracks: Vec<Track>,
    pub loading: bool,
    pub failed: Option<String>,
}

pub(crate) enum Msg {
    /// take the pocket player out, or put it away
    Pocket,
    Hue(hue::Note),
    HueAt(hue::Pair),
    Web(lamp_webplay::Event),
    /// the second page, showing a music video
    Clip(lamp_webplay::Event),
    /// Spotify couldn't start this song: its id and why
    SpTrouble(String, String),
    Sp(lamp_spotify::Event),
    /// how a song goes, before it's heard
    Told(String, lamp_core::shape::Plan),
    /// every beat of a song, and how many seconds of it were known when that was worked out
    Beats(String, lamp_core::grid::Grid, f32),
    Am(lamp_webplay::AppleEvent),
    File(lamp_audio::player::Event),
    Key(media::Key),
    Shelf(lamp_shelf::Event),
    Room(Result<together::Msg, String>),
    Say(String),
    /// a phone on the same network asks
    Phone(phone::Ask, std::sync::mpsc::Sender<serde_json::Value>),
    /// lamp was opened again, with these or with nothing
    Open(Vec<std::path::PathBuf>),
    Tray(tray::Cmd),
    /// a 3D picture is ready
    Frame,
    Tick,
}

pub(crate) enum ArtSlot {
    Loading,
    /// picture, three colours, and the small version that lights the room: true, and kept warm
    Ready(Arc<gpui::RenderImage>, [u32; 3], room::Tiny, room::Tiny),
    Failed,
}

/// Every text box in lamp.
pub(crate) struct Fields {
    pub library: Entity<input::TextInput>,
    pub option: Entity<input::TextInput>,
    pub eq_name: Entity<input::TextInput>,
    pub look_name: Entity<input::TextInput>,
    pub phones: Entity<input::TextInput>,
    pub search: Entity<input::TextInput>,
    /// find a record in the store
    pub shop: Entity<input::TextInput>,
    /// find in the open playlist
    pub within: Entity<input::TextInput>,
    pub filter: Entity<input::TextInput>,
    pub hue_ip: Entity<input::TextInput>,
    pub name: Entity<input::TextInput>,
    pub relay: Entity<input::TextInput>,
    pub code: Entity<input::TextInput>,
    pub list_name: Entity<input::TextInput>,
}

pub(crate) struct Lamp {
    ytm: Arc<YouTubeMusic>,
    msg_tx: async_channel::Sender<Msg>,
    f: Fields,
    focus: FocusHandle,

    // services
    /// where Search looks, and Library unless it's mixed
    source: Service,
    signed_in: bool,
    connect: Option<connect::Connect>,
    yt: connect::YtSignIn,
    spotify: Option<Arc<lamp_spotify::Spotify>>,
    sp_account: Option<lamp_spotify::Account>,
    sp_connecting: bool,
    sp_try: usize,
    sp_error: Option<String>,
    /// Spotify reports the clock only when it changes state; lamp counts from here.
    sp_anchor: Option<(Instant, f64)>,
    apple: Option<Rc<lamp_webplay::ApplePlayer>>,
    _apple_ctx: Option<lamp_webplay::WebContextHolder>,
    apple_pending: bool,
    am_ready: bool,
    am_signed_in: bool,
    am_error: Option<String>,
    /// Apple's sign-in is up and has something to ask
    am_asking: bool,
    am_out: bool,
    /// a song only came as a preview: no subscription, so other services play Apple's songs
    am_taste: bool,
    /// just disconnected: the page takes a moment to agree
    am_left: Option<Instant>,
    /// a song waits for Apple's page
    am_next: bool,
    /// plays songs that are files here, and what your folders have
    files: lamp_audio::player::Player,
    disk: Arc<files::Shelf>,
    disk_busy: bool,
    disk_again: bool,
    /// looking for covers, and songs that have none anywhere
    dressing: bool,
    undressed: std::collections::HashSet<String>,
    player: Option<Rc<lamp_webplay::YtmWebPlayer>>,
    _web_ctx: Option<lamp_webplay::WebContextHolder>,
    web_wanted: bool,
    /// the page is being made right now
    web_making: bool,
    /// the page is on screen (video or sign-in)
    web_out: bool,
    preview_making: bool,
    /// already asked for a YouTube sign-in because a song needed it
    asked: bool,
    /// bring lamp to the front on the next redraw
    want_front: bool,
    /// a song waiting for the page to exist
    web_next: Option<String>,
    web_signed_in: Option<bool>,
    /// "none" / "song" / "video" from the page's Song/Video switch
    av: String,
    /// After flipping Song/Video the page plays a different video id for the same song.
    video_shown: bool,
    video_bounds: Rc<Cell<Bounds<Pixels>>>,
    /// all the room there is for it
    film_room: Rc<Cell<Bounds<Pixels>>>,

    // what's on the pages
    page: Page,
    back: Vec<Been>,
    /// where "back" came from
    ahead_of: Vec<Been>,
    /// the settings are up, since then
    setting: Option<Instant>,
    glide: glide::Gliding,
    home: Option<Arc<Home>>,
    home_error: Option<String>,
    lib: library::Lively,
    samples: samples::Samples,
    liked: Vec<Track>,
    /// the same, as each service has it
    liked_on: Vec<(Service, Vec<Track>)>,
    liked_keys: std::collections::HashSet<String>,
    favs: store::Favs,
    /// songs you didn't want just now: up next leaves them out
    skipped: Vec<String>,
    lists: Vec<List>,
    own: Vec<store::OwnList>,
    library_key: String,
    library_loading: bool,
    library_error: Option<String>,
    open: Option<Open>,
    bringing: Option<(usize, usize)>,
    pub(crate) spot: Option<find::Spot>,
    pub(crate) find: find::Search,
    pub(crate) clip: clip::Clip,
    pub(crate) mov: moving::Moving,
    /// how it looked before surprises
    before: Option<settings::Look>,
    /// and when this song started
    worn: Option<settings::Look>,
    clip_out: bool,
    /// parts without music in the video that's playing as a song: which one, from and to
    talk: (String, Vec<(f64, f64)>),
    /// take the keyboard away from the text box on the next redraw
    pub(crate) blur: bool,
    lists_state: RefCell<HashMap<&'static str, (gpui::ListState, usize)>>,
    stats: Option<store::Stats>,
    stats_year: bool,
    plays_dirty: bool,
    /// a part of the settings page to scroll to
    jump: Option<&'static str>,
    set_scroll: ScrollHandle,
    /// what the settings were last searched for
    set_q: String,
    /// the part of settings that was picked at the top
    set_at: Option<usize>,
    /// the library's search box is open
    lib_find: bool,
    pub(crate) snd: hear::Hearing,
    side: Option<view::Side>,
    menu: Option<view::Menu>,
    toasts: Vec<(SharedString, Instant)>,
    /// an update is going in: lamp restarts in a moment
    updating: bool,
    /// a song from before an update, waiting for play: where it was
    parked: Option<f64>,
    /// lamp's window is the one in front
    front: bool,

    // playing
    queue: Queue,
    past: Vec<Track>,
    shuffled: bool,
    /// the YouTube Music id standing in for a song its own service can't play
    alt: Option<String>,
    /// an advert is playing before the song: seconds left
    pub(crate) ad: Option<f64>,
    /// the song a player has lined up after this one
    ahead: Option<String>,
    /// tries at getting this song started
    tries: u8,
    started: Instant,
    found: HashMap<String, String>,
    fetching_mix: bool,
    /// the song the last mix was made from
    mix_seed: String,
    pos: f64,
    /// the song's clock, see steady.rs
    steady: std::cell::RefCell<steady::Steady>,
    dur: f64,
    playing: bool,
    loading: bool,
    player_error: Option<String>,
    volume: f64,
    unmute_to: f64,
    heard: f64,
    heard_track: Option<Track>,
    sleep: player::Sleep,
    lyrics: Option<(String, lyrics::Lyrics)>,
    /// what the small letters under the lyrics were last looked up for
    under_is: String,
    media: Option<media::MediaKeys>,
    room: Option<together::Room>,
    room_seek: Option<f64>,

    // light
    art: HashMap<String, ArtSlot>,
    polaroids: HashMap<String, Option<(Arc<gpui::RenderImage>, f32, f32)>>,
    accent: u32,
    /// how much room a page has, sideways
    wide: f32,
    palette: [u32; 3],
    /// what the lamps were last told about the song
    hue_knows: String,
    /// connecting to a bridge: how far that is, and the way to call it off
    hue_pair: Option<(hue::Pair, Arc<std::sync::atomic::AtomicBool>)>,
    hue_areas: Vec<(String, String)>,
    /// it wasn't found: then you can say where it is
    hue_lost: bool,
    /// signing in with Hue works; None until somebody asked
    hue_signs: Option<bool>,
    level: Option<f32>,
    level_at: Instant,
    beats: u32,
    pulse: f32,

    // 3D
    pub(crate) sh: shelf::ShelfPage,
    pub(crate) sing: sing::Singing,
    /// the video is behind lamp, and lamp is drawn over it
    pub(crate) film_top: bool,
    /// since when there has been a picture behind lamp to look through at
    pub(crate) film_since: Option<Instant>,
    pub(crate) st: stage::StagePage,
    pub(crate) im: immerse::Immersive,
    /// a second hidden player, for snippets, so the song you're playing keeps its place
    preview: Option<Rc<lamp_webplay::YtmWebPlayer>>,
    _preview_ctx: Option<lamp_webplay::WebContextHolder>,
    preview_rec: Option<usize>,
    preview_level: (f64, f64),
    preview_at: Instant,
    duck_sent: f64,

    // the rest
    settings: settings::Settings,
    save_soon: bool,
    discord: std::sync::mpsc::Sender<discord::Cmd>,
    hue: std::sync::mpsc::Sender<hue::Cmd>,
    pub(crate) rgb: std::sync::mpsc::Sender<rgb::Cmd>,
    island: Option<WindowHandle<island::Island>>,
    /// it wants the music video, and the newest picture of it, numbered
    pocket_film: bool,
    pocket_still: (u64, Option<Arc<str>>),
    /// lamp's own window
    shell: Option<gpui::AnyWindowHandle>,
    float: Option<WindowHandle<float::Float>>,
    phone: Option<phone::Remote>,
    /// the visuals were asked for from somewhere without a window
    want_visuals: bool,
    seek_bounds: Rc<Cell<Bounds<Pixels>>>,
    vol_bounds: Rc<Cell<Bounds<Pixels>>>,
    /// when the queue was last kept for next time
    kept: Instant,
    /// how fast songs play and how much of a room they ring in; back to normal when lamp closes
    warp: (f32, f32),
    /// how loud the singer is, 0..1
    singer: f32,
    warp_bounds: [Rc<Cell<Bounds<Pixels>>>; 5],
    pub(crate) tuning: tune::Tuning,
    taskbar: Option<Rc<lamp_win::Taskbar>>,
    on_taskbar: (bool, bool),
    /// the screen is kept on
    awake: bool,
    /// looking for an update because you asked
    pub(crate) looking_up: bool,
    /// how wide the music video is for its height
    film_shape: f32,
    seek_hover: Option<f64>,
    dragging: Option<view::Knob>,
    /// a sideways row in the hand, and the one still rolling
    pull: Option<desk::Pull>,
    rolls: usize,
    opened_at: Instant,
    want_full: bool,
    /// the button on the video was pressed
    grow: bool,
    /// a side button pressed over a page: back, or forward
    thumb: Option<bool>,
    /// how far each sideways row has been scrolled
    strips: RefCell<HashMap<SharedString, ScrollHandle>>,
    /// what each service puts on Home for you
    feed: home::FeedState,
    /// when each cover was last on screen, so the oldest can go
    art_seen: HashMap<String, Instant>,
}

/// Previous, play and next under lamp's picture on the taskbar. Windows is asked for them outside of anything lamp is in
/// the middle of: it may want an answer from lamp's window meanwhile.
fn taskbar(window: &Window, tx: async_channel::Sender<Msg>, cx: &mut Context<Lamp>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(RawWindowHandle::Win32(h)) = HasWindowHandle::window_handle(window).map(|h| h.as_raw()) else { return };
    let h = h.hwnd.get();
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(Duration::from_millis(900)).await;
        let icons = ["prev", "play", "pause", "next"].map(|n| {
            let mut c = lamp_shelf::canvas::Canvas::new(32., 32., 1.);
            if let Some((b, v)) = icons::shapes(n) {
                c.icon(&b, v, 3., 3., 26., 0xffffff, 1.);
            }
            (c.rgba(), 32)
        });
        let bar = lamp_win::Taskbar::new(h, icons, move |b| {
            let _ = tx.try_send(Msg::Key(match b {
                lamp_win::Button::Previous => media::Key::Previous,
                lamp_win::Button::Toggle => media::Key::Toggle,
                lamp_win::Button::Next => media::Key::Next,
            }));
        });
        match bar {
            Ok(b) => {
                let b = Rc::new(b);
                let _ = this.update(cx, |l, cx| {
                    l.taskbar = Some(b);
                    l.tell_taskbar(cx);
                });
            }
            Err(e) => tracing::warn!("no buttons on the taskbar: {e:#}"),
        }
    })
    .detach();
}

impl Lamp {
    pub(crate) fn tell_taskbar(&mut self, cx: &mut Context<Self>) {
        let now = (self.playing, !self.queue.is_empty());
        if let Some(b) = self.taskbar.clone().filter(|_| self.on_taskbar != now) {
            self.on_taskbar = now;
            cx.spawn(async move |_, _| b.playing(now.0, now.1)).detach();
        }
    }
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let storage = YouTubeMusic::default_storage_dir();
        let ytm = Arc::new(YouTubeMusic::new(Some(&storage)).expect("starting YouTube Music"));
        let settings = settings::Settings::load();

        let (tx, rx) = async_channel::unbounded::<Msg>();
        let key_tx = tx.clone();
        let media = media::MediaKeys::new(window, move |k| {
            let _ = key_tx.try_send(Msg::Key(k));
        });
        cx.spawn(async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                if this.update(cx, |this, cx| this.on_msg(msg, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        // twice a second: Spotify's clock, the sleep timer, settings waiting to be saved
        let tick_tx = tx.clone();
        let ex = cx.background_executor().clone();
        cx.background_executor()
            .spawn(async move {
                loop {
                    ex.timer(Duration::from_millis(500)).await;
                    if tick_tx.send(Msg::Tick).await.is_err() {
                        break;
                    }
                }
            })
            .detach();

        let discord = discord::start();
        if settings.discord_on {
            let _ = discord.send(discord::Cmd::App(discord::APP.into()));
        }
        let say = tx.clone();
        let rgb = rgb::start(move |s| {
            let _ = say.try_send(Msg::Say(s));
        });
        if settings.rgb_on {
            let _ = rgb.send(rgb::Cmd::On(true));
        }
        let say = tx.clone();
        let hue = hue::start(rgb.clone(), move |n| {
            let _ = say.try_send(Msg::Hue(n));
        });
        let _ = hue.send(hue::Cmd::Bright(settings.hue_bright as f32 / 100.));
        if settings.hue_on && !settings.hue.user.is_empty() {
            let _ = hue.send(hue::Cmd::Link(Some(settings.hue.clone())));
        }
        // the next lamp to be opened comes here instead
        let door = tx.clone();
        solo::stay(move |l| {
            // asked to do something from the taskbar, not to come to the front
            if let Some(d) = l.first().and_then(|p| p.to_str()).and_then(|p| p.strip_prefix("--do=")) {
                let _ = door.try_send(match d {
                    "toggle" => Msg::Key(media::Key::Toggle),
                    "next" => Msg::Key(media::Key::Next),
                    "previous" => Msg::Key(media::Key::Previous),
                    "pocket" => Msg::Pocket,
                    "quit" => Msg::Tray(tray::Cmd::Quit),
                    _ => return,
                });
                return;
            }
            tray::show();
            let _ = door.try_send(Msg::Open(l));
        });
        let mine = solo::asked();
        if !mine.is_empty() {
            let _ = tx.try_send(Msg::Open(mine));
        }
        tray::know(window);
        self::taskbar(window, tx.clone(), cx);
        let tray_tx = tx.clone();
        tray::start(move |c| {
            let _ = tray_tx.try_send(Msg::Tray(c));
        });

        let mut field = |hint: &str, text: &str| cx.new(|cx| input::TextInput::new(hint, text, cx));
        let f = Fields {
            search: field("search songs, artists, albums", ""),
            shop: field("find a record", ""),
            within: field("find in this playlist", ""),
            filter: field("find in liked songs", ""),
            hue_ip: field("192.168.1.20", ""),
            name: field("your name", &settings.name),
            relay: field(together::RELAY, &settings.relay),
            code: field("paste a room code", ""),
            list_name: field("name it", ""),
            library: field("find in your library", ""),
            option: field("find a setting", ""),
            eq_name: field("name your own", ""),
            look_name: field("name this look", ""),
            phones: field("your headphones", ""),
        };
        Self::wire_fields(&f, cx);

        let source = match settings.source.as_str() {
            "spotify" if settings.spotify_linked => Service::Spotify,
            "apple" => Service::AppleMusic,
            _ => Service::YouTubeMusic,
        };
        let sp_tx = tx.clone();
        let spotify = Some(Arc::new(lamp_spotify::Spotify::new(&lamp_spotify::Spotify::default_dir(), move |e| {
            let _ = sp_tx.try_send(Msg::Sp(e));
        })));
        let file_tx = tx.clone();
        let files = lamp_audio::player::Player::new(move |e| {
            let _ = file_tx.try_send(Msg::File(e));
        });
        let now = Instant::now();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut me = Self {
            ytm,
            msg_tx: tx,
            f,
            focus,
            source,
            signed_in: settings.yt_linked,
            connect: (!settings.welcomed && !settings.yt_linked && !settings.spotify_linked && !settings.apple_linked).then_some(connect::Connect::Pick),
            yt: Default::default(),
            spotify,
            sp_account: None,
            sp_connecting: false,
            sp_try: 0,
            sp_error: None,
            sp_anchor: None,
            files,
            disk: Default::default(),
            disk_busy: false,
            disk_again: false,
            dressing: false,
            undressed: Default::default(),
            apple: None,
            _apple_ctx: None,
            // Apple's page only starts if you're using Apple Music
            apple_pending: settings.apple_linked && (settings.mixed || source == Service::AppleMusic),
            am_ready: false,
            am_signed_in: false,
            am_error: None,
            am_asking: false,
            am_out: false,
            am_taste: false,
            am_left: None,
            am_next: false,
            player: None,
            _web_ctx: None,
            web_wanted: false,
            web_making: false,
            web_out: false,
            preview_making: false,
            asked: false,
            want_front: false,
            web_next: None,
            web_signed_in: None,
            av: "none".into(),
            video_shown: false,
            video_bounds: Rc::default(),
            film_room: Rc::default(),
            page: Page::Home,
            back: Vec::new(),
            ahead_of: Vec::new(),
            setting: None,
            glide: Default::default(),
            home: None,
            home_error: None,
            lib: Default::default(),
            samples: Default::default(),
            liked: Vec::new(),
            liked_on: Vec::new(),
            liked_keys: Default::default(),
            favs: store::favs(),
            skipped: Vec::new(),
            lists: Vec::new(),
            own: store::own_lists(),
            library_key: String::new(),
            library_loading: false,
            library_error: None,
            open: None,
            bringing: None,
            spot: None,
            find: Default::default(),
            clip: Default::default(),
            mov: Default::default(),
            before: None,
            worn: None,
            clip_out: false,
            talk: Default::default(),
            blur: false,
            lists_state: Default::default(),
            stats: None,
            stats_year: true,
            plays_dirty: true,
            jump: None,
            set_at: None,
            set_scroll: ScrollHandle::new(),
            set_q: String::new(),
            lib_find: false,
            snd: Default::default(),
            side: None,
            menu: None,
            toasts: Vec::new(),
            updating: false,
            parked: None,
            front: true,
            queue: Queue::default(),
            past: Vec::new(),
            shuffled: false,
            alt: None,
            ad: None,
            ahead: None,
            tries: 0,
            started: now,
            found: HashMap::new(),
            fetching_mix: false,
            mix_seed: String::new(),
            pos: 0.,
            steady: Default::default(),
            dur: 0.,
            playing: false,
            loading: false,
            player_error: None,
            volume: settings.volume,
            unmute_to: 0.,
            heard: 0.,
            heard_track: None,
            sleep: player::Sleep::Off,
            lyrics: None,
            under_is: String::new(),
            media,
            room: None,
            room_seek: None,
            art: HashMap::new(),
            polaroids: HashMap::new(),
            accent: theme::ACCENT,
            wide: 1000.,
            palette: [0xffb86b, 0xff7a5c, 0x9b6bff],
            hue_knows: String::new(),
            hue_pair: None,
            hue_areas: vec![],
            hue_lost: false,
            hue_signs: None,
            level: None,
            level_at: now,
            beats: 0,
            pulse: 0.,
            sh: shelf::ShelfPage::new(),
            sing: Default::default(),
            film_top: false,
            film_since: None,
            st: stage::StagePage::new(),
            im: immerse::Immersive::new(),
            preview: None,
            _preview_ctx: None,
            preview_rec: None,
            preview_level: (0., 0.),
            preview_at: now,
            duck_sent: 1.,
            settings,
            save_soon: false,
            discord,
            hue,
            rgb,
            island: None,
            pocket_film: false,
            pocket_still: (0, None),
            shell: None,
            float: None,
            phone: None,
            want_visuals: false,
            seek_bounds: Rc::default(),
            vol_bounds: Rc::default(),
            kept: now,
            warp: (1., 0.),
            singer: 1.,
            warp_bounds: Default::default(),
            tuning: Default::default(),
            taskbar: None,
            on_taskbar: (false, false),
            awake: false,
            looking_up: false,
            film_shape: 16. / 9.,
            seek_hover: None,
            dragging: None,
            pull: None,
            rolls: 0,
            opened_at: now,
            want_full: false,
            grow: false,
            thumb: None,
            strips: Default::default(),
            feed: Default::default(),
            art_seen: HashMap::new(),
        };
        if !me.settings.country.is_empty() {
            me.ytm.set_country(&me.settings.country);
        }
        me.load_home(cx);
        me.load_library(cx);
        me.wake_spotify(false, cx);
        me.wake_files(cx);
        if source == Service::AppleMusic {
            me.apple_pending = true;
        }
        // your library waits for the page's sign-in, so then it can't start too soon
        let warm = Duration::from_millis(if me.settings.yt_linked { 400 } else { 3000 });
        rt().spawn_blocking(|| store::tidy(400 * 1024 * 1024));
        me.unpark();
        me.new_space(cx);
        me.keep_up_to_date(cx);
        // the hidden player page warms up once the window has settled, so the first song starts quickly
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(warm).await;
            let _ = this.update(cx, |this, cx| {
                this.web_wanted = true;
                cx.notify();
            });
        })
        .detach();
        if me.settings.island_on {
            me.toggle_island(cx);
            me.settings.island_on = true;
        }
        if me.settings.phone_on {
            me.use_phone(true, cx);
        }
        if !me.settings.float.is_empty() {
            let at = me.settings.float.clone();
            me.float_words(&at, cx);
        }
        me
    }

    /// Look for a newer lamp now and then, put it in place, and start it when nobody would notice.
    fn keep_up_to_date(&mut self, cx: &mut Context<Self>) {
        if update::build() == 0 {
            return;
        }
        cx.spawn(async move |this, cx| {
            let mut looked: Option<Instant> = None;
            loop {
                if looked.is_none_or(|t| t.elapsed() > Duration::from_secs(600)) {
                    let first = looked.replace(Instant::now()).is_none();
                    if let Ok(Some(n)) = rt().spawn_blocking(update::check).await {
                        // just opened and not in use yet: do it now, before you start anything
                        let Ok(now) = this.update(cx, |l, cx| {
                            l.updating = first && !update::start_hidden() && l.opened_at.elapsed() < Duration::from_secs(8) && l.queue.is_empty() && l.page == Page::Home && !matches!(l.connect, Some(connect::Connect::With(_)));
                            cx.notify();
                            l.updating
                        }) else {
                            return;
                        };
                        tracing::info!("lamp {} is out, this is {}", n.build, update::build());
                        let got = rt().spawn_blocking(move || update::fetch(&n)).await.map_err(anyhow::Error::from).and_then(|r| r);
                        let done = match got {
                            Ok(()) if now => this.update(cx, |l, cx| l.restart_updated(false, cx)).unwrap_or(false),
                            Ok(()) => false,
                            Err(e) => {
                                tracing::warn!("the update didn't go in, trying again later: {e:#}");
                                false
                            }
                        };
                        if done {
                            return;
                        }
                        let _ = this.update(cx, |l, cx| {
                            l.updating = false;
                            cx.notify();
                        });
                    }
                }
                cx.background_executor().timer(Duration::from_secs(20)).await;
                let Ok(done) = this.update(cx, |l, cx| {
                    let quiet = update::ready() && !l.playing && !l.loading && l.connect.is_none() && l.room.is_none();
                    // in the tray, or left open and in front with nobody at the PC. Never over something else.
                    let hidden = tray::hidden() && l.island.is_none();
                    let away = !tray::hidden() && l.front && update::untouched() > 180;
                    quiet && (hidden || away) && l.restart_updated(hidden, cx)
                }) else {
                    return;
                };
                if done {
                    return;
                }
            }
        })
        .detach();
    }

    /// Asked for: look now, fetch it, and offer to start it.
    pub(crate) fn look_for_update(&mut self, cx: &mut Context<Self>) {
        if update::ready() {
            self.restart_updated(false, cx);
            return;
        }
        if std::mem::replace(&mut self.looking_up, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let got = rt().spawn_blocking(|| update::check().map(|n| update::fetch(&n).map(|_| n.build))).await;
            let _ = this.update(cx, |l, cx| {
                l.looking_up = false;
                match got {
                    Ok(Some(Ok(n))) => l.toast(&format!("build {n} is here"), cx),
                    Ok(Some(Err(e))) => l.toast(&format!("it didn't arrive: {e:#}"), cx),
                    _ => l.toast("this is the newest one", cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn restart_updated(&mut self, hidden: bool, cx: &mut Context<Self>) -> bool {
        self.settings.save();
        self.remember();
        match update::restart(hidden) {
            Ok(()) => {
                cx.quit();
                true
            }
            Err(e) => {
                tracing::warn!("the new lamp didn't start: {e:#}");
                false
            }
        }
    }

    /// Keep the queue for next time: the songs around the one that's on, and where it was.
    pub(crate) fn remember(&mut self) {
        self.kept = Instant::now();
        // a friend's music isn't yours to come back to
        if self.queue.is_empty() || self.room.as_ref().is_some_and(|r| !r.hosting) {
            return;
        }
        let i = self.queue.current_index().unwrap_or(0);
        let from = i.saturating_sub(40);
        let tracks: Vec<&Track> = self.queue.tracks().iter().skip(from).take(340).collect();
        store::put("session", "parked", &(tracks, Some(i - from), self.clock(), self.dur));
    }

    /// The queue from last time, paused where it was.
    fn unpark(&mut self) {
        let Some((tracks, i, pos, dur)) = store::get::<(Vec<Track>, Option<usize>, f64, f64)>("session", "parked", 24 * 60) else { return };
        let Some(i) = i.filter(|i| *i < tracks.len()) else { return };
        let repeat = self.queue.repeat;
        self.queue = Queue::new(tracks);
        self.queue.repeat = repeat;
        self.queue.jump(i);
        (self.pos, self.dur, self.parked) = (pos, dur, Some(pos));
        self.steady.get_mut().put(pos, true);
    }

    /// Home can show a thousand covers: the ones nobody has seen for a while make room.
    fn thin_art(&mut self, cx: &mut Context<Self>) {
        if self.art.len() < 700 {
            return;
        }
        let keep: Vec<String> = self.queue.current().and_then(|t| t.artwork.clone()).into_iter().collect();
        let mut old: Vec<(Instant, String)> = self.art.keys().filter(|k| !keep.iter().any(|u| k.ends_with(u))).map(|k| (self.art_seen.get(k).copied().unwrap_or(self.opened_at), k.clone())).filter(|x| x.0.elapsed().as_secs() > 20).collect();
        old.sort();
        let mut gone = Vec::new();
        for (_, k) in old.into_iter().take(300) {
            self.art_seen.remove(&k);
            if let Some(ArtSlot::Ready(i, ..)) = self.art.remove(&k) {
                gone.push(i);
            }
        }
        // the graphics card's copies too, once the window is done drawing
        cx.defer(move |cx| gone.into_iter().for_each(|i| cx.drop_image(i, None)));
    }

    /// Fetch a cover at a size, unless it's here or on its way. Returns it if it's ready.
    pub(crate) fn cover(&mut self, url: Option<&String>, px: u32, cx: &mut Context<Self>) -> Option<Arc<gpui::RenderImage>> {
        let url = url?;
        let key = format!("{px} {url}");
        match self.art_seen.get_mut(&key) {
            Some(t) => *t = Instant::now(),
            None => drop(self.art_seen.insert(key.clone(), Instant::now())),
        }
        match self.art.get(&key) {
            Some(ArtSlot::Ready(i, ..)) => return Some(i.clone()),
            Some(_) => return None,
            None => {}
        }
        self.thin_art(cx);
        self.art.insert(key.clone(), ArtSlot::Loading);
        let u = url.clone();
        let job = rt().spawn_blocking(move || art::load(&u, px));
        cx.spawn(async move |this, cx| {
            let res = job.await;
            let _ = this.update(cx, |this, cx| {
                this.art.insert(
                    key,
                    match res {
                        Ok(Ok(a)) => ArtSlot::Ready(a.image, a.palette, a.tiny, a.warm),
                        _ => ArtSlot::Failed,
                    },
                );
                this.refresh_light();
                cx.notify();
            });
        })
        .detach();
        None
    }

    /// The song's cover decides the colours of everything.
    pub(crate) fn now_art(&self) -> Option<(&Arc<gpui::RenderImage>, [u32; 3], &room::Tiny, &room::Tiny)> {
        let u = self.queue.current()?.artwork.as_ref()?;
        match self.art.get(&format!("{} {u}", view::BIG)) {
            Some(ArtSlot::Ready(i, p, t, w)) => Some((i, *p, t, w)),
            _ => None,
        }
    }
    pub(crate) fn refresh_light(&mut self) {
        if let Some(p) = self.now_art().map(|a| a.1) {
            // the lamps in the room get the cover's true colours (see `light_song`); the screen only if you like it that way
            if self.settings.rgb_on {
                let _ = self.rgb.send(rgb::Cmd::Colours(p));
            }
            let p = match self.settings.room.as_str() {
                "cover" => p,
                "plain" => [theme::ACCENT; 3],
                _ => p.map(room::warm_hex),
            };
            if p != self.palette {
                self.palette = p;
            }
        }
    }

    /// Remember this page before another takes its place.
    fn here(&self) -> Been {
        let (page, open, spot) = (self.page, &self.open, &self.spot);
        Been { page, open: open.clone().filter(|_| page == Page::Playlist), spot: spot.clone().filter(|_| page == Page::Place) }
    }
    pub(crate) fn leave(&mut self) {
        self.setting = None;
        self.ahead_of.clear();
        self.back.push(self.here());
        if self.back.len() > 30 {
            self.back.remove(0);
        }
    }
    pub(crate) fn go(&mut self, p: Page, cx: &mut Context<Self>) {
        self.leave_immersive();
        self.setting = None;
        if self.page != p {
            self.leave();
            self.page = p;
        } else if p == Page::Home {
            self.feed.top();
        }
        self.menu = None;
        if p == Page::Home && self.feed.stale() {
            self.load_home(cx);
        }
        cx.notify();
    }
    fn be(&mut self, b: Been, cx: &mut Context<Self>) {
        self.page = b.page;
        self.open = b.open.or(self.open.take());
        self.spot = b.spot.or(self.spot.take());
        self.menu = None;
        cx.notify();
    }
    pub(crate) fn go_back(&mut self, cx: &mut Context<Self>) {
        if let Some(b) = self.back.pop() {
            self.ahead_of.push(self.here());
            self.be(b, cx);
        }
    }
    pub(crate) fn go_on(&mut self, cx: &mut Context<Self>) {
        if let Some(b) = self.ahead_of.pop() {
            self.back.push(self.here());
            self.be(b, cx);
        }
    }
    /// The mouse's side buttons: back closes whatever is on top first.
    pub(crate) fn side_button(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if on {
            if self.setting.is_none() && self.connect.is_none() && !self.im.on {
                self.go_on(cx);
            }
        } else if self.menu.take().is_some() || self.setting.take().is_some() {
        } else if self.connect.is_some() {
            self.close_connect(cx);
        } else if self.im.finding {
            self.explore(false, window, cx);
        } else if self.im.on {
            if self.any_open() { self.close_all(cx) } else { self.leave_immersive() }
        } else if self.page == Page::Records && self.put_back() {
        } else {
            self.go_back(cx);
        }
        cx.notify();
    }
    /// The settings, over whatever is on; at one part of them, or put away again.
    pub(crate) fn open_settings(&mut self, part: Option<&'static str>, cx: &mut Context<Self>) {
        self.menu = None;
        if part.is_none() && self.setting.take().is_some() {
            return cx.notify();
        }
        self.jump = part.or(self.jump);
        self.setting = Some(Instant::now());
        cx.notify();
    }

    pub(crate) fn toast(&mut self, s: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.toasts.push((s.into(), Instant::now()));
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(3600)).await;
            let _ = this.update(cx, |this, cx| {
                this.toasts.retain(|t| t.1.elapsed() < Duration::from_millis(3500));
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn on_msg(&mut self, msg: Msg, cx: &mut Context<Self>) {
        let voice = self.voice();
        match msg {
            // no redraw here: the light picks this up on its own beat
            Msg::Web(lamp_webplay::Event::Levels { e, b, s, w, p, l }) if voice == Some(Service::YouTubeMusic) => self.on_levels(e, b, &s, &w, p, l),
            Msg::Web(lamp_webplay::Event::Levels { .. }) => {}
            Msg::Web(lamp_webplay::Event::Last { rate, t, pcm }) | Msg::Am(lamp_webplay::AppleEvent::Last { rate, t, pcm }) => self.echo_page(rate, t, pcm),
            Msg::Web(lamp_webplay::Event::Ahead { id, at, s, n, f }) => {
                if voice == Some(Service::YouTubeMusic) && id.is_some() && id.as_deref() == self.alt.as_deref().or(self.queue.current().map(|t| t.id.as_str())) {
                    self.hear_ahead(at, &s, n, &f);
                }
            }
            Msg::Web(lamp_webplay::Event::Want { id }) => {
                if let (Some(p), Some(s)) = (&self.player, self.snd.space.as_ref().filter(|s| s.id == id)) {
                    let _ = p.space_is(id, &s.wav, s.gain);
                }
            }
            Msg::Web(lamp_webplay::Event::Frame { j }) | Msg::Clip(lamp_webplay::Event::Frame { j }) => return self.film_came(j, cx),
            Msg::Web(lamp_webplay::Event::Thumb { on }) | Msg::Clip(lamp_webplay::Event::Thumb { on }) => self.thumb = Some(on),
            Msg::Web(lamp_webplay::Event::Grow) | Msg::Clip(lamp_webplay::Event::Grow) => self.grow = true,
            Msg::Web(lamp_webplay::Event::Sharp { id, tall, want, best }) | Msg::Clip(lamp_webplay::Event::Sharp { id, tall, want, best }) => tracing::info!("the video {} is {tall} lines tall, asked for {want}, YouTube has {best}", id.unwrap_or_default()),
            Msg::Web(lamp_webplay::Event::Shape { a, .. }) => self.shape_film(true, a, cx),
            Msg::Clip(lamp_webplay::Event::Shape { a, .. }) => self.shape_film(false, a, cx),
            Msg::Web(lamp_webplay::Event::At(at)) => self.page_at(at, cx),
            Msg::Web(lamp_webplay::Event::Time { signed_in, photo, gl, .. }) if voice != Some(Service::YouTubeMusic) => {
                self.page_country(gl, cx);
                self.page_account(signed_in, photo, cx)
            }
            Msg::Web(lamp_webplay::Event::Ended { .. }) if voice != Some(Service::YouTubeMusic) => {}
            Msg::Web(lamp_webplay::Event::Time { id, pos, dur, playing, ready, av, signed_in, photo, ad, gl }) => {
                self.page_country(gl, cx);
                self.page_account(signed_in, photo, cx);
                if self.connect == Some(connect::Connect::With(Service::YouTubeMusic)) {
                    return; // the page is busy signing in
                }
                // a report from a page that's already been replaced 
                let want = self.alt.as_deref().or(self.queue.current().map(|t| t.id.as_str()));
                if id.is_some() && id.as_deref() != want {
                    return;
                }
                self.av = av;
                if ad {
                    // the advert's clock says nothing about the song
                    if self.ad.is_none() {
                        tracing::info!("an advert before the song");
                    }
                    self.ad = Some((dur - pos).max(0.));
                    self.report(self.pos, playing, cx);
                    return;
                }
                if self.ad.take().is_some() {
                    self.state_changed();
                }
                if ready && self.loading {
                    self.loading = false;
                    tracing::info!("started after {} ms", self.started.elapsed().as_millis());
                    self.send_volume(self.volume);
                    if let Some(s) = self.room_seek.take() {
                        self.seek(s);
                    }
                }
                if dur > 0. {
                    self.dur = dur;
                }
                if let Some(to) = clip::past_talk(pos, &self.talk.1).filter(|_| playing && self.talk.0 == id.as_deref().unwrap_or_default()) {
                    tracing::info!("no music from {pos:.0}s to {to:.0}s");
                    if dur > 0. && to > dur - 2. {
                        return self.next(true, cx);
                    }
                    self.seek(to);
                    self.hear(to);
                    return cx.notify();
                }
                self.report(pos, playing, cx);
            }
            Msg::Web(lamp_webplay::Event::Ended { id }) => {
                let want = self.alt.as_deref().or(self.queue.current().map(|t| t.id.as_str()));
                if id.as_deref() == want {
                    self.next(true, cx);
                }
            }
            Msg::Web(lamp_webplay::Event::Stuck { id, status, says, more }) => {
                tracing::warn!("{id:?} didn't start: status {status:?}, the page says {says:?} ({more})");
                let want = self.alt.as_deref().or(self.queue.current().map(|t| t.id.as_str()));
                if voice == Some(Service::YouTubeMusic) && self.loading && id.as_deref() == want {
                    self.loading = false;
                    self.player_error = Some(if status.starts_with("LOGIN_REQUIRED") {
                        "YouTube wants you to sign in".into()
                    } else if let Some((_, why)) = status.split_once(": ").filter(|(s, w)| *s != "OK" && !w.is_empty()) {
                        format!("YouTube says: {why}")
                    } else {
                        "YouTube Music didn't start this song. Press play to try again.".into()
                    });
                    // ask once; after that the message by the song is enough
                    if status.starts_with("LOGIN_REQUIRED") && self.connect.is_none() && !std::mem::replace(&mut self.asked, true) {
                        self.yt.resume = Some(0.);
                        self.open_connect(connect::Connect::With(Service::YouTubeMusic), cx);
                    }
                    cx.notify();
                }
            }
            Msg::Web(lamp_webplay::Event::Slow { why }) => tracing::warn!("the page didn't go to the next song by itself: {why}"),
            Msg::Web(lamp_webplay::Event::Page { id, took, way }) => {
                match took {
                    Some(t) => tracing::info!("next song in the same page after {t:.0} ms ({id:?}, way {way})"),
                    None => tracing::info!("the audio page is ready ({id:?})"),
                }
                self.tell_sound(); // every page starts out knowing nothing
            }
            Msg::Am(lamp_webplay::AppleEvent::Levels { e, b, s, w, p, l }) => {
                if voice == Some(Service::AppleMusic) {
                    self.on_levels(e, b, &s, &w, p, l);
                }
            }
            Msg::Am(ev) => {
                match ev {
                    lamp_webplay::AppleEvent::Ready { authorized } => {
                        tracing::info!("Apple Music's page is ready (signed in: {authorized})");
                        self.am_ready = true;
                        if let Some(a) = &self.apple {
                            let _ = a.set_volume(self.volume);
                        }
                        self.tell_sound();
                        self.apple_account(authorized, cx);
                        if std::mem::take(&mut self.am_next) {
                            self.start_current(cx);
                        }
                        if !authorized && self.connect == Some(connect::Connect::With(Service::AppleMusic)) {
                            self.sign_in_apple(cx);
                        }
                    }
                    lamp_webplay::AppleEvent::Failed(e) | lamp_webplay::AppleEvent::Refused(e) => {
                        tracing::warn!("Apple Music: {e}");
                        self.am_asking = false;
                        self.am_error = Some(e);
                        if std::mem::take(&mut self.am_next) {
                            self.start_current(cx);
                        }
                    }
                    lamp_webplay::AppleEvent::Trouble { id, error } => {
                        tracing::warn!("Apple Music couldn't play {id:?}: {error}");
                        let e = error.to_lowercase();
                        let why = if e.contains("restrict") {
                            "explicit songs are off on your Apple account"
                        } else if e.contains("unavail") || e.contains("not found") || e.contains("not_found") {
                            "not on Apple Music here"
                        } else {
                            "Apple Music didn't start it"
                        };
                        self.not_on_apple(id, why, cx);
                    }
                    lamp_webplay::AppleEvent::Levels { .. } | lamp_webplay::AppleEvent::Last { .. } => {}
                    lamp_webplay::AppleEvent::Deaf { restarting } => {
                        tracing::warn!("this PC doesn't let lamp hear Apple's songs");
                        self.snd.apple_deaf = true;
                        if restarting {
                            self.am_ready = false;
                            if voice == Some(Service::AppleMusic) && self.playing {
                                // the same song, from where it was, once the page is back
                                (self.am_next, self.loading, self.room_seek) = (true, true, Some(self.pos));
                            }
                        }
                    }
                    lamp_webplay::AppleEvent::Heard { way, why } => {
                        // a warning only so it's in the log: there's no other way to know how a PC does this
                        if why.is_empty() {
                            tracing::warn!("Apple's songs can be heard here, through {way}");
                            self.snd.apple_deaf = false;
                        } else {
                            tracing::warn!("Apple's songs go through {way} now: {why}");
                        }
                    }
                    lamp_webplay::AppleEvent::Want { id } => {
                        if let (Some(a), Some(s)) = (&self.apple, self.snd.space.as_ref().filter(|s| s.id == id)) {
                            let _ = a.space_is(id, &s.wav, s.gain);
                        }
                    }
                    lamp_webplay::AppleEvent::Note(n) => tracing::info!("Apple Music {n}"),
                    lamp_webplay::AppleEvent::Time { id, preview: true, active, .. } => {
                        if let (Some(a), true) = (&self.apple, voice == Some(Service::AppleMusic)) {
                            let _ = a.pause();
                            tracing::warn!("Apple only gave a preview of {id:?} (subscribed: {active:?})");
                            // without a subscription it's the same for every song; otherwise only this one
                            self.am_taste = active == Some(false);
                            let why = if self.am_taste { "no Apple Music subscription" } else { "Apple only gave a preview" };
                            self.not_on_apple(id, why, cx);
                        }
                    }
                    lamp_webplay::AppleEvent::Time { id, pos, dur, playing, authorized, asking, .. } => {
                        if asking && !self.am_asking {
                            tracing::info!("Apple's sign-in is up");
                        }
                        self.am_asking = asking;
                        self.apple_account(authorized, cx);
                        // reports about the song before this one don't count
                        if voice == Some(Service::AppleMusic) && id.as_ref() == self.queue.current().map(|t| &t.id) && (playing || !self.loading) {
                            if playing && self.loading {
                                self.loading = false;
                                if let Some(s) = self.room_seek.take() {
                                    self.seek(s);
                                }
                            }
                            if dur > 0. {
                                self.dur = dur;
                            }
                            self.report(pos, playing, cx);
                        }
                    }
                    lamp_webplay::AppleEvent::Ended { id, .. } => {
                        if voice == Some(Service::AppleMusic) && id.as_ref() == self.queue.current().map(|t| &t.id) {
                            self.next(true, cx);
                        }
                    }
                }
                cx.notify();
            }
            Msg::Sp(ev) => {
                if voice != Some(Service::Spotify) {
                    return;
                }
                let cur = self.queue.current().map(|t| t.id.clone()).unwrap_or_default();
                match ev {
                    lamp_spotify::Event::Playing { id, pos_ms } if id == cur => {
                        self.loading = false;
                        let pos = pos_ms as f64 / 1000.;
                        self.sp_anchor = Some((Instant::now(), pos));
                        self.report(pos, true, cx);
                        if let Some(s) = self.room_seek.take() {
                            self.seek(s);
                        }
                    }
                    lamp_spotify::Event::Paused { id, pos_ms } if id == cur => {
                        self.sp_anchor = None;
                        self.report(pos_ms as f64 / 1000., false, cx);
                    }
                    lamp_spotify::Event::Position { id, pos_ms } if id == cur => {
                        self.pos = pos_ms as f64 / 1000.;
                        self.steady.get_mut().told(self.pos);
                        if self.playing {
                            self.sp_anchor = Some((Instant::now(), self.pos));
                        }
                    }
                    lamp_spotify::Event::Ended { id } if id == cur => self.next(true, cx),
                    lamp_spotify::Event::Unavailable { id } if id == cur => self.spotify_trouble("Spotify couldn't play it here", cx),
                    _ => {}
                }
                cx.notify();
            }
            Msg::Told(id, p) => self.told(id, p),
            Msg::Beats(id, g, secs) => self.beats_of(id, g, secs),
            Msg::SpTrouble(id, e) => {
                let cur = self.queue.current().map(|t| t.id.clone());
                if voice == Some(Service::Spotify) && cur.as_ref() == Some(&id) {
                    tracing::warn!("Spotify: {e}");
                    self.spotify_trouble("Spotify didn't answer", cx);
                }
            }
            Msg::File(e) => self.on_file(e, cx),
            Msg::Clip(ev) => self.on_clip(ev, cx),
            Msg::Shelf(ev) => self.on_shelf(ev, cx),
            Msg::Room(m) => self.on_room(m, cx),
            Msg::Say(s) => self.toast(s, cx),
            Msg::Hue(n) => self.hue_says(n, cx),
            Msg::HueAt(p) => {
                if let Some(h) = &mut self.hue_pair {
                    h.0 = p;
                    cx.notify();
                }
            }
            Msg::Phone(a, back) => self.on_phone(a, back, cx),
            Msg::Open(l) => {
                self.want_front = true;
                cx.activate(true);
                if !l.is_empty() {
                    self.dropped(&l, cx);
                }
                cx.notify();
            }
            Msg::Frame => cx.notify(),
            Msg::Tray(c) => match c {
                tray::Cmd::Show => cx.activate(true),
                tray::Cmd::Toggle => self.toggle(cx),
                tray::Cmd::Next => self.next(false, cx),
                tray::Cmd::Quit => {
                    self.remember();
                    cx.quit()
                }
            },
            Msg::Tick => {
                self.keep_lit();
                if let (Some((at, from)), Some(Service::Spotify)) = (self.sp_anchor, voice) {
                    let p = from + at.elapsed().as_secs_f64() * self.rate();
                    self.hear(if self.dur > 0. { p.min(self.dur) } else { p });
                    cx.notify();
                }
                if voice == Some(Service::Files) && self.playing && !self.loading {
                    self.hear(self.files.position());
                    cx.notify();
                }
                if self.im.on {
                    cx.notify(); // the clock, and hiding the controls
                }
                if self.playing && self.kept.elapsed().as_secs() > 20 {
                    self.remember();
                }
                self.look_ahead(cx);
                self.tell_taskbar(cx);
                // something to watch: the screen stays on
                let watch = self.playing && !tray::hidden() && (self.im.on || self.watching());
                if watch != self.awake {
                    self.awake = watch;
                    lamp_win::stay_awake(watch);
                }
                self.tell_clip();
                self.run_sleep(cx);
                if self.sleep != player::Sleep::Off {
                    cx.notify();
                }
                if std::mem::take(&mut self.save_soon) {
                    self.settings.save();
                }
                // levels stop arriving when the page can't measure them: go back to breathing
                if self.level.is_some() && self.level_at.elapsed() > Duration::from_secs(2) {
                    self.level = None;
                }
            }
            Msg::Pocket => self.toggle_island(cx),
            Msg::Key(k) => match k {
                media::Key::Toggle => self.toggle(cx),
                media::Key::Play if !self.playing => self.toggle(cx),
                media::Key::Pause if self.playing => self.toggle(cx),
                media::Key::Next => self.next(false, cx),
                media::Key::Previous => self.previous(cx),
                media::Key::To(s) if self.dur > 0. => self.seek(s.clamp(0., self.dur)),
                media::Key::By(s) if self.dur > 0. => self.seek((self.clock() + s).clamp(0., self.dur)),
                _ => {}
            },
        }
    }

    /// A player said where it is.
    fn report(&mut self, pos: f64, playing: bool, cx: &mut Context<Self>) {
        self.hear(pos);
        if self.playing != playing {
            tracing::info!("{} at {pos:.1}s", if playing { "playing" } else { "paused" });
            self.playing = playing;
            self.state_changed();
        }
        cx.notify();
    }

    /// Things that need the window, once per redraw.
    fn before_draw(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shell = Some(window.window_handle());
        self.accent = theme::lit(if self.settings.tone == 0 { self.palette[0] } else { self.settings.tone });
        self.wide = f32::from(window.viewport_size().width) - if self.settings.rail_small { 122. } else { 318. } - if self.side.is_some() { 346. } else { 0. };
        self.listen();
        if let Some(on) = self.thumb.take() {
            self.side_button(on, window, cx);
        }
        if std::mem::take(&mut self.grow) {
            self.size_film(true, window, cx);
        }
        if self.apple_pending {
            self.make_apple(window, cx);
        }
        if self.web_wanted && self.player.is_none() && !self.web_making {
            self.web_wanted = false;
            if let Some(parent) = lamp_webplay::Parent::of(window) {
                self.web_making = true;
                let tx = self.msg_tx.clone();
                // never inside a redraw: see lamp_webplay::Parent
                cx.spawn(async move |this, cx| {
                    let made = lamp_webplay::YtmWebPlayer::new_child(&parent, lamp_webplay::Options { data_dir: YouTubeMusic::default_storage_dir().with_file_name("webview") }, move |ev| {
                        let _ = tx.try_send(Msg::Web(ev));
                    });
                    let _ = this.update(cx, |this, cx| {
                        this.web_making = false;
                        match made {
                            Ok((p, c)) => {
                                tracing::info!("the audio page is made");
                                let _ = p.set_volume(this.volume);
                                this.player = Some(Rc::new(p));
                                this._web_ctx = Some(lamp_webplay::WebContextHolder(c));
                            }
                            Err(e) => {
                                tracing::error!("the audio page didn't start: {e:#}");
                                this.player_error = Some(format!("couldn't start the audio page: {e}"));
                                this.loading = false;
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
        if self.player.is_some() {
            if let (Some(id), Some(p)) = (self.web_next.take(), &self.player) {
                let _ = p.load(&id);
            }
        }
        if let Some(p) = self.player.as_ref().filter(|_| self.yt.open) {
            self.yt.open = false;
            let _ = p.open_sign_in();
        }
        self.place_web(window, cx);
        self.place_apple(window, cx);
        self.run_shelf(window, cx);
        self.make_preview(window, cx);
        self.run_immersive(window);
        self.run_stage(window, cx);
        self.run_moving(window, cx);
        self.run_sing(window);
        self.run_clip(window, cx);
        self.run_kind(cx);
        self.run_film(window, cx);
    }

    /// The web pages are windows of their own, and the last one you clicked in keeps the keyboard until it's taken back.
    pub(crate) fn keyboard_back(&self, window: &Window, cx: &mut Context<Self>) {
        if let Some(parent) = lamp_webplay::Parent::of(window) {
            cx.spawn(async move |_, _| parent.take_keyboard()).detach();
        }
    }

    /// The hidden page shows itself in two places: the video on the Now page, and Google's sign-in.
    fn place_web(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &self.player else { return };
        let video = self.trying_film() || self.watching() && self.queue.current().is_some() && self.own_video() && (self.menu.is_none() && self.setting.is_none() || self.film_top) && self.connect.is_none();
        // Google's page shows while it has something to ask; lamp covers the hops before and after
        let sign = self.connect == Some(connect::Connect::With(Service::YouTubeMusic)) && self.yt.asking();
        if video != self.video_shown {
            let _ = p.video_mode(video);
            self.video_shown = video;
        }
        let b = if sign { self.video_bounds.get() } else { self.film_bounds(window) };
        // (it stands over lamp until lamp is told to draw on top of it)
        let early = video && self.film_under() && !self.film_top;
        if (video && !early && !self.film_moves() || sign) && b.size.width > px(10.) {
            let _ = p.show_at(f32::from(b.origin.x) as f64, f32::from(b.origin.y) as f64, f32::from(b.size.width) as f64, f32::from(b.size.height) as f64);
            if !std::mem::replace(&mut self.web_out, true) && sign {
                let p = p.clone();
                cx.spawn(async move |_, _| p.focus()).detach(); // so you can type your email right away
            }
        } else if self.web_out {
            if !self.may_hide(window, cx) {
                return;
            }
            let Some(p) = &self.player else { return };
            let _ = p.hide();
            self.web_out = false;
            self.keyboard_back(window, cx);
        }
    }

    /// Apple's page shows itself only to sign in.
    fn place_apple(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &self.apple else { return };
        let b = self.video_bounds.get();
        if self.connect == Some(connect::Connect::With(Service::AppleMusic)) && self.am_asking && b.size.width > px(10.) {
            let _ = p.show_at(f32::from(b.origin.x) as f64, f32::from(b.origin.y) as f64, f32::from(b.size.width) as f64, f32::from(b.size.height) as f64);
            if !std::mem::replace(&mut self.am_out, true) {
                let p = p.clone();
                cx.spawn(async move |_, _| p.focus()).detach();
            }
        } else if std::mem::take(&mut self.am_out) {
            let _ = p.hide();
            self.keyboard_back(window, cx);
        }
    }

    pub(crate) fn toggle_island(&mut self, cx: &mut Context<Self>) {
        if let Some(h) = self.island.take() {
            let _ = h.update(cx, |_, window, _| window.remove_window());
            self.settings.island_on = false;
            self.settings.save();
            cx.notify();
            return;
        }
        let lamp = cx.entity();
        let task = island::open(lamp, self.settings.pocket_y, self.settings.pocket_out, cx);
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |this, cx| {
                match r {
                    Ok(h) => {
                        this.island = Some(h);
                        this.settings.island_on = true;
                        this.settings.save();
                    }
                    Err(e) => this.toast(format!("the pocket player couldn't open: {e}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

/// The window itself.
pub(crate) struct Shell {
    pub lamp: Entity<Lamp>,
    wall: Option<Arc<gpui::RenderImage>>,
    fresh: Option<Arc<gpui::RenderImage>>,
    aspect: f32,
    active: bool,
}

impl Shell {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let lamp = cx.new(|cx| Lamp::new(window, cx));
        cx.observe(&lamp, |_, _, cx| cx.notify()).detach();
        cx.observe_window_activation(window, |this, window, cx| {
            this.active = window.is_window_active();
            let front = this.active;
            this.lamp.update(cx, |l, _| {
                l.front = front;
                l.im.keys = Default::default(); // a key let go in another window never comes up here
            });
            cx.notify();
        })
        .detach();
        // remember where the window was
        cx.observe_window_bounds(window, |this, window, cx| {
            let (b, max) = match window.window_bounds() {
                WindowBounds::Windowed(b) => (b, false),
                WindowBounds::Maximized(b) => (b, true),
                WindowBounds::Fullscreen(b) => (b, false),
            };
            this.lamp.update(cx, |l, _| {
                l.settings.window = Some((b.origin.x.into(), b.origin.y.into(), b.size.width.into(), b.size.height.into(), max));
                l.save_soon = true;
            });
        })
        .detach();
        // the light: worked out on a background thread, as often as it needs and no more
        cx.spawn(async move |this, cx| {
            let mut room = room::Room::default();
            let mut last = Instant::now();
            let mut rest = false;
            // what's on the screen now
            let mut shown: Vec<u8> = vec![];
            loop {
                let Ok(inp) = this.update(cx, |s: &mut Shell, cx| {
                    s.lamp.update(cx, |l, _| l.listen());
                    let l = s.lamp.read(cx);
                    let now = l.now_art();
                    let st = &l.settings;
                    // beside its cover, the song's colours are the cover's
                    let own = l.page == Page::Now;
                    (
                        room::Input {
                            art: now.map(|n| if st.room == "cover" || own { n.2.clone() } else { n.3.clone() }),
                            vivid: own && st.room != "plain",
                            palette: l.palette,
                            playing: l.playing,
                            level: l.level,
                            beats: l.beats,
                            wall: st.room != "plain",
                            glow: st.room_glow,
                            aspect: s.aspect,
                        },
                        st.easy,
                        s.active,
                        st.rgb_on,
                    )
                }) else {
                    break;
                };
                let (inp, easy, active, rgb) = inp;
                // asleep: only look for a reason to wake up
                let wait = match (rest && !inp.playing, active, easy) {
                    (true, ..) => 250,
                    (_, false, _) => if rgb { 45 } else { 90 },
                    (_, _, true) => 66,
                    _ => 33,
                };
                cx.background_executor().timer(Duration::from_millis(wait)).await;
                let dt = last.elapsed().as_secs_f32();
                last = Instant::now();
                let (r, was, out) = cx
                    .background_executor()
                    .spawn(async move {
                        let (mut r, mut shown) = (room, shown);
                        let o = r.step(&inp, dt);
                        // a difference nobody can see isn't worth drawing the window again
                        let news = shown.len() != o.wall.len() || shown.iter().zip(&o.wall).any(|(a, b)| a.abs_diff(*b) > 1);
                        let pics = (news && (!o.settled || !rest)).then(|| {
                            shown.clone_from(&o.wall);
                            art::from_bgra(o.wall, room::W as u32, room::H as u32)
                        });
                        (r, shown, (pics, o.pulse, o.settled))
                    })
                    .await;
                (room, shown) = (r, was);
                let (pics, pulse, settled) = out;
                rest = settled;
                let _ = this.update(cx, |s, cx| {
                    s.lamp.update(cx, |l, _| l.pulse = pulse);
                    if let Some(Some(w)) = pics {
                        s.fresh = Some(w);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        Self { lamp, wall: None, fresh: None, aspect: 1.6, active: true }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vp = window.viewport_size();
        // a video behind lamp shows through as far as this is open
        let l = self.lamp.read(cx);
        let (open, dim) = (l.film_open(), if l.im.on { 0. } else { 0.52 });
        self.aspect = (f32::from(vp.width) / f32::from(vp.height).max(1.)).clamp(0.4, 5.);
        if let Some(w) = self.fresh.take() {
            if let Some(old) = self.wall.replace(w) {
                let _ = window.drop_image(old); // frames live in GPU memory until dropped
            }
        }
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .children(clip::stand_in().filter(|_| open > 0.).map(|p| img(p).absolute().size_full().object_fit(gpui::ObjectFit::Cover)))
            .when(open < 1., |d| d.child(div().absolute().size_full().bg(rgba(theme::a(theme::INK, 1. - open)))))
            // as dark as it takes to read what's on it
            .when(open * dim > 0., |d| d.child(div().absolute().size_full().bg(rgba(theme::a(0x000000, open * dim)))))
            .font_family(theme::SANS)
            .text_color(rgb(theme::FG))
            .when_some(self.wall.clone().filter(|_| open < 1.), |d, w| d.child(img(w).opacity(1. - open).absolute().left(gpui::relative(-0.02)).top(gpui::relative(-0.02)).w(gpui::relative(1.04)).h(gpui::relative(1.04)).object_fit(gpui::ObjectFit::Fill)))
            .child(gpui::AnyView::from(self.lamp.clone()).cached(gpui::StyleRefinement::default().absolute().top_0().left_0().size_full()))
    }
}

fn main() {
    if let Some(job) = setup::wanted() {
        crash::watch();
        return setup::run(job);
    }
    // handing over comes before the log is started: it belongs to the lamp that's open
    if let Some(what) = std::env::args_os().skip(1).find(|a| a.to_string_lossy().starts_with("--do=")) {
        if solo::hand_over(&[what.into()]) {
            return;
        }
    }
    if !update::just_updated() && solo::hand_over(&solo::asked()) {
        return;
    }
    crash::watch();
    update::settle_in();
    let hidden = update::start_hidden();
    application().with_assets(icons::Assets).run(move |cx: &mut App| {
        if let Err(e) = cx.text_system().add_fonts(theme::FONTS.iter().map(|f| std::borrow::Cow::Borrowed(*f)).collect()) {
            tracing::warn!("lamp's fonts didn't load: {e:#}");
        }
        input::bind_keys(cx);
        cx.set_app_identity(lamp_win::ID, lamp_win::NAME);
        std::thread::spawn(|| {
            lamp_win::freshen(&setup::version());
            lamp_win::jump_list();
        });
        let saved = settings::Settings::load().window;
        // only go back to the old place if a screen is still there
        let seen = |x: f32, y: f32, w: f32| cx.displays().iter().any(|d| {
            let b = d.bounds();
            b.contains(&gpui::point(px(x + w / 2.), px(y + 20.)))
        });
        let bounds = match saved {
            Some((x, y, w, h, max)) if w >= 900. && h >= 560. && seen(x, y, w) => {
                let b = Bounds { origin: gpui::point(px(x), px(y)), size: size(px(w), px(h)) };
                if max { WindowBounds::Maximized(b) } else { WindowBounds::Windowed(b) }
            }
            _ => WindowBounds::Windowed(Bounds::centered(None, size(px(1360.), px(840.)), cx)),
        };
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(bounds),
                titlebar: Some(TitlebarOptions { title: Some("midnite lamp".into()), appears_transparent: true, traffic_light_position: None }),
                window_background: WindowBackgroundAppearance::Opaque,
                window_decorations: Some(WindowDecorations::Client),
                window_min_size: Some(size(px(960.), px(620.))),
                show: !hidden,
                focus: !update::just_updated(),
                app_id: Some(lamp_win::ID.into()),
                ..Default::default()
            },
            |window, cx| {
                let shell = cx.new(|cx| Shell::new(window, cx));
                let lamp = shell.read(cx).lamp.clone();
                window.on_window_should_close(cx, move |window, cx| {
                    lamp.update(cx, |l, _| l.remember());
                    // "keep playing in the tray": hide instead of closing
                    !(lamp.read(cx).settings.tray && tray::hide(window))
                });
                shell
            },
        );
        cx.spawn(async move |cx| {
            match opened.await {
                Ok(w) if hidden => {
                    // it was in the tray before the update, so that's where it comes back
                    if !w.update(cx, |_, window, _| tray::hide(window)).unwrap_or(false) {
                        let _ = w.update(cx, |_, window, _| window.activate_window());
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    tracing::error!("lamp couldn't open its window: {e:#}");
                    eprintln!("lamp couldn't open its window: {e:#}");
                    let _ = cx.update(|cx| cx.quit());
                }
            }
        })
        .detach();
        // the pocket player is a second window: quit only once lamp's main window is gone
        cx.on_window_closed(|cx, _| {
            if !cx.windows().iter().any(|w| w.downcast::<Shell>().is_some()) {
                cx.quit();
            }
        })
        .detach();
        if !update::just_updated() {
            cx.activate(true);
        }
    });
}
