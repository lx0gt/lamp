//! Immersive mode: the whole screen is the song. Its cover fills the wall, its colours run round the edge as light,
//! and one of five scenes stands in front. The controls leave when the mouse rests.

use crate::ui::*;
use crate::*;
use gpui::{AnyElement, Div, FontWeight};
use lamp_shelf::canvas::Picture;
use lamp_shelf::immerse::{Immerse, Line, On, FAN, ROWS};
use lamp_shelf::drive::Keys;
use lamp_shelf::viz::{self, Sound, Viz};
use std::sync::{mpsc, Mutex};

/// id, icon, name
pub(crate) const SCENES: [(&str, &str, &str); 5] = [("flow", "beside", "Covers"), ("dial", "dial", "Dial"), ("words", "words", "Lyrics"), ("cinema", "video", "Music video"), ("visuals", "bars", "Visuals")];
const REST: Duration = Duration::from_millis(2800);
/// Width over height of the two pictures that aren't the wall.
const PANEL: f32 = 0.70;
const DIAL: f32 = 1.72;
/// the parts, as the thread hands them over
const WALL: usize = 0;
const SHEET: usize = 1;
const WHEEL: usize = 2;
const VISUAL: usize = 3;

enum Cmd {
    /// which one it is, so a slow older cover can't replace a newer one
    Cover(u64, image::RgbaImage),
    Lines(u64, Vec<Line>, u32, bool),
    Now(Now),
    /// how the music sounds right now
    Heard(Box<lamp_core::sound::Heard>),
    Active(bool),
}
#[derive(Clone, PartialEq)]
struct Now {
    scene: &'static str,
    playing: bool,
    level: Option<f32>,
    beats: u32,
    progress: f32,
    volume: f32,
    light: bool,
    colours: [u32; 3],
    visual: &'static str,
    flashes: bool,
    /// the arrows, for the visual with the car
    keys: Keys,
    hover: Option<usize>,
    tilt: (f32, f32),
    easy: bool,
    /// logical size of the window, and pixels per logical one
    win: (f32, f32),
    sf: f32,
}

type Frames = Arc<Mutex<[Option<Arc<gpui::RenderImage>>; 4]>>;

