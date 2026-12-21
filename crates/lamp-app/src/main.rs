//! midnite lamp: the GPUI app.
//!
//! Phase 1: search YouTube Music, play with an endless mix, and control it from a real now-playing bar.
//! Search and the song list come from Rust (rustypipe); the sound comes from a hidden YouTube Music page
//! inside this window (lamp-webplay), because YouTube only hands its streams to its own player.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod media;
mod theme;

use gpui::{
    canvas, div, img, prelude::*, px, relative, rgb, rgba, size, App, Bounds, Context, FocusHandle, Hsla,
    KeyDownEvent, MouseButton, MouseDownEvent, Pixels, SharedString, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowControlArea, WindowDecorations, WindowOptions,
};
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
enum Page {
    Search,
    UpNext,
    Account,
}

enum Msg {
    Web(lamp_webplay::Event),
    Key(media::Key),
}

enum ArtSlot {
    Loading,
    Ready(Arc<gpui::Image>, u32),
    Failed,
}

struct Lamp {
    ytm: Arc<YouTubeMusic>,
    player: Option<lamp_webplay::YtmWebPlayer>,
    _web_ctx: Option<lamp_webplay::WebContextHolder>,
    player_error: Option<String>,
    media: Option<media::MediaKeys>,

    page: Page,
    query: String,
    search_focus: FocusHandle,
    results: Vec<Track>,
    searching: bool,
    search_error: Option<String>,

    queue: Queue,
    /// True while a mix request is out, so we don't ask twice.
    fetching_mix: bool,
    pos: f64,
    dur: f64,
    playing: bool,
    loading: bool,
    volume: f64,

