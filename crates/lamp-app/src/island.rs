//! The pocket player: lamp's mini player as a little 3D music player that lives at the edge of your screen.
//!
//! Push it into the edge and it tucks away with just its side showing; pull it back out, or click it. Turn the wheel
//! for volume (or to move through a list), press its edges for screens / back / skip / play, press the lamp to select.
//! Drag it up or down to move it along the edge; pull it further out than it goes and it spins. How it looks is chosen
//! in Settings. Its pictures are drawn on a thread of their own, so it never waits for the rest of lamp.
//!
//! It lives on a see-through layer (see `ghost`) that covers a strip of the screen, so it can turn and its cable can
//! swing without anything being cut off by a window's edge.

use crate::ghost::{Ghost, STRIP};
use crate::rope::Rope;
use crate::*;
use gpui::{MouseUpEvent, Subscription, Task, WindowKind};
use lamp_shelf::canvas::{self, bold, hand, sans, Align, Canvas, Picture};
use lamp_shelf::pocket::{Body, Brush, Change, Paint, Pocket, Shot, MARGIN, PRINT};
use std::sync::{mpsc, Mutex};
use lamp_shelf::Spring;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Screen {
    Now,
    Cover,
    Film,
    Lyrics,
    Queue,
}
const SCREENS: [(Screen, &str); 5] = [(Screen::Now, "now"), (Screen::Cover, "cover"), (Screen::Film, "video"), (Screen::Lyrics, "lyrics"), (Screen::Queue, "queue")];

/// A finish by name: its metal and its wheel, as 0xRRGGBB.
pub(crate) fn finish(name: &str, accent: u32) -> (u32, u32) {
    let c = COLORS.iter().find(|c| c.0 == name).unwrap_or(&COLORS[0]);
    (if c.1 == 0 { accent } else { c.1 }, c.3)
}
pub(crate) fn finishes() -> [&'static str; 11] {
    COLORS.map(|c| c.0)
}

/// Finishes: name, metal, roughness, wheel. "match" follows the cover.
const COLORS: [(&str, u32, f32, u32); 11] = [
    ("graphite", 0x55575c, 0.30, 0x1b1b20),
    ("silver", 0xc9cbce, 0.26, 0xf1ece2),
    ("rose", 0xd98a9b, 0.30, 0xf1ece2),
    ("cobalt", 0x3a63b8, 0.30, 0xf1ece2),
    ("lime", 0x9cc04a, 0.32, 0xf1ece2),
    ("amber", 0xe09a3c, 0.30, 0xf1ece2),
    ("violet", 0x8162b5, 0.30, 0x211a2c),
    ("ice", 0xa6d2ec, 0.16, 0xf4fbff),
    ("gold", 0xd2a23c, 0.20, 0x2a1f0c),
    ("vapor", 0xf27fc4, 0.24, 0x54d6f0),
    ("match", 0, 0.28, 0xf1ece2),
];

const SHOWING: f32 = 17.; // how much stays on screen when tucked
/// The mouse has to be on the resting screen this long before all of it comes out, and gone this long before it rests.
const COME: f32 = 0.28;
const LEAVE: f32 = 1.6;
const AWAY: f32 = -1.4; // how far it's turned while tucked in: nearly edge-on

/// What the mouse button went down on.
#[derive(Clone, Copy)]
enum Grip {
    Wheel { last: f32, total: f32, carry: f32, start: (f32, f32) },
    Hub,
    Screen { x: f32, y: f32 },
    /// `left0`: how far out it was. `spun`: it was pulled further than it goes
    Case { from: (f32, f32), last: (f32, f32), at: Instant, moved: f32, way: Option<bool>, y0: f32, left0: f32, spun: bool },
}

/// Everything the front shows. When this is the same, the picture is the same.
#[derive(PartialEq, Clone, Default)]
struct Face {
    screen: usize,
    accent: u32,
    ink: u32,
    title: String,
    artist: String,
    playing: bool,
    secs: (u32, u32),
    art: usize,
    lines: Vec<(String, bool)>,
    rows: Vec<(String, bool, bool)>,
    vol: Option<u32>,
    lights: u32,
    click: bool,
    slide: (i32, i32),
    side: bool,
    /// the first line or row shown
    top: usize,
    /// which picture of the video, 0 for none
    film: u64,
}
impl Face {
    /// How the screen gets from this to `to`. None: at once.
    fn change(&self, to: &Face) -> Option<Change> {
        // which way is right and which is down, as the case lies
        let way = |x: f32, y: f32| if to.side { (-y, x) } else { (x, y) };
        let melt = |secs| Some(Change { from: (0., 0.), over: true, secs });
        if self.title.is_empty() {
            return None;
        }
        if self.side != to.side {
            return melt(0.30);
        }
        if self.screen != to.screen {
            return Some(Change { from: way(if to.screen > self.screen { 1. } else { -1. }, 0.), over: false, secs: 0.42 });
        }
        if self.title != to.title {
            return Some(Change { from: way(0., 1.), over: false, secs: 0.50 });
        }
        if self.lines != to.lines && to.screen == Screen::Lyrics as usize {
            // the words move up by the line that went
            let (_, h) = glass(to.side);
            let step = if to.top == self.top + 1 { 21. / h } else { 0. };
            return Some(Change { from: way(0., step), over: true, secs: 0.38 });
        }
        if self.lines != to.lines || self.art != to.art {
            return melt(0.35);
        }
        if self.rows != to.rows || self.vol.is_some() != to.vol.is_some() || self.playing != to.playing {
            return melt(0.16);
        }
        None
    }
}

/// What the drawing thread is asked for.
struct Job {
    shot: Shot,
    face: Option<(Face, Option<Arc<Picture>>, Option<Change>, Option<Arc<str>>)>,
    /// where this picture belongs: the middle, the size, and the cable that goes with it
    at: (f32, f32),
    dims: (f32, f32),
    line: Option<Vec<(f32, f32)>>,
}
struct Drawn {
    img: Arc<gpui::RenderImage>,
    at: (f32, f32),
    dims: (f32, f32),
    line: Option<Vec<(f32, f32)>>,
}
/// The newest picture, how many were asked for and how many were done.
#[derive(Default)]
struct Desk {
    ready: Option<Drawn>,
    done: u64,
}
fn draw_apart(mut brush: Brush) -> (mpsc::Sender<Job>, Arc<Mutex<Desk>>) {
    let (tx, rx) = mpsc::channel::<Job>();
    let desk: Arc<Mutex<Desk>> = Default::default();
    let out = desk.clone();
    let _ = std::thread::Builder::new().name("lamp-pocket".into()).spawn(move || {
        while let Ok(mut job) = rx.recv() {
            let mut n = 1;
            let mut face = job.face.take();
            // only the newest matters, but a change on the way there still has to be seen
            while let Ok(j) = rx.try_recv() {
                n += 1;
                let mut f = j.face;
                if let (Some(new), Some(old)) = (&mut f, &face) {
                    new.2 = new.2.or(old.2);
                }
                job = Job { face: None, ..j_with(j.shot, j.at, j.dims, j.line) };
                face = f.or(face);
            }
            if let Some((f, art, change, film)) = face {
                let film = film.and_then(|j| immerse::still(&j)).and_then(|p| Picture::from_rgba(p.as_raw(), p.width(), p.height()));
                brush.set_front(&paint_face(&f, film.as_ref().or(art.as_deref())), change);
            }
            let img = brush.draw(&job.shot).ok().and_then(|(px, w, h)| art::from_bgra(px, w, h));
            let mut d = out.lock().unwrap();
            d.done += n;
            if let Some(img) = img {
                d.ready = Some(Drawn { img, at: job.at, dims: job.dims, line: job.line });
            }
        }
    });
    (tx, desk)
}
fn j_with(shot: Shot, at: (f32, f32), dims: (f32, f32), line: Option<Vec<(f32, f32)>>) -> Job {
    Job { shot, face: None, at, dims, line }
}

