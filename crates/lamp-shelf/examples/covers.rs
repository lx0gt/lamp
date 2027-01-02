//! Every way the covers stand: cargo run --release -p lamp-shelf --example covers -- out_dir cover.png … [style=name] [beat=0.4]
use lamp_shelf::flow::{Flow, STYLES};
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let opt = |k: &str| a.iter().find_map(|x| x.strip_prefix(k).map(String::from));
    let (only, beat) = (opt("style="), opt("beat=").and_then(|b| b.parse().ok()).unwrap_or(0.4));
    std::fs::create_dir_all(&a[0])?;
    let mut f = Flow::new()?;
    (f.accent, f.playing) = (0xffb070, true);
    if let Some(x) = opt("turn=").and_then(|b| b.parse().ok()) {
        f.look(Some((x, 0.)));
    }
    f.go(3, 9);
    let pics: Vec<_> = a[1..].iter().filter(|x| !x.contains('=')).collect();
    for i in 0..9 {
        let p = image::open(pics[i % pics.len()])?.resize_exact(1024, 1024, image::imageops::FilterType::Triangle).to_rgba8();
        f.set_picture(i, i as u64 + 1, p.as_raw(), 1024, 1024);
    }
    for (st, name) in STYLES {
        if only.as_ref().is_some_and(|o| o != name) {
            continue;
        }
        (f.style, f.beat) = (st, beat);
        for _ in 0..240 {
            f.step(1. / 60.);
        }
        let mut px = f.render(1000, 640)?;
        for p in px.chunks_exact_mut(4) {
            p.swap(0, 2);
            let a = p[3] as f32 / 255.;
            (0..3).for_each(|c| p[c] = (p[c] as f32 * a + 14. * (1. - a)) as u8);
            p[3] = 255;
        }
        image::save_buffer(format!("{}/{name}.png", a[0]), &px, 1000, 640, image::ColorType::Rgba8)?;
    }
    Ok(())
}
