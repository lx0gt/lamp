//! What lamp does with sound on its way out: a ten-band equalizer, and an ear that hears the music for the visuals.

use std::f32::consts::TAU;

/// The middle of each equalizer band, in Hz.
pub const BANDS: [f32; 10] = [32., 64., 125., 250., 500., 1000., 2000., 4000., 8000., 16000.];
/// How far a band goes up or down, in dB.
pub const REACH: f32 = 12.;
const Q: f32 = 1.1;

pub const PRESETS: [(&str, [f32; 10]); 20] = [
    ("flat", [0.; 10]),
    ("more bass", [7., 6., 4.5, 2., 0., 0., 0., 0., 0., 0.]),
    ("deep bass", [9., 6., 1.5, -1., -1., 0., 0., 0., 0., 0.]),
    ("less bass", [-8., -6., -4., -2., 0., 0., 0., 0., 0., 0.]),
    ("bright", [0., 0., 0., 0., 0., 1., 2.5, 4., 5., 5.5]),
    ("soft", [1., 1., 0.5, 0., 0., -0.5, -2., -3.5, -4.5, -5.]),
    ("bass and air", [5.5, 4.5, 2.5, 0., -1., -1., 0.5, 2.5, 4.5, 5.5]),
    ("voice up", [-3., -2.5, -1., 1., 3., 4., 3.5, 2., 0.5, 0.]),
    ("voice down", [2., 2., 1., -1., -3.5, -4., -3., -1., 1., 1.5]),
    ("rock", [4.5, 3.5, 2., 0., -1., 0., 1.5, 3., 3.5, 3.5]),
    ("pop", [-1., 0.5, 2., 3., 3., 2., 0.5, 0., 0.5, 1.]),
    ("hip hop", [6., 5.5, 3., 1., -1., -0.5, 1., 0.5, 2., 2.5]),
    ("dance", [5.5, 5., 3., 0., -1., -1.5, 0.5, 2.5, 4., 4.]),
    ("techno", [6., 5., 1.5, -1.5, -2., -1., 1., 3., 4., 3.5]),
    ("jazz", [2.5, 2., 1., 1.5, -1., -1., 0., 1., 2., 3.]),
    ("classical", [3., 2.5, 1.5, 0.5, 0., 0., 0., 1., 2., 3.]),
    ("acoustic", [2., 2.5, 2., 1., 1., 1., 2., 2., 2., 1.5]),
    ("small speakers", [-6., -2., 4., 4., 2., 0., 1., 2., 2., 0.]),
    ("headphones", [3., 3.5, 2., 0., -1., 0., -1., 1.5, 2.5, 2.]),
    ("late night", [-5., -3.5, -1., 1., 2., 2.5, 2.5, 1., -1., -2.5]),
];

#[derive(Clone, Copy)]
struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
}
impl Biquad {
    /// The same peaking filter browsers use, so every service sounds alike.
    fn peak(f: f32, db: f32, rate: f32) -> Self {
        let a = 10f32.powf(db / 40.);
        let w = TAU * (f / rate).min(0.49);
        let (s, c) = w.sin_cos();
        let al = s / (2. * Q);
        let n = 1. + al / a;
        Self { b: [(1. + al * a) / n, -2. * c / n, (1. - al * a) / n], a: [-2. * c / n, (1. - al / a) / n] }
    }
    fn db(&self, f: f32, rate: f32) -> f32 {
        let w = TAU * f / rate;
        let at = |k: [f32; 3]| (k[0] + k[1] * w.cos() + k[2] * (2. * w).cos()).hypot(k[1] * w.sin() + k[2] * (2. * w).sin());
        20. * (at(self.b) / at([1., self.a[0], self.a[1]]).max(1e-9)).max(1e-9).log10()
    }
}

