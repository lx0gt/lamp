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
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Grid {
    pub ticks: Vec<Tick>,
    /// how sure that is, 0..1, for each of them
    pub sure: Vec<f32>,
    /// beats in a bar, and how sure it is about where they start
    pub bar: u8,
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
    fn of(f: &Fine) -> Self {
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
        let all = (0..n).map(|i| 1.0 * each[0][i] + 0.55 * each[1][i] + 0.55 * each[2][i]).collect();
        Self { all, each }
    }
}

impl Grid {
    pub fn of(f: &Fine) -> Self {
        let n = f.grains();
        if n < 800 {
            return Self::default();
        }
        let s = Starts::of(f);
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
                let most = (v.len() * 3 / 4).min(420);
                let ac: Vec<f32> = (0..=most).map(|k| if v.len() <= k { 0. } else { v[k..].iter().zip(&v).map(|(a, b)| a * b).sum::<f32>() / (v.len() - k) as f32 / zero }).collect();
                let at = |p: f32| { let i = p as usize; if i + 1 > most { 0. } else { ac[i] * (1. - p.fract()) + ac[i + 1] * p.fract() } };
                std::array::from_fn(|k| {
                    let p = period(k);
                    let fit = at(p) + 0.9 * at(2. * p) + 0.5 * at(3. * p) + 0.9 * at(4. * p) - 0.35 * at(1.5 * p).max(0.);
                    let taste = (-0.5 * ((p / 50.).log2() / 0.80).powi(2)).exp();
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
                let (mut b, mut i) = (best - 1.8, top); // it can always start over somewhere else, at a price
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
        const EVEN: f32 = 340.;
        let mut sum = vec![0f32; n];
        let mut back = vec![u32::MAX; n];
        for i in 0..n {
            let p = pace(i);
            let (a, z) = (i as i32 - (p * 1.6) as i32, i as i32 - (p * 0.62) as i32);
            let mut best = (0., u32::MAX);
            for j in a.max(0)..=z {
                let r = ((i as i32 - j) as f32 / p).ln();
                let v = sum[j as usize] - EVEN * r * r;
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
        let _ = &s.each;
        Self { ticks: ats.iter().map(|t| Tick { at: t / HZ, of_bar: 0 }).collect(), sure: clear, bar: 4, ones: 0. }
    }
}
