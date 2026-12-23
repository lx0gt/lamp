//! The Records page: your library on lamp-shelf's 3D shelf, with snippets on hover.

use crate::*;
use crate::theme::a;
use crate::ui::*;
use lamp_shelf::Look;

pub(crate) struct ShelfPage {
    thread: Option<records::ShelfThread>,
    recs: Vec<records::Rec>,
    /// what the shelf was last filled from, to know when to refill it
    key: (String, usize, usize, usize, bool, usize),
    art_sent: std::collections::HashSet<usize>,
    art_asked: std::collections::HashSet<usize>,
    img: Option<Arc<gpui::RenderImage>>,
    size: (u32, u32),
    asked: (u32, u32),
    hover: Option<usize>,
    open: Option<usize>,
    deck: Option<usize>,
    told: (bool, Option<usize>, u32, bool),
    bounds: Rc<Cell<Bounds<Pixels>>>,
    on: bool,
}
impl ShelfPage {
    pub fn new() -> Self {
        Self {
            thread: None,
            recs: Vec::new(),
            key: Default::default(),
            art_sent: Default::default(),
            art_asked: Default::default(),
            img: None,
            size: (1, 1),
            asked: (0, 0),
            hover: None,
            open: None,
            deck: None,
            told: (false, None, 0, false),
            bounds: Rc::default(),
            on: false,
        }
    }
}

impl Lamp {
    fn look(&self) -> Look {
        match self.settings.shelf_look.as_str() {
            "clean" => Look::Clean,
            "digicam" => Look::Digicam,
            _ => Look::Vhs,
        }
    }

    pub(crate) fn tell_look(&self) {
        if let Some(s) = &self.sh.thread {
            s.send(records::Cmd::Look(self.look()));
        }
    }

    pub(crate) fn on_shelf(&mut self, ev: lamp_shelf::Event, cx: &mut Context<Self>) {
        match ev {
            lamp_shelf::Event::Hover(Some(i)) => self.start_snippet(i, cx),
            lamp_shelf::Event::Hover(None) => self.preview_rec = None,
            lamp_shelf::Event::Opened(i) => {
                self.sh.open = Some(i);
                self.preview_rec = None;
                self.load_rec(i, false, cx);
            }
            lamp_shelf::Event::Closed => self.sh.open = None,
            lamp_shelf::Event::Egg(n) => {
                tick::play();
                let line = match n {
                    1 => "it wobbles",
                    2 => "something moved in there",
                    3 => "it's warm",
                    5 => "eggnite says hi",
                    _ => "",
                };
                if !line.is_empty() {
                    self.toast(line, cx);
                }
            }
        }
        cx.notify();
    }

