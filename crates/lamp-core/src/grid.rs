//! Every beat of a whole song, worked out before it plays: when each one is, and which of them are the first of a bar.
//! `tempo.rs` taps its foot along with what it hears; this has the whole song in front of it (`fine.rs`), so it is right
//! from the first bar on and knows what's coming.

use crate::fine::{Fine, GRAIN};

/// Grains a second.
const HZ: f32 = 1. / GRAIN;
/// The slowest and the fastest it looks for, in beats a minute.
const SLOW: f32 = 60.;
const FAST: f32 = 190.;
/// Tempos it tells apart, evenly spaced between those two, each a little under 1% from the next.
const KINDS: usize = 128;
/// Seconds of song a tempo is read from, and how far apart those readings are.
const LOOK: f32 = 11.;
const HOP: f32 = 1.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    /// seconds into the song
    pub at: f32,
    /// 0 is the first of a bar
    pub of_bar: u8,
    /// which beat it is, counted so that bars start on multiples of four and drops on multiples of thirty-two
    pub num: i32,
}
/// Where the music is in it at some moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Here {
    /// the beat it is on, and how far to the next one: 64.5 is halfway through the first beat of a bar
    pub beat: f32,
    pub bpm: f32,
    pub sure: f32,
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Grid {
    pub ticks: Vec<Tick>,
    /// how sure that is, 0..1, for each of them and for the whole song
    pub sure: Vec<f32>,
    pub trust: f32,
    /// how sure it is about where the bars start
    pub ones: f32,
}

fn period(k: usize) -> f32 {
    HZ * 60. / (SLOW * (FAST / SLOW).powf(k as f32 / (KINDS - 1) as f32))
}
fn mean(v: &[f32]) -> f32 {
    v.iter().sum::<f32>() / v.len().max(1) as f32
}

/// What starts when: the kick, the middle and the hiss, each against what usually starts around then.
struct Starts {
    all: Vec<f32>,
    each: [Vec<f32>; 3],
}
impl Starts {
    fn of(f: &Fine, w: &[f32]) -> Self {
        let n = f.grains();
        let each = [0, 1, 2].map(|b| {
            let p: Vec<f32> = (0..n).map(|i| f.power(i, b)).collect();
            let mut sum = vec![0f64; n + 1];
            for i in 0..n {
                sum[i + 1] = sum[i] + p[i] as f64;
            }
            let over = |a: i32, z: i32| { let (a, z) = (a.clamp(0, n as i32) as usize, z.clamp(0, n as i32) as usize); ((sum[z] - sum[a]) / (z - a).max(1) as f64) as f32 };
            // the loud moments around here: what's far under them doesn't count as a hit
            let mut s: Vec<f32> = p.iter().copied().step_by(3).collect();
            s.sort_by(f32::total_cmp);
            let loud = s.get(s.len() * 19 / 20).copied().unwrap_or(0.).max(1e-9);
            let (long, short) = if b == 0 { (4, 4) } else { (3, 3) };
            let raw: Vec<f32> = (0..n as i32)
                .map(|i| {
                    let (now, was) = (over(i, i + long), over(i - short, i));
                    let up = 10. * ((now + loud * 1e-3) / (was + loud * 1e-3)).log10();
                    let big = (1. + 10. * (now / loud + 1e-6).log10() / 26.).clamp(0., 1.);
                    up.clamp(0., 12.) * big
                })
                .collect();
            // only the top of each rise
            let top: Vec<f32> = (0..n).map(|i| { let (a, z) = (i.saturating_sub(3), (i + 4).min(n)); if raw[a..z].iter().all(|v| *v <= raw[i]) { raw[i] } else { raw[i] * 0.25 } }).collect();
            let mut sum = vec![0f64; n + 1];
            for i in 0..n {
                sum[i + 1] = sum[i] + top[i] as f64;
            }
            let usual = |i: usize| { let (a, z) = (i.saturating_sub(400), (i + 400).min(n)); ((sum[z] - sum[a]) / (z - a).max(1) as f64) as f32 };
            (0..n).map(|i| (top[i] / (usual(i) + 0.12)).min(12.)).collect::<Vec<f32>>()
        });
        let all = (0..n).map(|i| each[0][i] + w[0] * each[1][i] + w[1] * each[2][i]).collect();
        Self { all, each }
    }
}

