//! `plan shape-file ...`: what lamp makes of songs it has heard (its own notes, from its cache), as text.
use lamp_core::shape::{weight, Shape, STEP};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let show = a.iter().any(|x| x == "all");
    for f in a.iter().filter(|x| *x != "all") {
        let b = std::fs::read(f).unwrap();
        let mut s = Shape::from_bytes(&b);
        let p = s.plan();
        println!("{} {:.0} s, drops {:?}", f.rsplit('/').next().unwrap(), s.seconds(), p.drops.iter().map(|d| format!("{:.1} ({:.2})", d.at, d.power)).collect::<Vec<_>>());
        if show {
            for (i, c) in b.chunks_exact(30).enumerate() {
                let m: [f32; 3] = std::array::from_fn(|k| c.chunks_exact(3).map(|x| x[k] as f32 / 254.).sum::<f32>() / 10.);
                let t = i as f32 * 10. * STEP;
                println!("{t:5.0} low {:.2} mid {:.2} high {:.2} | {:<36}| {:.2} {}", m[0], m[1], m[2], "#".repeat((m[0] * 36.) as usize), weight(m), p.drops.iter().filter(|d| d.at >= t && d.at < t + 1.).map(|d| format!("<== {:.1}", d.at)).collect::<String>());
            }
        }
    }
}
