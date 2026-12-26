//! Tells slow, tender songs from the ones people jump to, by the sound alone: which parts of it carry the song, how much
//! they move about and how hard things are hit. How loud it's played makes no difference.

use crate::{sound::SPEC, words::Words};

const PARTS: usize = 8;
/// Learned from 360 songs, half of them ones people cry to (tools/mood); right about nine in ten it hasn't heard.
const WEIGH: [f32; SAYS] = [-2.404, 0.063, 5.174, 8.218, 0.788, -1.245, -4.974, -2.683, -1.153, -1.774, -3.320, -2.373, -1.693, -0.850, -0.398, -0.238, -2.133, -6.877, -1.801, 14.836, 8.975, 5.135, 1.773, -4.689];
const START: f32 = 0.373;
/// The same for loud guitars: learned from 1231 songs, 448 of them hard rock and metal; right in seven of eight. And
/// `WEEP` tells their ballads from the rest of theirs, which the numbers above take for ballads too often.
const HEAVY: [f32; SAYS] = [-1.626, 3.901, 2.191, -11.567, -14.465, 17.365, 8.867, -2.721, 4.468, -7.894, -3.573, -2.625, 3.202, -8.574, -6.609, 1.513, -9.008, 6.292, 2.930, -17.035, 8.149, 1.751, -2.006, 8.950];
const HEAVY_FROM: f32 = 7.334;
const WEEP: [f32; SAYS] = [-3.092, -3.286, 4.046, 17.776, 7.826, -13.116, -5.407, -1.546, -3.022, 0.070, -8.006, 3.208, -7.861, 0.457, 1.449, 2.597, 4.741, -14.134, -8.727, 32.769, 12.392, 1.836, -2.854, -11.829];
const WEEP_FROM: f32 = -0.801;
/// Sad songs with rap drums: these fooled the ear in 79 of 128, so what they say counts too (words.rs). Learned from 275
/// songs; for singers it had never heard it's right in 87 of 100. `RAP` tells whether a song is one of those at all.
const ACHE: [f32; SAYS] = [-2.929, 4.055, 5.485, -0.633, -1.279, 3.137, -5.815, 1.542, -0.942, -0.557, -1.420, -3.834, -1.503, -0.548, 0.054, -1.148, 1.281, 1.473, -11.698, 3.562, 9.734, 2.311, 1.054, 4.711];
const ACHE_FROM: f32 = 2.401;
const RAP: [f32; SAYS] = [0.286, -2.881, 0.640, 6.791, -4.034, 3.887, -5.402, 0.306, -1.579, -1.441, -4.313, 4.115, 1.431, 2.953, 2.661, 0.226, 6.315, 1.506, -4.114, -0.155, -7.804, 2.058, -9.246, 3.516];
const RAP_FROM: f32 = -5.833;
/// What a song measures: how strong each eighth of the sound is against the rest, how much starts in it, how much it swings.
pub const SAYS: usize = PARTS * 3;
/// Seconds between two looks.
const STEP: f32 = 0.1;

/// Seconds that are kept together, so a part of the song can be asked about by itself.
const CELL: f32 = 2.;

