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
    /// worked out from the song itself, not while it played: what's heard later doesn't change it any more
    sure: Vec<bool>,
    /// how long the song is, in seconds; 0 when nobody said
    long: f32,
}
impl Shape {
    /// How long the song is. Without it, the first two minutes of one look like all of it.
    pub fn lasts(&mut self, seconds: f32) {
        self.long = seconds;
    }
    /// The song itself says so, before it's played.
    pub fn know(&mut self, at: f32, t: [f32; 3]) {
        let i = (at.max(0.) / STEP) as usize;
        if self.sure.get(i) != Some(&true) {
            if let Some(c) = self.cells.get_mut(i).filter(|c| c[0] != 255) {
                *c = [0; 3]; // what was heard while it played was only about right
            }
        }
        self.take(at, t);
        if self.sure.len() < self.cells.len() {
            self.sure.resize(self.cells.len(), false);
        }
        if let Some(s) = self.sure.get_mut(i) {
            *s = true;
        }
    }
    /// Heard while it plays.
    pub fn put(&mut self, at: f32, t: [f32; 3]) {
        if self.sure.get((at.max(0.) / STEP) as usize) != Some(&true) {
            self.take(at, t);
        }
    }
    fn take(&mut self, at: f32, t: [f32; 3]) {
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
    /// Someone tapped at `at`, about when something started: when that was.
    pub fn snap(&self, at: f32) -> f32 {
        let drive = |i: i32| self.cells.get(i.max(0) as usize).filter(|c| c[0] != 255).map(|c| { let c = c.map(|v| v as f32 / 254.); 0.62 * c[0] + 0.38 * weight(c) });
        let mean = |a: i32, b: i32| (a..b).map(drive).sum::<Option<f32>>().map(|s| s / (b - a) as f32);
        let i = (at / STEP).round() as i32;
        let best = (i - 5..=i + 3).filter_map(|k| Some(((mean(k, k + 3)? - mean(k - 3, k)?) * 0.5 + mean(k, k + 10)? - mean(k - 10, k)?, k))).max_by(|a, b| a.0.total_cmp(&b.0));
        // nothing that starts there: a hand is a little late
        best.filter(|b| b.0 > 0.05).map_or(at - 0.05, |b| b.1 as f32 * STEP + 0.03)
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
        Self { known: cells.iter().filter(|c| c[0] != 255).count(), planned: 0, sure: cells.iter().map(|c| c[0] != 255).collect(), long: 0., cells }
    }

    pub fn plan(&mut self) -> Plan {
        self.planned = self.known;
        let n = self.cells.len();
        let cell = |i: usize| -> Option<[f32; 3]> { self.cells.get(i).filter(|c| c[0] != 255).map(|c| c.map(|v| v as f32 / 254.)) };
        let w: Vec<Option<f32>> = (0..n).map(|i| cell(i).map(weight)).collect();
        // (the same song is a few seconds shorter in one place than in another)
        let whole = n > 600 && w.iter().filter(|v| v.is_none()).count() * 12 < n && n as f32 * STEP > self.long * 0.94 - 6.;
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
        let some = |a: i32, b: i32| -> Option<Vec<f32>> {
            if a < 0 || b as usize > n {
                return None;
            }
            let p = &drive[a as usize..b as usize];
            let k: Vec<f32> = p.iter().flatten().copied().collect();
            (k.len() * 10 >= p.len() * 8 && !k.is_empty()).then_some(k)
        };
        let mean = |a: i32, b: i32| some(a, b).map(|k| k.iter().sum::<f32>() / k.len() as f32);
        // the same without the ups and downs of single beats
        let calm: Vec<Option<f32>> = (0..n as i32).map(|i| mean((i - 5).max(0), (i + 6).min(n as i32))).collect();
        let share = |a: i32, b: i32, f: f32| -> Option<f32> {
            if a < 0 || b as usize > n || b <= a {
                return None;
            }
            let mut k: Vec<f32> = calm[a as usize..b as usize].iter().flatten().copied().collect();
            k.sort_by(f32::total_cmp);
            (k.len() as i32 * 10 >= (b - a) * 8).then(|| k[((k.len() - 1) as f32 * f) as usize])
        };
        let mut d: Vec<f32> = drive.iter().flatten().copied().collect();
        d.sort_by(f32::total_cmp);
        let (dlo, dhi) = (d[d.len() / 10], d[(d.len() - 1) * 92 / 100]);
        let dspan = (dhi - dlo).max(0.10);
        // how far up between this song's quiet and its loud
        let high = |v: f32| (v - dlo) / dspan;
        // While most of it is still to come, the first drums of an intro are the biggest thing there is so far. Nearly every
        // song gets louder than this in the end, so that's what a drop has to be until the rest is known
        let least = if whole { 0. } else if all.len() < 900 { 0.535 } else { (dhi * 0.85).min(0.535) };
        let mut found: Vec<(f32, usize)> = vec![];
        for i in 25..n as i32 {
            let (Some(after), Some(before)) = (mean(i, i + 32).or_else(|| mean(i, i + 14)), mean(i - 28, i - 2)) else { continue };
            let rise = (after - before) / dspan;
            if after < least {
                continue;
            }
            if rise > 0.40 && after - before > 0.075 && after > dlo + dspan * 0.55 {
                found.push((rise, i as usize));
                continue;
            }
            // or a smaller step, but one that's never taken back: the quieter moments of the eight seconds after it are
            // still over the louder ones of the eight before, and it goes all the way up
            if rise > 0.20 && after - before > 0.09 {
                if let (Some(under), Some(over), Some(then), Some(was)) = (share(i + 5, i + 80, 0.2), share(i - 80, i - 7, 0.8), share(i + 5, i + 80, 0.5), share(i - 80, i - 7, 0.5)) {
                    if under > over && high(then) > 0.84 && high(then) - high(was) > 0.15 {
                        found.push((rise, i as usize));
                    }
                }
            }
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut drops: Vec<Drop> = vec![];
        for (rise, i) in found {
            if drops.iter().any(|x| (x.at - i as f32 * STEP).abs() < 7.) {
                continue;
            }
            // the very moment: where the step itself is steepest, and it's not just one more beat of the build
            let steep = |k: i32| Some((mean(k, k + 3)? - mean(k - 3, k)?) * 0.5 + mean(k, k + 12)? - mean(k - 12, k).or_else(|| mean(k - 3, k))?);
            let k = (i as i32 - 9..=i as i32 + 9).filter_map(|k| Some((steep(k)?, k))).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1).unwrap_or(i as i32);
            // a tenth counts as loud when something starts anywhere in most of it; one that's only half loud started late in it
            let part = match (mean(k - 3, k), cell(k as usize).and(mean(k, k + 1)), mean(k + 1, k + 4)) {
                (Some(a), Some(b), Some(c)) if c - a > 0.05 => (1. - (b - a) / (c - a)).clamp(0., 1.) * 0.06,
                _ => 0.,
            };
            // from the quietest moment just before it to the second after it: a breath of silence and then everything is the hardest
            let hush = (k - 14..=k - 3).filter_map(|j| mean(j, j + 3)).fold(9., f32::min);
            let hit = if mean(k, k + 80).is_some_and(|m| m > 0.58) { mean(k + 1, k + 11).map_or(0., |a| (a - hush).max(0.)) } else { 0. };
            drops.push(Drop { at: k as f32 * STEP + 0.025 + part, power: (0.45 + 0.55 * rise).clamp(0., 1.), exact: false, hit });
        }
        drops.sort_by(|a, b| a.at.total_cmp(&b.at));
        // A song often goes up in stairs: the bass comes in, that goes on for a while, and only then everything does. The
        // drop is the last step. What's on the way there is the build, however big a step it was. (Not when everything
        // stopped for a breath just before it: that's a drop.)
        let level = |t: f32, long: i32| { let i = (t / STEP).round() as i32; share(i + 2, i + long, 0.5) };
        let stairs: Vec<bool> = (0..drops.len())
            .map(|k| {
                let (Some(next), Some(here)) = (drops.get(k + 1), level(drops[k].at, 60)) else { return false };
                let at = (drops[k].at / STEP) as i32;
                let breath = matches!((share(at - 120, at - 40, 0.5), share(at - 14, at - 6, 0.2)), (Some(long), Some(just)) if high(long) - high(just) > 0.25);
                let (Some(there), Some(least)) = (level(next.at, 80), share(at + 5, (next.at / STEP) as i32 - 12, 0.12)) else { return false };
                !breath && next.at - drops[k].at < 45. && high(there) - high(here) > 0.18 && high(least) > high(here) - 0.22
            })
            .collect();
        let mut up = 0.;
        let mut k = 0;
        drops.retain_mut(|d| {
            let on_the_way = stairs[k];
            k += 1;
            if on_the_way {
                up = f32::max(up, d.power); // the step it belongs to gets the credit
                return false;
            }
            d.power = d.power.max(std::mem::take(&mut up));
            true
        });
        // rock is loud nearly all the time: its high points are only a little over the rest, so they're measured against the
        // loudest it gets. (Not all of it known: then it may well get louder than it has been.)
        let bar: Vec<f32> = (0..n)
            .map(|i| {
                let k: Vec<f32> = w[i.saturating_sub(8)..(i + 32).min(n)].iter().flatten().copied().collect();
                if k.len() < 16 { -1. } else { k.iter().sum::<f32>() / k.len() as f32 }
            })
            .collect();
        let mut b: Vec<f32> = bar.iter().copied().filter(|v| *v >= 0.).collect();
        b.sort_by(f32::total_cmp);
        let best = b.get(b.len().saturating_sub(1) * 94 / 100).copied().unwrap_or(1.).max(if whole { 0. } else { 0.62 });
        let flat = b.get(b.len() * 3 / 10).is_some_and(|q| best - q < 0.022);
        let under = bar.iter().map(|v| if *v < 0. { 1. } else { (best - v).max(0.) }).collect();
        Plan { size, drops, whole, under, flat, ..Default::default() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    pub at: f32,
    /// 0..1
    pub power: f32,
    /// known to the hundredth of a second: it isn't moved to the nearest beat
    pub exact: bool,
    /// how hard it hits, 0..1
    pub hit: f32,
}
#[derive(Clone, Default, Debug)]
pub struct Plan {
    /// per cell, 0..1; below zero: not known
    size: Vec<f32>,
    pub drops: Vec<Drop>,
    /// all of the song is known, not just what has been heard so far
    pub whole: bool,
    /// how far under its loudest it is, per cell, and whether it's as loud as that most of the time
    under: Vec<f32>,
    pub flat: bool,
    /// how sure it is that this is a slow, tender song: above zero it is one (see mood.rs)
    pub mood: Option<f32>,
    /// the same for each part of it, from when on, and how heavy that part is: a song can start with a voice and a pad
    /// and still go off
    pub parts: Vec<Felt>,
    /// who plays it, and where
    pub night: crate::night::Night,
    /// the sun is down, where that can be seen
    pub late: bool,
    /// a number between 0 and 1 that belongs to this song; 0 when nobody said
    pub own: f32,
    /// every beat of it, once that's worked out
    pub grid: std::sync::Arc<crate::grid::Grid>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Felt {
    pub at: f32,
    pub mood: f32,
    pub heavy: f32,
    /// how big it is, 0..1, and whether it starts with a drop
    pub big: f32,
    pub drop: bool,
}
impl Plan {
    /// Exactly when, from the same song up close.
    pub fn sharpen(mut self, f: &crate::fine::Fine) -> Self {
        for d in &mut self.drops {
            if let Some(at) = f.drop(d.at) {
                (d.at, d.exact) = (at, true);
            }
        }
        self.drops.dedup_by(|b, a| (b.at - a.at).abs() < 3.);
        self
    }
    /// When it drops, for whoever looks for its bars: when, and how much that says about where they start.
    pub fn hints(&self) -> Vec<(f32, f32)> {
        self.drops.iter().filter(|d| d.exact).map(|d| (d.at, 4. * d.power)).collect()
    }
    /// With every beat of it. (Takes a tenth of a second for a whole song.)
    pub fn beats(self, f: &crate::fine::Fine) -> Self {
        Self { grid: crate::grid::Grid::of(f, &self.hints()).into(), ..self }
    }
    pub fn with_grid(self, grid: std::sync::Arc<crate::grid::Grid>) -> Self {
        Self { grid, ..self }
    }
    /// Someone who listens knows better: a drop here, or none there.
    pub fn said(mut self, marks: &[(f32, bool)]) -> Self {
        for (at, real) in marks {
            self.drops.retain(|d| (d.at - at).abs() > if *real { 9. } else { 3. });
            if *real {
                self.drops.push(Drop { at: *at, power: 0.95, exact: true, hit: 0. });
            }
        }
        self.drops.sort_by(|a, b| a.at.total_cmp(&b.at));
        self
    }
    pub fn felt(self, mood: Option<f32>) -> Self {
        Self { mood, parts: vec![], ..self }
    }
    /// What the song is like, and each part of it: `score` says how tender something sounds. Half of what counts is the
    /// part, half is the song, so the last chorus of a ballad stays one. But a drop that's nothing like the rest of the
    /// song speaks for itself, and so does a long quiet part.
    pub fn feel(mut self, m: &crate::mood::Mood, score: impl Fn(&crate::mood::Part) -> Option<f32>) -> Self {
        self.mood = score(m).filter(|_| m.seconds() > 8.);
        let Some(all) = self.mood else {
            self.parts.clear();
            return self;
        };
        let mut cuts = self.turns();
        cuts.insert(0, 0.);
        let end = self.size.len() as f32 * STEP + 2.;
        self.parts = (0..cuts.len())
            .map(|k| {
                let to = cuts.get(k + 1).copied().unwrap_or(end);
                let p = m.between(cuts[k], to);
                let some: Vec<f32> = self.size.iter().skip((cuts[k] / STEP) as usize).take(((to - cuts[k]) / STEP) as usize).copied().filter(|v| *v >= 0.).collect();
                let big = some.iter().sum::<f32>() / some.len().max(1) as f32;
                let drop = self.drops.iter().any(|d| (d.at - cuts[k]).abs() < 0.5);
                let mood = score(&p).map_or(all, |s| {
                    let own = match () {
                        _ if drop && s < 0. => 0.5 + 0.5 * ((big - 0.55) / 0.2).clamp(0., 1.),
                        _ if to - cuts[k] > 12. && s > 0.8 => 0.5 + 0.35 * ((0.55 - big) / 0.2).clamp(0., 1.),
                        _ => 0.5,
                    };
                    s * own + all * (1. - own)
                });
                Felt { at: cuts[k], mood, heavy: p.heavy().or(m.heavy()).unwrap_or(0.), big, drop }
            })
            .collect();
        self
    }
    /// When it turns into something else: its drops, and wherever it gets a lot louder or quieter and stays that way.
    fn turns(&self) -> Vec<f32> {
        const LONG: usize = 45;
        let mean = |a: usize, b: usize| {
            let k: Vec<f32> = self.size.get(a..b)?.iter().copied().filter(|v| *v >= 0.).collect();
            (k.len() * 10 >= (b - a) * 8).then(|| k.iter().sum::<f32>() / k.len() as f32)
        };
        let step: Vec<f32> = (0..self.size.len()).map(|i| match (i.checked_sub(LONG).and_then(|a| mean(a, i)), mean(i, i + LONG)) { (Some(a), Some(b)) => (b - a).abs(), _ => 0. }).collect();
        let mut at: Vec<f32> = self.drops.iter().map(|d| d.at).collect();
        let mut by: Vec<usize> = (0..step.len()).filter(|i| step[*i] > 0.17).collect();
        by.sort_by(|a, b| step[*b].total_cmp(&step[*a]));
        for i in by {
            let t = i as f32 * STEP;
            if at.iter().all(|a| (a - t).abs() > 8.) {
                at.push(t);
            }
        }
        at.retain(|a| *a > 5.);
        at.sort_by(f32::total_cmp);
        at
    }
    /// Is this one of its high points? 1: as loud as it gets, 0: clearly less. `on`: it was until now, and it isn't over
    /// at the first bar that's a little quieter.
    pub fn top(&self, at: f32, on: bool) -> f32 {
        let d = self.under.get((at / STEP).max(0.) as usize).copied().unwrap_or(1.);
        let t = ((if on { 0.058 } else { 0.040 } - d) / 0.024).clamp(0., 1.);
        t * t * (3. - 2. * t)
    }
    /// The part that's on at `at`.
    pub fn part(&self, at: f32) -> Option<Felt> {
        self.parts.iter().rev().find(|p| p.at <= at + 0.05).copied()
    }
    pub fn mood_at(&self, at: f32) -> Option<f32> {
        self.part(at).map(|p| p.mood).or(self.mood)
    }
    pub fn played(self, night: crate::night::Night) -> Self {
        Self { night, late: night.late(), ..self }
    }
    /// Whose it is: always the same number for the same song.
    pub fn of_song(self, key: &str) -> Self {
        let h = key.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
        Self { own: ((h >> 17) % 9973 + 1) as f32 / 9975., ..self }
    }
    /// You said if it's day or night.
    pub fn at_night(self, said: Option<bool>) -> Self {
        Self { late: said.unwrap_or(self.late), ..self }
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
    /// The one hit in it that's harder than nearly anything in other songs, if it has one. Most don't.
    pub fn hardest(&self) -> Option<f32> {
        let d = self.drops.iter().max_by(|a, b| a.hit.total_cmp(&b.hit))?;
        // (not all of it known: a harder one could still come, so it takes more)
        (d.hit > if self.whole { 0.58 } else { 0.62 } && d.at > 25.).then_some(d.at)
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
    /// The bass comes in, sixteen bars later everything does: only the second is the drop.
    #[test]
    fn the_last_stair_is_the_drop() {
        let mut s = Shape::default();
        for i in 0..1800 {
            let t = i as f32 * STEP;
            let w = (i as f32 * 1.7).sin() * 0.03;
            s.put(t + 0.05, match t {
                t if t < 38.4 => [0.02, 0.41 + w, 0.40],
                t if t < 55.4 => [0.56 + w, 0.54, 0.50],
                t if t < 104. => [0.71 + w, 0.62, 0.51],
                t if t < 105.5 => [0.42, 0.60, 0.54], // a fill, nothing more
                t if t < 160. => [0.72 + w, 0.66, 0.60],
                _ => [0.05, 0.3, 0.2],
            });
        }
        let p = s.plan();
        assert_eq!(p.drops.len(), 1, "{:?}", p.drops);
        assert!((p.drops[0].at - 55.4).abs() < 0.11 && p.drops[0].power > 0.7, "{:?}", p.drops);
    }
    #[test]
    fn you_know_best() {
        let (mut s, want) = song();
        let p = s.plan();
        assert!((s.snap(want[1] + 0.25) - want[1]).abs() < 0.11, "{}", s.snap(want[1] + 0.25));
        let q = p.clone().said(&[(want[0], false), (60., true)]);
        assert_eq!(q.drops.iter().map(|d| d.at.round()).collect::<Vec<_>>(), [60., want[1].round()]);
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
    fn the_first_drums_of_an_intro_are_no_drop() {
        // drums at 7 s, half as loud as it gets, and everything at 60
        let level = |t: f32| if t < 7. { 0.05 } else if t < 60. { 0.45 } else { 0.72 };
        let upto = |end: usize, long: f32| {
            let mut s = Shape::default();
            (0..end * 10).for_each(|i| s.know(i as f32 * STEP + 0.05, [level(i as f32 * STEP); 3]));
            s.lasts(long);
            s.plan()
        };
        assert!(upto(30, 150.).drops.is_empty(), "{:?}", upto(30, 150.).drops);
        // two minutes of a four minute song aren't all of it
        assert!(!upto(120, 240.).whole && upto(120, 120.).whole && upto(120, 0.).whole && upto(117, 124.).whole);
        assert!(upto(70, 150.).drops.iter().any(|d| (d.at - 60.).abs() < 0.5));
    }
    #[test]
    fn it_only_speaks_of_what_it_knows() {
        let (whole, _) = song();
        let mut s = Shape::from_bytes(&whole.bytes()[..3 * 300]);
        let p = s.plan();
        assert!(p.size(20.).is_some() && p.size(29.).is_none() && p.drops.is_empty());
        assert!((Shape::from_bytes(&whole.bytes()).seconds() - 150.).abs() < 0.2);
    }
    #[test]
    fn every_part_has_its_own_mood() {
        // a voice and a pad, a build, a drop with drums, and the voice again
        let (mut shape, mut mood) = (Shape::default(), crate::mood::Mood::default());
        for i in 0..1100 {
            let t = i as f32 * STEP + 0.01;
            let hit = |every: f32, fast: f32| (-(t % every) * fast).exp();
            let loud = (40.0..75.).contains(&t);
            let b: [f32; 32] = std::array::from_fn(|k| {
                let x = k as f32 / 31.;
                if loud { (0.66 + 0.25 * hit(0.47, 9.) * (x < 0.25) as u8 as f32 + 0.2 * hit(0.235, 12.) * (x > 0.6) as u8 as f32).min(1.) } else { (0.40 - 1.4 * (x - 0.42).powi(2) + 0.05 * hit(0.9, 2.)).clamp(0., 1.) }
            });
            shape.know(t, thirds(&b));
            mood.hear(t, &b);
        }
        let p = shape.plan().feel(&mood, |s| s.tender());
        let at = |t: f32| p.mood_at(t).unwrap();
        assert!(at(20.) > 0.35 && at(55.) < -0.35 && at(95.) > 0.35, "{:?}", p.parts);
        assert!(p.part(55.).unwrap().drop && !p.part(20.).unwrap().drop);
    }
}
