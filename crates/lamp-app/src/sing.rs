//! The words on screen: lamp-shelf's lyrics, drawn on a thread of their own that keeps the song's time by itself.

use crate::*;
use lamp_shelf::verse::{Choir, Verse, Way};
use std::sync::{mpsc, Mutex};

pub(crate) enum Cmd {
    Words(Vec<Verse>),
    /// the song was here, then; and how fast it runs, 0 when it's stopped
    Clock(f32, Instant, f32),
    Size(u32, u32, f32),
    Way(Way),
    Deep,
    Font(&'static str),
    Light([f32; 3], f32),
    Scroll(f32),
    LetGo,
    Active(bool),
}
pub(crate) struct Sung {
    pub img: Arc<gpui::RenderImage>,
    spots: Vec<(f32, f32, f32)>,
}

#[derive(Default)]
pub(crate) struct Singing {
    tx: Option<mpsc::Sender<Cmd>>,
    out: Arc<Mutex<Option<Sung>>>,
    now: Option<Sung>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// picture pixels for each of the window's
    k: f32,
    on: bool,
    /// no lyrics for this song
    none: bool,
    words: (String, usize, bool, usize),
    clock: Option<(f64, Instant, f64)>,
    size: (u32, u32, u32),
    way: Option<Way>,
    font: &'static str,
    light: (u32, u32),
}

pub(crate) fn start(rx: mpsc::Receiver<Cmd>, out: Arc<Mutex<Option<Sung>>>, on_frame: impl Fn() + Send + 'static) {
    let _ = std::thread::Builder::new().name("lamp-lyrics".into()).spawn(move || {
        let mut c = match Choir::new(&theme::FONTS) {
            Ok(c) => c,
            Err(e) => return tracing::error!("lyrics: {e:#}"),
        };
        let (mut on, mut size, mut last, mut moving) = (false, (0, 0), Instant::now(), true);
        let (mut told, mut now) = ((0f32, Instant::now(), 0f32), 0f32);
        loop {
            let first = if on && moving { rx.try_recv().ok() } else { rx.recv().ok() };
            if first.is_none() && !(on && moving) {
                return; // lamp closed
            }
            let rested = !moving;
            for m in first.into_iter().chain(rx.try_iter()) {
                match m {
                    Cmd::Words(v) => c.set(v),
                    Cmd::Clock(p, at, speed) => told = (p, at, speed),
                    Cmd::Size(w, h, em) => {
                        size = (w, h);
                        c.set_size(w, h, em);
                    }
                    Cmd::Way(w) => c.set_way(w),
                    Cmd::Deep => c.deep = true,
                    Cmd::Font(f) => c.set_font(f),
                    Cmd::Light(l, e) => (c.colour, c.energy) = (l, e),
                    Cmd::Scroll(d) => c.scroll(d),
                    Cmd::LetGo => c.let_go(),
                    Cmd::Active(a) => on = a,
                }
            }
            if !on || size.0 < 16 || size.1 < 16 {
                moving = false;
                continue;
            }
            let t0 = Instant::now();
            let dt = if rested { 0.016 } else { last.elapsed().as_secs_f32() };
            last = t0;
            // the players say where they are now and then, a little early or late: lean toward it, don't jump
            let want = told.0 + told.1.elapsed().as_secs_f32() * told.2;
            let off = want - (now + dt * told.2);
            let next = now + dt * told.2 + off * 0.10;
            // sung words don't get unsung: unless it's somewhere else in the song, it waits rather than going back
            now = if off.abs() > 0.6 { want } else if told.2 > 0. { next.max(now) } else { next };
            moving = c.step(now, dt, told.2 > 0.) || off.abs() > 0.01;
            match c.draw() {
                Ok(px) => {
                    if let Some(img) = art::from_bgra(px, size.0, size.1) {
                        if out.lock().unwrap().replace(Sung { img, spots: c.spots.clone() }).is_none() {
                            on_frame();
                        }
                    }
                }
                Err(e) => return tracing::error!("lyrics: {e:#}"),
            }
            if let Some(rest) = Duration::from_micros(16_400).checked_sub(t0.elapsed()) {
                std::thread::sleep(rest);
            }
        }
    });
}

impl Lamp {
    /// Nobody has written this one's words down.
    pub(crate) fn wordless(&self) -> bool {
        self.ad.is_none() && match (&self.lyrics, self.queue.current()) {
            (Some((i, l)), Some(t)) if *i == t.id => matches!(l, lyrics::Lyrics::None),
            // not known yet: as it was for the song before, so nothing jumps there and back
            _ => self.sing.none,
        }
    }
    /// Words with times are there, and wanted.
    pub(crate) fn can_sing(&self) -> bool {
        let id = self.queue.current().map(|t| t.id.as_str());
        self.settings.show_words && self.ad.is_none() && self.lyrics.as_ref().is_some_and(|(i, l)| Some(i.as_str()) == id && matches!(l, lyrics::Lyrics::Synced(_)))
    }