    art: HashMap<String, ArtSlot>,
    accent: u32,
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
        search_focus.focus(window, cx);
        Self {
            ytm,
            player,
            _web_ctx: web_ctx,
            player_error,
            media,
            page: Page::Search,
            query: String::new(),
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
        }
    }

    // ---------- actions ----------

    fn search(&mut self, cx: &mut Context<Self>) {
        let q = self.query.trim().to_string();
        if q.is_empty() {
            return;
        }
        self.searching = true;
        self.search_error = None;
        self.page = Page::Search;
        let ytm = self.ytm.clone();
        let job = rt().spawn(async move { ytm.search_tracks(&q).await });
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
        let ytm = self.ytm.clone();
        let job = rt().spawn(async move { ytm.mix(&seed).await });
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
        self.pos = 0.;
        self.dur = t.duration_ms.map(|ms| ms as f64 / 1000.).unwrap_or(0.);
        if let Some(p) = &self.player {
            if let Err(e) = p.load(&t.id) {
                self.player_error = Some(e.to_string());
            }
        }
        if let Some(u) = t.artwork.clone() {
            self.want_art(u, cx);
        }
        self.refresh_accent();
        if let Some(m) = &mut self.media {
            m.now_playing(&t.title, &t.artist_line(), t.album.as_deref(), t.artwork.as_deref(), Some(self.dur));
        }
        // keep the mix topped up
        let left = self.queue.len() - self.queue.current_index().unwrap_or(0);
        if left < 4 {
            self.fetch_mix(cx);
        }
        cx.notify();
    }

    fn next(&mut self, ended: bool, cx: &mut Context<Self>) {
        if self.queue.advance(ended).is_some() {
            self.start_current(cx);
        } else {
            self.playing = false;
            cx.notify();
        }
    }

    fn previous(&mut self, cx: &mut Context<Self>) {
        if self.pos > 3.0 {
            self.seek(0.0);
        } else if self.queue.back().is_some() {
            self.start_current(cx);
        }
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        let Some(p) = &self.player else { return };
        if self.playing {
            let _ = p.pause();
            self.playing = false;
        } else {
            let _ = p.play();
            self.playing = true;
        }
        if let Some(m) = &mut self.media {
            m.state(self.playing, self.pos);
        }
        cx.notify();
    }

    fn seek(&mut self, secs: f64) {
        if let Some(p) = &self.player {
            let _ = p.seek(secs);
        }
        self.pos = secs;
    }

    fn set_volume(&mut self, v: f64) {
        self.volume = v.clamp(0., 1.);
        if let Some(p) = &self.player {
            let _ = p.set_volume(self.volume);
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
            Msg::Web(lamp_webplay::Event::Time { id, pos, dur, playing, ready, .. }) => {
                // a report from a page that's already been replaced
                if id.is_some() && id.as_deref() != self.queue.current().map(|t| t.id.as_str()) {
                    return;
                }
                if ready {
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
                }
                cx.notify();
            }
            Msg::Web(lamp_webplay::Event::Ended { id }) => {
                if id.as_deref() == self.queue.current().map(|t| t.id.as_str()) {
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

    fn on_search_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let ctrl = k.modifiers.control || k.modifiers.platform;
        match k.key.as_str() {
            "enter" => self.search(cx),
            "backspace" if ctrl => self.query.clear(),
            "backspace" => {
                self.query.pop();
            }
            "escape" => self.query.clear(),
            "v" if ctrl => {
                if let Some(t) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.query.push_str(t.lines().next().unwrap_or(""));
                }
            }
            _ if !ctrl => {
                if let Some(c) = &k.key_char {
                    self.query.push_str(c);
                }
            }
            _ => return,
        }
        cx.notify();
    }

    // ---------- views ----------

    fn title_bar(&self) -> impl IntoElement {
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
                    .child(div().size(px(10.)).rounded_full().bg(rgb(self.accent)))
                    .child(div().text_sm().text_color(rgb(theme::DIM)).child("midnite lamp")),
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
            .child(nav(self, "search", Page::Search, "Search".into(), cx))
            .child(nav(self, "upnext", Page::UpNext, up_next, cx))
            .child(div().h(px(20.)))
            .child(div().px(px(12.)).text_xs().text_color(rgb(theme::DIM)).child("SOURCE"))
            .child(div().px(px(12.)).py(px(6.)).text_sm().text_color(rgb(accent)).child(Service::YouTubeMusic.name()))
            .child(div().px(px(12.)).py(px(6.)).text_sm().text_color(rgb(theme::DIM)).child("Spotify · Phase 3"))
            .child(div().px(px(12.)).py(px(6.)).text_sm().text_color(rgb(theme::DIM)).child("Apple Music · Phase 4"))
            .child(div().flex_1())
            .child(nav(self, "account", Page::Account, "YouTube Music account".into(), cx))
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
            .child(if self.query.is_empty() {
                div().text_color(rgb(theme::DIM)).child("Search songs, artists…")
            } else {
                div()
                    .text_color(rgb(theme::TEXT))
                    .flex()
                    .child(self.query.clone())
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

    fn account_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // The audio page is shown over this area while this page is open (see render).
        div()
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
                    .child(div().text_sm().text_color(rgb(theme::DIM)).child("Sign in to YouTube Music here once. lamp remembers it."))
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
                                this.page = Page::Search;
                                cx.notify();
                            }))),
                    ),
            )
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

fn text_button(
    id: &'static str,
    label: &'static str,
    on: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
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
        // The audio page sits hidden; on the account page it's shown over the content area.
        if let Some(p) = &self.player {
            if self.page == Page::Account {
                let vp = window.viewport_size();
                let (w, h) = (f32::from(vp.width) - SIDEBAR_W, f32::from(vp.height) - TITLE_H - BAR_H - 44.);
                let _ = p.show_at(SIDEBAR_W as f64, (TITLE_H + 44.) as f64, w.max(1.) as f64, h.max(1.) as f64);
            } else {
                let _ = p.hide();
            }
        }
        let content: gpui::AnyElement = match self.page {
            Page::Search => self.search_page(window, cx).into_any_element(),
            Page::UpNext => self.up_next_page(cx).into_any_element(),
            Page::Account => self.account_page(cx).into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgba(theme::PANEL))
            .text_color(rgb(theme::TEXT))
            .child(self.title_bar())
            .child(div().flex_1().min_h_0().flex().flex_row().child(self.sidebar(cx)).child(content))
            .child(self.now_playing(cx))
    }
}

fn main() {
    tracing_subscriber::fmt().with_env_filter("warn").with_ansi(false).init();
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
        cx.open_window(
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
        .detach_and_log_err(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
    });
}