/// Everything here is drawn on its own thread, each part only as often as it changes.
fn start(rx: mpsc::Receiver<Cmd>, out: Frames, on_frame: impl Fn() + Send + 'static) {
    let _ = std::thread::Builder::new().name("lamp-immersive".into()).spawn(move || {
        let mut m = Immerse::new();
        let (mut now, mut on, mut n, mut last, mut moving) = (None::<Now>, false, 0u32, Instant::now(), true);
        let (mut cover, mut lines) = (0, 0);
        let (mut viz, mut pic): (Option<Viz>, Option<image::RgbaImage>) = (None, None);
        let mut pretend = 0f32;
        let mut heard = Instant::now() - Duration::from_secs(9);
        let mut again = [true; 4];
        loop {
            let first = if on && moving { rx.try_recv().ok() } else { rx.recv().ok() };
            if first.is_none() && !(on && moving) {
                return; // lamp closed
            }
            let woke = !moving;
            for c in first.into_iter().chain(rx.try_iter()) {
                let r = match c {
                    Cmd::Cover(k, p) if k >= cover => {
                        cover = k;
                        again = [true; 4];
                        let c = now.as_ref().map(|n: &Now| n.colours).unwrap_or([0xffb86b, 0xff7a5c, 0x9b6bff]);
                        if let Some(v) = &mut viz {
                            v.set_cover(p.as_raw(), p.width(), p.height());
                        }
                        let r = m.set_cover(p.as_raw(), p.width(), p.height(), [c[0], c[1]]);
                        pic = Some(p);
                        r
                    }
                    Cmd::Lines(k, l, c, stepped) if k >= lines => {
                        lines = k;
                        again = [true; 4];
                        m.set_lines(&l, c, stepped)
                    }
                    Cmd::Cover(..) | Cmd::Lines(..) => Ok(()),
                    Cmd::Now(w) => {
                        (m.playing, m.level, m.light, m.hover, m.tilt_to) = (w.playing, w.level, w.light, w.hover, w.tilt);
                        (m.progress, m.volume) = (w.progress, w.volume);
                        m.set_colours([w.colours[0], w.colours[1]]);
                        if let Some(v) = &mut viz {
                            v.set_colours(w.colours);
                            v.show(w.visual);
                            v.flashes = w.flashes;
                        }
                        m.beat(w.beats);
                        match &now {
                            Some(o) if o.scene == w.scene && o.win == w.win => {
                                again[SHEET] |= o.hover != w.hover;
                                again[WHEEL] |= o.hover != w.hover || o.volume != w.volume || (o.progress - w.progress).abs() > 0.0012;
                                again[WALL] |= o.light != w.light;
                            }
                            _ => again = [true; 4],
                        }
                        now = Some(w);
                        Ok(())
                    }
                    Cmd::Heard(h) => {
                        heard = Instant::now();
                        if let Some(v) = &mut viz {
                            v.hear(Sound { spec: h.spec, wave: h.wave, bass: h.bass, mid: h.mid, high: h.high, level: h.level }, h.beat);
                        }
                        Ok(())
                    }
                    Cmd::Active(a) => {
                        on = a;
                        again = [true; 4];
                        Ok(())
                    }
                };
                if let Err(e) = r {
                    return tracing::error!("immersive: {e:#}");
                }
            }
            let Some(w) = now.clone().filter(|_| on) else {
                moving = false;
                continue;
            };
            let t0 = Instant::now();
            let dt = if woke { 0.016 } else { last.elapsed().as_secs_f32() };
            last = t0;
            moving = m.step(dt);
            n = n.wrapping_add(1);
            let turning = m.turning();
            let due = std::mem::take(&mut again);
            let put = |part: usize, px: anyhow::Result<Vec<u8>>, s: (u32, u32)| match px {
                Ok(px) => {
                    if let Some(i) = art::from_bgra(px, s.0, s.1) {
                        if out.lock().unwrap()[part].replace(i).is_none() {
                            on_frame();
                        }
                    }
                    true
                }
                Err(e) => {
                    tracing::error!("immersive: {e:#}");
                    false
                }
            };
            if w.scene == "visuals" {
                if viz.is_none() {
                    match Viz::new() {
                        Ok(mut v) => {
                            v.set_colours(w.colours);
                            v.show(w.visual);
                            v.flashes = w.flashes;
                            if let Some(p) = &pic {
                                v.set_cover(p.as_raw(), p.width(), p.height());
                            }
                            viz = Some(v);
                        }
                        Err(e) => return tracing::error!("visuals: {e:#}"),
                    }
                }
                let v = viz.as_mut().unwrap();
                v.keys(w.keys);
                if w.playing && heard.elapsed() > Duration::from_millis(1200) {
                    // lamp can't hear this song: move anyway
                    pretend += dt;
                    let b = (pretend * 1.9).fract() < (dt * 1.9);
                    v.hear(Sound::pretend(pretend), b);
                }
                if !v.ready() {
                    std::thread::sleep(Duration::from_millis(16));
                    again[VISUAL] = true;
                    moving = true;
                    continue;
                }
                moving = v.step(dt, w.playing);
                if moving || due[VISUAL] || due[WALL] {
                    let k = (w.sf.max(1.)).min(if w.easy { 800. } else { 1440. } / w.win.0);
                    let s = (((w.win.0 * k) as u32).max(64) & !1, ((w.win.1 * k) as u32).max(64) & !1);
                    if !put(VISUAL, v.draw(s.0, s.1, dt), s) {
                        return;
                    }
                }
                if let Some(rest) = Duration::from_micros(if w.easy { 33_000 } else { 16_400 }).checked_sub(t0.elapsed()) {
                    std::thread::sleep(rest);
                }
                continue;
            }
            // the wall is soft: half the pixels and half the frames look the same
            let mut fine = true;
            if due[WALL] || (moving && n % if w.easy { 4 } else { 2 } == 0) {
                let k = (w.win.0 / 960.).max(1.5);
                let s = (((w.win.0 / k) as u32).max(64), ((w.win.1 / k) as u32).max(64));
                fine &= put(WALL, m.draw_back(s.0, s.1, k, [0., 0., w.win.0, w.win.1]), s);
            }
            let fit = |(a, b): (f32, f32), most: f32| {
                let k = w.sf.min(most / b);
                (((a * k) as u32).max(32) & !1, ((b * k) as u32).max(32) & !1)
            };
            if w.scene == "flow" && (due[SHEET] || turning) {
                let s = fit(panel_size(w.win), 1300.);
                fine &= put(SHEET, m.draw_panel(s.0, s.1), s);
            }
            if w.scene == "dial" && (due[WHEEL] || turning || (w.playing && n % 6 == 0)) {
                let s = fit(dial_size(w.win), 1300.);
                fine &= put(WHEEL, m.draw_dial(s.0, s.1), s);
            }
            if !fine {
                return;
            }
            if let Some(rest) = Duration::from_micros(16_400).checked_sub(t0.elapsed()) {
                std::thread::sleep(rest);
            }
        }
    });
}

fn panel_size(w: (f32, f32)) -> (f32, f32) {
    let h = (w.1 - 210.).clamp(300., 1100.).min(w.0 * 0.36 / PANEL);
    (h * PANEL, h)
}
fn dial_size(w: (f32, f32)) -> (f32, f32) {
    let h = (w.1 - 120.).clamp(300., 1200.).min(w.0 * 0.90 / DIAL);
    (h * DIAL, h)
}

