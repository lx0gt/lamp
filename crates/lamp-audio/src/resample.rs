//! From one sample rate to another, properly: every new sample is worked out from the ones around it with a windowed sinc,
//! so nothing folds back into what you hear.

pub struct Resample {
    /// up by, down by
    up: usize,
    down: usize,
    /// one row of weights for each place between two samples
    taps: usize,
    weights: Vec<f32>,
    /// what came last, stereo, and where the next one falls between them
    past: Vec<[f32; 2]>,
    phase: usize,
}
fn common(a: usize, b: usize) -> usize {
    if b == 0 { a } else { common(b, a % b) }
}
impl Resample {
    pub fn new(from: u32, to: u32) -> Self {
        let g = common(from as usize, to as usize).max(1);
        let (up, down) = (to as usize / g, from as usize / g);
        if up == down {
            return Self { up: 1, down: 1, taps: 0, weights: vec![], past: vec![], phase: 0 };
        }
        // going down, the filter gets longer by as much as the band gets narrower
        let cut = (up as f64 / down as f64).min(1.) * 0.955;
        let taps = ((48. / cut).ceil() as usize + 1) & !1;
        let mut weights = vec![0f32; up * taps];
        for p in 0..up {
            let row = &mut weights[p * taps..(p + 1) * taps];
            let mut sum = 0.;
            for (k, w) in row.iter_mut().enumerate() {
                let x = k as f64 - (taps / 2 - 1) as f64 - p as f64 / up as f64;
                let t = x / (taps / 2) as f64;
                // Blackman-Harris: quiet by 90 dB outside
                let a = std::f64::consts::PI * (t + 1.);
                let win = if t.abs() >= 1. { 0. } else { 0.35875 - 0.48829 * a.cos() + 0.14128 * (2. * a).cos() - 0.01168 * (3. * a).cos() };
                let s = std::f64::consts::PI * x * cut;
                let v = if s.abs() < 1e-9 { cut } else { cut * s.sin() / s } * win;
                *w = v as f32;
                sum += v;
            }
            row.iter_mut().for_each(|w| *w /= sum as f32);
        }
        Self { up, down, taps, weights, past: vec![[0.; 2]; taps - 1], phase: 0 }
    }
    pub fn run(&mut self, new: &[[f32; 2]], out: &mut Vec<[f32; 2]>) {
        if self.taps == 0 {
            out.extend_from_slice(new);
            return;
        }
        self.past.extend_from_slice(new);
        let mut at = 0;
        while at + self.taps <= self.past.len() {
            let w = &self.weights[self.phase * self.taps..][..self.taps];
            let (mut l, mut r) = (0f32, 0f32);
            for (w, s) in w.iter().zip(&self.past[at..at + self.taps]) {
                l += w * s[0];
                r += w * s[1];
            }
            out.push([l, r]);
            self.phase += self.down;
            at += self.phase / self.up;
            self.phase %= self.up;
        }
        self.past.drain(..at.min(self.past.len()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(hz: f64, rate: f64, n: usize) -> Vec<[f32; 2]> {
        (0..n).map(|i| [(i as f64 * hz / rate * std::f64::consts::TAU).sin() as f32 * 0.5; 2]).collect()
    }
    fn loud(s: &[[f32; 2]]) -> f64 {
        (s.iter().map(|s| (s[0] as f64).powi(2)).sum::<f64>() / s.len() as f64).sqrt()
    }
    #[test]
    fn keeps_the_tone_and_only_the_tone() {
        for (from, to) in [(44_100u32, 48_000u32), (48_000, 44_100), (96_000, 44_100), (22_050, 48_000), (192_000, 44_100)] {
            let mut r = Resample::new(from, to);
            let mut out = vec![];
            for part in tone(1000., from as f64, from as usize * 2).chunks(1111) {
                r.run(part, &mut out);
            }
            assert!((out.len() as i64 - to as i64 * 2).abs() < 200, "{from}->{to}: {}", out.len());
            // take away the same tone at the new rate, wherever it starts: what's left is what was added
            let s = &out[4000..4000 + to as usize];
            let (mut a, mut b) = (0f64, 0f64);
            for (i, v) in s.iter().enumerate() {
                let p = i as f64 * 1000. / to as f64 * std::f64::consts::TAU;
                a += v[0] as f64 * p.sin();
                b += v[0] as f64 * p.cos();
            }
            let (a, b) = (a * 2. / s.len() as f64, b * 2. / s.len() as f64);
            let rest: Vec<[f32; 2]> = s.iter().enumerate().map(|(i, v)| { let p = i as f64 * 1000. / to as f64 * std::f64::consts::TAU; [(v[0] as f64 - a * p.sin() - b * p.cos()) as f32; 2] }).collect();
            assert!((a.hypot(b) - 0.5).abs() < 0.002, "{from}->{to}: {}", a.hypot(b));
            assert!(loud(&rest) < 2e-5, "{from}->{to}: {}", loud(&rest));
        }
        // what the new rate has no room for is gone, not folded back
        let (mut r, mut out) = (Resample::new(96_000, 44_100), vec![]);
        r.run(&tone(30_000., 96_000., 96_000), &mut out);
        assert!(loud(&out[2000..]) < 3e-5, "{}", loud(&out[2000..]));
    }
}
