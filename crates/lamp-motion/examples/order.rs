//! Are a film's pictures shown in order and on time? For a film whose pictures carry their number: eight squares, dark
//! or bright. `order http://.../m.m3u8`
use std::time::Instant;
fn main() {
    let (tx, rx) = std::sync::mpsc::channel();
    let p = lamp_motion::Player::start(&std::env::args().nth(1).expect("a film"), 1280, (), move || {
        let _ = tx.send(Instant::now());
    });
    let (mut was, mut last) = (None, None::<Instant>);
    let (mut odd, mut n, mut gaps) = (0, 0, vec![]);
    while n < 300 {
        let Ok(at) = rx.recv_timeout(std::time::Duration::from_secs(8)) else { break };
        let Some(f) = p.take() else { continue };
        let bright = |b: usize| f.px[(230 * f.w as usize + 425 + b * 60) * 4] > 128;
        let id = (0..8).map(|b| (bright(b) as i32) << b).sum::<i32>();
        if was.is_some_and(|w: i32| id != w + 1 && id != 0) {
            odd += 1;
            if odd < 12 {
                println!("after {} comes {id}", was.unwrap());
            }
        }
        was = Some(id);
        if let Some(l) = last.replace(at) {
            gaps.push((at - l).as_secs_f32() * 1000.);
        }
        n += 1;
    }
    gaps.sort_by(f32::total_cmp);
    let q = |f: f32| gaps[((gaps.len() - 1) as f32 * f) as usize];
    println!("{n} pictures, {odd} out of order; between two: {:.1} usually, {:.1} to {:.1} for nine in ten, {:.1} at most", q(0.5), q(0.05), q(0.95), q(1.));
}
