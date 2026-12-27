//! `viz out_dir [cover]`: a picture of every visual, after a few seconds of made-up music.
use lamp_shelf::viz::{Sound, Viz, SCENES};
/// Something like a music video: a street at dusk, somebody in the middle of it, lights going by.
fn film(t: f32) -> Vec<u8> {
    (0..144 * 256).flat_map(|i| {
        let (x, y) = ((i % 256) as f32 / 256. - 0.5, (i / 256) as f32 / 144.);
        let sky = [255. * (0.25 + 0.75 * y), 110. * (0.4 + 0.9 * y), 170. * (1.2 - y)];
        let him = (x.powi(2) * 60. + (y - 0.34).powi(2) * 40. < 0.30) || (y > 0.45 && x.abs() < 0.10 + 0.22 * (y - 0.45).min(0.12));
        let road = y > 0.72;
        let lamp = [-0.38f32, -0.22, 0.24, 0.40].iter().any(|l| (x - l - 0.02 * (t * 2.).sin()).powi(2) + ((y - 0.30) * 0.56).powi(2) < 0.0011);
        let c = if lamp { [255., 244., 205.] } else if him { [24., 16., 34.] } else if road { [46., 40., 66.] } else { sky };
        [c[0] as u8, c[1] as u8, c[2].min(255.) as u8, 255]
    }).collect()
}
fn main() -> anyhow::Result<()> {
    let mut a = std::env::args().skip(1);
    let out = a.next().unwrap_or("/tmp/viz".into());
    std::fs::create_dir_all(&out)?;
    let pic = a.next().and_then(|p| Some(image::load_from_memory(&std::fs::read(p).ok()?).ok()?.to_rgba8())).unwrap_or_else(|| image::RgbaImage::from_fn(300, 300, |x, y| image::Rgba([(x * 255 / 300) as u8, 90, (y * 220 / 300) as u8, 255])));
    let only = a.next();
    let mut v = Viz::new()?;
    v.set_cover(pic.as_raw(), pic.width(), pic.height());
    v.set_colours([0xff7a3c, 0xffc861, 0xc2417a]);
    let (w, h) = (640, 360);
    let mut t = 0f32;
    let mut black = vec![];
    // the rave is another place when there's a band
    for name in SCENES.iter().flat_map(|s| if s.0 == "rave" { vec!["rave", "rock", "rap", "gulf", "disco", "pop group", "hardbass", "phonk", "techno", "orchestra", "jazz", "lo-fi", "campfire", "beach", "wedding", "arch", "columns", "wings", "sun", "wires"] } else if s.0 == "drift" { vec!["drift", "drift by day"] } else if s.0 == "highway" { vec!["highway", "highway by the sea", "highway in the sand"] } else { vec![s.0] }) {
        let road = name.starts_with("highway");
        let night = lamp_core::night::Night::from_name(if name.ends_with("sand") { "gulf" } else { name });
        // "nights" is every place but the rave itself, and nothing at all is the rest
        let stage = ["arch", "columns", "wings", "sun", "wires"].iter().position(|s| *s == name);
        let other = night.is_some() && name != "rave" && !road || stage.is_some();
        if !only.as_deref().map_or(!other, |o| (o == "nights" && other) || o.split(',').any(|o| o == name)) { continue; }
        let t0 = std::time::Instant::now();
        let mut p = lamp_core::shape::Plan::default().played(night.unwrap_or_default()).at_night(Some(name != "drift by day"));
        p.own = if name.ends_with("sea") { 0.0531 } else { stage.map_or(0., |k| (k as f32 + 1.5) / 6. / 3.77) };
        v.plan(std::sync::Arc::new(p));
        v.show(if road { "highway" } else if night.is_some() || stage.is_some() { "rave" } else if name.starts_with("drift") { "drift" } else { name });
        v.finish();
        let made = t0.elapsed();
        let mut px = vec![];
        let t0 = std::time::Instant::now();
        for _ in 0..70 {
            let b = (t * 1.9).fract();
            t += 1. / 30.;
            v.hear(Sound::pretend(t), (t * 1.9).fract() < b);
            v.step(1. / 30., true);
            px = v.draw(w, h, 1. / 30.)?;
        }
        let dim = |px: &[u8]| px.chunks(4).map(|p| p[0].max(p[1]).max(p[2]) as u64).sum::<u64>() < (w * h * 2) as u64;
        // one can come out black on Windows alone, and nobody would know until the right song plays
        if dim(&px) {
            black.push(name.to_string());
        }
        // the same place for another song: other people, other lamps. And in every kind of moment
        let mut p = lamp_core::shape::Plan::default().played(night.unwrap_or_default()).at_night(Some(name != "drift by day"));
        p.own = if name.ends_with("sea") { 0.0532 } else { stage.map_or(0.02, |k| (k as f32 + 1.5) / 6. / 3.77) };
        v.plan(std::sync::Arc::new(p));
        for pose in 0..=4 {
            v.pose = pose;
            let mut px = vec![];
            for _ in 0..3 {
                t += 0.4;
                // half of them with a music video on the big screen
                if pose % 2 == 0 && pose > 0 {
                    v.film(&film(t), 256, 144);
                }
                v.hear(Sound::pretend(t), true);
                v.step(0.4, true);
                px = v.draw(w, h, 0.4)?;
            }
            if dim(&px) {
                black.push(format!("{name} {pose}"));
            }
            if std::env::var("POSES").is_ok() {
                px.chunks_mut(4).for_each(|p| p.swap(0, 2));
                std::fs::create_dir_all(format!("{out}/poses"))?;
                image::save_buffer(format!("{out}/poses/{name} {pose}.png"), &px, w, h, image::ColorType::Rgba8)?;
            }
        }
        v.pose = 0;
        px.chunks_mut(4).for_each(|p| p.swap(0, 2));
        image::save_buffer(format!("{out}/{name}.png"), &px, w, h, image::ColorType::Rgba8)?;
        println!("{name}: ready in {made:.1?}, {:.0} ms a picture here", t0.elapsed().as_secs_f32() * 1000. / 70.);
    }
    anyhow::ensure!(black.is_empty(), "black: {black:?}");
    Ok(())
}