pub struct Island {
    lamp: Entity<Lamp>,
    _watch: Subscription,
    pocket: Option<Pocket>,
    /// where pictures are asked for, and where they turn up
    desk: Option<(mpsc::Sender<Job>, Arc<Mutex<Desk>>)>,
    asked: u64,
    shown_at: Option<Drawn>,
    /// something on the screen is on its way until then
    until: Instant,
    settle: bool,
    /// pulled this far out by hand
    pull: Option<f32>,
    error: Option<String>,
    face: Face,
    art: Option<(usize, Arc<Picture>)>,
    out: bool,
    hover: bool,
    /// out, but nobody is using it: it lies down and only its screen stays
    rest: bool,
    /// since when the mouse has been here, or away
    since: Instant,
    /// where its left side is, from the right edge of the screen
    left: Spring,
    rope: Option<Rope>,
    /// where the cable leaves the screen; it follows the player at its own pace
    tail: Option<(f32, f32)>,
    /// the mouse in the layer
    mouse: Option<(f32, f32)>,
    /// where the player counts as "under the mouse": left, top, bottom. It goes by where the player is headed, not by
    /// how it's turned right now, or turning would take it out from under the mouse and back again
    zone: (f32, f32, f32),
    /// evened-out time between frames
    pace: f32,
    /// the middle of the player in the layer, and the size of its picture
    at: (f32, f32),
    dims: (f32, f32),
    solid: bool,
    shown: bool,
    /// the poll and the picture run at different speeds; this is how the poll knows it's needed
    busy: bool,
    last: Instant,
    grip: Option<Grip>,
    sel: usize,
    /// shows the volume for a moment after turning
    vol_until: Option<Instant>,
    /// long titles slide across, like they used to
    marquee: (f32, Instant),
    y: f32,
    full: bool,
}

const BODY: Body = Body::Tall;
fn screen_of(l: &Lamp) -> Screen {
    match SCREENS.iter().find(|s| s.1 == l.settings.pocket_screen).map_or(Screen::Now, |s| s.0) {
        // this song has none: its cover, until one comes that does
        Screen::Film if l.filmless() => Screen::Cover,
        s => s,
    }
}
/// The screen's own size, as you'd read it: turned when the player lies down.
fn glass(side: bool) -> (f32, f32) {
    let (_, _, w, h, _) = BODY.shape().screen;
    if side { (h, w) } else { (w, h) }
}
/// How much of the player shows when only its screen should.
fn screen_only() -> f32 {
    let s = BODY.shape();
    s.screen.1 + s.screen.3 + 11.
}

/// `y` and `out` are passed in because lamp is mid-update when it opens this (so it can't be read here).
pub fn open(lamp: Entity<Lamp>, y: f32, out: bool, cx: &mut App) -> Task<anyhow::Result<WindowHandle<Island>>> {
    let b = cx.primary_display().map(|d| d.bounds()).unwrap_or(Bounds { origin: gpui::point(px(0.), px(0.)), size: size(px(1280.), px(800.)) });
    let w = px(STRIP).min(b.size.width);
    let place = Bounds { origin: gpui::point(b.origin.x + b.size.width - w, b.origin.y), size: size(w, b.size.height) };
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(place)),
            titlebar: None,
            kind: WindowKind::PopUp,
            is_resizable: false,
            is_minimizable: false,
            focus: false,
            window_background: WindowBackgroundAppearance::Transparent,
            window_decorations: Some(WindowDecorations::Client),
            app_id: Some("com.midnite.lamp.pocket".into()),
            ..Default::default()
        },
        move |window, cx| {
            let ghost = Ghost::of(window);
            let scale = window.scale_factor();
            cx.new(|cx| {
                let watch = cx.observe(&lamp, |_, _, cx| cx.notify());
                let (pocket, error) = match Pocket::new(BODY) {
                    Ok(p) => (Some(p), None),
                    Err(e) => (None, Some(format!("{e:#}"))),
                };
                let mut me = Island {
                    lamp,
                    _watch: watch,
                    pocket,
                    desk: None,
                    asked: 0,
                    shown_at: None,
                    until: Instant::now(),
                    settle: false,
                    pull: None,
                    error,
                    face: Face::default(),
                    art: None,
                    out,
                    hover: false,
                    rest: out,
                    since: Instant::now(),
                    left: Spring { x: 40., v: 0. },
                    rope: None,
                    tail: None,
                    mouse: None,
                    zone: (STRIP, 0., 0.),
                    pace: 1. / 60.,
                    at: (STRIP, 300.),
                    dims: (1., 1.),
                    solid: false,
                    shown: true,
                    busy: true,
                    last: Instant::now(),
                    grip: None,
                    sel: 0,
                    vol_until: None,
                    marquee: (0., Instant::now()),
                    y,
                    full: false,
                };
                if let Some(p) = &mut me.pocket {
                    p.yaw.x = 0.;
                    p.swing_to(AWAY, true);
                }
                me.new_back();
                me.desk = me.pocket.as_mut().and_then(|p| p.take_brush()).map(draw_apart);
                cx.spawn(async move |this, cx| {
                    if let Some(g) = ghost {
                        g.prepare(scale);
                    }
                    let _ = this.update(cx, |_, cx| cx.notify());
                    let mut n = 0u32;
                    loop {
                        let quick = this.update(cx, |m: &mut Island, _| m.busy).unwrap_or(false);
                        cx.background_executor().timer(Duration::from_millis(if quick { 16 } else { 60 })).await;
                        n = n.wrapping_add(1);
                        // the mouse is asked for here, not heard about: the layer lets it through
                        let at = ghost.and_then(|g| g.mouse(scale));
                        let Ok((solid, shown)) = this.update(cx, |m: &mut Island, cx| {
                            if n % 10 == 0 {
                                let full = m.lamp.read(cx).settings.pocket_hide_full && something_is_full_screen();
                                if full != m.full {
                                    m.full = full;
                                    cx.notify();
                                }
                            }
                            if at.is_some() {
                                m.pointer(at, cx);
                            }
                            let solid = m.hover || m.grip.is_some();
                            (std::mem::replace(&mut m.solid, solid) != solid, std::mem::replace(&mut m.shown, !m.full) == m.full)
                        }) else {
                            break;
                        };
                        // outside of `update`: these make Windows call straight back into lamp
                        if let Some(g) = ghost {
                            if solid {
                                let on = this.update(cx, |m, _| m.solid).unwrap_or(false);
                                g.let_through(!on);
                            }
                            if shown {
                                let on = this.update(cx, |m, _| m.shown).unwrap_or(true);
                                g.show(on);
                            }
                        }
                    }
                })
                .detach();
                me
            })
        },
    )
}

