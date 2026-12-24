//! The pictures immersive mode is made of: the lit wall behind everything, the queue on a turned sheet of glass, and
//! the dial. Each is its own small shader and is only drawn when something in it moves.

use crate::canvas::{self, bold, hand, sans, Align, Canvas, Picture};
use crate::gpu::Painter;
use crate::Spring;
use bytemuck::{Pod, Zeroable};

const BACK: u32 = 1024;
const SHEET: (u32, u32) = (832, 1344);
/// how much of its picture the card takes (matches panel.wgsl)
const CARD: f32 = 0.111;
/// rows on the sheet, the song now among them
pub const ROWS: usize = 9;
/// strips round the dial
pub const FAN: usize = 7;
const HALF_W: f32 = 0.62;
const ROW_H: f32 = 0.192;
const FIRST: f32 = 0.655;
const FAN_STEP: f32 = 0.30;
/// how many strips above the middle the next song sits
const FAN_TOP: f32 = 1.4;
/// How much of the world the sheet's picture shows, top to bottom.
const SHEET_VIEW: f32 = 2.16;
const DIAL_VIEW: f32 = 1.72;

type M4 = [f32; 4];
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BackU {
    res: M4,
    now: M4,
    mood: M4,
    c0: M4,
    c1: M4,
    frame: M4,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PanelU {
    res: M4,
    turn: M4,
    glass: M4,
    row: M4,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DialU {
    res: M4,
    ring: M4,
    c: M4,
    fan: M4,
    roll: M4,
}

/// A song as it's written on the sheet and the dial.
#[derive(Clone)]
pub struct Line {
    pub title: String,
    pub artist: String,
    pub cover: Option<std::sync::Arc<Picture>>,
}

/// What the mouse is on in the dial.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum On {
    Time(f32),
    Volume(f32),
    /// the song in the middle
    Cover,
    /// this many songs after the one now
    Next(usize),
}

pub struct Immerse {
    back: Option<Painter>,
    panel: Option<Painter>,
    dial: Option<Painter>,
    /// where the picture now lives (0 or 1), and how far it has faded in
    side: usize,
    fade: f32,
    drift: f32,
    time: f32,
    pub playing: bool,
    /// 0..1, how loud; None when lamp can't hear it
    pub level: Option<f32>,
    energy: Spring,
    pulse: Spring,
    beats: u32,
    pulse_to: f32,
    c: ([f32; 3], [f32; 3]),
    c_to: ([f32; 3], [f32; 3]),
    pub light: bool,
    light_x: Spring,
    slide: Spring,
    /// the dial's cover rolling in, and whether there was one before
    roll: Spring,
    had: bool,
    lift: Spring,
    tilt: (Spring, Spring),
    pub tilt_to: (f32, f32),
    pub hover: Option<usize>,
    pub progress: f32,
    pub volume: f32,
}

fn lin(c: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| (((c >> s) & 0xff) as f32 / 255.).powf(2.2))
}
fn srgb(c: [f32; 3]) -> [f32; 3] {
    c.map(|v| v.max(0.).powf(1. / 2.2))
}

impl Default for Immerse {
    fn default() -> Self {
        Self::new()
    }
}
impl Immerse {
    pub fn new() -> Self {
        let c = (lin(0xffb86b), lin(0xff7a5c));
        Self {
            back: None,
            panel: None,
            dial: None,
            side: 0,
            fade: 1.,
            drift: 0.,
            time: 0.,
            playing: false,
            level: None,
            energy: Spring::default(),
            pulse: Spring::default(),
            beats: 0,
            pulse_to: 0.,
            c,
            c_to: c,
            light: true,
            light_x: Spring::default(),
            slide: Spring::default(),
            roll: Spring::default(),
            had: false,
            lift: Spring::default(),
            tilt: Default::default(),
            tilt_to: (0., 0.),
            hover: None,
            progress: 0.,
            volume: 1.,
        }
    }
    fn back(&mut self) -> anyhow::Result<&mut Painter> {
        if self.back.is_none() {
            self.back = Some(Painter::new("immersive wall", concat!(include_str!("full.wgsl"), include_str!("back.wgsl")), std::mem::size_of::<BackU>() as u64, (BACK, BACK, 2))?);
        }
        Ok(self.back.as_mut().unwrap())
    }
    fn panel(&mut self) -> anyhow::Result<&mut Painter> {
        if self.panel.is_none() {
            self.panel = Some(Painter::new("immersive queue", concat!(include_str!("full.wgsl"), include_str!("panel.wgsl")), std::mem::size_of::<PanelU>() as u64, (SHEET.0, SHEET.1, 2))?);
        }
        Ok(self.panel.as_mut().unwrap())
    }
    fn dial(&mut self) -> anyhow::Result<&mut Painter> {
        if self.dial.is_none() {
            self.dial = Some(Painter::new("immersive dial", concat!(include_str!("full.wgsl"), include_str!("dial.wgsl")), std::mem::size_of::<DialU>() as u64, (BACK, BACK, 3))?);
        }
        Ok(self.dial.as_mut().unwrap())
    }

