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

const SCENES: [&str; 5] = ["flow", "dial", "words", "cinema", "visuals"];
/// What can be put on top of the cover, each one a switch: id, icon, name.
pub(crate) const LOOKS: [(&str, &str, &str); 4] = [("words", "words", "Lyrics"), ("film", "video", "Music video"), ("visuals", "bars", "Visualizer"), ("cover", "sleeve", "Cover")];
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
    Lines(u64, Vec<Line>, bool),
    Now(Now),
    Heard(Heard),
    /// a picture of the music video, as it came from the page
    Film(String),
    Active(bool),
}
/// How the music sounds, how far into the song that is, how fast it goes, and what's known of the song.
struct Heard {
    how: Box<lamp_core::sound::Heard>,
    at: f32,
    rate: f32,
    plan: Arc<lamp_core::shape::Plan>,
    sung: Arc<lamp_shelf::sung::Sung>,
    /// when it's heard, and how much earlier than that the visuals should be
    due: Instant,
    ahead: f32,
}
/// A picture of the video, as the page packs it.
pub(crate) fn still(j: &str) -> Option<image::RgbaImage> {
    use base64::Engine;
    let b = base64::engine::general_purpose::STANDARD.decode(j).ok()?;
    Some(image::load_from_memory_with_format(&b, image::ImageFormat::Jpeg).ok()?.to_rgba8())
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
    captions: bool,
    knobs: lamp_shelf::tune::Knobs,
    /// the song, so the visuals start listening afresh with every new one
    song: String,
    /// where the controls and their list are, for the glass behind them
    panes: [[f32; 6]; 2],
    /// the arrows, for the visual with the car
    keys: Keys,
    hover: Option<usize>,
    tilt: (f32, f32),
    easy: bool,
    /// logical size of the window, and pixels per logical one
    win: (f32, f32),
    sf: f32,
}

/// What the visual on screen thinks of the music.
type Alive = Arc<Mutex<lamp_shelf::tune::Live>>;
type Frames = Arc<Mutex<[Option<Arc<gpui::RenderImage>>; 4]>>;