/// A game, a film or a presentation has the whole screen.
#[cfg(windows)]
fn something_is_full_screen() -> bool {
    use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN};
    let mut s = 0;
    // SAFETY: writes one value into s, which outlives the call.
    unsafe { SHQueryUserNotificationState(&mut s) == 0 && matches!(s, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE) }
}
#[cfg(not(windows))]
fn something_is_full_screen() -> bool {
    false
}

impl Island {
    /// Out, or tucked into the edge; it stays that way until you change it.
    fn go(&mut self, out: bool, cx: &mut Context<Self>) {
        if out != self.out {
            self.out = out;
            self.marquee = (0., Instant::now());
            self.lamp.update(cx, |l, _| {
                l.settings.pocket_out = out;
                l.save_soon = true;
            });
        }
        cx.notify();
    }

    fn click_sound(&self, cx: &App) {
        if self.lamp.read(cx).settings.pocket_click {
            tick::play();
        }
    }

    fn set_screen(&mut self, s: &str, cx: &mut Context<Self>) {
        let s = s.to_string();
        self.lamp.update(cx, |l, cx| {
            l.settings.pocket_screen = s;
            l.settings.save();
            cx.notify();
        });
        let l = self.lamp.read(cx);
        self.sel = l.queue.current_index().unwrap_or(0);
        self.marquee = (0., Instant::now());
    }

    fn menu(&mut self, cx: &mut Context<Self>) {
        let l = self.lamp.read(cx);
        let mut i = SCREENS.iter().position(|s| s.1 == l.settings.pocket_screen).unwrap_or(0) + 1;
        if l.filmless() && SCREENS[i % SCREENS.len()].0 == Screen::Film {
            i += 1;
        }
        self.set_screen(SCREENS[i % SCREENS.len()].1, cx);
    }

    // ---------- the layer ----------

    /// A place in the layer, seen from the top-left of the player's picture.
    fn local(&self, m: (f32, f32)) -> (f32, f32) {
        (m.0 - self.at.0 + self.dims.0 / 2., m.1 - self.at.1 + self.dims.1 / 2.)
    }
    fn over(&self, m: (f32, f32)) -> bool {
        m.0 >= self.zone.0 && m.0 <= STRIP && m.1 >= self.zone.1 && m.1 <= self.zone.2
    }

    /// The mouse is here now.
    fn pointer(&mut self, at: Option<(f32, f32)>, cx: &mut Context<Self>) {
        self.mouse = at;
        let over = at.is_some_and(|m| self.over(m));
        if over != self.hover {
            self.hover = over;
            self.since = Instant::now();
            // look again once it's clear the mouse means it
            let wait = Duration::from_secs_f32(if over { COME } else { LEAVE } + 0.03);
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
            if !over && self.grip.is_none() {
                if let Some(p) = &mut self.pocket {
                    p.look(None);
                }
            }
            cx.notify();
        }
    }

    /// The engraving on the back.
    fn new_back(&mut self) {
        let Some(p) = &self.pocket else { return };
        let s = p.body.shape();
        let mut c = Canvas::new(s.w, s.h, PRINT);
        let m = if s.h < 160. { 46. } else { 66. };
        let y = if s.h < 160. { 16. } else { s.h * 0.24 };
        c.icon(canvas::LAMP_MARK, 64., s.w / 2. - m / 2., y, m, 0, 1.);
        if s.h >= 160. {
            c.text("lamp", 0., y + m + 4., s.w, hand(36.), canvas::rgb(0, 1.), Align::Center, 0.);
            c.text("by midnite", 0., s.h - 56., s.w, bold(10.5), canvas::rgb(0, 1.), Align::Center, 0.);
        }
        c.text("made of light. do not open.", 0., s.h - 38., s.w, bold(9.), canvas::rgb(0, 1.), Align::Center, 0.);
        p.set_back(&c.rgba());
    }

