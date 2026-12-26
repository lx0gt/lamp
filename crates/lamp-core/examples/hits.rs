//! How hard each drop of a song hits, out of lamp's own measurements: cargo run -p lamp-core --example hits -- cache/shape2-*
use lamp_core::{fine::Fine, shape::Shape};
fn main() {
    for f in std::env::args().skip(1) {
        let Ok(b) = std::fs::read(&f) else { continue };
        let mut s = Shape::from_bytes(&b);
        let fine = std::fs::read(f.replace("shape2-", "fine-")).map(|b| Fine::from_bytes(&b)).unwrap_or_default();
        let p = s.plan().sharpen(&fine);
        println!("{} {:.0} s, whole {}, peak {:?}", &f[f.len() - 6..], b.len() as f32 / 30., p.whole, p.peak());
        let c = |a: f32, z: f32| { let v: Vec<f32> = b.chunks_exact(3).skip((a.max(0.) * 10.) as usize).take(((z - a) * 10.) as usize).filter(|c| c[0] != 255).map(|c| { let c = [c[0], c[1], c[2]].map(|v| v as f32 / 254.); 0.62 * c[0] + 0.38 * lamp_core::shape::weight(c) }).collect(); v.iter().sum::<f32>() / v.len().max(1) as f32 };
        for d in &p.drops {
            let low = (0..12).map(|k| c(d.at - 1.4 + k as f32 * 0.1, d.at - 1.1 + k as f32 * 0.1)).fold(9f32, f32::min);
            println!("   {:6.2}{} power {:.2} before {:.2} just before {:.2} after 1 s {:.2} after 8 s {:.2}", d.at, if d.exact { "!" } else { " " }, d.power, c(d.at - 8., d.at - 1.), low, c(d.at + 0.05, d.at + 1.05), c(d.at, d.at + 8.));
        }
    }
}
