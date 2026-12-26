//! `beats_kept cache/`: what `grid.rs` makes of songs lamp has kept (its fine-* and shape2-* files).
use lamp_core::{fine::Fine, shape::Shape};
fn main() {
    let d = std::env::args().nth(1).unwrap();
    for e in std::fs::read_dir(&d).unwrap().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        let Some(k) = n.strip_prefix("fine-") else { continue };
        let (Ok(f), Ok(s)) = (std::fs::read(e.path()), std::fs::read(format!("{d}/shape2-{k}"))) else { continue };
        let (f, mut s) = (Fine::from_bytes(&f), Shape::from_bytes(&s));
        let t = std::time::Instant::now();
        let p = s.plan().sharpen(&f).beats(&f);
        let g = &p.grid;
        let shifts = g.ticks.windows(2).filter(|w| w[1].of_bar != (w[0].of_bar + 1) % 4).count();
        let on: Vec<String> = p.drops.iter().map(|d| { let b = g.ticks.iter().min_by(|a, b| (a.at - d.at).abs().total_cmp(&(b.at - d.at).abs())); b.map_or("-".into(), |b| format!("{:.1}: {} {:+.0}ms", d.at, b.of_bar + 1, (d.at - b.at) * 1000.)) }).collect();
        let mid = f.grains() as f32 / 200.;
        println!("{k:.18} {:5.0}s known {:5.0}  bpm {:6.1}  trust {:.2} ones {:.2} shifts {shifts}  {:?}  drops {}", f.grains() as f32 / 100., f.seconds(), g.at(mid).map_or(0., |h| h.bpm), g.trust, g.ones, t.elapsed(), on.join("  "));
    }
}