    /// One notch of the wheel.
    fn notch(&mut self, dir: i32, cx: &mut Context<Self>) {
        self.click_sound(cx);
        match screen_of(self.lamp.read(cx)) {
            Screen::Queue => {
                let n = self.lamp.read(cx).queue.len();
                self.sel = (self.sel as i32 + dir).clamp(0, n.saturating_sub(1) as i32) as usize;
            }
            _ => {
                self.lamp.update(cx, |l, cx| {
                    let v = l.volume + dir as f64 * 0.03;
                    l.set_volume(v);
                    cx.notify();
                });
                self.vol_until = Some(Instant::now() + Duration::from_millis(1300));
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(1350)).await;
                    let _ = this.update(cx, |_, cx| cx.notify());
                })
                .detach();
            }
        }
        cx.notify();
    }
    fn select(&mut self, cx: &mut Context<Self>) {
        self.click_sound(cx);
        if let Some(p) = &mut self.pocket {
            p.press_hub();
        }
        let (screen, sel) = (screen_of(self.lamp.read(cx)), self.sel);
        self.lamp.update(cx, |l, cx| {
            if screen == Screen::Queue && l.queue.current_index() != Some(sel) && sel < l.queue.len() {
                l.queue.jump(sel);
                l.start_current(cx);
            } else {
                l.toggle(cx);
            }
        });
    }

    // ---------- the mouse ----------

    fn down(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let m = (f32::from(e.position.x), f32::from(e.position.y));
        self.pointer(Some(m), cx);
        if !self.hover {
            return;
        }
        let case = Grip::Case { from: m, last: m, at: Instant::now(), moved: 0., way: None, y0: self.y, left0: self.left.x, spun: false };
        if !self.out {
            self.grip = Some(case); // only its side shows: that's what you've got hold of
            return cx.notify();
        }
        let (mx, my) = self.local(m);
        let Some(p) = &mut self.pocket else { return };
        let s = p.body.shape();
        let Some(h) = p.hit(mx, my) else { return };
        self.grip = Some('g: {
            if h.front {
                let (cx_, cy, r, hr) = s.wheel;
                let (dx, dy) = (h.x - cx_, h.y - cy);
                let d = dx.hypot(dy);
                if r > 0. && d < hr {
                    break 'g Grip::Hub;
                }
                if r > 0. && d < r {
                    p.press_wheel(Some((dx, dy)));
                    break 'g Grip::Wheel { last: dy.atan2(dx), total: 0., carry: 0., start: (dx, dy) };
                }
                let (x, y, w, hh, _) = s.screen;
                if h.x > x && h.x < x + w && h.y > y && h.y < y + hh {
                    break 'g Grip::Screen { x: h.x - x, y: h.y - y };
                }
            }
            case
        });
        cx.notify();
    }

    fn moved(&mut self, e: &MouseMoveEvent, window: &Window, cx: &mut Context<Self>) {
        let m = (f32::from(e.position.x), f32::from(e.position.y));
        self.pointer(Some(m), cx);
        let (mx, my) = self.local(m);
        if self.hover {
            if let Some(p) = &mut self.pocket {
                let (w, h) = p.window();
                p.look((!p.rolling()).then_some((mx / w * 2. - 1., my / h * 2. - 1.)));
                cx.notify();
            }
        }
        let Some(mut g) = self.grip else { return };
        if e.pressed_button != Some(MouseButton::Left) {
            return self.up(None, window, cx); // let go outside the window
        }
        match &mut g {
            Grip::Wheel { last, total, carry, .. } => {
                let Some(p) = &mut self.pocket else { return };
                let s = p.body.shape();
                // keep reading the angle even when the mouse wanders off the wheel
                let (dx, dy) = p.hit(mx, my).map(|h| (h.x - s.wheel.0, h.y - s.wheel.1)).unwrap_or((mx - MARGIN - s.wheel.0, my - MARGIN - s.wheel.1));
                let ang = dy.atan2(dx);
                let mut d = ang - *last;
                if d > std::f32::consts::PI {
                    d -= std::f32::consts::TAU;
                }
                if d < -std::f32::consts::PI {
                    d += std::f32::consts::TAU;
                }
                (*last, *total, *carry) = (ang, *total + d.abs(), *carry + d);
                p.press_wheel(Some((dx, dy)));
                let step = 15f32.to_radians();
                // a small dead zone, so a click never nudges the volume
                let mut notches = Vec::new();
                while *total > 0.12 && carry.abs() >= step {
                    let dir = carry.signum();
                    *carry -= dir * step;
                    notches.push(dir as i32);
                }
                self.grip = Some(g);
                for d in notches {
                    self.notch(d, cx);
                }
                return;
            }
            Grip::Case { from, last, at, moved, way, y0, left0, spun } => {
                let (mx, my) = m;
                let (dx, dy) = (mx - last.0, my - last.1);
                let dt = at.elapsed().as_secs_f32();
                *at = Instant::now();
                *moved += dx.abs() + dy.abs();
                if way.is_none() && *moved > 7. {
                    *way = Some((mx - from.0).abs() >= (my - from.1).abs()); // sideways is in and out, up and down moves
                }
                match way {
                    Some(true) => {
                        let far = self.far_out(self.side(cx));
                        let want = *left0 + from.0 - mx;
                        self.pull = Some(want.clamp(SHOWING, far));
                        // it doesn't come out any further: now you're turning it
                        if want > far + 16. && *left0 > far - 20. || *spun {
                            *spun = true;
                            if let Some(p) = &mut self.pocket {
                                p.turn(dx, dt);
                            }
                        }
                        *last = (mx, my);
                    }
                    Some(false) => {
                        let room = f32::from(window.viewport_size().height) - self.dims.1;
                        self.y = (*y0 + (my - from.1) / room.max(1.)).clamp(0., 1.);
                    }
                    None => {}
                }
            }
            _ => {}
        }
        self.grip = Some(g);
        cx.notify();
    }

    fn up(&mut self, at: Option<&MouseUpEvent>, window: &Window, cx: &mut Context<Self>) {
        let _ = window;
        let Some(g) = self.grip.take() else { return };
        if let Some(p) = &mut self.pocket {
            p.press_wheel(None);
        }
        match g {
            Grip::Hub if at.is_some() => self.select(cx),
            Grip::Wheel { total, start: (x, y), .. } if total < 0.12 && at.is_some() => {
                self.click_sound(cx);
                if y.abs() > x.abs() {
                    if y < 0. {
                        self.menu(cx);
                    } else {
                        self.lamp.update(cx, |l, cx| l.toggle(cx));
                    }
                } else if x < 0. {
                    self.lamp.update(cx, |l, cx| l.previous(cx));
                } else {
                    self.lamp.update(cx, |l, cx| l.next(false, cx));
                }
            }
            Grip::Case { way, moved, spun, .. } => match way {
                Some(true) => {
                    if let Some(p) = self.pocket.as_mut().filter(|_| spun) {
                        p.let_go();
                    }
                    let far = self.far_out(self.side(cx));
                    // where it was heading counts, so a flick is enough
                    let to = self.pull.take().unwrap_or(self.left.x) + (self.left.v * 0.10).clamp(-far, far) * 0.5;
                    let out = spun || to > SHOWING + (far - SHOWING) * if self.out { 0.72 } else { 0.28 };
                    self.click_sound(cx);
                    self.go(out, cx);
                }
                Some(false) => {
                    let y = self.y;
                    self.lamp.update(cx, |l, _| {
                        l.settings.pocket_y = y;
                        l.save_soon = true;
                    });
                }
                None if !self.out => {
                    self.click_sound(cx);
                    self.go(true, cx);
                }
                None => {
                    // a tap on the back turns it to face you again
                    if let Some(p) = self.pocket.as_mut().filter(|p| !p.facing_front() && moved < 4.) {
                        p.flip();
                    }
                }
            },
            _ => {}
        }
        cx.notify();
    }

    /// A press on the glass.
    fn tap_screen(&mut self, x: f32, y: f32, clicks: usize, cx: &mut Context<Self>) {
        let (screen, side) = {
            let l = self.lamp.read(cx);
            (screen_of(l), l.settings.pocket_side || self.rest)
        };
        let (_, h) = glass(side);
        // as you see it, when it's lying down
        let y = if side { h - x } else { y };
        match screen {
            Screen::Queue => {
                let (from, row, _) = self.queue_window(h, cx);
                let i = from + ((y - 6.) / row).max(0.) as usize;
                if i < self.lamp.read(cx).queue.len() {
                    self.sel = i;
                    self.select(cx);
                }
            }
            _ if side => {
                // no wheel here: one press plays, two change the screen
                if clicks == 2 {
                    self.lamp.update(cx, |l, cx| l.toggle(cx)); // undo the first press
                    self.menu(cx);
                } else {
                    self.select(cx);
                }
            }
            _ => self.menu(cx),
        }
        if side && clicks == 2 && screen == Screen::Queue {
            self.menu(cx);
        }
    }

    /// First row shown, row height, rows that fit.
    fn queue_window(&self, h: f32, cx: &App) -> (usize, f32, usize) {
        let row = 25.;
        let fit = ((h - 12.) / row) as usize;
        let n = self.lamp.read(cx).queue.len();
        (self.sel.saturating_sub(fit / 2).min(n.saturating_sub(fit)), row, fit)
    }

    // ---------- where it is ----------

    /// Lying down with only the screen showing: always, if that's how you like it, or just while it rests.
    fn side(&self, cx: &App) -> bool {
        self.rest || self.lamp.read(cx).settings.pocket_side
    }
    /// How far its left side can be from the edge of the screen.
    fn far_out(&self, side: bool) -> f32 {
        if side { screen_only() } else { BODY.shape().w + MARGIN }
    }

    /// Move the player and its cable along. True while either is still moving.
    fn place(&mut self, dt: f32, high: f32, side: bool, cable: bool) -> bool {
        let Some(p) = &mut self.pocket else { return false };
        let s = p.body.shape();
        let down = side;
        p.lie_down(down, false);
        // how far its left side is from the edge of the screen, and how much it's turned away
        let out = if side { screen_only() } else { s.w + MARGIN };
        let (to, turn) = if self.full {
            (-60., AWAY)
        } else if let Some(x) = self.pull {
            // in your hand: it turns to face you as it comes out
            (x, AWAY * (1. - ((x - SHOWING) / (out - SHOWING)).clamp(0., 1.)).powf(0.8))
        } else if self.out {
            (out, 0.)
        } else if self.hover {
            (SHOWING + 34., AWAY * 0.78)
        } else {
            (SHOWING, AWAY)
        };
        p.swing_to(turn, false);
        // in small steps, so a slow frame can't throw it
        let quick = if self.pull.is_some() { 34. } else { 12.5 };
        for _ in 0..4 {
            self.left.step(to, quick, dt / 4.);
        }
        let mut moving = (self.left.x - to).abs() > 0.15 || self.left.v.abs() > 1.;
        if !moving {
            self.left = Spring { x: to, v: 0. };
        }
        self.dims = p.window();
        // the case stays where you left it whichever way it lies
        let tall = s.h + MARGIN * 2.;
        let mid = tall / 2. + (high - tall).max(0.) * self.y;
        self.at = (STRIP - self.left.x + p.half_width(), mid);
        let (half, wide) = (if down { s.w } else { s.h } / 2. + 4., if self.out || self.pull.is_some() { out } else if self.hover { SHOWING + 48. } else { SHOWING + 6. });
        self.zone = (STRIP - wide, mid - half, mid + half);

        if !cable || self.full {
            self.rope = None;
            self.tail = None;
            return moving;
        }
        let (j, dir) = p.jack();
        let jack = (self.at.0 + j.0, self.at.1 + j.1);
        // it leaves the screen a little to the left of the player, and goes away with it when that's tucked in
        let length = high + 190.;
        let to = if side && self.out && jack.0 > STRIP {
            // the jack is past the edge: come back in from there, across the corner, nearly taut
            let dx = STRIP * 1.25;
            (jack.0 - dx, jack.1 + ((length * 0.97).powi(2) - dx * dx).max(1e4).sqrt())
        } else {
            (STRIP - self.left.x * 0.86 + 40., high + 70.)
        };
        let end = self.tail.map(|t| { let k = 1. - (-dt * 7.).exp(); (t.0 + (to.0 - t.0) * k, t.1 + (to.1 - t.1) * k) }).unwrap_or(to);
        let end = if (end.0 - to.0).hypot(end.1 - to.1) < 0.5 { to } else { end };
        self.tail = Some(end);
        moving |= end != to;
        let rope = self.rope.get_or_insert_with(|| Rope::new(jack, dir, end, length));
        rope.step(dt, jack, dir, end) | moving
    }

    // ---------- what the front shows ----------

    fn read_face(&mut self, cx: &App) -> Face {
        let sel = self.sel;
        let l = self.lamp.read(cx);
        let screen = screen_of(l);
        let side = self.pocket.as_ref().is_some_and(|p| p.lying());
        let (w, h) = glass(side);
        let t = l.queue.current();
        let title = t.map(|t| t.title.clone()).unwrap_or_else(|| "nothing playing".into());
        let artist = t.map(|t| t.artist_line()).unwrap_or_else(|| "pick a song".into());
        let c = COLORS.iter().find(|c| c.0 == l.settings.pocket_color).unwrap_or(&COLORS[0]);
        let light_wheel = (c.3 >> 8 & 0xff) > 0x80;
        let mut f = Face {
            screen: screen as usize,
            accent: l.accent,
            ink: if light_wheel { 0x2b2733 } else { 0xb9b4c4 },
            playing: l.playing,
            art: l.now_art().map(|n| n.0.id.0).unwrap_or(0),
            vol: self.vol_until.is_some_and(|u| Instant::now() < u).then_some((l.volume * 100.).round() as u32),
            lights: (l.volume * 30.).round() as u32,
            click: l.settings.pocket_click,
            side,
            ..Default::default()
        };
        let pos = l.clock();
        match screen {
            Screen::Lyrics => {
                let n = ((h - 14.) / 21.) as usize;
                f.lines = match l.lyrics.as_ref().map(|(_, y)| y) {
                    Some(y @ lyrics::Lyrics::Synced(v)) => {
                        let c = y.current(l.lyric_clock());
                        let from = c.unwrap_or(0).saturating_sub(1);
                        f.top = from;
                        v.iter().enumerate().skip(from).take(n).map(|(i, x)| (if x.text.is_empty() { "\u{266a}".into() } else { x.text.clone() }, Some(i) == c)).collect()
                    }
                    Some(lyrics::Lyrics::Plain(p)) => p.lines().filter(|l| !l.trim().is_empty()).take(n).map(|x| (x.to_string(), false)).collect(),
                    _ => vec![(if t.is_some() { "no lyrics" } else { "" }.into(), false)],
                };
            }
            Screen::Queue => {
                let (from, _, fit) = self.queue_window(h, cx);
                let cur = l.queue.current_index();
                f.rows = l.queue.tracks().iter().enumerate().skip(from).take(fit).map(|(i, t)| (t.title.clone(), i == sel, Some(i) == cur)).collect();
            }
            _ => {
                if screen == Screen::Film && l.pocket_still.1.is_some() {
                    f.film = l.pocket_still.0;
                }
                f.secs = (pos as u32, l.dur as u32);
                // the line being sung, under the title
                if let Some((_, y @ lyrics::Lyrics::Synced(v))) = l.lyrics.as_ref().filter(|_| screen != Screen::Film) {
                    f.lines = y.current(l.lyric_clock()).map(|i| vec![(v[i].text.clone(), true)]).unwrap_or_default();
                }
                // a title that doesn't fit slides across
                let tw = if screen == Screen::Now && side { f32::MAX } else { w - 24. }; // two lines there
                let full = Canvas::measure(&title, bold(15.));
                if full > tw && self.out {
                    let run = full - tw + 14.;
                    let t = self.marquee.1.elapsed().as_secs_f32();
                    let cycle = 2.2 + run / 26. + 1.6;
                    let p = t % cycle;
                    f.slide = (((p - 2.2).clamp(0., run / 26.) * 26.) as i32, 1);
                }
            }
        }
        f.title = title;
        f.artist = artist;
        f
    }

    /// The cover, once per song.
    fn read_art(&mut self, cx: &App) {
        match self.lamp.read(cx).now_art() {
            Some((i, ..)) if self.art.as_ref().map(|a| a.0) != Some(i.id.0) => {
                let s = i.size(0);
                if let Some(b) = i.as_bytes(0) {
                    let rgba: Vec<u8> = b.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
                    self.art = Picture::from_rgba(&rgba, s.width.0 as u32, s.height.0 as u32).map(|p| (i.id.0, Arc::new(p)));
                }
            }
            None => self.art = None,
            _ => {}
        }
    }
}

