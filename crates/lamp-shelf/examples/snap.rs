//! Render the shelf to PNGs without a window: cargo run -p lamp-shelf --example snap --release -- out_dir
use lamp_shelf::{Album, Input, Look, Shelf};

fn cover(i: usize, s: u32) -> Vec<u8> {
    // generated "album covers": bold colour fields, rings, stripes
    let hues = [[220, 60, 50], [30, 120, 200], [240, 190, 40], [30, 30, 35], [90, 170, 110], [200, 80, 160], [250, 240, 225], [60, 50, 120]];
    let a = hues[i % hues.len()];
    let b = hues[(i * 3 + 2) % hues.len()];
    let mut px = vec![0u8; (s * s * 4) as usize];
    for y in 0..s {
        for x in 0..s {
            let (u, v) = (x as f32 / s as f32 - 0.5, y as f32 / s as f32 - 0.5);
            let r = (u * u + v * v).sqrt();
            let k = match i % 4 {
                0 => (r < 0.28) as u8 as f32,
                1 => ((y / (s / 8)) % 2) as f32,
                2 => ((u + v * 0.5).sin() > 0.0) as u8 as f32 * 0.8,
                _ => ((r * 18.).sin() * 0.5 + 0.5),
            };
            let (fx, fy) = (x as f32 / s as f32, y as f32 / s as f32);
            // an upright F, top-left: shows at a glance if a cover is flipped
            let f = fx > 0.07 && fx < 0.23 && fy > 0.06 && fy < 0.28 && (fx < 0.105 || fy < 0.095 || (fy > 0.15 && fy < 0.185 && fx < 0.19));
            let k = if f { 1. - k.round() } else { k };
            let o = ((y * s + x) * 4) as usize;
            for c in 0..3 {
                px[o + c] = (a[c] as f32 * (1. - k) + b[c] as f32 * k) as u8;
            }
            px[o + 3] = 255;
        }
    }
    px
}

fn save(sh: &mut Shelf, dt: f32, frames: usize, path: &str) {
    let (w, h) = sh.size();
    let mut data = Vec::new();
    for _ in 0..frames {
        data = sh.render(dt).unwrap().to_vec();
    }
    for p in data.chunks_mut(4) {
        p.swap(0, 2);
    }
    image::save_buffer(path, &data, w, h, image::ColorType::Rgba8).unwrap();
    println!("{path}");
}

/// `snap out_dir [covers…]`: the store as pictures, with real covers if you give it some.
fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "/tmp/shelf".into());
    let real: Vec<image::RgbaImage> = args.filter_map(|p| Some(image::load_from_memory(&std::fs::read(p).ok()?).ok()?.to_rgba8())).collect();
    std::fs::create_dir_all(&out).unwrap();
    let (w, h) = (1280, 760);
    let t0 = std::time::Instant::now();
    let mut sh = Shelf::new(w, h).unwrap();
    let sections = ["A \u{2013} C", "D \u{2013} F", "G \u{2013} K", "L \u{2013} P", "Q \u{2013} S", "T \u{2013} Z", "playlists"];
    let n = 130;
    let albums: Vec<Album> = (0..n)
        .map(|i| {
            let c = [[180, 40, 40], [130, 90, 60], [230, 200, 140], [45, 40, 38], [90, 100, 70], [140, 60, 70], [235, 230, 220], [200, 120, 40]][(i * 5) % 8];
            Album { title: format!("record {i}"), artist: "someone".into(), color: c, section: sections[i * sections.len() / n].into() }
        })
        .collect();
    sh.set_albums(albums);
    sh.set_look(Look::Clean);
    sh.render(1. / 60.).unwrap();
    println!("open and first picture: {:?}", t0.elapsed());
    save(&mut sh, 1. / 60., 1, &format!("{out}/0_bare.png"));
    for i in 0..n {
        match real.get(i % real.len().max(1)) {
            Some(r) => sh.set_art(i, r.as_raw(), r.width(), r.height()),
            None => sh.set_art(i, &cover(i, 256), 256, 256),
        }
    }
    let t0 = std::time::Instant::now();
    sh.set_accent(0xffb060);
    save(&mut sh, 1. / 60., 10, &format!("{out}/1_clean.png"));
    println!("a frame takes {:?}", t0.elapsed() / 10);
    sh.set_on_deck(Some(3));
    sh.set_playing(true);
    // flip two stacks, one of them half way
    for (x, y, k) in [(640., 560., 4), (400., 330., 6)] {
        sh.input(Input::Move { x, y });
        sh.render(1. / 60.).unwrap();
        for _ in 0..k {
            sh.input(Input::Flip(1.));
        }
        save(&mut sh, 1. / 60., 7, &format!("{out}/2_flipping_{k}.png"));
    }
    save(&mut sh, 1. / 60., 60, &format!("{out}/3_flipped.png"));
    println!("under the mouse: {:?}", sh.hovered());
    sh.input(Input::Walk(3.));
    sh.input(Input::Move { x: 820., y: 520. });
    save(&mut sh, 1. / 60., 60, &format!("{out}/4_walked.png"));
    sh.input(Input::Down { x: 820., y: 520. });
    sh.input(Input::Up { x: 820., y: 520. });
    save(&mut sh, 1. / 60., 16, &format!("{out}/5_picking_up.png"));
    save(&mut sh, 1. / 60., 70, &format!("{out}/6_held.png"));
    println!("held at {:?}, {:?}", sh.held_rect_px(), sh.take_events());
    sh.input(Input::Back);
    sh.set_look(Look::Vhs);
    save(&mut sh, 1. / 60., 70, &format!("{out}/7_vhs.png"));
    sh.set_look(Look::Digicam);
    save(&mut sh, 1. / 60., 1, &format!("{out}/8_digicam.png"));
}