/// The last twelve seconds of a year and the first half minute of the next: seconds from midnight, and which one begins.
fn new_year(now: chrono::NaiveDateTime) -> Option<(f32, i32)> {
    use chrono::{Datelike, Timelike};
    let y = now.year() + (now.month() == 12) as i32;
    let at = chrono::NaiveDate::from_ymd_opt(y, 1, 1)?.and_hms_opt(0, 0, 0)?;
    let s = (now.with_nanosecond(now.nanosecond() % 1_000_000_000)? - at).num_milliseconds() as f32 / 1000.;
    (-12. ..30.).contains(&s).then_some((s, y))
}
/// From six in the evening of the last day until six in the morning of the first.
fn eve(now: chrono::NaiveDateTime) -> bool {
    use chrono::{Datelike, Timelike};
    (now.month(), now.day()) == (12, 31) && now.hour() >= 18 || (now.month(), now.day()) == (1, 1) && now.hour() < 6
}
/// Everything here is drawn on its own thread, each part only as often as it changes.
fn start(rx: mpsc::Receiver<Cmd>, out: Frames, alive: Alive, on_frame: impl Fn() + Send + 'static) {
    let _ = std::thread::Builder::new().name("lamp-immersive".into()).spawn(move || {
        let mut m = Immerse::new();
        let (mut now, mut on, mut n, mut last, mut moving) = (None::<Now>, false, 0u32, Instant::now(), true);
        let (mut cover, mut lines) = (0, 0);
        let (mut viz, mut pic): (Option<Viz>, Option<image::RgbaImage>) = (None, None);
        let mut pretend = 0f32;
        let mut heard = Instant::now() - Duration::from_secs(9);
        let mut again = [true; 4];
        // how many pixels wide the visuals are drawn, how many they may be, and how long that has been taking
        let (mut wide, mut tall, mut took, mut spent) = (1440f32, 1920f32, 1f32, Vec::with_capacity(90));
        // measured, but still on its way to the speakers
        let mut coming: std::collections::VecDeque<Heard> = Default::default();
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
                    Cmd::Lines(k, l, stepped) if k >= lines => {
                        lines = k;
                        again = [true; 4];
                        m.set_lines(&l, stepped)
                    }
                    Cmd::Cover(..) | Cmd::Lines(..) => Ok(()),
                    Cmd::Film(j) => {
                        if let (Some(v), Some(p)) = (&mut viz, still(&j)) {
                            v.film(p.as_raw(), p.width(), p.height());
                        }
                        Ok(())
                    }
                    Cmd::Now(w) => {
                        (m.playing, m.level, m.light, m.hover, m.tilt_to) = (w.playing, w.level, w.light, w.hover, w.tilt);
                        (m.progress, m.volume) = (w.progress, w.volume);
                        m.set_colours([w.colours[0], w.colours[1]]);
                        if let Some(v) = &mut viz {
                            v.set_colours(w.colours);
                            v.show(w.visual);
                            v.flashes = w.flashes;
                            v.captions = w.captions;
                            v.tune(w.knobs);
                            v.panes = w.panes;
                            if now.as_ref().is_some_and(|o| o.song != w.song) {
                                v.new_song();
                                coming.clear();
                            }
                        }
                        m.beat(w.beats);
                        match &now {
                            Some(o) if o.scene == w.scene && o.win == w.win => {
                                again[VISUAL] |= o.panes != w.panes;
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
                        if viz.is_some() && coming.len() < 200 {
                            coming.push_back(h);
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
            while coming.front().is_some_and(|c| c.due <= t0) {
                if let (Some(c), Some(v)) = (coming.pop_front(), &mut viz) {
                    let h = c.how;
                    v.plan(c.plan);
                    v.sing(c.sung);
                    v.ahead(c.ahead);
                    v.place(c.at, c.rate);
                    v.hear(Sound { spec: h.spec, wave: h.wave, bass: h.bass, mid: h.mid, high: h.high, level: h.level }, h.beat);
                }
            }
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
                            v.captions = w.captions;
                            v.tune(w.knobs);
                            v.panes = w.panes;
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
                let clock = chrono::Local::now().naive_local();
                v.year(new_year(clock));
                v.eve = eve(clock);
                moving = v.step(dt, w.playing) || !coming.is_empty();
                *alive.lock().unwrap() = v.live();
                if moving || due[VISUAL] || due[WALL] {
                    // sharper on a big screen, for a graphics card that has time for it
                    if !w.easy && w.win.0 * w.sf >= wide {
                        spent.push(took);
                        if spent.len() == 90 {
                            spent.sort_by(f32::total_cmp);
                            let usual = spent[60];
                            (wide, tall) = match () {
                                _ if usual > 0.013 && wide > 1440. => (1440., 1440.),
                                _ if usual < 0.007 && wide < tall => (1920., 1920.),
                                _ => (wide, tall),
                            };
                            spent.clear();
                        }
                    }
                    let k = (w.sf.max(1.)).min(if w.easy { 800. } else { wide } / w.win.0);
                    let s = (((w.win.0 * k) as u32).max(64) & !1, ((w.win.1 * k) as u32).max(64) & !1);
                    let from = Instant::now();
                    if !put(VISUAL, v.draw(s.0, s.1, dt), s) {
                        return;
                    }
                    took = from.elapsed().as_secs_f32();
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
                // twice as fine as the screen: the lettering stands at an angle
                let (a, b) = panel_size(w.win);
                let k = if w.easy { w.sf } else { (w.sf * 2.).min(2400. / b).max(w.sf) };
                let s = (((a * k).round() as u32).max(32) & !1, ((b * k).round() as u32).max(32) & !1);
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
/// The controls: left, top, width, height.
fn bar_rect(w: (f32, f32), o: f32) -> [f32; 4] {
    let wide = (w.0 - 56.).min(1180.);
    [(w.0 - wide) / 2., w.1 - 20. + 14. * (1. - o) - 72., wide, 72.]
}
/// The little explorer, on the right.
fn find_rect(w: (f32, f32), o: f32) -> [f32; 4] {
    let r = bar_rect(w, o);
    let wide = 392f32.min(w.0 * 0.42);
    [r[0] + r[2] - wide, 30., wide, r[1] - 44.]
}
const LIST: f32 = 184.;
const ROW: f32 = 34.;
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
    alive: Alive,
    img: [Option<Arc<gpui::RenderImage>>; 4],
    told: Option<Now>,
    seq: u64,
    cover: String,
    lines: Vec<String>,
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
    /// which visual shuffle is on, since when, and the song it came with
    vis: (&'static str, Instant, String),
    /// "auto" has made up its mind about this one
    pub settled: bool,
    /// those shuffle has yet to show
    bag: Vec<&'static str>,
    /// the list of looks is open, over the controls
    pub picking: bool,
    /// looking for what to play next
    pub finding: bool,
    /// the little equalizer is open
    pub tuned: bool,
    /// the volume was just turned with the wheel
    turned: Option<Instant>,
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
            alive: Default::default(),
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
            vis: ("", Instant::now(), String::new()),
            settled: false,
            bag: vec![],
            picking: false,
            finding: false,
            tuned: false,
            turned: None,
        }
    }
    pub(crate) fn moved_now(&mut self) {
        self.moved = Instant::now();
    }
    pub(crate) fn live(&self) -> lamp_shelf::tune::Live {
        *self.alive.lock().unwrap()
    }
    /// The visual that's on screen.
    pub(crate) fn showing(&self) -> &'static str {
        self.told.as_ref().map_or("", |t| t.visual)
    }
    /// The visuals hear the music the moment you do. `late`: how long that is from now, in seconds.
    pub(crate) fn hear(&self, h: lamp_core::sound::Heard, at: f32, rate: f32, plan: Arc<lamp_core::shape::Plan>, sung: Arc<lamp_shelf::sung::Sung>, late: f32) {
        if let (Some(tx), true) = (&self.tx, self.told.as_ref().is_some_and(|t| t.scene == "visuals")) {
            let due = Instant::now() + Duration::from_secs_f32(late.clamp(0., 1.));
            let _ = tx.send(Cmd::Heard(Heard { how: Box::new(h), at, rate, plan, sung, due, ahead: (-late).clamp(0., 0.3) }));
        }
    }
    pub(crate) fn visual(&self) -> Option<Arc<gpui::RenderImage>> {
        self.img[VISUAL].clone()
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
        if self.film_under() {
            self.settings.film_big = true; // it stays behind everything
        }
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
            (self.im.drag, self.im.on_bar, self.im.picking, self.im.finding) = (None, false, false, false);
            self.im.keys = Keys::default();
        }
    }
    /// Straight to the visuals, or out of them.
    pub(crate) fn show_visuals(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.im.on && self.settings.show_vis {
            // on already: off again, and out if that's all there was
            self.flip_look("visuals");
            return cx.notify();
        }
        if self.queue.current().is_none() {
            return self.toast("play something first", cx);
        }
        (self.settings.show_vis, self.settings.show_film) = (true, false);
        self.save_soon = true;
        if !self.im.on {
            self.immerse(window, cx);
        }
        cx.notify();
    }
    /// An arrow key, or one of WASD, went down or came up. True if it steers the car, so it does nothing else.
    pub(crate) fn drive(&mut self, key: &str, down: bool) -> bool {
        let there = self.im.on && self.settings.show_vis && self.im.told.as_ref().is_some_and(|t| t.visual == "drift");
        let k = &mut self.im.keys;
        let which = match key {
            "up" | "w" => &mut k.up,
            "down" | "s" => &mut k.down,
            "left" | "a" => &mut k.left,
            "right" | "d" => &mut k.right,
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
        if self.settings.visual == "auto" {
            if self.im.vis.2 != song {
                (self.im.vis.1, self.im.vis.2, self.im.settled) = (Instant::now(), song, false);
            }
            // what's on stays until lamp has looked up what kind of song this is, or a moment
            if !self.im.settled && (self.im.vis.0.is_empty() || self.knows_kind() || self.im.vis.1.elapsed() > Duration::from_secs(3)) {
                self.im.vis.0 = self.goes_with();
                self.im.settled = self.knows_kind() || self.im.vis.1.elapsed() > Duration::from_secs(3);
            }
            return self.im.vis.0;
        }
        let every = self.settings.visual_secs;
        if self.im.vis.2 != song || (self.playing && every > 0 && self.im.vis.1.elapsed() > Duration::from_secs(every as u64)) {
            self.im.vis = (self.draw_visual(), Instant::now(), song);
        }
        self.im.vis.0
    }
    /// A small picture of the video came in, for the stage.
    pub(crate) fn film_came(&mut self, j: String, cx: &mut Context<Self>) {
        if self.film_in_pocket() {
            self.pocket_still = (self.pocket_still.0 + 1, Some(j.clone().into()));
            if let Some(h) = self.island {
                // (only that window: nothing else of lamp's changed)
                cx.defer(move |cx| drop(h.update(cx, |_, _, cx| cx.notify())));
            }
        }
        if let (Some(t), true) = (&self.im.tx, self.film_on_stage()) {
            let _ = t.send(Cmd::Film(j));
        }
    }
    /// The visual that's on, whoever picked it.
    pub(crate) fn on_visual(&self) -> &'static str {
        self.im.told.as_ref().filter(|_| self.im.on && self.settings.show_vis).map_or("", |t| t.visual)
    }
    /// What goes with this song. The same song always gets the same one.
    fn goes_with(&self) -> &'static str {
        use lamp_core::night::Night::*;
        let night = self.night();
        let l: &[&'static str] = match night {
            Rave | Club | Rap | Band | Pop | Gulf | Disco if self.slow() => &["highway", "rain", "rave", "sea"],
            Rave => &["rave", "highway", "rave", "void", "acid"],
            Club => &["rave", "highway", "tunnel"],
            Meet => &["drift", "highway", "rave"],
            Band => &["rave", "bones", "rave", "embers"],
            Rap => &["rave", "highway", "walk"],
            Gulf => &["rave", "highway", "drift"],
            Disco => &["rave", "bones", "mirror"],
            Pop => &["rave", "glass", "cat"],
            Yard => &["rave", "rave", "bones"],
            Hall => &["rave", "void", "sea"],
            Lounge => &["rave", "record"],
            Den => &["rave", "rain", "lava"],
            Camp => &["rave", "field"],
            Beach => &["rave", "highway", "field"],
            Wedding => &["rave", "rave", "highway"],
        };
        let own = self.queue.current().map_or(0., |t| lamp_core::shape::Plan::default().of_song(&matching::key(t)).own);
        l[((own * 5.31).fract() * l.len() as f32) as usize % l.len()]
    }
    /// The next one out of the bag. Every visual gets its turn before one comes back.
    fn draw_visual(&mut self) -> &'static str {
        let now = self.im.told.as_ref().map(|t| t.visual).unwrap_or(self.im.vis.0);
        if self.im.bag.iter().all(|s| *s == now) {
            self.im.bag = viz::SCENES.iter().map(|s| s.0).collect();
        }
        self.im.bag.retain(|s| *s != now);
        let n = self.im.bag.len();
        self.im.bag.swap_remove(self.opened_at.elapsed().as_micros() as usize / 7 % n)
    }
    /// Someone picked one. Shuffle is a new one straight away, every time it's pressed.
    pub(crate) fn choose_visual(&mut self, k: &str) {
        self.settings.visual = k.into();
        self.save_soon = true;
        self.im.settled = false;
        if k == "shuffle" {
            let song = self.queue.current().map(|t| t.id.clone()).unwrap_or_default();
            self.im.vis = (self.draw_visual(), Instant::now(), song);
            self.im.drove = None;
        }
    }
    /// The wheel is the volume here, except where there's something to scroll.
    pub(crate) fn wheel_volume(&mut self, e: &gpui::ScrollEvent, cx: &mut Context<Self>) {
        let d = f32::from(e.delta.pixel_delta(px(20.)).y);
        if d != 0. {
            let step = d / glide::NOTCH * 0.05;
            self.set_volume((self.volume + step as f64).clamp(0., 1.));
            self.im.turned = Some(Instant::now());
            cx.notify();
        }
    }
    /// What the full screen shows, from the switches that are on.
    pub(crate) fn scene(&self) -> &'static str {
        let s = &self.settings;
        match () {
            _ if s.show_vis => "visuals",
            // until the picture is there, everything stays as it was
            _ if self.film_on() && self.film_ready() => "cinema",
            _ if s.show_words && !self.wordless() => "words",
            _ if s.cover_style == "dial" => "dial",
            _ => "flow",
        }
    }
    pub(crate) fn has_look(&self, k: &str) -> bool {
        match k {
            "words" => self.settings.show_words && !self.wordless(),
            // on its own it's always there
            "cover" => self.settings.show_cover || !self.film_on() && !self.settings.show_vis,
            "film" => self.film_on(),
            _ => self.settings.show_vis,
        }
    }
    /// Why this song can't show it, if it can't. The switch stays on for the next one that can.
    fn no_look(&self, k: &str) -> Option<&'static str> {
        match k {
            "words" if self.wordless() => Some("No lyrics for this song"),
            "film" if self.filmless() => Some("No music video for this song"),
            _ => None,
        }
    }
    /// Pressing one that's on turns it off. The words go with anything; the video and the visuals take turns.
    pub(crate) fn flip_look(&mut self, k: &str) {
        if self.no_look(k).is_some() {
            return;
        }
        let on = if k == "cover" { !self.settings.show_cover } else { !self.has_look(k) };
        let s = &mut self.settings;
        match k {
            "words" => s.show_words = on,
            "cover" => s.show_cover = on,
            "film" => (s.show_film, s.show_vis) = (on, s.show_vis && !on),
            _ => (s.show_vis, s.show_film) = (on, s.show_film && !on),
        }
        self.save_soon = true;
        self.im.hover = None;
        self.im.picking = false;
        self.im.moved = Instant::now();
    }

    /// Once per redraw, before anything is laid out.
    pub(crate) fn run_immersive(&mut self, window: &mut Window) {
        let looking = self.im.on && self.settings.show_vis || self.settings.rgb_on || self.settings.hue_on;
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
            start(rx, self.im.out.clone(), self.im.alive.clone(), move || {
                let _ = f.try_send(Msg::Frame);
            });
            self.im.tx = Some(tx);
        }
        // here the song's colours are its own, not warmed for the room
        let pal = self.now_art().map(|a| a.1).unwrap_or(self.palette);
        self.accent = theme::lit(pal[0]);
        let tx = self.im.tx.clone().unwrap();
        let v = window.viewport_size();
        let scene = self.scene();
        let progress = match self.im.drag {
            Some(On::Time(f)) => f,
            _ if self.dur > 0. && self.ad.is_none() => (self.clock() / self.dur).clamp(0., 1.) as f32,
            _ => 0.,
        };
        // beside the words the dial is still the dial, only smaller
        let half = scene == "words" && self.settings.cover_style == "dial";
        let now = Now {
            scene: if half { "dial" } else { scene },
            playing: self.playing,
            level: self.level,
            beats: self.beats,
            progress,
            volume: self.volume as f32,
            light: self.settings.edge_light,
            colours: pal,
            visual: self.visual(),
            flashes: self.settings.flashes,
            captions: self.can_sing(),
            knobs: self.knobs(),
            song: self.queue.current().map(|t| t.id.clone()).unwrap_or_default(),
            panes: self.panes((v.width.into(), v.height.into())),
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
        let next: Vec<Track> = self.queue.tracks().iter().skip(i).take(ROWS.max(FAN) + 1).cloned().collect();
        let ids: Vec<String> = next.iter().map(|t| t.id.clone()).collect();
        if ids != self.im.lines {
            let stepped = self.im.lines.len() > 1 && ids.first() == self.im.lines.get(1) && ids.first() != self.im.lines.first();
            self.im.lines = ids;
            self.im.seq += 1;
            let (k, pics) = (self.im.seq, self.im.pics.clone());
            rt().spawn_blocking(move || {
                let lines = |pics: &HashMap<String, Arc<Picture>>| -> Vec<Line> {
                    next.iter().map(|t| Line { title: t.title.clone(), artist: t.artist_line(), cover: t.artwork.as_ref().and_then(|u| pics.get(u)).cloned() }).collect()
                };
                let have = lines(&pics.lock().unwrap());
                let missing = have.iter().any(|l| l.cover.is_none());
                let _ = tx.send(Cmd::Lines(k, have, stepped));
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
                let _ = tx.send(Cmd::Lines(k, all, false));
            });
        }

        // the controls leave when the mouse rests somewhere else
        let dt = self.im.last.elapsed().as_secs_f32().min(0.05);
        self.im.last = Instant::now();
        let busy = self.im.on_bar || self.im.finding || self.im.drag.is_some() || self.dragging.is_some() || self.menu.is_some() || !self.front;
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
            .child(div().font_family("Unbounded").font_weight(FontWeight::BOLD).text_size(px(h * 0.80)).line_height(px(h * 0.80)).text_color(rgb(c)).child(hm))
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

    fn scene_flow(&mut self, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        let (pw, ph) = panel_size((w, h));
        let ch = (h * 0.185).clamp(84., 230.);
        let b = self.im.panel.clone();
        let left = pw * 0.86 + 20.;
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
                    .child(self.named((h * 0.038).clamp(24., 44.), true, cx).flex_none().px(px(20.))),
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
                        let on = this.im.aim.row_at(x, y, PANEL).filter(|r| r + 1 < n);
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
                    .on_click(cx.listener(|this, _, _, cx| if let Some(r) = this.im.hover { this.play_after(r + 1, cx) })),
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
            .when(self.scene() == "dial", |d| d.child(div().absolute().top(px(38.)).right(px(48.)).child(self.big_clock((h * 0.10).clamp(56., 120.), cx))))
    }

    /// The words, and the cover beside them however it stands.
    fn scene_words(&mut self, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        let half = w * 0.47;
        let left = div().absolute().left_0().top_0().w(px(half)).h_full();
        let left = if self.settings.cover_style == "dial" {
            left.child(self.scene_dial(half + 70., h, cx))
        } else {
            left.pl(px(w * 0.03)).pt(px((h * 0.075).max(34.))).pb(px(116.)).flex().flex_col().items_center().child(self.big_clock((h * 0.13).clamp(64., 170.), cx)).child(self.cover_row(cx).mt(px(h * 0.012))).child(self.named((h * 0.034).clamp(22., 38.), true, cx).flex_none().px(px(16.)))
        };
        div().absolute().size_full().child(left).child(div().absolute().left(px(half + w * 0.02)).right(px(w * 0.035)).top(px(24.)).bottom(px(104.)).child(self.words(false, cx)))
    }

    /// The cover, standing there the whole time: on the left, clear of the words and the controls.
    fn cover_card(&mut self, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        let s = (h * 0.38).min(w * 0.26).clamp(150., 460.);
        let art = self.queue.current().and_then(|t| t.artwork.clone());
        let pic = self.art(art.as_ref(), s, 18., cx).shadow(vec![shadow(0x000000b0, 24., 60., -10.), shadow(theme::a(self.accent, 0.30), 0., 70., -14.)]);
        let named = self.named((s * 0.085).clamp(17., 32.), false, cx);
        div()
            .absolute()
            .left(px((w * 0.045).max(36.)))
            .top(px((h - s) * 0.44 - 20.))
            .w(px(s))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(div().id("card").cursor_pointer().on_click(cx.listener(|this, _, _, cx| this.toggle(cx))).child(pic))
            .child(named)
    }

    /// The video behind everything: dark at the top and bottom, so what's on it can be read.
    fn scene_film(&mut self, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        let b = self.video_bounds.clone();
        let live = self.film_live();
        let bar = self.im.bar.x.clamp(0., 1.);
        let art = self.queue.current().and_then(|t| t.artwork.clone());
        let cover = self.art(art.as_ref(), 74., 12., cx).shadow(vec![shadow(0x000000a0, 8., 26., -4.)]);
        let named = self.named(27., false, cx);
        // elsewhere than on Windows nothing can be drawn over a video, so it leaves room for the rest
        let below = if cfg!(windows) { 0. } else { 230. };
        let card = self.settings.show_cover.then(|| self.cover_card(w, h, cx));
        let shade = |deg: f32, k: u32| gpui::linear_gradient(deg, gpui::linear_color_stop(rgba(k), 0.), gpui::linear_color_stop(rgba(0x00000000), 1.));
        let line = self.film_line();
        div()
            .absolute()
            .size_full()
            .child(canvas(move |r, _, _| b.set(r), |_, _, _, _| {}).absolute().top_0().left_0().w_full().h(px(h - below)))
            .when(!live, |d| d.child(div().absolute().size_full().flex().items_center().justify_center().child(div().text_size(px(16.)).text_color(rgba(0xffffffb0)).child(line))))
            .child(div().absolute().top_0().w_full().h(px(h * 0.30)).bg(shade(180., 0x000000b8)))
            .child(div().absolute().bottom_0().w_full().h(px(h * 0.46)).bg(shade(0., 0x000000d8)))
            .when(card.is_none(), |d| d.child(div().absolute().left(px(40.)).top(px(36.)).max_w(px(w * 0.6)).flex().items_center().gap(px(18.)).opacity(bar).child(cover).child(named)))
            .when(card.is_some(), |d| d.child(div().absolute().left_0().top_0().h_full().w(px(w * 0.42)).bg(shade(90., 0x000000a8))))
            .children(card)
            .child(div().absolute().right(px(34.)).top(px(34.)).opacity(bar).child(round("film-small", "shrink", 42., None, "Put it back in its frame").on_click(cx.listener(|this, _, window, cx| this.size_film(false, window, cx)))))
            .when(self.can_sing(), |d| d.child(div().absolute().bottom(px(118.)).w_full().h(px((h * 0.17).clamp(84., 190.))).child(self.sung_words(cx))))
    }

    /// The video in its frame, with everything standing round it.
    fn scene_cinema(&mut self, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        if self.settings.film_big {
            return self.scene_film(w, h, cx);
        }
        let sing = self.can_sing();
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
            .child(div().flex_1().min_w_0().h_full().flex().flex_col().gap(px(8.)).child(div().flex_1().min_h_0().w_full().child(self.video(cx))).when(sing, |d| d.child(div().flex_none().w_full().h(px((h * 0.15).clamp(80., 160.))).child(self.sung_words(cx)))))
    }

    /// Nothing but the picture. The song says its name when it starts, and whenever the controls are out.
    fn scene_visuals(&mut self, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        let bar = self.im.bar.x.clamp(0., 1.);
        let age = self.started.elapsed().as_secs_f32();
        let o = bar.max((1. - (age - 5.) / 1.5).clamp(0., 1.));
        let card = self.settings.show_cover.then(|| self.cover_card(w, h, cx));
        let art = self.queue.current().and_then(|t| t.artwork.clone());
        let cover = self.art(art.as_ref(), 74., 12., cx).shadow(vec![shadow(0x000000a0, 8., 26., -4.)]);
        let named = self.named(27., false, cx);
        div()
            .absolute()
            .size_full()
            .when(card.is_none(), |d| d.child(div().absolute().left(px(40.)).top(px(36.)).max_w(relative(0.6)).flex().items_center().gap(px(18.)).opacity(o).child(cover).child(named)))
            .children(card)
            .when(self.can_sing(), |d| d.child(div().absolute().bottom(px(118.)).w_full().h(px((h * 0.17).clamp(84., 190.))).child(self.sung_words(cx))))
    }

    /// The looks the scene on screen comes in, and which is on.
    fn looks(&self) -> (Vec<(&'static str, String)>, String) {
        if self.settings.show_vis {
            let known = viz::SCENES.iter().any(|s| s.0 == self.settings.visual);
            let known = known || self.settings.visual == "auto";
            let all = [("auto", "auto".to_string()), ("shuffle", "shuffle".to_string())].into_iter().chain(viz::SCENES.iter().map(|s| (s.0, s.0.to_string()))).collect();
            return (all, if known { self.settings.visual.clone() } else { "shuffle".into() });
        }
        if self.film_on() {
            return (vec![], String::new());
        }
        // the cover, however it stands; the dial is one of them
        let all = lamp_shelf::flow::STYLES.iter().map(|s| s.1).chain(["dial"]).map(|k| (k, k.to_string())).collect();
        (all, self.settings.cover_style.clone())
    }
    fn list_height(&self) -> f32 {
        let n = self.looks().0.len();
        n as f32 * ROW + 16.
    }
    /// The glass behind the controls and the list, for the picture to draw: see `Viz::panes`.
    fn panes(&self, w: (f32, f32)) -> [[f32; 6]; 2] {
        let o = self.im.bar.x.clamp(0., 1.);
        if !self.settings.show_vis || o < 0.004 || self.queue.current().is_none() {
            return Default::default();
        }
        let r = bar_rect(w, o);
        let at = |r: [f32; 4], c: f32| [r[0] / w.0, r[1] / w.1, r[2] / w.0, r[3] / w.1, c / w.1, o];
        let list = if self.im.picking {
            let h = self.list_height();
            at([r[0] + r[2] - LIST, r[1] - 12. - h, LIST, h], 20.)
        } else if self.im.finding {
            at(find_rect(w, o), 24.)
        } else {
            Default::default()
        };
        [at(r, 26.), list]
    }

    /// Something is open over the picture.
    pub(crate) fn any_open(&self) -> bool {
        self.im.picking || self.im.finding || self.im.tuned || self.tuning.open && self.settings.show_vis
    }
    pub(crate) fn close_all(&mut self, cx: &mut Context<Self>) {
        self.blur |= self.im.finding;
        (self.im.picking, self.im.finding, self.im.tuned, self.tuning.open) = (false, false, false, false);
        cx.notify();
    }

    /// Open or close the little explorer.
    pub(crate) fn explore(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        (self.im.finding, self.im.picking) = (on, false);
        if on {
            (self.im.tuned, self.tuning.open) = (false, false);
        }
        self.im.moved = Instant::now();
        if on {
            let f = self.f.search.clone();
            f.update(cx, |i, cx| i.focus(window, cx));
        } else {
            self.blur = true;
        }
        cx.notify();
    }

    /// Find the next song without leaving: what's coming, what you play a lot, or anything you type.
    fn explorer(&mut self, h: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let q = self.find.q.clone();
        let bx = self.boxed(&self.f.search.clone(), window, cx);
        let i = self.queue.current_index().unwrap_or(0);
        let mut rows: Vec<AnyElement> = vec![];
        let title = |t: &'static str| div().pt(px(12.)).pb(px(4.)).px(px(8.)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(rgba(0xffffffa8)).child(t).into_any_element();
        if q.trim().is_empty() {
            let next: Vec<Track> = self.queue.tracks().iter().skip(i + 1).take(12).cloned().collect();
            if !next.is_empty() {
                rows.push(title("Up next"));
            }
            for (k, t) in next.iter().enumerate() {
                rows.push(self.find_row(k, t, Some(k + 1), cx));
            }
            let mut seen: std::collections::HashSet<String> = self.queue.tracks().iter().map(matching::key).collect();
            let own: Vec<Track> = self.home.iter().flat_map(|h| h.recent.iter().chain(&h.top)).chain(self.liked.iter().take(60)).filter(|t| seen.insert(matching::key(t))).take(24).cloned().collect();
            if !own.is_empty() {
                rows.push(title("Yours"));
            }
            for (k, t) in own.iter().enumerate() {
                rows.push(self.find_row(100 + k, t, None, cx));
            }
        } else {
            let hits: Vec<Track> = self.find.hits.iter().take(30).map(|h| h.t.clone()).collect();
            let busy = !self.find.asked || !self.find.waiting.is_empty();
            if hits.is_empty() {
                rows.push(div().p(px(12.)).text_size(px(14.)).text_color(rgba(0xffffffa8)).child(if busy { "Looking\u{2026}".to_string() } else { format!("Nothing for \u{201c}{q}\u{201d}") }).into_any_element());
            }
            for (k, t) in hits.iter().enumerate() {
                rows.push(self.find_row(200 + k, t, None, cx));
            }
        }
        div().w_full().h(px(h)).flex().flex_col().p(px(12.)).gap(px(6.)).child(bx).child(div().id("explore").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().children(rows))
    }
    /// A song to pick: a click plays it, the button lines it up after this one. `at`: its place in what's coming.
    fn find_row(&mut self, id: usize, t: &Track, at: Option<usize>, cx: &mut Context<Self>) -> AnyElement {
        let c = self.art(t.artwork.as_ref(), 42., 8., cx);
        let (t1, t2, s) = (t.clone(), t.clone(), t.service);
        div()
            .id(("find", id))
            .group("find")
            .flex_none()
            .h(px(54.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(11.))
            .rounded(px(13.))
            .cursor_pointer()
            .hover(|s| s.bg(rgba(0xffffff1c)))
            .on_click(cx.listener(move |this, _, _, cx| match at {
                Some(k) => this.play_after(k, cx),
                None => this.play_one(t1.clone(), cx),
            }))
            .child(c)
            .child(div().flex_1().min_w_0().flex().flex_col().child(div().truncate().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(t.title.clone())).child(div().truncate().text_size(px(12.5)).text_color(rgba(0xffffffa8)).child(t.artist_line())))
            .child(div().flex().items_center().gap(px(4.)).flex_none().when(at.is_none(), |d| {
                d.child(round(("find-next", id), "next-up", 32., None, "Play next").on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.queue.play_next(t2.clone());
                    this.toast("up next", cx);
                })))
            }).child(view::badge(("find-on", id), s, 14.)))
            .into_any_element()
    }

    fn immersive_bar(&mut self, w: (f32, f32), window: &mut Window, cx: &mut Context<Self>) -> Div {
        let accent = self.accent;
        let scene = self.scene();
        let roomy = w.0 > 1180.; // the wheel is the volume too
        let scenes = div().flex().items_center().gap(px(5.)).children(LOOKS.map(|(k, i, name)| {
            let on = self.has_look(k);
            if let Some(why) = self.no_look(k) {
                return off(("scene", i.len() * 31 + k.len()), i, 36., why);
            }
            lit(("scene", i.len() * 31 + k.len()), i, 36., on, accent, name).on_click(cx.listener(move |this, _, _, cx| {
                this.flip_look(k);
                cx.notify();
            }))
        }));
        let light = self.settings.edge_light;
        let o = self.im.bar.x.clamp(0., 1.);
        let r = bar_rect(w, o);
        let (looks, on) = self.looks();
        let open = self.im.picking && !looks.is_empty();
        let label = looks.iter().find(|l| l.0 == on).map(|l| l.1.clone()).unwrap_or_default();
        // the visuals draw real glass behind this themselves; elsewhere it's a clear sheet over the soft wall
        let glassy = |d: Div, c: f32, over: bool| {
            let d = d.rounded(px(c)).border_1().border_color(rgba(0xffffff1f));
            if scene == "visuals" { d.when(over, |d| d.bg(rgba(0x0a0a0c9c))) } else { d.bg(rgba(if over { 0x121214f0 } else { 0x1616188f })).shadow(vec![shadow(0x00000066, 18., 44., -14.), inner(0xffffff30, 1., 0.)]) }
        };
        let hold = |d: gpui::Stateful<Div>, cx: &mut Context<Self>| {
            d.on_hover(cx.listener(|this, over: &bool, _, _| {
                this.im.on_bar = *over;
                this.im.moved = Instant::now();
            }))
        };
        let list = open.then(|| {
            let h = self.list_height();
            let rows = looks.iter().enumerate().map(|(i, (k, name))| {
                let (k, lit) = (*k, *k == on);
                div()
                    .id(("look", i))
                    .h(px(ROW))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .rounded(px(12.))
                    .cursor_pointer()
                    .text_size(px(14.))
                    .font_weight(if lit { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                    .text_color(rgb(if lit { accent } else { 0xf4f1ee }))
                    .hover(|s| s.bg(rgba(0xffffff22)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        match this.settings.show_vis {
                            // the one that's on: put it away
                            true if lit && k != "shuffle" && k != "auto" => this.flip_look("visuals"),
                            true => this.choose_visual(k),
                            false => this.settings.cover_style = k.into(),
                        }
                        this.save_soon = true;
                        cx.notify();
                    }))
                    .child(name.clone())
                    .when(lit, |d| d.child(icon("check", 14.).text_color(rgb(accent))))
            });
            let d = glassy(div(), 20., true).absolute().left(px(r[0] + r[2] - LIST)).top(px(r[1] - 12. - h)).w(px(LIST)).h(px(h)).p(px(7.)).flex().flex_col().occlude().children(rows);
            hold(d.id("im-list"), cx)
        });
        let bar = glassy(div(), 26., false)
            .absolute()
            .left(px(r[0]))
            .top(px(r[1]))
            .w(px(r[2]))
            .h(px(r[3]))
            .px(px(18.))
            .flex()
            .items_center()
            .gap(px(if roomy { 18. } else { 10. }))
            .child(self.transport(cx).flex_none())
            .child(self.keepers(36., accent, cx).flex_none().child(lit("im-find", "search", 36., self.im.finding, accent, "Find something to play next").on_click(cx.listener(|this, _, window, cx| this.explore(!this.im.finding, window, cx)))))
            .child(self.time_row(cx).flex_1().min_w_0())
            .when(roomy, |d| d.child(self.loudness(true, cx).flex_none()))
            .child(div().w(px(1.)).h(px(26.)).bg(rgba(0xffffff24)))
            .child(scenes)
            .child(div().w(px(1.)).h(px(26.)).bg(rgba(0xffffff24)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .when(!looks.is_empty(), |d| {
                        d.child(
                            div()
                                .id("im-look")
                                .h(px(36.))
                                .w(px(104.))
                                .px(px(11.))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .rounded(px(12.))
                                .cursor_pointer()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .when(open, |d| d.bg(rgba(0xffffff22)))
                                .hover(|s| s.bg(rgba(0xffffff22)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    (this.im.picking, this.im.finding, this.im.tuned, this.tuning.open) = (!this.im.picking, false, false, false);
                                    cx.notify();
                                }))
                                .child(div().min_w_0().truncate().child(label))
                                .child(icon(if open { "down" } else { "up" }, 13.).flex_none().text_color(rgba(0xffffffb0))),
                        )
                    })
                    .when(scene == "visuals", |d| d.child(lit("im-tune", "knob", 36., self.tuning.open, accent, "Sliders for this visual").on_click(cx.listener(|this, _, _, cx| this.flip_tuning(cx)))))
                    .when(scene != "visuals", |d| {
                        d.child(lit("im-light", "glow", 36., light, accent, "Light round the edge").on_click(cx.listener(|this, _, _, cx| {
                            this.settings.edge_light = !this.settings.edge_light;
                            this.save_soon = true;
                            cx.notify();
                        })))
                    })
                    .child(lit("im-eq", "eq", 36., self.im.tuned || self.warped(), accent, "Equalizer and speed").on_click(cx.listener(|this, _, _, cx| {
                        this.im.tuned = !this.im.tuned;
                        (this.im.picking, this.im.finding, this.tuning.open) = (false, false, false);
                        cx.notify();
                    })))
                    .child(round("im-x", "x", 36., None, "Close").on_click(cx.listener(|this, _, _, cx| {
                        this.leave_immersive();
                        cx.notify();
                    }))),
            );
        let found = self.im.finding.then(|| {
            let r = find_rect(w, o);
            let body = self.explorer(r[3], window, cx);
            let d = glassy(div(), 24., true).absolute().left(px(r[0])).top(px(r[1])).w(px(r[2])).h(px(r[3])).occlude().overflow_hidden().on_scroll(|_, _, cx| cx.stop_propagation()).child(body);
            hold(d.id("im-explore"), cx)
        });
        let eq = self.im.tuned.then(|| {
            const W: f32 = 486.;
            let body = self.mini_eq(cx);
            let d = div().absolute().left(px((r[0] + r[2] - W).max(12.))).bottom(px(w.1 - r[1] + 12.)).w(px(W)).px(px(18.)).pt(px(14.)).pb(px(12.)).rounded(px(22.)).bg(rgba(0x101012ee)).border_1().border_color(rgba(0xffffff1f)).occlude().on_scroll(|_, _, cx| cx.stop_propagation()).child(body);
            hold(d.id("im-equalizer"), cx)
        });
        div().absolute().size_full().opacity(o).child(hold(bar.id("im-bar"), cx)).children(list).children(found).children(eq)
    }

    pub(crate) fn immersive_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let v = window.viewport_size();
        let (w, h) = (f32::from(v.width), f32::from(v.height));
        let scene = SCENES.iter().position(|s| *s == self.scene()).unwrap_or(0);
        let body = if self.queue.current().is_none() {
            div().absolute().size_full().flex().items_center().justify_center().child(self.big_clock((h * 0.24).clamp(90., 300.), cx))
        } else {
            match SCENES[scene] {
                "dial" => self.scene_dial(w, h, cx),
                "words" => self.scene_words(w, h, cx),
                "cinema" => self.scene_cinema(w, h, cx),
                "visuals" => self.scene_visuals(w, h, cx),
                _ => self.scene_flow(w, h, cx),
            }
        };
        let bar = self.immersive_bar((w, h), window, cx);
        // turned with the wheel while the controls are away: only the volume shows
        let turned = self.im.turned.map(|t| 1. - ((t.elapsed().as_secs_f32() - 0.9) / 0.3).clamp(0., 1.)).filter(|o| *o > 0.);
        let turned = turned.map(|o| {
            let o = o * (1. - self.im.bar.x.clamp(0., 1.));
            window.request_animation_frame();
            let v = self.volume as f32;
            div().absolute().bottom(px(46.)).w_full().flex().justify_center().opacity(o).child(
                div().flex().items_center().gap(px(12.)).child(icon(if v <= 0.001 { "mute" } else if v < 0.5 { "volume1" } else { "volume" }, 18.)).child(div().w(px(190.)).h(px(4.)).rounded(px(2.)).bg(rgba(0xffffff38)).child(div().h_full().w(relative(v)).rounded(px(2.)).bg(rgb(0xffffff)))),
            )
        });
        let tuning = (self.tuning.open && SCENES[scene] == "visuals").then(|| self.tune_panel(h, cx));
        let menu = self.menu.is_some().then(|| self.menu_view(window, cx));
        let setting = self.setting.is_some().then(|| self.settings_sheet(window, cx));
        let catch = self.catch(cx);
        let drag = self.im.dial.clone();
        div()
            .id("lamp")
            .size_full()
            .relative()
            .overflow_hidden()
            .when(self.film_open() < 1., |d| d.bg(rgba(theme::a(0x000000, 1. - self.film_open()))))
            .track_focus(&self.focus)
            .capture_any_mouse_down(cx.listener(|this, _, window, cx| this.keyboard_back(window, cx)))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.on_key(e, window, cx)))
            .on_key_up(cx.listener(|this, e: &gpui::KeyUpEvent, _, cx| {
                if this.drive(&e.keystroke.key, false) {
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(|this, e: &gpui::ScrollEvent, _, cx| {
                if this.scene() != "words" {
                    this.wheel_volume(e, cx);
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
                if this.pull.is_some() {
                    this.pull_row(e, cx);
                }
                if e.pressed_button != Some(MouseButton::Left) {
                    (this.im.drag, this.dragging) = (None, None);
                    this.drop_eq();
                } else if this.drag_eq(e.position, cx) {
                    return;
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
                    (_, Some(view::Knob::Tune(i))) => this.turn_tune(i, e.position, cx),
                    _ => return,
                }
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(|this, e: &MouseDownEvent, _, cx| {
                if let Some(t) = this.queue.current().cloned() {
                    this.song_menu(&t, e, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.let_go(cx);
                this.pull = None;
                this.drop_eq();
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
            .child(catch)
            .children(self.im.img[VISUAL].clone().filter(|_| SCENES[scene] == "visuals").or(self.im.img[WALL].clone()).filter(|_| self.film_open() == 0.).map(|i| img(i).absolute().size_full().object_fit(gpui::ObjectFit::Fill)))
            .child(arrive(("scene-in", scene), div().absolute().size_full().child(body)))
            .when(self.any_open(), |d| {
                d.child(div().id("away").absolute().size_full().on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.close_all(cx);
                })))
            })
            .child(bar)
            .children(tuning)
            .children(turned)
            .child(div().absolute().top(px(40.)).w_full().flex().flex_col().items_center().gap(px(8.)).children(self.toasts.iter().map(|t| div().px(px(18.)).py(px(9.)).max_w(px(620.)).rounded(px(15.)).bg(rgba(theme::GLASS_DEEP)).font_family(theme::HAND).text_size(px(19.)).child(t.0.clone()))))
            .children(setting)
            .children(menu)
            .into_any_element()
    }
}

#[cfg(test)]
mod new_year_tests {
    use super::new_year;
    #[test]
    fn once_a_year() {
        let t = |s: &str| new_year(chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap());
        assert_eq!(t("2026-12-31 23:59:50"), Some((-10., 2027)));
        assert_eq!(t("2027-01-01 00:00:05"), Some((5., 2027)));
        assert!(t("2026-12-31 23:59:40").is_none() && t("2027-01-01 00:01:00").is_none() && t("2026-07-01 00:00:00").is_none());
    }
}

#[cfg(test)]
mod stills {
    #[test]
    fn a_page_s_picture_is_read() {
        use base64::Engine;
        let mut b = std::io::Cursor::new(vec![]);
        image::RgbImage::from_pixel(256, 144, image::Rgb([200, 40, 90])).write_to(&mut b, image::ImageFormat::Jpeg).unwrap();
        let p = super::still(&base64::engine::general_purpose::STANDARD.encode(b.into_inner())).unwrap();
        assert_eq!(p.dimensions(), (256, 144));
        assert!(p.get_pixel(100, 70)[0].abs_diff(200) < 6);
        assert!(super::still("no").is_none());
    }
}
