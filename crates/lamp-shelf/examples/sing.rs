//! `sing out_dir [width height em] [over] [font=Unbounded] [at=9.5]`: a made-up verse, sung, as numbered pictures at 30 a second,
//! or just the one at a moment.
use lamp_shelf::verse::{Choir, Verse, Way, Word};
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize, d: u32| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (w, h, em) = (n(2, 900), n(3, 760), n(4, 50));
    std::fs::create_dir_all(&a[1])?;
    let fonts: Vec<&'static [u8]> = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../lamp-app/assets/fonts"))?.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "ttf")).map(|f| &*std::fs::read(f.path()).unwrap().leak()).collect();
    let mut c = Choir::new(&fonts)?;
    let opt = |k: &str| a.iter().find_map(|x| x.strip_prefix(k).map(String::from));
    if let Some(f) = opt("font=") {
        c.set_font(&f);
    }
    let mut t = 1.0;
    let mut verses = vec![];
    // text, seconds for each word; * marks one that matters, ( ) is sung behind
    for (text, lens, right) in [
        ("I left the kitchen light on", vec![0.2, 0.25, 0.15, 0.4, 0.3, 0.9], false),
        ("so you could find your way *home", vec![0.18, 0.2, 0.25, 0.4, 0.2, 0.3, 2.2], false),
        ("the city hums a little lower", vec![0.15, 0.4, 0.4, 0.12, 0.4, 0.8], true),
        ("and I am slowly learning how to *float", vec![0.2, 0.2, 0.2, 0.5, 0.5, 0.2, 0.2, 2.6], false),
        ("وأنا أنتظر الليل", vec![0.6, 0.8, 1.4], false),
        ("nobody told me it was over", vec![0.5, 0.3, 0.2, 0.15, 0.2, 0.9], false),
        ("nobody told me it was *you", vec![0.5, 0.3, 0.2, 0.15, 0.2, 1.8], false),
    ] {
        let at = t;
        let words = text.split(' ').zip(lens).map(|(x, d)| { let w = Word { text: x.trim_start_matches('*').into(), at: t, end: t + d, glue: false, key: x.starts_with('*') }; t += d; w }).collect();
        verses.push(Verse { at, end: t, words, under: String::new(), back: if text.contains("float") { vec![Word { text: "(float)".into(), at: t - 1.2, end: t, glue: false, key: false }] } else { vec![] }, right });
        t += if text.contains("you could") { 7.5 } else { 0.45 };
    }
    c.set_size(w, h, em as f32);
    if a.iter().any(|x| x == "over") {
        c.set_way(Way::Over);
        c.deep = a.iter().any(|x| x == "paper");
    }
    c.set(verses);
    c.colour = [1.0, 0.62, 0.42];
    c.energy = 0.6;
    let t0 = std::time::Instant::now();
    let mut k = 0;
    while (k as f32) < t * 30. {
        c.step(k as f32 / 30., 1. / 30., true);
        if opt("at=").and_then(|x| x.parse::<f32>().ok()).is_some_and(|t| (t * 30.) as usize != k) {
            k += 1;
            continue;
        }
        let mut px = c.draw()?;
        // "paper": over a white page
        let bg = if a.iter().any(|x| x == "paper") { [255., 255., 255.] } else { [58., 30., 40.] };
        px.chunks_mut(4).for_each(|p| {
            let a = p[3] as f32 / 255.;
            let m = |v: u8, b: f32| (v as f32 * a + b * (1. - a)) as u8;
            (p[0], p[1], p[2], p[3]) = (m(p[2], bg[0]), m(p[1], bg[1]), m(p[0], bg[2]), 255);
        });
        image::save_buffer(format!("{}/{k:04}.png", a[1]), &px, w, h, image::ColorType::Rgba8)?;
        k += 1;
    }
    println!("{k} pictures in {:.0?}", t0.elapsed());
    Ok(())
}
