//! Where a song seems to play: through your headphones made even, in a studio, or from speakers around you. All of it is
//! worked out here as one impulse response (left to left, left to right, right to left, right to right), so lamp's own
//! player and the browser's do exactly the same. And `Lift`, which fills in highs that compression cut off.

use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

pub type Response = [Vec<f32>; 4];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shelf {
    Low,
    Peak,
    High,
}
/// How to make a pair of headphones even: measured by people who do that, collected by AutoEq (MIT).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Phones {
    pub name: String,
    /// where in AutoEq's collection it is
    #[serde(default)]
    pub from: String,
    pub pre: f32,
    /// kind, Hz, dB, Q
    pub bands: Vec<(Shelf, f32, f32, f32)>,
}
impl Phones {
    /// "Preamp: -6.1 dB" and "Filter 1: ON LSC Fc 105 Hz Gain 5.5 dB Q 0.70" lines.
    pub fn parse(name: &str, from: &str, text: &str) -> Option<Self> {
        let mut p = Self { name: name.into(), from: from.into(), ..Default::default() };
        for l in text.lines() {
            let w: Vec<&str> = l.split_whitespace().collect();
            let after = |k: &str| w.iter().position(|x| *x == k).and_then(|i| w.get(i + 1)?.parse::<f32>().ok());
            if l.starts_with("Preamp") {
                p.pre = after("Preamp:")?.clamp(-24., 0.);
            } else if l.starts_with("Filter") && w.contains(&"ON") {
                let kind = if w.contains(&"LSC") || w.contains(&"LS") { Shelf::Low } else if w.contains(&"HSC") || w.contains(&"HS") { Shelf::High } else { Shelf::Peak };
                p.bands.push((kind, after("Fc")?.clamp(10., 20_000.), after("Gain")?.clamp(-30., 30.), after("Q").unwrap_or(0.7).clamp(0.05, 20.)));
            }
        }
        (!p.bands.is_empty()).then_some(p)
    }
}

