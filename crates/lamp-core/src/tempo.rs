//! Taps its foot to the music: works out how fast a song goes and where its beats fall, from everything that starts
//! in it over the last seconds, not from single thumps. And knows which parts of a song are its big ones.

use crate::shape::{plain, thirds, weight};

/// Steps a second everything is counted in.
const HZ: f32 = 100.;
const LONG: usize = 900;
/// The sound is looked at through a window: what's heard now happened this long ago.
const LATE: f32 = 0.030;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beat {
    pub bpm: f32,
    /// where in the beat the music is now, 0..1
    pub phase: f32,
    /// how sure that is, 0..1
    pub sure: f32,
    /// how much is being hit right now, against the busiest this song has been: near 0, nobody is drumming
    pub hits: f32,
}

#[derive(Clone)]
pub struct Tempo {
    was: Vec<f32>,
    /// what started, all of it and only the low end: a ring with the newest at `at`
    all: Vec<f32>,
    low: Vec<f32>,
    at: usize,
    seen: usize,
    owe: f32,
    held: [f32; 2],
    mean: [f32; 2],
    since: f32,
    /// steps in a beat
    period: f32,
    phase: f32,
    sure: f32,
    rival: (f32, u32),
    /// how much has spoken for the off-beat being the beat
    doubt: f32,
    /// how much starts, over the last second and a half, and the most that has been
    busy: f32,
    most: f32,
}
impl Default for Tempo {
    fn default() -> Self {
        Self { was: vec![], all: vec![0.; LONG], low: vec![0.; LONG], at: 0, seen: 0, owe: 0., held: [0.; 2], mean: [0.; 2], since: 0., period: 50., phase: 0., sure: 0., rival: (0., 0), doubt: 0., busy: 0., most: 0. }
    }
}
fn back(r: &[f32], at: usize, k: f32) -> f32 {
    // `k` steps ago, between two of them if need be
    if k < 0. || k as usize + 2 >= LONG {
        return 0.;
    }
    let (i, f) = (k as usize, k.fract());
    let g = |i: usize| r[(at + LONG - i) % LONG];
    g(i) * (1. - f) + g(i + 1) * f
}
impl Tempo {
    /// `bands`: how loud each part of the sound is, deep to high, 0..1. `dt`: seconds since the last time.
    pub fn hear(&mut self, bands: &[f32], dt: f32) -> Beat {
        if self.was.len() != bands.len() {
            self.was = bands.to_vec();
        }
        let n = bands.len();
        let mut new = [0f32; 2];
        for (k, (b, w)) in bands.iter().zip(&mut self.was).enumerate() {
            let up = (b - *w).max(0.);
            let deep = k < n / 5;
            new[0] += up * if deep { 2.2 } else if k > n * 3 / 5 { 0.9 } else { 0.7 };
            new[1] += if deep { up } else { 0. };
            *w = *b;
        }
        for k in 0..2 {
            self.held[k] += new[k];
        }
        let dt = dt.clamp(0.0005, 0.25);
        self.busy += (new[0] / dt - self.busy) * (1. - (-dt / 0.7).exp());
        self.most = (self.most * (-dt / 90.).exp()).max(self.busy);
        self.owe += dt * HZ;
        let steps = self.owe as usize;
        if steps > 0 {
            self.owe -= steps as f32;
            for _ in 0..steps {
                self.at = (self.at + 1) % LONG;
                for (k, r) in [&mut self.all, &mut self.low].into_iter().enumerate() {
                    let v = self.held[k] / steps as f32;
                    self.mean[k] += (v - self.mean[k]) * 0.012;
                    // against what usually starts here: quiet songs count as much, and one crash doesn't drown the rest
                    r[self.at] = ((v / (self.mean[k] + 1e-3)).min(9.) - 1.).max(0.);
                }
            }
            self.held = [0.; 2];
            self.seen = (self.seen + steps).min(LONG);
            self.phase += steps as f32 / self.period;
        }
        self.since += dt;
        if self.since > 0.20 && self.seen > 220 {
            self.since = 0.;
            self.look();
        }
        self.phase = self.phase.rem_euclid(1.);
        Beat { bpm: 60. * HZ / self.period, phase: (self.phase + LATE * HZ / self.period).fract(), sure: self.sure, hits: (self.busy / self.most.max(6.)).min(1.) }
    }
    fn look(&mut self) {
        let n = self.seen.min(LONG - 4);
        // smoothed a little, so a beat may come a few hundredths early or late
        let soft: Vec<f32> = (0..n).map(|i| { let g = |d: i32| back(&self.all, self.at, (i as i32 + d).max(0) as f32); 0.12 * (g(-2) + g(2)) + 0.23 * (g(-1) + g(1)) + 0.30 * g(0) }).collect();
        let mid = soft.iter().sum::<f32>() / n as f32;
        let ac = |lag: f32| {
            let (l, f) = (lag as usize, lag.fract());
            if l + 1 >= n * 3 / 4 {
                return 0.;
            }
            let m = n - l - 1;
            (0..m).step_by(1).map(|i| (soft[i] - mid) * ((soft[i + l] - mid) * (1. - f) + (soft[i + l + 1] - mid) * f)).sum::<f32>() / m as f32
        };
        let zero = ac(0.).max(1e-6);
        let whole: Vec<f32> = (0..n * 3 / 4).map(|l| ac(l as f32) / zero).collect();
        let at = |lag: f32| { let l = lag as usize; if l + 1 >= whole.len() { 0. } else { whole[l] * (1. - lag.fract()) + whole[l + 1] * lag.fract() } };
        // 62 to 185 beats a minute; the same tempo has to fit two, three, four and eight beats later as well
        let judge = |p: f32| {
            let fit = at(p) + 0.9 * at(2. * p) + 0.5 * at(3. * p) + 0.9 * at(4. * p) + 0.45 * at(8. * p) - 0.35 * at(1.5 * p).max(0.);
            let taste = (-0.5 * ((p / 50.).log2() / 0.85).powi(2)).exp();
            fit * taste
        };
        let mut best = (0., self.period);
        let mut p = HZ * 60. / 185.;
        while p < HZ * 60. / 62. {
            // what we have is given up only for something clearly better
            let s = judge(p) * if (p / self.period).ln().abs() < 0.04 { 1.15 } else { 1. };
            if s > best.0 {
                best = (s, p);
            }
            p += 0.1;
        }
        let near = (best.1 / self.period).ln().abs() < 0.05;
        if near {
            self.period += (best.1 - self.period) * 0.35;
            self.rival.1 = 0;
        } else {
            let same = (best.1 / self.rival.0.max(1.)).ln().abs() < 0.05;
            self.rival = (best.1, if same { self.rival.1 + 1 } else { 1 });
            // it has to stay the better one for a second, or less while there's nothing yet
            if self.rival.1 >= if self.sure < 0.25 { 2 } else { 6 } {
                self.period = best.1;
                self.rival.1 = 0;
                self.sure *= 0.5;
            }
        }
        // where the beats are: lay a comb over the last seconds and slide it until most of what starts falls on its teeth
        let p = self.period;
        let teeth = ((n as f32 / p) as usize).min(10);
        let score = |ph: f32| {
            (0..teeth).map(|m| {
                let k = ph * p + m as f32 * p;
                let g = |r: &Vec<f32>| 0.5 * back(r, self.at, k) + 0.25 * (back(r, self.at, (k - 1.2).max(0.)) + back(r, self.at, k + 1.2));
                (g(&self.all) + 1.1 * g(&self.low)) * 0.88f32.powi(m as i32)
            }).sum::<f32>()
        };
        let count = 48;
        let all: Vec<f32> = (0..count).map(|i| score(i as f32 / count as f32)).collect();
        let mean = all.iter().sum::<f32>() / count as f32;
        let now = self.phase.rem_euclid(1.);
        let far = |a: f32, b: f32| { let d = (a - b).rem_euclid(1.); d.min(1. - d) };
        let peak = |near: bool| all.iter().copied().enumerate().filter(|(i, _)| (far(*i as f32 / count as f32, now) < 0.2) == near).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let (here, there) = (peak(true), peak(false));
        // a bass in even eighths makes the beat and the off-beat look alike, so it only moves over once
        // enough has spoken for that; at the start of a song it's free to
        let gain = (there.1 / here.1.max(1e-4)).min(1.7) - 1.1;
        self.doubt = if gain > 0. { self.doubt + gain } else { self.doubt * 0.7 };
        let (i, top) = if there.1 > here.1 && (self.sure < 0.35 || self.doubt > 0.9) { self.doubt = 0.; there } else { here };
        let (l, r) = (all[(i + count - 1) % count], all[(i + 1) % count]);
        let c = all[i];
        let bend = l - 2. * c + r;
        let to = (i as f32 + if bend < -1e-6 { 0.5 * (l - r) / bend } else { 0. }) / count as f32;
        let mut d = (to - now).rem_euclid(1.);
        if d > 0.5 {
            d -= 1.;
        }
        let clear = ((top / mean.max(1e-4) - 1.25) / 1.4).clamp(0., 1.) * (best.0 / 0.9).clamp(0., 1.).sqrt();
        self.phase = now + d * if d.abs() > 0.2 { 0.8 } else { 0.4 };
        self.sure += (clear - self.sure) * if clear > self.sure { 0.25 } else { 0.10 };
    }
}

