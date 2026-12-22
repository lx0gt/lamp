//! The room the song lights: the cover, melted into slow liquid colour behind everything, and a thin rim of light
//! where the window ends. The colour stays behind the panels and at one even depth, whatever the cover, so words are
//! always readable; the rim stays on the rim. Both are worked out small and stretched.

pub const W: usize = 256;
pub const H: usize = 144;
const T: usize = 20;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Aurora,
    Comet,
    Spectrum,
    Pulse,
}
pub const MODES: [(Mode, &str); 4] = [(Mode::Aurora, "aurora"), (Mode::Comet, "comet"), (Mode::Spectrum, "spectrum"), (Mode::Pulse, "pulse")];

/// A cover boiled down to 20×20 colours.
pub type Tiny = std::sync::Arc<Vec<[f32; 3]>>;
pub const TINY: u32 = T as u32;

#[derive(Clone)]
pub struct Input {
    pub art: Option<Tiny>,
    pub palette: [u32; 3],
    pub playing: bool,
    /// loudness 0..1 and 24 bands; None when the service can't be measured
    pub level: Option<(f32, [f32; 24])>,
    pub beats: u32,
    pub mode: Mode,
    pub edge: bool,
    pub wall: bool,
    pub glow: f32,
    pub aspect: f32,
}

pub struct Room {
    now: Option<Tiny>,
    old: Option<Tiny>,
    fade: f32,
    pal: [[f32; 3]; 3],
    phase: f32,
    drift: f32,
    energy: f32,
    pulse: f32,
    pulse_to: f32,
    beats: u32,
    spec: [f32; 24],
    time: f32,
}

pub struct Out {
    /// BGRA, W×H
    pub wall: Vec<u8>,
    pub edge: Vec<u8>,
    /// how strongly the beat is felt right now
    pub pulse: f32,
    pub energy: f32,
    /// nothing is changing any more: lamp can stop asking for a while
    pub settled: bool,
}

fn rgb(c: u32) -> [f32; 3] {
    [(c >> 16 & 0xff) as f32, (c >> 8 & 0xff) as f32, (c & 0xff) as f32]
}

impl Default for Room {
    fn default() -> Self {
        Self { now: None, old: None, fade: 1., pal: [rgb(0xffb86b), rgb(0xff7a5c), rgb(0x9b6bff)], phase: 0., drift: 0., energy: 0., pulse: 0., pulse_to: 0., beats: 0, spec: [0.; 24], time: 0. }
    }
}

/// Smooth sampling of a tiny picture (bicubic-ish: bilinear on eased weights hides the grid).
fn sample(t: &[[f32; 3]], u: f32, v: f32) -> [f32; 3] {
    let fold = |a: f32| 1. - (a.rem_euclid(2.) - 1.).abs(); // mirrored, so there's never a border
    let (x, y) = ((fold(u) * T as f32 - 0.5).clamp(0., T as f32 - 1.001), (fold(v) * T as f32 - 0.5).clamp(0., T as f32 - 1.001));
    let (i, j) = (x as usize, y as usize);
    let e = |f: f32| f * f * (3. - 2. * f);
    let (fx, fy) = (e(x - i as f32), e(y - j as f32));
    let p = |a: usize, b: usize| t[(j + b) * T + i + a];
    let (a, b, c, d) = (p(0, 0), p(1, 0), p(0, 1), p(1, 1));
    std::array::from_fn(|k| (a[k] * (1. - fx) + b[k] * fx) * (1. - fy) + (c[k] * (1. - fx) + d[k] * fx) * fy)
}