pub const ROOMS: [&str; 4] = ["booth", "wood room", "tiled room", "big studio"];
pub const AROUND: [&str; 3] = ["speakers", "all around", "live"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wish {
    pub phones: Option<Phones>,
    /// one of ROOMS, or nothing
    pub room: String,
    /// one of AROUND, or nothing
    pub around: String,
}
impl Wish {
    pub fn none(&self) -> bool {
        self.phones.is_none() && self.room.is_empty() && self.around.is_empty()
    }
}

struct Place {
    /// wide, long, high, in metres
    size: [f64; 3],
    /// how much every wall gives back, and how dull it makes it
    keep: f64,
    dull: f64,
    /// seconds until it's quiet: lows, middle, highs
    rings: [f64; 3],
    /// speakers on the left (the right ones mirror them): how far round, how far away, how loud, how late in ms
    from: &'static [(f64, f64, f64, f64)],
    /// the song itself stays as it is, and only what the walls do is added
    dry: bool,
    /// how loud the walls are
    wet: f64,
    /// more of the lowest notes, dB
    low: f64,
}
fn place(name: &str) -> Option<Place> {
    let front: &'static [_] = &[(27., 2.0, 1., 0.)];
    Some(match name {
        "booth" => Place { size: [2.3, 2.9, 2.3], keep: 0.52, dull: 0.42, rings: [0.16, 0.13, 0.09], from: &[(27., 0.9, 1., 0.)], dry: true, wet: 0.55, low: 0. },
        "wood room" => Place { size: [6.2, 8.1, 3.3], keep: 0.80, dull: 0.24, rings: [0.50, 0.46, 0.34], from: front, dry: true, wet: 0.62, low: 0. },
        "tiled room" => Place { size: [3.6, 5.3, 2.9], keep: 0.90, dull: 0.07, rings: [0.70, 0.85, 0.72], from: front, dry: true, wet: 0.50, low: 0. },
        "big studio" => Place { size: [14., 21., 8.2], keep: 0.82, dull: 0.20, rings: [1.30, 1.25, 0.80], from: &[(30., 4.5, 1., 0.)], dry: true, wet: 0.75, low: 0. },
        "speakers" => Place { size: [4.6, 6.4, 2.8], keep: 0.46, dull: 0.38, rings: [0.28, 0.22, 0.15], from: &[(32., 2.3, 1., 0.)], dry: false, wet: 0.75, low: 0. },
        "all around" => Place { size: [6.0, 7.6, 3.1], keep: 0.55, dull: 0.34, rings: [0.38, 0.32, 0.22], from: &[(36., 2.4, 1., 0.), (82., 2.5, 0.62, 7.3), (128., 2.6, 0.55, 13.1)], dry: false, wet: 0.9, low: 0.5 },
        "live" => Place { size: [11.5, 17., 4.6], keep: 0.76, dull: 0.30, rings: [1.15, 0.85, 0.42], from: &[(38., 6.0, 1., 0.), (30., 6.1, 0.35, 1.7)], dry: false, wet: 1.0, low: 3.5 },
        _ => return None,
    })
}

/// What a sound from this far round and this far up is like at one ear: how late (seconds) and a small filter.
fn ear(right: bool, dir: [f64; 3]) -> (f64, f64) {
    let c = if right { dir[0] } else { -dir[0] };
    let th = c.clamp(-1., 1.).acos(); // from straight into this ear
    const A: f64 = 0.0875 / 343.;
    let late = if th < PI / 2. { -A * c } else { A * (th - PI / 2.) };
    // the head is in the way of highs on the far side
    let least = 0.1;
    let alpha = (1. + least / 2.) + (1. - least / 2.) * (th.to_degrees() / 150. * PI).cos();
    (late + A, alpha)
}
/// Adds one arrival to an ear: at `t` seconds, `loud`, dulled by `bounces` walls.
#[allow(clippy::too_many_arguments)]
fn arrive(out: &mut [f64], rate: f64, t: f64, loud: f64, bounces: i32, dull: f64, alpha: f64, behind: f64) {
    let at = t * rate;
    let i0 = at.floor() as isize - 7;
    let mut b = [0f64; 96];
    for (k, v) in b.iter_mut().enumerate().take(16) {
        let x = i0 as f64 + k as f64 - at;
        let w = 0.5 + 0.5 * (PI * x / 8.5).cos().max(-1.);
        *v = if x.abs() < 1e-9 { 1. } else { (PI * x).sin() / (PI * x) } * w * loud;
    }
    for _ in 0..bounces.min(8) {
        let mut z = 0.;
        for v in b.iter_mut() {
            z += (*v - z) * (1. - dull);
            *v = z;
        }
    }
    // (1 + s a / 2w) / (1 + s / 2w), w = 343 / 0.0875
    let k = 2. * rate / (2. * 343. / 0.0875);
    let (b0, b1, a0, a1) = (1. + alpha * k, 1. - alpha * k, 1. + k, 1. - k);
    let (mut x1, mut y1) = (0., 0.);
    for v in b.iter_mut() {
        let y = (b0 * *v + b1 * x1 - a1 * y1) / a0;
        (x1, y1) = (*v, y);
        *v = y;
    }
    // ears point forward: a little duller from behind
    if behind > 0. {
        let mut z = 0.;
        for v in b.iter_mut() {
            z += (*v - z) * 0.45;
            *v += (z - *v) * 0.45 * behind;
        }
    }
    for (k, v) in b.iter().enumerate() {
        let i = i0 + k as isize;
        if i >= 0 && (i as usize) < out.len() {
            out[i as usize] += v;
        }
    }
}
struct Dice(u32);
impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f64 / u32::MAX as f64 * 2. - 1.
    }
}
fn room(p: &Place, rate: f64) -> [Vec<f64>; 4] {
    let n = ((p.rings.iter().fold(0f64, |a, b| a.max(*b)) * 0.92 + 0.08) * rate) as usize;
    let mut out: [Vec<f64>; 4] = std::array::from_fn(|_| vec![0.; n]);
    let me = [p.size[0] * 0.5, p.size[1] * 0.40, 1.25f64.min(p.size[2] * 0.5)];
    let first = p.from.iter().map(|f| f.1).fold(1e9, f64::min) / 343.;
    let near = p.from[0].1;
    // the walls, as mirrors
    let meet = (p.size[0] * p.size[1] * p.size[2]).sqrt() * 0.0022 + 0.012; // from here on it's a blur
    for side in 0..2 {
        for &(round, far, loud, late) in p.from {
            let s = if side == 0 { -1. } else { 1. };
            let a = round.to_radians();
            let src = [me[0] + s * a.sin() * far, me[1] + a.cos() * far, me[2] + 0.1];
            let src = [src[0].clamp(0.15, p.size[0] - 0.15), src[1].clamp(0.15, p.size[1] - 0.15), src[2]];
            for ix in -3i32..=3 {
                for iy in -3i32..=3 {
                    for iz in -2i32..=2 {
                        let img = |i: i32, x: f64, l: f64| if i.rem_euclid(2) == 0 { i as f64 * l + x } else { (i + 1) as f64 * l - x };
                        let d = [img(ix, src[0], p.size[0]) - me[0], img(iy, src[1], p.size[1]) - me[1], img(iz, src[2], p.size[2]) - me[2]];
                        let r = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(0.3);
                        let bounces = ix.abs() + iy.abs() + iz.abs();
                        if bounces == 0 && p.dry {
                            continue;
                        }
                        let t = r / 343. - first + late / 1000.;
                        if t > meet * 3. {
                            continue;
                        }
                        let fade = 1. - ((t - meet) / (meet * 2.)).clamp(0., 1.);
                        let g = loud * near / r * p.keep.powi(bounces) * if bounces > 0 { p.wet * fade } else { 1. };
                        let dir = [d[0] / r, d[1] / r, d[2] / r];
                        for e in 0..2 {
                            let (more, alpha) = ear(e == 1, dir);
                            arrive(&mut out[side * 2 + e], rate, t + more + 0.0004, g, bounces, p.dull, alpha, (-dir[1]).max(0.));
                        }
                    }
                }
            }
        }
    }
    // the blur: noise dying away, highs first, a different one for each ear and each speaker
    let vol = p.size[0] * p.size[1] * p.size[2];
    let much = p.wet * p.keep * near * (p.rings[1] / vol).sqrt() * 1.9;
    for (c, o) in out.iter_mut().enumerate() {
        let mut dice = Dice(0x9e37_79b9 ^ (c as u32 * 7919 + 13));
        let (mut lo, mut lo2, mut hi) = (0., 0., 0.);
        let (kl, kh) = (1. - (-TAU * 320. / rate).exp(), 1. - (-TAU * 3600. / rate).exp());
        for (i, v) in o.iter_mut().enumerate() {
            let t = i as f64 / rate;
            let x = dice.roll();
            lo += (x - lo) * kl;
            lo2 += (lo - lo2) * kl;
            hi += (x - hi) * kh;
            let band = [lo2 * 1.6, hi - lo, (x - hi) * 0.55];
            let up = ((t - meet * 0.4) / meet).clamp(0., 1.);
            let s: f64 = band.iter().zip(p.rings).map(|(b, r)| b * 10f64.powf(-3. * t / r)).sum();
            // noise at this rate carries this much of its power in each sample
            *v += s * much * up * up * (3. / rate).sqrt() * 7.;
        }
    }
    if p.dry {
        for (c, o) in out.iter_mut().enumerate() {
            if c == 0 || c == 3 {
                o[0] += 1.;
            }
        }
    }
    out
}

