//! `gap a b`: plays the end of one song straight into the next, then the end of that one.
use lamp_audio::player::*;
use std::time::{Duration, Instant};
fn main() {
    let f: Vec<String> = std::env::args().skip(1).collect();
    let (tx, rx) = std::sync::mpsc::channel();
    let p = Player::new(move |e| { let _ = tx.send(e); });
    let t = Instant::now();
    p.load(&f[0], f[2].parse().unwrap());
    p.ahead(Some(&f[1]));
    while t.elapsed() < Duration::from_secs(8) {
        while let Ok(e) = rx.recv_timeout(Duration::from_millis(100)) {
            if !matches!(e, Event::Ahead { .. }) { println!("{:.3} {:?} at {:.3}", t.elapsed().as_secs_f32(), e, p.position()); }
            if let Event::Ended { id } = e { if id == f[0] { p.load(&f[1], 0.); } }
        }
        println!("{:.3} at {:.3}", t.elapsed().as_secs_f32(), p.position());
    }
}
