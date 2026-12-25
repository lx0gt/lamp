//! Hand-lettered divider cards, the sign, and small image helpers.

use crate::canvas::{self, hand, Align, Canvas};

/// A divider card's tab: cream card, lettered by hand with a marker.
pub fn label(text: &str, w: u32, h: u32) -> Vec<u8> {
    let (wf, hf) = (w as f32, h as f32);
    let mut c = Canvas::new(wf, hf, 1.);
    c.clear(canvas::rgb(0xf0e4c8, 1.));
    let size = if text.chars().count() > 12 { hf * 0.52 } else { hf * 0.74 };
    c.text(text, 16., (hf - size * 1.24) / 2., wf - 32., hand(size), canvas::rgb(0x2a1a12, 1.), Align::Center, 0.);
    c.rgba()
}

/// lamp's mark as a sign maker bends it: what goes round it, and what's drawn inside it.
const TUBE: [&str; 2] = [
    "M82.0 20.0C88.7 15.0 119.9 13.3 128.0 12.0C136.1 10.7 166.6 2.6 172.0 6.0C177.4 9.4 184.9 42.3 188.0 50.0C191.1 57.7 202.8 84.9 206.0 92.0C209.2 99.1 226.1 124.0 223.0 129.0C219.9 134.0 181.4 145.2 172.0 148.0C162.6 150.8 127.7 158.5 118.0 160.0C108.3 161.5 73.5 165.0 64.0 165.0C54.5 165.0 16.0 164.2 13.0 160.0C10.0 155.8 27.3 126.3 31.0 118.0C34.7 109.7 49.4 76.8 54.0 68.0C58.6 59.2 75.3 25.0 82.0 20.0ZM100.0 166.0C100.0 166.0 108.0 210.0 108.0 210.0M146.0 158.0C146.0 158.0 152.0 206.0 152.0 206.0M58.0 214.0C65.6 210.4 89.2 208.0 104.0 206.0C118.8 204.0 150.6 200.3 164.0 200.0C177.4 199.7 193.3 201.2 200.0 204.0C206.7 206.8 211.7 215.2 212.0 220.0C212.3 224.8 209.3 234.4 202.0 238.0C194.7 241.6 173.2 244.3 160.0 246.0C146.8 247.7 121.2 250.0 108.0 250.0C94.8 250.0 74.1 248.5 66.0 246.0C57.9 243.5 51.1 236.5 50.0 232.0C48.9 227.5 50.4 217.6 58.0 214.0Z",
    "M60.4 129.4C61.5 124.8 65.1 110.5 67.3 101.8C69.5 93.0 72.0 80.6 73.9 76.7C75.7 72.9 76.8 75.9 78.4 78.6C80.1 81.3 81.8 89.0 83.6 93.1C85.5 97.3 87.8 103.2 89.5 103.3C91.2 103.5 92.1 98.8 93.7 94.1C95.3 89.4 97.3 80.6 99.2 75.2C101.0 69.8 103.7 61.4 104.7 61.5C105.8 61.6 105.4 70.2 105.7 75.9C105.9 81.5 105.5 89.8 106.0 95.5C106.4 101.3 107.0 107.8 108.4 110.5C109.8 113.3 111.7 114.9 114.3 112.2C117.0 109.5 120.9 100.1 124.2 94.3C127.5 88.5 130.1 82.5 134.2 77.3C138.3 72.1 146.5 65.3 148.9 62.9M162.0 50.0C163.7 55.5 173.4 85.7 176.0 96.0C178.6 106.3 183.0 131.2 184.0 136.0",
];
/// One of the sign's two tubes. Red = the glass, green = its close glow, blue = its wide glow.
pub fn neon(which: usize, size: u32) -> Vec<u8> {
    let mut c = Canvas::new(512., 512., size as f32 / 512.);
    let path = format!(r#"<g transform="rotate(-3.2 128 128)"><path d="{}" fill="none" stroke="currentColor" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/></g>"#, TUBE[which], [4.6, 5.2][which]);
    c.icon(&path, 256., 64., 64., 384., 0xffffff, 1.);
    let core: Vec<f32> = c.rgba().chunks_exact(4).map(|p| p[3] as f32 / 255.).collect();
    let n = size as usize;
    let (near, far) = (blur(&core, n, n / 100), blur(&core, n, n / 14));
    (0..n * n).flat_map(|i| [(core[i] * 255.) as u8, (near[i] * 1.2 * 255.).min(255.) as u8, (far[i] * 4. * 255.).min(255.) as u8, 255]).collect()
}
/// Two passes of a box each way: close enough to a gaussian.
fn blur(src: &[f32], n: usize, r: usize) -> Vec<f32> {
    let mut a = src.to_vec();
    for _ in 0..2 {
        for flip in [false, true] {
            let at = |i: usize, j: usize| if flip { j * n + i } else { i * n + j };
            let mut b = vec![0f32; n * n];
            for i in 0..n {
                let mut sum: f32 = (0..=r).map(|j| a[at(i, j)]).sum();
                for j in 0..n {
                    b[at(i, j)] = sum / (2 * r + 1) as f32;
                    if j + r + 1 < n {
                        sum += a[at(i, j + r + 1)];
                    }
                    if j >= r {
                        sum -= a[at(i, j - r)];
                    }
                }
            }
            a = b;
        }
    }
    a
}

/// Sixteen stickers people left on the bins, four by four.
pub fn stickers(size: u32) -> Vec<u8> {
    let mut c = Canvas::new(1024., 1024., size as f32 / 1024.);
    let col = canvas::rgb;
    let at = |k: usize| ((k % 4) as f32 * 256., (k / 4) as f32 * 256.);
    let word = |c: &mut Canvas, k: usize, t: &str, size: f32, dy: f32, ink: u32| {
        let (x, y) = at(k);
        c.text(t, x + 14., y + 128. - size * 0.62 + dy, 228., hand(size), col(ink, 1.), Align::Center, 0.);
    };
    let round = |c: &mut Canvas, k: usize, bg: u32, rim: u32| {
        let (x, y) = at(k);
        c.dot(x + 128., y + 128., 116., col(rim, 1.));
        c.dot(x + 128., y + 128., 104., col(bg, 1.));
    };
    let plate = |c: &mut Canvas, k: usize, h: f32, bg: u32, rim: u32| {
        let (x, y) = at(k);
        c.rect(x + 8., y + 128. - h / 2., 240., h, 16., col(rim, 1.));
        c.rect(x + 17., y + 137. - h / 2., 222., h - 18., 10., col(bg, 1.));
    };
    let draw = |c: &mut Canvas, k: usize, body: &str, view: f32, inset: f32, ink: u32| {
        let (x, y) = at(k);
        c.icon(body, view, x + inset, y + inset, 256. - inset * 2., ink, 1.);
    };
    round(&mut c, 0, 0xe4736a, 0xfff3d8);
    draw(&mut c, 0, canvas::LAMP_MARK, 64., 58., 0xfff3d8);
    plate(&mut c, 1, 112., 0xffc22e, 0xfffaf0);
    word(&mut c, 1, "midnite", 74., 0., 0x2c1c14);
    round(&mut c, 2, 0x77b9e4, 0xfffaf0);
    draw(&mut c, 2, r##"<circle cx="32" cy="32" r="13" fill="#ffc22e"/><g stroke="#ffc22e" stroke-width="4" stroke-linecap="round"><path d="M32 6v7M32 51v7M6 32h7M51 32h7M13.6 13.6l5 5M45.400 45.4l5 5M13.6 50.4l5-5M45.4 18.6l5-5"/></g><path d="M27 30v2M37 30v2M26.500 36.5q5.5 5 11 0" stroke="#7a3d10" stroke-width="2.4" stroke-linecap="round" fill="none"/>"##, 64., 26., 0);
    plate(&mut c, 3, 150., 0xf6ecd6, 0xe4736a);
    word(&mut c, 3, "please", 52., -30., 0xb23a34);
    word(&mut c, 3, "touch", 74., 24., 0xb23a34);
    draw(&mut c, 4, r##"<path d="M32 3l8.600 18.600 20.400 2.400-15.100 13.900 4.100 20.100L32 47.900 14 58l4.100-20.100L3 24l20.400-2.400z" fill="#fffaf0"/><path d="M32 10.500l6.600 14.200 15.500 1.900-11.500 10.600 3.100 15.300L32 44.900 18.300 52.500l3.100-15.300L9.900 26.600l15.500-1.900z" fill="#7dbf3f"/>"##, 64., 14., 0);
    word(&mut c, 4, "new", 46., 4., 0x173307);
    round(&mut c, 5, 0x2f2347, 0xffc22e);
    draw(&mut c, 5, r##"<path d="M38 12a21 21 0 1 0 14 36A24 24 0 0 1 38 12z" fill="#ffe9a8"/><circle cx="46" cy="24" r="2.200" fill="#ffe9a8"/><circle cx="53" cy="33" r="1.500" fill="#ffe9a8"/>"##, 64., 46., 0);
    plate(&mut c, 6, 96., 0x24573f, 0xfffaf0);
    word(&mut c, 6, "side b", 68., 0., 0xffe9a8);
    round(&mut c, 8, 0x181519, 0x181519);
    draw(&mut c, 8, r##"<circle cx="32" cy="32" r="24" fill="none" stroke="#3a343c" stroke-width="1"/><circle cx="32" cy="32" r="18" fill="none" stroke="#3a343c" stroke-width="1"/><circle cx="32" cy="32" r="11" fill="#e4736a"/><circle cx="32" cy="32" r="2" fill="#181519"/>"##, 64., 14., 0);
    plate(&mut c, 9, 84., 0xfffaf0, 0x77b9e4);
    word(&mut c, 9, "play it loud", 44., 0., 0x1f5f8e);
    draw(&mut c, 10, r##"<path d="M32 57C10 42 5 31 7 21c2-10 16-14 25-3 9-11 23-7 25 3 2 10-3 21-25 36z" fill="#fffaf0"/><path d="M32 51.500C14 39 9.500 30 11 22c1.700-7.500 13-10 21 2.500C40 12 51.300 14.500 53 22c1.500 8-3 17-21 29.500z" fill="#e4453a"/>"##, 64., 14., 0);
    round(&mut c, 11, 0xffc22e, 0xffc22e);
    word(&mut c, 11, "3 for", 60., -34., 0xb23a34);
    word(&mut c, 11, "2", 104., 32., 0xb23a34);
    draw(&mut c, 12, r##"<path d="M10 58V22L14 6l12 9h12L50 6l4 16v36z" fill="#fffaf0"/><path d="M14 54V22.500L16.500 12 25 19h14l8.500-7L50 22.500V54z" fill="#1d191e"/><circle cx="25" cy="30" r="3.200" fill="#7dbf3f"/><circle cx="39" cy="30" r="3.200" fill="#7dbf3f"/><path d="M29.500 37h5L32 40z" fill="#e4736a"/>"##, 64., 14., 0);
    plate(&mut c, 13, 118., 0x7dbf3f, 0xfffaf0);
    word(&mut c, 13, "used", 84., 0., 0xfffaf0);
    round(&mut c, 14, 0xfffaf0, 0x24573f);
    word(&mut c, 14, "midnite", 52., -20., 0x24573f);
    word(&mut c, 14, "records", 46., 30., 0x24573f);
    draw(&mut c, 15, r##"<path d="M37 3L11 36h17l-5 25 30-37H35z" fill="#fffaf0"/><path d="M35 10L17 33h15l-4 18 18-23.500H31z" fill="#ffc22e"/>"##, 64., 10., 0);
    c.rgba()
}

/// Eight long signs somebody painted in white, one above the other.
pub fn signs(size: u32) -> Vec<u8> {
    let mut c = Canvas::new(1024., 1024., size as f32 / 1024.);
    let words = ["just in", "one more song", "dig in", "midnite picks", "used, still loud", "take your time", "play it loud", "ask for the good ones"];
    for (k, t) in words.iter().enumerate() {
        let y = k as f32 * 128.;
        c.rect(3., y + 4., 1018., 120., 10., canvas::rgb(0xefe8d8, 1.));
        c.rect(3., y + 96., 1018., 28., 10., canvas::rgb(0xe3dac6, 1.));
        c.text(t, 0., y - 2., 1024., hand(116.), canvas::rgb(0x15161c, 1.), Align::Center, 0.);
    }
    c.rgba()
}

/// Two posters for shows that never happened, side by side: 2:3 each, three quarters of the sheet high.
pub fn posters(size: u32) -> Vec<u8> {
    let mut c = Canvas::new(1024., 1024., size as f32 / 1024.);
    let col = canvas::rgb;
    // a warm evening
    c.rect(0., 0., 512., 768., 0., col(0xffd479, 1.));
    c.grad(0., 0., 512., 560., 0., col(0xe4736a, 1.), col(0xffe9a8, 1.));
    c.icon(r##"<circle cx="128" cy="196" r="74" fill="#ffc22e"/><path d="M0 232q40-22 84-10t92-6 80 4v164H0z" fill="#7dbf3f"/><path d="M0 268q60-26 130-8t126-12v136H0z" fill="#4e8f35"/><g stroke="#2f5c22" stroke-width="3.200" stroke-linecap="round" fill="none"><path d="M40 330q4-40-3-66M92 340q-4-44 4-80M214 334q-6-36 2-62"/></g><g fill="#ffc22e"><circle cx="37" cy="258" r="14"/><circle cx="96" cy="250" r="17"/><circle cx="216" cy="264" r="13"/></g><g fill="#6b3a16"><circle cx="37" cy="258" r="6"/><circle cx="96" cy="250" r="7"/><circle cx="216" cy="264" r="5.500"/></g><path d="M160 322h5v-26c0-6 12-6 12 0v26h5v-44c0-7-5-10-6-14l-2-14-6 8-6-8-1 14c-1 5-4 7-1 14z" fill="#2c1c14"/>"##, 256., 0., 0., 512., 0, 1.);
    c.text("midnite", 0., 24., 512., hand(150.), col(0xfff6df, 1.), Align::Center, 0.);
    c.rect(0., 640., 512., 128., 0., col(0x2c1c14, 1.));
    c.text("till the sun comes up", 0., 660., 512., hand(54.), col(0xffe9a8, 1.), Align::Center, 0.);
    c.text("friday \u{b7} bring a blanket", 0., 716., 512., hand(32.), col(0xffc22e, 1.), Align::Center, 0.);
    // rings
    c.rect(512., 0., 512., 768., 0., col(0xf6ecd6, 1.));
    for (k, ink) in [0xe4736a, 0xf6ecd6, 0xffc22e, 0xf6ecd6, 0x77b9e4, 0xf6ecd6, 0xe4736a].iter().enumerate() {
        c.dot(768., 300., 224. - k as f32 * 32., col(*ink, 1.));
    }
    c.icon(canvas::LAMP_MARK, 64., 728., 262., 78., 0xfff3d8, 1.);
    c.text("listening party", 512., 556., 512., hand(76.), col(0xb23a34, 1.), Align::Center, 0.);
    c.text("sit on the floor, bring one record", 512., 654., 512., hand(33.), col(0x2c1c14, 1.), Align::Center, 0.);
    let mut out = c.rgba();
    // under them, for the wall behind the marble: how close it is (1.20 by 0.80 metres)
    if let Ok(i) = image::load_from_memory(include_bytes!("viz/logo.png")).map(|i| i.to_luma16()) {
        let (w, h) = (size * 3 / 8, size / 4);
        let (iw, ih) = (i.width() as f32, i.height() as f32);
        for y in 0..h {
            for x in 0..w {
                // the drawing's logo is 270 of its pixels tall, the marble 0.37 metres, both about the same middle
                let (mx, my) = (((x as f32 + 0.5) / w as f32 - 0.5) * 1.20, ((y as f32 + 0.5) / h as f32 - 0.5) * 0.80);
                let (px, py) = (384. + mx * 270. / 0.37, 215. + my * 270. / 0.37);
                let d = if px < 0. || py < 0. || px >= iw || py >= ih { -1. } else { i.get_pixel(px as u32, py as u32)[0] as f32 / 32767.5 - 1. } * ih / 2.;
                let v = ((d + 34.) / 42.).clamp(0., 1.);
                let o = (((size * 3 / 4 + y) * size + x) * 4) as usize;
                out[o..o + 4].copy_from_slice(&[(v * v * (3. - 2. * v) * 255.) as u8, 0, 0, 255]);
            }
        }
    }
    out
}

/// Bilinear resize of RGBA8.
pub fn resize_rgba(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    if sw >= dw * 2 && sh >= dh * 2 {
        return resize_rgba(&half(src, sw, sh), sw / 2, sh / 2, dw, dh);
    }
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    for y in 0..dh {
        for x in 0..dw {
            let fx = ((x as f32 + 0.5) * sw as f32 / dw as f32 - 0.5).max(0.);
            let fy = ((y as f32 + 0.5) * sh as f32 / dh as f32 - 0.5).max(0.);
            let (x0, y0) = (fx as u32, fy as u32);
            let (x1, y1) = ((x0 + 1).min(sw - 1), (y0 + 1).min(sh - 1));
            let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
            for c in 0..4 {
                let p = |xx: u32, yy: u32| src[((yy * sw + xx) * 4 + c) as usize] as f32;
                let v = (p(x0, y0) * (1. - tx) + p(x1, y0) * tx) * (1. - ty) + (p(x0, y1) * (1. - tx) + p(x1, y1) * tx) * ty;
                out[((y * dw + x) * 4 + c) as usize] = v as u8;
            }
        }
    }
    out
}

/// Next mip level: 2×2 box average.
pub fn half(src: &[u8], w: u32, h: u32) -> Vec<u8> {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        for x in 0..nw {
            for c in 0..4 {
                let p = |xx: u32, yy: u32| src[((yy.min(h - 1) * w + xx.min(w - 1)) * 4 + c) as usize] as u32;
                let v = (p(2 * x, 2 * y) + p(2 * x + 1, 2 * y) + p(2 * x, 2 * y + 1) + p(2 * x + 1, 2 * y + 1) + 2) / 4;
                out[((y * nw + x) * 4 + c) as usize] = v as u8;
            }
        }
    }
    out
}
