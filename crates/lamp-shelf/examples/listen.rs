//! `listen song.f32 [every]`: what the visuals make of a song (44.1 kHz stereo floats, raw), as text.
use lamp_shelf::viz::Show;
fn main() -> anyhow::Result<()> {
    let mut a = std::env::args().skip(1);
    let raw = std::fs::read(a.next().unwrap())?;
    let every: usize = a.next().and_then(|a| a.parse().ok()).unwrap_or(30);
    let s: Vec<f64> = raw.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64).collect();
    let mut all = vec![];
    lamp_core::sound::Ear::new(44_100.).listen(&s, 1., |_, h| all.push(h));
    let dt = 1. / 60.;
    // PLAN: with the whole song known beforehand
    let mut shape = lamp_core::shape::Shape::default();
    for (i, h) in all.iter().enumerate() {
        shape.put(i as f32 * dt, lamp_core::shape::thirds(&h.spec));
    }
    let plan = shape.plan();
    let ahead = std::env::var("PLAN").is_ok();
    println!("{:?}", plan.drops);
    let (mut tempo, mut size, mut sho) = (lamp_core::tempo::Tempo::default(), lamp_core::tempo::Size::default(), Show::default());
    if ahead {
        sho.plan = std::sync::Arc::new(plan);
    }
    let bar = |v: f32| "#".repeat((v.clamp(0., 1.) * 20.) as usize);
    for (i, h) in all.iter().enumerate() {
        let b = tempo.hear(&h.spec, dt);
        sho.follow(b, size.hear(&h.spec, dt));
        sho.lift = size.lift;
        sho.place(i as f32 * dt);
        if h.beat {
            sho.beat();
        }
        sho.step(dt, h.bass, 1., true);
        let low = h.spec[..8].iter().sum::<f32>() / 8.;
        if sho.since_drop == 0. {
            println!("{:6.2}  DROP {:.2}", i as f32 * dt, sho.power);
        }
        if i % every == 0 {
            println!("{:6.2} low {low:.2} size {:.2} {:5.1} bpm {:.2} hits {:.2} | {:<20} | build {:<10} groove {:<10} {}", i as f32 * dt, sho.size, b.bpm, b.sure, b.hits, bar(sho.energy), bar(sho.build * 0.5), bar(sho.groove * 0.5), if sho.dark > 0.5 { "dark" } else { "" });
        }
    }
    Ok(())
}
