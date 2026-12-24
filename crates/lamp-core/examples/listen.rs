//! Hears a file (44.1 kHz, stereo, 32-bit float, raw) as the visuals would, and says what it made of it.
use lamp_core::{sound::Ear, tempo::{Size, Tempo}};
fn main() {
    let raw = std::fs::read(std::env::args().nth(1).expect("a file")).unwrap();
    let s: Vec<f64> = raw.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64).collect();
    let (mut ear, mut tempo, mut size) = (Ear::new(44_100.), Tempo::default(), Size::default());
    let mut n = 0usize;
    println!("t,bpm,phase,sure,size,old,lift");
    let dt = 735. / 44_100.;
    ear.listen(&s, 1., |_, h| {
        n += 1;
        let b = tempo.hear(&h.spec, dt);
        println!("{:.4},{:.2},{:.4},{:.3},{:.3},{},{:.4}", n as f32 * dt, b.bpm, b.phase, b.sure, size.hear(&h.spec, dt), h.beat as u8, size.lift);
    });
}