pub(crate) struct Immersive {
    pub on: bool,
    /// lamp made the window full screen, so lamp puts it back
    made_full: bool,
    tx: Option<mpsc::Sender<Cmd>>,
    out: Frames,
    img: [Option<Arc<gpui::RenderImage>>; 4],
    told: Option<Now>,
    seq: u64,
    cover: String,
    lines: (Vec<String>, u32),
    pics: Arc<Mutex<HashMap<String, Arc<Picture>>>>,
    /// only here to work out what the mouse is on
    aim: Immerse,
    hover: Option<usize>,
    tilt: (f32, f32),
    drag: Option<On>,
    panel: Rc<Cell<Bounds<Pixels>>>,
    dial: Rc<Cell<Bounds<Pixels>>>,
    moved: Instant,
    mouse: gpui::Point<Pixels>,
    on_bar: bool,
    bar: lamp_shelf::Spring,
    last: Instant,
    hidden: bool,
    /// which visual is on, since when, and the song it came with
    vis: (usize, Instant, String),
    pub keys: Keys,
    /// when somebody last touched them
    drove: Option<Instant>,
}
impl Immersive {
    pub fn new() -> Self {
        Self {
            on: false,
            made_full: false,
            tx: None,
            out: Frames::default(),
            img: Default::default(),
            told: None,
            seq: 0,
            cover: String::new(),
            lines: Default::default(),
            pics: Default::default(),
            aim: Immerse::new(),
            hover: None,
            tilt: (0., 0.),
            drag: None,
            panel: Rc::default(),
            dial: Rc::default(),
            moved: Instant::now(),
            mouse: Default::default(),
            on_bar: false,
            bar: lamp_shelf::Spring { x: 1., v: 0. },
            last: Instant::now(),
            hidden: false,
            keys: Keys::default(),
            drove: None,
            vis: (0, Instant::now(), String::new()),
        }
    }
    /// The visuals hear the music the moment lamp does.
    pub(crate) fn hear(&self, h: lamp_core::sound::Heard) {
        if let (Some(tx), true) = (&self.tx, self.told.as_ref().is_some_and(|t| t.scene == "visuals")) {
            let _ = tx.send(Cmd::Heard(Box::new(h)));
        }
    }
    fn hide_mouse(&mut self, hide: bool) {
        if hide != self.hidden {
            self.hidden = hide;
            #[cfg(windows)]
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::ShowCursor(!hide as i32);
            }
        }
    }
}

fn frac(b: Bounds<Pixels>, p: gpui::Point<Pixels>) -> (f32, f32) {
    (f32::from(p.x - b.origin.x) / f32::from(b.size.width).max(1.), f32::from(p.y - b.origin.y) / f32::from(b.size.height).max(1.))
}