/// What was tuned on 307 songs against another beat tracker (examples/beats.rs): how much the middle and the hiss count, how
/// much it matters that the same tempo fits two, three, four and eight beats later, and that it doesn't fit half as much
/// again, two thirds and four thirds of a beat later; the tempo it expects and how much; how even steps have to be.
pub const TUNED: [f32; 13] = [1.13, 0.88, 0.0, 0.99, 0.6, 1.05, 0.215, 0.465, 0.3, 150., 0.80, 856., 2.5];
/// How many things are looked at to tell the first beat of a bar from the others.
const MARKS: usize = 10;
/// How much each of them speaks for a beat being the first, second, third or fourth: learned from 230 songs whose bars
/// another tracker had found (tools/beats/ones.py). Seven times out of ten right from thirty seconds of a song.
const ONES: [[f32; MARKS]; 4] = [
    [1.34, 0.44, -0.53, -0.74, -1.18, -0.95, -0.06, 1.44, 0.07, -0.28],
    [-0.43, -0.18, 0.15, 0.22, 0.68, 0.23, -0.51, -0.74, -0.12, -0.05],
    [-0.76, -0.18, -0.44, 0.19, 0.34, 0.51, 0.27, -0.01, -0.06, 0.02],
    [-0.14, -0.08, 0.83, 0.33, 0.16, 0.21, 0.30, -0.69, 0.11, 0.31],
];
/// For every beat: what starts on it and halfway to the next one (kick, middle, hiss), how much it sounds different from
/// here on than in the bar before, and how loud each part is during it against the beats around it.
fn marks(f: &Fine, s: &Starts, at: &[f32]) -> Vec<[f32; MARKS]> {
    let n = f.grains();
    let top = |v: &[f32], t: f32| { let i = t.round() as i32; (i - 3..=i + 3).filter_map(|i| v.get(usize::try_from(i).ok()?)).fold(0f32, |a, b| a.max(*b)) };
    let long = |m: usize| if m + 1 < at.len() { at[m + 1] - at[m] } else if m > 0 { at[m] - at[m - 1] } else { 50. };
    let mut x: Vec<[f32; MARKS]> = (0..at.len()).map(|m| { let mut r = [0.; MARKS]; for b in 0..3 { r[b] = top(&s.each[b], at[m]); r[3 + b] = top(&s.each[b], at[m] + long(m) / 2.); } r }).collect();
    let loud: Vec<[f32; 3]> = (0..at.len()).map(|m| { let (a, z) = (at[m].max(0.) as usize, ((at[m] + long(m)).max(0.) as usize).min(n)); [0, 1, 2].map(|b| 10. * ((a..z).map(|i| f.power(i, b)).sum::<f32>() / (z.saturating_sub(a)).max(1) as f32 + 1e-7).log10()) }).collect();
    for m in 0..at.len() {
        let over = |a: i32, z: i32, b: usize| { let (a, z) = (a.clamp(0, at.len() as i32) as usize, z.clamp(0, at.len() as i32) as usize); if z > a { loud[a..z].iter().map(|l| l[b]).sum::<f32>() / (z - a) as f32 } else { loud[m][b] } };
        let i = m as i32;
        x[m][6] = (0..3).map(|b| (over(i, i + 4, b) - over(i - 4, i, b)).abs().min(12.)).sum::<f32>() / 6.;
        for b in 0..3 {
            x[m][7 + b] = ((loud[m][b] - over(i - 2, i + 3, b)) / 3.).clamp(-3., 3.);
        }
    }
    // a busy song counts as much as a sparse one
    for k in 0..6 {
        let usual = x.iter().map(|r| r[k]).sum::<f32>() / x.len().max(1) as f32 + 0.2;
        x.iter_mut().for_each(|r| r[k] = (r[k] / usual).min(4.));
    }
    x
}

