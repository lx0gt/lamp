//! The wheel's click: a tiny dry tick, made on the spot (no sound files). The sound device opens on the first
//! click and closes after a few quiet seconds, so lamp doesn't hold it open.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use std::time::Duration;

/// Play one tick. Never blocks; does nothing if there's no sound device.
pub fn play() {
    static TX: OnceLock<mpsc::Sender<()>> = OnceLock::new();
    let tx = TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<()>();
        let _ = std::thread::Builder::new().name("lamp-tick".into()).spawn(move || {
            while rx.recv().is_ok() {
                let hits = Arc::new(AtomicU32::new(1));
                let Some(_stream) = open(hits.clone()) else { continue };
                while rx.recv_timeout(Duration::from_secs(4)).is_ok() {
                    hits.fetch_add(1, Ordering::Relaxed);
                }
            }
        });
        tx
    });
    let _ = tx.send(());
}

fn open(hits: Arc<AtomicU32>) -> Option<cpal::Stream> {
    let dev = cpal::default_host().default_output_device()?;
    let cfg = dev.default_output_config().ok()?;
    if cfg.sample_format() != cpal::SampleFormat::F32 {
        return None; // every shared-mode Windows and Mac device is f32
    }
    let (rate, ch) = (cfg.sample_rate().0 as f32, cfg.channels() as usize);
    let (mut seen, mut t) = (0u32, f32::MAX);
    let stream = dev
        .build_output_stream(
            &cfg.into(),
            move |out: &mut [f32], _| {
                let n = hits.load(Ordering::Relaxed);
                if n != seen {
                    seen = n;
                    t = 0.;
                }
                for f in out.chunks_mut(ch) {
                    let s = if t < 0.03 { sample(t) } else { 0. };
                    t += 1. / rate;
                    f.fill(s);
                }
            },
            |_| {},
            None,
        )
        .ok()?;
    stream.play().ok()?;
    Some(stream)
}

/// A short knock: two damped tones, like a small plastic detent.
fn sample(t: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    ((tau * 2900. * t).sin() * (-t * 620.).exp() + 0.55 * (tau * 1150. * t).sin() * (-t * 340.).exp()) * 0.11
}
