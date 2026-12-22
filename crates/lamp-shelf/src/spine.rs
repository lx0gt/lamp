//! Printed spines (title and artist down the edge, like a real sleeve), placeholder covers, and small image helpers.

use crate::canvas::{self, bold, hand, sans, Align, Canvas};
use crate::Album;

fn lum(c: [u8; 3]) -> f32 {
    (0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32) / 255.
}

fn hex(c: [u8; 3]) -> u32 {
    (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32
}

/// RGBA, `w`×`h`: the spine read left to right (the shader turns it to run down the edge).
pub fn render(a: &Album, index: usize, w: u32, h: u32) -> Vec<u8> {
    let bg = hex(a.color);
    let ink = if lum(a.color) > 0.55 { 0x161412 } else { 0xeeeae2 };
    let (wf, hf) = (w as f32, h as f32);
    let mut c = Canvas::new(wf, hf, 1.);
    c.clear(canvas::rgb(bg, 1.));
    // labels print their spines differently: a colour band, a hairline, or nothing
    match index % 5 {
        0 => c.rect(0., 0., 26., hf, 0., canvas::rgb(ink, 0.85)),
        2 => {
            c.rect(20., 0., 2., hf, 0., canvas::rgb(ink, 0.6));
            c.rect(wf - 150., 0., 2., hf, 0., canvas::rgb(ink, 0.6));
        }
        _ => {}
    }
    let end = wf - 160.;
    let by_hand = index % 7 == 3;
    let f = if by_hand { hand(hf * 0.66) } else { bold(hf * 0.47) };
    let y = |size: f32| (hf - size * 1.24) / 2.;
    let artist = if by_hand { a.artist.to_lowercase() } else { a.artist.to_uppercase() };
    let used = c.text(&artist, 40., y(f.size), (end - 40.).min(wf * 0.45), f, canvas::rgb(ink, 1.), Align::Left, 0.).min(wf * 0.45);
    let f2 = if by_hand { hand(hf * 0.62) } else { sans(hf * 0.45) };
    let x = 40. + used + 26.;
    c.text(&a.title, x, y(f2.size), (end - x).max(10.), f2, canvas::rgb(ink, 0.88), Align::Left, 0.);
    // catalogue number at the far end
    c.text(&format!("LMP {:04}", 1000 + index), wf - 140., y(hf * 0.28), 120., sans(hf * 0.28), canvas::rgb(ink, 0.75), Align::Right, 0.);
    c.rgba()
}

/// Before the art arrives: the title set large on plain card, with lamp's mark in the corner.
pub fn placeholder_cover(a: &Album, size: u32) -> Vec<u8> {
    let mut c = Canvas::new(300., 300., size as f32 / 300.);
    let ink = if lum(a.color) > 0.55 { 0x161412 } else { 0xeeeae2 };
    c.clear(canvas::rgb(hex(a.color), 1.));
    c.grad(0., 0., 300., 300., 0., canvas::rgb(0xffffff, 0.08), canvas::rgb(0, 0.18));
    c.lines(&a.title.to_lowercase(), 22., 20., 256., 4, hand(40.), canvas::rgb(ink, 0.95), Align::Left, 0.);
    c.text(&a.artist, 22., 262., 200., sans(14.), canvas::rgb(ink, 0.7), Align::Left, 0.);
    c.icon(canvas::LAMP_MARK, 64., 244., 244., 36., ink, 0.7);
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
