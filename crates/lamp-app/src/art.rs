//! Album art: fetch, hand to GPUI, and pick lamp's accent colour from it.

use std::sync::Arc;

pub struct Art {
    pub image: Arc<gpui::Image>,
    /// 0xRRGGBB
    pub accent: u32,
}

/// Runs on a blocking thread.
pub fn fetch(url: &str) -> anyhow::Result<Art> {
    let bytes = ureq::get(url).call()?.into_body().with_config().limit(8 * 1024 * 1024).read_to_vec()?;
    let fmt = image::guess_format(&bytes)?;
    let gfmt = match fmt {
        image::ImageFormat::Png => gpui::ImageFormat::Png,
        image::ImageFormat::WebP => gpui::ImageFormat::Webp,
        _ => gpui::ImageFormat::Jpeg,
    };
    let accent = image::load_from_memory_with_format(&bytes, fmt).map(|i| accent_of(&i)).unwrap_or(super::theme::ACCENT);
    Ok(Art { image: Arc::new(gpui::Image::from_bytes(gfmt, bytes)), accent })
}

/// The most vivid colour in the picture, lifted so it reads on lamp's dark panels.
fn accent_of(img: &image::DynamicImage) -> u32 {
    let small = img.thumbnail(32, 32).to_rgb8();
    let (mut best, mut best_score) = ([255u8, 184, 107], -1.0f32);
    // average colour of each 6-bit bucket, scored by how vivid and how common it is
    let mut buckets = std::collections::HashMap::<u16, (u32, u32, u32, u32)>::new();
    for p in small.pixels() {
        let key = ((p[0] as u16 >> 4) << 8) | ((p[1] as u16 >> 4) << 4) | (p[2] as u16 >> 4);
        let e = buckets.entry(key).or_default();
        e.0 += p[0] as u32;
        e.1 += p[1] as u32;
        e.2 += p[2] as u32;
        e.3 += 1;
    }
    for (_, (r, g, b, n)) in buckets {
        let c = [(r / n) as u8, (g / n) as u8, (b / n) as u8];
        let (h, s, v) = hsv(c);
        let _ = h;
        let score = s * v * (n as f32).sqrt() * if v < 0.2 { 0.1 } else { 1.0 };
        if score > best_score {
            best_score = score;
            best = c;
        }
    }
    // keep it bright enough to read on a dark background
    let (h, s, v) = hsv(best);
    let c = from_hsv(h, s.clamp(0.35, 0.85), v.max(0.75));
    ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32
}

fn hsv([r, g, b]: [u8; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (if h < 0.0 { h + 360.0 } else { h }, if max == 0.0 { 0.0 } else { d / max }, max)
}

fn from_hsv(h: f32, s: f32, v: f32) -> [u8; 3] {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [((r + m) * 255.0) as u8, ((g + m) * 255.0) as u8, ((b + m) * 255.0) as u8]
}
