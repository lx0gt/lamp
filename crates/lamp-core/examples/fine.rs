//! `fine song.f32[@seconds] ...`: exactly when it drops, up close (44.1 kHz stereo floats, raw). With @seconds: near there.
use lamp_core::{fine::{Fine, Sieve}, shape::{thirds, Shape, STEP}, sound::Ear};
fn main() {
    for a in std::env::args().skip(1) {
        let (f, near) = a.split_once('@').map(|(f, t)| (f.to_string(), t.parse::<f32>().ok())).unwrap_or((a.clone(), None));
        if f.ends_with(".fine") {
            println!("{f} {:?}", Fine::from_bytes(&std::fs::read(&f).unwrap()).drop(near.unwrap()));
            continue;
        }
        let s: Vec<f64> = std::fs::read(&f).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64).collect();
        let mut v = Sieve::new(44_100.);
        let g: Vec<u8> = s.chunks_exact(2).filter_map(|c| v.push((c[0] + c[1]) / 2.)).flatten().collect();
        let mut fine = Fine::default();
        fine.put(0., &g);
        let mut sh = Shape::default();
        let mut n = 0;
        Ear::new(44_100.).listen(&s, 1., |_, h| { sh.put(n as f32 / 60., thirds(&h.spec)); n += 1; });
        let _ = STEP;
        let about: Vec<f32> = near.map(|n| vec![n]).unwrap_or_else(|| sh.plan().drops.iter().map(|d| d.at).collect());
        println!("{:<44} {}", f.rsplit('/').next().unwrap(), about.iter().map(|a| format!("{a:.2} -> {:.2}", fine.drop(*a).unwrap_or(-1.))).collect::<Vec<_>>().join("   "));
    }
}
