//! The shape of a song: how loud its lows, middle and highs are, moment by moment. It's filled in as the song plays, or
//! before that when a player has more of it already, and kept for the next time. Out of it comes a plan: how big each
//! moment is against the whole song, and when it drops.

/// Seconds a cell stands for.
pub const STEP: f32 = 0.1;

/// Lows, middle, highs of 32 bands from deep to high, 0..1.
pub fn thirds(bands: &[f32]) -> [f32; 3] {
    let n = bands.len().max(4);
    let part = |a: usize, b: usize| bands.get(a..b.min(bands.len())).map(|p| p.iter().sum::<f32>() / p.len().max(1) as f32).unwrap_or(0.);
    [part(0, n / 4), part(n / 4, n * 5 / 8), part(n * 5 / 8, n)]
}
/// How much of a party it is: the lows count most.
pub fn weight(t: [f32; 3]) -> f32 {
    0.50 * t[0] + 0.20 * t[1] + 0.30 * t[2]
}
/// How big that is on its own, whatever the rest of the song does. Without real bass nothing gets very big.
pub fn plain(w: f32) -> f32 {
    ((w - 0.13) / 0.36).clamp(0., 1.)
}

#[derive(Clone, Default, Debug)]
pub struct Shape {
    /// 255 in the first: not heard yet
    cells: Vec<[u8; 3]>,
    /// how many are known, and how many were when the last plan was made
    known: usize,
    planned: usize,
}
impl Shape {
    pub fn put(&mut self, at: f32, t: [f32; 3]) {
        if !(0. ..60. * 60.).contains(&at) {
            return;
        }
        let i = (at / STEP) as usize;
        if self.cells.len() <= i {
            self.cells.resize(i + 1, [255; 3]);
        }
        let c = &mut self.cells[i];
        let new = t.map(|v| (v.clamp(0., 1.) * 254.) as u8);
        if c[0] == 255 {
            self.known += 1;
            *c = new;
        } else {
            for k in 0..3 {
                c[k] = c[k].max(new[k]);
            }
        }
    }
    pub fn seconds(&self) -> f32 {
        self.known as f32 * STEP
    }
    /// Enough new since the last plan for another one?
    pub fn news(&self) -> bool {
        self.known > self.planned + 20
    }
    pub fn bytes(&self) -> Vec<u8> {
        self.cells.concat()
    }
    pub fn from_bytes(b: &[u8]) -> Self {
        let cells: Vec<[u8; 3]> = b.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        Self { known: cells.iter().filter(|c| c[0] != 255).count(), planned: 0, cells }
    }

