//! Is somebody drumming? A drum starts everywhere at once: a kick deep down with a click on top, a snare or a clap in
//! the middle and all the way up. A voice, a piano or a pad starts on its own notes only.

use crate::sound::SPEC;

#[derive(Clone, Debug, Default)]
pub struct Drums {
    /// the last few looks, newest first, and how long ago the newest was
    was: Vec<[f32; SPEC]>,
    due: f32,
    rest: f32,
    /// how big the hits have been lately
    usual: f32,
}
const LOOK: f32 = 0.016;

impl Drums {
    /// `spec` is how loud every band is, 0..1 (that's 58 dB). True when a drum was just hit.
    pub fn hear(&mut self, spec: &[f32; SPEC], dt: f32) -> bool {
        self.rest += dt;
        self.due += dt;
        self.usual *= (-dt * 0.12).exp();
        if self.due < LOOK * 0.8 {
            return false;
        }
        self.due = 0.;
        let mut hit = false;
        if self.was.len() >= 4 {
            // how much louder than it was at its quietest, a moment ago
            let up: [f32; SPEC] = std::array::from_fn(|i| spec[i] - self.was.iter().take(4).map(|w| w[i]).fold(1., f32::min));
            let over = |r: std::ops::Range<usize>, by: f32| { let n = r.len(); r.filter(|i| up[*i] > by && spec[*i] > 0.10).count() as f32 / n as f32 };
            let mean = |r: std::ops::Range<usize>| { let n = r.len(); r.map(|i| up[i].max(0.)).sum::<f32>() / n as f32 };
            let kick = over(0..6, 0.09) > 0.6 && over(8..32, 0.05) > 0.34;
            let snare = over(12..32, 0.075) > 0.66 && over(8..16, 0.06) > 0.5;
            let size = if kick { mean(0..6) + mean(8..32) } else if snare { mean(8..32) * 1.6 } else { 0. };
            if size > 0.12 && size > self.usual * 0.42 && self.rest > 0.11 {
                self.usual = self.usual.max(size);
                self.rest = 0.;
                hit = true;
            }
        }
        self.was.insert(0, *spec);
        self.was.truncate(5);
        hit
    }
}

/// Whether the drums are playing, beat by beat: they start with the second hit that falls on a beat, and they've stopped
/// when two beats went by without one.
#[derive(Clone, Debug, Default)]
pub struct Playing {
    /// one bit for every beat, the newest lowest
    beats: u32,
    near: bool,
    judged: bool,
    pub on: bool,
}
impl Playing {
    /// A drum was hit; `phase` is where in the beat that was.
    pub fn hit(&mut self, phase: f32) {
        if phase > 0.80 || phase < 0.22 {
            self.near = true;
        }
    }
    /// The beat goes by.
    pub fn step(&mut self, phase: f32) {
        // a beat is over once what belongs to it has had time to come
        if phase < 0.25 {
            self.judged = false;
        } else if !self.judged && phase < 0.8 {
            self.judged = true;
            self.beats = self.beats << 1 | std::mem::take(&mut self.near) as u32;
            let of = |n: u32| (self.beats & ((1 << n) - 1)).count_ones();
            self.on = if self.on { of(3) > 0 && of(8) > 2 || of(2) > 0 } else { of(4) >= 2 && of(8) >= 3 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::Ear;
    /// Two bars each of: a held chord, drums under it, the chord alone again. When did it think there were drums?
    #[test]
    fn hears_drums_and_not_the_rest() {
        let (rate, beat) = (44_100., 0.5);
        let mut r = 7u32;
        let mut s = vec![];
        for i in 0..(24. * rate) as usize {
            let t = i as f64 / rate;
            let at = (t / beat).floor();
            let since = t - at * beat;
            // a chord that's struck again every beat, softly: loud on its own notes, nothing anywhere else
            let chord = [220., 277.2, 329.6, 440.].iter().map(|f| (std::f64::consts::TAU * f * t).sin()).sum::<f64>() * 0.05 * (0.35 + 0.65 * (since * 14.).min(1.) * (-since * 2.).exp());
            r = r.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (r >> 16) as f64 / 32768. - 1.;
            let drum = if (8. ..16.).contains(&t) {
                if at as i32 % 2 == 0 { (std::f64::consts::TAU * (50. * since + 6. * (1. - (-since * 30.).exp()))).sin() * (-since * 9.).exp() * 0.7 + noise * (-since * 300.).exp() * 0.3 } else { noise * (-since * 16.).exp() * 0.35 + (std::f64::consts::TAU * 190. * since).sin() * (-since * 20.).exp() * 0.3 }
            } else { 0. };
            s.extend([chord + drum; 2]);
        }
        let (mut d, mut p, mut n, mut heard) = (Drums::default(), Playing::default(), 0, vec![]);
        Ear::new(rate as f32).listen(&s, 1., |_, h| {
            let t = n as f32 / 60.;
            n += 1;
            let phase = (t / beat as f32).fract();
            if d.hear(&h.spec, 1. / 60.) {
                p.hit(phase);
            }
            p.step(phase);
            heard.push((t, p.on));
        });
        let on = |a: f32, b: f32| { let x: Vec<_> = heard.iter().filter(|h| h.0 > a && h.0 < b).collect(); x.iter().filter(|h| h.1).count() as f32 / x.len() as f32 };
        assert!(on(0.5, 8.) == 0. && on(10., 15.9) == 1. && on(17.6, 24.) == 0., "{} {} {}", on(0.5, 8.), on(10., 15.9), on(17.6, 24.));
    }
}