/// The front of the case: what's on the screen, and the marks on the wheel.
fn paint_face(f: &Face, art: Option<&Picture>) -> Vec<u8> {
        let shape = BODY.shape();
        let mut face = Canvas::new(shape.w, shape.h, PRINT);
        let (gx, gy, _, _, r) = shape.screen;
        let (w, h) = glass(f.side);
        let down = f.side;
        // lying down, the screen is drawn upright on its own and laid in sideways
        let (sx, sy) = if down { (0., 0.) } else { (gx, gy) };
        let mut c = if down { Canvas::new(w, h, PRINT) } else { Canvas::new(shape.w, shape.h, PRINT) };
        let rgb_ = canvas::rgb;
        let (fg, muted, dim) = (rgb_(theme::FG, 1.), rgb_(0xc9c1b6, 1.), rgb_(0xa39a8e, 1.));
        let ac = f.accent;
        // the screen's own background: dark, warmed by the song
        c.grad(sx, sy, w, h, r, rgb_(theme::mix(0x100d0b, ac, 0.20), 1.), rgb_(0x0b0908, 1.));
        let art_ = |c: &mut Canvas, x: f32, y: f32, s: f32, r: f32| match art {
            Some(p) => c.image(p, x, y, s, s, r),
            None => {
                c.rect(x, y, s, s, r, rgb_(0xffffff, 0.07));
                c.icon(canvas::LAMP_MARK, 64., x + s * 0.25, y + s * 0.25, s * 0.5, 0xffffff, 0.25);
            }
        };
        let bar = |c: &mut Canvas, x: f32, y: f32, w: f32| {
            let k = if f.secs.1 > 0 { (f.secs.0 as f32 / f.secs.1 as f32).clamp(0., 1.) } else { 0. };
            c.rect(x, y, w, 4., 2., rgb_(0xffffff, 0.17));
            c.rect(x, y, (w * k).max(4.), 4., 2., rgb_(ac, 1.));
            c.dot(x + (w * k).max(4.), y + 2., 4., rgb_(0xffffff, 1.));
        };
        let left = |f: &Face| format!("-{}", view::clock(f.secs.1.saturating_sub(f.secs.0) as f64));
        let slide = f.slide.0 as f32;
        let line = f.lines.first().map(|l| l.0.clone()).unwrap_or_default();
        match SCREENS[f.screen].0 {
            Screen::Now if down => {
                art_(&mut c, sx + 11., sy + 11., 76., 8.);
                let (x, tw) = (sx + 98., w - 108.);
                let two = Canvas::measure(&f.title, bold(14.5)) > tw;
                c.lines(&f.title, x, sy + 13., tw, if two { 2 } else { 1 }, bold(14.5), fg, Align::Left, 0.);
                c.text(&f.artist, x, sy + if two { 52. } else { 34. }, tw, sans(11.5), muted, Align::Left, 0.);
                c.lines(&line, sx + 12., sy + 95., w - 24., 1, hand(16.), rgb_(ac, 1.), Align::Left, 0.);
                bar(&mut c, sx + 12., sy + 128., w - 24.);
                c.text(&view::clock(f.secs.0 as f64), sx + 12., sy + 138., 60., sans(10.), dim, Align::Left, 0.);
                c.text(&left(f), sx + w - 72., sy + 138., 60., sans(10.), dim, Align::Right, 0.);
            }
            Screen::Now => {
                art_(&mut c, sx + 32., sy + 11., w - 64., 8.);
                let y = sy + 118.;
                c.text(&f.title, sx + 12., y, w - 24., bold(15.), fg, Align::Left, slide);
                c.text(&f.artist, sx + 12., y + 20., w - 24., sans(11.5), muted, Align::Left, 0.);
                c.text(&line, sx + 12., y + 37., w - 24., hand(13.5), rgb_(ac, 1.), Align::Left, 0.);
                bar(&mut c, sx + 12., y + 60., w - 24.);
                c.text(&view::clock(f.secs.0 as f64), sx + 12., y + 67., 60., sans(9.5), dim, Align::Left, 0.);
                c.text(&left(f), sx + w - 72., y + 67., 60., sans(9.5), dim, Align::Right, 0.);
            }
            Screen::Cover => {
                match art {
                    Some(p) => c.image(p, sx, sy, w, h, r),
                    None => c.icon(canvas::LAMP_MARK, 64., sx + w / 2. - 35., sy + h / 2. - 40., 70., 0xffffff, 0.3),
                }
                c.grad(sx, sy + h * 0.45, w, h * 0.55, r, rgb_(0, 0.), rgb_(0, 0.88));
                c.text(&f.title, sx + 12., sy + h - 44., w - 24., bold(15.), fg, Align::Left, slide);
                c.text(&f.artist, sx + 12., sy + h - 25., w - 24., sans(11.5), muted, Align::Left, 0.);
            }
            Screen::Film => {
                // the picture as wide as the glass, and under it what it is
                let (wide, tall) = (w, w * 9. / 16.);
                let y = if down { sy } else { sy + 16. };
                match (f.film > 0, art) {
                    (true, Some(p)) => c.image(p, sx, y, wide, tall, if down { r } else { 0. }),
                    // on its way: the song's cover, cut to the same shape
                    (_, Some(p)) => c.image(p, sx + (w - tall) / 2., y, tall, tall, 6.),
                    _ => c.icon(canvas::LAMP_MARK, 64., sx + w / 2. - 30., y + tall / 2. - 32., 60., 0xffffff, 0.3),
                }
                let under = y + tall;
                if down {
                    bar(&mut c, sx + 12., under + 9., w - 24.);
                    c.text(&f.title, sx + 12., under + 19., w - 24., bold(13.), fg, Align::Left, slide);
                } else {
                    c.text(&f.title, sx + 12., under + 14., w - 24., bold(15.), fg, Align::Left, slide);
                    c.text(&f.artist, sx + 12., under + 34., w - 24., sans(11.5), muted, Align::Left, 0.);
                    bar(&mut c, sx + 12., sy + h - 26., w - 24.);
                    c.text(&view::clock(f.secs.0 as f64), sx + 12., sy + h - 18., 60., sans(9.5), dim, Align::Left, 0.);
                    c.text(&left(f), sx + w - 72., sy + h - 18., 60., sans(9.5), dim, Align::Right, 0.);
                }
            }
            Screen::Lyrics => {
                let mut y = sy + 11.;
                for (t, on) in &f.lines {
                    let room = sy + h - 8. - y;
                    if room < 16. {
                        break;
                    }
                    if *on {
                        let two = Canvas::measure(t, bold(14.5)) > w - 24. && room > 36.;
                        c.lines(t, sx + 12., y, w - 24., if two { 2 } else { 1 }, bold(14.5), rgb_(theme::mix(ac, 0xffffff, 0.15), 1.), Align::Left, 0.);
                        y += if two { 40. } else { 23. };
                    } else {
                        let two = Canvas::measure(t, sans(12.5)) > w - 24. && room > 34.;
                        c.lines(t, sx + 12., y, w - 24., if two { 2 } else { 1 }, sans(12.5), rgb_(0xffffff, 0.42), Align::Left, 0.);
                        y += if two { 37. } else { 21. };
                    }
                }
            }
            Screen::Queue => {
                if f.rows.is_empty() {
                    c.text("the queue is empty", sx + 14., sy + 14., w - 28., hand(17.), muted, Align::Left, 0.);
                }
                for (k, (t, on, now)) in f.rows.iter().enumerate() {
                    let y = sy + 6. + k as f32 * 25.;
                    if *on {
                        c.grad(sx + 5., y, w - 10., 25., 6., rgb_(theme::mix(ac, 0xffffff, 0.12), 1.), rgb_(theme::mix(ac, 0, 0.14), 1.));
                    }
                    let ink = if *on { rgb_(theme::INK, 1.) } else if *now { rgb_(ac, 1.) } else { fg };
                    c.text(t, sx + 14., y + 4.5, w - 40., if *on { bold(12.) } else { sans(12.) }, ink, Align::Left, 0.);
                    if *now {
                        c.dot(sx + w - 17., y + 12.5, 2.6, ink);
                    }
                }
            }
        }
        if let Some(v) = f.vol {
            let y = sy + h - 38.;
            c.rect(sx + 7., y, w - 14., 31., 9., rgb_(0x191512, 0.96));
            c.icon(&icons::shapes("volume").unwrap().0, 24., sx + 15., y + 8., 15., theme::FG, 1.);
            c.rect(sx + 38., y + 13.5, w - 84., 4., 2., rgb_(0xffffff, 0.2));
            c.rect(sx + 38., y + 13.5, (w - 84.) * v as f32 / 100., 4., 2., rgb_(ac, 1.));
            c.text(&v.to_string(), sx + w - 42., y + 8., 28., sans(12.), fg, Align::Right, 0.);
        }
        if down {
            face.turned(&c, gx, gy);
            c = face;
        }
        // the wheel's markings, its run of volume lights, and the lamp on the button
        let (wx, wy, wr, hr) = shape.wheel;
        if wr > 0. {
            for i in 0..=30 {
                let ang = (135f32 + 270. * i as f32 / 30.).to_radians();
                let on = f.lights > 0 && i <= f.lights;
                let rr = wr * 0.90;
                c.dot(wx + ang.cos() * rr, wy + ang.sin() * rr, wr * 0.021, if on { rgb_(ac, 1.) } else { rgb_(f.ink, 0.25) });
            }
            let k = wr * 0.60;
            let sz = wr * 0.26;
            for (name, x, y) in [("words", 0., -k), ("prev", -k, 0.), ("next", k, 0.), (if f.playing { "pause" } else { "play" }, 0., k)] {
                if let Some((b, v)) = icons::shapes(name) {
                    c.icon(&b, v, wx + x - sz / 2., wy + y - sz / 2., sz, f.ink, 0.95);
                }
            }
            c.icon(canvas::LAMP_MARK, 64., wx - hr * 0.62, wy - hr * 0.64, hr * 1.24, 0xffffff, 1.);
        }
        c.rgba()
}