impl Grid {
    /// `drops`: when it drops, and how much that counts.
    pub fn of(f: &Fine, drops: &[(f32, f32)]) -> Self {
        Self::with(f, drops, &TUNED)
    }
    #[doc(hidden)]
    pub fn with(f: &Fine, hints: &[(f32, f32)], k: &[f32; 13]) -> Self {
        let n = f.grains();
        if n < 800 {
            return Self::default();
        }
        let w = k;
        let s = Starts::of(f, w);
        // smoothed a little: a beat may come a few hundredths early or late
        let soft = |v: &[f32]| -> Vec<f32> { (0..n).map(|i| { let g = |d: i32| v[(i as i32 + d).clamp(0, n as i32 - 1) as usize]; 0.30 * g(0) + 0.23 * (g(-1) + g(1)) + 0.12 * (g(-2) + g(2)) }).collect() };
        let on = soft(&s.all);
        // ---- how fast it goes, second by second: the same tempo has to fit two, four and eight beats later as well
        let looks = ((n as f32 / HZ / HOP).ceil() as usize).max(1);
        let half = (LOOK * HZ / 2.) as i32;
        let judged: Vec<[f32; KINDS]> = (0..looks)
            .map(|l| {
                let c = ((l as f32 + 0.5) * HOP * HZ) as i32;
                let (a, z) = ((c - half).max(0) as usize, ((c + half).max(0) as usize).min(n));
                let v = &on[a..z];
                let mid = mean(v);
                let v: Vec<f32> = v.iter().map(|x| x - mid).collect();
                let zero = v.iter().map(|x| x * x).sum::<f32>().max(1e-6) / v.len() as f32;
                let most = (v.len() * 3 / 4).min(640);
                let ac: Vec<f32> = (0..=most).map(|k| if v.len() <= k { 0. } else { v[k..].iter().zip(&v).map(|(a, b)| a * b).sum::<f32>() / (v.len() - k) as f32 / zero }).collect();
                let at = |p: f32| { let i = p as usize; if i + 1 > most { 0. } else { ac[i] * (1. - p.fract()) + ac[i + 1] * p.fract() } };
                std::array::from_fn(|k| {
                    let p = period(k);
                    let fit = at(p) + w[2] * at(2. * p) + w[3] * at(3. * p) + w[4] * at(4. * p) + w[5] * at(8. * p) - w[6] * at(1.5 * p).max(0.) - w[7] * at(p / 1.5).max(0.) - w[8] * at(p / 0.75).max(0.);
                    let taste = (-0.5 * ((p * w[9] / 60. / HZ).log2() / w[10]).powi(2)).exp();
                    fit.max(0.) * taste
                })
            })
            .collect();
        // the way through all of them that changes the least
        let mut road: Vec<[f32; KINDS]> = vec![judged[0]];
        let mut from: Vec<[u8; KINDS]> = vec![[0; KINDS]];
        for j in &judged[1..] {
            let last = road.last().unwrap();
            let (top, best) = last.iter().enumerate().fold((0, f32::MIN), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
            let mut now = [0.; KINDS];
            let mut way = [0u8; KINDS];
            for k in 0..KINDS {
                let (mut b, mut i) = (best - w[12], top); // it can always start over somewhere else, at a price
                for d in -3i32..=3 {
                    let q = k as i32 + d;
                    if (0..KINDS as i32).contains(&q) && last[q as usize] - 0.10 * d.abs() as f32 > b {
                        (b, i) = (last[q as usize] - 0.10 * d.abs() as f32, q as usize);
                    }
                }
                now[k] = b + j[k];
                way[k] = i as u8;
            }
            road.push(now);
            from.push(way);
        }
        let mut k = road.last().unwrap().iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|x| x.0).unwrap_or(0);
        let mut kinds = vec![0; looks];
        for l in (0..looks).rev() {
            kinds[l] = k;
            k = from[l][k] as usize;
        }
        let pace = |i: usize| { let x = (i as f32 / HZ / HOP - 0.5).clamp(0., looks as f32 - 1.); let (a, f) = (x as usize, x.fract()); let b = (a + 1).min(looks - 1); let (p, q) = (period(kinds[a]), period(kinds[b])); if (p / q).ln().abs() > 0.05 { if f < 0.5 { p } else { q } } else { p * (1. - f) + q * f } };
        // ---- the beats: the way through everything that starts whose steps are the most even
        let even = w[11];
        let mut sum = vec![0f32; n];
        let mut back = vec![u32::MAX; n];
        for i in 0..n {
            let p = pace(i);
            let (a, z) = (i as i32 - (p * 1.6) as i32, i as i32 - (p * 0.62) as i32);
            let mut best = (0., u32::MAX);
            for j in a.max(0)..=z {
                let r = ((i as i32 - j) as f32 / p).ln();
                let v = sum[j as usize] - even * r * r;
                if v > best.0 {
                    best = (v, j as u32);
                }
            }
            sum[i] = on[i] + best.0;
            back[i] = best.1;
        }
        let tail = n.saturating_sub(pace(n - 1) as usize);
        let mut i = (tail..n).max_by(|a, b| sum[*a].total_cmp(&sum[*b])).unwrap_or(n - 1);
        let mut at = vec![i];
        while back[i] != u32::MAX {
            i = back[i] as usize;
            at.push(i);
        }
        at.reverse();
        // ---- machines play evenly: every beat is moved onto the line through the ones around it. People don't: fewer of them
        let raw: Vec<f32> = at.iter().map(|i| { let g = |d: i32| on[(*i as i32 + d).clamp(0, n as i32 - 1) as usize]; let (l, c, r) = (g(-1), g(0), g(1)); let b = l - 2. * c + r; *i as f32 + if b < -1e-4 { (0.5 * (l - r) / b).clamp(-0.5, 0.5) } else { 0. } }).collect();
        let hard: Vec<f32> = at.iter().map(|i| on[*i].min(6.) + 0.05).collect();
        let line = |m: usize, wide: usize| -> (f32, f32) {
            let (a, z) = (m.saturating_sub(wide), (m + wide + 1).min(raw.len()));
            let mut w: Vec<f32> = (a..z).map(|k| hard[k]).collect();
            let mut fit = (raw[m], 0.);
            for _ in 0..3 {
                let (mut s, mut sx, mut sy, mut sxx, mut sxy) = (0f64, 0f64, 0f64, 0f64, 0f64);
                for (k, w) in (a..z).zip(&w) {
                    let (x, y, w) = (k as f64 - m as f64, raw[k] as f64, *w as f64);
                    s += w; sx += w * x; sy += w * y; sxx += w * x * x; sxy += w * x * y;
                }
                let det = s * sxx - sx * sx;
                if det.abs() < 1e-6 {
                    break;
                }
                let (c, g) = ((sxx * sy - sx * sxy) / det, (s * sxy - sx * sy) / det);
                let off = |k: usize| (raw[k] as f64 - c - g * (k as f64 - m as f64)).abs() as f32;
                let left = (a..z).zip(&w).map(|(k, w)| off(k).min(6.).powi(2) * w).sum::<f32>() / w.iter().sum::<f32>().max(1e-3);
                fit = (c as f32, left.sqrt());
                for (k, w) in (a..z).zip(&mut w) {
                    *w = hard[k] / (1. + (off(k) / 1.5).powi(2));
                }
            }
            fit
        };
        let ats: Vec<f32> = (0..raw.len())
            .map(|m| {
                let (far, off) = line(m, 16);
                let (near, _) = line(m, 4);
                let even = ((1.6 - off) / 0.8).clamp(0., 1.);
                near + (far - near) * even
            })
            .collect();
        // ---- how sure: does something really start on them, more than between them?
        let hit = |t: f32| { let i = t.round() as i32; (i - 2..=i + 2).filter_map(|i| on.get(usize::try_from(i).ok()?)).fold(0f32, |a, b| a.max(*b)) };
        let clear: Vec<f32> = (0..ats.len()).map(|m| { let p = pace(ats[m].max(0.) as usize); let (a, z) = (m.saturating_sub(8), (m + 9).min(ats.len())); let b = (a..z).map(|k| hit(ats[k])).sum::<f32>(); let o = (a..z).map(|k| (hit(ats[k] + p * 0.29) + hit(ats[k] + p * 0.71)) / 2.).sum::<f32>(); ((b / (o + 0.3 * (z - a) as f32) - 1.0) / 1.6).clamp(0., 1.) }).collect();
        // ---- the bars: where they start is kept through the song, unless it really speaks for starting over
        let marks = marks(f, &s, &ats);
        let says = |m: usize, off: usize| -> f32 { ONES[(m + off) % 4].iter().zip(&marks[m]).map(|(w, x)| w * x).sum::<f32>() / 24. };
        let mut given = vec![[0f32; 4]; ats.len()];
        for (at, sure) in hints {
            // a drop comes on the first beat of a bar
            if let Some(m) = (0..ats.len()).min_by(|a, b| (ats[*a] - at * HZ).abs().total_cmp(&(ats[*b] - at * HZ).abs())).filter(|m| (ats[*m] - at * HZ).abs() < 14.) {
                given[m][(4 - m % 4) % 4] += sure;
            }
        }
        let mut sum = [0f32; 4];
        let mut way: Vec<[u8; 4]> = vec![];
        for (m, g) in given.iter().enumerate() {
            let (top, best) = sum.iter().enumerate().fold((0, f32::MIN), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
            let mut from = [0u8; 4];
            let mut now = [0f32; 4];
            for o in 0..4 {
                let (v, f) = if best - 7. > sum[o] { (best - 7., top) } else { (sum[o], o) };
                (now[o], from[o]) = (v + says(m, o) + g[o], f as u8);
            }
            sum = now;
            way.push(from);
        }
        let mut o = sum.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|x| x.0).unwrap_or(0);
        let all: f32 = sum.iter().map(|v| (v - sum[o]).exp()).sum();
        let mut of_bar = vec![0u8; ats.len()];
        for m in (0..ats.len()).rev() {
            of_bar[m] = ((m + o) % 4) as u8;
            o = way[m][o] as usize;
        }
        let mut top = clear.clone();
        top.sort_by(f32::total_cmp);
        let trust = ((mean(&top[top.len() / 2..]) - 0.20) / 0.45).clamp(0., 1.);
        // ---- and numbers: a bar that starts early or late, or a drop, skips a few
        let mut num = 64;
        let ticks = (0..ats.len())
            .map(|m| {
                num += (of_bar[m] as i32 - num).rem_euclid(4);
                if hints.iter().any(|(at, _)| (ats[m] - at * HZ).abs() < 14.) && of_bar[m] == 0 {
                    num += (-num).rem_euclid(32);
                }
                num += 1;
                Tick { at: ats[m] / HZ, of_bar: of_bar[m], num: num - 1 }
            })
            .collect();
        Self { ticks, sure: clear, trust, ones: 1. / all }
    }
    pub fn at(&self, t: f32) -> Option<Here> {
        let k = &self.ticks;
        if k.len() < 16 || self.trust < 0.1 {
            return None;
        }
        let m = k.partition_point(|x| x.at <= t);
        // evened out over the beats around it
        let pace = |m: usize| { let (a, z) = (m.saturating_sub(3), (m + 3).min(k.len() - 1)); (k[z].at - k[a].at) / (z - a) as f32 };
        let (beat, long) = if m == 0 {
            let p = pace(0);
            (k[0].num as f32 + (t - k[0].at) / p, p)
        } else if m == k.len() {
            let p = pace(m - 1);
            (k[m - 1].num as f32 + (t - k[m - 1].at) / p, p)
        } else {
            (k[m - 1].num as f32 + (t - k[m - 1].at) / (k[m].at - k[m - 1].at).max(0.05), pace(m))
        };
        // a long way outside of what it knows it doesn't say anything
        let out = (k[0].at - t).max(t - k[k.len() - 1].at).max(0.) / long;
        (out < 40.).then_some(Here { beat: beat.max(0.), bpm: 60. / long, sure: self.trust })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Kick on one and three, snare on two and four, hats on the eighths, a longer note on every one; `from`: when it starts.
    fn song(bpm: f32, from: f32, secs: f32, gap: std::ops::Range<f32>) -> Fine {
        let mut f = Fine::default();
        let g: Vec<u8> = (0..(secs * HZ) as usize)
            .flat_map(|i| {
                let t = i as f32 / HZ - from;
                let b = t * bpm / 60.;
                let hit = |every: f32, at: f32, fast: f32, loud: f32| { let x = (b - at).rem_euclid(every) * 60. / bpm; if b < at || gap.contains(&(t + from)) { 0. } else { loud * (-x * fast).exp() } };
                let v = [hit(2., 0., 14., 0.5) + hit(4., 0., 3., 0.3) + 0.004, hit(2., 1., 18., 0.4) + hit(4., 0., 1.5, 0.12) + 0.01, hit(0.5, 0., 40., 0.12) + hit(2., 1., 22., 0.2) + 0.002];
                v.map(|a| ((20. * a.log10() + 80.) / 0.4).clamp(0., 250.) as u8)
            })
            .collect();
        f.put(0., &g);
        f
    }
    #[test]
    fn every_beat_is_where_it_is() {
        for (bpm, from) in [(76., 0.4), (92., 1.13), (104., 0.), (124., 2.21), (128., 0.5), (140., 0.77), (150., 0.3), (174., 1.)] {
            let g = Grid::of(&song(bpm, from, 60., 0.0..0.0), &[]);
            assert!(g.trust > 0.7, "{bpm}: {}", g.trust);
            for t in [12.0f32, 20.3, 33.33, 47.7] {
                let h = g.at(t).unwrap();
                let times = (h.bpm / bpm).log2().round().exp2();
                assert!((h.bpm / bpm / times - 1.).abs() < 0.01, "{bpm} heard as {}", h.bpm);
                let want = (t - from) * bpm / 60. * times;
                let d = (h.beat - want).rem_euclid(1.);
                assert!(d.min(1. - d) * 60. / h.bpm < 0.018, "{bpm} at {t}: {} should be {want}", h.beat);
            }
        }
    }
    #[test]
    fn it_goes_on_through_a_silence_and_bars_start_where_they_start() {
        let g = Grid::of(&song(126., 0.5, 80., 30.0..37.6), &[(0.5 + 64. * 60. / 126., 3.)]);
        for t in [10.0f32, 25., 33.3, 36., 50., 70.] {
            let (b, want) = (g.at(t).unwrap().beat, (t - 0.5) * 126. / 60.);
            let d = (b - want).rem_euclid(4.);
            assert!(d.min(4. - d) < 0.05, "at {t}: {b}, should be {want}");
        }
        // and the drop is the first of thirty-two
        let b = g.at(0.5 + 64. * 60. / 126. + 0.01).unwrap().beat.rem_euclid(32.);
        assert!(b < 0.1 || b > 31.95, "{b}");
        assert!(Grid::default().at(3.).is_none());
    }
}
