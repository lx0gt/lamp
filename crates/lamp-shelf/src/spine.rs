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

/// The neon sign: lamp's own mark and name. Red = the glass tube, green = its close glow, blue = its wide glow.
pub fn sign(size: u32) -> Vec<u8> {
    let mut c = Canvas::new(512., 512., size as f32 / 512.);
    let thin = canvas::LAMP_MARK.replace("4.2", "2.0").replace("3.4", "1.8").replace("\"3\"", "\"1.6\"");
    c.icon(&thin, 64., 60., 146., 220., 0xffffff, 1.);
    c.text("lamp", 262., 208., 240., hand(92.), canvas::rgb(0xffffff, 1.), Align::Left, 0.);
    let core: Vec<f32> = c.rgba().chunks_exact(4).map(|p| p[3] as f32 / 255.).collect();
    let n = size as usize;
    let blur = |src: &[f32], r: usize| {
        // two passes of a box each way: close enough to a gaussian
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
    };
    let (near, far) = (blur(&core, size as usize / 120), blur(&core, size as usize / 16));
    (0..n * n).flat_map(|i| [(core[i] * 255.) as u8, (near[i] * 255.).min(255.) as u8, (far[i] * 5. * 255.).min(255.) as u8, 255]).collect()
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