    /// Everything the shelf needs once per redraw: start and stop it, refill it, pass covers over, fade snippets.
    pub(crate) fn run_shelf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on = self.page == Page::Records;
        if on != self.sh.on {
            self.sh.on = on;
            if on && self.sh.thread.is_none() {
                let (tx, tx2) = (self.msg_tx.clone(), self.msg_tx.clone());
                self.sh.thread = Some(records::ShelfThread::start(
                    move |e| {
                        let _ = tx.try_send(Msg::Shelf(e));
                    },
                    move || {
                        let _ = tx2.try_send(Msg::Frame);
                    },
                ));
                self.sh.told = (false, None, 0, false);
            }
            if let Some(s) = &self.sh.thread {
                s.send(records::Cmd::Look(self.look()));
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
        self.fill_shelf(cx);
        self.fade_snippet(false);
        self.shelf_art(cx);

        let cur = self.queue.current().map(|t| t.id.as_str());
        // whatever is playing stands by the turntable, if it's on the shelf at all
        let has = |r: &records::Rec| r.tracks.iter().any(|t| Some(t.id.as_str()) == cur);
        if cur.is_some() && !self.sh.deck.and_then(|i| self.sh.recs.get(i)).is_some_and(has) {
            self.sh.deck = self.sh.recs.iter().position(has);
        }
        let deck = self.sh.deck.filter(|_| cur.is_some());
        let told = (self.playing, deck, self.accent, !window.is_window_active());
        let Some(sh) = &self.sh.thread else { return };
        if told != self.sh.told {
            self.sh.told = told;
            sh.send(records::Cmd::Playing(told.0));
            sh.send(records::Cmd::Deck(told.1));
            sh.send(records::Cmd::Accent(told.2));
            sh.send(records::Cmd::Behind(told.3));
        }
        if self.playing {
            sh.send(records::Cmd::Beat(self.pulse));
        }
        if self.sh.hover.is_some() && self.sh.open.is_none() && !window.is_window_hovered() {
            sh.send(records::Cmd::Input(lamp_shelf::Input::Leave));
        }
        let b = self.sh.bounds.get();
        let sf = window.scale_factor();
        let (w, h) = (f32::from(b.size.width) * sf, f32::from(b.size.height) * sf);
        let k = (if self.settings.easy { 1100. } else { 1800. } / w.max(1.)).min(1.);
        let want = (((w * k) as u32) & !1, ((h * k) as u32) & !1);
        if want.0 > 32 && want.1 > 32 && want != self.sh.asked {
            self.sh.asked = want;
            sh.send(records::Cmd::Size(want.0, want.1));
        }
        if let Some(f) = sh.take() {
            self.sh.size = f.size;
            self.sh.hover = f.hovered;
            if let Some(old) = self.sh.img.replace(f.image) {
                let _ = window.drop_image(old);
            }
        }
    }

    /// Albums from your songs, then your playlists; charts and recent songs until you've connected a library.
    fn fill_shelf(&mut self, cx: &mut Context<Self>) {
        let recent = self.home.as_ref().map(|h| h.recent.len()).unwrap_or(usize::MAX);
        let key = (self.library_key.clone(), self.liked.len(), self.lists.len(), recent, self.home.is_some(), self.own.len());
        if key == self.sh.key || self.sh.open.is_some() {
            return;
        }
        self.sh.key = key;
        let list = |l: &List| records::Rec { title: l.p.name.clone(), artist: "Playlist".into(), art: l.p.artwork.clone(), tracks: Vec::new(), playlist: Some(l.clone()), failed: false };
        let mut recs = records::albums_of(self.liked.iter());
        recs.extend(self.own_as_lists().iter().map(list));
        recs.extend(self.lists.iter().map(list));
        if recs.len() < 24 {
            if let Some(h) = &self.home {
                recs.extend(records::albums_of(h.recent.iter().chain(&h.top).chain(&h.trending)));
                recs.extend(h.playlists.iter().map(|p| list(&List { p: p.clone(), from: From::On(Service::YouTubeMusic) })));
            }
        }
        recs.truncate(240);
        self.sh.recs = recs;
        self.sh.art_sent.clear();
        self.sh.art_asked.clear();
        self.sh.deck = None;
        self.sh.hover = None;
        if let Some(s) = &self.sh.thread {
            // until a cover arrives, sleeves wear a few quiet card colours
            const CARD: [[u8; 3]; 6] = [[64, 58, 52], [92, 40, 36], [38, 54, 70], [120, 98, 62], [46, 62, 48], [170, 160, 142]];
            s.send(records::Cmd::Albums(
                self.sh.recs.iter().enumerate().map(|(i, r)| lamp_shelf::Album { title: r.title.clone(), artist: r.artist.clone(), color: CARD[(i * 7 + r.title.len()) % CARD.len()] }).collect(),
            ));
        }
        cx.notify();
    }

    /// Covers for the shelf go straight from disk to the 3D scene, a few at a time.
    fn shelf_art(&mut self, cx: &mut Context<Self>) {
        let waiting = self.sh.art_asked.len() - self.sh.art_sent.len();
        for i in 0..self.sh.recs.len() {
            if self.sh.art_asked.len() - self.sh.art_sent.len() >= 6 || waiting >= 6 {
                break;
            }
            let Some(u) = self.sh.recs[i].art.clone().filter(|_| !self.sh.art_asked.contains(&i)) else { continue };
            self.sh.art_asked.insert(i);
            let key = self.sh.key.clone();
            let u2 = u.clone();
            let job = rt().spawn_blocking(move || {
                let img = art::square(&art::bytes(&art::sized(&u2, 512))?, 512)?;
                let p = art::palette_of(&img);
                anyhow::Ok((img, p))
            });
            cx.spawn(async move |this, cx| {
                let res = job.await;
                let _ = this.update(cx, |this, cx| {
                    if this.sh.key != key {
                        return; // the shelf was refilled meanwhile
                    }
                    this.sh.art_sent.insert(i);
                    if let (Ok(Ok((img, p))), Some(s)) = (res, &this.sh.thread) {
                        // the colour is lifted for text on dark; printed card is a deeper shade of it
                        let d = |s: u32| (((p >> s) & 0xff) as f32 * 0.72) as u8;
                        s.send(records::Cmd::Art { i, bytes: img, color: [d(16), d(8), d(0)] });
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }

    /// Load a playlist record's songs. `snippet`: play a bit of it if the mouse is still there when they arrive.
    fn load_rec(&mut self, i: usize, snippet: bool, cx: &mut Context<Self>) {
        let Some(r) = self.sh.recs.get(i) else { return };
        let (Some(l), true) = (r.playlist.clone(), r.tracks.is_empty()) else { return };
        let ask = self.ask_tracks(&l);
        cx.spawn(async move |this, cx| {
            let tracks = ask.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                // the shelf may have been refilled meanwhile: match by playlist, not by place
                if let Some(r) = this.sh.recs.get_mut(i).filter(|r| r.playlist.as_ref() == Some(&l)) {
                    r.failed = tracks.is_empty(); // opening it again tries again
                    r.tracks = tracks;
                    if snippet && !this.sh.recs[i].failed && this.preview_rec == Some(i) {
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
        let Some(t) = self.sh.recs.get(i).and_then(|r| r.tracks.first()).cloned() else {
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
        let ask = self.ask_search(Service::YouTubeMusic, &format!("{} {}", t.title, t.artist_line()));
        cx.spawn(async move |this, cx| {
            if let Ok(found) = ask.await {
                let _ = this.update(cx, |this, _| {
                    if let (Some(m), Some(p), true) = (matching::best(&t, &found), &this.preview, this.preview_rec == Some(i)) {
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
        self.preview_at = Instant::now();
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

    /// The second hidden player, made the first time Records opens.
    pub(crate) fn make_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // one at a time: both pages share a browser profile, so the main one goes first
        if self.preview.is_some() || self.preview_making || self.web_making || self._preview_ctx.is_some() || !(self.wants_clip() || (self.page == Page::Records && self.sh.img.is_some())) {
            return;
        }
        let Some(parent) = lamp_webplay::Parent::of(window) else { return };
        self.preview_making = true;
        let dir = YouTubeMusic::default_storage_dir().with_file_name("webview");
        let tx = self.msg_tx.clone();
        // never inside a redraw: see lamp_webplay::Parent
        cx.spawn(async move |this, cx| {
            let made = lamp_webplay::YtmWebPlayer::new_child(&parent, lamp_webplay::Options { data_dir: dir }, move |e| {
                let _ = tx.try_send(Msg::Clip(e));
            });
            let _ = this.update(cx, |this, cx| match made {
                Ok((p, c)) => {
                    this.preview_making = false;
                    let _ = p.set_volume(0.);
                    this.preview = Some(p);
                    this._preview_ctx = Some(lamp_webplay::WebContextHolder(c));
                    cx.notify();
                }
                // stays "making", so it isn't tried again on every redraw
                Err(e) => tracing::warn!("no record previews: {e:#}"),
            });
        })
        .detach();
    }

    fn shelf_input(&self, pos: gpui::Point<Pixels>, make: impl Fn(f32, f32) -> lamp_shelf::Input) {
        let b = self.sh.bounds.get();
        let (bw, bh) = (f32::from(b.size.width).max(1.), f32::from(b.size.height).max(1.));
        let x = f32::from(pos.x - b.origin.x) / bw * self.sh.size.0 as f32;
        let y = f32::from(pos.y - b.origin.y) / bh * self.sh.size.1 as f32;
        if let Some(s) = &self.sh.thread {
            s.send(records::Cmd::Input(make(x, y)));
        }
    }

    fn play_rec(&mut self, i: usize, from: usize, shuffle: bool, cx: &mut Context<Self>) {
        let Some(tracks) = self.sh.recs.get(i).map(|r| r.tracks.clone()).filter(|t| !t.is_empty()) else { return };
        self.sh.deck = Some(i);
        if shuffle {
            self.play_shuffled(tracks, cx);
        } else {
            self.play_list(tracks, from, cx);
        }
    }

    pub(crate) fn records_page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let bounds = self.sh.bounds.clone();
        let accent = self.accent;
        let look = self.look();
        let mono = if cfg!(windows) { "Consolas" } else if cfg!(target_os = "macos") { "Menlo" } else { "DejaVu Sans Mono" };
        let now = chrono::Local::now();
        let stamp = |s: String, c: u32| div().absolute().font_family(mono).text_color(rgb(c)).child(s);

        let mut page = div()
            .id("records")
            .relative()
            .size_full()
            .overflow_hidden()
            .rounded(px(22.))
            .bg(rgb(theme::INK))
            .shadow(vec![shadow(0x00000080, 18., 44., -14.)])
            .child(canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {}).absolute().size_full())
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, _| this.shelf_input(e.position, |x, y| lamp_shelf::Input::Move { x, y })))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, _| this.shelf_input(e.position, |x, y| lamp_shelf::Input::Click { x, y })))
            .on_scroll(cx.listener(|this, e: &gpui::ScrollEvent, _, _| {
                let d = e.delta.pixel_delta(px(40.));
                let v = if f32::from(d.x).abs() > f32::from(d.y).abs() { f32::from(d.x) } else { f32::from(d.y) };
                if let Some(s) = &this.sh.thread {
                    s.send(records::Cmd::Input(lamp_shelf::Input::Scroll(-v)));
                }
            }))
            .on_hover(cx.listener(|this, over: &bool, _, _| {
                if let (false, Some(s)) = (*over, &this.sh.thread) {
                    s.send(records::Cmd::Input(lamp_shelf::Input::Leave));
                }
            }));
        if let Some(e) = self.sh.thread.as_ref().and_then(|s| s.error()) {
            return page.child(div().p(px(30.)).flex().flex_col().gap(px(8.)).child(hand(28.).child("the shelf can't run here")).child(muted(14.).child(format!("This graphics card said: {e}")))).into_any_element();
        }
        match &self.sh.img {
            Some(i) => page = page.child(img(i.clone()).absolute().size_full().rounded(px(22.)).object_fit(gpui::ObjectFit::Fill)),
            None => page = page.child(div().size_full().flex().items_center().justify_center().child(hand(26.).text_color(rgb(theme::MUTED)).child("loading\u{2026}"))),
        }
        // the camera's own lettering
        if self.sh.img.is_some() {
            match look {
                Look::Vhs => {
                    page = page
                        .child(stamp(if self.playing { "PLAY \u{25b6}".into() } else { "PAUSE \u{275a}\u{275a}".into() }, 0xf2f2ee).top(px(24.)).left(px(32.)).text_size(px(22.)))
                        .child(stamp(format!("SP  {}", hms(self.pos)), 0xf2f2ee).bottom(px(50.)).left(px(32.)).text_size(px(18.)))
                        .child(stamp(now.format("%b.%d %Y  %I:%M %p").to_string().to_uppercase(), 0xf2f2ee).bottom(px(24.)).left(px(32.)).text_size(px(18.)));
                }
                Look::Digicam => page = page.child(stamp(now.format("'%y %m %d  %H:%M").to_string(), 0xff9a2e).bottom(px(24.)).right(px(32.)).text_size(px(19.))),
                Look::Clean => {}
            }
        }
        let me = cx.entity();
        page = page.child(catch(div().absolute().top(px(18.)).right(px(18.)).occlude().rounded(px(13.)).bg(rgba(0x171412e0)).child(segments(
            "look",
            &[("vhs", "VHS"), ("digicam", "Digicam"), ("clean", "Clean")],
            &self.settings.shelf_look,
            move |k, _, cx| {
                me.update(cx, |this, cx| {
                    this.settings.shelf_look = k.into();
                    this.settings.save();
                    if let Some(s) = &this.sh.thread {
                        s.send(records::Cmd::Look(this.look()));
                    }
                    cx.notify();
                })
            },
        ))));
        if self.sh.recs.is_empty() {
            return page.child(div().absolute().bottom(px(80.)).w_full().flex().justify_center().child(hand(24.).child("no records yet"))).into_any_element();
        }
        if let Some((i, r)) = self.sh.open.and_then(|i| self.sh.recs.get(i).map(|r| (i, r))) {
            let cur = self.queue.current().map(|t| t.id.clone());
            let ready = !r.tracks.is_empty();
            let this_plays = self.playing && r.tracks.iter().any(|t| Some(&t.id) == cur.as_ref());
            let sub = if ready {
                format!("{} · {} song{}", r.artist, r.tracks.len(), if r.tracks.len() == 1 { "" } else { "s" })
            } else if r.failed {
                "Couldn't load its songs.".into()
            } else {
                format!("{} · loading\u{2026}", r.artist)
            };
            let n = r.tracks.len();
            let tracks: Vec<(String, bool)> = r.tracks.iter().map(|t| (t.title.clone(), cur.as_deref() == Some(t.id.as_str()))).collect();
            page = page.child(
                catch(sheet().absolute().right(px(26.)).top(px(76.)).bottom(px(76.)).w(px(330.)).p(px(20.)).flex().flex_col().gap(px(12.)))
                    .child(div().flex().flex_col().gap(px(4.)).child(hand(30.).line_clamp(2).text_ellipsis().child(r.title.to_lowercase())).child(muted(13.).child(sub)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                solid("rec-play", Some(if this_plays { "pause" } else { "play" }), if this_plays { "pause" } else { "play" })
                                    .when(!ready, |d| d.opacity(0.4))
                                    .on_click(cx.listener(move |this, _, _, cx| if this_plays { this.toggle(cx) } else { this.play_rec(i, 0, false, cx) })),
                            )
                            .child(round("rec-shuffle", "shuffle", 40., None, "Shuffle").when(!ready, |d| d.opacity(0.4)).on_click(cx.listener(move |this, _, _, cx| this.play_rec(i, 0, true, cx))))
                            .child(div().flex_1())
                            .child(button("rec-back", "put back").on_click(cx.listener(|this, _, _, _| {
                                if let Some(s) = &this.sh.thread {
                                    s.send(records::Cmd::Input(lamp_shelf::Input::Back));
                                }
                            }))),
                    )
                    .child(
                        gpui::uniform_list(
                            "rec-tracks",
                            n,
                            cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                                range
                                    .map(|n| {
                                        let (title, on) = &tracks[n];
                                        div()
                                            .id(("rt", n))
                                            .w_full()
                                            .h(px(32.))
                                            .flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .px(px(8.))
                                            .rounded(px(9.))
                                            .text_size(px(13.))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgba(theme::HOVER)))
                                            .on_click(cx.listener(move |this, _, _, cx| this.play_rec(i, n, false, cx)))
                                            .child(div().w(px(20.)).flex_none().text_color(rgb(theme::DIM)).child(format!("{}", n + 1)))
                                            .child(div().flex_1().min_w_0().truncate().text_color(rgb(if *on { accent } else { theme::FG })).child(title.clone()))
                                    })
                                    .collect::<Vec<_>>()
                            }),
                        )
                        .flex_1()
                        .min_h_0(),
                    ),
            );
        } else if let Some(r) = self.sh.hover.and_then(|i| self.sh.recs.get(i)) {
            page = page.child(
                div().absolute().bottom(px(24.)).w_full().flex().justify_center().child(
                    div()
                        .px(px(18.))
                        .py(px(9.))
                        .max_w(px(620.))
                        .rounded(px(14.))
                        .bg(rgba(0x171412e8))
                        .border_1()
                        .border_color(rgba(a(accent, 0.35)))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(hand(20.).truncate().child(r.title.to_lowercase()))
                        .child(muted(13.).flex_none().child(r.artist.clone()))
                        .when(self.preview_level.0 > 0.05, |d| d.child(icon("volume1", 15.).text_color(rgb(accent)))),
                ),
            );
        }
        page.into_any_element()
    }
}

fn hms(secs: f64) -> String {
    let s = secs.max(0.) as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