/// Neighbouring bands add up. These are the filters that make each band come out at exactly what was asked for.
pub fn settle(want: &[f32; 10]) -> [f32; 10] {
    let mut g = *want;
    for _ in 0..12 {
        let got = BANDS.map(|f| response(&g, f));
        for k in 0..10 {
            g[k] = (g[k] + (want[k] - got[k]) * 0.7).clamp(-REACH - 6., REACH + 6.);
        }
    }
    g
}

/// How much louder or quieter `hz` gets, in dB: what the curve on screen shows.
pub fn response(gains: &[f32; 10], hz: f32) -> f32 {
    BANDS.iter().zip(gains).map(|(f, g)| Biquad::peak(*f, *g, 48_000.).db(hz, 48_000.)).sum()
}
/// Turned down by this much (0 or less, in dB) first, so louder bands never crackle.
pub fn headroom(gains: &[f32; 10]) -> f32 {
    -(0..96).map(|k| response(gains, 25. * 2f32.powf(k as f32 / 10.))).fold(0., f32::max)
}

/// The equalizer for sound lamp plays itself: interleaved stereo.
pub struct Eq {
    rate: f32,
    want: Option<[f32; 10]>,
    now: [f32; 10],
    pre: f32,
    f: [Biquad; 10],
    z: [[[f32; 2]; 2]; 10],
}
impl Eq {
    pub fn new(rate: f32) -> Self {
        let f = BANDS.map(|b| Biquad::peak(b, 0., rate));
        Self { rate, want: None, now: [0.; 10], pre: 0., f, z: [[[0.; 2]; 2]; 10] }
    }
    /// None: leave the sound alone.
    pub fn set(&mut self, gains: Option<[f32; 10]>) {
        self.want = gains.map(|g| g.map(|v| v.clamp(-REACH - 6., REACH + 6.)));
    }
    pub fn run(&mut self, s: &mut [f64]) {
        let to = self.want.unwrap_or_default();
        if self.want.is_none() && self.now.iter().all(|g| g.abs() < 0.01) && self.pre.abs() < 0.01 {
            return;
        }
        let pre_to = headroom(&to);
        for part in s.chunks_mut(256) {
            // glide there, so moving a slider makes no clicks
            for k in 0..10 {
                let d = to[k] - self.now[k];
                if d.abs() > 0.001 {
                    self.now[k] += d * 0.08;
                    self.f[k] = Biquad::peak(BANDS[k], self.now[k], self.rate);
                }
            }
            self.pre += (pre_to - self.pre) * 0.08;
            let g = 10f32.powf(self.pre / 20.);
            for (i, x) in part.iter_mut().enumerate() {
                let c = i & 1;
                let mut v = *x as f32 * g;
                for k in 0..10 {
                    let (f, z) = (&self.f[k], &mut self.z[k][c]);
                    let y = f.b[0] * v + z[0];
                    z[0] = f.b[1] * v - f.a[0] * y + z[1];
                    z[1] = f.b[2] * v - f.a[1] * y;
                    v = y;
                }
                *x = v.clamp(-1., 1.) as f64;
            }
        }
    }
}

