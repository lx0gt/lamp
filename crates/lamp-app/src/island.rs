//! The pocket player: lamp's mini player as a little 3D music player that lives at the edge of your screen.
//!
//! It tucks away with just its side showing; point at it and it peeks, click and it slides out. Turn the wheel for
//! volume (or to move through a list), press its edges for screens / back / skip / play, press the lamp to select.
//! Grab the case and push it sideways to spin it around; drag it up or down to move it along the edge. The button in
//! the corner of its screen lays it on its side, with only the screen showing.
//!
//! It lives on a see-through layer (see `ghost`) that covers a strip of the screen, so it can turn and its cable can
//! swing without anything being cut off by a window's edge.

use crate::ghost::{Ghost, STRIP};
use crate::rope::Rope;
use crate::*;
use gpui::{MouseUpEvent, Subscription, Task, WindowKind};
use lamp_shelf::canvas::{self, bold, hand, sans, Align, Canvas, Picture};
use lamp_shelf::pocket::{Body, Paint, Pocket, MARGIN, PRINT};
use lamp_shelf::Spring;

const BODIES: [(Body, &str, &str); 4] = [(Body::Tall, "tall", "tall"), (Body::Wide, "wide", "wide"), (Body::Stick, "stick", "stick"), (Body::Tile, "tile", "tile")];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Screen {
    Now,
    Cover,
    Lyrics,
    Queue,
    Style,
}
const SCREENS: [(Screen, &str); 5] = [(Screen::Now, "now"), (Screen::Cover, "cover"), (Screen::Lyrics, "lyrics"), (Screen::Queue, "queue"), (Screen::Style, "style")];

/// Finishes: name, metal, roughness, wheel. "match" follows the cover.
const COLORS: [(&str, u32, f32, u32); 8] = [
    ("graphite", 0x55575c, 0.30, 0x1b1b20),
    ("silver", 0xc9cbce, 0.26, 0xf1ece2),
    ("rose", 0xd98a9b, 0.30, 0xf1ece2),
    ("cobalt", 0x3a63b8, 0.30, 0xf1ece2),
    ("lime", 0x9cc04a, 0.32, 0xf1ece2),
    ("amber", 0xe09a3c, 0.30, 0xf1ece2),
    ("violet", 0x8162b5, 0.30, 0x211a2c),
    ("match", 0, 0.28, 0xf1ece2),
];

const SHOWING: f32 = 17.; // how much stays on screen when tucked
const AWAY: f32 = -1.4; // how far it's turned while tucked in: nearly edge-on
const CHIP: f32 = 25.; // the lay-it-down button

/// What the mouse button went down on.
#[derive(Clone, Copy)]
enum Grip {
    Wheel { last: f32, total: f32, carry: f32, start: (f32, f32) },
    Hub,
    Screen { x: f32, y: f32 },
    Case { from: (f32, f32), last: (f32, f32), at: Instant, moved: f32, way: Option<bool>, y0: f32 },
    Cable,
}

/// Everything the front shows. When this is the same, the picture is the same.
#[derive(PartialEq, Clone, Default)]
struct Face {
    body: usize,
    screen: usize,
    color: String,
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
    chip: bool,
}

pub struct Island {
    lamp: Entity<Lamp>,
    _watch: Subscription,
    pocket: Option<Pocket>,
    error: Option<String>,
    frame: Option<Arc<gpui::RenderImage>>,
    face: Face,
    art: Option<(usize, Picture)>,
    out: bool,
    hover: bool,
    /// where its left side is, from the right edge of the screen
    left: Spring,
    /// the cable's pull on it
    shake: (Spring, Spring),
    rope: Option<Rope>,
    /// where the cable leaves the screen; it follows the player at its own pace
    tail: Option<(f32, f32)>,
    /// the mouse in the layer, and how fast it's going
    mouse: Option<(f32, f32)>,
    mouse_v: (f32, f32),
    mouse_at: Instant,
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
    /// bumps whenever the mouse comes or goes, so an old "tuck away" timer does nothing
    visit: u64,
    /// long titles slide across, like they used to
    marquee: (f32, Instant),
    y: f32,
    full: bool,
}