    /// The song's cover, and the two colours its light has.
    pub fn set_cover(&mut self, rgba: &[u8], w: u32, h: u32, colours: [u32; 2]) -> anyhow::Result<()> {
        let img = crate::spine::resize_rgba(rgba, w, h, BACK, BACK);
        self.side = 1 - self.side;
        self.fade = 0.;
        let l = self.side as u32;
        self.back()?.set_layer(l, &img);
        self.dial()?.copy_layer(0, 1);
        self.dial()?.set_layer(0, &img);
        if std::mem::replace(&mut self.had, true) {
            self.roll = Spring { x: 1., v: 0. };
        }
        self.set_colours(colours);
        Ok(())
    }
    pub fn set_colours(&mut self, c: [u32; 2]) {
        self.c_to = (lin(c[0]), lin(c[1]));
    }
    /// The sheet or the dial would look different now than a moment ago.
    pub fn turning(&self) -> bool {
        self.slide.x.abs() > 1e-3
            || self.roll.x > 1e-3
            || (self.lift.x - 1.).abs() > 1e-3
            || (self.tilt.0.x - self.tilt_to.0).abs() > 2e-3
            || (self.tilt.1.x - self.tilt_to.1).abs() > 2e-3
            || (0..3).any(|k| (self.c.0[k] - self.c_to.0[k]).abs() > 2e-3)
    }
    /// Turn the sheet right away (for working out what the mouse is on).
    pub fn aim(&mut self, x: f32, y: f32) {
        (self.tilt.0.x, self.tilt.1.x) = (x, y);
    }

    /// The queue from the song now on. `stepped`: it moved on by one, so the rows glide up instead of jumping.
    pub fn set_lines(&mut self, l: &[Line], accent: u32, stepped: bool) -> anyhow::Result<()> {
        let (sheet, card) = sheet(l, accent);
        let strips = strips(&l[1.min(l.len())..]);
        let p = self.panel()?;
        p.set_layer(0, &sheet);
        p.set_layer(1, &card);
        self.dial()?.set_layer(2, &strips);
        if stepped {
            self.slide = Spring { x: -1., v: 0. }; // everything starts one row lower
            self.lift = Spring { x: 0.25, v: 0. };
        }
        Ok(())
    }

    pub fn beat(&mut self, n: u32) {
        if n != self.beats {
            self.beats = n;
            if self.playing {
                self.pulse_to = 1.;
            }
        }
    }

    /// Move everything on by `dt`. True while there's something to see moving.
    pub fn step(&mut self, dt: f32) -> bool {
        let dt = dt.min(0.05);
        self.time += dt;
        self.fade = (self.fade + dt / 1.1).min(1.);
        // everything about the light goes through springs: it leans and swells, it never jumps
        let want = match (self.playing, self.level) {
            (false, _) => 0.,
            (true, Some(l)) => l.clamp(0., 1.),
            (true, None) => 0.42 + 0.10 * (self.time * 0.9).sin(),
        };
        self.energy.step(want, 3.2, dt);
        self.pulse_to *= (-dt * 5.5).exp();
        self.pulse.step(self.pulse_to, 15., dt);
        self.drift += dt * (0.12 + 1.1 * self.energy.x.max(0.) + 0.5 * self.pulse.x.max(0.));
        self.light_x.step(self.light as u8 as f32, 4., dt);
        for k in 0..3 {
            let f = 1. - (-dt * 2.2).exp();
            self.c.0[k] += (self.c_to.0[k] - self.c.0[k]) * f;
            self.c.1[k] += (self.c_to.1[k] - self.c.1[k]) * f;
        }
        self.slide.step(0., 9., dt);
        self.roll.step(0., 5.2, dt);
        self.lift.step(1., 9., dt);
        self.tilt.0.step(self.tilt_to.0, 4., dt);
        self.tilt.1.step(self.tilt_to.1, 4., dt);
        self.playing || self.fade < 1. || self.energy.x > 0.01 || self.turning() || (self.light_x.x - self.light as u8 as f32).abs() > 2e-3
    }

