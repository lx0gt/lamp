//! Dust in lamplight: a cover comes apart into specks of its own colours, they drift on one slow current like something
//! poured into water, and come together where it is now. Or a few just rise from what you picked.

use gpui::{point, px, quad, size, App, Bounds, Pixels, RenderImage, Window};
use std::collections::HashMap;

/// Specks across a cover.
const N: usize = 17;
const MOST: usize = 900;

struct Speck {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    /// its place in the cover it's going to, 0..1
    at: Option<(f32, f32)>,
    age: f32,
    life: f32,
    size: f32,
    c: u32,
    bright: bool,
}
/// Where covers are on screen right now, by what they belong to.
pub type Spots = HashMap<String, Bounds<Pixels>>;

#[derive(Default)]
pub struct Dust {
    specks: Vec<(Speck, usize)>,
    /// who each group is flying to
    to: Vec<String>,
    t: f32,
    seed: u32,
}

/// The colours of a picture on a grid, N by N.
fn colours(i: &RenderImage) -> Vec<u32> {
    let (s, b) = (i.size(0), i.as_bytes(0));
    let (w, h) = (s.width.0 as usize, s.height.0 as usize);
    let Some(b) = b.filter(|b| b.len() >= w * h * 4 && w > 0 && h > 0) else { return vec![] };
    (0..N * N).map(|k| { let (x, y) = ((k % N * 2 + 1) * w / (N * 2), (k / N * 2 + 1) * h / (N * 2)); let p = (y * w + x) * 4; (b[p + 2] as u32) << 16 | (b[p + 1] as u32) << 8 | b[p] as u32 }).collect()
}
fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// The current everything floats on: it turns, it never piles up (the curl of a few waves).
fn current(x: f32, y: f32, t: f32) -> (f32, f32) {
    let (a, b, c) = (x * 0.034 + t * 1.5, y * 0.041 - t * 1.2, x * 0.077 - y * 0.066 + t * 2.3);
    (-a.sin() * b.sin() * 0.041 - c.cos() * 0.033, -(a.cos() * b.cos() * 0.034 + c.cos() * 0.0385))
}

