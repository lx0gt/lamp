//! The pocket player as a 3D object: where its parts are, how it moves, what the mouse is on, and its picture.

use crate::gpu::Painter;
use crate::Spring;
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Quat, Vec3};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Body {
    Tall,
    Wide,
    Stick,
    Tile,
}

/// Everything in device pixels (100 to a unit), measured from the top-left of the front.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub w: f32,
    pub h: f32,
    pub depth: f32,
    pub corner: f32,
    pub edge: f32,
    /// x, y, w, h, corner
    pub screen: (f32, f32, f32, f32, f32),
    /// centre x, y, radius, hub radius (radius 0: no wheel)
    pub wheel: (f32, f32, f32, f32),
}

impl Body {
    pub fn shape(self) -> Shape {
        match self {
            Body::Tall => Shape { w: 196., h: 424., depth: 30., corner: 24., edge: 12., screen: (15., 17., 166., 204., 9.), wheel: (98., 324., 76., 27.) },
            Body::Wide => Shape { w: 272., h: 330., depth: 32., corner: 26., edge: 10., screen: (14., 15., 244., 156., 9.), wheel: (136., 250., 66., 24.) },
            Body::Stick => Shape { w: 440., h: 132., depth: 30., corner: 28., edge: 13., screen: (18., 15., 288., 102., 9.), wheel: (374., 66., 52., 19.) },
            Body::Tile => Shape { w: 236., h: 236., depth: 40., corner: 40., edge: 16., screen: (18., 18., 200., 200., 20.), wheel: (0., 0., 0., 0.) },
        }
    }
}

/// Room around the player for tilting and its shadow.
pub const MARGIN: f32 = 34.;
/// Front and back pictures are drawn at this many pixels per device pixel.
pub const PRINT: f32 = 2.4;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U {
    res: [f32; 4],
    body: [f32; 4],
    face: [f32; 4],
    screen: [f32; 4],
    wheel: [f32; 4],
    r: [[f32; 4]; 3],
    metal: [f32; 4],
    accent: [f32; 4],
    press: [f32; 4],
    tone: [f32; 4],
    turn: [f32; 4],
}

/// One picture to be drawn: everything about how it stands right now.
pub struct Shot {
    u: U,
    pub size: (u32, u32),
}
/// How the screen goes from what it showed to what it shows now: the new one comes in from this side (in screens, as
/// the case stands), over this many seconds. `over`: they melt together on the way, instead of pushing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub from: (f32, f32),
    pub over: bool,
    pub secs: f32,
}
/// Draws the player. It can live on another thread than the player itself.
pub struct Brush {
    painter: Painter,
    change: Option<(Change, std::time::Instant)>,
}
impl Brush {
    fn new(body: Body) -> anyhow::Result<Self> {
        let s = body.shape();
        let px = |v: f32| (v * PRINT).round() as u32;
        let painter = Painter::new("pocket player", concat!(include_str!("full.wgsl"), include_str!("pocket.wgsl")), std::mem::size_of::<U>() as u64, (px(s.w), px(s.h), 3))?;
        Ok(Self { painter, change: None })
    }
    pub fn set_front(&mut self, rgba: &[u8], change: Option<Change>) {
        if let Some(c) = change {
            self.painter.copy_layer(0, 2);
            self.change = Some((c, std::time::Instant::now()));
        }
        self.painter.set_layer(0, rgba);
    }
    pub fn set_back(&self, rgba: &[u8]) {
        self.painter.set_layer(1, rgba);
    }
    /// Straight-alpha BGRA.
    pub fn draw(&mut self, shot: &Shot) -> anyhow::Result<(Vec<u8>, u32, u32)> {
        let mut u = shot.u;
        if let Some((c, at)) = self.change {
            let k = (at.elapsed().as_secs_f32() / c.secs).min(1.);
            if k >= 1. {
                self.change = None;
            } else {
                // off at once, and gently into place
                let e = 1. - (1. - k).powi(4);
                u.turn = [c.from.0, c.from.1, e, 1. + c.over as u8 as f32];
            }
        }
        Ok((self.painter.draw(bytemuck::bytes_of(&u), shot.size.0, shot.size.1)?, shot.size.0, shot.size.1))
    }
}

/// What the mouse is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub front: bool,
    /// device pixels from the top-left of that face
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Paint {
    /// sRGB 0xRRGGBB
    pub metal: u32,
    pub rough: f32,
    pub wheel: u32,
    pub accent: u32,
}