    /// `k`: logical pixels per picture pixel. `frame`: what the light runs round, in logical pixels.
    pub fn draw_back(&mut self, w: u32, h: u32, k: f32, frame: [f32; 4]) -> anyhow::Result<Vec<u8>> {
        let f = self.fade * self.fade * (3. - 2. * self.fade);
        let v = |c: [f32; 3]| [c[0], c[1], c[2], 0.];
        let u = BackU {
            res: [w as f32, h as f32, k, self.time],
            now: [self.side as f32, 1. - self.side as f32, f, 0.36 + 0.03 * self.pulse.x],
            mood: [self.energy.x.max(0.), self.pulse.x.clamp(0., 1.), self.light_x.x.clamp(0., 1.) * (0.30 + 0.70 * (self.energy.x * 2.5).clamp(0., 1.)), self.drift],
            c0: v(self.c.0),
            c1: v(self.c.1),
            frame,
        };
        self.back()?.draw(bytemuck::bytes_of(&u), w, h)
    }

    fn turn(&self) -> (f32, f32) {
        (0.50 + 0.05 * self.tilt.0.x, 0.04 * self.tilt.1.x)
    }
    pub fn draw_panel(&mut self, w: u32, h: u32) -> anyhow::Result<Vec<u8>> {
        let (a, b) = self.turn();
        let c = srgb(self.c.0);
        let u = PanelU {
            res: [w as f32, h as f32, SHEET_VIEW / h as f32, 1.],
            turn: [a, b, self.slide.x, self.lift.x.clamp(0., 1.2)],
            glass: [c[0], c[1], c[2], self.pulse.x.clamp(0., 1.)],
            row: [ROW_H, FIRST, self.hover.filter(|h| *h > 0).map(|h| h as f32).unwrap_or(-1.), HALF_W],
        };
        self.panel()?.draw(bytemuck::bytes_of(&u), w, h)
    }
    /// Which row is under this point of the sheet's picture (0..1): 0 is the song now.
    pub fn row_at(&self, x: f32, y: f32, aspect: f32) -> Option<usize> {
        let q = ((x - 0.5) * aspect * SHEET_VIEW, (0.5 - y) * SHEET_VIEW);
        let (a, b) = self.turn();
        use glam::Vec3;
        let (ex, ey) = (Vec3::new(a.cos(), 0., -a.sin()), Vec3::new(b.sin() * a.sin(), b.cos(), b.sin() * a.cos()));
        let n = ex.cross(ey);
        let (ro, rd) = (Vec3::new(0., 0., 3.4), Vec3::new(q.0, q.1, -3.4));
        let p = ro + rd * (-ro.dot(n) / rd.dot(n));
        let (u, v) = (p.dot(ex), p.dot(ey));
        let r = ((FIRST - v) / ROW_H + 0.5).floor();
        (u.abs() < HALF_W * 1.05 && r >= 0. && r < ROWS as f32).then_some(r as usize)
    }

    pub fn draw_dial(&mut self, w: u32, h: u32) -> anyhow::Result<Vec<u8>> {
        let c = srgb(self.c.0);
        let u = DialU {
            res: [w as f32, h as f32, DIAL_VIEW / h as f32, self.time],
            ring: [self.progress, self.volume, self.pulse.x.clamp(0., 1.), self.hover.map(|h| h as f32).unwrap_or(-9.)],
            c: [c[0], c[1], c[2], self.playing as u8 as f32],
            fan: [FAN_TOP + self.slide.x, FAN as f32, FAN_STEP, self.slide.x],
            roll: [self.roll.x.clamp(0., 1.), 1., 0., 0.],
        };
        self.dial()?.draw(bytemuck::bytes_of(&u), w, h)
    }
    /// The time and the volume in this direction from the middle of the dial.
    pub fn around(&self, x: f32, y: f32, aspect: f32) -> (f32, f32) {
        let (px, py) = ((x - 0.5) * aspect * DIAL_VIEW + 0.42, (0.5 - y) * DIAL_VIEW);
        let a = py.atan2(px);
        (((std::f32::consts::FRAC_PI_2 - a) / std::f32::consts::TAU + 1.).fract(), ((py.atan2(-px) + 0.88) / 1.76).clamp(0., 1.))
    }
    /// What is under this point of the dial's picture (0..1).
    pub fn dial_at(&self, x: f32, y: f32, aspect: f32) -> Option<On> {
        let (px, py) = ((x - 0.5) * aspect * DIAL_VIEW + 0.42, (0.5 - y) * DIAL_VIEW);
        let r = px.hypot(py);
        let a = py.atan2(px);
        const R: f32 = 0.62;
        if r < R - 0.16 {
            Some(On::Cover)
        } else if r < R + 0.02 {
            Some(On::Time(((std::f32::consts::FRAC_PI_2 - a) / std::f32::consts::TAU + 1.).fract()))
        } else if r < R + 0.15 && px < 0. && (py.atan2(-px)).abs() < 1.0 {
            Some(On::Volume(((py.atan2(-px) + 0.88) / 1.76).clamp(0., 1.)))
        } else if (R + 0.10..R + 1.1).contains(&r) && px > 0. {
            let k = (FAN_TOP - a / FAN_STEP).round();
            (k >= 0. && k < FAN as f32).then_some(On::Next(k as usize + 1))
        } else {
            None
        }
    }
}