/// Slowed or sped up like a record, so the voice goes down or up with it, and a room for it to ring in.
/// For the sound lamp plays itself; the web players do the same with the browser's own tools.
#[derive(Clone)]
pub struct Warp {
    rate: f32,
    /// speed and room: asked for, and on the way there
    want: (f32, f32),
    now: (f32, f32),
    /// the last samples of what came before, and how far between two of them
    past: [[f64; 2]; 3],
    at: f64,
    room: Room,
}
/// Eight echoes that feed each other, each a little duller every time round.
#[derive(Clone)]
struct Room {
    lines: [Vec<f32>; 8],
    i: [usize; 8],
    dull: [f32; 8],
    low: [f32; 2],
    keep: [f32; 8],
    /// still ringing
    tail: f32,
}
impl Room {
    fn new(rate: f32) -> Self {
        let ms = [41.3, 47.9, 53.7, 61.1, 67.3, 73.9, 83.3, 91.7];
        // quiet by 60 dB after this many seconds
        let secs = 3.0;
        Self { lines: ms.map(|m| vec![0.; (m * rate / 1000.) as usize]), i: [0; 8], dull: [0.; 8], low: [0.; 2], keep: ms.map(|m| 10f32.powf(-3. * m / 1000. / secs)), tail: 0. }
    }
    fn run(&mut self, l: f32, r: f32) -> (f32, f32) {
        // no room for the deepest notes: they'd only turn to mud
        self.low[0] += (l - self.low[0]) * 0.028;
        self.low[1] += (r - self.low[1]) * 0.028;
        let (l, r) = (l - self.low[0], r - self.low[1]);
        let mut out: [f32; 8] = std::array::from_fn(|k| self.lines[k][self.i[k]]);
        let (a, b) = ((out[0] + out[2] - out[4] + out[6]) * 0.5, (out[1] - out[3] + out[5] + out[7]) * 0.5);
        for k in 0..8 {
            self.dull[k] += (out[k] - self.dull[k]) * 0.42;
            out[k] = self.dull[k] * self.keep[k];
        }
        // every echo goes to all the others
        let all = out.iter().sum::<f32>() * 0.25;
        for k in 0..8 {
            let v = out[k] - all + if k % 2 == 0 { l } else { r } * 0.35;
            self.lines[k][self.i[k]] = v;
            self.i[k] = (self.i[k] + 1) % self.lines[k].len();
        }
        self.tail = (self.tail * 0.9999).max(a.abs()).max(b.abs());
        (a, b)
    }
}
impl Warp {
    /// There's a room, and something in it.
    pub fn rings(&self) -> bool {
        self.now.1 > 0. && self.room.tail > 1e-4
    }
    pub fn new(rate: f32) -> Self {
        Self { rate, want: (1., 0.), now: (1., 0.), past: [[0.; 2]; 3], at: 0., room: Room::new(rate) }
    }
    pub fn set(&mut self, speed: f32, room: f32) {
        self.want = (speed.clamp(0.5, 2.), room.clamp(0., 1.));
    }
    pub fn run(&mut self, s: Vec<f64>) -> Vec<f64> {
        let plain = self.want == (1., 0.) && self.now == self.want;
        if plain && self.at == 0. && self.room.tail < 1e-4 {
            if s.len() >= 6 {
                let e = s.len() - 6;
                self.past = std::array::from_fn(|k| [s[e + k * 2], s[e + k * 2 + 1]]);
            }
            return s;
        }
        let n = s.len() / 2;
        let get = |i: isize, past: &[[f64; 2]; 3]| if i < 0 { past[(i + 3) as usize] } else { [s[i as usize * 2], s[i as usize * 2 + 1]] };
        let mut out = Vec::with_capacity((s.len() as f32 / self.now.0) as usize + 8);
        let glide = 1. - (-1. / (0.05 * self.rate)).exp();
        // `at` counts from three samples back, so there's always one on each side to draw a curve through
        while self.at < n as f64 {
            self.now.0 += (self.want.0 - self.now.0) * glide;
            self.now.1 += (self.want.1 - self.now.1) * glide;
            if (self.now.0 - self.want.0).abs() < 1e-4 && (self.now.1 - self.want.1).abs() < 1e-4 {
                self.now = self.want;
            }
            let (i, f) = (self.at.floor() as isize - 3, self.at.fract());
            let mut v = if f == 0. {
                get(i + 1, &self.past)
            } else {
                let p: [[f64; 2]; 4] = std::array::from_fn(|k| get(i + k as isize, &self.past));
                std::array::from_fn(|c| {
                    let (a, b, d, e) = (p[0][c], p[1][c], p[2][c], p[3][c]);
                    b + 0.5 * f * (d - a + f * (2. * a - 5. * b + 4. * d - e + f * (3. * (b - d) + e - a)))
                })
            };
            if self.now.1 > 0. || self.room.tail > 1e-4 {
                let (l, r) = self.room.run(v[0] as f32 * (self.now.1 > 0.) as u8 as f32, v[1] as f32 * (self.now.1 > 0.) as u8 as f32);
                let (dry, wet) = ((1. - 0.35 * self.now.1) as f64, (self.now.1 * 0.9) as f64);
                v = [v[0] * dry + l as f64 * wet, v[1] * dry + r as f64 * wet];
            }
            out.extend(v.map(|x| x.clamp(-1., 1.)));
            self.at += self.now.0 as f64;
        }
        self.at -= n as f64;
        if self.now == (1., 0.) && self.want == self.now && self.at < 1. {
            self.at = 0.; // in step again
        }
        self.past = std::array::from_fn(|k| get(n as isize - 3 + k as isize, &self.past));
        out
    }
}

