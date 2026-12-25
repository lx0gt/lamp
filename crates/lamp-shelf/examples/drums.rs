//! `drums song.f32 ...`: when somebody drums in a song, a letter for every half second (44.1 kHz stereo floats, raw).
//! `#`: drums and a beat that's known, `d`: drums, `b`: only the beat, `.`: neither. And how deep the lows go.
use lamp_core::{drums::{Drums, Playing}, shape::thirds, sound::Ear, tempo::Tempo};
fn main() {
    for f in std::env::args().skip(1) {
        let s: Vec<f64> = std::fs::read(&f).unwrap().chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64).collect();
        let (mut d, mut p, mut t, mut n) = (Drums::default(), Playing::default(), Tempo::default(), 0);
        let (mut a, mut b, mut c) = (String::new(), String::new(), String::new());
        let (mut hits, mut low) = (0, 0f32);
        Ear::new(44_100.).listen(&s, 1., |_, h| {
            let beat = t.hear(&h.spec, 1. / 60.);
            if d.hear(&h.spec, 1. / 60.) { p.hit(beat.phase); hits += 1; }
            p.step(beat.phase);
            low = low.max(thirds(&h.spec)[0]);
            n += 1;
            if n % 30 == 0 {
                a.push(match (p.on, beat.sure > 0.2) { (true, true) => '#', (true, false) => 'd', (false, true) => 'b', _ => '.' });
                b.push(char::from_digit(hits.min(9), 10).unwrap());
                c.push(['_', '\u{2581}', '\u{2582}', '\u{2583}', '\u{2584}', '\u{2585}', '\u{2586}', '\u{2587}', '\u{2588}'][(low * 8.9) as usize % 9]);
                (hits, low) = (0, 0.);
            }
        });
        println!("{}\n  drums {a}\n  hits  {b}\n  lows  {c}", f.rsplit('/').next().unwrap());
    }
}