    /// Once per redraw: tell the lyrics what they need to know, and take their newest picture.
    pub(crate) fn run_sing(&mut self, window: &mut Window) {
        if self.ad.is_none() {
            self.sing.none = self.wordless();
        }
        let on = self.can_sing() && (self.im.on || self.page == Page::Now) && self.connect.is_none();
        if on != self.sing.on {
            self.sing.on = on;
            if on && self.sing.tx.is_none() {
                let (tx, rx) = mpsc::channel();
                let f = self.msg_tx.clone();
                start(rx, self.sing.out.clone(), move || {
                    let _ = f.try_send(Msg::Frame);
                });
                self.sing.tx = Some(tx);
            }
            if let Some(t) = &self.sing.tx {
                let _ = t.send(Cmd::Active(on));
            }
            if !on {
                if let Some(old) = self.sing.now.take() {
                    let _ = window.drop_image(old.img);
                }
            }
        }
        if !on {
            return;
        }
        let Some(tx) = self.sing.tx.clone() else { return };
        let way = if if self.im.on { matches!(self.scene(), "cinema" | "visuals") } else { self.film_framed() } { Way::Over } else { Way::Page };
        if self.sing.way.replace(way) != Some(way) {
            let _ = tx.send(Cmd::Way(way));
        }
        let (_, font, scale) = stage::WORDS.iter().find(|w| w.0 == self.settings.lyric_style).copied().unwrap_or(stage::WORDS[0]);
        if self.sing.font != font {
            self.sing.font = font;
            let _ = tx.send(Cmd::Font(font));
        }
        if let Some((id, lyrics::Lyrics::Synced(l))) = &self.lyrics {
            // (a player that changes its mind about how long the song is doesn't start the words over)
            let tail = self.dur > 0. && l.last().is_some_and(|l| self.dur - l.at > 12.);
            let key = (id.clone(), l.len(), l.iter().any(|l| !l.words.is_empty()), l.iter().map(|l| l.under.len()).sum::<usize>() * 2 + tail as usize);
            if key != self.sing.words {
                let title = self.queue.current().map(|t| t.title.clone()).unwrap_or_default();
                let _ = tx.send(Cmd::Words(lyrics::to_the_end(lyrics::verses(l, &title), if tail { self.dur as f32 } else { 0. })));
                self.sing.words = key;
                self.sing.clock = None;
            }
        }
        let b = self.sing.bounds.get();
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        if w > 20. && h > 20. {
            // a pixel for every one of the screen's: anything less is stretched, and shows it
            let k = window.scale_factor().min(match way {
                Way::Over => 4096. / w,
                Way::Page => (2400. / w).min(2200. / h),
            });
            let em = match way {
                Way::Page => (w * 0.066).clamp(23., 56.),
                Way::Over => h / 3.3,
            } * scale;
            let size = ((w * k) as u32, (h * k) as u32, (em * k * 4.) as u32);
            if size != self.sing.size {
                self.sing.size = size;
                self.sing.k = k;
                let _ = tx.send(Cmd::Size(size.0, size.1, size.2 as f32 / 4.));
            }
        }
        let (pos, speed) = (self.lyric_clock(), if self.playing && !self.loading { self.rate() } else { 0. });
        // only when it isn't where the lyrics would think it is
        let stale = self.sing.clock.is_none_or(|(p, at, was)| was != speed || (p + at.elapsed().as_secs_f64() * was - pos).abs() > 0.02);
        if stale {
            self.sing.clock = Some((pos, Instant::now(), speed));
            let _ = tx.send(Cmd::Clock(pos as f32, Instant::now(), speed as f32));
        }
        let light = (theme::mix(self.accent, 0xffffff, 0.25), (self.level.unwrap_or(0.4) * 8.) as u32);
        if light != self.sing.light {
            self.sing.light = light;
            let c = |s: u32| ((light.0 >> s) & 0xff) as f32 / 255.;
            let _ = tx.send(Cmd::Light([c(16), c(8), c(0)], light.1 as f32 / 8.));
        }
        if let Some(new) = self.sing.out.lock().unwrap().take() {
            if let Some(old) = self.sing.now.replace(new) {
                let _ = window.drop_image(old.img);
            }
        }
    }

