//! A song you skip doesn't just stop: its last beat comes back a few times, thinner and quieter, while the next one gets
//! ready. A DJ's way out of a song.

use crate::resample::Resample;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A beat that sounds good repeated, from the times (in song seconds) beats were heard at.
pub fn beat_of(hits: &[f32]) -> f32 {
    let mut gaps: Vec<f32> = hits.windows(2).map(|w| w[1] - w[0]).filter(|g| (0.2..2.).contains(g)).collect();
    if gaps.len() < 5 {
        return 0.45;
    }
    // counted as if every gap were one beat long
    for g in &mut gaps {
        while *g > 0.62 {
            *g /= 2.;
        }
        while *g < 0.31 {
            *g *= 2.;
        }
    }
    gaps.sort_by(f32::total_cmp);
    gaps[gaps.len() / 2]
}

/// What's left of a song: `last` is its last beat as it was heard.
pub fn away(last: &[[f32; 2]], rate: f32) -> Vec<[f32; 2]> {
    let n = last.len();
    if n < (rate * 0.1) as usize {
        return vec![];
    }
    let edge = ((rate * 0.006) as usize).min(n / 4);
    let mut from: Vec<[f32; 2]> = last.iter().enumerate().map(|(i, f)| {
        let k = (i.min(n - 1 - i) as f32 / edge as f32).min(1.);
        f.map(|x| x * k)
    }).collect();
    let mut out = Vec::with_capacity(n * 6);
    let mut loud = 0.72f32;
    for turn in 0..6 {
        // each time it loses some bass and some air
        let (hp, lp) = (90. * 1.75f32.powi(turn), 9000. * 0.72f32.powi(turn));
        let (a, b) = (1. - (-std::f32::consts::TAU * hp / rate).exp(), 1. - (-std::f32::consts::TAU * lp / rate).exp());
        for c in 0..2 {
            let (mut low, mut dull) = (0f32, 0f32);
            for f in from.iter_mut() {
                low += (f[c] - low) * a;
                dull += (f[c] - low - dull) * b;
                f[c] = dull;
            }
        }
        // and leans to one side, then the other
        let lean = [0., 0.35, -0.35, 0.45, -0.45, 0.][turn as usize];
        let side = [1. - f32::max(lean, 0.), 1. + f32::min(lean, 0.)];
        out.extend(from.iter().map(|f| [f[0] * loud * side[0], f[1] * loud * side[1]]));
        loud *= 0.58;
    }
    // the very end fades: nothing is left to click
    let (m, fade) = (out.len(), n.min(out.len()));
    for (i, f) in out[m - fade..].iter_mut().enumerate() {
        let k = 1. - i as f32 / fade as f32;
        *f = f.map(|x| x * k);
    }
    out
}

static TURN: AtomicU32 = AtomicU32::new(0);

/// Play it on its own way to the speakers. `late`: how long ago the song stopped. A newer one ends an older one.
pub fn play(sound: Vec<[f32; 2]>, rate: u32, late: Duration, volume: f32) {
    if sound.is_empty() || volume <= 0. {
        return;
    }
    let me = TURN.fetch_add(1, Relaxed) + 1;
    let _ = std::thread::Builder::new().name("lamp-echo".into()).spawn(move || {
        if let Err(e) = run(sound, rate, late, volume, me) {
            tracing::debug!("echo: {e:#}");
        }
    });
}
fn run(sound: Vec<[f32; 2]>, rate: u32, late: Duration, volume: f32, me: u32) -> anyhow::Result<()> {
    let began = std::time::Instant::now();
    let d = cpal::default_host().default_output_device().ok_or_else(|| anyhow::anyhow!("no sound card"))?;
    let c = d.default_output_config()?;
    let (to, ch) = (c.sample_rate().0, c.channels() as usize);
    let mut out = vec![];
    Resample::new(rate, to).run(&sound, &mut out);
    let len = Duration::from_secs_f32(out.len() as f32 / to as f32);
    // it starts where it would be by now, so it stays on the beat
    let skip = ((late + began.elapsed()).as_secs_f32() * to as f32) as usize;
    let edge = to as usize / 200;
    let left = Arc::new(Mutex::new(out.into_iter().skip(skip).enumerate().map(move |(i, f)| f.map(|x| x * volume * (i as f32 / edge as f32).min(1.)))));
    let done = Arc::new(AtomicBool::new(false));
    let cfg: cpal::StreamConfig = c.clone().into();
    // a newer one takes over: this one is gone within a few milliseconds
    macro_rules! stream {
        ($t:ty, $conv:expr) => {{
            let (left, done) = (left.clone(), done.clone());
            let (mut open, step) = (1f32, 1. / edge as f32);
            d.build_output_stream(
                &cfg,
                move |data: &mut [$t], _| {
                    let mut l = left.lock().unwrap();
                    let over = TURN.load(Relaxed) != me;
                    for f in data.chunks_mut(ch.max(1)) {
                        if over {
                            open = (open - step).max(0.);
                        }
                        let s = match l.next() {
                            Some(s) if open > 0. => s.map(|x| x * open),
                            _ => {
                                done.store(true, Relaxed);
                                [0.; 2]
                            }
                        };
                        let conv = $conv;
                        for (k, o) in f.iter_mut().enumerate() {
                            *o = conv(match (ch, k) { (1, _) => (s[0] + s[1]) * 0.5, (_, 0 | 1) => s[k], _ => 0. }.clamp(-1., 1.));
                        }
                    }
                },
                |e| tracing::debug!("echo: {e}"),
                None,
            )?
        }};
    }
    let s = match c.sample_format() {
        cpal::SampleFormat::F32 => stream!(f32, |s: f32| s),
        cpal::SampleFormat::I16 => stream!(i16, |s: f32| (s * i16::MAX as f32) as i16),
        cpal::SampleFormat::I32 => stream!(i32, |s: f32| (s as f64 * i32::MAX as f64) as i32),
        o => anyhow::bail!("this sound card wants {o:?}"),
    };
    s.play()?;
    while !done.load(Relaxed) && began.elapsed() < len + Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(40));
    }
    // what's still on its way to the speakers
    std::thread::sleep(Duration::from_millis(120));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_the_beat_and_dies_away() {
        // 128 a minute, one missed and one heard twice
        let mut hits: Vec<f32> = (0..16).filter(|i| *i != 7).map(|i| i as f32 * 60. / 128.).collect();
        hits.insert(5, hits[4] + 0.05);
        assert!((beat_of(&hits) - 60. / 128.).abs() < 0.03, "{}", beat_of(&hits));
        assert_eq!(beat_of(&[1., 2.]), 0.45);
        let rate = 48_000.;
        let last: Vec<[f32; 2]> = (0..22_500).map(|i| [(i as f32 * 0.04).sin() * 0.8; 2]).collect();
        let a = away(&last, rate);
        let loud = |k: usize| a[k * 22_500..(k + 1) * 22_500].iter().map(|f| f[0].abs().max(f[1].abs())).fold(0f32, f32::max);
        assert!(loud(0) > 0.3 && loud(0) < 0.8);
        assert!((1..6).all(|k| loud(k) < loud(k - 1)), "{:?}", (0..6).map(loud).collect::<Vec<_>>());
        assert!(a.last().unwrap()[0].abs() < 1e-3 && a[0][0].abs() < 1e-3);
        // no jump bigger than the tone itself makes
        assert!(a.windows(2).all(|w| (w[1][0] - w[0][0]).abs() < 0.06));
        assert!(away(&last[..100], rate).is_empty());
    }
}