/// How some of a song sounds: all of it, or the part between two moments.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Part {
    n: f32,
    sum: [f32; SPEC],
    square: [f32; SPEC],
    up: [f32; SPEC],
}
impl Part {
    fn add(&mut self, p: &Part) {
        self.n += p.n;
        for k in 0..SPEC {
            self.sum[k] += p.sum[k];
            self.square[k] += p.square[k];
            self.up[k] += p.up[k];
        }
    }
    pub fn seconds(&self) -> f32 {
        self.n * STEP
    }
    /// Above zero: slow and tender. None until enough of it was heard.
    pub fn tender(&self) -> Option<f32> {
        self.weigh(&WEIGH, START)
    }
    /// The same for a song that's known to be rock.
    pub fn weeps(&self) -> Option<f32> {
        self.weigh(&WEEP, WEEP_FROM)
    }
    /// Above zero: loud guitars, drums played by hand.
    pub fn heavy(&self) -> Option<f32> {
        self.weigh(&HEAVY, HEAVY_FROM)
    }
    /// The same for rap and r&b, where the words say more than the drums.
    pub fn aches(&self, w: &Words) -> Option<f32> {
        self.weigh(&ACHE, ACHE_FROM).map(|m| m + w.sad)
    }
    /// Above zero: it's rap, or r&b that sounds like it.
    pub fn raps(&self, w: &Words) -> Option<f32> {
        self.weigh(&RAP, RAP_FROM).map(|m| m + w.rap)
    }
    fn weigh(&self, by: &[f32; SAYS], from: f32) -> Option<f32> {
        (self.seconds() > 5.5).then(|| from + self.says().iter().zip(by).map(|(a, b)| a * b).sum::<f32>())
    }
    fn floats(&self) -> impl Iterator<Item = &f32> {
        std::iter::once(&self.n).chain(&self.sum).chain(&self.square).chain(&self.up)
    }
    pub fn says(&self) -> [f32; SAYS] {
        let n = self.n.max(1.);
        let all = self.sum.iter().sum::<f32>() / n / SPEC as f32;
        let part = |g: usize, f: &dyn Fn(usize) -> f32| (g * SPEC / PARTS..(g + 1) * SPEC / PARTS).map(f).sum::<f32>() * PARTS as f32 / SPEC as f32;
        std::array::from_fn(|i| match i / PARTS {
            0 => part(i % PARTS, &|k| self.sum[k] / n - all),
            1 => part(i % PARTS, &|k| self.up[k] / n) * 10.,
            _ => part(i % PARTS, &|k| (self.square[k] / n - (self.sum[k] / n).powi(2)).max(0.).sqrt()),
        })
    }
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Mood {
    all: Part,
    cells: Vec<Part>,
    /// the last look: when, and what
    last: Option<(i32, [f32; SPEC])>,
    heard: Vec<bool>,
}
impl std::ops::Deref for Mood {
    type Target = Part;
    fn deref(&self) -> &Part {
        &self.all
    }
}
impl Mood {
    /// `at`: seconds into the song. Every moment counts once, however often it's played.
    pub fn hear(&mut self, at: f32, b: &[f32; SPEC]) {
        if !(0. ..3600.).contains(&at) || b.iter().sum::<f32>() < 0.8 {
            return;
        }
        let i = (at / STEP) as i32;
        if self.last.as_ref().is_some_and(|l| l.0 == i) {
            return;
        }
        let was = self.last.replace((i, *b)).filter(|l| l.0 + 1 == i || l.0 + 2 == i);
        if self.heard.len() <= i as usize {
            self.heard.resize(i as usize + 1, false);
        }
        if std::mem::replace(&mut self.heard[i as usize], true) {
            return;
        }
        let Some((_, w)) = was else { return };
        let now = Part { n: 1., sum: *b, square: b.map(|v| v * v), up: std::array::from_fn(|k| (b[k] - w[k]).max(0.)) };
        self.all.add(&now);
        let c = (at / CELL) as usize;
        if self.cells.len() <= c {
            self.cells.resize(c + 1, Default::default());
        }
        self.cells[c].add(&now);
    }
    /// Only what's between these two moments.
    pub fn between(&self, a: f32, b: f32) -> Part {
        let mut p = Part::default();
        let (a, b) = ((a / CELL).ceil().max(0.) as usize, (b / CELL).floor().max(0.) as usize);
        self.cells.get(a..b.min(self.cells.len())).into_iter().flatten().for_each(|c| p.add(c));
        p
    }
    pub fn bytes(&self) -> Vec<u8> {
        self.cells.iter().flat_map(|c| c.floats()).flat_map(|v| v.to_le_bytes()).collect()
    }
    pub fn from_bytes(b: &[u8]) -> Option<Self> {
        let v: Vec<f32> = b.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
        const ONE: usize = 1 + 3 * SPEC;
        (!v.is_empty() && v.len() % ONE == 0 && v.iter().all(|v| v.is_finite())).then_some(())?;
        let mut m = Self::default();
        for c in v.chunks_exact(ONE) {
            let part = |k: usize| c[1 + k * SPEC..1 + (k + 1) * SPEC].try_into().unwrap();
            m.cells.push(Part { n: c[0], sum: part(0), square: part(1), up: part(2) });
            m.all.add(&m.cells[m.cells.len() - 1]);
        }
        Some(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A voice and a piano, or a kick, hats and bass, a minute of it; `gain` is how loud it's played.
    fn song(slow: bool, gain: f32) -> Mood {
        let mut m = Mood::default();
        for i in 0..600 {
            let t = i as f32 / 10.;
            let hit = |every: f32, fast: f32| (-(t % every) * fast).exp();
            let b = std::array::from_fn(|k| {
                let x = k as f32 / 31.;
                let v = if slow { 0.62 - 1.6 * (x - 0.42).powi(2) + 0.06 * hit(0.9, 2.) } else { 0.62 + 0.22 * hit(0.47, 9.) * (x < 0.25) as u8 as f32 + 0.20 * hit(0.235, 12.) * (x > 0.6) as u8 as f32 };
                (v + gain).clamp(0., 1.)
            });
            m.hear(t + 0.01, &b);
        }
        m
    }
    #[test]
    fn knows_a_ballad_from_a_banger_at_any_volume() {
        for gain in [-0.1, 0., 0.08] {
            assert!(song(true, gain).tender().unwrap() > 0.35, "{:?}", song(true, gain).tender());
            assert!(song(false, gain).tender().unwrap() < -0.35, "{:?}", song(false, gain).tender());
        }
    }
    #[test]
    fn takes_its_time_and_keeps_what_it_learned() {
        let mut m = Mood::default();
        for i in 0..40 {
            m.hear(i as f32 / 10. + 0.01, &[0.5; SPEC]);
        }
        assert_eq!(m.tender(), None);
        let m = song(true, 0.);
        let back = Mood::from_bytes(&m.bytes()).unwrap();
        assert!((m.tender().unwrap() - back.tender().unwrap()).abs() < 1e-3);
        assert_eq!(m.between(10., 30.), back.between(10., 30.));
        assert!(Mood::from_bytes(&[1, 2, 3]).is_none());
    }
}
