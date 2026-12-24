//! `files folder...`: what lamp finds in there, then a few seconds of each song.
use lamp_audio::{player::*, shelf};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
fn main() {
    tracing_subscriber::fmt().init();
    let dirs: Vec<std::path::PathBuf> = std::env::args().skip(1).map(|a| a.into()).collect();
    let keep = std::env::temp_dir().join("lamp-files-test");
    for _ in 0..2 {
        let t = Instant::now();
        let l = shelf::scan(&dirs, &keep);
        println!("{} songs in {:?}", l.len(), t.elapsed());
    }
    let l = shelf::kept(&keep);
    let (tx, rx) = channel();
    let p = Player::new(move |e| {
        let _ = tx.send(e);
    });
    p.set_volume(0.5);
    for s in &l {
        println!("\n{:?} by {:?} ({}) on {:?} {:?} #{}.{} {:?} {}s cover {} lossless {} lyrics {:?}", s.track.title, s.track.artists, s.by, s.track.album, s.year, s.disc, s.number, s.track.id.rsplit('/').next().unwrap(), s.track.duration_ms.unwrap_or(0) as f64 / 1000., s.track.artwork.is_some(), s.lossless, shelf::lyrics(s.track.id.as_ref()).map(|l| l.len()));
        p.load(&s.track.id, 0.);
        let t = Instant::now();
        let mut step = 0;
        let mut looked = 0;
        while t.elapsed() < Duration::from_secs(5) {
            while let Ok(e) = rx.recv_timeout(Duration::from_millis(50)) {
                match e {
                    Event::Ahead { bands, at, .. } => { looked += bands.len(); if looked == bands.len() { println!("  {:.2}s: looked ahead from {at}", t.elapsed().as_secs_f32()) } }
                    e => println!("  {:.2}s: {}", t.elapsed().as_secs_f32(), format!("{e:?}").chars().take(150).collect::<String>()),
                }
            }
            let secs = t.elapsed().as_secs_f64();
            if std::env::var("SLOW").is_ok() { println!("    {secs:.2} {:.3}", p.position()); }
            if step == 0 && secs > std::env::var("PAUSE").ok().and_then(|p| p.parse().ok()).unwrap_or(1.5) { println!("  {secs:.2}s: at {:.2}, hears {:?}", p.position(), p.sound.now().map(|h| h.level)); p.pause(); step = 1; }
            if step == 1 && secs > 2.0 { println!("  {secs:.2}s: held at {:.2}", p.position()); p.play(); step = 2; }
            if step == 2 && secs > 2.5 { p.seek(s.track.duration_ms.unwrap_or(9000) as f64 / 1000. - 1.0); step = 3; }
        }
        println!("  looked at {:.1}s of it, ended at {:.2}", looked as f32 / 60., p.position());
    }
}