/// Fast Fourier transform of `re`/`im` (a power of two long), with its own exact sines.
pub struct Fft {
    n: usize,
    cos: Vec<f32>,
    sin: Vec<f32>,
}
impl Fft {
    pub fn new(n: usize) -> Self {
        let t = |k: usize| TAU * k as f64 / n as f64;
        Self { n, cos: (0..n / 2).map(|k| t(k).cos() as f32).collect(), sin: (0..n / 2).map(|k| -t(k).sin() as f32).collect() }
    }
    pub fn run(&self, re: &mut [f32], im: &mut [f32]) {
        let n = self.n;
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
            let (half, step) = (len / 2, n / len);
            for i in (0..n).step_by(len) {
                for k in 0..half {
                    let (c, s) = (self.cos[k * step], self.sin[k * step]);
                    let (a, b) = (i + k, i + k + half);
                    let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                    (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                    re[a] += tr;
                    im[a] += ti;
                }
            }
            len <<= 1;
        }
    }
    /// Back again.
    pub fn back(&self, re: &mut [f32], im: &mut [f32]) {
        self.run(im, re);
        let k = 1. / self.n as f32;
        re.iter_mut().chain(im.iter_mut()).for_each(|v| *v *= k);
    }
}

/// What the ears get on average, in third octaves: power for a song that's the same on both sides and one that isn't.
fn balance(h: &[(Vec<f32>, Vec<f32>)], n: usize, rate: f64) -> Vec<f32> {
    let p: Vec<f32> = (0..=n / 2)
        .map(|k| {
            let sq = |c: usize| h[c].0[k].powi(2) + h[c].1[k].powi(2);
            let both = |a: usize, b: usize| (h[a].0[k] + h[b].0[k]).powi(2) + (h[a].1[k] + h[b].1[k]).powi(2);
            0.25 * (both(0, 2) + both(1, 3)) + 0.25 * (sq(0) + sq(1) + sq(2) + sq(3))
        })
        .collect();
    let mut sum = vec![0f64; p.len() + 1];
    for (i, v) in p.iter().enumerate() {
        sum[i + 1] = sum[i] + *v as f64;
    }
    let hz = rate / n as f64;
    (0..p.len())
        .map(|k| {
            let k = k.max((25. / hz) as usize + 1);
            let (a, b) = ((k as f64 / 1.19) as usize, ((k as f64 * 1.19).ceil() as usize + 1).min(p.len()));
            ((sum[b] - sum[a]) / (b - a) as f64) as f32
        })
        .collect()
}
/// Speakers and walls colour a song more than anyone wants: this takes most of that back out, without adding any delay.
fn even(ir: &mut [Vec<f64>; 4], rate: f64, low: f64) {
    let n = (ir[0].len() + 4096).next_power_of_two();
    let f = Fft::new(n);
    let mut h: Vec<(Vec<f32>, Vec<f32>)> = ir
        .iter()
        .map(|c| {
            let mut re: Vec<f32> = c.iter().map(|v| *v as f32).collect();
            re.resize(n, 0.);
            let mut im = vec![0.; n];
            f.run(&mut re, &mut im);
            (re, im)
        })
        .collect();
    let b = balance(&h, n, rate);
    // as a filter that does it all at once: its log, folded
    let want = |hz: f64| low / (1. + (hz / 105.).powi(4)) * 0.11513;
    let mut re: Vec<f32> = (0..n)
        .map(|k| {
            let k = k.min(n - k);
            let hz = k as f64 * rate / n as f64;
            let off = 0.5 * (b[k].max(1e-9) as f64).ln();
            // the very top and bottom are left alone
            let much = (hz / 45.).clamp(0., 1.).powi(2) * (1. - ((hz - 15_000.) / 4_000.).clamp(0., 1.));
            ((-off * 0.85).clamp(-1.15, 1.15) * much + want(hz)) as f32
        })
        .collect();
    let mut im = vec![0.; n];
    f.back(&mut re, &mut im);
    for k in 1..n / 2 {
        re[k] *= 2.;
        re[n - k] = 0.;
    }
    im.iter_mut().for_each(|v| *v = 0.);
    f.run(&mut re, &mut im);
    let g: Vec<(f32, f32)> = re.iter().zip(&im).map(|(a, b)| (a.exp() * b.cos(), a.exp() * b.sin())).collect();
    for (c, (hr, hi)) in h.iter_mut().enumerate() {
        for k in 0..n {
            (hr[k], hi[k]) = (hr[k] * g[k].0 - hi[k] * g[k].1, hr[k] * g[k].1 + hi[k] * g[k].0);
        }
        f.back(hr, hi);
        ir[c] = hr[..ir[c].len()].iter().map(|v| *v as f64).collect();
    }
}

