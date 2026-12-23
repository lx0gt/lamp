//! `walk out_dir [all] [width height] [cover.png...]`: LX22's walk: a wet night while the song goes from quiet to loud, as numbered pictures.
use lamp_shelf::viz::{Sound, Viz};
fn main() -> anyhow::Result<()> {
    let mut a = std::env::args().skip(1);
    let out = a.next().unwrap_or("/tmp/walk".into());
    let all = a.next().is_some_and(|a| a == "all");
    std::fs::create_dir_all(&out)?;
    let mut v = Viz::new()?;
    v.set_colours([0x7a5cff, 0xff3d8b, 0x2fb8ff]);
    v.show(&std::env::var("SCENE").unwrap_or("walk".into()));
    v.finish();
    let mut side = |d| a.next().and_then(|a| a.parse().ok()).unwrap_or(d);
    let (w, h, fps, bpm, mut n) = (side(1280), side(720), 30., 104., 0);
    let long = 18.;
    let covers: Vec<_> = a.filter_map(|f| image::open(f).ok()).map(|p| p.into_rgba8()).collect();
    let mut worn = usize::MAX;
    let t0 = std::time::Instant::now();
    for i in 0..(long * fps) as usize {
        let t = i as f32 / fps;
        let loud = if t < 5. { 0.28 } else if t < 6.5 { 0.28 + 0.11 * (t - 5.) } else if t < 10.5 { 0.72 } else if t < 12.5 { 0.34 } else { 0.74 };
        let at = t * bpm / 60.;
        let wear = (t / long * covers.len() as f32) as usize;
        if wear != worn && wear < covers.len() {
            worn = wear;
            v.set_cover(covers[wear].as_raw(), covers[wear].width(), covers[wear].height());
        }
        let kick = (-at.fract() * 4.).exp();
        let mut s = Sound::pretend(t);
        s.level = loud;
        s.bass = 0.6 + kick * loud * 1.6;
        s.spec = std::array::from_fn(|k| (s.spec[k] * loud * 1.5 + kick * loud * (1. - k as f32 / 8.).max(0.)).min(1.));
        v.hear(s, at.fract() < bpm / 60. / fps);
        if std::env::var("DRIVE").is_ok() {
            use lamp_shelf::drive::Keys;
            let k = |up, down, left, right| Keys { up, down, left, right };
            v.keys(match t {
                t if t < 1.0 => k(true, false, false, false),
                t if t < 2.6 => k(true, false, true, false),
                t if t < 4.0 => k(true, false, false, true),
                t if t < 5.0 => k(true, false, false, false),
                t if t < 9.0 => k(true, false, false, true), // held: all the way round
                t if t < 10.0 => k(true, false, false, false),
                t if t < 12.2 => k(false, true, false, false), // stop, and backwards
                t if t < 13.4 => k(true, false, true, false),
                t if t < 15.2 => k(true, false, false, true),
                _ => k(true, false, true, false),
            });
        }
        v.step(1. / fps, true);
        if !all && !(i % 60 >= 50 && i % 60 <= 54) {
            continue;
        }
        let mut px = v.draw(w, h, 1. / fps)?;
        if all || i % 60 == 54 {
            px.chunks_mut(4).for_each(|p| p.swap(0, 2));
            image::save_buffer(format!("{out}/{n:04}.png"), &px, w, h, image::ColorType::Rgba8)?;
            n += 1;
        }
    }
    println!("{n} pictures in {:.0?}", t0.elapsed());
    Ok(())
}
