//! Covers: fetch once, keep on disk, shrink to the size they're shown at, and pick three colours for the room.

use crate::room::{Tiny, TINY};
use crate::store;
use gpui::RenderImage;
use std::sync::Arc;

pub struct Art {
    pub image: Arc<RenderImage>,
    pub palette: [u32; 3],
    pub tiny: Tiny,
    /// the same with its greens and blues moved to the warm side
    pub warm: Tiny,
}

/// Add this to a size for a video's picture, 16:9.
pub const WIDE: u32 = 1 << 16;

/// The same picture at about `px` pixels: services will send any size, and a list doesn't need the big one.
pub fn sized(url: &str, px: u32) -> String {
    if url.contains("googleusercontent.com") || url.contains("ggpht.com") {
        if let Some(i) = url.rfind('=') {
            if url[i..].starts_with("=w") || url[i..].starts_with("=s") {
                return format!("{}=w{px}-h{px}-l90-rj", &url[..i]);
            }
        }
    }
    // Apple: …/600x600bb.jpg
    if url.contains("mzstatic.com") {
        if let Some(i) = url.rfind('/') {
            if url[i + 1..].contains('x') && url[i + 1..].contains("bb.") {
                return format!("{}/{px}x{px}bb.jpg", &url[..i]);
            }
        }
    }
    url.to_string()
}

/// The sleeve of a song that has no cover.
pub const BLANK: &str = "lamp:blank";
/// The picture's bytes, from disk if lamp has seen it before. Runs on a blocking thread.
pub fn bytes(url: &str) -> anyhow::Result<Vec<u8>> {
    if url == BLANK {
        return Ok(include_bytes!("../assets/blank.jpg").to_vec());
    }
    if let Some(p) = url.strip_prefix("file:") {
        return Ok(std::fs::read(p)?);
    }
    if let Some(b) = store::get_bytes("art", url) {
        return Ok(b);
    }
    let b = ureq::get(url).call()?.into_body().with_config().limit(8 * 1024 * 1024).read_to_vec()?;
    image::guess_format(&b)?;
    store::put_bytes("art", url, &b);
    Ok(b)
}

/// Video thumbnails often come with black above and below the picture: just the picture, then.
pub fn unboxed(img: image::DynamicImage) -> image::DynamicImage {
    use image::GenericImageView;
    let (w, h) = img.dimensions();
    if w * 5 < h * 6 || h < 60 {
        return img; // a cover, not a video
    }
    let bright = |y: u32| (0..32).map(|i| img.get_pixel((i * 2 + 1) * w / 64, y).0[..3].iter().copied().max().unwrap_or(0)).filter(|v| *v > 24).count();
    let run = |from_top: bool| (0..h / 5).take_while(|k| bright(if from_top { *k } else { h - 1 - k }) == 0).count() as u32;
    let (top, low) = (run(true), run(false));
    let bar = top.min(low);
    // two bars alike, and the picture starts right after them: a dark film wouldn't line up like that
    if bar * 50 >= h && top.abs_diff(low) * 40 <= h && bright(bar + h / 40 + 1) > 5 && bright(h - 2 - bar - h / 40) > 5 {
        let cut = top.max(low) + 2;
        img.crop_imm(0, cut, w, h - 2 * cut)
    } else {
        img
    }
}

/// The middle square of a cover (video thumbnails are wide), at `px` pixels, RGBA.
pub fn square(b: &[u8], px: u32) -> anyhow::Result<image::RgbaImage> {
    let img = unboxed(image::load_from_memory(b)?);
    let s = img.width().min(img.height());
    let sq = img.crop_imm((img.width() - s) / 2, (img.height() - s) / 2, s, s);
    Ok(if s == px { sq.to_rgba8() } else { sq.resize_exact(px, px, image::imageops::FilterType::Triangle).to_rgba8() })
}

pub fn to_image(mut rgba: image::RgbaImage) -> Arc<RenderImage> {
    for p in rgba.pixels_mut() {
        p.0.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![image::Frame::new(rgba)]))
}
pub fn from_bgra(px: Vec<u8>, w: u32, h: u32) -> Option<Arc<RenderImage>> {
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(w, h, px)?)])))
}

/// Runs on a blocking thread.
pub fn load(url: &str, px: u32) -> anyhow::Result<Art> {
    if px & WIDE != 0 {
        let px = px - WIDE;
        let b = bytes(url)?;
        let img = unboxed(image::load_from_memory(&b)?);
        let (w, h) = (img.width(), img.height());
        let (cw, ch) = if w * 9 > h * 16 { (h * 16 / 9, h) } else { (w, w * 9 / 16) };
        let pic = img.crop_imm((w - cw) / 2, (h - ch) / 2, cw, ch).resize_exact(px, px * 9 / 16, image::imageops::FilterType::Triangle).to_rgba8();
        return Ok(Art { image: to_image(pic), ..make(&b, 64)? });
    }
    make(&bytes(&sized(url, px.max(120)))?, px)
}

/// A cover file, ready to show and to light the room.
pub fn make(file: &[u8], px: u32) -> anyhow::Result<Art> {
    let rgba = square(file, px)?;
    let small = image::imageops::resize(&rgba, TINY, TINY, image::imageops::FilterType::Triangle);
    let mut tiny: Vec<[f32; 3]> = small.pixels().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
    soften(&mut tiny);
    let palette = palette(&image::imageops::resize(&rgba, 32, 32, image::imageops::FilterType::Triangle));
    Ok(Art { image: to_image(rgba), palette, warm: Arc::new(tiny.iter().map(|c| crate::room::warm(*c)).collect()), tiny: Arc::new(tiny) })
}

