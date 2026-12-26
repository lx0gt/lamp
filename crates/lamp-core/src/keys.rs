//! The song on a keyboard with lights, and on what lies around it: its bands on the keys, a pulse on every beat, the keys
//! filling up while it builds, dark for a breath, and white when it drops. What's worn or lies beside it gets one colour each.

use crate::shape::Plan;
use crate::sound::Heard;

pub const ROWS: usize = 6;
pub const COLS: usize = 22;
/// Mouse, headset, mat, everything else.
pub const REST: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// red, green, blue; the top row first
    pub keys: [[u8; 3]; ROWS * COLS],
    pub rest: [[u8; 3]; REST],
}
impl Default for Frame {
    fn default() -> Self {
        Self { keys: [[0; 3]; ROWS * COLS], rest: [[0; 3]; REST] }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Keys {
    tall: [f32; COLS],
    /// the beat just now, 1 and fading; how loud it is, slowly
    pulse: f32,
    loud: f32,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// A cover's colour as a lamp shows it: strong, however pale it is on paper.
fn strong(c: u32) -> [f32; 3] {
    let v = [16, 8, 0].map(|s| (((c >> s) & 0xff) as f32 / 255.).powf(2.2));
    let low = v.iter().copied().fold(1., f32::min) * 0.92;
    let top = v.iter().map(|v| v - low).fold(0.02, f32::max);
    v.map(|v| (v - low) / top)
}
fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

impl Keys {
    /// `t`: seconds into the song, as it's heard; `rate`: how fast it's played.
    pub fn step(&mut self, dt: f32, h: &Heard, t: f32, rate: f32, plan: &Plan, colours: [u32; 3]) -> Frame {
        let f = |k: f32| 1. - (-dt * k).exp();
        for (c, tall) in self.tall.iter_mut().enumerate() {
            let x = c as f32 / (COLS - 1) as f32 * (h.spec.len() - 1) as f32;
            let i = x as usize;
            let v = h.spec[i] * (1. - x.fract()) + h.spec[(i + 1).min(h.spec.len() - 1)] * x.fract();
            *tall += (v - *tall) * f(if v > *tall { 40. } else { 9. });
        }
        self.loud += (h.level - self.loud) * f(2.);
        let here = plan.grid.at(t);
        self.pulse = match here {
            Some(b) => (-b.beat.fract() * 60. / b.bpm / rate.max(0.1) * 6.5).exp(),
            None if h.beat => 1.,
            None => self.pulse * (-dt * 6.5).exp(),
        };
        let num = here.map_or(0., |b| b.beat);
        let beat = here.map_or(0.5, |b| 60. / b.bpm);
        // how long ago it dropped, how long until it does
        let since = plan.drops.iter().rev().find(|d| d.at <= t).map_or(99., |d| (t - d.at) / rate.max(0.1));
        let left = plan.next(t).map_or(99., |d| (d.at - t) / rate.max(0.1));
        let build = smooth(1., 0., left / (beat * 16.).clamp(4., 9.));
        let hold = left < beat * 0.9;
        let white = (-since * 3.2).exp();
        let three = colours.map(strong);
        // every eight bars the colours move on by one
        let turn = (num / 32.).floor() as usize;
        let own = |x: f32| { let k = x.clamp(0., 1.) * 2.; let (a, b) = (three[(turn + k as usize) % 3], three[(turn + k as usize + 1) % 3]); mix(a, b, k.fract()) };
        let mut out = Frame::default();
        let lamp = |c: [f32; 3], v: f32| c.map(|c| ((c * v).clamp(0., 1.).powf(1. / 1.6) * 255.) as u8);
        for (i, key) in out.keys.iter_mut().enumerate() {
            let (row, col) = (i / COLS, i % COLS);
            let (up, x) = ((ROWS - 1 - row) as f32, col as f32 / (COLS - 1) as f32);
            let c = own(x);
            let bar = (self.tall[col] * 1.25 * ROWS as f32 - up).clamp(0., 1.);
            let mut v = 0.025 + 0.12 * self.pulse * self.loud + 0.85 * bar * (0.55 + 0.45 * self.pulse);
            let mut c = mix(c, [1.; 3], 0.25 * bar * up / ROWS as f32);
            // while it builds the keys fill up from both ends, brighter and brighter
            let edge = (x - 0.5).abs() * 2.;
            if build > 0. {
                let full = smooth(1.02 - 1.05 * build, 1.10 - 1.05 * build, edge);
                v = v * (1. - 0.75 * build) + full * (0.25 + 0.55 * self.pulse) * build;
                c = mix(c, [1.; 3], 0.7 * build * full);
            }
            // rings run out from the middle on every beat for a while after it dropped
            if since < beat * 32. && here.is_some() {
                let r = ((x - 0.5) * 2.).hypot((row as f32 - 2.5) / 5.);
                let ring = (-((r - num.fract() * 1.35) * 6.).powi(2)).exp() * (1. - num.fract());
                v += 0.8 * ring;
                c = mix(c, [1.; 3], 0.5 * ring);
            }
            if hold {
                v = 0.;
            }
            *key = lamp(mix(c, [1.; 3], white), v.max(white));
        }
        for (k, r) in out.rest.iter_mut().enumerate() {
            let c = own(k as f32 / (REST - 1) as f32);
            let v = if hold { 0. } else { (0.12 + 0.30 * self.loud + 0.75 * self.pulse * (0.35 + 0.65 * self.loud)) * (1. - 0.5 * build) + 0.5 * build * self.pulse };
            *r = lamp(mix(c, [1.; 3], white.max(0.6 * build)), v.max(white));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Grid, Tick};
    use crate::shape::Drop;
    #[test]
    fn it_fills_goes_dark_and_flashes() {
        let ticks: Vec<Tick> = (0..200).map(|m| Tick { at: m as f32 * 0.5, of_bar: (m % 4) as u8, num: 64 + m }).collect();
        let mut plan = Plan::default().with_grid(std::sync::Arc::new(Grid { sure: vec![1.; 200], ticks, trust: 1., ones: 1. }));
        plan.drops = vec![Drop { at: 32., power: 1., exact: true, hit: 0.8 }];
        let mut k = Keys::default();
        let h = Heard { spec: [0.4; 32], level: 0.6, ..Default::default() };
        let sum = |f: &Frame| f.keys.iter().flatten().map(|v| *v as u32).sum::<u32>();
        let mut at = std::collections::HashMap::new();
        for i in 0..60 * 40 {
            let t = i as f32 / 60.;
            let f = k.step(1. / 60., &h, t, 1., &plan, [0xff7a3c, 0x3060ff, 0xc2417a]);
            for (n, x) in [("beat", 10.02), ("off", 10.4), ("build", 31.05), ("dark", 31.8), ("drop", 32.02), ("after", 39.)] {
                if (t - x).abs() < 0.0084 {
                    at.insert(n, (sum(&f), f));
                }
            }
        }
        let s = |n: &str| at[n].0;
        assert!(s("beat") > s("off") && s("build") > s("beat") && s("dark") == 0 && s("drop") > 60_000 && s("after") < s("drop") / 2, "{:?}", at.iter().map(|a| (a.0, a.1 .0)).collect::<Vec<_>>());
        assert_eq!(at["dark"].1.rest, [[0; 3]; REST]);
        // low keys light up before high ones
        let f = at["off"].1;
        assert!(f.keys[5 * COLS + 3].iter().max() > f.keys[3].iter().max());
    }
}