pub struct Pocket {
    pub body: Body,
    brush: Option<Brush>,
    /// turned by hand (radians), and what it settles to
    pub yaw: Spring,
    rest: f32,
    pub pitch: Spring,
    /// turned away while it's tucked in; it swings round to face you on the way out
    swing: (Spring, f32),
    /// lying on its side (radians), and where that's going
    roll: (Spring, f32),
    /// a pull on the cable tips it
    tip: (Spring, f32),
    /// lean toward the mouse
    lean: (Spring, Spring),
    lean_to: (f32, f32),
    held: bool,
    press: (f32, f32, Spring, bool),
    hub: Spring,
    glow: Spring,
    glow_to: f32,
    wake: Spring,
    pub energy: f32,
    pub paint: Paint,
}

fn lin(c: u32) -> [f32; 3] {
    let f = |s: u32| (((c >> s) & 0xff) as f32 / 255.).powf(2.2);
    [f(16), f(8), f(0)]
}

/// A springy settle with a touch of overshoot, for things you flick.
fn bounce(s: &mut Spring, to: f32, omega: f32, zeta: f32, dt: f32) {
    let n = (dt / 0.004).ceil().max(1.) as i32;
    let h = dt / n as f32;
    for _ in 0..n {
        s.v += (-(s.x - to) * omega * omega - 2. * zeta * omega * s.v) * h;
        s.x += s.v * h;
    }
}

impl Pocket {
    pub fn new(body: Body) -> anyhow::Result<Self> {
        Ok(Self {
            body,
            brush: Some(Brush::new(body)?),
            yaw: Spring { x: -0.9, v: 0. },
            rest: 0.,
            pitch: Spring::default(),
            swing: Default::default(),
            roll: Default::default(),
            tip: Default::default(),
            lean: Default::default(),
            lean_to: (0., 0.),
            held: false,
            press: (0., 0., Spring::default(), false),
            hub: Spring::default(),
            glow: Spring::default(),
            glow_to: 0.,
            wake: Spring::default(),
            energy: 0.,
            paint: Paint { metal: 0x55575c, rough: 0.3, wheel: 0x1a1a1e, accent: 0xffb86b },
        })
    }

    /// The size of its picture: upright, on its side, or square while it's on the way between.
    pub fn window(&self) -> (f32, f32) {
        let s = self.body.shape();
        let (w, h) = (s.w + MARGIN * 2., s.h + MARGIN * 2.);
        match self.roll.0 {
            Spring { x, v } if v == 0. && x == 0. => (w, h),
            Spring { x, v } if v == 0. && x == Self::SIDE => (h, w),
            _ => (w.max(h), w.max(h)),
        }
    }

    const SIDE: f32 = std::f32::consts::FRAC_PI_2;
    /// Lie on its side, top to the left; or stand up again. `now`: without the turn.
    pub fn lie_down(&mut self, on: bool, now: bool) {
        self.roll.1 = if on { Self::SIDE } else { 0. };
        if now {
            self.roll.0 = Spring { x: self.roll.1, v: 0. };
        }
    }
    pub fn rolling(&self) -> bool {
        self.roll.0.x != self.roll.1
    }
    /// Past halfway onto its side (when what it shows should turn too).
    pub fn lying(&self) -> bool {
        self.roll.0.x > Self::SIDE / 2.
    }
    /// How far it's turned away (radians): it moves there by itself. `now`: at once.
    pub fn swing_to(&mut self, a: f32, now: bool) {
        self.swing.1 = a;
        if now {
            self.swing.0 = Spring { x: a, v: 0. };
        }
    }
    /// Tip it a little, as when its cable is pulled.
    pub fn tip_to(&mut self, a: f32) {
        self.tip.1 = a;
    }
    /// Half of its width as it stands, turned and lying as it is (not counting a spin by hand).
    pub fn half_width(&self) -> f32 {
        let s = self.body.shape();
        let r = Mat3::from_quat(Quat::from_rotation_y(self.swing.0.x) * Quat::from_rotation_z(self.roll.0.x)).row(0).abs();
        r.x * s.w / 2. + r.y * s.h / 2. + r.z * s.depth / 2.
    }
    /// The jack, at the bottom of the case: where it is from the middle of the picture, and which way the cable leaves.
    pub fn jack(&self) -> ((f32, f32), (f32, f32)) {
        let s = self.body.shape();
        let r = self.rot();
        let (p, d) = (r * Vec3::new(0., -s.h / 2., 0.), r * Vec3::new(0., -1., 0.));
        ((p.x, -p.y), (d.x, -d.y))
    }

