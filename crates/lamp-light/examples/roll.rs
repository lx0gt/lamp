//! `roll song.f32 out.ppm [from to]` (44.1 kHz stereo floats): what every lamp does, one row each, a hundredth of a second a pixel;
//! the beats on top. To look at the timing without a room.
use lamp_light::{place::Place, show::Show, song::{About, Known, Taker}};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let b = std::fs::read(&a[0]).unwrap();
    let s: Vec<f32> = b.chunks_exact(8).map(|c| (f32::from_le_bytes(c[..4].try_into().unwrap()) + f32::from_le_bytes(c[4..].try_into().unwrap())) / 2.).collect();
    let secs = s.len() as f32 / 44100.;
    let mut k = Known::new(About { key: a[0].clone(), title: a[0].clone(), genre: std::env::var("GENRE").unwrap_or_default(), seconds: secs, ..Default::default() });
    Taker::new(44100., 0., true).take(&mut k, &s, |_, _| {});
    let song = std::sync::Arc::new(k.work_out());
    let (from, to) = (a.get(2).map_or(0., |v| v.parse().unwrap()), a.get(3).map_or(secs, |v| v.parse().unwrap()));
    let mut w = Show::new(Place::five(8));
    w.play(song.clone());
    let n = ((to - from) * 100.) as usize;
    let (row, rows) = (14, w.place.lamps.len() + 2);
    let mut px = vec![0u8; n * row * rows * 3];
    let mut was = "";
    for i in 0..n {
        let t = from + i as f32 / 100.;
        let l = w.step(t, 0.01, true, None).to_vec();
        if w.doing != was { was = w.doing; print!("{t:.1} {was}  "); }
        let bt = song.beats.at(t).unwrap_or(0.);
        for y in 0..row * rows {
            let c = match y / row {
                0 => { let f = bt.rem_euclid(1.) * 60. / song.beats.bpm; if f < 0.012 { if bt.rem_euclid(4.) < 1. { [255; 3] } else { [120; 3] } } else { [10; 3] } }
                1 => { let e = (song.size(t) * row as f32) as usize; if row - y % row <= e { [70, 60, 50] } else { [0; 3] } }
                k => { let v = l[k - 2]; std::array::from_fn(|j| if y % row == 0 { 0 } else { (v.col[j].powf(0.8) * v.lev.powf(0.7) * 255.) as u8 }) }
            };
            px[(y * n + i) * 3..][..3].copy_from_slice(&c);
        }
    }
    println!();
    std::fs::write(&a[1], [format!("P6 {n} {} 255\n", row * rows).into_bytes(), px].concat()).unwrap();
}