pub const SPEC: usize = 32;
pub const WAVE: usize = 128;

/// What the music sounds like right now.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    /// deep to high, 0..1
    pub spec: [f32; SPEC],
    /// the shape of the sound, -1..1
    pub wave: [f32; WAVE],
    /// against how this song usually is: 1 is normal
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    /// overall, 0..1
    pub level: f32,
    pub beat: bool,
}
impl Default for Heard {
    fn default() -> Self {
        Self { spec: [0.; SPEC], wave: [0.; WAVE], bass: 0., mid: 0., high: 0., level: 0., beat: false }
    }
}

/// Knows what's normal for this song, so quiet songs move the picture as much as loud ones.
#[derive(Clone, Default)]
pub struct Normal {
    slow: [f32; 3],
    kick: f32,
    kick_slow: f32,
    since: f32,
}
impl Normal {
    /// `dt`: seconds since the last one. `beat`: Some if someone else already worked it out.
    pub fn read(&mut self, spec: [f32; SPEC], wave: [f32; WAVE], dt: f32, beat: Option<bool>) -> Heard {
        let avg = |r: std::ops::Range<usize>| spec[r.clone()].iter().sum::<f32>() / r.len() as f32;
        let now = [avg(0..7), avg(7..20), avg(20..32)];
        let level = (spec.iter().sum::<f32>() / SPEC as f32 * 1.9).clamp(0., 1.);
        let mut rel = [0.; 3];
        for k in 0..3 {
            let s = &mut self.slow[k];
            let rate = if *s == 0. { 1. } else { 1. - (-dt / 3.).exp() };
            *s += (now[k] - *s) * rate;
            rel[k] = if now[k] < 0.004 { 0. } else { (now[k] / s.max(0.02)).min(3.) };
        }
        let kick = avg(0..5);
        let rise = kick - self.kick;
        self.kick = kick;
        self.kick_slow += (kick - self.kick_slow) * (1. - (-dt / 0.6).exp());
        self.since += dt;
        let hit = beat.unwrap_or(rise > 0.055 && kick > 0.30 && kick > self.kick_slow * 1.10 && self.since > 0.19);
        if hit {
            self.since = 0.;
        }
        Heard { spec, wave, bass: rel[0], mid: rel[1], high: rel[2], level, beat: hit }
    }
}