impl Render for Island {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // where the layer hears nothing by itself (Linux), the window still knows when the mouse has left
        if self.hover && self.grip.is_none() && !cfg!(any(windows, target_os = "macos")) && !window.is_window_hovered() {
            self.pointer(None, cx);
        }
        // the first frame after a rest is a normal frame, not a leap over the whole rest
        let gap = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        self.pace = if gap > 0.12 { 1. / 60. } else { self.pace + (gap.min(0.05) - self.pace) * 0.35 };
        let dt = self.pace;
        let high = f32::from(window.viewport_size().height);
        let gone = self.since.elapsed().as_secs_f32();
        if !self.out {
            self.rest = false;
        } else if self.grip.is_some() {
            // in your hand it stays the way you took it
        } else if self.rest {
            self.rest = !(self.hover && gone > COME);
        } else {
            self.rest = !self.hover && gone > LEAVE;
        }
        let (side, cable) = (self.side(cx), self.lamp.read(cx).settings.pocket_cable);
        // it turns first and is placed after, so its picture and its place always belong together
        if let Some(p) = &mut self.pocket {
            p.set_glow(self.lamp.read(cx).playing);
        }
        let turning = self.pocket.as_mut().is_some_and(|p| p.step(dt));
        let sliding = self.place(dt, high, side, cable);
        if let Some(e) = &self.error {
            return div().p(px(20.)).text_color(rgb(theme::FG)).child(format!("The pocket player can't draw here: {e}")).into_any_element();
        }

