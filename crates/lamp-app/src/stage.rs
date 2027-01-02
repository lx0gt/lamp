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
    /// how far through the song it is
    Through(f32),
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
                        Cmd::Style(s) => (f.style, f.named) = (s, s == lamp_shelf::flow::Style::Tape),
                        Cmd::Look(l) => f.look(l),
                        Cmd::State(p, a) => (f.playing, f.accent) = (p, a),
                        Cmd::Beat(b) => f.beat = b,
                        Cmd::Through(t) => f.through = t,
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
    through: f32,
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
            through: 0.,
        }
    }
}

/// The lettering of the words: name, font, how big against the first one.
pub(crate) const WORDS: [(&str, &str, f32); 12] = [
    ("smooth", theme::SANS, 1.),
    ("serif", "Playfair Display", 1.08),
    ("hand", theme::HAND, 1.16),
    ("poster", "Bebas Neue", 1.32),
    ("chrome", "Unbounded", 0.84),
    ("gothic", "Pirata One", 1.24),
    ("neon", "Tilt Neon", 1.06),
    ("spray", "Permanent Marker", 1.02),
    ("glitch", "Anton", 1.06),
    ("typewriter", "Special Elite", 0.92),
    ("chalk", "Cabin Sketch", 1.10),
    ("pixel", "Jersey 10", 1.34),
];

/// Pixels across a cover on the Now page.
const PIC: u32 = lamp_shelf::flow::PIC;