const N: usize = 2048;
/// Listens to stereo sound and describes it about sixty times a second.
pub struct Ear {
    ring: Vec<f32>,
    at: usize,
    due: usize,
    hop: usize,
    rate: f32,
    smooth: [f32; SPEC],
    normal: Normal,
}
impl Ear {
    pub fn new(rate: f32) -> Self {
        Self { ring: vec![0.; N], at: 0, due: 0, hop: (rate / 60.) as usize, rate, smooth: [0.; SPEC], normal: Normal::default() }
    }
    /// `gain` undoes the volume. Calls `out` with each description and how many frames into this block it belongs.
    pub fn listen(&mut self, s: &[f64], gain: f32, mut out: impl FnMut(usize, Heard)) {
        for (i, f) in s.chunks_exact(2).enumerate() {
            self.ring[self.at] = (f[0] + f[1]) as f32 * 0.5 * gain;
            self.at = (self.at + 1) % N;
            self.due += 1;
            if self.due >= self.hop {
                self.due = 0;
                out(i, self.describe());
            }
        }
    }
    fn describe(&mut self) -> Heard {
        let x = |k: usize| self.ring[(self.at + k) % N];
        let mut re: Vec<f32> = (0..N).map(|k| x(k) * (0.5 - 0.5 * (TAU * k as f32 / N as f32).cos())).collect();
        let mut im = vec![0.; N];
        fft(&mut re, &mut im);
        let mut spec = [0.; SPEC];
        for (k, v) in spec.iter_mut().enumerate() {
            // bands get wider as they go up, like hearing does
            let f = |k: f32| 34. * (15_000f32 / 34.).powf(k / SPEC as f32);
            let (a, b) = (f(k as f32) * N as f32 / self.rate, f(k as f32 + 1.) * N as f32 / self.rate);
            let (lo, hi) = (a.floor().max(1.) as usize, (b.ceil() as usize).max(a.floor() as usize + 1).min(N / 2));
            let peak = (lo..=hi.max(lo)).map(|i| re[i].hypot(im[i])).fold(0., f32::max) * 4. / N as f32;
            let db = 20. * peak.max(1e-6).log10() + 3. * (k as f32 / 6.); // highs are quieter by nature
            *v = ((db + 58.) / 58.).clamp(0., 1.);
        }
        for (s, v) in self.smooth.iter_mut().zip(spec) {
            *s = if v > *s { *s + (v - *s) * 0.75 } else { *s + (v - *s) * 0.22 };
        }
        // start the wave where it crosses zero going up, so it stands still on screen
        let from = (N / 2 - WAVE * 6..N / 2).find(|&k| x(k) <= 0. && x(k + 1) > 0.).unwrap_or(N / 4);
        let mut wave = [0.; WAVE];
        for (k, w) in wave.iter_mut().enumerate() {
            *w = ((0..6).map(|j| x((from + k * 6 + j) % N)).sum::<f32>() / 6. * 1.5).clamp(-1., 1.);
        }
        self.normal.read(self.smooth, wave, self.hop as f32 / self.rate, None)
    }
}

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (ws, wc) = (-TAU / len as f32).sin_cos();
        for i in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1f32, 0f32);
            for k in 0..len / 2 {
                let (a, b) = (i + k, i + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                re[a] += tr;
                im[a] += ti;
                (cr, ci) = (cr * wc - ci * ws, cr * ws + ci * wc);
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(hz: f32, secs: f32, amp: f32) -> Vec<f64> {
        (0..(44_100. * secs) as usize).flat_map(|i| [(amp * (TAU * hz * i as f32 / 44_100.).sin()) as f64; 2]).collect()
    }
    fn loud(s: &[f64]) -> f32 {
        let s = &s[s.len() / 2..];
        (s.iter().map(|x| x * x).sum::<f64>() / s.len() as f64).sqrt() as f32
    }

    #[test]
    fn does_what_the_curve_says_and_never_clips() {
        for (name, g) in PRESETS {
            for hz in [40., 125., 1000., 6000.] {
                let dry = tone(hz, 1., 0.99);
                let mut wet = dry.clone();
                let mut eq = Eq::new(44_100.);
                eq.set(Some(g));
                eq.run(&mut wet);
                let got = 20. * (loud(&wet) / loud(&dry)).log10();
                let want = response(&g, hz) + headroom(&g);
                assert!((got - want).abs() < 0.6, "{name} at {hz}: {got} not {want}");
            }
            assert!(headroom(&g) <= 0. && headroom(&g) > -14.);
        }
    }
    #[test]
    fn off_changes_nothing() {
        let dry = tone(100., 0.1, 0.5);
        let mut wet = dry.clone();
        Eq::new(44_100.).run(&mut wet);
        assert_eq!(dry, wet);
    }
    #[test]
    fn hears_pitch_and_beats() {
        let top = |hz| {
            let mut last = None;
            Ear::new(44_100.).listen(&tone(hz, 0.5, 0.7), 1., |_, h| last = Some(h));
            let h = last.unwrap();
            (0..SPEC).max_by(|a, b| h.spec[*a].total_cmp(&h.spec[*b])).unwrap()
        };
        assert!(top(60.) < 6 && (14..22).contains(&top(1000.)) && top(9000.) > 25, "{} {} {}", top(60.), top(1000.), top(9000.));
        // four kicks in two seconds
        let mut s = vec![];
        for _ in 0..4 {
            s.extend((0..22_050).flat_map(|i| [((TAU * 55. * i as f32 / 44_100.).sin() * (-(i as f32) / 3000.).exp() * 0.9) as f64; 2]));
        }
        let mut n = 0;
        Ear::new(44_100.).listen(&s, 1., |_, h| n += h.beat as i32);
        assert!((3..=5).contains(&n), "{n} beats");
    }

    #[test]
    fn slows_down_like_a_record() {
        let tone = |hz: f32, n: usize| (0..n).flat_map(|i| [(TAU * hz * i as f32 / 44_100.).sin() as f64 * 0.4; 2]).collect::<Vec<f64>>();
        let crossings = |s: &[f64]| s.chunks(2).collect::<Vec<_>>().windows(2).filter(|w| w[0][0] <= 0. && w[1][0] > 0.).count();
        let s = tone(440., 44_100 * 2);
        let run = |speed: f32, room: f32| {
            let mut w = Warp::new(44_100.);
            w.set(speed, room);
            s.chunks(2048).flat_map(|c| w.run(c.to_vec())).collect::<Vec<f64>>()
        };
        assert_eq!(run(1., 0.), s, "untouched when it's off");
        for speed in [0.8f32, 1.25] {
            let o = run(speed, 0.);
            let long = o.len() as f32 / s.len() as f32;
            assert!((long - 1. / speed).abs() < 0.03, "{speed}: {long}");
            // its second half, once it has got there
            let half = &o[o.len() / 2 / 2 * 2..];
            let hz = crossings(half) as f32 / (half.len() as f32 / 2. / 44_100.);
            assert!((hz - 440. * speed).abs() < 3., "{speed}: {hz}");
            // no clicks where one packet meets the next
            assert!(o.chunks(2).collect::<Vec<_>>().windows(2).all(|w| (w[1][0] - w[0][0]).abs() < 0.045));
        }
    }
    #[test]
    fn a_room_rings_and_dies_away() {
        let mut w = Warp::new(44_100.);
        w.set(1., 1.);
        let loud = |s: &[f64]| (s.iter().map(|x| x * x).sum::<f64>() / s.len() as f64).sqrt();
        let burst: Vec<f64> = (0..44_100).flat_map(|i| [(TAU * 300. * i as f32 / 44_100.).sin() as f64 * 0.4; 2]).collect();
        let on = loud(&w.run(burst)[44_100..]);
        let mut tail: Vec<f64> = (0..8).map(|_| loud(&w.run(vec![0.; 44_100]))).collect();
        assert!(on > 0.15 && on < 0.6, "{on}");
        assert!(tail[0] > 0.01 && tail[0] < on, "{tail:?}");
        assert!(tail[7] < tail[0] * 0.02, "{tail:?}");
        tail.dedup();
        w.set(1., 0.);
        for _ in 0..40 {
            w.run(vec![0.; 44_100]);
        }
        let quiet = vec![0.25; 4096];
        assert_eq!(w.run(quiet.clone()), quiet, "back to untouched");
    }
}
