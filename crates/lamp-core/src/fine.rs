//! A song up close: a hundred times a second how strong the kick, the middle and the hiss are. `shape.rs` knows about
//! when it drops; this says exactly when: on the first kick of what comes after, not on what leads into it.

/// Seconds a grain stands for.
pub const GRAIN: f32 = 0.01;
/// What isn't known.
const NO: u8 = 255;
/// How much each part counts for how full it sounds.
const PARTS: [f32; 3] = [0.5, 0.2, 0.3];

/// Two-pole filters, one after the other (RBJ's cookbook). The page has the same ones, in ahead.js.
#[derive(Clone)]
struct Poles {
    c: [f64; 5],
    z: [f64; 2],
}
impl Poles {
    fn new(rate: f64, hz: f64, q: f64, high: bool) -> Self {
        let w = std::f64::consts::TAU * hz / rate;
        let (a, c) = (w.sin() / 2. / q, w.cos());
        let k = if high { 1. + c } else { 1. - c };
        let n = 1. + a;
        Self { c: [k / 2. / n, if high { -k } else { k } / n, k / 2. / n, -2. * c / n, (1. - a) / n], z: [0.; 2] }
    }
    fn run(&mut self, x: f64) -> f64 {
        let (c, z) = (self.c, &mut self.z);
        let y = c[0] * x + z[0];
        *z = [c[1] * x - c[3] * y + z[1], c[2] * x - c[4] * y];
        y
    }
}
/// Makes grains out of sound.
pub struct Sieve {
    f: [Vec<Poles>; 3],
    sum: [f64; 3],
    n: usize,
    long: usize,
}
impl Sieve {
    pub fn new(rate: f64) -> Self {
        let p = |hz, q, high| Poles::new(rate, hz, q, high);
        Self {
            f: [vec![p(110., 0.541, false), p(110., 1.307, false)], vec![p(300., 0.707, true), p(2500., 0.707, false)], vec![p(5000., 0.707, true)]],
            sum: [0.; 3],
            n: 0,
            long: (rate * GRAIN as f64).round() as usize,
        }
    }
    /// One more sample, both sides together; every hundredth of a second there's a grain.
    pub fn push(&mut self, x: f64) -> Option<[u8; 3]> {
        for (f, s) in self.f.iter_mut().zip(&mut self.sum) {
            let y = f.iter_mut().fold(x, |x, p| p.run(x));
            *s += y * y;
        }
        self.n += 1;
        if self.n < self.long {
            return None;
        }
        let n = std::mem::take(&mut self.n) as f64;
        Some(std::mem::take(&mut self.sum).map(|s| ((10. * (s / n + 1e-12).log10() + 80.) / 0.4).round().clamp(0., 250.) as u8))
    }
}