const INK: u32 = 0xffffff;

/// The list, and the song now on a card of its own.
fn sheet(l: &[Line], accent: u32) -> (Vec<u8>, Vec<u8>) {
    let (w, h) = (SHEET.0 as f32, SHEET.1 as f32);
    let mut c = Canvas::new(w, h, 1.);
    let unit = h / 2.;
    let row = |c: &mut Canvas, t: &Line, y: f32, rh: f32, big: f32, ink: u32| {
        let pic = rh * 0.76;
        let x = 24.;
        match &t.cover {
            Some(p) => c.image(p, x, y + (rh - pic) / 2., pic, pic, 14.),
            None => c.rect(x, y + (rh - pic) / 2., pic, pic, 14., canvas::rgb(INK, 0.12)),
        }
        let tx = x + pic + 24.;
        c.text(&t.title, tx, y + rh * 0.5 - big * 1.18, w - tx - 30., bold(big), canvas::rgb(ink, 1.), Align::Left, 0.);
        c.text(&t.artist, tx, y + rh * 0.5 + big * 0.10, w - tx - 30., sans(big * 0.80), canvas::rgb(INK, 0.74), Align::Left, 0.);
    };
    c.text("up next", 30., 4., 500., hand(72.), canvas::rgb(INK, 1.), Align::Left, 0.);
    let rh = ROW_H * unit;
    let top = (1. - FIRST) * unit - rh / 2.;
    for (i, t) in l.iter().enumerate().take(ROWS).skip(1) {
        row(&mut c, t, top + rh * i as f32, rh, 38., INK);
    }
    if l.len() < 2 {
        c.text("nothing after this", 30., top + rh * 1.25, 700., sans(36.), canvas::rgb(INK, 0.6), Align::Left, 0.);
    }
    let mut k = Canvas::new(w, h, 1.);
    if let Some(t) = l.first() {
        row(&mut k, t, 0., h * CARD, 45., canvas_light(accent)); // the card uses the top of its picture
    }
    (c.rgba(), k.rgba())
}
/// The song's colour, light enough to read on dark glass.
fn canvas_light(c: u32) -> u32 {
    let f = |s: u32| {
        let v = ((c >> s) & 0xff) as f32;
        ((v + (255. - v) * 0.45) as u32) << s
    };
    f(16) | f(8) | f(0)
}

fn strips(l: &[Line]) -> Vec<u8> {
    let (w, h) = (BACK as f32, BACK as f32);
    let mut c = Canvas::new(w, h, 1.);
    let rh = h / FAN as f32;
    for (i, t) in l.iter().enumerate().take(FAN) {
        let y = rh * i as f32;
        let s = rh * 0.90;
        if let Some(p) = &t.cover {
            c.image(p, 0., y + rh * 0.05, s, s, 16.);
        }
        c.text(&t.title, s + 28., y + rh * 0.5 - 50., w - s - 60., bold(48.), canvas::rgb(INK, 1.), Align::Left, 0.);
        c.text(&t.artist, s + 28., y + rh * 0.5 + 8., w - s - 60., sans(34.), canvas::rgb(INK, 0.7), Align::Left, 0.);
    }
    c.rgba()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_mouse_finds_things() {
        let i = Immerse::new();
        let a = 1.15;
        // a point in the middle of the dial is the cover, its top edge is the start of the song
        let mid = 0.5 - 0.42 / (a * DIAL_VIEW);
        assert_eq!(i.dial_at(mid, 0.5, a), Some(On::Cover));
        assert!(matches!(i.dial_at(mid + 0.001, 0.5 - 0.56 / DIAL_VIEW, a), Some(On::Time(t)) if t < 0.02));
        assert!(matches!(i.dial_at(mid - 0.705 / (a * DIAL_VIEW), 0.5, a), Some(On::Volume(v)) if (v - 0.5).abs() < 0.02));
        assert_eq!(i.dial_at(mid + 0.9 / (a * DIAL_VIEW), 0.5, a), Some(On::Next(2)));
        // rows go down the sheet
        let r: Vec<_> = (0..20).filter_map(|k| i.row_at(0.5, k as f32 / 20., 0.7)).collect();
        assert!(r.windows(2).all(|w| w[0] <= w[1]) && r.first() == Some(&0) && *r.last().unwrap() >= 7);
    }
}
