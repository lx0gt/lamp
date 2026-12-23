//! `immerse out_dir covers…`: immersive mode's pictures without the app.
use lamp_shelf::canvas::Picture;
use lamp_shelf::flow::{Flow, Style};
use lamp_shelf::immerse::{Immerse, Line};
use std::sync::Arc;

fn save(px: Vec<u8>, w: u32, h: u32, p: &str) {
    let mut px = px;
    px.chunks_mut(4).for_each(|p| p.swap(0, 2));
    image::save_buffer(p, &px, w, h, image::ColorType::Rgba8).unwrap();
    println!("{p}");
}
fn main() -> anyhow::Result<()> {
    let mut a = std::env::args().skip(1);
    let out = a.next().unwrap_or("/tmp/im".into());
    std::fs::create_dir_all(&out)?;
    let pics: Vec<image::RgbaImage> = a.filter_map(|p| Some(image::load_from_memory(&std::fs::read(p).ok()?).ok()?.to_rgba8())).collect();
    // no covers given: a few made-up ones
    let pics = if pics.is_empty() {
        (0..4u32).map(|k| image::RgbaImage::from_fn(300, 300, |x, y| image::Rgba([(x * 255 / 300) as u8, (90 + 40 * k) as u8, (y * 200 / 300) as u8, 255]))).collect()
    } else {
        pics
    };
    let l: Vec<Line> = (0..10)
        .map(|i| {
            let p = &pics[i % pics.len()];
            Line { title: ["Blinding Lights", "Save Your Tears", "After Hours", "Nude", "Midnight City", "Weird Fishes / Arpeggi", "In Your Eyes", "Reckoner", "Let Down", "Creep"][i].into(), artist: ["The Weeknd", "Radiohead", "M83"][i % 3].into(), cover: Picture::from_rgba(p.as_raw(), p.width(), p.height()).map(Arc::new) }
        })
        .collect();
    let mut m = Immerse::new();
    m.playing = true;
    m.level = Some(0.6);
    m.set_cover(pics[0].as_raw(), pics[0].width(), pics[0].height(), [0xff8a3c, 0xffc861])?;
    m.set_lines(&l, 0xff8a3c, false)?;
    m.progress = 0.31;
    m.volume = 0.7;
    m.hover = Some(3);
    for n in 0..160 {
        if n % 30 == 0 { m.beat(n); }
        m.step(1. / 60.);
    }
    let t = std::time::Instant::now();
    save(m.draw_back(1280, 720, 1.5, [0., 0., 1920., 1080.])?, 1280, 720, &format!("{out}/back.png"));
    println!("back {:?}", t.elapsed());
    save(m.draw_panel(620, 860)?, 620, 860, &format!("{out}/panel.png"));
    save(m.draw_dial(1100, 860)?, 1100, 860, &format!("{out}/dial.png"));
    let mut f = Flow::new()?;
    f.style = Style::Case;
    f.playing = true;
    f.go(2, 6);
    for i in 0..6 { let p = &pics[i % pics.len()]; f.set_picture(i, i as u64, p.as_raw(), p.width(), p.height()); }
    for _ in 0..120 { f.step(1. / 60.); }
    save(f.render(1200, 640)?, 1200, 640, &format!("{out}/case.png"));
    for (s, name) in lamp_shelf::flow::STYLES.into_iter().skip(6) {
        f.style = s;
        save(f.render(720, 440)?, 720, 440, &format!("{out}/cover-{name}.png"));
    }
    Ok(())
}