fn body_of(l: &Lamp) -> Body {
    BODIES.iter().find(|b| b.1 == l.settings.pocket_body).map(|b| b.0).unwrap_or(Body::Tall)
}
fn screen_of(l: &Lamp) -> Screen {
    SCREENS.iter().find(|s| s.1 == l.settings.pocket_screen).map(|s| s.0).unwrap_or(Screen::Now)
}
/// The screen's own size, as you'd read it: turned when the player lies down.
fn glass(b: Body, side: bool) -> (f32, f32) {
    let (_, _, w, h, _) = b.shape().screen;
    if side && lies(b) { (h, w) } else { (w, h) }
}
/// These have the screen above the wheel, so they lie down to hide it. The others are already lying (or have no wheel).
fn lies(b: Body) -> bool {
    matches!(b, Body::Tall | Body::Wide)
}
/// How much of the player shows when only its screen should.
fn screen_only(b: Body) -> f32 {
    let s = b.shape();
    match b {
        Body::Tall | Body::Wide => s.screen.1 + s.screen.3 + 11.,
        Body::Stick => s.screen.0 + s.screen.2 + 9.,
        Body::Tile => s.w + MARGIN * 0.5,
    }
}

/// `body` is passed in because lamp is mid-update when it opens this (so it can't be read here).
pub fn open(lamp: Entity<Lamp>, body: &str, y: f32, cx: &mut App) -> Task<anyhow::Result<WindowHandle<Island>>> {
    let body = BODIES.iter().find(|b| b.1 == body).map(|b| b.0).unwrap_or(Body::Tall);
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
                let (pocket, error) = match Pocket::new(body) {
                    Ok(p) => (Some(p), None),
                    Err(e) => (None, Some(format!("{e:#}"))),
                };
                let mut me = Island {
                    lamp,
                    _watch: watch,
                    pocket,
                    error,
                    frame: None,
                    face: Face::default(),
                    art: None,
                    out: true,
                    hover: false,
                    left: Spring { x: 40., v: 0. },
                    shake: Default::default(),
                    rope: None,
                    tail: None,
                    mouse: None,
                    mouse_v: (0., 0.),
                    mouse_at: Instant::now(),
                    at: (STRIP, 300.),
                    dims: (1., 1.),
                    solid: false,
                    shown: true,
                    busy: true,
                    last: Instant::now(),
                    grip: None,
                    sel: 0,
                    vol_until: None,
                    visit: 0,
                    marquee: (0., Instant::now()),
                    y,
                    full: false,
                };
                if let Some(p) = &mut me.pocket {
                    p.yaw.x = 0.;
                    p.swing_to(AWAY, true);
                }
                me.new_back();
                me.tuck_later(cx); // it says hello, then gets out of the way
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
                            let solid = m.hover || m.grip.is_some() || m.near_cable().is_some();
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
    fn tuck_later(&mut self, cx: &mut Context<Self>) {
        self.visit += 1;
        let visit = self.visit;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(3500)).await;
            let _ = this.update(cx, |this, cx| {
                if this.visit == visit && !this.hover && this.grip.is_none() {
                    if this.near_cable().is_some() {
                        return this.tuck_later(cx); // reaching for the cable
                    }
                    this.out = false;
                    cx.notify();
                }
            });
        })
        .detach();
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
        self.sel = if screen_of(l) == Screen::Style { COLORS.iter().position(|x| x.0 == l.settings.pocket_color).unwrap_or(0) } else { l.queue.current_index().unwrap_or(0) };
        self.marquee = (0., Instant::now());
    }

    fn menu(&mut self, cx: &mut Context<Self>) {
        let cur = screen_of(self.lamp.read(cx));
        let i = SCREENS.iter().position(|s| s.0 == cur).unwrap_or(0);
        self.set_screen(SCREENS[(i + 1) % SCREENS.len()].1, cx);
    }

    fn set_body(&mut self, name: &str, cx: &mut Context<Self>) {
        let n = name.to_string();
        self.lamp.update(cx, |l, cx| {
            l.settings.pocket_body = n;
            l.settings.save();
            cx.notify();
        });
        let body = body_of(self.lamp.read(cx));
        match Pocket::new(body) {
            Ok(mut p) => {
                p.yaw.x = 0.;
                p.swing_to(AWAY, true); // the new one turns to face you
                self.pocket = Some(p);
            }
            Err(e) => self.error = Some(format!("{e:#}")),
        }
        self.face = Face::default();
        self.new_back();
    }

    /// Lay it down with only the screen showing, or stand it up again.
    fn turn_over(&mut self, cx: &mut Context<Self>) {
        self.click_sound(cx);
        self.lamp.update(cx, |l, cx| {
            l.settings.pocket_side = !l.settings.pocket_side;
            l.settings.save();
            cx.notify();
        });
        self.out = true;
        self.marquee = (0., Instant::now());
        self.tuck_later(cx);
        cx.notify();
    }

    // ---------- the layer ----------

    /// A place in the layer, seen from the top-left of the player's picture.
    fn local(&self, m: (f32, f32)) -> (f32, f32) {
        (m.0 - self.at.0 + self.dims.0 / 2., m.1 - self.at.1 + self.dims.1 / 2.)
    }
    fn over(&self, m: (f32, f32)) -> bool {
        let (x, y) = self.local(m);
        self.pocket.as_ref().is_some_and(|p| p.hit(x, y).is_some())
    }
    fn near_cable(&self) -> Option<usize> {
        self.rope.as_ref()?.near(self.mouse?, 10.)
    }

    /// The mouse is here now.
    fn pointer(&mut self, at: Option<(f32, f32)>, cx: &mut Context<Self>) {
        let dt = self.mouse_at.elapsed().as_secs_f32().clamp(0.004, 0.1);
        self.mouse_at = Instant::now();
        let was = std::mem::replace(&mut self.mouse, at);
        let v = match (was, at) {
            (Some(a), Some(b)) => ((b.0 - a.0) / dt, (b.1 - a.1) / dt),
            _ => (0., 0.),
        };
        self.mouse_v = (self.mouse_v.0 * 0.4 + v.0 * 0.6, self.mouse_v.1 * 0.4 + v.1 * 0.6);
        if v != (0., 0.) && self.near_cable().is_some() {
            cx.notify(); // brushing past it
        }
        let over = at.is_some_and(|m| self.over(m));
        if over != self.hover {
            self.hover = over;
            if over {
                self.visit += 1;
            } else if self.grip.is_none() {
                if let Some(p) = &mut self.pocket {
                    p.look(None);
                }
                self.tuck_later(cx);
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
            c.text("by midnite, ft. eggnite", 0., s.h - 56., s.w, bold(10.5), canvas::rgb(0, 1.), Align::Center, 0.);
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
            Screen::Style => {
                self.sel = (self.sel as i32 + dir).rem_euclid(COLORS.len() as i32) as usize;
                self.set_color(cx);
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
    fn set_color(&mut self, cx: &mut Context<Self>) {
        let c = COLORS[self.sel.min(COLORS.len() - 1)].0.to_string();
        self.lamp.update(cx, |l, cx| {
            l.settings.pocket_color = c;
            l.save_soon = true;
            cx.notify();
        });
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
            // not the player: the cable, then
            if let (Some(i), Some(r)) = (self.near_cable(), &mut self.rope) {
                r.held = Some((i, m));
                self.grip = Some(Grip::Cable);
                cx.notify();
            }
            return;
        }
        let side = self.lamp.read(cx).settings.pocket_side;
        if !self.out && !side {
            self.out = true;
            self.visit += 1;
            self.click_sound(cx);
            cx.notify();
            return;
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
            Grip::Case { from: m, last: m, at: Instant::now(), moved: 0., way: None, y0: self.y }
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
                p.look(Some((mx / w * 2. - 1., my / h * 2. - 1.)));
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
            Grip::Case { from, last, at, moved, way, y0 } => {
                let (mx, my) = m;
                let (dx, dy) = (mx - last.0, my - last.1);
                let dt = at.elapsed().as_secs_f32();
                *at = Instant::now();
                *moved += dx.abs() + dy.abs();
                if way.is_none() && *moved > 7. {
                    *way = Some((mx - from.0).abs() >= (my - from.1).abs()); // sideways spins, up and down moves
                }
                match way {
                    Some(true) => {
                        if let Some(p) = &mut self.pocket {
                            p.turn(dx, dt);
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
            Grip::Cable => {
                if let Some(r) = &mut self.rope {
                    r.held = r.held.map(|(i, _)| (i, m));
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
            Grip::Cable => {
                if let Some(r) = &mut self.rope {
                    r.let_go();
                }
                self.tuck_later(cx);
            }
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
            Grip::Case { way, moved, .. } => match way {
                Some(true) => {
                    if let Some(p) = &mut self.pocket {
                        p.let_go();
                    }
                    self.click_sound(cx);
                }
                Some(false) => {
                    let y = self.y;
                    self.lamp.update(cx, |l, _| {
                        l.settings.pocket_y = y;
                        l.save_soon = true;
                    });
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
        let (screen, body, side) = {
            let l = self.lamp.read(cx);
            (screen_of(l), body_of(l), l.settings.pocket_side)
        };
        let (w, h) = glass(body, side);
        // as you see it, when it's lying down
        let (x, y) = if side && lies(body) { (y, h - x) } else { (x, y) };
        if x > w - CHIP - 12. && y < CHIP + 12. && (screen != Screen::Style || h > 120.) {
            return self.turn_over(cx);
        }
        match screen {
            Screen::Queue => {
                let (from, row, _) = self.queue_window(h, cx);
                let i = from + ((y - 6.) / row).max(0.) as usize;
                if i < self.lamp.read(cx).queue.len() {
                    self.sel = i;
                    self.select(cx);
                }
            }
            Screen::Style => {
                for (r, what) in style_spots(w, h) {
                    if x >= r.0 && x <= r.0 + r.2 && y >= r.1 && y <= r.1 + r.3 {
                        self.click_sound(cx);
                        match what {
                            Spot::Body(i) => self.set_body(BODIES[i].1, cx),
                            Spot::Color(i) => {
                                self.sel = i;
                                self.set_color(cx);
                            }
                        }
                        break;
                    }
                }
            }
            _ if body == Body::Tile || side => {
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
        if (body == Body::Tile || side) && clicks == 2 && matches!(screen, Screen::Queue | Screen::Style) {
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

    /// Move the player and its cable along. True while either is still moving.
    fn place(&mut self, dt: f32, high: f32, side: bool, cable: bool) -> bool {
        let Some(p) = &mut self.pocket else { return false };
        let s = p.body.shape();
        let down = side && lies(p.body);
        p.lie_down(down, false);
        // how far its left side is from the edge of the screen, and how much it's turned away
        let out = if side { screen_only(p.body) } else { (if down { s.h } else { s.w }) + MARGIN };
        let (to, turn) = if self.full {
            (-60., AWAY)
        } else if side {
            (out, 0.)
        } else if self.out {
            (out, 0.)
        } else if self.hover {
            (SHOWING + 34., AWAY * 0.78)
        } else {
            (SHOWING, AWAY)
        };
        p.swing_to(turn, false);
        // in small steps, so a slow frame can't throw it
        for _ in 0..4 {
            self.left.step(to, 12.5, dt / 4.);
        }
        let mut moving = (self.left.x - to).abs() > 0.15 || self.left.v.abs() > 1.;
        if !moving {
            self.left = Spring { x: to, v: 0. };
        }
        let tug = match self.rope.as_ref().map(|r| r.tug()) {
            Some(None) => {
                // pulled too far: it slips out of your fingers
                if let Some(r) = &mut self.rope {
                    r.let_go();
                }
                self.grip = None;
                (0., 0.)
            }
            Some(Some(t)) => t,
            None => (0., 0.),
        };
        for (sp, t) in [(&mut self.shake.0, tug.0 * 20.), (&mut self.shake.1, tug.1 * 14.)] {
            // a light thing on a springy hand: it bobs when the cable is let go
            for _ in 0..8 {
                let h = dt / 8.;
                sp.v += ((t - sp.x) * 420. - sp.v * 9.) * h;
                sp.x += sp.v * h;
            }
            if (sp.x - t).abs() < 0.05 && sp.v.abs() < 0.5 {
                *sp = Spring { x: t, v: 0. };
            } else {
                moving = true;
            }
        }
        p.tip_to(-tug.0 * 0.22);
        self.dims = p.window();
        let (_, fh) = self.dims;
        // the case stays where you left it whichever way it lies
        let tall = s.h + MARGIN * 2.;
        let mid = tall / 2. + (high - tall).max(0.) * self.y;
        let mid = mid.clamp(fh.min(high) / 2., (high - fh / 2.).max(fh.min(high) / 2.));
        self.at = (STRIP - self.left.x + p.half_width() + self.shake.0.x, mid + self.shake.1.x);

        if !cable || self.full {
            self.rope = None;
            self.tail = None;
            return moving;
        }
        let (j, dir) = p.jack();
        let jack = (self.at.0 + j.0, self.at.1 + j.1);
        // it leaves the screen a little to the left of the player, and goes away with it when that's tucked in
        let length = high + 190.;
        let to = if side && jack.0 > STRIP {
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
        let brush = self.mouse.filter(|_| rope.held.is_none()).map(|m| (m, self.mouse_v));
        rope.step(dt, jack, dir, end, brush) | moving
    }

    // ---------- what the front shows ----------

    fn read_face(&mut self, cx: &App) -> Face {
        let sel = self.sel;
        let l = self.lamp.read(cx);
        let body = body_of(l);
        let screen = screen_of(l);
        let side = self.pocket.as_ref().is_some_and(|p| if lies(body) { p.lying() } else { l.settings.pocket_side });
        let (w, h) = glass(body, side);
        let t = l.queue.current();
        let title = t.map(|t| t.title.clone()).unwrap_or_else(|| "the lamp is off".into());
        let artist = t.map(|t| t.artist_line()).unwrap_or_else(|| "pick a song".into());
        let c = COLORS.iter().find(|c| c.0 == l.settings.pocket_color).unwrap_or(&COLORS[0]);
        let light_wheel = (c.3 >> 8 & 0xff) > 0x80;
        let mut f = Face {
            body: body as usize,
            screen: screen as usize,
            color: l.settings.pocket_color.clone(),
            accent: l.accent,
            ink: if light_wheel { 0x2b2733 } else { 0xb9b4c4 },
            playing: l.playing,
            art: l.now_art().map(|n| n.0.id.0).unwrap_or(0),
            vol: self.vol_until.is_some_and(|u| Instant::now() < u).then_some((l.volume * 100.).round() as u32),
            lights: (l.volume * 30.).round() as u32,
            click: l.settings.pocket_click,
            side,
            chip: self.hover && self.grip.is_none() && (screen != Screen::Style || h > 120.),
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
                        v.iter().enumerate().skip(from).take(n).map(|(i, x)| (if x.text.is_empty() { "\u{266a}".into() } else { x.text.clone() }, Some(i) == c)).collect()
                    }
                    Some(lyrics::Lyrics::Plain(p)) => p.lines().filter(|l| !l.trim().is_empty()).take(n).map(|x| (x.to_string(), false)).collect(),
                    _ => vec![(if t.is_some() { "no words for this one" } else { "nothing playing" }.into(), false)],
                };
            }
            Screen::Queue => {
                let (from, _, fit) = self.queue_window(h, cx);
                let cur = l.queue.current_index();
                f.rows = l.queue.tracks().iter().enumerate().skip(from).take(fit).map(|(i, t)| (t.title.clone(), i == sel, Some(i) == cur)).collect();
            }
            Screen::Style => {}
            _ => {
                f.secs = (pos as u32, l.dur as u32);
                // the line being sung, under the title
                if let Some((_, y @ lyrics::Lyrics::Synced(v))) = &l.lyrics {
                    f.lines = y.current(l.lyric_clock()).map(|i| vec![(v[i].text.clone(), true)]).unwrap_or_default();
                }
                // a title that doesn't fit slides across
                let tw = match (screen, body) {
                    (Screen::Now, Body::Tall) if side => f32::MAX, // two lines there
                    (Screen::Now, Body::Wide) => w - 118.,
                    (Screen::Now, Body::Stick) => w - 106.,
                    _ => w - 24.,
                };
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

    fn draw_face(&mut self, f: &Face, cx: &App) {
        let (Some(p), l) = (&self.pocket, self.lamp.read(cx)) else { return };
        // the cover, once per song
        match l.now_art() {
            Some((i, ..)) if self.art.as_ref().map(|a| a.0) != Some(i.id.0) => {
                let s = i.size(0);
                if let Some(b) = i.as_bytes(0) {
                    let rgba: Vec<u8> = b.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
                    self.art = Picture::from_rgba(&rgba, s.width.0 as u32, s.height.0 as u32).map(|p| (i.id.0, p));
                }
            }
            None => self.art = None,
            _ => {}
        }
        let shape = p.body.shape();
        let mut face = Canvas::new(shape.w, shape.h, PRINT);
        let (gx, gy, _, _, r) = shape.screen;
        let (w, h) = glass(p.body, f.side);
        let down = f.side && lies(p.body);
        // lying down, the screen is drawn upright on its own and laid in sideways
        let (sx, sy) = if down { (0., 0.) } else { (gx, gy) };
        let mut c = if down { Canvas::new(w, h, PRINT) } else { Canvas::new(shape.w, shape.h, PRINT) };
        let rgb_ = canvas::rgb;
        let (fg, muted, dim) = (rgb_(theme::FG, 1.), rgb_(0xb5b1c2, 1.), rgb_(0x7d7889, 1.));
        let ac = f.accent;
        // the screen's own background: dark, warmed by the song
        c.grad(sx, sy, w, h, r, rgb_(theme::mix(0x0e0c14, ac, 0.20), 1.), rgb_(0x0a0910, 1.));
        let art_ = |c: &mut Canvas, me: &Self, x: f32, y: f32, s: f32, r: f32| match &me.art {
            Some((_, p)) => c.image(p, x, y, s, s, r),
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
        match (SCREENS[f.screen].0, p.body) {
            (Screen::Now, Body::Tall) if down => {
                art_(&mut c, self, sx + 11., sy + 11., 76., 8.);
                let (x, tw) = (sx + 98., w - 108.);
                let two = Canvas::measure(&f.title, bold(14.5)) > tw - if f.chip { CHIP } else { 0. };
                c.lines(&f.title, x, sy + 13. + if f.chip { 16. } else { 0. }, tw, if two && !f.chip { 2 } else { 1 }, bold(14.5), fg, Align::Left, 0.);
                c.text(&f.artist, x, sy + if two || f.chip { 52. } else { 34. }, tw, sans(11.5), muted, Align::Left, 0.);
                c.lines(&line, sx + 12., sy + 95., w - 24., 1, hand(16.), rgb_(ac, 1.), Align::Left, 0.);
                bar(&mut c, sx + 12., sy + 128., w - 24.);
                c.text(&view::clock(f.secs.0 as f64), sx + 12., sy + 138., 60., sans(10.), dim, Align::Left, 0.);
                c.text(&left(f), sx + w - 72., sy + 138., 60., sans(10.), dim, Align::Right, 0.);
            }
            (Screen::Now, Body::Tall) => {
                art_(&mut c, self, sx + 32., sy + 11., w - 64., 8.);
                let y = sy + 118.;
                c.text(&f.title, sx + 12., y, w - 24., bold(15.), fg, Align::Left, slide);
                c.text(&f.artist, sx + 12., y + 20., w - 24., sans(11.5), muted, Align::Left, 0.);
                c.text(&line, sx + 12., y + 37., w - 24., hand(13.5), rgb_(ac, 1.), Align::Left, 0.);
                bar(&mut c, sx + 12., y + 60., w - 24.);
                c.text(&view::clock(f.secs.0 as f64), sx + 12., y + 67., 60., sans(9.5), dim, Align::Left, 0.);
                c.text(&left(f), sx + w - 72., y + 67., 60., sans(9.5), dim, Align::Right, 0.);
            }
            (Screen::Now, Body::Tile) => {
                art_(&mut c, self, sx + 14., sy + 14., 84., 9.);
                c.icon(canvas::LAMP_MARK, 64., sx + w - 48., sy + 14., 34., ac, if f.playing { 1. } else { 0.35 });
                c.text(&f.title, sx + 14., sy + 108., w - 28., bold(16.), fg, Align::Left, slide);
                c.text(&f.artist, sx + 14., sy + 129., w - 28., sans(12.), muted, Align::Left, 0.);
                c.text(&line, sx + 14., sy + 146., w - 28., hand(14.5), rgb_(ac, 1.), Align::Left, 0.);
                bar(&mut c, sx + 14., sy + 174., w - 28.);
            }
            (Screen::Now, Body::Wide) if down => {
                art_(&mut c, self, sx + 12., sy + 12., w - 24., 9.);
                let y = sy + w - 2.;
                c.text(&f.title, sx + 12., y, w - 24., bold(15.), fg, Align::Left, slide);
                c.text(&f.artist, sx + 12., y + 20., w - 24., sans(11.5), muted, Align::Left, 0.);
                c.text(&line, sx + 12., y + 37., w - 24., hand(14.), rgb_(ac, 1.), Align::Left, 0.);
                bar(&mut c, sx + 12., sy + h - 22., w - 24.);
            }
            (Screen::Now, b) => {
                let s = if b == Body::Stick { 58. } else { 84. };
                art_(&mut c, self, sx + 12., sy + 12., s, 8.);
                let x = sx + s + 24.;
                let tw = w - s - 36.;
                c.text(&f.title, x, sy + 14., tw, bold(15.), fg, Align::Left, slide);
                c.text(&f.artist, x, sy + 34., tw, sans(11.5), muted, Align::Left, 0.);
                c.lines(&line, x, sy + 52., tw, if b == Body::Stick { 1 } else { 2 }, hand(14.), rgb_(ac, 1.), Align::Left, 0.);
                let y = sy + h - 26.;
                bar(&mut c, sx + 12., y, w - 24.);
                c.text(&view::clock(f.secs.0 as f64), sx + 12., y + 7., 60., sans(9.5), dim, Align::Left, 0.);
                c.text(&left(f), sx + w - 72., y + 7., 60., sans(9.5), dim, Align::Right, 0.);
            }
            (Screen::Cover, _) => {
                match &self.art {
                    Some((_, p)) => c.image(p, sx, sy, w, h, r),
                    None => c.icon(canvas::LAMP_MARK, 64., sx + w / 2. - 35., sy + h / 2. - 40., 70., 0xffffff, 0.3),
                }
                c.grad(sx, sy + h * 0.45, w, h * 0.55, r, rgb_(0, 0.), rgb_(0, 0.88));
                c.text(&f.title, sx + 12., sy + h - 44., w - 24., bold(15.), fg, Align::Left, slide);
                c.text(&f.artist, sx + 12., sy + h - 25., w - 24., sans(11.5), muted, Align::Left, 0.);
            }
            (Screen::Lyrics, _) => {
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
            (Screen::Queue, _) => {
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
            (Screen::Style, _) => {
                if h > 120. {
                    c.text("make it yours", sx + 12., sy + 8., w - 24., hand(18.), fg, Align::Left, 0.);
                }
                for ((x, y, ww, hh), what) in style_spots(w, h) {
                    let (x, y) = (sx + x, sy + y);
                    match what {
                        Spot::Body(i) => {
                            let on = i == f.body;
                            c.rect(x, y, ww, hh, 7., if on { rgb_(ac, 1.) } else { rgb_(0xffffff, 0.12) });
                            c.text(BODIES[i].2, x, y + (hh - 14.) / 2., ww, sans(11.5), if on { rgb_(theme::INK, 1.) } else { fg }, Align::Center, 0.);
                        }
                        Spot::Color(i) => {
                            let m = if COLORS[i].1 == 0 { ac } else { COLORS[i].1 };
                            c.grad(x, y, ww, hh, 8., rgb_(theme::mix(m, 0xffffff, 0.3), 1.), rgb_(theme::mix(m, 0, 0.2), 1.));
                            if COLORS[i].0 == f.color {
                                c.stroke_rect(x - 2.5, y - 2.5, ww + 5., hh + 5., 10., 2., fg);
                            }
                        }
                    }
                }
            }
        }
        if let Some(v) = f.vol {
            let y = sy + h - 38.;
            c.rect(sx + 7., y, w - 14., 31., 9., rgb_(0x16131e, 0.96));
            c.icon(&icons::shapes("volume").unwrap().0, 24., sx + 15., y + 8., 15., theme::FG, 1.);
            c.rect(sx + 38., y + 13.5, w - 84., 4., 2., rgb_(0xffffff, 0.2));
            c.rect(sx + 38., y + 13.5, (w - 84.) * v as f32 / 100., 4., 2., rgb_(ac, 1.));
            c.text(&v.to_string(), sx + w - 42., y + 8., 28., sans(12.), fg, Align::Right, 0.);
        }
        if f.chip {
            // lay it down / stand it up
            let (x, y) = (sx + w - CHIP - 7., sy + 7.);
            c.rect(x, y, CHIP, CHIP, 8., rgb_(0x16131e, 0.9));
            c.stroke_rect(x + 0.5, y + 0.5, CHIP - 1., CHIP - 1., 7.5, 1., rgb_(0xffffff, 0.22));
            if let Some((b, v)) = icons::shapes("turn") {
                c.icon(&b, v, x + 4.5, y + 4.5, CHIP - 9., theme::FG, 1.);
            }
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
        p.set_front(&c.rgba());
    }
}

enum Spot {
    Body(usize),
    Color(usize),
}
/// Where the choices sit on the style screen: ((x, y, w, h), what).
fn style_spots(w: f32, h: f32) -> Vec<((f32, f32, f32, f32), Spot)> {
    let mut v = Vec::new();
    let (top, per) = if h < 120. { (10., 4) } else if w > 220. { (36., 4) } else { (36., 2) };
    let bw = (w - 24. - (per as f32 - 1.) * 6.) / per as f32;
    for i in 0..4 {
        v.push(((12. + (i % per) as f32 * (bw + 6.), top + (i / per) as f32 * 30., bw, 24.), Spot::Body(i)));
    }
    let y = top + (4 / per) as f32 * 30. + 8.;
    let per = if h < 120. { 8 } else { 4 };
    let s = if h < 120. { 27. } else { ((h - y - 14. - 10.) / 2.).min((w - 24. - 30.) / 4.).min(34.) };
    let gap = (w - 24. - per as f32 * s) / (per as f32 - 1.);
    for i in 0..COLORS.len() {
        v.push(((12. + (i % per) as f32 * (s + gap), y + (i / per) as f32 * (s + 10.), s, s), Spot::Color(i)));
    }
    v
}

impl Render for Island {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // where the layer hears nothing by itself (Linux), the window still knows when the mouse has left
        if self.hover && self.grip.is_none() && !cfg!(any(windows, target_os = "macos")) && !window.is_window_hovered() {
            self.pointer(None, cx);
        }
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        let high = f32::from(window.viewport_size().height);
        let (side, cable) = {
            let s = &self.lamp.read(cx).settings;
            (s.pocket_side, s.pocket_cable)
        };
        let sliding = self.place(dt, high, side, cable);
        if let Some(e) = &self.error {
            return div().p(px(20.)).text_color(rgb(theme::FG)).child(format!("The pocket player can't draw here: {e}")).into_any_element();
        }

        let (body, paint, playing, energy) = {
            let l = self.lamp.read(cx);
            let c = COLORS.iter().find(|c| c.0 == l.settings.pocket_color).unwrap_or(&COLORS[0]);
            (body_of(l), Paint { metal: if c.1 == 0 { l.accent } else { c.1 }, rough: c.2, wheel: c.3, accent: l.accent }, l.playing, l.pulse)
        };
        let away = !side && !self.out && !self.hover && (self.left.x - SHOWING).abs() < 0.5;
        // out of sight, only the edge shows: no need to keep its screen up to date
        let mut dirty = false;
        if !away || self.frame.is_none() {
            let f = self.read_face(cx);
            if f != self.face {
                self.draw_face(&f, cx);
                self.face = f;
                dirty = true;
            }
        }
        let moving = {
            let p = self.pocket.as_mut().unwrap();
            p.paint = paint;
            p.set_glow(playing);
            let e = if away { 0. } else { (energy * 20.).round() / 20. };
            dirty |= (p.energy - e).abs() > 0.01;
            p.energy = e;
            p.step(dt)
        };
        if dirty || moving || self.frame.is_none() {
            let scale = (window.scale_factor() * 1.25).min(2.);
            if let Some(i) = self.pocket.as_mut().unwrap().render(scale).ok().and_then(|(px, w, h)| art::from_bgra(px, w, h)) {
                if let Some(old) = self.frame.replace(i) {
                    let _ = window.drop_image(old);
                }
            }
        }
        self.busy = sliding || moving || self.hover || self.grip.is_some() || self.mouse.is_some_and(|m| m.0 > -60. && m.1 > -60. && m.1 < high + 60. && m.0 < STRIP + 60.);
        if sliding || moving {
            window.request_animation_frame();
        } else if self.face.slide.1 > 0 && !away {
            // a sliding title needs a steady tick, not sixty frames
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(38)).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
        let _ = body;
        let ((w, h), (x, y)) = (self.dims, self.at);
        let line = self.rope.as_ref().map(|r| r.p.clone());
        let hand = self.hover || self.grip.is_some() || self.near_cable().is_some();
        div()
            .id("pocket")
            .size_full()
            .relative()
            .overflow_hidden()
            .when(hand, |d| d.cursor_pointer())
            .when_some(line, |d, p| d.child(canvas_(move |window| draw_cable(&p, window))))
            .when_some(self.frame.clone(), |d, f| d.child(div().absolute().left(px(x - w / 2.)).top(px(y - h / 2.)).w(px(w)).h(px(h)).child(img(f).size_full().object_fit(gpui::ObjectFit::Fill))))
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
                if d != 0. && this.hover && (this.out || this.lamp.read(cx).settings.pocket_side) {
                    let list = matches!(screen_of(this.lamp.read(cx)), Screen::Queue | Screen::Style);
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
    #[test]
    fn style_choices_fit_every_screen() {
        for (b, ..) in BODIES {
            for side in [false, true] {
                let (w, h) = glass(b, side);
                let spots = style_spots(w, h);
                assert_eq!(spots.len(), BODIES.len() + COLORS.len());
                for ((x, y, sw, sh), _) in spots {
                    assert!(x >= 0. && y >= 0. && sw > 12. && x + sw <= w + 0.5 && y + sh <= h + 0.5, "{b:?}: {x} {y} {sw} {sh} in {w}x{h}");
                }
            }
        }
    }
}
