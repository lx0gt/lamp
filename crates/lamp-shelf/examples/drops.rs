//! `drops song.f32 ...`: how far from the real thing the visuals land a drop, in thousandths of a second (44.1 kHz stereo floats, raw).
//! WEB=1: the way YouTube Music's page hears a song before it plays, instead of lamp's own player.
use lamp_core::{shape::{thirds, Shape, STEP}, sound::Ear, tempo::{Size, Tempo}};
use lamp_shelf::viz::Show;
const SCREEN: f32 = 0.035;

/// How loud the deepest part is, every 2 ms: fine enough to see a kick start.
fn deep(s: &[f64]) -> Vec<f32> {
    let k = 1. - (-2. * std::f64::consts::PI * 140. / 44_100f64).exp();
    let (mut a, mut b) = (0f64, 0f64);
    s.chunks_exact(2).map(|f| { a += ((f[0] + f[1]) * 0.5 - a) * k; b += (a - b) * k; b }).collect::<Vec<_>>().chunks(88).map(|c| (c.iter().map(|v| v * v).sum::<f64>() / c.len() as f64).sqrt() as f32).collect()
}
/// The first kick of what stays loud, near `at`.
fn truth(d: &[f32], at: f32) -> f32 {
    let i0 = (at * 501.).round() as i32;
    let mean = |a: i32, b: i32| { let (a, b) = (a.max(0) as usize, (b.max(0) as usize).min(d.len())); if a >= b { 0. } else { d[a..b].iter().sum::<f32>() / (b - a) as f32 } };
    let best = (i0 - 260..i0 + 260).filter(|i| *i > 60).map(|i| (mean(i, i + 30) - mean(i - 40, i - 2) + 0.8 * (mean(i, i + 900) - mean(i - 400, i)), i)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    best.1 as f32 / 501.
}
/// What ahead.js sends: the loudest of two looks into each tenth of a second.
fn web(s: &[f64]) -> Shape {
    const N: usize = 4096;
    let m: Vec<f32> = s.chunks_exact(2).map(|f| ((f[0] + f[1]) * 0.5) as f32).collect();
    let win: Vec<f32> = (0..N).map(|i| { let x = 2. * std::f32::consts::PI * i as f32 / N as f32; 0.42 - 0.5 * x.cos() + 0.08 * (2. * x).cos() }).collect();
    let edge = |k: usize| 34. * (15000f32 / 34.).powf(k as f32 / 32.);
    let hz = 44_100. / N as f32;
    let look = |end: usize| -> [f32; 32] {
        let (mut re, mut im): (Vec<f32>, Vec<f32>) = ((0..N).map(|i| (end + i).checked_sub(N).and_then(|k| m.get(k)).map_or(0., |v| v * win[i])).collect(), vec![0.; N]);
        fft(&mut re, &mut im);
        std::array::from_fn(|k| { let a = ((edge(k) / hz) as usize).max(1); let b = ((edge(k + 1) / hz).ceil() as usize).max(a + 1); let p = (a..b).map(|i| re[i] * re[i] + im[i] * im[i]).fold(0., f32::max); ((10. * (p / N as f32 / N as f32 + 1e-20).log10() + 100.) / 70. * 255.).clamp(0., 255.) })
    };
    let mut sh = Shape::default();
    for c in 0..(m.len() as f32 / 44_100. / STEP) as usize {
        let t = c as f32 * STEP;
        let (x, y) = (look(((t + STEP * 0.6) * 44_100.) as usize), look(((t + STEP * 1.1) * 44_100.) as usize));
        let b: Vec<f32> = (0..32).map(|k| { let v = x[k].max(y[k]).round(); if v == 0. { 0. } else { ((v / 255. * 70. - 86.5 + k as f32 * 0.5 + 58.) / 58.).clamp(0., 1.) } }).collect();
        sh.put(t + STEP * 0.5, thirds(&b));
    }
    sh
}
/// What sound.js sends while it plays: some fifty looks a second, each a little of the one before.
fn page(s: &[f64]) -> Vec<(f32, lamp_core::sound::Heard)> {
    const N: usize = 4096;
    let m: Vec<f32> = s.chunks_exact(2).map(|f| ((f[0] + f[1]) * 0.5) as f32).collect();
    let win: Vec<f32> = (0..N).map(|i| { let x = 2. * std::f32::consts::PI * i as f32 / N as f32; 0.42 - 0.5 * x.cos() + 0.08 * (2. * x).cos() }).collect();
    let edge = |k: usize| 34. * (15000f32 / 34.).powf(k as f32 / 32.);
    let hz = 44_100. / N as f32;
    let (mut held, mut normal) = (vec![0f32; N / 2], lamp_core::sound::Normal::default());
    let step = 1024;
    (1..m.len() / step).map(|c| {
        let end = c * step;
        let (mut re, mut im): (Vec<f32>, Vec<f32>) = ((0..N).map(|i| (end + i).checked_sub(N).and_then(|k| m.get(k)).map_or(0., |v| v * win[i])).collect(), vec![0.; N]);
        fft(&mut re, &mut im);
        for (i, h) in held.iter_mut().enumerate() { *h = *h * 0.62 + 0.38 * re[i].hypot(im[i]) / N as f32; }
        let b: [f32; 32] = std::array::from_fn(|k| {
            let a = ((edge(k) / hz) as usize).max(1);
            let z = ((edge(k + 1) / hz).ceil() as usize).max(a + 1).min(N / 2);
            let v = (((20. * held[a..z].iter().fold(0f32, |x, y| x.max(*y)).max(1e-9).log10() + 100.) / 70.) * 255.).clamp(0., 255.).round();
            if v == 0. { 0. } else { ((v / 255. * 70. - 86.5 + k as f32 * 0.5 + 58.) / 58.).clamp(0., 1.) }
        });
        (end as f32 / 44_100., normal.read(b, [0.; lamp_core::sound::WAVE], step as f32 / 44_100., Some(false)))
    }).collect()
}
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let bits = n.trailing_zeros();
    for i in 0..n { let j = i.reverse_bits() >> (usize::BITS - bits); if j > i { re.swap(i, j); im.swap(i, j); } }
    let mut len = 2;
    while len <= n {
        let a = -2. * std::f32::consts::PI / len as f32;
        for i in (0..n).step_by(len) { for k in 0..len / 2 { let (c, s) = ((a * k as f32).cos(), (a * k as f32).sin()); let (p, q) = (i + k, i + k + len / 2); let (x, y) = (re[q] * c - im[q] * s, re[q] * s + im[q] * c); re[q] = re[p] - x; im[q] = im[p] - y; re[p] += x; im[p] += y; } }
        len *= 2;
    }
}
fn main() -> anyhow::Result<()> {
    let from_page = std::env::var("WEB").is_ok();
    let (mut off, mut planned) = (vec![], vec![]);
    for f in std::env::args().skip(1) {
        let raw = std::fs::read(&f)?;
        let s: Vec<f64> = raw.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64).collect();
        let (d, dt) = (deep(&s), 1. / 60.);
        let mut all = vec![];
        let mut when = vec![];
        if from_page {
            for (t, h) in page(&s) { when.push(t); all.push(h); }
        } else {
            Ear::new(44_100.).listen(&s, 1., |i, h| { when.push(i as f32 / 44_100.); all.push(h); });
        }
        let mut shape = if from_page { web(&s) } else { let mut x = Shape::default(); all.iter().zip(&when).for_each(|(h, t)| x.put(*t, thirds(&h.spec))); x };
        let plan = shape.plan();
        println!("{}", f.rsplit('/').next().unwrap());
        let (mut tempo, mut size, mut sho) = (Tempo::default(), Size::default(), Show::default());
        sho.plan = std::sync::Arc::new(plan.clone());
        let (mut up, mut landed) = (false, 0f32);
        let mut hits: Vec<(f32, f32, f32, bool, f32)> = vec![];
        let (mut was, mut beats) = (0f32, vec![]);
        for (i, h) in all.iter().enumerate() {
            let (t, dt) = (when[i], if i > 0 { when[i] - when[i - 1] } else { dt });
            let b = tempo.hear(&h.spec, dt);
            sho.follow(b, size.hear(&h.spec, dt));
            sho.lift = size.lift;
            sho.low = thirds(&h.spec)[0];
            sho.place(t);
            if h.beat { sho.beat(); }
            sho.step(dt, h.bass, 1., true);
            // how far the beat itself is from the kicks
            if sho.phase < was - 0.5 && b.sure > 0.2 {
                let i = ((t + SCREEN) * 501.) as i32;
                let m = |a: i32, b: i32| { let (a, b) = (a.max(0) as usize, (b.max(0) as usize).min(d.len())); if a >= b { 0. } else { d[a..b].iter().sum::<f32>() / (b - a) as f32 } };
                if let Some((up, k)) = (i - 70..i + 70).map(|k| (m(k, k + 15) - m(k - 15, k), k)).max_by(|a, b| a.0.total_cmp(&b.0)) { if up > 0.04 { beats.push((i - k) as f32 / 0.501); } }
            }
            was = sho.phase;
            up |= sho.leap[0] > 0.5;
            if up && sho.leap[0] < 0.08 { (up, landed) = (false, t); if let Some(l) = hits.last_mut() { if l.1 == 0. { l.1 = t; } } }
            if sho.since_drop == 0. { hits.push((t, if t - landed < 0.1 { landed } else { 0. }, b.bpm, b.sure > 0.2, b.phase)); }
        }
        beats.sort_by(|a, b| a.total_cmp(b));
        if beats.len() > 8 { println!("  {} beats, from the kick: middle {:+.0} ms, half of them {:+.0} to {:+.0}", beats.len(), beats[beats.len() / 2], beats[beats.len() / 4], beats[beats.len() * 3 / 4]); }
        for p in &plan.drops {
            let real = truth(&d, p.at);
            let ms = |t: f32| ((t + SCREEN - real) * 1000.).round();
            planned.push((p.at - real) * 1000.);
            match hits.iter().find(|h| (h.0 - real).abs() < 0.8) {
                Some(h) => { off.push(ms(h.0)); println!("  drop {real:6.2}  written down {:+5.0}  on screen {:+5.0} ms  feet down {}  ({:.0} bpm{})", (p.at - real) * 1000., ms(h.0), if h.1 > 0. { format!("{:+.0}", ms(h.1)) } else { "-".into() }, h.2, if h.3 { "" } else { ", beat not known" }); }
                None => println!("  drop {real:6.2}  written down {:+5.0}  MISSED", (p.at - real) * 1000.),
            }
        }
    }
    let sum = |l: &mut Vec<f32>| { l.sort_by(f32::total_cmp); let m = l.iter().sum::<f32>() / l.len().max(1) as f32; format!("middle {:+.0}, mean {m:+.0}, spread {:.0}, worst {:.0}", l.get(l.len() / 2).unwrap_or(&0.), (l.iter().map(|v| (v - m).powi(2)).sum::<f32>() / l.len().max(1) as f32).sqrt(), l.iter().fold(0f32, |a, b| a.max(b.abs()))) };
    println!("written down: {}\non screen:    {}", sum(&mut planned), sum(&mut off));
    Ok(())
}
