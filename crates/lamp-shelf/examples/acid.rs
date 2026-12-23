//! `acid out_dir`: every loop from the wall, first quiet and then hard, as numbered pictures.
use lamp_shelf::viz::{Sound, Viz};
fn main() -> anyhow::Result<()> {
    let mut a = std::env::args().skip(1);
    let out = a.next().unwrap_or("/tmp/acid".into());
    let all = a.next().is_some_and(|a| a == "all");
    std::fs::create_dir_all(&out)?;
    let mut v = Viz::new()?;
    v.set_colours([0x7a5cff, 0xff3d8b, 0x2fb8ff]);
    if let Some(p) = std::env::args().nth(3) {
        let p = image::open(p)?.to_rgba8();
        v.set_cover(p.as_raw(), p.width(), p.height());
    }
    v.show("acid");
    v.finish();
    let ((w, h), fps, bpm, mut n) = ((960, 540), 30., 128., 0);
    for i in 0..(37. * fps) as usize {
        let t = i as f32 / fps;
        let loud = if t < 7. { 0.30 } else if t < 9. { 0.30 + 0.1 * (t - 7.) } else { 0.72 };
        let at = t * bpm / 60.;
        let kick = (-at.fract() * 4.).exp();
        let mut s = Sound::pretend(t);
        s.level = loud;
        s.bass = 0.6 + kick * loud * 1.6;
        s.spec = std::array::from_fn(|k| (s.spec[k] * loud * 1.5 + kick * loud * (1. - k as f32 / 8.).max(0.)).min(1.));
        v.hear(s, at.fract() < bpm / 60. / fps);
        v.step(1. / fps, true);
        let mut px = v.draw(w, h, 1. / fps)?;
        if all || i % 37 == 20 {
            px.chunks_mut(4).for_each(|p| p.swap(0, 2));
            image::save_buffer(format!("{out}/{n:04}.png"), &px, w, h, image::ColorType::Rgba8)?;
            n += 1;
        }
    }
    Ok(())
}