    /// The words themselves, filling whatever they're put in. The wheel looks around; a click goes to that line.
    pub(crate) fn sung_words(&mut self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let b = self.sing.bounds.clone();
        let page = self.sing.way == Some(Way::Page);
        // exactly as big as it was drawn, and starting on a whole pixel
        let (at, k, size) = (b.get().origin, self.sing.k.max(0.01), self.sing.size);
        let snap = move |v: f32| ((v * k).round() - v * k) / k;
        div()
            .id("sung")
            .relative()
            .size_full()
            .child(canvas(move |r, _, _| b.set(r), |_, _, _, _| {}).absolute().size_full())
            .when_some(self.sing.now.as_ref().map(|s| s.img.clone()), |d, i| d.child(img(i).absolute().left(px(snap(f32::from(at.x)))).top(px(snap(f32::from(at.y)))).w(px(size.0 as f32 / k)).h(px(size.1 as f32 / k)).object_fit(gpui::ObjectFit::Fill)))
            .when(page, |d| {
                d.cursor_pointer()
                    .on_scroll(cx.listener(|this, e: &gpui::ScrollEvent, _, cx| {
                        cx.stop_propagation();
                        if let Some(t) = &this.sing.tx {
                            let _ = t.send(Cmd::Scroll(f32::from(e.delta.pixel_delta(px(46.)).y) * this.sing.k.max(0.1)));
                        }
                    }))
                    .on_mouse_down(gpui::MouseButton::Right, cx.listener(|this, e: &gpui::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        let y = f32::from(e.position.y - this.sing.bounds.get().origin.y) * this.sing.k;
                        if let Some(at) = this.sing.now.as_ref().and_then(|s| s.spots.iter().find(|s| y >= s.0 && y <= s.1)).map(|s| s.2 as f64) {
                            this.copy_words(at, cx);
                        }
                    }))
                    .on_click(cx.listener(|this, e: &gpui::ClickEvent, _, cx| {
                        let y = f32::from(e.position().y - this.sing.bounds.get().origin.y) * this.sing.k;
                        let Some(at) = this.sing.now.as_ref().and_then(|s| s.spots.iter().find(|s| y >= s.0 && y <= s.1)).map(|s| s.2 as f64) else { return };
                        let n = this.lyric_clock() - this.clock();
                        this.seek((at - n).max(0.));
                        this.tell_room();
                        if let Some(t) = &this.sing.tx {
                            let _ = t.send(Cmd::LetGo);
                        }
                        cx.notify();
                    }))
            })
    }
}
