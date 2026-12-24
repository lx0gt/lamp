//! `kind file.f32...`: what songs measure (see mood.rs), one to a line, for tools/mood/learn.py. Raw stereo floats at 44.1 kHz.
use lamp_core::{mood::Mood, sound};
fn main() {
    for f in std::env::args().skip(1) {
        let raw = std::fs::read(&f).unwrap();
        let s: Vec<f64> = raw.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64).collect();
        let (mut m, mut n) = (Mood::default(), 0);
        sound::Ear::new(44_100.).listen(&s, 1., |_, h| {
            m.hear(n as f32 / 60., &h.spec);
            n += 1;
        });
        println!("{}{}", f.rsplit('/').next().unwrap().trim_end_matches(".f32"), m.says().map(|v| format!(",{v:.5}")).concat());
    }
}
