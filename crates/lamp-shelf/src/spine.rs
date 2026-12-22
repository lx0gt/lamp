//! Printed spines (title and artist down the edge, like a real sleeve), placeholder covers, and small image helpers.

use crate::Album;

/// A bold sans from the system, for spine lettering.
pub fn load_font() -> Option<fontdue::Font> {
    let candidates = [
        r"C:\Windows\Fonts\arialbd.ttf",
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/Library/Fonts/Arial Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
    ];
    for p in candidates {
        if let Ok(bytes) = std::fs::read(p) {
            if let Ok(f) = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()) {
                return Some(f);
            }
        }
    }
    None
}

fn lum(c: [u8; 3]) -> f32 {
    (0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32) / 255.
}

/// RGBA, `w`×`h`: the spine read left to right (the shader turns it to run down the edge).
pub fn render(font: Option<&fontdue::Font>, a: &Album, index: usize, w: u32, h: u32) -> Vec<u8> {
    let bg = a.color;
    let ink: [u8; 3] = if lum(bg) > 0.55 { [22, 20, 18] } else { [238, 234, 226] };
    let mut px = vec![0u8; (w * h * 4) as usize];
    for i in 0..(w * h) as usize {
        // printed card: a faint vertical shading so it never looks flat
        let y = (i as u32 / w) as f32 / h as f32;
        let shade = 0.92 + 0.08 * (1.0 - (y - 0.5).abs() * 2.0);
        px[i * 4] = (bg[0] as f32 * shade) as u8;
        px[i * 4 + 1] = (bg[1] as f32 * shade) as u8;
        px[i * 4 + 2] = (bg[2] as f32 * shade) as u8;
        px[i * 4 + 3] = 255;
    }
    let Some(font) = font else { return px };
    let mut draw = |text: &str, size: f32, x0: f32, alpha: f32, px: &mut Vec<u8>| -> f32 {
        let mut x = x0;
        let base = h as f32 * 0.5 + size * 0.36;
        for ch in text.chars() {
            let (m, bmp) = font.rasterize(ch, size);
            let gx = x + m.xmin as f32;
            let gy = base - m.height as f32 - m.ymin as f32;
            for yy in 0..m.height {
                for xx in 0..m.width {
                    let (tx, ty) = (gx as i32 + xx as i32, gy as i32 + yy as i32);
                    if tx < 0 || ty < 0 || tx >= w as i32 - 8 || ty >= h as i32 {
                        continue;
                    }
                    let cov = bmp[yy * m.width + xx] as f32 / 255. * alpha;
                    let o = ((ty as u32 * w + tx as u32) * 4) as usize;
                    for c in 0..3 {
                        px[o + c] = (px[o + c] as f32 * (1. - cov) + ink[c] as f32 * cov) as u8;
                    }
                }
            }
            x += m.advance_width;
            if x > w as f32 - 140. {
                break;
            }
        }
        x
    };
    let x = draw(&a.artist.to_uppercase(), h as f32 * 0.50, 34., 1.0, &mut px);
    let x = draw("  ·  ", h as f32 * 0.46, x, 0.7, &mut px);
    draw(&a.title, h as f32 * 0.46, x, 0.92, &mut px);
    // catalogue number at the far end, like a label's
    let cat = format!("LMP-{:04}", 1000 + index);
    let width: f32 = cat.chars().map(|c| font.metrics(c, h as f32 * 0.32).advance_width).sum();
    draw(&cat, h as f32 * 0.32, w as f32 - 24. - width, 0.75, &mut px);
    px
}

/// Before the art arrives: the colour of the spine with the title set large, like a plain label sleeve.
pub fn placeholder_cover(a: &Album, size: u32) -> Vec<u8> {
    let mut px = vec![0u8; (size * size * 4) as usize];
    let c = a.color;
    for y in 0..size {
        for x in 0..size {
            let o = ((y * size + x) * 4) as usize;
            let t = 0.75 + 0.25 * (1. - (x as f32 / size as f32 * 0.6 + y as f32 / size as f32 * 0.4));
            px[o] = (c[0] as f32 * t) as u8;
            px[o + 1] = (c[1] as f32 * t) as u8;
            px[o + 2] = (c[2] as f32 * t) as u8;
            px[o + 3] = 255;
        }
    }
    px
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