impl Lamp {
    pub(crate) fn immerse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.im.on {
            return self.leave_immersive();
        }
        if self.queue.current().is_none() {
            window.toggle_fullscreen(); // nothing to be immersed in
            return;
        }
        (self.menu, self.side) = (None, None);
        self.im.on = true;
        self.im.moved = Instant::now();
        self.im.bar = lamp_shelf::Spring { x: 1., v: 0. };
        self.im.made_full = !window.is_fullscreen();
        self.want_full |= self.im.made_full;
        self.blur = true;
        cx.notify();
    }
    pub(crate) fn leave_immersive(&mut self) {
        if std::mem::take(&mut self.im.on) {
            self.want_full |= std::mem::take(&mut self.im.made_full);
            self.im.hide_mouse(false);
            (self.im.drag, self.im.on_bar) = (None, false);
            self.im.keys = Keys::default();
        }
    }
    /// Straight to the visuals, or out of them.
    pub(crate) fn show_visuals(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.im.on && self.settings.scene == "visuals" {
            return self.leave_immersive();
        }
        if self.queue.current().is_none() {
            return self.toast("play something first", cx);
        }
        self.set_scene("visuals");
        if !self.im.on {
            self.immerse(window, cx);
        }
        cx.notify();
    }
    /// An arrow key went down or came up. True if it steers the car, so it does nothing else.
    pub(crate) fn drive(&mut self, key: &str, down: bool) -> bool {
        let there = self.im.on && self.settings.scene == "visuals" && self.im.told.as_ref().is_some_and(|t| t.visual == "drift");
        let k = &mut self.im.keys;
        let which = match key {
            "up" => &mut k.up,
            "down" => &mut k.down,
            "left" => &mut k.left,
            "right" => &mut k.right,
            _ => return false,
        };
        *which = down && there;
        if there {
            self.im.drove = Some(Instant::now());
        }
        there
    }
    /// The visual to show: the one you picked, or a new one now and then and with every song.
    fn visual(&mut self) -> &'static str {
        if let Some(s) = viz::SCENES.iter().find(|s| s.0 == self.settings.visual) {
            return s.0;
        }
        // nobody takes the car away from someone who is driving it
        if self.im.drove.is_some_and(|t| t.elapsed() < Duration::from_secs(15)) {
            return "drift";
        }
        let song = self.queue.current().map(|t| t.id.clone()).unwrap_or_default();
        let every = self.settings.visual_secs;
        if self.im.vis.2 != song || (self.playing && every > 0 && self.im.vis.1.elapsed() > Duration::from_secs(every as u64)) {
            let n = viz::SCENES.len();
            // any but the one that's on
            let step = 1 + (self.opened_at.elapsed().as_micros() as usize) % (n - 1);
            self.im.vis = ((self.im.vis.0 + step) % n, Instant::now(), song);
        }
        viz::SCENES[self.im.vis.0].0
    }
    pub(crate) fn set_scene(&mut self, s: &str) {
        self.settings.scene = s.into();
        self.save_soon = true;
        self.im.hover = None;
        self.im.moved = Instant::now();
    }

    /// Once per redraw, before anything is laid out.
    pub(crate) fn run_immersive(&mut self, window: &mut Window) {
        let looking = self.im.on && self.settings.scene == "visuals";
        if looking != self.snd.looking {
            self.snd.looking = looking;
            self.tell_sound();
        }
        if !self.im.on {
            if self.im.told.take().is_some() {
                if let Some(t) = &self.im.tx {
                    let _ = t.send(Cmd::Active(false));
                }
                *self.im.out.lock().unwrap() = Default::default();
                for i in self.im.img.iter_mut().filter_map(|i| i.take()) {
                    let _ = window.drop_image(i);
                }
            }
            return;
        }
        if self.im.tx.is_none() {
            let (tx, rx) = mpsc::channel();
            let f = self.msg_tx.clone();
            start(rx, self.im.out.clone(), move || {
                let _ = f.try_send(Msg::Frame);
            });
            self.im.tx = Some(tx);
        }
        // here the song's colours are its own, not warmed for the room
        let pal = self.now_art().map(|a| a.1).unwrap_or(self.palette);
        self.accent = pal[0];
        let tx = self.im.tx.clone().unwrap();
        let v = window.viewport_size();
        let scene = SCENES.iter().find(|s| s.0 == self.settings.scene).unwrap_or(&SCENES[0]).0;
        let progress = match self.im.drag {
            Some(On::Time(f)) => f,
            _ if self.dur > 0. && self.ad.is_none() => (self.clock() / self.dur).clamp(0., 1.) as f32,
            _ => 0.,
        };
        let now = Now {
            scene,
            playing: self.playing,
            level: self.level,
            beats: self.beats,
            progress,
            volume: self.volume as f32,
            light: self.settings.edge_light,
            colours: pal,
            visual: self.visual(),
            flashes: self.settings.flashes,
            keys: self.im.keys,
            hover: self.im.hover,
            tilt: self.im.tilt,
            easy: self.settings.easy,
            win: (v.width.into(), v.height.into()),
            sf: window.scale_factor(),
        };
        if self.im.told.is_none() {
            let _ = tx.send(Cmd::Active(true));
        }
        if self.im.told.as_ref() != Some(&now) {
            let _ = tx.send(Cmd::Now(now.clone()));
            self.im.told = Some(now);
        }
        let fresh = std::mem::take(&mut *self.im.out.lock().unwrap());
        for (k, i) in fresh.into_iter().enumerate() {
            if let Some(old) = i.and_then(|i| self.im.img[k].replace(i)) {
                let _ = window.drop_image(old);
            }
        }

        // the cover
        let i = self.queue.current_index().unwrap_or(0);
        let art = self.queue.current().and_then(|t| t.artwork.clone()).unwrap_or_default();
        if art != self.im.cover && !art.is_empty() {
            self.im.cover = art.clone();
            self.im.seq += 1;
            let (tx, k) = (tx.clone(), self.im.seq);
            rt().spawn_blocking(move || {
                if let Ok(p) = art::bytes(&art::sized(&art, 1200)).and_then(|b| art::square(&b, 1024)) {
                    let _ = tx.send(Cmd::Cover(k, p));
                }
            });
        }
        // what's written on the sheet and round the dial
        let next: Vec<Track> = self.queue.tracks().iter().skip(i).take(ROWS.max(FAN + 1)).cloned().collect();
        let ids: Vec<String> = next.iter().map(|t| t.id.clone()).collect();
        if (&ids, pal[0]) != (&self.im.lines.0, self.im.lines.1) {
            let stepped = self.im.lines.0.len() > 1 && ids.first() == self.im.lines.0.get(1) && ids.first() != self.im.lines.0.first();
            self.im.lines = (ids, pal[0]);
            self.im.seq += 1;
            let (k, pics, c) = (self.im.seq, self.im.pics.clone(), pal[0]);
            rt().spawn_blocking(move || {
                let lines = |pics: &HashMap<String, Arc<Picture>>| -> Vec<Line> {
                    next.iter().map(|t| Line { title: t.title.clone(), artist: t.artist_line(), cover: t.artwork.as_ref().and_then(|u| pics.get(u)).cloned() }).collect()
                };
                let have = lines(&pics.lock().unwrap());
                let missing = have.iter().any(|l| l.cover.is_none());
                let _ = tx.send(Cmd::Lines(k, have, c, stepped));
                if !missing {
                    return;
                }
                for u in next.iter().filter_map(|t| t.artwork.clone()) {
                    if pics.lock().unwrap().contains_key(&u) {
                        continue;
                    }
                    if let Some(p) = art::bytes(&art::sized(&u, 200)).and_then(|b| art::square(&b, 176)).ok().and_then(|p| Picture::from_rgba(p.as_raw(), p.width(), p.height())) {
                        let mut all = pics.lock().unwrap();
                        if all.len() > 200 {
                            all.clear();
                        }
                        all.insert(u, Arc::new(p));
                    }
                }
                let all = lines(&pics.lock().unwrap());
                let _ = tx.send(Cmd::Lines(k, all, c, false));
            });
        }

        // the controls leave when the mouse rests somewhere else
        let dt = self.im.last.elapsed().as_secs_f32().min(0.05);
        self.im.last = Instant::now();
        let busy = self.im.on_bar || self.im.drag.is_some() || self.dragging.is_some() || self.menu.is_some() || !self.front;
        let want = if busy || self.im.moved.elapsed() < REST { 1. } else { 0. };
        self.im.bar.step(want, if want > 0.5 { 16. } else { 7. }, dt);
        if (self.im.bar.x - want).abs() > 0.004 {
            window.request_animation_frame();
        }
        self.im.hide_mouse(want < 0.5);
    }

    fn big_clock(&self, h: f32, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let t = chrono::Local::now();
        let hm = t.format(if self.settings.clock24 { "%H:%M" } else { "%-I:%M" }).to_string();
        let c = theme::mix(self.accent, 0xffffff, 0.50);
        div()
            .id("clock")
            .flex()
            .flex_col()
            .items_center()
            .gap(px(h * 0.07))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.settings.clock24 = !this.settings.clock24;
                this.save_soon = true;
                cx.notify();
            }))
            .child(div().text_size(px((h * 0.105).clamp(12.5, 19.))).font_weight(FontWeight::SEMIBOLD).text_color(rgba(theme::a(0xffffff, 0.86))).child(t.format("%A, %-d %B").to_string()))
            .child(div().flex().gap(px(h * 0.055)).children(hm.chars().map(|d| {
                if d == ':' {
                    let dot = || div().size(px(h * 0.085)).rounded_full().bg(rgba(theme::a(c, 0.9)));
                    div().h(px(h)).px(px(h * 0.03)).flex().flex_col().justify_center().gap(px(h * 0.20)).child(dot()).child(dot()).into_any_element()
                } else {
                    gpui::svg().path(SharedString::from(format!("i/digit-{d}.svg"))).w(px(h * 44. / 120.)).h(px(h)).text_color(rgba(theme::a(c, 0.95))).into_any_element()
                }
            })))
    }

    fn named(&mut self, size: f32, center: bool, cx: &mut Context<Self>) -> Div {
        let Some(t) = self.queue.current().cloned() else { return div() };
        let title = match self.ad {
            Some(l) => format!("Advert \u{b7} {} left", view::clock(l)),
            None => t.title.clone(),
        };
        div()
            .max_w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .when(center, |d| d.items_center())
            .gap(px(size * 0.10))
            .child(div().max_w_full().truncate().text_size(px(size)).line_height(relative(1.15)).font_weight(FontWeight::BOLD).when(self.ad.is_some(), |d| d.text_color(rgb(0xffc861))).child(title))
            .child(div().max_w_full().text_size(px(size * 0.56)).text_color(rgba(theme::a(0xffffff, 0.80))).child(self.artist_links("ia", &t, cx)))
    }

    /// The line being sung, by itself.
    fn sung(&self) -> Option<(usize, String)> {
        let id = &self.queue.current()?.id;
        let l = self.lyrics.as_ref().filter(|(i, _)| i == id && self.ad.is_none()).map(|l| &l.1)?;
        let lyrics::Lyrics::Synced(lines) = l else { return None };
        let i = l.current(self.lyric_clock())?;
        Some((i, lines[i].text.clone())).filter(|l| !l.1.is_empty())
    }

    fn scene_flow(&mut self, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        let (pw, ph) = panel_size((w, h));
        let ch = (h * 0.185).clamp(84., 230.);
        let b = self.im.panel.clone();
        let left = pw * 0.86 + 20.;
        let (font, scale) = stage::WORDS.iter().find(|s| s.0 == self.settings.lyric_style).map(|s| (s.1, s.2 / 32.)).unwrap_or((theme::SANS, 1.));
        let line = self.sung();
        let accent = theme::mix(self.accent, 0xffffff, 0.55);
        div()
            .absolute()
            .size_full()
            .child(
                div()
                    .absolute()
                    .left(px(left))
                    .right(px(34.))
                    .top(px((h * 0.055).max(30.)))
                    .bottom(px(112.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(self.big_clock(ch, cx))
                    .child(self.cover_row(cx).mt(px(h * 0.012)))
                    .child(self.named((h * 0.038).clamp(24., 44.), true, cx).flex_none().px(px(20.)))
                    .child(
                        div()
                            .flex_none()
                            .w_full()
                            .h(px((h * 0.085).clamp(48., 88.)))
                            .pt(px(10.))
                            .flex()
                            .justify_center()
                            .text_center()
                            .font_family(font)
                            .text_size(px((h * 0.030).clamp(18., 34.) * scale))
                            .text_color(rgb(accent))
                            .children(line.map(|(i, t)| arrive(("sung", i), div().max_w(px(860.)).truncate().child(t)))),
                    ),
            )
            .child(
                div()
                    .id("sheet")
                    .absolute()
                    .left(px(18.))
                    .top(px((h - 70. - ph) / 2.))
                    .w(px(pw))
                    .h(px(ph))
                    .when(self.im.hover.is_some(), |d| d.cursor_pointer())
                    .child(canvas(move |r, _, _| b.set(r), |_, _, _, _| {}).absolute().size_full())
                    .children(self.im.img[SHEET].clone().map(|i| img(i).absolute().size_full().object_fit(gpui::ObjectFit::Fill)))
                    .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                        let (x, y) = frac(this.im.panel.get(), e.position);
                        this.im.aim.aim(this.im.tilt.0, this.im.tilt.1);
                        let n = this.queue.len() - this.queue.current_index().unwrap_or(0);
                        let on = this.im.aim.row_at(x, y, PANEL).filter(|r| *r < n);
                        if on != this.im.hover {
                            this.im.hover = on;
                            cx.notify();
                        }
                    }))
                    .on_hover(cx.listener(|this, over: &bool, _, cx| {
                        if !*over {
                            this.im.hover = None;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(|this, _, _, cx| if let Some(r) = this.im.hover { this.play_after(r, cx) })),
            )
    }

    /// The song this many places after the one now; 0 pauses it.
    fn play_after(&mut self, r: usize, cx: &mut Context<Self>) {
        let i = self.queue.current_index().unwrap_or(0) + r;
        if r == 0 {
            self.toggle(cx);
        } else if i < self.queue.len() {
            self.queue.jump(i);
            self.start_current(cx);
        }
        cx.notify();
    }

    fn scene_dial(&mut self, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        let (dw, dh) = dial_size((w, h));
        let (x, y) = ((w - dw) / 2., (h - 30. - dh) / 2.);
        // the middle of the dial, and how big its glass is
        let (mx, r) = (x + dw / 2. - 0.42 / DIAL * dh, 0.565 / DIAL * dh);
        let b = self.im.dial.clone();
        let at = |this: &Self, p| {
            let (x, y) = frac(this.im.dial.get(), p);
            this.im.aim.dial_at(x, y, DIAL)
        };
        let pos = match self.im.drag {
            Some(On::Time(f)) => f as f64 * self.dur,
            _ => self.clock(),
        };
        let named = self.named((dh * 0.034).clamp(18., 38.), true, cx);
        div()
            .absolute()
            .size_full()
            .child(
                div()
                    .id("dial")
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(dw))
                    .h(px(dh))
                    .cursor_pointer()
                    .child(canvas(move |r, _, _| b.set(r), |_, _, _, _| {}).absolute().size_full())
                    .children(self.im.img[WHEEL].clone().map(|i| img(i).absolute().size_full().object_fit(gpui::ObjectFit::Fill)))
                    .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                        match at(this, e.position) {
                            Some(On::Volume(v)) => {
                                this.im.drag = Some(On::Volume(v));
                                this.set_volume(v as f64);
                            }
                            Some(On::Time(f)) if this.dur > 0. && this.ad.is_none() => this.im.drag = Some(On::Time(f)),
                            Some(On::Cover) => this.toggle(cx),
                            Some(On::Next(k)) => this.play_after(k, cx),
                            _ => {}
                        }
                        cx.notify();
                    }))
                    .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                        let on = match (at(this, e.position), this.im.drag) {
                            (Some(On::Next(k)), None) if this.queue.current_index().unwrap_or(0) + k < this.queue.len() => Some(k - 1),
                            _ => None,
                        };
                        if on != this.im.hover {
                            this.im.hover = on;
                            cx.notify();
                        }
                    }))
                    .on_scroll(cx.listener(|this, e: &gpui::ScrollEvent, _, cx| {
                        let d = f32::from(e.delta.pixel_delta(px(20.)).y);
                        if d != 0. {
                            this.set_volume(this.volume + d.signum() as f64 * 0.04);
                            cx.notify();
                        }
                    })),
            )
            .child(
                div()
                    .absolute()
                    .left(px(mx - r * 0.72))
                    .w(px(r * 1.44))
                    .top(px(y + dh / 2. + r * 0.34))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(5.))
                    .child(named)
                    .child(div().text_size(px((dh * 0.018).clamp(12.5, 18.))).text_color(rgba(theme::a(0xffffff, 0.72))).child(format!("{} / {}", view::clock(pos), view::clock(self.dur)))),
            )
            .child(div().absolute().top(px(38.)).right(px(48.)).child(self.big_clock((h * 0.10).clamp(56., 120.), cx)))
    }

    fn scene_words(&mut self, w: f32, h: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let side = (w * 0.30).min(h * 0.46);
        let art = self.queue.current().and_then(|t| t.artwork.clone());
        let cover = self.art(art.as_ref(), side, 18., cx).shadow(vec![shadow(0x000000a0, 18., 50., -6.)]);
        div()
            .absolute()
            .size_full()
            .flex()
            .gap(px(w * 0.05))
            .pl(px(w * 0.065))
            .pr(px(w * 0.05))
            .pt(px(30.))
            .pb(px(104.))
            .child(
                div()
                    .w(px(side))
                    .h_full()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(h * 0.030))
                    .child(div().flex().child(self.big_clock((h * 0.105).clamp(54., 130.), cx).items_start()))
                    .child(cover)
                    .child(self.named((h * 0.034).clamp(22., 38.), false, cx)),
            )
            .child(div().flex_1().min_w_0().h_full().child(self.words(false, window, cx)))
    }

    /// The video is a window of its own that nothing can be drawn over, so everything stands round it.
    fn scene_cinema(&mut self, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        let side = (w * 0.21).clamp(210., 340.);
        let art = self.queue.current().and_then(|t| t.artwork.clone());
        let cover = self.art(art.as_ref(), side, 16., cx).shadow(vec![shadow(0x000000a0, 16., 44., -6.)]);
        let named = self.named((h * 0.030).clamp(19., 32.), false, cx);
        let i = self.queue.current_index().unwrap_or(0);
        let next = self.queue.tracks().get(i + 1).cloned();
        let nx = next.map(|t| {
            let c = self.art(t.artwork.as_ref(), 44., 8., cx);
            div().id("im-next").flex().items_center().gap(px(11.)).cursor_pointer().rounded(px(12.)).p(px(6.)).ml(px(-6.)).hover(|s| s.bg(rgba(theme::HOVER))).on_click(cx.listener(|this, _, _, cx| this.play_after(1, cx))).child(c).child(div().min_w_0().flex_1().flex().flex_col().child(div().truncate().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(t.title.clone())).child(muted(12.5).truncate().child(t.artist_line())))
        });
        div()
            .absolute()
            .size_full()
            .flex()
            .gap(px(30.))
            .pt(px(40.))
            .px(px(46.))
            .pb(px(108.))
            .child(
                div()
                    .w(px(side))
                    .h_full()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .child(div().flex().child(self.big_clock((h * 0.11).clamp(56., 140.), cx).items_start()))
                    .child(div().flex().flex_col().gap(px(16.)).child(cover).child(named).children(nx)),
            )
            .child(div().flex_1().min_w_0().h_full().child(self.video(cx)))
    }

    /// Nothing but the picture. The song says its name when it starts, and whenever the controls are out.
    fn scene_visuals(&mut self, cx: &mut Context<Self>) -> Div {
        let bar = self.im.bar.x.clamp(0., 1.);
        let age = self.started.elapsed().as_secs_f32();
        let o = bar.max((1. - (age - 5.) / 1.5).clamp(0., 1.));
        let art = self.queue.current().and_then(|t| t.artwork.clone());
        let cover = self.art(art.as_ref(), 74., 12., cx).shadow(vec![shadow(0x000000a0, 8., 26., -4.)]);
        let named = self.named(27., false, cx);
        let accent = theme::mix(self.accent, 0xffffff, 0.25);
        let on = self.settings.visual.clone();
        let now = self.im.told.as_ref().map(|t| t.visual).unwrap_or_default();
        let pick = |k: &'static str, l: &'static str, lit: bool, cx: &mut Context<Self>| {
            div()
                .id(("visual", k.len() * 40 + l.bytes().map(|b| b as usize).sum::<usize>()))
                .flex_none()
                .px(px(11.))
                .py(px(4.))
                .rounded(px(10.))
                .cursor_pointer()
                .text_size(px(13.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if lit { rgb(accent) } else { rgba(0xffffffc8) })
                .when(lit, |d| d.bg(rgba(theme::a(accent, 0.20))))
                .hover(|s| s.bg(rgba(0xffffff20)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings.visual = k.into();
                    this.save_soon = true;
                    cx.notify();
                }))
                .child(l)
        };
        let shuffle = !viz::SCENES.iter().any(|s| s.0 == on);
        let picks = std::iter::once(pick("shuffle", "shuffle", shuffle, cx)).chain(viz::SCENES.iter().map(|s| pick(s.0, s.0, if shuffle { false } else { s.0 == now }, cx))).collect::<Vec<_>>();
        div()
            .absolute()
            .size_full()
            .child(div().absolute().left(px(40.)).top(px(36.)).max_w(relative(0.6)).flex().items_center().gap(px(18.)).opacity(o).child(cover).child(named))
            .when(bar > 0.02, |d| {
                d.child(
                    div().absolute().bottom(px(104.)).w_full().px(px(28.)).flex().justify_center().opacity(bar).child(
                        div()
                            .id("visual-picks")
                            .max_w(px(1180.))
                            .flex()
                            .flex_wrap()
                            .justify_center()
                            .gap(px(2.))
                            .p(px(6.))
                            .rounded(px(16.))
                            .bg(rgba(0x0d0b0ab8))
                            .on_hover(cx.listener(|this, over: &bool, _, _| {
                                this.im.on_bar = *over;
                                this.im.moved = Instant::now();
                            }))
                            .children(picks),
                    ),
                )
            })
    }

    fn immersive_bar(&mut self, w: f32, cx: &mut Context<Self>) -> Div {
        let accent = theme::mix(self.accent, 0xffffff, 0.25);
        let scene = self.settings.scene.clone();
        let roomy = w > 1000.;
        let styles = matches!(scene.as_str(), "flow" | "words" | "visuals");
        let scenes = div().flex().items_center().gap(px(2.)).children(SCENES.map(|(k, i, name)| {
            round(("scene", i.len() * 31 + k.len()), i, 36., Some(if scene == k { accent } else { theme::FG }), name).when(scene == k, |d| d.bg(rgba(theme::a(accent, 0.18)))).on_click(cx.listener(move |this, _, _, cx| {
                this.set_scene(k);
                cx.notify();
            }))
        }));
        let light = self.settings.edge_light;
        let o = self.im.bar.x.clamp(0., 1.);
        div().absolute().bottom(px(20. - 14. * (1. - o))).w_full().px(px(28.)).flex().justify_center().opacity(o).child(
            glass()
                .id("im-bar")
                .w_full()
                .max_w(px(1180.))
                .h(px(72.))
                .px(px(18.))
                .rounded(px(24.))
                .flex()
                .items_center()
                .gap(px(18.))
                .on_hover(cx.listener(|this, over: &bool, _, _| {
                    this.im.on_bar = *over;
                    this.im.moved = Instant::now();
                }))
                .child(self.transport(cx).flex_none())
                .child(self.time_row(cx).flex_1().min_w_0())
                .when(roomy, |d| d.child(self.loudness(cx).flex_none()))
                .child(div().w(px(1.)).h(px(26.)).bg(rgba(0xffffff24)))
                .child(scenes)
                .child(div().w(px(1.)).h(px(26.)).bg(rgba(0xffffff24)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .when(styles, |d| {
                            d.child(round("im-style", "style", 36., None, "Change the look").on_click(cx.listener(|this, _, _, cx| {
                                let after = |all: Vec<&'static str>, now: &str| all[(all.iter().position(|s| *s == now).unwrap_or(0) + 1) % all.len()].to_string();
                                if this.settings.scene == "visuals" {
                                    let now = this.im.told.as_ref().map(|t| t.visual).unwrap_or_default();
                                    this.settings.visual = after(viz::SCENES.iter().map(|s| s.0).collect(), now);
                                } else if this.settings.scene == "words" {
                                    this.settings.lyric_style = after(stage::WORDS.iter().map(|w| w.0).collect(), &this.settings.lyric_style);
                                } else {
                                    this.settings.cover_style = after(lamp_shelf::flow::STYLES.iter().map(|s| s.1).collect(), &this.settings.cover_style);
                                }
                                this.save_soon = true;
                                cx.notify();
                            })))
                        })
                        .when(scene != "visuals", |d| d.child(round("im-light", "glow", 36., Some(if light { accent } else { theme::FG }), "Light round the edge").on_click(cx.listener(|this, _, _, cx| {
                            this.settings.edge_light = !this.settings.edge_light;
                            this.save_soon = true;
                            cx.notify();
                        }))))
                        .child(round("im-x", "x", 36., None, "Close").on_click(cx.listener(|this, _, _, cx| {
                            this.leave_immersive();
                            cx.notify();
                        }))),
                ),
        )
    }

    pub(crate) fn immersive_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let v = window.viewport_size();
        let (w, h) = (f32::from(v.width), f32::from(v.height));
        let scene = SCENES.iter().position(|s| s.0 == self.settings.scene).unwrap_or(0);
        let body = if self.queue.current().is_none() {
            div().absolute().size_full().flex().items_center().justify_center().child(self.big_clock((h * 0.24).clamp(90., 300.), cx))
        } else {
            match SCENES[scene].0 {
                "dial" => self.scene_dial(w, h, cx),
                "words" => self.scene_words(w, h, window, cx),
                "cinema" => self.scene_cinema(w, h, cx),
                "visuals" => self.scene_visuals(cx),
                _ => self.scene_flow(w, h, cx),
            }
        };
        let bar = self.immersive_bar(w, cx);
        let menu = self.menu.is_some().then(|| self.menu_view(window, cx));
        let drag = self.im.dial.clone();
        div()
            .id("lamp")
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(rgb(0x080605))
            .track_focus(&self.focus)
            .capture_any_mouse_down(cx.listener(|this, _, window, cx| this.keyboard_back(window, cx)))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.on_key(e, window, cx)))
            .on_key_up(cx.listener(|this, e: &gpui::KeyUpEvent, _, cx| {
                if this.drive(&e.keystroke.key, false) {
                    cx.notify();
                }
            }))
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, window, cx| {
                let v = window.viewport_size();
                // Windows repeats the last position now and then: that isn't someone moving the mouse
                if e.position != this.im.mouse {
                    this.im.mouse = e.position;
                    this.im.moved = Instant::now();
                    if this.im.bar.x < 0.99 {
                        cx.notify();
                    }
                }
                this.im.tilt = (f32::from(e.position.x) / f32::from(v.width).max(1.) * 2. - 1., f32::from(e.position.y) / f32::from(v.height).max(1.) * 2. - 1.);
                if e.pressed_button != Some(MouseButton::Left) {
                    (this.im.drag, this.dragging) = (None, None);
                }
                let (x, y) = frac(drag.get(), e.position);
                match (this.im.drag, this.dragging) {
                    (Some(On::Volume(_)), _) => {
                        // the angle is all that counts, however far off the arc the mouse is
                        let v = this.im.aim.around(x, y, DIAL).1;
                        this.im.drag = Some(On::Volume(v));
                        this.set_volume(v as f64);
                    }
                    (Some(On::Time(_)), _) => this.im.drag = Some(On::Time(this.im.aim.around(x, y, DIAL).0)),
                    (_, Some(view::Knob::Seek)) => this.seek_hover = Some(view::along(this.seek_bounds.get(), e.position)),
                    (_, Some(view::Knob::Volume)) => this.set_volume(view::along(this.vol_bounds.get(), e.position)),
                    _ => return,
                }
                cx.notify();
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| {
                let to = match (this.im.drag.take(), this.dragging.take()) {
                    (Some(On::Time(f)), _) => Some(f as f64),
                    (_, Some(view::Knob::Seek)) => this.seek_hover,
                    _ => None,
                };
                if let Some(f) = to.filter(|_| this.dur > 0.) {
                    this.seek(f * this.dur);
                    this.tell_room();
                }
                cx.notify();
            }))
            .children(self.im.img[VISUAL].clone().filter(|_| SCENES[scene].0 == "visuals").or(self.im.img[WALL].clone()).map(|i| img(i).absolute().size_full().object_fit(gpui::ObjectFit::Fill)))
            .child(arrive(("scene-in", scene), div().absolute().size_full().child(body)))
            .child(bar)
            .child(div().absolute().top(px(40.)).w_full().flex().flex_col().items_center().gap(px(8.)).children(self.toasts.iter().map(|t| div().px(px(18.)).py(px(9.)).max_w(px(620.)).rounded(px(15.)).bg(rgba(theme::GLASS_DEEP)).font_family(theme::HAND).text_size(px(19.)).child(t.0.clone()))))
            .children(menu)
            .into_any_element()
    }
}