/// Just the main colour.
pub fn palette_of(img: &image::RgbaImage) -> u32 {
    palette(&image::imageops::resize(img, 32, 32, image::imageops::FilterType::Triangle))[0]
}

fn soften(t: &mut Vec<[f32; 3]>) {
    let n = TINY as i32;
    for _ in 0..3 {
        let src = t.clone();
        for y in 0..n {
            for x in 0..n {
                let mut s = [0f32; 3];
                for (dx, dy) in [(0, 0), (0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let p = src[((y + dy).clamp(0, n - 1) * n + (x + dx).clamp(0, n - 1)) as usize];
                    for k in 0..3 {
                        s[k] += p[k] / 6.;
                    }
                }
                t[(y * n + x) as usize] = s;
            }
        }
    }
}

/// The cover's three most telling colours, different from each other and bright enough to glow.
fn palette(small: &image::RgbaImage) -> [u32; 3] {
    let mut buckets = std::collections::HashMap::<u16, [u32; 4]>::new();
    for p in small.pixels() {
        let key = ((p[0] as u16 >> 4) << 8) | ((p[1] as u16 >> 4) << 4) | (p[2] as u16 >> 4);
        let e = buckets.entry(key).or_default();
        for k in 0..3 {
            e[k] += p[k] as u32;
        }
        e[3] += 1;
    }
    let mut c: Vec<(f32, f32, f32, f32)> = buckets
        .values()
        .map(|e| {
            let (h, s, v) = hsv([(e[0] / e[3]) as u8, (e[1] / e[3]) as u8, (e[2] / e[3]) as u8]);
            (s * v * (e[3] as f32).sqrt() * if v < 0.2 { 0.1 } else { 1. }, h, s, v)
        })
        .collect();
    c.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<(f32, f32, f32)> = Vec::new();
    for &(score, h, s, v) in &c {
        let far = out.iter().all(|o| {
            let d = (o.0 - h).abs();
            d.min(360. - d) > 32.
        });
        if out.is_empty() || (far && score > c[0].0 * 0.08) {
            out.push((h, s, v));
        }
        if out.len() == 3 {
            break;
        }
    }
    let first = out.first().copied().unwrap_or((30., 0.5, 1.));
    // a black and white cover gets lamplight, not a made-up colour
    if first.1 < 0.12 {
        return [0xffc98a, 0xf3e3c8, 0xb9a6d8];
    }
    while out.len() < 3 {
        let k = out.len() as f32;
        out.push(((first.0 + 28. * if out.len() == 1 { 1. } else { -1.3 } + 360.) % 360., first.1 * 0.9, first.2 * (1. - 0.05 * k)));
    }
    std::array::from_fn(|i| {
        let c = from_hsv(out[i].0, out[i].1.clamp(0.35, 0.85), out[i].2.max(0.78));
        // blue and violet read darker than they measure: lift them so text in that colour is legible
        let l = (0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32) / 255.;
        let hex = ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32;
        crate::theme::mix(hex, 0xffffff, ((0.52 - l) * 1.1).clamp(0., 0.5))
    })
}

fn hsv([r, g, b]: [u8; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes() {
        assert_eq!(sized("https://lh3.googleusercontent.com/abc=w544-h544-l90-rj", 120), "https://lh3.googleusercontent.com/abc=w120-h120-l90-rj");
        assert_eq!(sized("https://i.scdn.co/image/ab67", 120), "https://i.scdn.co/image/ab67");
        assert_eq!(sized("https://is1-ssl.mzstatic.com/image/thumb/x/600x600bb.jpg", 226), "https://is1-ssl.mzstatic.com/image/thumb/x/226x226bb.jpg");
    }
    #[test]
    fn black_bars_go() {
        let boxed = image::RgbImage::from_fn(480, 360, |_, y| if (45..315).contains(&y) { image::Rgb([200, 40, 90]) } else { image::Rgb([0, 0, 0]) });
        assert_eq!(unboxed(boxed.into()).height(), 266);
        let film = image::RgbImage::from_fn(400, 225, |_, y| if (15..210).contains(&y) { image::Rgb([90, 140, 40]) } else { image::Rgb([4, 4, 4]) });
        assert_eq!(unboxed(film.into()).height(), 191);
        // covers are left as they are
        let cover = image::RgbImage::from_fn(320, 320, |_, y| if (40..280).contains(&y) { image::Rgb([90, 140, 40]) } else { image::Rgb([4, 4, 4]) });
        assert_eq!(unboxed(cover.into()).height(), 320);
        let night = image::RgbImage::from_fn(480, 360, |x, y| if x < 200 && y < 20 { image::Rgb([90, 90, 90]) } else { image::Rgb([0, 0, 0]) });
        assert_eq!(unboxed(night.into()).height(), 360);
    }
    #[test]
    fn grey_covers_get_lamplight() {
        let img = image::RgbaImage::from_pixel(32, 32, image::Rgba([90, 90, 90, 255]));
        assert_eq!(palette(&img)[0], 0xffc98a);
        let red = image::RgbaImage::from_fn(32, 32, |x, _| if x < 20 { image::Rgba([220, 30, 40, 255]) } else { image::Rgba([30, 60, 220, 255]) });
        let p = palette(&red);
        assert!(p[0] != p[1] && p[1] != p[2]);
    }
}