impl Room {
    pub fn step(&mut self, inp: &Input, dt: f32) -> Out {
        let dt = dt.min(0.12);
        self.time += dt;
        let same = match (&self.now, &inp.art) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.old = self.now.take();
            self.now = inp.art.clone();
            self.fade = 0.;
        }
        self.fade = (self.fade + dt / 1.3).min(1.);
        let mut colour_left = 0f32;
        for (p, to) in self.pal.iter_mut().zip(inp.palette.map(rgb)) {
            for k in 0..3 {
                p[k] += (to[k] - p[k]) * (dt * 2.4).min(1.);
                colour_left = colour_left.max((to[k] - p[k]).abs());
            }
        }
        // a song lamp can't measure (Spotify, Apple Music) still breathes slowly
        let target = match (inp.playing, &inp.level) {
            (false, _) => 0.,
            (true, Some((e, _))) => *e,
            (true, None) => 0.34 + 0.10 * (self.time * 1.1).sin(),
        };
        let k = if target > self.energy { 0.30 } else if inp.playing { 0.08 } else { 0.045 };
        self.energy += (target - self.energy) * (1. - (1f32 - k).powf(dt * 60.));
        if inp.beats != self.beats {
            self.beats = inp.beats;
            if inp.playing {
                self.pulse_to = 1.;
            }
        }
        self.pulse_to *= 0.02f32.powf(dt);
        self.pulse += (self.pulse_to - self.pulse) * (dt * 26.).min(1.);
        self.phase += dt * (0.012 + self.energy * 0.035);
        self.drift += dt * if inp.playing { 1. } else { 0.25 };
        if let Some((_, s)) = &inp.level {
            for (a, b) in self.spec.iter_mut().zip(s) {
                *a += (if inp.playing { *b } else { 0. } - *a) * (dt * 16.).min(1.);
            }
        } else {
            let t = self.time;
            let on = inp.playing as u8 as f32;
            for (i, a) in self.spec.iter_mut().enumerate() {
                let w = on * (0.28 + 0.2 * (t * 1.7 + i as f32 * 0.9).sin() * (t * 0.6 + i as f32 * 0.31).cos());
                *a += (w - *a) * (dt * 4.).min(1.);
            }
        }
        let settled = !inp.playing && self.fade >= 1. && self.energy < 0.004 && self.pulse < 0.01 && colour_left < 0.8;
        Out { wall: self.wall(inp), edge: self.edge(inp), pulse: self.pulse, energy: self.energy, settled }
    }

    fn wall(&self, inp: &Input) -> Vec<u8> {
        let mut out = vec![255u8; W * H * 4];
        let ink = rgb(0x0b0910);
        let t = self.drift * 0.11;
        let fade = self.fade * self.fade * (3. - 2. * self.fade);
        let warm = self.pal[0];
        // two copies of the cover turn slowly past each other
        let turn = |a: f32| a.sin_cos();
        let ((s1, c1), (s2, c2)) = (turn(t * 0.55), turn(2.2 - t * 0.38));
        let swell = 1. + 0.10 * self.energy + 0.07 * self.pulse;
        for y in 0..H {
            for x in 0..W {
                let i = y * W + x;
                let (u, v) = (((x as f32 + 0.5) / W as f32 - 0.5) * inp.aspect, (y as f32 + 0.5) / H as f32 - 0.5);
                let mut c = if inp.wall {
                    // folds in the liquid: each bend is bent again by the next
                    let (mut a, mut b) = (u, v);
                    a += 0.21 * (b * 3.1 + t * 1.3).sin();
                    b += 0.19 * (a * 2.7 - t * 1.1).sin();
                    a += 0.09 * (b * 5.3 - t * 0.9 + 1.7).sin();
                    b += 0.08 * (a * 4.9 + t * 0.7 + 0.6).sin();
                    let (p, q) = ((a * c1 - b * s1) * 0.62 + 0.5, (a * s1 + b * c1) * 0.62 + 0.5);
                    let (g, h) = ((a * c2 - b * s2) * 0.44 + 0.5, (a * s2 + b * c2) * 0.44 + 0.5);
                    let m = 0.5 + 0.5 * (a * 1.9 - b * 2.3 + t * 0.8).sin();
                    // with no cover, the lamp alone lights a corner of the room
                    let k = (1. - ((u / inp.aspect + 0.24) * 1.35).hypot(v + 0.62)).max(0.).powi(2) * 0.9;
                    let of = |t: &Option<Tiny>| match t {
                        Some(t) => {
                            let (n, o) = (sample(t, p, q), sample(t, g, h));
                            deep(std::array::from_fn(|k| n[k] + (o[k] - n[k]) * m), warm)
                        }
                        None => [warm[0] * k * 0.42, warm[1] * k * 0.33, warm[2] * k * 0.32],
                    };
                    let n = of(&self.now);
                    if fade < 1. {
                        let o = of(&self.old);
                        std::array::from_fn(|k| o[k] + (n[k] - o[k]) * fade)
                    } else {
                        n
                    }
                } else {
                    [0.; 3]
                };
                // a little quieter toward the bottom and the corners
                let shade = swell * (1. - 0.34 * (v + 0.5).powi(2)) * (1. - 0.30 * ((u / inp.aspect).hypot(v) * 1.5 - 0.35).clamp(0., 1.));
                // less than one step of brightness of noise: hides the banding, can't be seen itself
                let h = (x as u32).wrapping_mul(0x9E37_79B9) ^ (y as u32).wrapping_mul(0x85EB_CA6B);
                let h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
                let grain = ((h >> 24) as f32 / 255. - 0.5) * 0.9;
                for (k, c) in c.iter_mut().enumerate() {
                    out[i * 4 + 2 - k] = (ink[k] + *c * shade + grain + 0.5).clamp(0., 255.) as u8;
                }
            }
        }
        out
    }

    fn edge(&self, inp: &Input) -> Vec<u8> {
        let mut out = vec![0u8; W * H * 4];
        if !inp.edge || inp.glow <= 0. {
            return out;
        }
        let lift = 0.30 + self.energy * 0.55 + self.pulse * 0.45;
        let round = 2. * (inp.aspect + 1.);
        let tau = std::f32::consts::TAU;
        // how bright the rim is at `s` (0..1 around the window), and its colour there
        let bright = |s: f32| -> f32 {
            match inp.mode {
                Mode::Aurora => {
                    let a = 0.5 + 0.5 * ((s * 2. + self.phase * 1.6) * tau).sin();
                    let b = 0.5 + 0.5 * ((s * 3. - self.phase * 2.3) * tau + 1.1).sin();
                    (0.16 + 1.15 * a * b) * lift
                }
                Mode::Comet => {
                    let mut k = 0.05;
                    for h in 0..2 {
                        let behind = (self.phase * 2.4 + h as f32 * 0.5 - s).rem_euclid(1.);
                        k += (-behind * 9.).exp() * (0.55 + lift * 0.8) * (1. - (-(1. - behind) * 38.).exp());
                    }
                    k
                }
                Mode::Spectrum => {
                    // bass at the middle of the bottom and top, treble toward the corners
                    let f = ((s * 2.).rem_euclid(1.) * 2. - 1.).abs() * 23.;
                    let (i, t) = (f as usize, f.fract());
                    let e = self.spec[i.min(23)] * (1. - t) + self.spec[(i + 1).min(23)] * t;
                    0.06 + e * 1.35
                }
                Mode::Pulse => 0.14 + self.energy * 0.3 + self.pulse * 1.1,
            }
        };
        let colour = |s: f32| -> [f32; 3] {
            let f = (s + self.phase * 0.7).rem_euclid(1.) * 3.;
            let (i, t) = (f as usize % 3, f.fract());
            let t = t * t * (3. - 2. * t);
            std::array::from_fn(|k| self.pal[i][k] + (self.pal[(i + 1) % 3][k] - self.pal[i][k]) * t)
        };
        // the light at every place around the window, once; then every point near the rim takes from its nearest sides
        const N: usize = 512;
        let ring: Vec<(f32, [f32; 3])> = (0..N).map(|i| { let s = i as f32 / N as f32; (bright(s) * inp.glow, colour(s)) }).collect();
        let at = |d: f32| ring[((d / round).rem_euclid(1.) * N as f32) as usize % N];
        let reach = 0.075;
        for y in 0..H {
            for x in 0..W {
                let (u, v) = ((x as f32 + 0.5) / W as f32 * inp.aspect, (y as f32 + 0.5) / H as f32);
                if u.min(inp.aspect - u).min(v).min(1. - v) > reach {
                    continue;
                }
                let a = inp.aspect;
                let mut sum = [0f32; 3];
                // top, right, bottom, left: how far from it, and where along the way round
                for (d, s) in [(v, u), (a - u, a + v), (1. - v, a + 1. + (a - u)), (u, 2. * a + 1. + (1. - v))] {
                    if d < reach {
                        let (b, c) = at(s);
                        // bright at the very edge, a soft breath of it further in, nothing beyond
                        let k = ((-d * 130.).exp() * 0.95 + (-d * 42.).exp() * 0.30) * (1. - d / reach) * b;
                        for i in 0..3 {
                            sum[i] += c[i] * k;
                        }
                    }
                }
                let m = sum[0].max(sum[1]).max(sum[2]);
                if m > 0.4 {
                    let i = (y * W + x) * 4;
                    for k in 0..3 {
                        out[i + 2 - k] = (sum[k] / m * 255.) as u8;
                    }
                    out[i + 3] = ((1. - (-m / 190.).exp()) * 255.) as u8;
                }
            }
        }
        out
    }
}

