//! Turns the singer down. Voices are mixed into the middle, the same on both sides, so whatever two channels share
//! between a kick drum and a cymbal is taken away, and what makes them different stays.

use crate::space::Fft;
use std::collections::VecDeque;

const N: usize = 2048;
const HOP: usize = N / 4;
const JOIN: usize = 400;

pub struct Hush {
    rate: f32,
    fft: Fft,
    window: Vec<f32>,
    /// how much of each frequency a voice may own, 0..1
    range: Vec<f32>,
    /// how alike the sides were a moment ago, so it doesn't chirp
    alike: Vec<f32>,
    /// what came in lately, whether it's used or not: starting has to continue from somewhere
    seen: VecDeque<[f32; 2]>,
    new: usize,
    sum: [Vec<f32>; 2],
    out: VecDeque<[f32; 2]>,
    on: bool,
    /// samples left of blending in
    join: usize,
    want: f32,
    much: f32,
}
impl Hush {
    pub fn new(rate: f32) -> Self {
        let step = |x: f32, a: f32, b: f32| { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) };
        Self {
            rate,
            fft: Fft::new(N),
            window: (0..N).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos()).collect(),
            range: (0..=N / 2).map(|k| { let hz = k as f32 * rate / N as f32; step(hz, 90., 170.) * (1. - 0.6 * step(hz, 7500., 13000.)) }).collect(),
            alike: vec![0.; N / 2 + 1],
            seen: VecDeque::from(vec![[0.; 2]; N]),
            new: 0,
            sum: [vec![0.; N], vec![0.; N]],
            out: VecDeque::new(),
            on: false,
            join: 0,
            want: 0.,
            much: 0.,
        }
    }
    /// 0: the singer as they are, 1: gone, as far as that goes.
    pub fn set(&mut self, down: f32) {
        self.want = down.clamp(0., 1.);
    }
    /// How late the sound comes out, in seconds.
    pub fn late(&self) -> f32 {
        if self.on { N as f32 / self.rate } else { 0. }
    }
    pub fn run(&mut self, s: &mut [f64]) {
        if !self.on && self.want > 0. {
            // it needs a moment of song to look at: go over the last bit again rather than fall silent
            self.on = true;
            self.new = 0;
            self.out.clear();
            self.join = JOIN;
            self.sum.iter_mut().for_each(|c| c.fill(0.));
            self.much = 0.;
            // what the first windows only half cover is filled from the same past
            let past: Vec<[f32; 2]> = self.seen.iter().copied().collect();
            for back in (1..4).rev() {
                let mut f = vec![[0f32; 2]; N];
                f[back * HOP..].copy_from_slice(&past[..N - back * HOP]);
                self.add(&f);
                self.shift();
            }
            self.add(&past);
            self.give();
        }
        for f in s.chunks_exact_mut(2) {
            self.seen.pop_front();
            self.seen.push_back([f[0] as f32, f[1] as f32]);
            if !self.on {
                continue;
            }
            self.new += 1;
            if self.new == HOP {
                self.new = 0;
                self.much += (self.want - self.much) * 0.25;
                if (self.want - self.much).abs() < 0.002 {
                    self.much = self.want;
                }
                let now: Vec<[f32; 2]> = self.seen.iter().copied().collect();
                self.add(&now);
                self.give();
            }
            let o = self.out.pop_front().unwrap_or([0.; 2]);
            // from what was playing into the same a moment ago, without a click
            let t = 1. - self.join as f64 / JOIN as f64;
            self.join = self.join.saturating_sub(1);
            (f[0], f[1]) = (f[0] * (1. - t) + o[0] as f64 * t, f[1] * (1. - t) + o[1] as f64 * t);
        }
    }
    /// The oldest part of the sum has everything in it now.
    fn give(&mut self) {
        for i in 0..HOP {
            self.out.push_back([self.sum[0][i], self.sum[1][i]]);
        }
        self.shift();
    }
    fn shift(&mut self) {
        for c in &mut self.sum {
            c.copy_within(HOP.., 0);
            c[N - HOP..].fill(0.);
        }
    }
    fn add(&mut self, x: &[[f32; 2]]) {
        // both sides in one go: left as the real part, right as the imaginary one
        let mut re: Vec<f32> = x.iter().zip(&self.window).map(|(f, w)| f[0] * w).collect();
        let mut im: Vec<f32> = x.iter().zip(&self.window).map(|(f, w)| f[1] * w).collect();
        self.fft.run(&mut re, &mut im);
        for k in 1..N / 2 {
            let j = N - k;
            let (l, r) = (((re[k] + re[j]) * 0.5, (im[k] - im[j]) * 0.5), ((im[k] + im[j]) * 0.5, (re[j] - re[k]) * 0.5));
            let (sum, dif) = ((l.0 + r.0, l.1 + r.1), (l.0 - r.0, l.1 - r.1));
            let (a, b) = (sum.0 * sum.0 + sum.1 * sum.1, dif.0 * dif.0 + dif.1 * dif.1);
            let same = if a > 1e-12 { (0.5 - 0.5 * (b / a).sqrt()).max(0.) } else { 0. };
            let was = &mut self.alike[k];
            *was += (same - *was) * 0.6;
            let g = *was * self.much * self.range[k];
            let c = (sum.0 * g, sum.1 * g);
            // the shared part times (1 + i): the same thing off the left and off the right
            re[k] -= c.0 - c.1;
            im[k] -= c.0 + c.1;
            re[j] -= c.0 + c.1;
            im[j] -= c.0 - c.1;
        }
        self.fft.back(&mut re, &mut im);
        for i in 0..N {
            let w = self.window[i] / 1.5;
            self.sum[0][i] += re[i] * w;
            self.sum[1][i] += im[i] * w;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn part(s: &[f64], ch: usize, hz: f64) -> f64 {
        let n = s.len() / 2;
        let (mut a, mut b) = (0., 0.);
        for i in 0..n {
            let t = std::f64::consts::TAU * hz * i as f64 / 44100.;
            a += s[i * 2 + ch] * t.cos();
            b += s[i * 2 + ch] * t.sin();
        }
        2. * (a * a + b * b).sqrt() / n as f64
    }
    fn song(n: usize) -> Vec<f64> {
        (0..n)
            .flat_map(|i| {
                let t = |hz: f64| (std::f64::consts::TAU * hz * i as f64 / 44100.).sin() * 0.2;
                let mid = t(1000.) + t(50.);
                [mid + t(700.), mid + t(2300.)]
            })
            .collect()
    }
    #[test]
    fn the_middle_goes_and_the_rest_stays() {
        let mut h = Hush::new(44100.);
        h.set(1.);
        let mut s = song(44100 * 2);
        s.chunks_mut(882).for_each(|c| h.run(c));
        let end = &s[44100 * 2..];
        assert!(part(end, 0, 1000.) < 0.02, "voice {}", part(end, 0, 1000.));
        for (ch, hz) in [(0, 700.), (1, 2300.), (0, 50.), (1, 50.)] {
            let p = part(end, ch, hz);
            assert!((0.17..0.22).contains(&p), "{hz}: {p}");
        }
    }
    #[test]
    fn untouched_until_asked_and_whole_when_turned_back() {
        let mut h = Hush::new(44100.);
        let was = song(20000);
        let mut s = was.clone();
        h.run(&mut s);
        assert_eq!(s, was);
        assert_eq!(h.late(), 0.);
        let was = song(100000);
        let mut s = was.clone();
        h.set(0.5);
        h.run(&mut s[..60000]);
        h.set(0.);
        h.run(&mut s[60000..]);
        // later by one window, and otherwise the same
        let off = s[120000..].iter().zip(&was[120000 - 2 * N..]).map(|(a, b)| (a - b).abs()).fold(0., f64::max);
        assert!(off < 1e-3, "{off}");
    }
    #[test]
    fn starting_makes_no_hole() {
        let mut h = Hush::new(44100.);
        let mut s = song(40000);
        h.run(&mut s[..40000]);
        h.set(0.01);
        h.run(&mut s[40000..]);
        let bend = s.chunks_exact(2).map(|f| f[0]).collect::<Vec<_>>().windows(2).map(|w| (w[1] - w[0]).abs()).fold(0., f64::max);
        assert!(bend < 0.09, "a click: {bend}");
        let quiet = s.chunks(400).map(|c| c.iter().fold(0f64, |m, v| m.max(v.abs()))).fold(1., f64::min);
        assert!(quiet > 0.2, "{quiet}");
    }
}
