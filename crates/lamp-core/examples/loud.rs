//! `loud file.f32...`: how loud each two seconds are, the way the show counts it, before anything is cut off at the top.
use lamp_core::{shape, sound};
fn main() {
    for f in std::env::args().skip(1) {
        let raw = std::fs::read(&f).unwrap();
        let s: Vec<f64> = raw.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64).collect();
        let mut all: Vec<Vec<f32>> = vec![];
        let mut n = 0;
        sound::Ear::new(44_100.).listen(&s, 1., |_, h| {
            let k = n / 120;
            if all.len() <= k { all.push(vec![]) }
            all[k].push(shape::weight(shape::thirds(&h.spec)));
            n += 1;
        });
        println!("{:<44}{}", f.rsplit('/').next().unwrap().trim_end_matches(".f32"), all.iter().map(|c| format!("{:3.0}", 100. * c.iter().sum::<f32>() / c.len() as f32)).collect::<Vec<_>>().join(" "));
    }
}