impl Dust {
    fn rnd(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn alive(&self) -> bool {
        !self.specks.is_empty()
    }
    /// The cover at `from` comes apart and gathers again at whoever's called `to`.
    pub fn send(&mut self, from: Bounds<Pixels>, to: &str, img: &RenderImage) {
        let c = colours(img);
        if c.is_empty() || self.specks.len() + c.len() > MOST {
            return;
        }
        let g = self.group(to);
        let (x0, y0, w, h) = (f32::from(from.origin.x), f32::from(from.origin.y), f32::from(from.size.width), f32::from(from.size.height));
        for (k, c) in c.into_iter().enumerate() {
            let (u, v) = ((k % N) as f32 / (N - 1) as f32, (k / N) as f32 / (N - 1) as f32);
            let (a, b, d) = (self.rnd(), self.rnd(), self.rnd());
            self.specks.push((Speck { x: x0 + u * w, y: y0 + v * h, vx: (a - 0.5) * 26., vy: (b - 0.6) * 26., at: Some((u, v)), age: -(u * 0.10 + d * 0.06), life: 0.86 + d * 0.16, size: w / N as f32 * (0.55 + a * 0.55), c: crate::theme::mix(c, 0xffffff, if b > 0.8 { 0.45 } else { 0.06 }), bright: b > 0.8 }, g));
        }
    }
    /// A few specks rise from the edge of what was picked.
    pub fn lift(&mut self, from: Bounds<Pixels>, img: &RenderImage) {
        let c = colours(img);
        if c.is_empty() || self.specks.len() > MOST - 80 {
            return;
        }
        let g = self.group("");
        let (x0, y0, w, h) = (f32::from(from.origin.x), f32::from(from.origin.y), f32::from(from.size.width), f32::from(from.size.height));
        for _ in 0..70 {
            let (a, b, d) = (self.rnd() * std::f32::consts::TAU, self.rnd(), self.rnd());
            let (sx, sy) = (a.cos(), a.sin());
            let (u, v) = (0.5 + sx * 0.5, 0.5 + sy * 0.5);
            let c = c[(v * (N - 1) as f32) as usize * N + (u * (N - 1) as f32) as usize];
            self.specks.push((Speck { x: x0 + u * w, y: y0 + v * h, vx: sx * (14. + b * 40.), vy: sy * (14. + b * 40.) - 10., at: None, age: -d * 0.12, life: 0.5 + b * 0.6, size: 1.2 + d * 1.5, c: crate::theme::mix(c, 0xffffff, 0.35), bright: d > 0.6 }, g));
        }
    }
    fn group(&mut self, to: &str) -> usize {
        if self.specks.is_empty() {
            self.to.clear();
        }
        self.to.push(to.to_string());
        self.to.len() - 1
    }
    pub fn step(&mut self, dt: f32, spots: &Spots) {
        self.t += dt;
        let (t, to) = (self.t, &self.to);
        self.specks.retain_mut(|(s, g)| {
            s.age += dt;
            if s.age < 0. {
                return true;
            }
            let k = s.age / s.life;
            let (cx, cy) = current(s.x, s.y, t);
            let goal = s.at.and_then(|(u, v)| spots.get(&to[*g]).map(|b| (f32::from(b.origin.x) + u * f32::from(b.size.width), f32::from(b.origin.y) + v * f32::from(b.size.height))));
            // loose at first, then it's drawn in and the current lets go of it
            let pull = if goal.is_some() { ease(0.18, 0.95, k) } else { 0. };
            let free = 1. - pull;
            s.vx += (cx * 5200. * free - s.vx * 3.2) * dt;
            s.vy += (cy * 5200. * free - s.vy * 3.2 - if s.at.is_none() { 26. } else { 0. }) * dt;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            if let Some((gx, gy)) = goal {
                let f = 1. - (-dt * (2. + 26. * pull * pull)).exp();
                s.x += (gx - s.x) * f;
                s.y += (gy - s.y) * f;
            }
            k < 1.
        });
    }
    /// How much of the real cover is there again, for one that's being gathered: 0..1.
    pub fn gathered(&self, who: &str) -> Option<f32> {
        let g = self.to.iter().rposition(|t| t == who && !who.is_empty())?;
        let (mut n, mut sum) = (0, 0.);
        for (s, _) in self.specks.iter().filter(|s| s.1 == g) {
            n += 1;
            sum += (s.age / s.life).clamp(0., 1.);
        }
        (n > 0).then(|| ease(0.66, 0.97, sum / n as f32))
    }
    pub fn paint(&self, window: &mut Window, _: &mut App) {
        for (s, _) in &self.specks {
            if s.age < 0. && s.at.is_none() {
                continue;
            }
            let k = (s.age / s.life).clamp(0., 1.);
            let (a, r) = if s.at.is_some() { (1. - ease(0.9, 1., k) * 0.6, s.size * (1. - 0.45 * ease(0., 0.3, k) + 0.45 * ease(0.7, 1., k))) } else { ((1. - k).powi(2) * ease(0., 0.1, k), s.size) };
            let c = gpui::Hsla::from(gpui::rgb(s.c)).opacity(a);
            // some of them catch the light
            if s.bright {
                let (r, lit) = (r * 3.4, gpui::Hsla::from(gpui::rgb(crate::theme::mix(s.c, 0xffffff, 0.5))).opacity(a * 0.16));
                window.paint_quad(quad(Bounds::new(point(px(s.x - r / 2.), px(s.y - r / 2.)), size(px(r), px(r))), px(r / 2.), lit, px(0.), gpui::transparent_black(), Default::default()));
            }
            window.paint_quad(quad(Bounds::new(point(px(s.x - r / 2.), px(s.y - r / 2.)), size(px(r), px(r))), px(r / 2.), c, px(0.), gpui::transparent_black(), Default::default()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_gathers_where_it_should() {
        let img = RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_pixel(40, 40, image::Rgba([10, 20, 200, 255])))]);
        let at = |x: f32, y: f32| Bounds::new(point(px(x), px(y)), size(px(46.), px(46.)));
        let mut d = Dust { seed: 7, ..Default::default() };
        d.send(at(20., 500.), "a", &img);
        assert_eq!(d.specks.len(), N * N);
        assert!(d.specks.iter().any(|s| s.0.c >> 16 > 0xc0 && s.0.c & 0xff < 0x30));
        let spots = Spots::from([("a".into(), at(20., 60.))]);
        let (mut worst, mut n) = (0f32, 0);
        while d.alive() && n < 200 {
            d.step(1. / 60., &spots);
            n += 1;
            for (s, _) in d.specks.iter().filter(|s| s.0.age / s.0.life > 0.97) {
                let (u, v) = s.at.unwrap();
                worst = worst.max((s.x - 20. - u * 46.).abs().max((s.y - 60. - v * 46.).abs()));
            }
        }
        assert!(worst < 6. && (45..90).contains(&n), "{worst} {n}");
    }
}