    pub fn plan(&mut self) -> Plan {
        self.planned = self.known;
        let n = self.cells.len();
        let cell = |i: usize| -> Option<[f32; 3]> { self.cells.get(i).filter(|c| c[0] != 255).map(|c| c.map(|v| v as f32 / 254.)) };
        let w: Vec<Option<f32>> = (0..n).map(|i| cell(i).map(weight)).collect();
        // the ordinary quiet and the ordinary loud of this song, without the odd ends
        let mut all: Vec<f32> = w.iter().flatten().copied().filter(|v| *v > 0.03).collect();
        if all.len() < 30 {
            return Plan::default();
        }
        all.sort_by(f32::total_cmp);
        let q = |f: f32| all[((all.len() - 1) as f32 * f) as usize];
        let (lo, hi) = (q(0.10), q(0.92));
        let span = (hi - lo).max(1e-3);
        // a song that is one long loud part is big all the way; so little is known at the start that it counts less
        let own = ((span - 0.03) / 0.09).clamp(0., 1.) * ((all.len() as f32 * STEP - 6.) / 14.).clamp(0., 1.);
        // the middle one of the moments around: steps stay steps, single hits and gaps disappear
        let calm: Vec<Option<f32>> = (0..n)
            .map(|i| {
                w[i]?;
                let mut near: Vec<f32> = w[i.saturating_sub(11)..(i + 12).min(n)].iter().flatten().copied().collect();
                near.sort_by(f32::total_cmp);
                near.get(near.len() * 3 / 5).copied()
            })
            .collect();
        let size: Vec<f32> = calm.iter().map(|c| c.map(|v| { let p = plain(v); let r = ((v - lo) / span).clamp(0., 1.); (p * (1. - 0.6 * own) + r * 0.6 * own).min(p + 0.34) }).unwrap_or(-1.)).collect();

        // a drop: from here on it's clearly bigger than it just was, most of all in the lows, and it stays that way
        let drive: Vec<Option<f32>> = (0..n).map(|i| cell(i).map(|c| 0.62 * c[0] + 0.38 * weight(c))).collect();
        let mean = |a: i32, b: i32| -> Option<f32> {
            if a < 0 || b as usize > n {
                return None;
            }
            let p = &drive[a as usize..b as usize];
            let k: Vec<f32> = p.iter().flatten().copied().collect();
            (k.len() * 10 >= p.len() * 8 && !k.is_empty()).then(|| k.iter().sum::<f32>() / k.len() as f32)
        };
        let mut d: Vec<f32> = drive.iter().flatten().copied().collect();
        d.sort_by(f32::total_cmp);
        let (dlo, dhi) = (d[d.len() / 10], d[(d.len() - 1) * 92 / 100]);
        let dspan = (dhi - dlo).max(0.10);
        let mut found: Vec<(f32, usize)> = vec![];
        for i in 25..n as i32 {
            let (Some(after), Some(before)) = (mean(i, i + 32).or_else(|| mean(i, i + 14)), mean(i - 28, i - 2)) else { continue };
            let rise = (after - before) / dspan;
            if rise > 0.40 && after - before > 0.075 && after > dlo + dspan * 0.55 {
                found.push((rise, i as usize));
            }
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut drops: Vec<Drop> = vec![];
        for (rise, i) in found {
            if drops.iter().any(|x| (x.at - i as f32 * STEP).abs() < 7.) {
                continue;
            }
            // the very moment: where the step itself is steepest
            let steep = |k: i32| Some(mean(k, k + 3)? - mean(k - 3, k)?);
            let k = (i as i32 - 9..=i as i32 + 9).filter_map(|k| Some((steep(k)?, k))).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1).unwrap_or(i as i32);
            drops.push(Drop { at: k as f32 * STEP, power: (0.45 + 0.55 * rise).clamp(0., 1.) });
        }
        drops.sort_by(|a, b| a.at.total_cmp(&b.at));
        let whole = n > 600 && size.iter().filter(|v| **v < 0.).count() * 12 < n;
        Plan { size, drops, whole, mood: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    pub at: f32,
    /// 0..1
    pub power: f32,
}
#[derive(Clone, Default, Debug)]
pub struct Plan {
    /// per cell, 0..1; below zero: not known
    size: Vec<f32>,
    pub drops: Vec<Drop>,
    /// all of the song is known, not just what has been heard so far
    pub whole: bool,
    /// how sure it is that this is a slow, tender song: above zero it is one (see mood.rs)
    pub mood: Option<f32>,
}
impl Plan {
    pub fn felt(self, mood: Option<f32>) -> Self {
        Self { mood, ..self }
    }
    /// How big it is at `at`, if that and the seconds after it are known: without those a drop could still be coming.
    pub fn size(&self, at: f32) -> Option<f32> {
        let x = (at / STEP - 0.5).max(0.);
        let g = |i: usize| self.size.get(i).copied().filter(|v| *v >= 0.);
        let i = x as usize;
        let ahead = (1..=4).all(|k| g(i + k * 10).is_some()) || i + 45 > self.size.len() && self.size.len() > 600 && g(i).is_some();
        if !ahead {
            return None;
        }
        let (a, b) = (g(i)?, g(i + 1).or(g(i))?);
        Some(a + (b - a) * x.fract())
    }
    /// When the biggest moment of the song starts, as far as it's known: the drop with the most behind it.
    pub fn peak(&self) -> Option<f32> {
        if !self.whole {
            return None;
        }
        let after = |d: &Drop| (0..8).filter_map(|k| self.size(d.at + 0.5 + k as f32)).sum::<f32>() / 8.;
        self.drops.iter().map(|d| (d.power * 0.5 + after(d), d.at)).max_by(|a, b| a.0.total_cmp(&b.0)).map(|d| d.1)
    }
    /// The next drop at or after `at`.
    pub fn next(&self, at: f32) -> Option<Drop> {
        self.drops.iter().copied().find(|d| d.at >= at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Quiet, a build with rising highs and no lows, a breath of silence, the drop, a break, a second drop.
    fn song() -> (Shape, [f32; 2]) {
        let mut s = Shape::default();
        for i in 0..1500 {
            let t = i as f32 * STEP;
            let kick = if (i % 5) == 0 { 1. } else { 0.75 };
            let v = match t {
                t if t < 20. => [0.10, 0.30, 0.15],
                t if t < 32. => [0.15 + 0.004 * (t - 20.), 0.35, 0.20 + 0.03 * (t - 20.)],
                t if t < 32.4 => [0., 0.05, 0.02],
                t if t < 75. => [0.75 * kick, 0.45, 0.55],
                t if t < 95. => [0.08, 0.35, 0.18],
                t if t < 103. => [0.12, 0.35, 0.2 + 0.04 * (t - 95.)],
                t if t < 135. => [0.78 * kick, 0.45, 0.55],
                _ => [0.05, 0.2, 0.1],
            };
            s.put(t + 0.05, v);
        }
        (s, [32.4, 103.])
    }
    #[test]
    fn finds_the_drops_and_nothing_else() {
        let (mut s, want) = song();
        let p = s.plan();
        assert_eq!(p.drops.len(), 2, "{:?}", p.drops);
        for (d, w) in p.drops.iter().zip(want) {
            assert!((d.at - w).abs() <= 0.11 && d.power > 0.7, "{d:?} should be at {w}");
        }
        let at = |t: f32| p.size(t).unwrap();
        assert!(at(10.) < 0.3 && at(28.) < 0.5 && at(50.) > 0.85 && at(85.) < 0.35 && at(120.) > 0.85, "{} {} {} {}", at(10.), at(28.), at(50.), at(85.));
        assert!(at(32.7) > 0.8 && at(74.) > 0.8 && at(76.5) < 0.4);
        // the biggest moment is one of the drops, and only said once all of it is known
        assert!(p.whole && p.drops.iter().any(|d| Some(d.at) == p.peak()));
        assert_eq!(Plan { whole: false, ..p }.peak(), None);
    }
    #[test]
    fn a_steady_song_never_drops() {
        let mut s = Shape::default();
        for i in 0..1200 {
            let w = (i as f32 * 0.7).sin() * 0.05;
            s.put(i as f32 * STEP + 0.05, [0.5 + w, 0.4 - w, 0.4 + w]);
        }
        let p = s.plan();
        assert!(p.drops.is_empty(), "{:?}", p.drops);
        assert!(p.size(60.).unwrap() > 0.6);
    }
    #[test]
    fn it_only_speaks_of_what_it_knows() {
        let (whole, _) = song();
        let mut s = Shape::from_bytes(&whole.bytes()[..3 * 300]);
        let p = s.plan();
        assert!(p.size(20.).is_some() && p.size(29.).is_none() && p.drops.is_empty());
        assert!((Shape::from_bytes(&whole.bytes()).seconds() - 150.).abs() < 0.2);
    }
}
