//! The record store: your library in lamp-shelf's 3D bins, with snippets on hover, or as a plain wall of covers.

use crate::*;
use crate::theme::a;
use crate::ui::*;
use lamp_shelf::Look;

/// As many records as the 3D scene holds at once.
const AISLE: usize = 240;

pub(crate) struct ShelfPage {
    /// changes every time the bins are filled
    gen: usize,
    thread: Option<records::ShelfThread>,
    /// what stands in the store now
    recs: Vec<records::Rec>,
    /// everything you have; a big library fills more than one aisle
    all: Vec<records::Rec>,
    aisle: usize,
    /// walk here once the bins are filled
    then: Option<usize>,
    /// what the shelf was last filled from, to know when to refill it
    key: (String, usize, usize, usize, bool, usize),
    art_sent: std::collections::HashSet<usize>,
    /// how far a trackpad has pushed toward the next record, and when it last did
    flip: (f32, Instant),
    art_asked: std::collections::HashSet<usize>,
    img: Option<Arc<gpui::RenderImage>>,
    size: (u32, u32),
    asked: (u32, u32),
    hover: Option<usize>,
    open: Option<usize>,
    deck: Option<usize>,
    told: (bool, Option<usize>, u32, bool),
    hour: u32,
    /// the bit of a song you should be hearing, the one the hidden player was given, and whether it has started
    want: Option<(String, f64)>,
    given: Option<String>,
    sounds: bool,
    /// how to use the store: shown until then
    tips: Option<Instant>,
    /// the mouse is down where the sections hide, or on them
    low: (bool, bool),
    /// how far in the tips and the sections are, and when that last moved
    seen: (f32, f32, Instant),
    bounds: Rc<Cell<Bounds<Pixels>>>,
    on: bool,
}
impl ShelfPage {
    pub fn new() -> Self {
        Self {
            gen: 0,
            thread: None,
            recs: Vec::new(),
            all: Vec::new(),
            aisle: 0,
            then: None,
            key: Default::default(),
            art_sent: Default::default(),
            flip: (0., Instant::now()),
            art_asked: Default::default(),
            img: None,
            size: (1, 1),
            asked: (0, 0),
            hover: None,
            open: None,
            deck: None,
            told: (false, None, 0, false),
            hour: u32::MAX,
            want: None,
            given: None,
            sounds: false,
            tips: None,
            low: (false, false),
            seen: (0., 0., Instant::now()),
            bounds: Rc::default(),
            on: false,
        }
    }
}

impl Lamp {
    fn look(&self) -> Look {
        Look::Vhs
    }

