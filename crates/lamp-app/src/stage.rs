//! The Now page: the song's cover in lamp's 3D light, and the words beside it.

use crate::ui::*;
use crate::*;
use gpui::FontWeight;
use lamp_shelf::flow::{Flow, STYLES};
use std::sync::{mpsc, Mutex};

enum Cmd {
    Go(usize, usize),
    Picture(usize, u64, image::RgbaImage),
    Style(lamp_shelf::flow::Style),
    Look(Option<(f32, f32)>),
    State(bool, u32),
    Beat(f32),
    Size(u32, u32),
    Active(bool),
}

/// The covers, drawn on their own thread and only while something moves.
struct Thread {
    tx: mpsc::Sender<Cmd>,
    out: Arc<Mutex<Option<(Arc<gpui::RenderImage>, (u32, u32))>>>,
}
impl Thread {
    fn start(on_frame: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel::<Cmd>();
        let out: Arc<Mutex<Option<(Arc<gpui::RenderImage>, (u32, u32))>>> = Arc::default();
        let o = out.clone();
        let _ = std::thread::Builder::new().name("lamp-covers".into()).spawn(move || {
            let mut f = match Flow::new() {
                Ok(f) => f,
                Err(e) => return tracing::error!("covers: {e:#}"),
            };
            let (mut size, mut on, mut last, mut moving) = ((900u32, 560u32), false, Instant::now(), true);
            loop {
                let first = if on && moving { rx.try_recv().ok() } else { rx.recv().ok() };
                if first.is_none() && !(on && moving) {
                    return; // lamp closed
                }
                let was_still = !moving;
                for c in first.into_iter().chain(rx.try_iter()) {
                    match c {
                        Cmd::Go(i, n) => f.go(i, n),
                        Cmd::Picture(i, k, p) => f.set_picture(i, k, p.as_raw(), p.width(), p.height()),
                        Cmd::Style(s) => f.style = s,
                        Cmd::Look(l) => f.look(l),
                        Cmd::State(p, a) => (f.playing, f.accent) = (p, a),
                        Cmd::Beat(b) => f.beat = b,
                        Cmd::Size(w, h) => size = (w, h),
                        Cmd::Active(a) => on = a,
                    }
                }
                if !on {
                    moving = false;
                    continue;
                }
                let t0 = Instant::now();
                let dt = if was_still { 0.016 } else { last.elapsed().as_secs_f32() };
                last = t0;
                moving = f.step(dt);
                match f.render(size.0, size.1) {
                    Ok(px) => {
                        if let Some(i) = art::from_bgra(px, size.0, size.1) {
                            if o.lock().unwrap().replace((i, size)).is_none() {
                                on_frame();
                            }
                        }
                    }
                    Err(e) => return tracing::error!("covers: {e:#}"),
                }
                if let Some(rest) = Duration::from_micros(16_400).checked_sub(t0.elapsed()) {
                    std::thread::sleep(rest);
                }
            }
        });
        Self { tx, out }
    }
}

pub(crate) struct StagePage {
    thread: Option<Thread>,
    img: Option<Arc<gpui::RenderImage>>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    asked: (u32, u32),
    on: bool,
    told: (usize, usize, bool, u32, String),
    sent: HashMap<usize, u64>,
    beat: f32,
    /// the words glide to the line being sung
    scroll: ScrollHandle,
    glide: lamp_shelf::Spring,
    last: Instant,
    line: Option<usize>,
    /// scrolled by hand: leave the words alone for a moment
    hands_off: Option<Instant>,
}
impl StagePage {
    pub fn new() -> Self {
        Self {
            thread: None,
            img: None,
            bounds: Rc::default(),
            asked: (0, 0),
            on: false,
            told: Default::default(),
            sent: HashMap::new(),
            beat: 0.,
            scroll: ScrollHandle::new(),
            glide: Default::default(),
            last: Instant::now(),
            line: None,
            hands_off: None,
        }
    }
}

