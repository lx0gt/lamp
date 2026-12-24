//! `space out_dir`: writes the responses as sound files, and what they should do to a tone (for testing the web players).
use lamp_core::space::{response, wav, Wish, AROUND, ROOMS};
fn main() {
    let out = std::env::args().nth(1).unwrap_or("/tmp/space".into());
    std::fs::create_dir_all(&out).unwrap();
    for (room, around) in ROOMS.iter().map(|r| (*r, "")).chain(AROUND.iter().map(|a| ("", *a))) {
        let r = response(&Wish { phones: None, room: room.into(), around: around.into() }, 48_000.).unwrap();
        let at = |c: usize, hz: f64| {
            let (a, b) = r[c].iter().enumerate().fold((0., 0.), |(a, b), (i, v)| { let t = std::f64::consts::TAU * hz * i as f64 / 48_000.; (a + *v as f64 * t.cos(), b + *v as f64 * t.sin()) });
            a.hypot(b)
        };
        let (w, gain) = wav(&r, 48_000);
        std::fs::write(format!("{out}/{room}{around}.wav"), &w).unwrap();
        println!("{room}{around}|{gain}|{}|{:.4}|{:.4}", w.len(), at(0, 440.), at(1, 440.));
    }
}
