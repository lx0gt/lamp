//! Does anybody in the rave teleport? Songs as raw 44.1 kHz stereo f32: cargo run -p lamp-shelf --example jumps -- a.f32 b.f32
//! Prints, per song, how often somebody moved further between two pictures than a body can.
use lamp_shelf::viz::{Sound, Viz};
fn main() -> anyhow::Result<()> {
    // PLAN=all: the song is known beforehand; PLAN=so-far: only what was heard of it, as on the first play; PLAN=late: all of it, but only after
    // eight seconds; else nothing is. BEATS=dir: when each beat was counted, a file per song
    let plan = std::env::var("PLAN").unwrap_or_default();
    let mut all = (0, 0, 0f32);
    for f in std::env::args().skip(1) {
        let b = std::fs::read(&f)?;
        let pcm: Vec<f64> = b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64).collect();
        let mut heard = vec![];
        lamp_core::sound::Ear::new(44_100.).listen(&pcm, 1., |_, h| heard.push(h));
        let mut fine = lamp_core::fine::Fine::default();
        let mut sieve = lamp_core::fine::Sieve::new(44_100.);
        fine.put(0., &pcm.chunks_exact(2).filter_map(|c| sieve.push((c[0] + c[1]) / 2.)).flatten().collect::<Vec<u8>>());
        let mut shape = lamp_core::shape::Shape::default();
        let mut v = Viz::new()?;
        let mut late = None;
        if plan == "all" || plan == "late" {
            heard.iter().enumerate().for_each(|(i, h)| shape.put(i as f32 / 60., lamp_core::shape::thirds(&h.spec)));
            let p = std::sync::Arc::new(shape.plan().sharpen(&fine).beats(&fine));
            if plan == "all" { v.plan(p) } else { late = Some(p) }
        }
        let mut hits = vec![];
        let (mut was, mut n, mut worst, mut when) = ([0f32; 4], 0, 0f32, vec![]);
        for (i, h) in heard.iter().enumerate() {
            if plan == "so-far" {
                shape.put(i as f32 / 60., lamp_core::shape::thirds(&h.spec));
                if i % 60 == 59 {
                    v.plan(std::sync::Arc::new(shape.plan().sharpen(&fine)));
                }
            }
            if i == 480 {
                late.take().into_iter().for_each(|p| v.plan(p));
            }
            v.place(i as f32 / 60., 1.);
            v.hear(Sound { spec: h.spec, wave: h.wave, bass: h.bass, mid: h.mid, high: h.high, level: h.level }, h.beat);
            v.step(1. / 60., true);
            if v.sho.hit {
                hits.push(format!("{:.3} {} 1", (i + 1) as f32 / 60. + v.sho.ahead() - v.sho.phase * 60. / v.sho.bpm, (v.sho.count as i32).rem_euclid(4) + 1));
            }
            for (k, p) in [(0.1, 0.5, 0.5), (0.3, 0.2, 0.9), (0.02, 0.8, 0.1), (0.6, 0.6, 0.7)].iter().enumerate() {
                let y = v.sho.height(p.0, p.1, p.2);
                let d = (y - was[k]).abs();
                was[k] = y;
                if d > 0.15 && i > 5 {
                    n += 1;
                    if when.last().is_none_or(|w: &f32| i as f32 / 60. - w > 0.3) { when.push((i as f32 / 6.).round() / 10.); }
                }
                worst = worst.max(d);
            }
            if std::env::var("AT").ok().and_then(|a| a.parse::<f32>().ok()).is_some_and(|a| (i as f32 / 60. - a).abs() < 0.35) {
                println!("{:.3} height {:.2} leap {:.2?} phase {:.2} drop {:.2} stomp {:.2}", i as f32 / 60., was[1], v.sho.leap, v.sho.phase, v.sho.since_drop, v.sho.stomp);
            }
        }
        if let Ok(d) = std::env::var("BEATS") {
            std::fs::create_dir_all(&d)?;
            std::fs::write(format!("{d}/{}", f.rsplit('/').next().unwrap().replace(".f32", ".txt")), hits.join("\n"))?;
        }
        all = (all.0 + 1, all.1 + when.len(), all.2.max(worst));
        if n > 0 { println!("{:<40} {:>3} snaps, worst {:.2} m, at {:?}", f.rsplit('/').next().unwrap_or(""), when.len(), worst, &when[..when.len().min(12)]); }
    }
    println!("{} songs, {} snaps, worst {:.2} m", all.0, all.1, all.2);
    Ok(())
}