#[derive(Clone, Default, Debug)]
pub struct Fine {
    v: Vec<[u8; 3]>,
}
impl Fine {
    /// Grains from `at` seconds on, three numbers each.
    pub fn put(&mut self, at: f32, g: &[u8]) {
        let i = (at / GRAIN).round().max(0.) as usize;
        let n = g.len() / 3;
        if i + n > 60 * 60 * 100 {
            return;
        }
        if self.v.len() < i + n {
            self.v.resize(i + n, [NO; 3]);
        }
        for (k, c) in g.chunks_exact(3).enumerate() {
            self.v[i + k] = [c[0], c[1], c[2]];
        }
    }
    pub fn bytes(&self) -> Vec<u8> {
        self.v.concat()
    }
    pub fn from_bytes(b: &[u8]) -> Self {
        Self { v: b.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect() }
    }
    /// How many there are, known or not.
    pub fn grains(&self) -> usize {
        self.v.len()
    }
    /// How loud part `b` is in grain `i`, as power; nothing where it isn't known.
    pub fn power(&self, i: usize, b: usize) -> f32 {
        self.v.get(i).map(|v| v[b]).filter(|v| *v != NO).map_or(0., |v| 10f32.powf((v as f32 * 0.4 - 80.) / 10.))
    }
    pub fn seconds(&self) -> f32 {
        self.v.iter().filter(|c| c[0] != NO).count() as f32 * GRAIN
    }
    /// How strong part `b` is in grain `i`.
    fn amp(&self, i: i32, b: usize) -> Option<f32> {
        let v = self.v.get(usize::try_from(i).ok()?)?[b];
        (v != NO).then(|| 10f32.powf((v as f32 * 0.4 - 80.) / 20.))
    }
    fn mean(&self, a: i32, z: i32, b: usize) -> Option<f32> {
        let k: Vec<f32> = (a..z).filter_map(|i| self.amp(i, b)).collect();
        (k.len() as i32 * 10 >= (z - a) * 7).then(|| k.iter().sum::<f32>() / k.len() as f32)
    }
    fn top(&self, a: i32, z: i32, b: usize) -> f32 {
        (a..z).filter_map(|i| self.amp(i, b)).fold(0., f32::max)
    }
    /// How a stretch usually sounds: how strong each part is, and how high its kicks go.
    fn usual(&self, a: i32, z: i32) -> Option<([f32; 3], f32)> {
        let p = [self.mean(a, z, 0)?.max(1e-4), self.mean(a, z, 1)?.max(1e-4), self.mean(a, z, 2)?.max(1e-4)];
        let mut k: Vec<f32> = (a..z).step_by(45).map(|i| self.top(i, i + 45, 0)).collect();
        k.sort_by(f32::total_cmp);
        Some((p, k[(k.len() - 1) * 7 / 10].max(1e-4)))
    }
    /// Something starts at grain `i`: how suddenly.
    fn starts(&self, i: i32, p: &[f32; 3], kick: f32) -> f32 {
        let up = |b: usize, of: f32| match (self.mean(i, i + 5, b), self.mean(i - 5, i, b)) {
            (Some(a), Some(z)) => ((a - z) / of).clamp(0., 1.2),
            _ => 0.,
        };
        0.60 * up(0, kick) + 0.15 * up(1, p[1] * 1.6) + 0.25 * up(2, p[2] * 1.8)
    }
    /// The places near `a..z` where something starts, and how suddenly.
    fn starts_in(&self, a: i32, z: i32, p: &[f32; 3], kick: f32) -> Vec<(i32, f32)> {
        let s: Vec<f32> = (a - 8..z + 8).map(|i| self.starts(i, p, kick)).collect();
        (8..s.len() - 8).filter(|k| s[*k] > 0.10 && (k - 8..=k + 8).all(|j| s[j] < s[*k] || j >= *k && s[j] <= s[*k])).map(|k| (a - 8 + k as i32, s[k])).collect()
    }
    /// It drops about here: when exactly? What leads into it can be loud too (a last kick of the build, a note that slides
    /// up); the drop is the first moment where everything is there that's there from then on.
    pub fn drop(&self, about: f32) -> Option<f32> {
        let c = (about / GRAIN).round() as i32;
        let (p, kick) = self.usual(c + 150, c + 900).or_else(|| self.usual(c + 100, c + 350))?;
        let full = |a: i32, z: i32| -> Option<f32> { (0..3).map(|b| Some(PARTS[b] * (self.mean(a, z, b)? / p[b]).min(1.))).sum() };
        let best = self
            .starts_in(c - 60, c + 140, &p, kick)
            .into_iter()
            .filter_map(|(i, s)| {
                let hit = (self.top(i, i + 12, 0) / kick).min(1.);
                let far = ((i - c) as f32 * GRAIN).abs();
                Some((full(i + 1, i + 36)? - 0.55 * full(i - 46, i - 1)? + 0.40 * hit + 0.30 * s - 0.06 * far, i))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))?
            .1;
        Some(self.edge(best))
    }
    /// Someone says it's right now: what started just then, or a moment ago (a hand is a little late).
    pub fn tap(&self, now: f32) -> Option<f32> {
        let c = (now / GRAIN).round() as i32;
        let (p, kick) = self.usual(c + 60, c + 700).or_else(|| self.usual(c - 700, c))?;
        self.starts_in(c - 26, c + 16, &p, kick).into_iter().map(|(i, s)| (s - ((i - c) as f32 * GRAIN + 0.05).abs() * 1.4, i)).max_by(|a, b| a.0.total_cmp(&b.0)).map(|b| self.edge(b.1))
    }
    /// Where the start at `i` really begins.
    fn edge(&self, i: i32) -> f32 {
        let all = |i: i32| (0..3).map(|b| self.amp(i, b).unwrap_or(0.)).sum::<f32>();
        let (low, high) = ((i - 6..i).map(all).fold(f32::MAX, f32::min), (i..i + 7).map(all).fold(0., f32::max));
        let k = (i - 5..i + 6).find(|k| all(*k) > low + (high - low) * 0.30).unwrap_or(i);
        k as f32 * GRAIN
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const RATE: f64 = 44_100.;
    /// Kicks every half second, weaker ones before `drop`, with a note sliding up into it, and hats after it.
    fn song(drop: f64, slide: bool) -> Fine {
        let mut s = Sieve::new(RATE);
        let mut r = 9u32;
        let mut g = vec![];
        for i in 0..(24. * RATE) as usize {
            let t = i as f64 / RATE;
            let on = t >= drop;
            let since = (t - drop).rem_euclid(0.5);
            r = r.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (r >> 16) as f64 / 32768. - 1.;
            let kick = (std::f64::consts::TAU * (52. * since + 5. * (1. - (-since * 40.).exp()))).sin() * (-since * 9.).exp() * if on { 0.7 } else { 0.38 };
            let hat = if on { noise * (-(since - 0.25).rem_euclid(0.5) * 30.).exp() * 0.2 + noise * (-since * 200.).exp() * 0.3 } else { noise * 0.02 };
            let bass = if on || slide && t > drop - 0.42 { (std::f64::consts::TAU * 47. * t).sin() * 0.25 } else { 0. };
            let pad = [330., 440., 554.].iter().map(|f| (std::f64::consts::TAU * f * t).sin()).sum::<f64>() * 0.05;
            if let Some(c) = s.push(kick + hat + bass + pad) {
                g.extend(c);
            }
        }
        let mut f = Fine::default();
        f.put(0., &g);
        f
    }
    #[test]
    fn the_first_real_kick() {
        for (at, slide) in [(10.07, false), (11.333, true), (9.5, true)] {
            let f = song(at, slide);
            for about in [at - 0.52, at - 0.4, at, at + 0.2] {
                let d = f.drop(about as f32).unwrap();
                assert!((d - at as f32).abs() < 0.025, "{d} should be {at}, asked about {about} ({slide})");
            }
            let d = f.tap(at as f32 + 0.11).unwrap();
            assert!((d - at as f32).abs() < 0.025, "tapped: {d} should be {at}");
        }
    }
    #[test]
    fn kept_and_read_again() {
        let f = song(10., true);
        let g = Fine::from_bytes(&f.bytes());
        assert!((g.seconds() - 24.).abs() < 0.05 && g.drop(10.) == f.drop(10.));
        assert_eq!(Fine::default().drop(3.), None);
    }
}
