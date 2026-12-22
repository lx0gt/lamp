//! The pocket player and the cover flow to PNGs: cargo run --release -p lamp-shelf --example small -- out_dir
use lamp_shelf::canvas::*;
use lamp_shelf::flow::{Flow, STYLES};
use lamp_shelf::pocket::*;

fn art(i: usize) -> (Vec<u8>, u32) {
    let s = 256u32;
    let c = [[255, 95, 184], [94, 200, 255], [255, 170, 60], [120, 220, 140], [170, 110, 255], [240, 230, 210], [220, 60, 60]][i % 7];
    let mut v = Vec::new();
    for y in 0..s {
        for x in 0..s {
            let (u, w) = (x as f32 / s as f32, y as f32 / s as f32);
            let r = ((u - 0.5).hypot(w - 0.85) * 22.).sin() > 0.86;
            let k = 0.25 + 0.75 * (1. - ((u - 0.3).hypot(w - 0.3)));
            for n in 0..3 {
                v.push(if r { 250 } else { (c[n] as f32 * k.clamp(0., 1.)) as u8 });
            }
            v.push(255);
        }
    }
    (v, s)
}
fn save(path: String, mut px: Vec<u8>, w: u32, h: u32) {
    // over a mid grey, to see edges and shadows
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
        let a = p[3] as f32 / 255.;
        for c in 0..3 {
            p[c] = (p[c] as f32 * a + 120. * (1. - a)) as u8;
        }
        p[3] = 255;
    }
    image::save_buffer(&path, &px, w, h, image::ColorType::Rgba8).unwrap();
    println!("{path}");
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "/tmp/small".into());
    std::fs::create_dir_all(&out).unwrap();
    let (a, s) = art(0);
    let pic = Picture::from_rgba(&a, s, s).unwrap();
    let (px, w, h) = polaroid(&pic, "low tide neon", "Halcyon Rooms", -3.2, 2.);
    save(format!("{out}/polaroid.png"), px, w, h);
    for (n, (body, metal, wheel, yaw, look)) in [
        (Body::Tall, 0xd98a9b, 0xefe9dd, 0.0, (0.5, -0.4)),
        (Body::Wide, 0x3a63b8, 0xefe9dd, 0.0, (-0.7, 0.3)),
        (Body::Stick, 0xe09a3c, 0xefe9dd, 0.0, (0.2, 0.2)),
        (Body::Tile, 0x55575c, 0x1a1a1e, 0.0, (0.8, 0.8)),
        (Body::Tall, 0x55575c, 0x1b1b20, 0.75, (0., 0.)),
        (Body::Tall, 0x8162b5, 0xefe9dd, 3.0, (0., 0.)),
    ]
    .into_iter()
    .enumerate()
    {
        let mut p = Pocket::new(body).unwrap();
        let sh = body.shape();
        let mut c = Canvas::new(sh.w, sh.h, PRINT);
        let (x, y, sw, shh, r) = sh.screen;
        c.rect(x, y, sw, shh, r, rgb(0x0b0b10, 1.));
        c.image(&pic, x + 10., y + 10., 60., 60., 6.);
        c.text("Low Tide Neon, a long one", x + 10., y + 78., sw - 20., bold(14.), rgb(0xf6f3ea, 1.), Align::Left, 0.);
        c.text("فيروز · 宇多田ヒカル", x + 10., y + 98., sw - 20., sans(11.), rgb(0xa29faf, 1.), Align::Left, 0.);
        let (cx, cy, wr, hr) = sh.wheel;
        if wr > 0. {
            c.icon(LAMP_MARK, 64., cx - hr * 0.6, cy - hr * 0.62, hr * 1.2, 0xffffff, 1.);
        }
        p.set_front(&c.rgba());
        let mut b = Canvas::new(sh.w, sh.h, PRINT);
        b.icon(LAMP_MARK, 64., sh.w / 2. - 34., sh.h * 0.3, 68., 0, 1.);
        b.text("lamp", 0., sh.h * 0.3 + 74., sh.w, hand(34.), rgb(0, 1.), Align::Center, 0.);
        p.set_back(&b.rgba());
        p.paint = Paint { metal, rough: 0.3, wheel, accent: 0xff5fb8 };
        p.set_glow(true);
        p.yaw.x = 0.;
        p.look(Some(look));
        for _ in 0..200 {
            p.step(1. / 60.);
        }
        p.yaw.x = yaw;
        let (px, w, h) = p.render(1.6).unwrap();
        save(format!("{out}/pocket{n}.png"), px, w, h);
    }
    let mut f = Flow::new().unwrap();
    f.accent = 0xff5fb8;
    f.playing = true;
    f.go(3, 9);
    for i in 0..7 {
        let (a, s) = art(i);
        f.set_picture(i, 0, &a, s, s);
    }
    for (st, name) in STYLES {
        f.style = st;
        f.beat = 0.4;
        for _ in 0..200 {
            f.step(1. / 60.);
        }
        let px = f.render(1000, 640).unwrap();
        save(format!("{out}/flow_{name}.png"), px, 1000, 640);
    }
}