/// The small filters headphones are made even with.
#[derive(Clone, Copy)]
struct Two {
    b: [f64; 3],
    a: [f64; 2],
}
impl Two {
    fn new(kind: Shelf, hz: f64, db: f64, q: f64, rate: f64) -> Self {
        let a = 10f64.powf(db / 40.);
        let w = TAU * (hz / rate).min(0.49);
        let (s, c) = w.sin_cos();
        let al = s / (2. * q);
        let r = 2. * a.sqrt() * al;
        let (b, d) = match kind {
            Shelf::Peak => ([1. + al * a, -2. * c, 1. - al * a], [1. + al / a, -2. * c, 1. - al / a]),
            Shelf::Low => ([a * ((a + 1.) - (a - 1.) * c + r), 2. * a * ((a - 1.) - (a + 1.) * c), a * ((a + 1.) - (a - 1.) * c - r)], [(a + 1.) + (a - 1.) * c + r, -2. * ((a - 1.) + (a + 1.) * c), (a + 1.) + (a - 1.) * c - r]),
            Shelf::High => ([a * ((a + 1.) + (a - 1.) * c + r), -2. * a * ((a - 1.) + (a + 1.) * c), a * ((a + 1.) + (a - 1.) * c - r)], [(a + 1.) - (a - 1.) * c + r, 2. * ((a - 1.) - (a + 1.) * c), (a + 1.) - (a - 1.) * c - r]),
        };
        Self { b: b.map(|v| v / d[0]), a: [d[1] / d[0], d[2] / d[0]] }
    }
    /// Lets through what's above (or below) `hz`.
    fn pass(high: bool, hz: f64, rate: f64) -> Self {
        let w = TAU * (hz / rate).min(0.49);
        let (s, c) = w.sin_cos();
        let al = s / std::f64::consts::SQRT_2;
        let n = 1. + al;
        let b = if high { [(1. + c) / 2., -(1. + c), (1. + c) / 2.] } else { [(1. - c) / 2., 1. - c, (1. - c) / 2.] };
        Self { b: b.map(|v| v / n), a: [-2. * c / n, (1. - al) / n] }
    }
    fn go(&self, z: &mut [f64; 2], x: f64) -> f64 {
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// All of it as one. None when there's nothing to do.
pub fn response(w: &Wish, rate: f32) -> Option<Response> {
    if w.none() {
        return None;
    }
    let rate = rate as f64;
    let mut ir: [Vec<f64>; 4] = std::array::from_fn(|c| if c == 0 || c == 3 { vec![1.] } else { vec![0.] });
    for name in [&w.room, &w.around] {
        let Some(p) = place(name) else { continue };
        let mut r = room(&p, rate);
        even(&mut r, rate, p.low);
        ir = if ir[0].len() == 1 { r } else { through(&ir, &r) };
    }
    // as loud as before
    let n = (ir[0].len() + 2048).next_power_of_two();
    if ir[0].len() > 1 {
        let f = Fft::new(n);
        let h: Vec<(Vec<f32>, Vec<f32>)> = ir.iter().map(|c| { let mut re: Vec<f32> = c.iter().map(|v| *v as f32).collect(); re.resize(n, 0.); let mut im = vec![0.; n]; f.run(&mut re, &mut im); (re, im) }).collect();
        let b = balance(&h, n, rate);
        // music has the same power in every octave, more or less
        let (mut sum, mut all) = (0., 0.);
        let mut hz = 60.;
        while hz < 12_000. {
            sum += b[(hz * n as f64 / rate) as usize] as f64;
            all += 1.;
            hz *= 1.12;
        }
        let g = (all / sum).sqrt() * 0.80; // a little under, for the peaks
        ir.iter_mut().flatten().for_each(|v| *v *= g);
    }
    if let Some(p) = &w.phones {
        let g = 10f64.powf(p.pre as f64 / 20.);
        for c in ir.iter_mut() {
            c.resize(c.len() + 6000, 0.);
            for (k, hz, db, q) in &p.bands {
                let (f, mut z) = (Two::new(*k, *hz as f64, *db as f64, *q as f64, rate), [0.; 2]);
                c.iter_mut().for_each(|v| *v = f.go(&mut z, *v));
            }
            c.iter_mut().for_each(|v| *v *= g);
        }
    }
    // quiet at the end, and no longer than it has to be
    let n = ir[0].len();
    let end = (n / 8).clamp(1, 4000);
    for c in ir.iter_mut() {
        for i in 0..end.min(n) {
            c[n - 1 - i] *= (i as f64 / end as f64).min(1.);
        }
    }
    let loud = ir.iter().flatten().fold(0f64, |m, v| m.max(v.abs()));
    let last = ir.iter().map(|c| c.iter().rposition(|v| v.abs() > loud * 2e-5).unwrap_or(0)).max().unwrap_or(0) + 1;
    Some(ir.map(|c| c[..last.min(n)].iter().map(|v| *v as f32).collect()))
}
/// One after the other.
fn through(a: &[Vec<f64>; 4], b: &[Vec<f64>; 4]) -> [Vec<f64>; 4] {
    let n = (a[0].len() + b[0].len()).next_power_of_two();
    let f = Fft::new(n);
    let go = |c: &Vec<f64>| { let mut re: Vec<f32> = c.iter().map(|v| *v as f32).collect(); re.resize(n, 0.); let mut im = vec![0.; n]; f.run(&mut re, &mut im); (re, im) };
    let (x, y): (Vec<_>, Vec<_>) = (a.iter().map(go).collect(), b.iter().map(go).collect());
    std::array::from_fn(|c| {
        let (from, to) = (c / 2, c % 2);
        let (mut re, mut im) = (vec![0f32; n], vec![0f32; n]);
        for mid in 0..2 {
            let ((ar, ai), (br, bi)) = (&x[from * 2 + mid], &y[mid * 2 + to]);
            for k in 0..n {
                re[k] += ar[k] * br[k] - ai[k] * bi[k];
                im[k] += ar[k] * bi[k] + ai[k] * br[k];
            }
        }
        f.back(&mut re, &mut im);
        re[..a[0].len() + b[0].len() - 1].iter().map(|v| *v as f64).collect()
    })
}

/// A sound file browsers can read, with four channels, and what it was turned down by. A moment of silence first, for
/// when the browser has to change its rate.
pub fn wav(ir: &Response, rate: u32) -> (Vec<u8>, f32) {
    let loud = ir.iter().flatten().fold(1e-6f32, |m, v| m.max(v.abs()));
    const FIRST: usize = 48;
    let n = (ir[0].len() + FIRST) as u32;
    let mut o = Vec::with_capacity(44 + n as usize * 8);
    o.extend(b"RIFF");
    o.extend((36 + n * 8).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(16u32.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(4u16.to_le_bytes());
    o.extend(rate.to_le_bytes());
    o.extend((rate * 8).to_le_bytes());
    o.extend(8u16.to_le_bytes());
    o.extend(16u16.to_le_bytes());
    o.extend(b"data");
    o.extend((n * 8).to_le_bytes());
    o.extend([0; FIRST * 8]);
    for i in 0..ir[0].len() {
        for c in ir {
            o.extend(((c[i] / loud * 32_767.) as i16).to_le_bytes());
        }
    }
    (o, loud)
}

const B: usize = 512;
struct Parts {
    /// for each of the four ways: pieces of B samples, transformed
    p: [Vec<(Vec<f32>, Vec<f32>)>; 4],
}
/// Plays stereo sound (interleaved) through a response. Comes out B samples later once it has ever been used.
pub struct Space {
    fft: Fft,
    on: bool,
    now: Parts,
    next: Option<Parts>,
    /// transformed input, newest first, both sides
    past: std::collections::VecDeque<[(Vec<f32>, Vec<f32>); 2]>,
    last: [Vec<f32>; 2],
    fill: Vec<[f32; 2]>,
    ready: std::collections::VecDeque<[f32; 2]>,
}
impl Default for Space {
    fn default() -> Self {
        let fft = Fft::new(B * 2);
        let now = Parts::of(&fft, None);
        Self { fft, on: false, now, next: None, past: Default::default(), last: [vec![0.; B], vec![0.; B]], fill: vec![], ready: Default::default() }
    }
}
impl Parts {
    fn of(f: &Fft, r: Option<&Response>) -> Self {
        let one: Response = [vec![1.], vec![], vec![], vec![1.]];
        let r = r.unwrap_or(&one);
        Self {
            p: std::array::from_fn(|c| {
                if r[c].iter().all(|v| *v == 0.) {
                    return vec![];
                }
                r[c].chunks(B).map(|k| { let mut re = k.to_vec(); re.resize(B * 2, 0.); let mut im = vec![0.; B * 2]; f.run(&mut re, &mut im); (re, im) }).collect()
            }),
        }
    }
    fn long(&self) -> usize {
        self.p.iter().map(|p| p.len()).max().unwrap_or(1).max(1)
    }
    fn play(&self, f: &Fft, past: &std::collections::VecDeque<[(Vec<f32>, Vec<f32>); 2]>) -> [Vec<f32>; 2] {
        // both ears in one go: left as the real half, right as the other
        let (mut re, mut im) = (vec![0f32; B * 2], vec![0f32; B * 2]);
        for from in 0..2 {
            for to in 0..2 {
                for (h, x) in self.p[from * 2 + to].iter().zip(past) {
                    let x = &x[from];
                    for k in 0..B * 2 {
                        let (a, b) = (x.0[k] * h.0[k] - x.1[k] * h.1[k], x.0[k] * h.1[k] + x.1[k] * h.0[k]);
                        if to == 0 {
                            re[k] += a;
                            im[k] += b;
                        } else {
                            re[k] -= b;
                            im[k] += a;
                        }
                    }
                }
            }
        }
        f.back(&mut re, &mut im);
        [re[B..].to_vec(), im[B..].to_vec()]
    }
}
impl Space {
    pub fn set(&mut self, r: Option<&Response>) {
        if r.is_none() && !self.on {
            return;
        }
        if !self.on {
            self.on = true;
            self.ready.extend(std::iter::repeat_n([0.; 2], B)); // so it never runs dry
        }
        self.next = Some(Parts::of(&self.fft, r));
    }
    pub fn run(&mut self, s: &mut [f64]) {
        if !self.on {
            return;
        }
        for f in s.chunks_exact(2) {
            self.fill.push([f[0] as f32, f[1] as f32]);
            if self.fill.len() == B {
                self.block();
            }
        }
        for f in s.chunks_exact_mut(2) {
            let v = self.ready.pop_front().unwrap_or_default();
            (f[0], f[1]) = (v[0].clamp(-1., 1.) as f64, v[1].clamp(-1., 1.) as f64);
        }
    }
    fn block(&mut self) {
        let x: [(Vec<f32>, Vec<f32>); 2] = std::array::from_fn(|c| {
            let new: Vec<f32> = self.fill.iter().map(|f| f[c]).collect();
            let mut re = std::mem::replace(&mut self.last[c], new.clone());
            re.extend(new);
            let mut im = vec![0.; B * 2];
            self.fft.run(&mut re, &mut im);
            (re, im)
        });
        self.fill.clear();
        self.past.push_front(x);
        self.past.truncate(self.now.long().max(self.next.as_ref().map_or(1, |n| n.long())));
        let mut out = self.now.play(&self.fft, &self.past);
        if let Some(n) = self.next.take() {
            // from one to the other over one block
            let to = n.play(&self.fft, &self.past);
            for c in 0..2 {
                for i in 0..B {
                    let k = i as f32 / B as f32;
                    out[c][i] += (to[c][i] - out[c][i]) * k;
                }
            }
            self.now = n;
        }
        self.ready.extend((0..B).map(|i| [out[0][i], out[1][i]]));
    }
}

/// Fills in what compression cuts: new overtones above the highs that are left, and under them for the lowest notes.
/// They're made from the song, they aren't what was there.
pub struct Lift {
    want: f32,
    now: f32,
    f: [Two; 6],
    z: [[[f64; 2]; 6]; 2],
}
/// The numbers both players use: from, to and above for the highs; under, to for the lows; how much of each.
pub const LIFT: [f32; 7] = [5_200., 10_500., 9_500., 110., 420., 0.85, 0.30];
impl Lift {
    pub fn new(rate: f32) -> Self {
        let r = rate as f64;
        let l = LIFT.map(|v| v as f64);
        Self { want: 0., now: 0., f: [Two::pass(true, l[0], r), Two::pass(false, l[1], r), Two::pass(true, l[2], r), Two::pass(false, l[3], r), Two::pass(true, l[3], r), Two::pass(false, l[4], r)], z: [[[0.; 2]; 6]; 2] }
    }
    /// 0..1
    pub fn set(&mut self, much: f32) {
        self.want = much.clamp(0., 1.);
    }
    pub fn run(&mut self, s: &mut [f64]) {
        if self.want == 0. && self.now < 1e-4 {
            return;
        }
        for (i, x) in s.iter_mut().enumerate() {
            let c = i & 1;
            if c == 0 {
                self.now += (self.want - self.now) * 0.0006;
            }
            let (f, z, k) = (&self.f, &mut self.z[c], self.now as f64);
            let hi = f[0].go(&mut z[0], *x);
            let hi = f[1].go(&mut z[1], hi).abs();
            let hi = f[2].go(&mut z[2], hi) * LIFT[5] as f64;
            let lo = f[3].go(&mut z[3], *x).abs();
            let lo = f[4].go(&mut z[4], lo);
            let lo = f[5].go(&mut z[5], lo) * LIFT[6] as f64;
            *x = ((*x + (hi + lo) * k) * (1. - 0.10 * k)).clamp(-1., 1.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const HD: &str = "Preamp: -6.1 dB\nFilter 1: ON LSC Fc 105 Hz Gain 5.5 dB Q 0.70\nFilter 2: ON PK Fc 1500 Hz Gain -4.0 dB Q 1.41\nFilter 3: ON HSC Fc 10000 Hz Gain -2.0 dB Q 0.70\n";
    fn gain(ir: &[f32], hz: f32, rate: f32) -> f32 {
        let (mut a, mut b) = (0f64, 0f64);
        for (i, v) in ir.iter().enumerate() {
            let t = TAU * hz as f64 * i as f64 / rate as f64;
            a += *v as f64 * t.cos();
            b += *v as f64 * t.sin();
        }
        20. * a.hypot(b).log10() as f32
    }
    #[test]
    fn headphones_get_what_was_measured() {
        let p = Phones::parse("x", "", HD).unwrap();
        assert_eq!((p.pre, p.bands.len(), p.bands[0]), (-6.1, 3, (Shelf::Low, 105., 5.5, 0.7)));
        let r = response(&Wish { phones: Some(p), ..Default::default() }, 48_000.).unwrap();
        assert!((gain(&r[0], 25., 48_000.) - (-0.7)).abs() < 0.4, "{}", gain(&r[0], 25., 48_000.));
        assert!((gain(&r[3], 1500., 48_000.) - (-10.1)).abs() < 0.3);
        assert!(r[1].iter().all(|v| v.abs() < 1e-6));
    }
    #[test]
    fn rooms_ring_but_stay_even() {
        for (room, around) in ROOMS.iter().map(|r| (*r, "")).chain(AROUND.iter().map(|a| ("", *a))).chain([("wood room", "all around")]) {
            let t = std::time::Instant::now();
            let r = response(&Wish { phones: None, room: room.into(), around: around.into() }, 44_100.).unwrap();
            let n = (r[0].len() + 2048).next_power_of_two();
            let f = Fft::new(n);
            let h: Vec<_> = r.iter().map(|c| { let mut re = c.clone(); re.resize(n, 0.); let mut im = vec![0.; n]; f.run(&mut re, &mut im); (re, im) }).collect();
            let b = balance(&h, n, 44_100.);
            let at: Vec<f32> = [40., 80., 160., 315., 630., 1250., 2500., 5000., 10_000., 14_000.].iter().map(|hz| 10. * b[(hz * n as f64 / 44_100.) as usize].log10()).collect();
            let e = |a: usize, b: usize| r[0][a.min(r[0].len())..b.min(r[0].len())].iter().chain(&r[1][a.min(r[1].len())..b.min(r[1].len())]).map(|v| (v * v) as f64).sum::<f64>();
            println!("{room}{around}: {:.2} s, walls {:.1} dB, made in {:?}\n   {:.1?}", r[0].len() as f32 / 44_100., 10. * (e(220, usize::MAX) / e(0, 220)).log10(), t.elapsed(), at);
            assert!(r.iter().flatten().all(|v| v.is_finite() && v.abs() < 1.5));
            assert!(at[1..9].iter().all(|d| (d + 1.9).abs() < 5.), "{room}{around} {at:?}");
            assert!((r[0].len() as f32) < 1.6 * 44_100.);
        }
    }
    #[test]
    fn plays_through_it_and_comes_back() {
        let r: Response = [vec![0.5, 0., 0.25], vec![0.; 3], vec![0., 0.1], vec![0.5]];
        let mut long = r.clone();
        long[0].resize(1500, 0.);
        long[0][1400] = 0.125;
        let mut s = Space::default();
        let mut x: Vec<f64> = vec![0.; 2 * 4096];
        s.set(Some(&long));
        s.run(&mut x); // it's faded in by now
        let mut x: Vec<f64> = vec![0.; 2 * 4096];
        x[0] = 1.;
        x[21] = 0.8;
        s.run(&mut x);
        let l = |i: usize| x[(i + B) * 2];
        assert!((l(0) - 0.5).abs() < 1e-4 && (l(2) - 0.25).abs() < 1e-4 && (l(1400) - 0.125).abs() < 1e-4 && (l(11) - 0.08).abs() < 1e-4, "{} {} {}", l(0), l(2), l(1400));
        assert!((x[(10 + B) * 2 + 1] - 0.4).abs() < 1e-4);
        s.set(None);
        s.run(&mut vec![0.; 4096]);
        let mut x: Vec<f64> = (0..4096).map(|i| if i % 2 == 0 { (i as f64 * 0.01).sin() * 0.5 } else { 0. }).collect();
        let was = x.clone();
        s.run(&mut x);
        assert!((x[2000 + B * 2] - was[2000]).abs() < 1e-4);
    }
    #[test]
    fn lift_adds_highs_only_when_on() {
        let mut l = Lift::new(44_100.);
        let tone = |hz: f64| (0..88_200).map(|i| ((i / 2) as f64 * TAU * hz / 44_100.).sin() * 0.3).collect::<Vec<f64>>();
        let mut x = tone(7000.);
        l.run(&mut x);
        assert_eq!(x, tone(7000.));
        l.set(1.);
        l.run(&mut x);
        let left: Vec<f32> = x[44_100..].chunks(2).map(|f| f[0] as f32).collect();
        let got = gain(&left, 14_000., 44_100.) - gain(&left, 7000., 44_100.);
        assert!(got > -20. && got < -5., "{got}");
    }
}