    /// To draw it on another thread, with [`shot`](Self::shot)s.
    pub fn take_brush(&mut self) -> Option<Brush> {
        self.brush.take()
    }
    pub fn set_front(&mut self, rgba: &[u8]) {
        if let Some(b) = &mut self.brush {
            b.set_front(rgba, None);
        }
    }
    pub fn set_back(&self, rgba: &[u8]) {
        if let Some(b) = &self.brush {
            b.set_back(rgba);
        }
    }

    /// Lean toward the mouse: -1..1 each way, or None when it's gone.
    pub fn look(&mut self, at: Option<(f32, f32)>) {
        self.lean_to = at.map(|(x, y)| (x.clamp(-1., 1.) * 0.20, y.clamp(-1., 1.) * 0.15)).unwrap_or((0., 0.));
    }
    /// Turning it by hand: call with how far the mouse moved, then [`let_go`](Self::let_go).
    pub fn turn(&mut self, dx: f32, dt: f32) {
        self.held = true;
        let d = dx / 95.;
        self.yaw.x += d;
        self.yaw.v = self.yaw.v * 0.6 + (d / dt.max(0.004)).clamp(-22., 22.) * 0.4;
    }
    /// It spins on, then settles facing front or back, whichever is nearer.
    pub fn let_go(&mut self) {
        self.held = false;
        let pi = std::f32::consts::PI;
        self.rest = ((self.yaw.x + self.yaw.v * 0.22) / pi).round() * pi;
    }
    pub fn flip(&mut self) {
        self.rest += std::f32::consts::PI;
        self.yaw.v += 3.;
    }
    /// Thumb down on the wheel at a direction from its centre (or up, with None).
    pub fn press_wheel(&mut self, at: Option<(f32, f32)>) {
        self.press.3 = at.is_some();
        if let Some((x, y)) = at {
            let l = (x * x + y * y).sqrt().max(1.);
            (self.press.0, self.press.1) = (x / l, -y / l);
        }
    }
    pub fn press_hub(&mut self) {
        self.hub.x = 1.;
    }
    pub fn set_glow(&mut self, on: bool) {
        self.glow_to = on as u8 as f32;
    }
    pub fn facing_front(&self) -> bool {
        self.yaw.x.cos() > 0.
    }

