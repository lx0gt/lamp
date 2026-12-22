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

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "/tmp/shelf".into());
    std::fs::create_dir_all(&out).unwrap();
    let (w, h) = (1280, 720);
    let mut sh = Shelf::new(w, h).unwrap();
    let names = [("Midnight City", "M83"), ("Blue Monday", "New Order"), ("Discovery", "Daft Punk"), ("In Rainbows", "Radiohead"), ("Currents", "Tame Impala"), ("Blonde", "Frank Ocean"), ("Random Access Memories", "Daft Punk"), ("Melodrama", "Lorde")];
    let albums: Vec<Album> = (0..58)
        .map(|i| {
            let (t, a) = names[i % names.len()];
            let c = [[180, 40, 40], [30, 60, 110], [230, 200, 140], [25, 25, 28], [60, 120, 80], [140, 60, 120], [235, 230, 220], [200, 120, 40]][(i * 5) % 8];
            Album { title: t.into(), artist: a.into(), color: c }
        })
        .collect();
    sh.set_albums(albums);
    for i in 0..58 {
        sh.set_art(i, &cover(i, 256), 256, 256);
    }
    let start = std::time::Instant::now();
    sh.set_on_deck(Some(3));
    sh.set_playing(true);
    sh.set_look(Look::Clean);
    save(&mut sh, 1. / 60., 30, &format!("{out}/1_clean.png"));
    println!("frame time ~{:?}", start.elapsed() / 30);
    // hover a spine: walk along until something is under the mouse
    sh.set_accent(0xff5fb8);
    let mut x = 300.;
    while sh.hovered().is_none() && x < 700. {
        x += 6.;
        sh.input(Input::Move { x, y: 330. });
        sh.render(1. / 60.).unwrap();
    }
    save(&mut sh, 1. / 60., 40, &format!("{out}/2_hover.png"));
    sh.input(Input::Click { x, y: 330. });
    save(&mut sh, 1. / 60., 25, &format!("{out}/3_opening.png"));
    save(&mut sh, 1. / 60., 70, &format!("{out}/4_held.png"));
    println!("held rect {:?} events {:?}", sh.held_rect_px(), sh.take_events());
    sh.set_look(Look::Vhs);
    save(&mut sh, 1. / 60., 1, &format!("{out}/5_held_vhs.png"));
    sh.input(Input::Back);
    save(&mut sh, 1. / 60., 80, &format!("{out}/7_shelf_vhs.png"));
    sh.set_look(Look::Digicam);
    save(&mut sh, 1. / 60., 1, &format!("{out}/8_shelf_digicam.png"));
}
