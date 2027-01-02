//! The room, heard through a microphone while it happens: the beat, how big it is, what's being hit. For songs nobody
//! knows yet, and to put right what was only guessed.

use lamp_core::{shape::thirds, tempo};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now {
    pub bpm: f32,
    pub phase: f32,
    pub sure: f32,
    pub size: f32,
    /// it just got a lot bigger
    pub lift: f32,
    /// lows and highs, against how they usually are: 1 is normal
    pub low: f32,
    pub high: f32,
    /// there's music at all
    pub on: bool,
}

#[derive(Default)]
pub struct Ears {
    tempo: tempo::Tempo,
    size: tempo::Size,
    slow: [f32; 2],
    quiet: f32,
    last: Option<f32>,
    now: Now,
    /// beats so far, so a bar has four of them
    count: f32,
}
impl Ears {
    pub fn hear(&mut self, at: f32, spec: &[f32; 32]) {
        let dt = self.last.map_or(1. / 60., |l| at - l);
        self.last = Some(at);
        if !(0.0..0.5).contains(&dt) {
            // the song jumped: what was heard before still says how fast it is
            return;
        }
        let b = self.tempo.hear(spec, dt);
        let t = thirds(spec);
        let was = self.now.phase;
        let mut rel = [0.; 2];
        for (k, v) in [t[0], t[2]].into_iter().enumerate() {
            let s = &mut self.slow[k];
            *s += (v - *s) * if *s == 0. { 1. } else { 1. - (-dt / 3.).exp() };
            rel[k] = if v < 0.01 { 0. } else { (v / s.max(0.02)).min(3.) };
        }
        self.quiet = if spec.iter().sum::<f32>() < 1.2 { self.quiet + dt } else { 0. };
        let size = self.size.hear(spec, dt);
        self.now = Now { bpm: b.bpm, phase: b.phase, sure: b.sure, size, lift: self.size.lift, low: rel[0], high: rel[1], on: self.quiet < 1.5 };
        let step = (b.phase - was + 0.5).rem_euclid(1.) - 0.5;
        self.count += step.max(0.);
    }
    pub fn now(&self) -> Now {
        self.now
    }
    /// How many beats there have been: whole numbers fall on them.
    pub fn beat(&self) -> f32 {
        let n = (self.count - self.now.phase).round();
        n + self.now.phase
    }
}
