//! The covers beside the lyrics: the song now in the middle, its neighbours either side, in one of five arrangements.

use crate::gpu::Painter;
use crate::Spring;
use bytemuck::{Pod, Zeroable};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Style {
    #[default]
    Flow,
    Vinyl,
    Stack,
    Polaroid,
    Solo,
    /// CDs in their cases
    Case,
    // from lx0's lamp
    Fan,
    Orbit,
    Spiral,
    Billboard,
    Wall,
    Scatter,
}
pub const STYLES: [(Style, &str); 12] = [(Style::Flow, "flow"), (Style::Vinyl, "vinyl"), (Style::Stack, "stack"), (Style::Polaroid, "polaroid"), (Style::Solo, "solo"), (Style::Case, "cd case"), (Style::Fan, "fan"), (Style::Orbit, "orbit"), (Style::Spiral, "spiral"), (Style::Billboard, "billboard"), (Style::Wall, "wall"), (Style::Scatter, "scatter")];

const MAX: usize = 12;
/// covers either side of the current one
pub const SIDE: usize = 3;
pub const PIC: u32 = 1024;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct Cover {
    pos: [f32; 4],
    look: [f32; 4],
    kind: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U {
    res: [f32; 4],
    accent: [f32; 4],
    extra: [f32; 4],
    c: [Cover; MAX],
}

pub struct Flow {
    painter: Painter,
    pub style: Style,
    /// glides toward `at`
    pos: Spring,
    at: f32,
    count: usize,
    /// which queue index each picture layer holds
    layers: [Option<(usize, u64)>; 8],
    tilt: (Spring, Spring),
    tilt_to: (f32, f32),
    pub beat: f32,
    pub playing: bool,
    pub accent: u32,
    grow: Spring,
    spin: f32,
    time: f32,
}

impl Flow {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self {
            painter: Painter::new("cover flow", concat!(include_str!("full.wgsl"), include_str!("flow.wgsl")), std::mem::size_of::<U>() as u64, (PIC, PIC, 8))?,
            style: Style::Flow,
            pos: Spring::default(),
            at: 0.,
            count: 0,
            layers: [None; 8],
            tilt: Default::default(),
            tilt_to: (0., 0.),
            beat: 0.,
            playing: false,
            accent: 0xffb86b,
            grow: Spring::default(),
            spin: 0.,
            time: 0.,
        })
    }

    pub fn go(&mut self, index: usize, count: usize) {
        // a new queue starts in place instead of flying across it
        if count != self.count && (index as f32 - self.pos.x).abs() > 4. {
            self.pos = Spring { x: index as f32, v: 0. };
        }
        self.at = index as f32;
        self.count = count;
    }
    pub fn look(&mut self, at: Option<(f32, f32)>) {
        self.tilt_to = at.unwrap_or((0., 0.));
    }

    /// Queue positions whose picture is wanted but not loaded. `key` tells apart different art at the same place.
    pub fn wants(&self, key: impl Fn(usize) -> u64) -> Vec<usize> {
        let c = self.at as usize;
        (c.saturating_sub(SIDE)..(c + SIDE + 1).min(self.count)).filter(|&i| self.layers[i % 8] != Some((i, key(i)))).collect()
    }
    pub fn set_picture(&mut self, i: usize, key: u64, rgba: &[u8], w: u32, h: u32) {
        let img = crate::spine::resize_rgba(rgba, w, h, PIC, PIC);
        self.painter.set_layer((i % 8) as u32, &img);
        self.layers[i % 8] = Some((i, key));
    }

    /// True while anything still moves.
    pub fn step(&mut self, dt: f32) -> bool {
        let dt = dt.min(0.05);
        self.time += dt;
        self.pos.step(self.at, 8.5, dt);
        self.tilt.0.step(self.tilt_to.0, 5., dt);
        self.tilt.1.step(self.tilt_to.1, 5., dt);
        self.grow.step(self.playing as u8 as f32, 6., dt);
        if self.playing {
            self.spin += dt * 3.49;
        }
        let still = |s: &Spring, t: f32| (s.x - t).abs() < 1e-3 && s.v.abs() < 4e-3;
        !(still(&self.pos, self.at) && still(&self.tilt.0, self.tilt_to.0) && still(&self.tilt.1, self.tilt_to.1) && still(&self.grow, self.playing as u8 as f32)) || self.beat > 0.02 || (self.playing && self.style == Style::Vinyl)
    }

    /// How much of the world fits in the picture's height, and how far up everything sits. Where nothing is mirrored
    /// under the covers, they can be bigger.
    fn view(style: Style) -> (f32, f32) {
        match style {
            Style::Flow | Style::Case | Style::Vinyl | Style::Billboard => (1.72, 0.10),
            Style::Spiral => (1.62, 0.02),
            Style::Fan => (1.46, 0.05),
            _ => (1.42, 0.015),
        }
    }

    /// How many songs away the cover under this point is (0..1 across and down).
    pub fn hit(style: Style, x: f32, y: f32, aspect: f32) -> i32 {
        let all = Self::view(style).0;
        let (u, v) = ((x - 0.5) * aspect * all, (0.5 - y) * all);
        let (half, step) = match style {
            Style::Billboard if v < -0.36 => return (u / 0.25).round() as i32,
            Style::Billboard => return 0,
            Style::Orbit => (0.46, 0.40),
            Style::Spiral => (0.46, 0.26),
            Style::Wall => (0.46, 0.55),
            Style::Scatter => (0.44, 0.50),
            _ => (0.52, 0.34),
        };
        if u.abs() < half { 0 } else { u.signum() as i32 * (1 + ((u.abs() - half) / step) as i32) }
    }

    /// Which neighbour was clicked: queue index under `x` (0..1 across the picture).
    pub fn pick(&self, x: f32, aspect: f32) -> usize {
        let u = (x - 0.5) * aspect * Self::view(self.style).0;
        let d = if u.abs() < 0.52 { 0. } else { u.signum() * (1. + ((u.abs() - 0.52) / 0.34).floor()) };
        ((self.at + d).max(0.) as usize).min(self.count.saturating_sub(1))
    }

    pub fn render(&mut self, w: u32, h: u32) -> anyhow::Result<Vec<u8>> {
        let mut c = [Cover::default(); MAX];
        let mut n = 0;
        let (tx, ty) = (self.tilt.0.x, self.tilt.1.x);
        let mut order: Vec<(f32, usize)> = (0..8).filter_map(|l| self.layers[l].map(|(i, _)| (i as f32 - self.pos.x, l))).filter(|(d, _)| d.abs() < SIDE as f32 + 0.6).collect();
        order.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
        let (all, up) = Self::view(self.style);
        let grow = 0.92 + 0.08 * self.grow.x + 0.012 * self.beat;
        for &(d, l) in &order {
            let a = d.abs();
            let near = (1. - a).clamp(0., 1.);
            let e = near * near * (3. - 2. * near); // 1 for the current cover
            let s = d.signum();
            let fade = (SIDE as f32 + 0.5 - a).clamp(0., 1.);
            let far = (a - 1.).max(0.);
            let (x, y, z, yaw, bright, size, roll, corner, kind) = match self.style {
                Style::Flow => (s * ((1. - e) * 0.72 + far * 0.30), 0.0, -(1. - e) * 0.55 - far * 0.12, -s * (1. - e) * 1.02, 0.5 + 0.5 * e, 0.94 + 0.06 * e, 0., 0.055, 0.),
                Style::Vinyl => (s * ((1. - e) * 1.28 + far * 0.5) - 0.17 * e, 0.0, -(1. - e) * 0.9, -s * (1. - e) * 0.55, 0.42 + 0.58 * e, 0.92, 0., 0.02, 0.),
                Style::Stack => (s * ((1. - e) * 0.20 + far * 0.13), (1. - e) * 0.05 + far * 0.04, -(1. - e) * 0.35 - far * 0.3, 0., 0.55 + 0.45 * e, 0.95, -s * ((1. - e) * 0.10 + far * 0.05), 0.045, 0.),
                Style::Polaroid => (s * ((1. - e) * 0.82 + far * 0.5), (1. - e) * (0.05 - 0.09 * (l % 3) as f32), -(1. - e) * 0.4, 0., 0.7 + 0.3 * e, 0.80, (if l % 2 == 0 { 0.055 } else { -0.07 }) * (1. - 0.6 * e), 0.012, 2.),
                Style::Fan | Style::Orbit | Style::Spiral | Style::Billboard | Style::Wall | Style::Scatter => {
                    let i = (d + self.pos.x).round();
                    let r = |k: f32| ((i + 1.) * k).sin().mul_add(43_758.547, 0.).rem_euclid(1.) - 0.5;
                    // where a neighbour is, and how the song now differs
                    let (ox, oy, oz, oyaw, obright, osize, oroll) = match self.style {
                        Style::Fan => (d * 0.36, -a * a * 0.045, -a * 0.03, 0., 0.72, 0.86, d * 0.21),
                        Style::Orbit => ((d * 0.663).sin() * 1.15, 0., ((d * 0.663).cos() - 1.) * 1.05, d * 0.663, 0.62, 0.86, 0.),
                        Style::Spiral => ((d * 0.85).sin() * a * 0.42, (1. - (d * 0.85).cos()) * 0.30, -a * 0.06, 0., 0.72, 0.86 * (1. - a * 0.16).max(0.3), d * 0.314),
                        Style::Billboard => (d * 0.25, -0.62, 0.02, 0., 0.78, 0.20, 0.),
                        Style::Wall => (d * 0.80, 0., -d * 0.40, -0.59, 0.62, 0.86, 0.),
                        _ => (d * 0.56 + r(12.9898) * 0.14, r(78.233) * 0.26, -a * 0.03, 0., 0.80, 0.68, r(39.425) * 0.52),
                    };
                    let (cy, cz, cyaw, csize) = match self.style {
                        Style::Billboard => (0.06, 0., 0., 0.98),
                        Style::Wall => (0., 0.1, -0.35, 0.92),
                        _ => (0., 0.02, 0., 0.92),
                    };
                    let m = |o: f32, c: f32| o + (c - o) * e;
                    (ox * (1. - e * 0.999), m(oy, cy), m(oz, cz), m(oyaw, cyaw), m(obright, 1.), m(osize, csize), oroll * (1. - e), 0.045, 0.)
                }
                Style::Case => (s * ((1. - e) * 0.86 + far * 0.36), 0.0, -(1. - e) * 0.62 - far * 0.10, -s * (1. - e) * 1.05 + 0.16 * e, 0.5 + 0.5 * e, 0.90 + 0.05 * e, 0., 0.012, 3.),
                Style::Solo => (s * (1. - e) * 1.9, 0., 0., 0., 1., 1.12, 0., 0.05, 0.),
            };
            let live = if e > 0.5 { 1. } else { 0.5 };
            let base = Cover {
                pos: [x + tx * 0.03 * live, y + up - ty * 0.02 * live, z, size * if e > 0.5 { grow } else { 0.95 }],
                look: [yaw + tx * (0.05 + 0.25 * e), fade, bright, l as f32],
                kind: [kind, self.spin, roll, corner],
            };
            if self.style == Style::Vinyl && e > 0.02 && n < MAX - 1 {
                // the record slides out from behind its sleeve while it plays
                let out = 0.10 + 0.34 * self.grow.x.clamp(0., 1.);
                c[n] = Cover { pos: [base.pos[0] + out * e, base.pos[1], z - 0.02, base.pos[3] * 0.965], look: [base.look[0], fade * e, 1., l as f32], kind: [1., -self.spin, 0., 0.] };
                n += 1;
            }
            c[n] = base;
            n += 1;
        }
        let a = |s: u32| ((self.accent >> s) & 0xff) as f32 / 255.;
        let refl = match self.style {
            Style::Flow => 0.26,
            Style::Case => 0.20,
            Style::Vinyl => 0.12,
            _ => 0.,
        };
        let ring = matches!(self.style, Style::Flow | Style::Solo) as u8 as f32 * (0.35 + 0.65 * self.grow.x);
        let u = U {
            res: [w as f32, h as f32, all / h as f32, n as f32],
            accent: [a(16), a(8), a(0), self.beat],
            extra: [refl, ring, self.grow.x, self.time],
            c,
        };
        self.painter.draw(bytemuck::bytes_of(&u), w, h)
    }
}