/// How the words show up: name, font, size, what it's like.
pub(crate) const WORDS: [(&str, &str, f32, &str); 14] = [
    ("rise", theme::SANS, 32., "line by line"),
    ("karaoke", "Rubik", 32., "fills word by word"),
    ("marker", theme::HAND, 37., "the midnite one"),
    ("typewriter", "Special Elite", 27., "typed as it's sung"),
    ("echo", "Anton", 33., "album-colour shadows"),
    ("poster", "Bebas Neue", 47., "big and flat"),
    ("cinema", "Playfair Display", 34., "one line at a time"),
    ("neon", theme::HAND, 40., "a tube lights up"),
    // from lx0's lamp
    ("chalk", "Cabin Sketch", 35., "drawn on a blackboard"),
    ("stencil", "Saira Stencil One", 33., "sprayed on"),
    ("vapor", "Monoton", 29., "a retro sunset sign"),
    ("ink", "Rock Salt", 24., "a brush, still wet"),
    ("frost", "Unbounded", 26., "cold wide letters"),
    ("story", "Playfair Display", 35., "a line from a novel"),
];

/// Pixels across a cover on the Now page.
const PIC: u32 = lamp_shelf::flow::PIC;

fn key_of(url: &str) -> u64 {
    url.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

impl Lamp {
    pub(crate) fn run_stage(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // the song's cover is needed everywhere: it lights the room
        if let Some(u) = self.queue.current().and_then(|t| t.artwork.clone()) {
            self.cover(Some(&u), view::BIG, cx);
        }
        let on = !self.queue.is_empty() && if self.im.on { self.settings.scene == "flow" } else { self.page == Page::Now && matches!(self.settings.stage.as_str(), "beside" | "cover") };
        if on != self.st.on {
            self.st.on = on;
            if on && self.st.thread.is_none() {
                let tx = self.msg_tx.clone();
                self.st.thread = Some(Thread::start(move || {
                    let _ = tx.try_send(Msg::Frame);
                }));
                self.st.told = Default::default();
            }
            if let Some(t) = &self.st.thread {
                let _ = t.tx.send(Cmd::Active(on));
            }
        }
        if !on {
            return;
        }
        let Some(t) = &self.st.thread else { return };
        let (i, n) = (self.queue.current_index().unwrap_or(0), self.queue.len());
        let told = (i, n, self.playing, self.accent, self.settings.cover_style.clone());
        if told != self.st.told {
            let style = STYLES.iter().find(|s| s.1 == told.4).map(|s| s.0).unwrap_or_default();
            for c in [Cmd::Go(i, n), Cmd::State(told.2, told.3), Cmd::Style(style)] {
                let _ = t.tx.send(c);
            }
            self.st.told = told;
        }
        if (self.pulse - self.st.beat).abs() > 0.03 {
            self.st.beat = self.pulse;
            let _ = t.tx.send(Cmd::Beat(self.pulse));
        }
        let b = self.st.bounds.get();
        let sf = window.scale_factor();
        let k = (1500. / (f32::from(b.size.width) * sf).max(1.)).min(1.);
        let want = (((f32::from(b.size.width) * sf * k) as u32) & !1, ((f32::from(b.size.height) * sf * k) as u32) & !1);
        if want.0 > 32 && want.1 > 32 && want != self.st.asked {
            self.st.asked = want;
            let _ = t.tx.send(Cmd::Size(want.0, want.1));
        }
        if let Some((img, _)) = t.out.lock().unwrap().take() {
            if let Some(old) = self.st.img.replace(img) {
                let _ = window.drop_image(old);
            }
        }
        // pictures for the covers either side
        for j in i.saturating_sub(lamp_shelf::flow::SIDE)..(i + lamp_shelf::flow::SIDE + 1).min(n) {
            let Some(u) = self.queue.tracks()[j].artwork.clone() else { continue };
            let k = key_of(&u);
            if self.st.sent.get(&(j % 8)) == Some(&(k ^ j as u64)) {
                continue;
            }
            self.st.sent.insert(j % 8, k ^ j as u64);
            let tx = t.tx.clone();
            rt().spawn_blocking(move || {
                if let Ok(p) = art::bytes(&art::sized(&u, 1200)).and_then(|b| art::square(&b, PIC)) {
                    let _ = tx.send(Cmd::Picture(j, k, p));
                }
            });
        }
    }

    pub(crate) fn now_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(t) = self.queue.current().cloned() else {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(14.))
                .child(icon("lamp", 96.).text_color(rgb(theme::DIM)))
                .child(hand(34.).child("nothing playing"))
                .child(solid("now-home", None, "find something").on_click(cx.listener(|this, _, _, cx| this.go(Page::Home, cx))))
                .into_any_element();
        };
        let mode = self.settings.stage.clone();
        let me = cx.entity();
        let tools = div()
            .absolute()
            .top(px(2.))
            .right(px(4.))
            .flex()
            .gap(px(8.))
            .child(segments("stage", &[("beside", "both"), ("words", "lyrics"), ("cover", "cover"), ("video", "video")], &mode, move |k, _, cx| {
                me.update(cx, |this, cx| {
                    this.settings.stage = k.into();
                    this.settings.save();
                    cx.notify();
                })
            }))
            .child(button("immersive", "immersive").child(icon("full", 15.)).tooltip(tip("F")).on_click(cx.listener(|this, _, window, cx| this.immerse(window, cx))))
            .child(button("styles", "looks").child(icon("style", 15.)).on_click(cx.listener(|this, _, _, cx| {
                this.side = if this.side == Some(view::Side::Styles) { None } else { Some(view::Side::Styles) };
                cx.notify();
            })));
        let page = div().relative().size_full().pt(px(46.));
        let page = match mode.as_str() {
            "words" => page.child(div().size_full().flex().justify_center().child(div().h_full().w_full().max_w(px(880.)).child(self.words(true, window, cx)))),
            "cover" => page.child(self.covers(&t, cx)),
            "video" => page.child(self.video(cx)),
            _ => page.flex().gap(px(20.)).child(div().h_full().flex_1().min_w_0().child(self.covers(&t, cx))).child(div().h_full().flex_1().min_w_0().child(self.words(false, window, cx))),
        };
        page.child(tools).into_any_element()
    }

    /// The covers themselves: turn toward the mouse, click one to play it.
    pub(crate) fn cover_row(&mut self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let b = self.st.bounds.clone();
        div()
            .id("covers")
            .relative()
            .w_full()
            .flex_1()
            .min_h_0()
            .cursor_pointer()
            .child(canvas(move |r, _, _| b.set(r), |_, _, _, _| {}).absolute().size_full())
            .when_some(self.st.img.clone(), |d, i| d.child(img(i).absolute().size_full().object_fit(gpui::ObjectFit::Fill)))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, _| {
                let b = this.st.bounds.get();
                let at = (f32::from(e.position.x - b.origin.x) / f32::from(b.size.width).max(1.) * 2. - 1., f32::from(e.position.y - b.origin.y) / f32::from(b.size.height).max(1.) * 2. - 1.);
                if let Some(t) = &this.st.thread {
                    let _ = t.tx.send(Cmd::Look(Some(at)));
                }
            }))
            .on_hover(cx.listener(|this, over: &bool, _, _| {
                if let (false, Some(t)) = (*over, &this.st.thread) {
                    let _ = t.tx.send(Cmd::Look(None));
                }
            }))
            .on_click(cx.listener(|this, e: &gpui::ClickEvent, _, cx| {
                let b = this.st.bounds.get();
                let x = f32::from(e.position().x - b.origin.x) / f32::from(b.size.width).max(1.);
                let y = f32::from(e.position().y - b.origin.y) / f32::from(b.size.height).max(1.);
            let style = STYLES.iter().find(|s| s.1 == this.settings.cover_style).map(|s| s.0).unwrap_or_default();
            let d = Flow::hit(style, x, y, f32::from(b.size.width) / f32::from(b.size.height).max(1.));
            let i = this.queue.current_index().unwrap_or(0) as i32 + d;
                if d == 0 {
                    this.toggle(cx);
                } else if i >= 0 && (i as usize) < this.queue.len() {
                    this.queue.jump(i as usize);
                    this.start_current(cx);
                }
            }))
    }

    fn covers(&mut self, t: &Track, cx: &mut Context<Self>) -> gpui::AnyElement {
        let next = self.queue.tracks().get(self.queue.current_index().unwrap_or(0) + 1).cloned();
        let s = self.voice().unwrap_or(t.service);
        let from = format!("Playing from {}", s.name());
        let artists = self.artist_links("na", t, cx);
        let album = t.album.clone().filter(|a| !a.is_empty()).map(|n| self.link("nl", n.clone(), find::Place::Album { name: n, artist: t.artists.first().cloned().unwrap_or_default() }, Some(t.service), cx));
        let ad = self.ad;
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .child(
                self.cover_row(cx).max_h(px(560.)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(3.))
                    .px(px(24.))
                    .pb(px(18.))
                    .child(div().max_w_full().truncate().text_size(px(29.)).font_weight(FontWeight::BOLD).line_height(relative(1.15)).when(ad.is_some(), |d| d.text_color(rgb(0xffc861))).child(ad.map(|l| format!("Advert · {} left", view::clock(l))).unwrap_or(t.title.clone())))
                    .child(div().text_size(px(16.)).text_color(rgb(theme::MUTED)).max_w_full().flex().justify_center().gap(px(8.)).min_w_0().child(artists).when_some(album, |d, a| d.child(div().flex_none().child("·")).child(a)))
                    .child(div().pt(px(7.)).max_w_full().flex().items_center().gap(px(7.)).text_size(px(13.5)).text_color(rgb(theme::FG)).child(view::badge("now-badge", s, 17.)).child(div().min_w_0().truncate().child(from)))
                    .children(next.map(|n| div().pt(px(2.)).max_w_full().truncate().text_size(px(13.)).text_color(rgb(theme::MUTED)).child(format!("Next: {} · {}", n.title, n.artist_line())))),
            )
            .into_any_element()
    }

    // ---------- the words ----------

    pub(crate) fn words(&mut self, center: bool, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let note = |a: &'static str, b: &'static str| div().size_full().flex().flex_col().justify_center().gap(px(6.)).when(center, |d| d.items_center()).child(hand(30.).child(a)).child(muted(14.).child(b)).into_any_element();
        if let Some(left) = self.ad {
            let t = self.queue.current().map(|t| t.title.clone()).unwrap_or_default();
            return div().size_full().flex().flex_col().justify_center().gap(px(8.)).when(center, |d| d.items_center()).child(hand(44.).text_color(rgb(0xffc861)).child("advert")).child(div().text_size(px(17.)).child(format!("{} left, then {t}", view::clock(left)))).into_any_element();
        }
        let id = self.queue.current().map(|t| t.id.clone()).unwrap_or_default();
        let ly = self.lyrics.as_ref().filter(|(i, _)| *i == id).map(|(_, l)| l.clone());
        let lines = match ly {
            None => {
                return div().size_full().flex().flex_col().justify_center().gap(px(22.)).children((0..6).map(|i| ghost(("ly", i as usize), Some([330., 260., 390., 220., 350., 280.][i]), 26., 9.))).into_any_element();
            }
            Some(lyrics::Lyrics::None) => return note("no lyrics", ""),
            Some(lyrics::Lyrics::Plain(p)) => {
                return div()
                    .id("lyr-plain")
                    .size_full()
                    .overflow_y_scroll()
                    .py(px(60.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .when(center, |d| d.items_center())
                    .child(muted(12.).pb(px(12.)).child("Not synced"))
                    .children(p.lines().map(|l| div().min_h(px(12.)).text_size(px(21.)).font_weight(FontWeight::SEMIBOLD).child(l.to_string())))
                    .into_any_element();
            }
            Some(lyrics::Lyrics::Synced(l)) => l,
        };
        let pos = self.lyric_clock();
        let l = lyrics::Lyrics::Synced(lines.clone());
        let cur = l.current(pos);
        let (style, font, fsize, _) = WORDS.iter().find(|w| w.0 == self.settings.lyric_style).copied().unwrap_or(WORDS[0]);
        let fsize = fsize * if center { 1.14 } else { 1. };

        // glide: aim to hold the sung line a little above the middle
        let dt = self.st.last.elapsed().as_secs_f32().min(0.05);
        self.st.last = Instant::now();
        let free = self.st.hands_off.is_none_or(|t| t.elapsed() > Duration::from_secs(4));
        let view = self.st.scroll.bounds();
        let off = self.st.scroll.offset();
        if free && view.size.height > px(10.) {
            if self.st.hands_off.take().is_some() || self.st.line.is_none() {
                self.st.glide = lamp_shelf::Spring { x: off.y.into(), v: 0. };
            }
            self.st.line = cur.or(Some(0));
            if let Some(b) = self.st.scroll.bounds_for_item(cur.unwrap_or(0) + 1) {
                let y = f32::from(b.origin.y - view.origin.y) + f32::from(b.size.height) / 2.;
                let want = -(y - f32::from(view.size.height) * 0.43).max(0.);
                self.st.glide.step(want, 6.5, dt);
                if (self.st.glide.x - want).abs() > 0.4 {
                    self.st.scroll.set_offset(gpui::point(px(0.), px(self.st.glide.x)));
                    window.request_animation_frame();
                }
            }
        }
        if self.playing && matches!(style, "karaoke" | "typewriter") {
            window.request_animation_frame(); // these move within a line
        }

        let accent = self.accent;
        let pal = self.palette;
        let secs = |i: usize| {
            let next = lines.get(i + 1).map(|l| l.at).unwrap_or(lines[i].at + 5.);
            // a line isn't sung all the way to the next one after a long pause
            (next - lines[i].at).min(0.7 + lines[i].text.chars().count() as f64 * 0.11).max(0.3)
        };
        if style == "cinema" {
            let text = cur.map(|i| lines[i].text.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| "♪".into());
            return div()
                .size_full()
                .relative()
                .rounded(px(18.))
                .overflow_hidden()
                .bg(rgba(0x06050599))
                .child(div().absolute().top_0().w_full().h(relative(0.13)).bg(rgb(0x060505)))
                .child(div().absolute().bottom_0().w_full().h(relative(0.13)).bg(rgb(0x060505)))
                .child(
                    div().absolute().bottom(relative(0.18)).w_full().px(px(40.)).flex().justify_center().text_center().font_family(font).italic().text_size(px(fsize)).line_height(relative(1.25)).child(arrive(("cine", cur.unwrap_or(0)), div().child(text))),
                )
                .into_any_element();
        }
        let vh = f32::from(view.size.height).max(1.);
        let sh = self.st.scroll.clone();
        let scroll_at = move |i: usize| {
            let b = sh.bounds_for_item(i)?;
            let o = sh.offset();
            Some((f32::from(b.origin.y - view.origin.y + o.y), f32::from(b.size.height)))
        };
        let list = lines.iter().enumerate().map(|(i, line)| {
            let d = i as i32 - cur.map(|c| c as i32).unwrap_or(-1);
            let on = d == 0;
            let text = if line.text.is_empty() { "♪".to_string() } else { line.text.clone() };
            let away = d.unsigned_abs() as f32;
            // and it melts away at the top and bottom of the page
            let melt = scroll_at(i + 1).map(|(y, h)| (((y + h * 0.5).min(vh - y - h * 0.5)) / 76.).clamp(0., 1.)).unwrap_or(1.);
            // the further from the sung line, the more it sinks into the dark
            let fade = if on { 1. } else if d < 0 { (0.56 - 0.04 * away).max(0.34) } else { (0.74 - 0.05 * away).max(0.46) };
            let k = (((pos + 0.25 - line.at) / secs(i)) as f32).clamp(0., 1.);
            let at = line.at;
            let base = div()
                .id(("line", i))
                .flex_none()
                .max_w_full()
                .px(px(6.))
                .py(px(2.))
                .rounded(px(12.))
                .cursor_pointer()
                .when(center, |d| d.text_center())
                .hover(|s| s.bg(rgba(theme::HOVER)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let n = this.lyric_clock() - this.clock();
                    this.seek((at - n).max(0.));
                    this.tell_room();
                    this.st.hands_off = None;
                    cx.notify();
                }));
            match style {
                "karaoke" if on => base.child(div().flex().flex_wrap().when(center, |d| d.justify_center()).gap_x(px(fsize * 0.26)).children(fill(&text, k, accent))),
                "typewriter" if on => {
                    let n = (text.chars().count() as f32 * (k * 1.15).min(1.)) as usize;
                    base.child(div().flex().items_end().child(text.chars().take(n).collect::<String>()).child(div().ml(px(3.)).w(px(fsize * 0.45)).h(px(fsize * 0.95)).bg(rgb(accent))))
                }
                "marker" if on => base.child(
                    div().flex().flex_col().when(center, |d| d.items_center()).child(text.clone()).child(gpui::svg().path("i/squiggle.svg").w(px((text.chars().count() as f32 * fsize * 0.36).clamp(60., 300.))).h(px(12.)).text_color(rgb(accent))),
                ),
                "echo" => base.child(div().relative().when(on, |d| {
                    d.children([(3., pal[2]), (2., pal[1]), (1., pal[0])].map(|(k, c)| div().absolute().left(px(k * fsize * 0.055)).top(px(k * fsize * 0.055)).size_full().text_color(rgb(c)).child(text.to_uppercase())))
                }).child(div().relative().child(text.to_uppercase()))),
                "poster" => base.child(text.to_uppercase()).when(on, |d| d.border_b_4().border_color(rgb(accent))),
                "neon" if on => base.child(
                    div().relative()
                        .children([-2.5f32, 2.5].into_iter().flat_map(|o| [(o, 0.), (0., o)]).map(|(x, y)| div().absolute().left(px(x)).top(px(y)).size_full().text_color(rgba(theme::a(accent, 0.34))).child(text.clone())))
                        .child(div().relative().text_color(rgb(theme::mix(accent, 0xffffff, 0.72))).child(text.clone())),
                ),
                "chalk" if on => base.child(div().relative().child(div().absolute().left(px(1.5)).top(px(1.5)).size_full().text_color(rgba(0xffffff24)).child(text.clone())).child(div().relative().text_color(rgb(0xf6f3ea)).border_b_2().border_color(rgba(theme::a(theme::mix(accent, 0xffffff, 0.2), 0.8))).child(text.clone()))),
                "stencil" => base.child(div().relative().when(on, |d| d.child(div().absolute().left(px(2.)).top(px(3.)).size_full().text_color(rgba(0x000000aa)).child(text.to_uppercase()))).child(div().relative().when(on, |d| d.text_color(rgb(accent))).child(text.to_uppercase()))),
                "vapor" if on => base.child(
                    div().relative()
                        .child(div().absolute().left(px(2.5)).top(px(3.)).size_full().text_color(rgba(0x28dcffb0)).child(text.clone()))
                        .child(div().absolute().left(px(-1.)).top(px(-1.5)).size_full().text_color(rgb(0xffe66d)).child(text.clone()))
                        .child(div().relative().text_color(rgb(0xff7ac6)).child(text.clone())),
                ),
                "ink" if on => base.child(div().relative().child(div().absolute().left(px(1.5)).top(px(2.5)).size_full().text_color(rgba(theme::a(accent, 0.85))).child(text.clone())).child(div().relative().child(text.clone()))),
                "frost" if on => base.child(
                    div().relative()
                        .children([(-1.5f32, 0.), (1.5, 0.), (0., 2.)].map(|(x, y)| div().absolute().left(px(x)).top(px(y)).size_full().text_color(rgba(0x8fd3ff55)).child(text.clone())))
                        .child(div().relative().text_color(rgb(0xeaf7ff)).child(text.clone())),
                ),
                "story" => base.italic().when(on, |d| d.border_l_4().border_color(rgb(accent)).pl(px(fsize * 0.5))).child(text),
                _ => base.child(text),
            }
            .opacity(fade * melt)
        });
        div()
            .size_full()
            .relative()
            .child(
                div()
                    .id("words")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.st.scroll)
                    .on_scroll(cx.listener(|this, _, _, _| this.st.hands_off = Some(Instant::now())))
                    .flex()
                    .flex_col()
                    .when(center, |d| d.items_center())
                    .gap(px(fsize * if style == "poster" { 0.12 } else { 0.42 }))
                    .font_family(font)
                    .text_size(px(fsize))
                    .line_height(relative(match style { "poster" => 0.98, "ink" => 1.6, "vapor" => 1.3, _ => 1.18 }))
                    .when(style == "rise", |d| d.font_weight(FontWeight::BOLD))
                    .when(matches!(style, "chalk" | "frost"), |d| d.font_weight(FontWeight::BOLD))
                    .when(style == "karaoke", |d| d.font_weight(FontWeight::EXTRA_BOLD))
                    .child(div().h(relative(0.40)).min_h(px(200.)).flex_none())
                    .children(list)
                    .child(div().h(px(420.)).flex_none()),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(6.))
                    .right(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .rounded(px(12.))
                    .bg(rgba(0x171412d8))
                    .child(round("nudge-", "left", 28., None, "Words are early: show them later").on_click(cx.listener(|this, _, _, cx| this.nudge_lyrics(-0.3, cx))))
                    .child(muted(11.5).child("timing"))
                    .child(round("nudge+", "right", 28., None, "Words are late: show them sooner").on_click(cx.listener(|this, _, _, cx| this.nudge_lyrics(0.3, cx)))),
            )
            .into_any_element()
    }
}

/// Words lit one after another.
fn fill(text: &str, k: f32, accent: u32) -> Vec<gpui::Div> {
    let total = text.chars().count().max(1) as f32;
    let mut seen = 0.;
    text.split_whitespace()
        .map(|w| {
            let n = w.chars().count() as f32 + 1.;
            let f = ((k * total - seen) / n).clamp(0., 1.);
            seen += n;
            div().text_color(rgb(theme::mix(0xa39a8e, theme::mix(accent, 0xffffff, 0.2), f))).child(w.to_string())
        })
        .collect()
}
