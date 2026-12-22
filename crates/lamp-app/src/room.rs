//! The room the song lights: the cover, melted into a slow drifting wallpaper, and the lamp's light running around
//! the edge of the window. Both are soft by nature, so they're worked out tiny (a few thousand points, well under a
//! millisecond) and stretched, instead of blurring the whole window sixty times a second.

pub const W: usize = 192;
pub const H: usize = 108;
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
    let (x, y) = ((u * T as f32 - 0.5).clamp(0., T as f32 - 1.001), (v * T as f32 - 0.5).clamp(0., T as f32 - 1.001));
    let (i, j) = (x as usize, y as usize);
    let e = |f: f32| f * f * (3. - 2. * f);
    let (fx, fy) = (e(x - i as f32), e(y - j as f32));
    let p = |a: usize, b: usize| t[(j + b) * T + i + a];
    let (a, b, c, d) = (p(0, 0), p(1, 0), p(0, 1), p(1, 1));
    std::array::from_fn(|k| (a[k] * (1. - fx) + b[k] * fx) * (1. - fy) + (c[k] * (1. - fx) + d[k] * fx) * fy)
}

/// A point `t` (0..1) of the way around the window's edge.
fn around(t: f32, aspect: f32) -> (f32, f32) {
    let (w, h) = (W as f32, H as f32);
    let t = t.rem_euclid(1.) * (2. * aspect + 2.);
    if t < aspect {
        (t / aspect * w, 0.)
    } else if t < aspect + 1. {
        (w, (t - aspect) * h)
    } else if t < 2. * aspect + 1. {
        ((1. - (t - aspect - 1.) / aspect) * w, h)
    } else {
        (0., (1. - (t - 2. * aspect - 1.)) * h)
    }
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
        // slow drift, turn and swell
        let s = (self.drift / 38. * std::f32::consts::PI).sin();
        let (zoom, ang) = (1.16 + 0.07 * s, 0.045 * s);
        let (sn, cs) = ang.sin_cos();
        let (dx, dy) = (0.03 * s, 0.025 * (self.drift / 27.).sin());
        let fade = self.fade * self.fade * (3. - 2. * self.fade);
        let lift = if inp.wall { 0.50 + 0.05 * self.energy } else { 0.10 };
        let warm = self.pal[0];
        for y in 0..H {
            for x in 0..W {
                let (u, v) = ((x as f32 + 0.5) / W as f32 - 0.5, (y as f32 + 0.5) / H as f32 - 0.5);
                let (a, b) = ((u * cs - v * sn) / zoom + 0.5 + dx, (u * sn + v * cs) / zoom + 0.5 + dy);
                // with no cover, the lamp alone lights a corner of the room
                let bare = {
                    let d = ((u + 0.18) * 1.5).hypot(v + 0.62);
                    let k = (1. - d * 1.15).max(0.).powi(2) * 0.85;
                    [warm[0] * k, warm[1] * k * 0.82, warm[2] * k * 0.8]
                };
                let of = |t: &Option<Tiny>| t.as_ref().map(|t| sample(t, a, b)).unwrap_or(bare);
                let (n, o) = (of(&self.now), of(&self.old));
                let mut c: [f32; 3] = std::array::from_fn(|k| o[k] + (n[k] - o[k]) * fade);
                let l = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
                for k in &mut c {
                    *k = (l + (*k - l) * 1.55).clamp(0., 255.);
                }
                // darker toward the edges, so panels and words sit on quiet ground
                let r = (u * 1.05).hypot((v + 0.08) * 1.25);
                let shade = lift * (1. - 0.62 * ((r - 0.12) / 0.62).clamp(0., 1.));
                // a grain of noise finer than one step of brightness hides the banding
                let i = y * W + x;
                let grain = ((i.wrapping_mul(2654435761) >> 7) & 0xff) as f32 / 255. - 0.5;
                for k in 0..3 {
                    out[i * 4 + 2 - k] = (ink[k] + c[k] * shade + grain * 1.4).clamp(0., 255.) as u8;
                }
            }
        }
        out
    }

    fn edge(&self, inp: &Input) -> Vec<u8> {
        let mut acc = vec![[0f32; 3]; W * H];
        if inp.edge {
            let unit = H as f32;
            let lift = 0.20 + self.energy * 0.75 + self.pulse * 0.55;
            // points are wider than tall when the window isn't 16:9
            let sx = inp.aspect * H as f32 / W as f32;
            let mut blob = |cx: f32, cy: f32, r: f32, c: [f32; 3], a: f32| {
                let rx = r / sx;
                let (x0, x1) = ((cx - rx).floor().max(0.) as usize, ((cx + rx).ceil().max(0.) as usize).min(W));
                let (y0, y1) = ((cy - r).floor().max(0.) as usize, ((cy + r).ceil().max(0.) as usize).min(H));
                for y in y0..y1 {
                    for x in x0..x1 {
                        let d = ((x as f32 + 0.5 - cx) * sx).hypot(y as f32 + 0.5 - cy) / r;
                        if d < 1. {
                            let k = (1. - d) * (1. - d) * (1. + 0.6 * d) * a;
                            let p = &mut acc[y * W + x];
                            for i in 0..3 {
                                p[i] += c[i] * k;
                            }
                        }
                    }
                }
            };
            match inp.mode {
                Mode::Aurora => {
                    for i in 0..16 {
                        let f = i as f32;
                        let (x, y) = around(f / 16. + self.phase + (self.phase * 6.3 + f * 1.7).sin() * 0.012, inp.aspect);
                        blob(x, y, unit * (0.17 + 0.10 * (self.phase * 4. + f).sin()) * (0.75 + lift * 0.6), self.pal[i % 3], inp.glow * lift * 0.62);
                    }
                }
                Mode::Comet => {
                    for h in 0..3 {
                        for j in 0..14 {
                            let (x, y) = around(self.phase * 2.4 + h as f32 / 3. - j as f32 * 0.013, inp.aspect);
                            blob(x, y, unit * (0.2 - j as f32 * 0.009) * (0.8 + self.pulse * 0.45), self.pal[h], inp.glow * (1. - j as f32 / 15.) * (0.18 + lift * 0.4));
                        }
                    }
                }
                Mode::Spectrum => {
                    for (i, s) in self.spec.iter().enumerate() {
                        let x = (i as f32 + 0.5) / 24. * W as f32;
                        let c = self.pal[(i * 3 / 24).min(2)];
                        let r = unit * (0.05 + 0.26 * s);
                        blob(x, H as f32, r, c, inp.glow * (0.2 + s));
                        blob(W as f32 - x, 0., r * 0.8, c, inp.glow * (0.12 + s * 0.7));
                    }
                }
                Mode::Pulse => {
                    let d = unit * (0.08 + lift * 0.24);
                    for i in 0..26 {
                        let (x, y) = around(i as f32 / 26., inp.aspect);
                        blob(x, y, d * 1.5, self.pal[i % 3], inp.glow * lift * 0.5);
                    }
                }
            }
        }
        let mut out = vec![0u8; W * H * 4];
        for (i, p) in acc.iter().enumerate() {
            // added light, expressed as a colour and how much of it
            let m = p[0].max(p[1]).max(p[2]);
            if m > 0.6 {
                let a = 1. - (-m / 150.).exp();
                for k in 0..3 {
                    out[i * 4 + 2 - k] = (p[k] / m * 255.) as u8;
                }
                out[i * 4 + 3] = (a * 255. * 0.86) as u8;
            }
        }
        out
    }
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
        assert!(t.elapsed().as_millis() < 50 * 30, "a frame of light took {:?}", t.elapsed() / 50);
    }
}