/// How big the music is right now, against the rest of the same song: 0 its quietest, 1 its loudest.
#[derive(Clone)]
pub struct Size {
    /// how long it has been at each loudness so far
    past: [f32; 64],
    quick: f32,
    now: f32,
    /// the loudest it has been for a while: slow to rise, slower to fall
    top: f32,
    /// how far it is over that now: a drop, whatever the song did before
    pub lift: f32,
    secs: f32,
}
impl Default for Size {
    fn default() -> Self {
        Self { past: [0.; 64], quick: 0., now: 0., top: 0., lift: 0., secs: 0. }
    }
}
impl Size {
    pub fn hear(&mut self, bands: &[f32], dt: f32) -> f32 {
        let now = if bands.len() < 10 { 0. } else { weight(thirds(bands)) };
        let f = |k: f32| 1. - (-dt * k).exp();
        self.quick += (now - self.quick) * f(if self.secs < 1. { 6. } else { 2.2 });
        self.now += (now - self.now) * f(4.);
        self.lift = if self.secs > 6. { (self.now - self.top).max(0.) } else { 0. };
        self.top += (self.now - self.top) * f(if self.now > self.top { 0.6 } else { 0.05 });
        if now < 0.02 {
            return 0.;
        }
        self.secs += dt;
        let at = (self.quick * 64.).clamp(0., 63.);
        for p in &mut self.past {
            *p *= (-dt / 150.).exp();
        }
        self.past[at as usize] += dt;
        let all: f32 = self.past.iter().sum::<f32>().max(1e-3);
        // the loudness it has been at, without the odd ends
        let edge = |q: f32| { let mut s = 0.; self.past.iter().position(|p| { s += p; s >= all * q }).unwrap_or(63) as f32 / 64. };
        let (lo, hi) = (edge(0.06), edge(0.94));
        let span = (hi - lo).max(1e-3);
        let place = ((self.quick - lo) / span.max(0.05)).clamp(0., 1.);
        // while the song has hardly begun, or never changes, it's only how loud it is; and what's thin on its own is
        // never huge, even if it's the most this song has had so far
        let p = plain(self.quick);
        let own = ((self.secs - 6.) / 14.).clamp(0., 1.) * ((span - 0.03) / 0.09).clamp(0., 1.);
        (p * (1. - 0.6 * own) + place * 0.6 * own).min(p + 0.20)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A drummer: kick on one and three, snare on two and four, hats between, a bass that comes in off the beat.
    fn drums(bpm: f32, t: f32, wobble: f32) -> Vec<f32> {
        let b = t * bpm / 60.;
        let hit = |every: f32, from: f32, fast: f32| { let x = (b - from + wobble * (b * 1.7).sin()).rem_euclid(every); (-x * 60. / bpm * fast).exp() };
        (0..32).map(|k| match k {
            0..=5 => 0.25 + 0.55 * hit(2., 0., 9.) + 0.35 * hit(4., 2.5, 7.) + 0.22 * hit(4., 1.75, 7.),
            6..=18 => 0.30 + 0.45 * hit(2., 1., 12.),
            _ => 0.20 + 0.40 * hit(0.5, 0., 30.) + 0.30 * hit(2., 1., 12.),
        }).collect()
    }
    #[test]
    fn finds_the_beat_even_with_a_busy_bass() {
        for bpm in [72., 85., 98., 104., 120., 128., 140., 150.] {
            let mut t = Tempo::default();
            let (mut worst, mut b) = (0f32, Beat::default());
            for i in 0..60 * 25 {
                let s = i as f32 / 60.;
                b = t.hear(&drums(bpm, s, 0.02), 1. / 60.);
                if i > 60 * 12 {
                    let want = ((s + LATE) * bpm / 60.).fract();
                    let times = (b.bpm / bpm).log2().round().exp2();
                    if times == 1. {
                        let d = (b.phase - want).rem_euclid(1.);
                        worst = worst.max(d.min(1. - d) * 60. / bpm);
                    }
                }
            }
            let ratio = b.bpm / bpm;
            assert!([0.5, 1., 2.].iter().any(|r| (ratio / r - 1.).abs() < 0.015), "{bpm} heard as {}", b.bpm);
            assert!(worst < 0.055, "{bpm}: {:.0} ms off", worst * 1000.);
            assert!(b.sure > 0.35, "{bpm}: {b:?}");
        }
    }
    #[test]
    fn knows_the_big_parts_of_a_song() {
        let mut z = Size::default();
        let mut got = [0f32; 3];
        for i in 0..60 * 90 {
            let t = i as f32 / 60.;
            // verse, chorus, verse
            let v = if (40.0..60.).contains(&t) { 0.55 } else { 0.27 } + 0.02 * (t * 9.).sin();
            let s = z.hear(&[v; 32], 1. / 60.);
            for (k, at) in [35., 55., 80.].into_iter().enumerate() {
                if (t - at).abs() < 0.01 {
                    got[k] = s;
                }
            }
        }
        assert!(got[1] > 0.75 && got[0] < 0.6 && got[2] < 0.4, "{got:?}");
    }
    #[test]
    fn a_drop_is_felt_once_and_at_once() {
        let mut z = Size::default();
        let (mut first, mut early) = (0f32, 0f32);
        for i in 0..60 * 40 {
            let t = i as f32 / 60.;
            let v = if t < 30. { 0.42 } else { 0.56 } + 0.03 * (-(t * 2.).fract() * 5.).exp();
            z.hear(&[v; 32], 1. / 60.);
            if t < 30. && t > 7. {
                early = early.max(z.lift);
            } else if z.lift > 0.085 && first == 0. {
                first = t - 30.;
            }
        }
        assert!(early < 0.05 && first > 0. && first < 0.5, "{early} {first}");
    }
}