        let (paint, energy) = {
            let l = self.lamp.read(cx);
            let c = COLORS.iter().find(|c| c.0 == l.settings.pocket_color).unwrap_or(&COLORS[0]);
            (Paint { metal: if c.1 == 0 { l.accent } else { c.1 }, rough: c.2, wheel: c.3, accent: l.accent }, l.pulse)
        };
        let away = !self.out && !self.hover && self.pull.is_none() && (self.left.x - SHOWING).abs() < 0.5;
        // the video comes from lamp's second page, whether lamp itself is on the screen or not
        let film = !away && self.shown && self.lamp.read(cx).settings.pocket_screen == "video";
        if film || self.lamp.read(cx).pocket_film {
            let lamp = self.lamp.clone();
            cx.defer(move |cx| {
                let Some(shell) = lamp.read(cx).shell else { return };
                let _ = shell.update(cx, |_, window, cx| {
                    lamp.update(cx, |l, cx| {
                        if std::mem::replace(&mut l.pocket_film, film) != film {
                            cx.notify();
                        }
                        l.make_preview(window, cx);
                        l.seek_clip(cx);
                    })
                });
            });
        }
        // out of sight, only the edge shows: no need to keep its screen up to date
        let (mut dirty, mut face) = (false, None);
        if !away || self.shown_at.is_none() {
            self.read_art(cx);
            let f = self.read_face(cx);
            if f != self.face {
                let change = self.face.change(&f);
                if let Some(c) = change {
                    self.until = self.until.max(Instant::now() + Duration::from_secs_f32(c.secs + 0.08));
                }
                let film = (f.film > 0).then(|| self.lamp.read(cx).pocket_still.1.clone()).flatten();
                face = Some((f.clone(), self.art.as_ref().map(|a| a.1.clone()), change, film));
                self.face = f;
                dirty = true;
            }
        }
        let p = self.pocket.as_mut().unwrap();
        p.paint = paint;
        let e = if away { 0. } else { (energy * 20.).round() / 20. };
        dirty |= (p.energy - e).abs() > 0.01;
        p.energy = e;
        let moving = turning || Instant::now() < self.until;
        if let Some((tx, desk)) = &self.desk {
            if dirty || moving || sliding || self.asked == 0 {
                // extra sharpness only once it holds still
                let scale = (window.scale_factor() * if moving || sliding { 1. } else { 1.25 }).min(2.);
                let job = Job { shot: p.shot(scale), face, at: self.at, dims: self.dims, line: self.rope.as_ref().map(|r| r.p.clone()) };
                if tx.send(job).is_ok() {
                    self.asked += 1;
                }
            }
            let mut d = desk.lock().unwrap();
            let waiting = d.done < self.asked;
            if let Some(new) = d.ready.take() {
                if let Some(old) = self.shown_at.replace(new) {
                    let _ = window.drop_image(old.img);
                }
            }
            drop(d);
            if waiting {
                window.request_animation_frame();
            }
        }
        self.busy = sliding || moving || self.hover || self.grip.is_some() || self.mouse.is_some_and(|m| m.0 > -60. && m.1 > -60. && m.1 < high + 60. && m.0 < STRIP + 60.);
        // one last picture once everything rests, as sharp as it gets
        if sliding || moving {
            self.settle = true;
            window.request_animation_frame();
        } else if std::mem::take(&mut self.settle) {
            self.asked = self.asked.max(1);
            if let (Some((tx, _)), Some(p)) = (&self.desk, &self.pocket) {
                let job = Job { shot: p.shot((window.scale_factor() * 1.25).min(2.)), face: None, at: self.at, dims: self.dims, line: self.rope.as_ref().map(|r| r.p.clone()) };
                if tx.send(job).is_ok() {
                    self.asked += 1;
                    window.request_animation_frame();
                }
            }
        } else if self.face.slide.1 > 0 && !away {
            // a sliding title needs a steady tick, not sixty frames
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(38)).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
        let line = self.shown_at.as_ref().and_then(|d| d.line.clone());
        let picture = self.shown_at.as_ref().map(|d| (d.img.clone(), d.dims, d.at));
        let hand = self.hover || self.grip.is_some();
        div()
            .id("pocket")
            .size_full()
            .relative()
            .overflow_hidden()
            .when(hand, |d| d.cursor_pointer())
            .when_some(line, |d, p| d.child(canvas_(move |window| draw_cable(&p, window))))
            .when_some(picture, |d, (f, (w, h), (x, y))| d.child(div().absolute().left(px(x - w / 2.)).top(px(y - h / 2.)).w(px(w)).h(px(h)).child(img(f).size_full().object_fit(gpui::ObjectFit::Fill))))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| this.down(e, cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, e: &MouseUpEvent, window, cx| {
                if let Some(Grip::Screen { x, y }) = this.grip {
                    this.grip = None;
                    this.tap_screen(x, y, e.click_count, cx);
                    cx.notify();
                } else {
                    this.up(Some(e), window, cx);
                }
            }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, e: &MouseUpEvent, window, cx| this.up(Some(e), window, cx)))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, window, cx| this.moved(e, window, cx)))
            .on_scroll(cx.listener(|this, e: &gpui::ScrollEvent, _, cx| {
                let d = f32::from(e.delta.pixel_delta(px(20.)).y);
                if d != 0. && this.hover && this.out {
                    let list = screen_of(this.lamp.read(cx)) == Screen::Queue;
                    this.notch(if (d > 0.) != list { 1 } else { -1 }, cx);
                }
            }))
            .into_any_element()
    }
}