fn key_of(url: &str) -> u64 {
    url.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// A cassette's name, written by hand: it goes where the label doesn't show the cover (see flow.wgsl), ink on nothing.
pub(crate) fn write_on(p: &mut image::RgbaImage, name: &str) {
    use lamp_shelf::canvas::{hand, rgb, Align, Canvas};
    let (w, h) = (PIC, 96);
    let mut c = Canvas::new(w as f32, h as f32, 1.);
    c.rect(0., 0., w as f32, h as f32, 0., rgb(0xffffff, 1.));
    c.text(name, 60., 12., w as f32 - 120., hand(66.), rgb(0x000000, 1.), Align::Left, 0.);
    if let Some(i) = image::RgbaImage::from_raw(w, h, c.rgba()) {
        image::imageops::replace(p, &i, 0, (PIC - h) as i64);
    }
}

impl Lamp {
    pub(crate) fn run_stage(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // the song's cover is needed everywhere: it lights the room
        if let Some(u) = self.queue.current().and_then(|t| t.artwork.clone()) {
            self.cover(Some(&u), view::BIG, cx);
        }
        let on = !self.queue.is_empty() && if self.im.on { matches!(self.scene(), "flow" | "words") && self.settings.cover_style != "dial" } else { self.page == Page::Now && !self.film_framed() };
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
        // the tape runs from one side to the other
        let tape = self.settings.cover_style == "cassette";
        let at = (self.clock() / self.dur.max(1.)).clamp(0., 1.) as f32;
        if tape && (at - self.st.through).abs() > 0.002 {
            self.st.through = at;
            let _ = t.tx.send(Cmd::Through(at));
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
            let u = self.queue.tracks()[j].artwork.clone().unwrap_or_else(|| art::BLANK.into());
            let k = key_of(&u) ^ tape as u64;
            if self.st.sent.get(&(j % 8)) == Some(&(k ^ j as u64)) {
                continue;
            }
            self.st.sent.insert(j % 8, k ^ j as u64);
            let tx = t.tx.clone();
            let named = tape.then(|| self.queue.tracks()[j].title.clone());
            rt().spawn_blocking(move || {
                if let Ok(mut p) = art::bytes(&art::sized(&u, 1200)).and_then(|b| art::square(&b, PIC)) {
                    if let Some(n) = named {
                        write_on(&mut p, &n);
                    }
                    let _ = tx.send(Cmd::Picture(j, k, p));
                }
            });
        }
    }

    pub(crate) fn now_page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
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
        // little room, as with a panel open: the words get the page to themselves
        let tight = self.wide < 520.;
        let (words, film) = (self.settings.show_words, self.film_framed());
        let none = words && self.wordless();
        // over a video it's on the video
        let has_words = words && self.can_sing();
        let under = self.settings.under.clone();
        let lit = theme::mix(self.accent, 0xffffff, 0.12);
        // what the lines mean, then how they're said, then neither
        let (next, hint) = match under.as_str() {
            "" => ("meaning", "What it means"),
            "meaning" => ("sound", "How it's said"),
            _ => ("", "Only the lyrics"),
        };
        let small = has_words.then(|| round("under", "under", 38., (!under.is_empty()).then_some(lit), hint).on_click(cx.listener(move |this, _, _, cx| this.set_under(next, cx))));
        // (a click on one of these is for it alone: what's under them is a button too)
        let grow = (!film).then(|| div().absolute().top(px(6.)).right(px(6.)).occlude().flex().gap(px(4.)).children(small).children(self.film_under().then(|| round("film-small", "shrink", 38., None, "Put the video in a frame").on_click(cx.listener(|this, _, window, cx| this.size_film(false, window, cx))))).child(round("immersive", "grow", 38., None, "Full screen (F)").on_click(cx.listener(|this, _, window, cx| this.immerse(window, cx)))));
        let page = div().relative().size_full().pt(px(8.));
        let page = match (film, words) {
            (true, _) => {
                let line = (words && self.can_sing()).then(|| self.sung_words(cx));
                let beside = (self.settings.show_cover && self.wide > 640.).then(|| {
                    let s = (self.wide * 0.27).clamp(170., 380.);
                    let pic = self.art(t.artwork.as_ref(), s, 18., cx).shadow(vec![shadow(0x000000a0, 18., 46., -10.)]);
                    div()
                        .w(px(s))
                        .flex_none()
                        .flex()
                        .flex_col()
                        .justify_center()
                        .gap(px(5.))
                        .child(pic)
                        .child(div().pt(px(12.)).text_size(px(20.)).line_height(relative(1.2)).font_weight(FontWeight::BOLD).line_clamp(2).text_ellipsis().child(t.title.clone()))
                        .child(muted(14.).min_w_0().child(self.artist_links("nc", &t, cx)))
                });
                page.flex().flex_col().gap(px(6.)).child(div().w_full().flex_1().min_h_0().flex().gap(px(22.)).children(beside).child(div().flex_1().min_w_0().h_full().child(self.video(cx)))).when_some(line, |d, l| d.child(div().flex_none().h(px(104.)).w_full().child(l)))
            }
            (false, w) if !w || none => page.child(self.covers(&t, cx)),
            _ if tight => page.child(self.words(false, cx)),
            _ => page.flex().gap(px(20.)).child(div().h_full().flex_1().min_w_0().child(self.covers(&t, cx))).child(div().h_full().flex_1().min_w_0().child(self.words(false, cx))),
        };
        page.children(grow).into_any_element()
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
                let style = STYLES.iter().find(|s| s.1 == this.settings.cover_style).map(|s| s.0).unwrap_or_default();
            let d = Flow::hit(style, x, f32::from(b.size.width) / f32::from(b.size.height).max(1.));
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
        let mut from = format!("{} {}", if self.parked.is_some() { "From" } else { "Playing from" }, s.name());
        if s == Service::Files && self.disk.lossless(&t.id) {
            from += " \u{b7} lossless";
        }
        let artists = self.artist_links("na", t, cx);
        let album = t.album.clone().filter(|a| !a.is_empty()).map(|n| self.link("nl", n.clone(), find::Place::Album { name: n, artist: t.artists.first().cloned().unwrap_or_default() }, Some(t.service), cx));
        let ad = self.ad;
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .justify_center()
            .child(
                self.cover_row(cx).max_h(px(560.)),
            )
            .children(next.map(|n| {
                div()
                    .id("up-next")
                    .absolute()
                    .left(px(10.))
                    .bottom(px(4.))
                    .max_w(px(220.))
                    .truncate()
                    .text_size(px(12.5))
                    .line_height(px(20.))
                    .text_color(rgb(theme::DIM))
                    .cursor_pointer()
                    .hover(|s| s.text_color(rgb(theme::FG)))
                    .on_click(cx.listener(|this, _, _, cx| this.next(false, cx)))
                    .child(format!("next: {}", n.title))
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .items_center()
                    .gap(px(1.))
                    .px(px(24.))
                    .pb(px(28.))
                    .child(div().flex_none().max_w_full().truncate().text_size(px(29.)).font_weight(FontWeight::BOLD).line_height(px(42.)).when(ad.is_some(), |d| d.text_color(rgb(0xffc861))).child(ad.map(|l| format!("Advert · {} left", view::clock(l))).unwrap_or(t.title.clone())))
                    .child(div().flex_none().text_size(px(16.)).line_height(px(26.)).text_color(rgb(theme::MUTED)).max_w_full().flex().justify_center().gap(px(8.)).min_w_0().child(artists).when_some(album, |d, a| d.child(div().flex_none().child("·")).child(a)))
                    .child(div().flex_none().pt(px(6.)).max_w_full().flex().items_center().gap(px(7.)).text_size(px(13.5)).text_color(rgb(theme::FG)).child(view::badge("now-badge", s, 17.)).child(div().min_w_0().truncate().child(from))),
            )
            .into_any_element()
    }

    // ---------- the words ----------

    pub(crate) fn words(&mut self, center: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let note = |a: &'static str, b: &'static str| div().size_full().flex().flex_col().justify_center().gap(px(6.)).when(center, |d| d.items_center()).child(hand(30.).child(a)).child(muted(14.).child(b)).into_any_element();
        if let Some(left) = self.ad {
            let t = self.queue.current().map(|t| t.title.clone()).unwrap_or_default();
            return div().size_full().flex().flex_col().justify_center().gap(px(8.)).when(center, |d| d.items_center()).child(hand(44.).text_color(rgb(0xffc861)).child("advert")).child(div().text_size(px(17.)).child(format!("{} left, then {t}", view::clock(left)))).into_any_element();
        }
        let id = self.queue.current().map(|t| t.id.clone()).unwrap_or_default();
        let ly = self.lyrics.as_ref().filter(|(i, _)| *i == id).map(|(_, l)| l.clone());
        match ly {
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
            Some(lyrics::Lyrics::Synced(_)) => {}
        }
        self.sung_words(cx).into_any_element()
    }
}