    /// Move everything along. True while anything is still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        let dt = dt.min(0.05);
        if !self.held {
            bounce(&mut self.yaw, self.rest, 9.5, 0.62, dt);
        }
        self.pitch.step(0., 9., dt);
        bounce(&mut self.swing.0, self.swing.1, 10.5, 0.86, dt);
        bounce(&mut self.roll.0, self.roll.1, 10., 0.94, dt);
        bounce(&mut self.tip.0, self.tip.1, 14., 0.35, dt);
        self.lean.0.step(self.lean_to.0, 9., dt);
        self.lean.1.step(self.lean_to.1, 9., dt);
        let p = self.press.3 as u8 as f32;
        self.press.2.step(p, if self.press.3 { 40. } else { 24. }, dt);
        self.hub.step(0., 20., dt);
        self.glow.step(self.glow_to, 6., dt);
        self.wake.step(1., 5., dt);
        let still = |s: &Spring, t: f32| (s.x - t).abs() < 2e-3 && s.v.abs() < 8e-3;
        let done = still(&self.swing.0, self.swing.1) && still(&self.roll.0, self.roll.1) && still(&self.tip.0, self.tip.1) && !self.held && still(&self.yaw, self.rest) && still(&self.lean.0, self.lean_to.0) && still(&self.lean.1, self.lean_to.1) && still(&self.press.2, p) && still(&self.hub, 0.) && still(&self.glow, self.glow_to) && still(&self.wake, 1.);
        // exactly there, so the picture goes back to its own shape once and stays that way
        if still(&self.roll.0, self.roll.1) {
            self.roll.0 = Spring { x: self.roll.1, v: 0. };
        }
        if done && self.rest.abs() > 6. {
            // forget whole turns
            let k = (self.rest / std::f32::consts::TAU).round() * std::f32::consts::TAU;
            self.rest -= k;
            self.yaw.x -= k;
        }
        !done
    }

    fn rot(&self) -> Mat3 {
        // it spins about an upright axis whether it stands or lies
        Mat3::from_quat(
            Quat::from_rotation_z(self.tip.0.x) * Quat::from_rotation_x(self.pitch.x + self.lean.1.x) * Quat::from_rotation_y(self.yaw.x + self.lean.0.x + self.swing.0.x) * Quat::from_rotation_z(self.roll.0.x),
        )
    }

    /// Which point of the player is under window position (`x`, `y`).
    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        const EYE: f32 = 13.;
        let s = self.body.shape();
        let (w, h) = self.window();
        let q = Vec3::new((x - w / 2.) / 100., (h / 2. - y) / 100., 0.);
        let rt = self.rot().transpose();
        let o = rt * Vec3::new(0., 0., EYE);
        let d = rt * (q - Vec3::new(0., 0., EYE)).normalize();
        let front = o.z > 0.;
        let z = s.depth / 200. * if front { 1. } else { -1. };
        let t = (z - o.z) / d.z;
        let p = o + d * t;
        let (px, py) = (p.x * 100. * if front { 1. } else { -1. } + s.w / 2., s.h / 2. - p.y * 100.);
        (px >= -2. && py >= -2. && px <= s.w + 2. && py <= s.h + 2.).then_some(Hit { front, x: px, y: py })
    }

    /// Straight-alpha BGRA at `scale` pixels per window pixel.
    pub fn render(&mut self, scale: f32) -> anyhow::Result<(Vec<u8>, u32, u32)> {
        let shot = self.shot(scale);
        self.brush.as_mut().ok_or_else(|| anyhow::anyhow!("someone else has the brush"))?.draw(&shot)
    }
    /// How it stands right now, to be drawn at `scale` pixels per window pixel.
    pub fn shot(&self, scale: f32) -> Shot {
        let (w, h) = self.window();
        let (pw, ph) = ((w * scale).round() as u32, (h * scale).round() as u32);
        let s = self.body.shape();
        let r = self.rot();
        let row = |i| {
            let v = r.row(i);
            [v.x, v.y, v.z, 0.]
        };
        let to = |x: f32, y: f32| ((x - s.w / 2.) / 100., (s.h / 2. - y) / 100.);
        let sc = to(s.screen.0 + s.screen.2 / 2., s.screen.1 + s.screen.3 / 2.);
        let wh = to(s.wheel.0, s.wheel.1);
        let m = lin(self.paint.metal);
        let a = lin(self.paint.accent);
        let t = lin(self.paint.wheel);
        let u = U {
            res: [pw as f32, ph as f32, 100. * scale, 0.],
            body: [s.w / 200., s.h / 200., s.depth / 200., s.corner / 100.],
            face: [s.edge / 100., s.screen.4 / 100., self.wake.x.clamp(0., 1.), self.energy],
            screen: [sc.0, sc.1, s.screen.2 / 200., s.screen.3 / 200.],
            wheel: [wh.0, wh.1, s.wheel.2 / 100., s.wheel.3 / 100.],
            r: [row(0), row(1), row(2)],
            metal: [m[0], m[1], m[2], self.paint.rough],
            accent: [a[0], a[1], a[2], self.glow.x.clamp(0., 1.)],
            press: [self.press.0, self.press.1, self.press.2.x, self.hub.x],
            tone: [t[0], t[1], t[2], 0.],
            turn: [0.; 4],
        };
        Shot { u, size: (pw, ph) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hits_land_where_drawn() {
        let Ok(mut p) = Pocket::new(Body::Tall) else { return };
        p.yaw = Spring::default();
        let s = Body::Tall.shape();
        // facing front, the middle of the window is the middle of the case
        let h = p.hit(s.w / 2. + MARGIN, s.h / 2. + MARGIN).unwrap();
        assert!(h.front && (h.x - s.w / 2.).abs() < 1. && (h.y - s.h / 2.).abs() < 1.);
        assert!(p.hit(2., 2.).is_none());
        // flipped, the same spot is the back
        p.yaw.x = std::f32::consts::PI;
        assert!(!p.hit(s.w / 2. + MARGIN, s.h / 2. + MARGIN).unwrap().front);
        // on its side, the top of the case is at the left and the jack at the right
        p.yaw = Spring::default();
        p.lie_down(true, true);
        assert!(p.lying() && p.window().0 > p.window().1);
        let h = p.hit(MARGIN + 30., s.w / 2. + MARGIN).unwrap();
        assert!(h.front && (h.y - 30.).abs() < 4. && (h.x - s.w / 2.).abs() < 4., "{h:?}");
        let (j, d) = p.jack();
        assert!((j.0 - s.h / 2.).abs() < 1. && d.0 > 0.99);
        assert!((p.half_width() - s.h / 2.).abs() < 1.);
        p.lie_down(false, true);
        let (j, d) = p.jack();
        assert!((j.1 - s.h / 2.).abs() < 1. && d.1 > 0.99);
        // a flick settles on a whole half-turn
        p.yaw.x = 2.0;
        p.let_go();
        for _ in 0..400 {
            p.step(1. / 60.);
        }
        assert!(((p.yaw.x / std::f32::consts::PI) - (p.yaw.x / std::f32::consts::PI).round()).abs() < 0.01);
    }
}
