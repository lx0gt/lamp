//! `skins out_dir cover.png...`: the walk wearing each of these covers, first quiet and then loud.
use lamp_shelf::viz::{Sound, Viz};
fn main() -> anyhow::Result<()> {
    let mut a = std::env::args().skip(1);
    let out = a.next().unwrap_or("/tmp/skins".into());
    std::fs::create_dir_all(&out)?;
    for (n, f) in a.enumerate() {
        let mut v = Viz::new()?;
        let p = image::open(&f)?.into_rgba8();
        v.set_cover(p.as_raw(), p.width(), p.height());
        v.show("walk");
        v.finish();
        let (w, h, fps, bpm) = (640, 360, 30., 104.);
        for i in 0..330 {
            let t = i as f32 / fps;
            let at = t * bpm / 60.;
            let (loud, kick) = (if t < 5. { 0.28 } else { 0.72 }, (-at.fract() * 4.).exp());
            let mut s = Sound::pretend(t);
            s.level = loud;
            s.bass = 0.6 + kick * loud * 1.6;
            s.spec = std::array::from_fn(|k| (s.spec[k] * loud * 1.5 + kick * loud * (1. - k as f32 / 8.).max(0.)).min(1.));
            v.hear(s, at.fract() < bpm / 60. / fps);
            v.step(1. / fps, true);
            if i == 140 || i >= 300 {
                let mut px = v.draw(w, h, 1. / fps)?;
                px.chunks_mut(4).for_each(|p| p.swap(0, 2));
                if i == 140 || i == 329 {
                    image::save_buffer(format!("{out}/{n:03}-{}.png", (i > 200) as u8), &px, w, h, image::ColorType::Rgba8)?;
                }
            }
        }
    }
    Ok(())
}