/// A cover's colour, taken down to the depth of the room: every cover ends up about equally dark, with its own colour
/// kept strong. Grey ones borrow a little of the lamp.
fn deep(c: [f32; 3], lamp: [f32; 3]) -> [f32; 3] {
    let l = (c[0] * 0.30 + c[1] * 0.59 + c[2] * 0.11).max(1.);
    let sat = ((c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])) / 90.).min(1.);
    // dark stays darker than light, but between 16 and 74
    let to = 16. + 58. * (l / 255.).powf(0.75);
    let ll = lamp[0] * 0.30 + lamp[1] * 0.59 + lamp[2] * 0.11 + 1.;
    let g = (1. - sat) * 0.30;
    std::array::from_fn(|k| {
        let own = l + (c[k] - l) * 1.45;
        ((own / l * (1. - g) + lamp[k] / ll * g) * to).clamp(0., 150.)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input(playing: bool) -> Input {
        Input { art: None, palette: [0xff5fb8, 0x5ee7ff, 0x9b6bff], playing, level: None, beats: 0, mode: Mode::Aurora, edge: true, wall: true, glow: 1., aspect: 1.7 }
    }
    #[test]
    fn rests_when_nothing_plays() {
        let mut r = Room::default();
        assert!(!r.step(&input(true), 0.03).settled);
        let mut last = false;
        for _ in 0..400 {
            last = r.step(&input(false), 0.05).settled;
        }
        assert!(last, "the room should go quiet after the music stops");
    }
    #[test]
    fn cheap_enough() {
        let mut r = Room::default();
        let t = std::time::Instant::now();
        for _ in 0..50 {
            r.step(&input(true), 0.03);
        }
        println!("a frame of light takes {:?}", t.elapsed() / 50);
        assert!(t.elapsed().as_millis() < 50 * 30, "a frame of light took {:?}", t.elapsed() / 50);
    }
    /// `LAMP_COVERS="a.jpg b.jpg" LAMP_OUT=dir cargo test ambient -- --nocapture` draws them to look at.
    #[test]
    fn ambient_pictures() {
        let (Ok(covers), Ok(out)) = (std::env::var("LAMP_COVERS"), std::env::var("LAMP_OUT")) else { return };
        for (n, c) in covers.split(' ').enumerate() {
            let a = crate::art::make(&std::fs::read(c).unwrap(), 300).unwrap();
            for (m, name) in MODES {
                let mut i = input(true);
                (i.art, i.palette, i.mode) = (Some(a.tiny.clone()), a.palette, m);
                let mut r = Room::default();
                let mut o = r.step(&i, 0.03);
                for k in 0..400 {
                    i.beats = k / 16;
                    o = r.step(&i, 0.03);
                }
                let mut img = image::RgbaImage::new(W as u32, H as u32);
                for (k, p) in img.pixels_mut().enumerate() {
                    let (w, e) = (&o.wall[k * 4..], &o.edge[k * 4..]);
                    let al = e[3] as f32 / 255.;
                    *p = image::Rgba(std::array::from_fn(|c| if c == 3 { 255 } else { (w[2 - c] as f32 * (1. - al) + e[2 - c] as f32 * al) as u8 }));
                }
                img.save(format!("{out}/room{n}_{name}.png")).unwrap();
            }
        }
    }
}