    pub(crate) fn on_shelf(&mut self, ev: lamp_shelf::Event, cx: &mut Context<Self>) {
        match ev {
            lamp_shelf::Event::Hover(Some(i)) => self.start_snippet(i, cx),
            lamp_shelf::Event::Hover(None) => self.stop_snippet(),
            lamp_shelf::Event::Opened(i) => {
                self.sh.open = Some(i);
                self.stop_snippet();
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
        let on = self.page == Page::Records && !self.settings.shelf_list && !self.im.on;
        if self.page == Page::Records && self.settings.shelf_list {
            self.fill_shelf(cx);
        }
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
                self.sh.hour = u32::MAX;
                self.sh.tips = Some(Instant::now() + Duration::from_secs(11));
            }
            if let Some(s) = &self.sh.thread {
                s.send(records::Cmd::Look(self.look()));
                s.send(records::Cmd::Input(lamp_shelf::Input::Leave));
                s.send(records::Cmd::Active(on));
            }
            if !on {
                self.stop_snippet();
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
        let hour = { use chrono::Timelike; chrono::Local::now().num_seconds_from_midnight() / 300 };
        if hour != self.sh.hour {
            self.sh.hour = hour;
            sh.send(records::Cmd::Hour(hour as f32 / 12.));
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
        let key = (self.library_key.clone(), self.liked.len(), self.lists.len(), recent, self.home.is_some(), self.own.len() + self.disk.songs.len() * 1000);
        if key == self.sh.key || self.sh.open.is_some() {
            return;
        }
        self.sh.key = key;
        let list = |l: &List| records::Rec { title: l.p.name.clone(), artist: "Playlist".into(), art: l.p.artwork.clone(), tracks: Vec::new(), playlist: Some(l.clone()), failed: false, section: String::new() };
        // the ones you have yourself stand in the store too
        let disk = self.disk.clone();
        let own = || disk.songs.iter().map(|s| &s.track);
        let mut albums = records::albums_of(self.liked.iter().chain(own()));
        let mut lists: Vec<records::Rec> = self.own_as_lists().iter().map(list).chain(self.disk_as_lists().iter().skip(1).map(list)).chain(self.lists.iter().map(list)).collect();
        if albums.len() + lists.len() < 24 {
            if let Some(h) = &self.home {
                albums = records::albums_of(self.liked.iter().chain(own()).chain(&h.recent).chain(&h.top).chain(&h.trending));
                lists.extend(h.playlists.iter().map(|p| list(&List { p: p.clone(), from: From::On(Service::YouTubeMusic) })));
            }
        }
        self.sh.all = records::shelve(albums, lists);
        self.sh.aisle = self.sh.aisle.min(self.sh.all.len().saturating_sub(1) / AISLE);
        self.stock(cx);
    }

    /// Put this aisle's records in the bins.
    fn stock(&mut self, cx: &mut Context<Self>) {
        let from = self.sh.aisle * AISLE;
        self.sh.recs = self.sh.all.iter().skip(from).take(AISLE).cloned().collect();
        self.sh.gen += 1;
        self.sh.art_sent.clear();
        self.sh.art_asked.clear();
        self.sh.deck = None;
        self.sh.hover = None;
        self.sh.open = None;
        self.sh.told.1 = None;
        if let Some(s) = &self.sh.thread {
            // until a cover arrives, sleeves wear a few quiet card colours
            const CARD: [[u8; 3]; 6] = [[96, 82, 68], [118, 62, 48], [140, 112, 78], [72, 60, 52], [104, 88, 60], [178, 160, 132]];
            s.send(records::Cmd::Albums(
                self.sh.recs.iter().enumerate().map(|(i, r)| lamp_shelf::Album { title: r.title.clone(), artist: r.artist.clone(), color: CARD[(i * 7 + r.title.len()) % CARD.len()], section: r.section.clone() }).collect(),
            ));
            if let Some(i) = self.sh.then.take() {
                s.send(records::Cmd::Open(i));
            }
        }
        cx.notify();
    }

    /// Walk to a record, wherever it stands, and pick it up.
    fn fetch_rec(&mut self, i: usize, cx: &mut Context<Self>) {
        self.settings.shelf_list = false;
        if i / AISLE != self.sh.aisle {
            self.sh.aisle = i / AISLE;
            self.sh.then = Some(i % AISLE);
            self.stock(cx);
        } else if let Some(s) = &self.sh.thread {
            s.send(records::Cmd::Open(i % AISLE));
        }
        cx.notify();
    }
    pub(crate) fn walk(&self, by: f32) {
        if let Some(s) = &self.sh.thread {
            s.send(records::Cmd::Input(lamp_shelf::Input::Walk(by)));
        }
    }
    pub(crate) fn put_back(&self) -> bool {
        if let (Some(s), true) = (&self.sh.thread, self.sh.open.is_some()) {
            s.send(records::Cmd::Input(lamp_shelf::Input::Back));
            return true;
        }
        false
    }

    /// Covers for the shelf go straight from disk to the 3D scene, a few at a time.
    fn shelf_art(&mut self, cx: &mut Context<Self>) {
        let waiting = self.sh.art_asked.len() - self.sh.art_sent.len();
        for i in 0..self.sh.recs.len() {
            if self.sh.art_asked.len() - self.sh.art_sent.len() >= 12 || waiting >= 12 {
                break;
            }
            let Some(u) = self.sh.recs[i].art.clone().filter(|_| !self.sh.art_asked.contains(&i)) else { continue };
            self.sh.art_asked.insert(i);
            let gen = self.sh.gen;
            let u2 = u.clone();
            let job = rt().spawn_blocking(move || {
                let img = art::square(&art::bytes(&art::sized(&u2, 512))?, 512)?;
                let p = art::palette_of(&img);
                anyhow::Ok((img, p))
            });
            cx.spawn(async move |this, cx| {
                let res = job.await;
                let _ = this.update(cx, |this, cx| {
                    if this.sh.gen != gen {
                        return; // the bins were refilled meanwhile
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
            self.sh.want = Some((t.id, start));
            return;
        }
        // not the last record's while this one is looked up
        self.sh.want = None;
        // Spotify and Apple don't give apps snippets: find the same song on YouTube Music
        let ask = self.ask_search(Service::YouTubeMusic, &format!("{} {}", t.title, t.artist_line()));
        cx.spawn(async move |this, cx| {
            if let Ok(found) = ask.await {
                let _ = this.update(cx, |this, _| {
                    if let (Some(m), true) = (matching::best(&t, &found), this.preview_rec == Some(i)) {
                        this.sh.want = Some((m.id.clone(), start));
                    }
                });
            }
        })
        .detach();
    }

    fn stop_snippet(&mut self) {
        self.preview_rec = None;
        self.sh.want = None;
    }
    /// What the hidden player says about the snippet it was given: only once it really sounds does it fade in.
    pub(crate) fn snippet_heard(&mut self, id: Option<&str>, sounds: bool, cx: &mut Context<Self>) {
        let on = sounds && id.is_some() && id == self.sh.given.as_deref();
        if on != self.sh.sounds {
            self.sh.sounds = on;
            cx.notify();
        }
    }

    /// Fade the snippet in and out, and dip the current song under it: the last one is gone before the next one is put
    /// on. `now` skips the fade (leaving the page).
    fn fade_snippet(&mut self, now: bool) {
        let dt = self.preview_at.elapsed().as_secs_f64().min(0.1);
        self.preview_at = Instant::now();
        let mine = self.sh.want.is_some() && self.sh.want.as_ref().map(|w| &w.0) == self.sh.given.as_ref();
        let target = if mine && self.sh.sounds && self.preview.is_some() { 1. } else { 0. };
        let step = if now { 1. } else if target > 0. { dt / 1.6 } else { dt / 0.55 };
        self.preview_level.0 += (target - self.preview_level.0).clamp(-step, step);
        let (lvl, sent) = self.preview_level;
        if (lvl - sent).abs() > 0.05 || (lvl != sent && (lvl == 0. || lvl == 1.)) {
            self.preview_level.1 = lvl;
            if let Some(p) = &self.preview {
                let _ = p.set_volume(lvl * lvl * self.volume);
            }
        }
        if lvl == 0. && !mine {
            if let Some(p) = &self.preview {
                match self.sh.want.clone().filter(|_| !now) {
                    Some((id, start)) => {
                        let _ = p.set_volume(0.);
                        let _ = p.snippet(&id, start);
                        (self.sh.given, self.sh.sounds) = (Some(id), false);
                    }
                    None if self.sh.given.is_some() => {
                        let _ = p.pause();
                        (self.sh.given, self.sh.sounds) = (None, false);
                    }
                    None => {}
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
                    this.preview = Some(Rc::new(p));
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

    /// The box that finds a record, and what it found.
    fn rec_finder(&mut self, window: &Window, cx: &mut Context<Self>) -> gpui::Div {
        let q = self.f.shop.read(cx).text().trim().to_lowercase();
        let field = self.boxed(&self.f.shop.clone(), window, cx).bg(rgba(0x101012f0)).child(div().flex_1());
        let mut out = div().flex().flex_col().gap(px(6.)).w(px(300.)).child(field);
        if !q.is_empty() && !self.settings.shelf_list {
            let found: Vec<(usize, String, String, Option<String>)> =
                self.sh.all.iter().enumerate().filter(|(_, r)| r.title.to_lowercase().contains(&q) || r.artist.to_lowercase().contains(&q)).take(7).map(|(i, r)| (i, r.title.clone(), r.artist.clone(), r.art.clone())).collect();
            let none = found.is_empty();
            let mut l = catch(sheet()).p(px(6.)).flex().flex_col();
            for (i, title, artist, art) in found {
                let c = self.art(art.as_ref(), 40., 5., cx);
                l = l.child(
                    div()
                        .id(("rf", i))
                        .h(px(50.))
                        .px(px(6.))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .rounded(px(11.))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgba(theme::HOVER)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.f.shop.clone().update(cx, |f, cx| f.set_text("", cx));
                            this.blur = true;
                            this.fetch_rec(i, cx);
                        }))
                        .child(c)
                        .child(div().flex_1().min_w_0().child(div().truncate().text_size(px(13.5)).child(title)).child(muted(12.5).truncate().child(artist))),
                );
            }
            out = out.child(if none { l.child(muted(13.5).p(px(10.)).child("Not in the store.")) } else { l });
        }
        out
    }

    /// Everything as covers, for finding things fast.
    fn rec_wall(&mut self, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let q = self.f.shop.read(cx).text().trim().to_lowercase();
        let bounds = self.sh.bounds.clone();
        let hits: Arc<Vec<usize>> = Arc::new(self.sh.all.iter().enumerate().filter(|(_, r)| q.is_empty() || r.title.to_lowercase().contains(&q) || r.artist.to_lowercase().contains(&q)).map(|x| x.0).collect());
        const GAP: f32 = 16.;
        let room = self.wide - 8.;
        let per = ((room + GAP) / (164. + GAP)).floor().clamp(2., 14.) as usize;
        let side = (room - GAP * (per as f32 - 1.)) / per as f32;
        let n = hits.len();
        let find = self.rec_finder(window, cx);
        let view = self.rec_view(cx);
        let top = div().flex().flex_none().items_start().justify_between().gap(px(12.)).child(find).child(view);
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {}).absolute().size_full())
            .child(top)
            .child(muted(13.).px(px(4.)).child(if q.is_empty() { format!("{n} records") } else { format!("{n} of {} records", self.sh.all.len()) }))
            .child(if n == 0 {
                div().flex_1().flex().items_center().justify_center().child(hand(28.).child("nothing with that name")).into_any_element()
            } else {
                gpui::uniform_list(
                    "rec-wall",
                    n.div_ceil(per),
                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|row| {
                                div().flex().gap(px(GAP)).h(px(side + 62.)).children((row * per..((row + 1) * per).min(n)).map(|k| {
                                    let i = hits[k];
                                    let r = this.sh.all[i].clone();
                                    let c = this.art(r.art.as_ref(), side, 6., cx);
                                    div()
                                        .id(("rw", i))
                                        .w(px(side))
                                        .flex_none()
                                        .cursor_pointer()
                                        .hover(|s| s.opacity(0.84))
                                        .on_click(cx.listener(move |this, _, _, cx| match &r.playlist {
                                            Some(l) => this.open_list(l.clone(), cx),
                                            None => this.open_place(find::Place::Album { name: r.title.clone(), artist: r.artist.clone() }, r.tracks.first().map(|t| t.service), cx),
                                        }))
                                        .child(c.shadow(vec![shadow(0x00000090, 10., 22., -10.)]))
                                        .child(div().pt(px(8.)).truncate().text_size(px(13.5)).font_weight(gpui::FontWeight::MEDIUM).child(this.sh.all[i].title.clone()))
                                        .child(muted(12.5).truncate().child(this.sh.all[i].artist.clone()))
                                }))
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .flex_1()
                .min_h_0()
                .into_any_element()
            })
            .into_any_element()
    }
    fn rec_view(&self, cx: &mut Context<Self>) -> gpui::Div {
        let me = cx.entity();
        div().rounded(px(13.)).bg(rgba(0x101012f0)).child(segments("rec-view", &[("store", "store"), ("list", "all covers")], if self.settings.shelf_list { "list" } else { "store" }, move |k, _, cx| {
            me.update(cx, |this, cx| {
                this.settings.shelf_list = k == "list";
                this.save_soon = true;
                cx.notify();
            })
        }))
    }

    pub(crate) fn records_page(&mut self, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.settings.shelf_list {
            return self.rec_wall(window, cx);
        }
        let bounds = self.sh.bounds.clone();
        let accent = self.accent;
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
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, _| {
                let b = this.sh.bounds.get();
                let (x, up) = (f32::from(e.position.x - b.origin.x) / f32::from(b.size.width).max(1.), f32::from(b.origin.y + b.size.height - e.position.y));
                this.sh.low.0 = up < if this.sh.low.0 { 76. } else { 34. } && (0.24..0.76).contains(&x) && this.sh.open.is_none() && e.pressed_button.is_none();
                this.shelf_input(e.position, |x, y| lamp_shelf::Input::Move { x, y })
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, _| this.shelf_input(e.position, |x, y| lamp_shelf::Input::Down { x, y })))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, e: &gpui::MouseUpEvent, _, _| this.shelf_input(e.position, |x, y| lamp_shelf::Input::Up { x, y })))
            .on_scroll(cx.listener(|this, e: &gpui::ScrollEvent, _, _| {
                let d = e.delta.pixel_delta(px(40.));
                let (dx, dy) = (f32::from(d.x) / 40., f32::from(d.y) / 40.);
                let i = if dx.abs() > dy.abs() {
                    lamp_shelf::Input::Walk(-dx * 0.5)
                } else if e.modifiers.shift {
                    lamp_shelf::Input::Walk(-dy.clamp(-1., 1.))
                } else {
                    // one notch is one record, whatever Windows makes of a notch; a trackpad adds up to one
                    let (sum, at) = &mut this.sh.flip;
                    let now = Instant::now();
                    if now.duration_since(*at) > Duration::from_millis(300) || sum.signum() != dy.signum() {
                        *sum = 0.;
                    }
                    *sum += if matches!(e.delta, gpui::ScrollDelta::Lines(_)) { dy.signum() } else { dy * 0.6 };
                    *at = now;
                    if sum.abs() < 0.99 {
                        return;
                    }
                    let way = sum.signum();
                    *sum = 0.;
                    lamp_shelf::Input::Flip(-way)
                };
                if let Some(s) = &this.sh.thread {
                    s.send(records::Cmd::Input(i));
                }
            }))
            .on_hover(cx.listener(|this, over: &bool, _, _| {
                if let (false, Some(s)) = (*over, &this.sh.thread) {
                    this.sh.low.0 = false;
                    s.send(records::Cmd::Input(lamp_shelf::Input::Leave));
                }
            }));
        // the tips and the sections come and go on their own
        let (tips, low, at) = self.sh.seen;
        let dt = at.elapsed().as_secs_f32().min(0.1);
        let to = |x: f32, on: bool, t: f32| (x + if on { dt / t } else { -dt / t }).clamp(0., 1.);
        self.sh.seen = (to(tips, self.sh.tips.is_some_and(|t| t > Instant::now()) && self.sh.open.is_none() && self.sh.img.is_some(), 0.35), to(low, self.sh.low.0 || self.sh.low.1, 0.18), Instant::now());
        if let Some(e) = self.sh.thread.as_ref().and_then(|s| s.error()) {
            return page.child(div().p(px(30.)).flex().flex_col().gap(px(8.)).child(hand(28.).child("the shelf can't run here")).child(muted(14.).child(format!("This graphics card said: {e}")))).into_any_element();
        }
        match &self.sh.img {
            Some(i) => page = page.child(img(i.clone()).absolute().size_full().rounded(px(22.)).object_fit(gpui::ObjectFit::Fill)),
            None => page = page.child(div().size_full().flex().items_center().justify_center().child(hand(30.).child("opening the store\u{2026}"))),
        }
        // the camera's own lettering
        if self.sh.img.is_some() {
            page = page
                .child(stamp(if self.playing { "PLAY \u{25b6}".into() } else { "PAUSE \u{275a}\u{275a}".into() }, 0xf2f2ee).top(px(76.)).left(px(32.)).text_size(px(22.)))
                .child(stamp(format!("SP  {}", hms(self.pos)), 0xf2f2ee).bottom(px(48.)).left(px(72.)).text_size(px(18.)))
                .child(stamp(now.format("%b.%d %Y  %I:%M %p").to_string().to_uppercase(), 0xf2f2ee).bottom(px(22.)).left(px(72.)).text_size(px(18.)));
        }
        let finder = self.rec_finder(window, cx);
        let view = self.rec_view(cx);
        // clicks on these aren't clicks in the store
        let over = |d: gpui::Div| catch(d.occlude());
        page = page.child(over(div().absolute().top(px(18.)).right(px(18.)).child(view)));
        if self.sh.open.is_none() {
            page = page.child(over(div().absolute().top(px(18.)).left(px(18.)).child(finder)));
        }
        let (have, all) = (self.sh.art_sent.len(), self.sh.recs.iter().filter(|r| r.art.is_some()).count());
        if have < all {
            let k = have as f32 / all.max(1) as f32;
            page = page.child(
                div().absolute().top(px(18.)).w_full().flex().justify_center().child(
                    div().w(px(190.)).px(px(14.)).py(px(8.)).rounded(px(12.)).bg(rgba(0x101012f0)).flex().flex_col().gap(px(6.)).child(div().text_size(px(12.5)).text_center().child(format!("covers: {have} of {all}"))).child(
                        div().h(px(3.)).w_full().rounded(px(2.)).bg(rgba(0xffffff2b)).child(div().h_full().w(relative(k)).rounded(px(2.)).bg(rgb(accent))),
                    ),
                ),
            );
        }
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
            return page.into_any_element();
        }
        let mut sections: Vec<(String, usize)> = Vec::new();
        for (i, r) in self.sh.recs.iter().enumerate() {
            if sections.last().is_none_or(|s| s.0 != r.section) {
                sections.push((r.section.clone(), i));
            }
        }
        let aisles = self.sh.all.len().div_ceil(AISLE);
        let aisle = self.sh.aisle;
        let jump = |id: gpui::ElementId, l: String, on: bool| div().id(id).h(px(32.)).px(px(12.)).flex().items_center().rounded(px(10.)).cursor_pointer().font_family(theme::HAND).text_size(px(18.)).when(on, |d| d.bg(rgba(a(accent, 0.3)))).hover(|s| s.bg(rgba(theme::HOVER))).child(l);
        let looking = !self.f.shop.read(cx).text().is_empty();
        // the arrows are there when you go to the ends of the picture
        let end = |d: gpui::Div| over(d.absolute().top(relative(0.52)).rounded_full().bg(rgba(0x101012e0)).opacity(0.)).hover(|s| s.opacity(1.));
        let ease = |t: f32| t * t * (3. - 2. * t);
        let (tips, low) = (ease(self.sh.seen.0), ease(self.sh.seen.1));
        page = page
            .when(!looking, |d| d.child(end(div().left(px(14.))).child(round("rec-left", "left", 42., None, "Walk left").on_click(cx.listener(|this, _, _, _| this.walk(-3.))))))
            .child(end(div().right(px(14.))).child(round("rec-right", "right", 42., None, "Walk right").on_click(cx.listener(|this, _, _, _| this.walk(3.)))))
            .child(
                over(div().absolute().bottom(px(20.)).left(px(20.)).rounded_full().bg(rgba(0x101012d0)))
                    .child(round("rec-ask", "ask", 40., (tips > 0.5).then_some(accent), "How it works").on_click(cx.listener(|this, _, _, cx| {
                        this.sh.tips = if this.sh.tips.is_some_and(|t| t > Instant::now()) { None } else { Some(Instant::now() + Duration::from_secs(14)) };
                        cx.notify();
                    }))),
            );
        if tips > 0. {
            page = page.child(div().absolute().bottom(px(18.)).right(px(22.) - px(18. * (1. - tips))).opacity(tips).child(ways(self.sh.seen.2)));
        }
        if low < 1. {
            // where the sections are when you don't need them
            page = page.child(div().absolute().bottom(px(7.)).w_full().flex().justify_center().opacity(1. - low).child(div().w(px(54.)).h(px(3.)).rounded(px(2.)).bg(rgba(0xffffff5c))));
        }
        if low > 0. {
            page = page.child(
                div().absolute().bottom(px(16. - 64. * (1. - low))).w_full().flex().justify_center().child(
                    over(div().p(px(4.)).rounded(px(14.)).bg(rgba(0x101012f0)).border_1().border_color(rgba(theme::LINE)).flex().items_center().gap(px(2.)))
                        .id("rec-low")
                        .on_hover(cx.listener(|this, on: &bool, _, cx| {
                            this.sh.low.1 = *on;
                            cx.notify();
                        }))
                        .when(aisles > 1, |d| {
                            d.children((0..aisles).map(|k| {
                                jump(("aisle", k).into(), format!("aisle {}", k + 1), k == aisle).on_click(cx.listener(move |this, _, _, cx| {
                                    this.sh.aisle = k;
                                    this.stock(cx);
                                }))
                            }))
                            .child(div().w(px(1.)).h(px(18.)).mx(px(6.)).bg(rgba(theme::STROKE)))
                        })
                        .children(sections.into_iter().map(|(l, i)| {
                            jump(("sec", i).into(), l, false).on_click(cx.listener(move |this, _, _, _| {
                                if let Some(s) = &this.sh.thread {
                                    s.send(records::Cmd::Input(lamp_shelf::Input::Show(i)));
                                }
                            }))
                        })),
                ),
            );
        }
        if let Some(r) = self.sh.hover.and_then(|i| self.sh.recs.get(i)) {
            page = page.child(
                div().absolute().bottom(px(24. + 44. * low)).w_full().flex().justify_center().child(
                    div()
                        .px(px(18.))
                        .py(px(9.))
                        .max_w(px(440.))
                        .rounded(px(14.))
                        .bg(rgba(0x101012e8))
                        .border_1()
                        .border_color(rgba(a(accent, 0.35)))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(hand(20.).min_w_0().truncate().child(r.title.to_lowercase()))
                        .child(muted(13.).flex_none().child(r.artist.clone()))
                        .when(self.preview_level.0 > 0.05, |d| d.child(icon("volume1", 15.).text_color(rgb(accent)))),
                ),
            );
        }
        page.into_any_element()
    }
}

/// How to get about in the store, drawn: the wheel flips, pulling walks, a tap picks up.
fn ways(now: Instant) -> gpui::Div {
    static FROM: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let t = now.duration_since(*FROM.get_or_init(Instant::now)).as_secs_f32();
    let one = |word: &'static str, d: gpui::Div| div().w(px(66.)).flex().flex_col().items_center().gap(px(3.)).child(d.relative().size(px(44.))).child(hand(17.).child(word));
    let pic = |name: &str, x: f32, y: f32| icon(name, 44.).absolute().left(px(x)).top(px(y));
    // the wheel rolls down and starts over
    let roll = (t * 0.9).fract();
    let wheel = div().absolute().left(px(20.4)).top(px(8.4 + 5.2 * roll)).w(px(3.4)).h(px(6.4)).rounded(px(2.)).bg(rgb(theme::FG)).opacity((roll * 6.).min((1. - roll) * 5.).clamp(0., 1.));
    let sway = (t * 2.4).sin();
    let sides = pic("sides", 0., 0.).opacity(0.45 + 0.4 * sway.abs());
    // down on the beat, up again slowly
    let tap = (t * 0.75).fract();
    let down = if tap < 0.12 { tap / 0.12 } else { (1. - (tap - 0.12) / 0.4).clamp(0., 1.) };
    div()
        .px(px(12.))
        .pt(px(10.))
        .pb(px(8.))
        .rounded(px(18.))
        .bg(rgba(0x101012d8))
        .border_1()
        .border_color(rgba(theme::LINE))
        .flex()
        .gap(px(8.))
        .child(one("flip", div().child(pic("mouse", 0., 0.)).child(wheel)))
        .child(one("walk", div().child(icon("mouse", 26.).absolute().left(px(9. + 2.4 * sway)).top(px(9.))).child(sides)))
        .child(one("pick up", div().child(pic("finger", 0., 3. * down)).child(pic("tap", 0., 0.).opacity(down))))
}

fn hms(secs: f64) -> String {
    let s = secs.max(0.) as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