fn canvas_(paint: impl FnOnce(&mut Window) + 'static) -> impl IntoElement {
    canvas(|_, _, _| (), move |_, _, window, _| paint(window)).absolute().size_full()
}

/// The cable: a soft shadow, a dark edge, the rubber, and a line of light along it. Then the plug.
fn draw_cable(p: &[(f32, f32)], window: &mut Window) {
    let pt = |q: (f32, f32), o: (f32, f32)| gpui::point(px(q.0 + o.0), px(q.1 + o.1));
    let mut line = |width: f32, off: (f32, f32), color: u32| {
        let mut b = gpui::PathBuilder::stroke(px(width));
        b.move_to(pt(p[0], off));
        // through the middles, bending at the points: smooth at any angle
        for w in p.windows(2).skip(1) {
            let mid = ((w[0].0 + w[1].0) / 2., (w[0].1 + w[1].1) / 2.);
            b.curve_to(pt(mid, off), pt(w[0], off));
        }
        if let Ok(path) = b.build() {
            window.paint_path(path, rgba(color));
        }
    };
    line(7.5, (3., 5.), 0x00000018);
    line(5.0, (2., 3.5), 0x00000030);
    line(4.6, (0., 0.), 0x8d8779ff);
    line(3.6, (-0.2, -0.2), 0xeee9dfff);
    line(1.1, (-0.8, -0.6), 0xffffffd8);
    // the plug: a rubber sleeve that thins out along the cable, and a collar where it goes in
    let d = (p[1].0 - p[0].0, p[1].1 - p[0].1);
    let l = d.0.hypot(d.1).max(0.01);
    let u = (d.0 / l, d.1 / l);
    let mut bit = |from: f32, to: f32, width: f32, color: u32| {
        let mut b = gpui::PathBuilder::stroke(px(width));
        b.move_to(pt(p[0], (u.0 * from, u.1 * from)));
        b.line_to(pt(p[0], (u.0 * to, u.1 * to)));
        if let Ok(path) = b.build() {
            window.paint_path(path, rgba(color));
        }
    };
    bit(-6., 17., 10.6, 0x7f7a6eff);
    bit(-6., 16., 9.2, 0xf1ece2ff);
    bit(16., 24., 6.6, 0xe2dcd0ff);
    bit(-6., 4., 9.8, 0xb9b6b2ff);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Writes them to look at: SAMPLES=dir STILL=picture cargo test -p lamp-app --bins the_video_is -- --nocapture
    #[test]
    fn the_video_is_on_the_glass() {
        let still = match std::env::var("STILL") {
            Ok(p) => image::open(p).unwrap().resize_to_fill(432, 243, image::imageops::FilterType::Triangle).to_rgba8(),
            _ => image::RgbaImage::from_pixel(432, 243, image::Rgba([200, 40, 90, 255])),
        };
        let p = Picture::from_rgba(still.as_raw(), 432, 243).unwrap();
        let at = SCREENS.iter().position(|s| s.0 == Screen::Film).unwrap();
        for (film, side) in [(0, false), (1, false), (0, true), (1, true)] {
            let f = Face { screen: at, accent: 0xffb469, ink: 0xb9b4c4, title: "Party Tyme".into(), artist: "Midnite".into(), playing: true, secs: (61, 200), film, side, lights: 12, ..Default::default() };
            let px = paint_face(&f, Some(&p));
            let s = BODY.shape();
            let (w, h) = ((s.w * PRINT).round() as u32, (s.h * PRINT).round() as u32);
            assert_eq!(px.len(), (w * h * 4) as usize);
            if let Ok(d) = std::env::var("SAMPLES") {
                image::RgbaImage::from_raw(w, h, px).unwrap().save(format!("{d}/pocket_{film}_{side}.png")).unwrap();
            }
        }
    }
}
