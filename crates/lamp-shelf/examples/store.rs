//! A quick look at the record store, everything settled: store out_dir [covers…]. HOUR=15 WALK=0 VHS=1 SIZE=1600x900
use lamp_shelf::{Album, Input, Look, Shelf};

fn main() {
    let var = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "/tmp/store".into());
    let covers: Vec<image::RgbaImage> = args.filter_map(|p| Some(image::load_from_memory(&std::fs::read(p).ok()?).ok()?.to_rgba8())).collect();
    let size = std::env::var("SIZE").unwrap_or("1600x900".into());
    let (w, h) = size.split_once('x').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).unwrap();
    let mut sh = Shelf::new(w / 16, h / 16).unwrap();
    let sections = ["A \u{2013} C", "D \u{2013} F", "G \u{2013} K", "L \u{2013} P", "Q \u{2013} S", "T \u{2013} Z", "playlists"];
    let n = var("N", 200.) as usize;
    sh.set_albums((0..n).map(|i| Album { title: format!("record {i}"), artist: "someone".into(), color: [150, 90, 60], section: sections[i * sections.len() / n].into() }).collect());
    for i in 0..n {
        if let Some(r) = covers.get(i % covers.len().max(1)) {
            sh.set_art(i, r.as_raw(), r.width(), r.height());
        }
    }
    sh.set_look(if var("VHS", 0.) > 0. { Look::Vhs } else { Look::Clean });
    sh.set_accent(u32::from_str_radix(&std::env::var("COLOR").unwrap_or("ff6a4a".into()), 16).unwrap());
    sh.set_hour(var("HOUR", 15.));
    sh.set_playing(var("PLAY", 1.) > 0.);
    sh.set_on_deck(Some(3));
    sh.input(Input::Walk(var("WALK", 0.)));
    if let Ok(m) = std::env::var("MOUSE") {
        let (x, y) = m.split_once(',').map(|(a, b)| (a.parse::<f32>().unwrap(), b.parse::<f32>().unwrap())).unwrap();
        sh.input(Input::Move { x: x * (w / 16) as f32, y: y * (h / 16) as f32 });
    }
    for _ in 0..var("SETTLE", 90.) as usize {
        sh.render(0.05).unwrap();
    }
    if var("FLIP", 0.) > 0. {
        sh.input(Input::Flip(1.));
        (0..12).for_each(|_| drop(sh.render(0.05).unwrap().len()));
    }
    sh.resize(w, h);
    let t0 = std::time::Instant::now();
    let mut data = sh.render(0.01).unwrap().to_vec();
    for p in data.chunks_mut(4) {
        p.swap(0, 2);
    }
    image::save_buffer(&out, &data, w, h, image::ColorType::Rgba8).unwrap();
    println!("{out} {:?}", t0.elapsed());
}
