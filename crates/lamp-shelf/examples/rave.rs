//! `rave out_dir [cover] [all]`: the rave through a quiet part, a build and a drop, as numbered pictures.
use lamp_shelf::viz::{Sound, Viz};
fn main() -> anyhow::Result<()> {
    let out = std::env::args().nth(1).unwrap_or("/tmp/rave".into());
    let all = std::env::args().nth(3).is_some();
    std::fs::create_dir_all(&out)?;
    let mut v = Viz::new()?;
    v.set_colours([0x7a5cff, 0xff3d8b, 0x2fb8ff]);
    if let Some(p) = std::env::args().nth(2).filter(|p| p.contains('.')) {
        let p = image::open(p)?.to_rgba8();
        v.set_cover(p.as_raw(), p.width(), p.height());
    }
    v.show("rave");
    v.finish();
    let (w, h) = (854, 480);
    let (fps, bpm) = (30., 128.);
    let mut n = 0;
    for i in 0..(24. * fps) as usize {
        let t = i as f32 / fps;
        let loud = if t < 7. { 0.30 } else if t < 9. { 0.30 + 0.1 * (t - 7.) } else { 0.72 };
        let beat = (t * bpm / 60.).fract() < bpm / 60. / fps;
        let kick = (-(t * bpm / 60.).fract() * 4.).exp();
        let mut s = Sound::pretend(t);
        s.level = loud;
        s.bass = 0.6 + kick * loud * 1.6;
        s.spec = std::array::from_fn(|k| (s.spec[k] * loud * 1.5 + kick * loud * (1. - k as f32 / 8.).max(0.)).min(1.));
        v.hear(s, beat);
        v.step(1. / fps, true);
        if all && t < 3. { continue; }
        if all || matches!(i, 170 | 200 | 290..=296 | 330 | 390 | 398 | 402 | 480) {
            let mut px = v.draw(w, h, 1. / fps)?;
            px.chunks_mut(4).for_each(|p| p.swap(0, 2));
            image::save_buffer(format!("{out}/{n:04}.{}", "png"), &px, w, h, image::ColorType::Rgba8)?;
            println!("{n}: {t:.2}s energy {:.2} flash {:.2} dark {:.2}", v.sho.energy, v.sho.flash, v.sho.dark);
            n += 1;
        }
    }
    Ok(())
}
