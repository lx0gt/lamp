//! midnite's logo as a solid thing: cut out of a slab from the drawing's distance field, its front edge rounded over.

use crate::Vertex;

/// How tall it is, how deep, and how round its edge, in metres.
const TALL: f32 = 0.370;
pub const DEEP: f32 = 0.062;
const ROUND: f32 = 0.011;
/// Take every so many of the drawing's pixels.
const STEP: usize = 2;

/// Front at +DEEP, back at 0, its middle on the origin.
pub fn mesh() -> (Vec<Vertex>, Vec<u32>) {
    let Some(img) = image::load_from_memory(include_bytes!("viz/logo.png")).ok().map(|i| i.to_luma16()) else { return Default::default() };
    let (w, h) = (img.width() as usize / STEP, img.height() as usize / STEP);
    // distance to the edge in pixels, more inside than out
    let raw = |x: usize, y: usize| (img.get_pixel((x * STEP) as u32, (y * STEP) as u32)[0] as f32 / 32767.5 - 1.) * img.height() as f32 / 2.;
    let d: Vec<f32> = (0..w * h).map(|i| raw(i % w, i / w)).collect();
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for (i, _) in d.iter().enumerate().filter(|v| *v.1 > 0.) {
        let p = [(i % w) as f32, (i / w) as f32];
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let k = TALL / ((hi[1] - lo[1]) * STEP as f32);
    let mid = [(lo[0] + hi[0]) / 2., (lo[1] + hi[1]) / 2.];
    let at = |x: f32, y: f32| ((x - mid[0]) * STEP as f32 * k, (mid[1] - y) * STEP as f32 * k);
    let grad = |x: usize, y: usize| {
        let g = |x: usize, y: usize| d[y.min(h - 1) * w + x.min(w - 1)];
        let v = (g(x + 1, y) - g(x.saturating_sub(1), y), -(g(x, y + 1) - g(x, y.saturating_sub(1))));
        let l = v.0.hypot(v.1).max(1e-4);
        (v.0 / l, v.1 / l)
    };
    let mut v: Vec<Vertex> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    // a point of the front: how far in it is says how far it has rounded over
    let front = |x: f32, y: f32, dist: f32, g: (f32, f32)| {
        let t = (1. - (dist * k / ROUND).clamp(0., 1.)).max(0.);
        let up = (1. - t * t).max(0.).sqrt();
        let (px, py) = at(x, y);
        Vertex { pos: [px, py, DEEP - ROUND * (1. - up)], nrm: [-g.0 * t, -g.1 * t, up.max(0.02)], uv: [0., 0.], face: 4. }
    };
    let mut node = vec![u32::MAX; w * h];
    let mut edge = std::collections::HashMap::<(usize, usize), (u32, u32, u32)>::new();
    for y in 0..h - 1 {
        for x in 0..w - 1 {
            // walk round the cell and keep what's inside
            let c = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
            let ids = c.map(|(x, y)| y * w + x);
            if ids.iter().all(|i| d[*i] <= 0.) {
                continue;
            }
            let mut ring: Vec<u32> = Vec::with_capacity(6);
            let mut cuts: Vec<(u32, u32)> = Vec::with_capacity(4);
            for n in 0..4 {
                let (a, b) = (n, (n + 1) % 4);
                if d[ids[a]] > 0. {
                    if node[ids[a]] == u32::MAX {
                        node[ids[a]] = v.len() as u32;
                        v.push(front(c[a].0 as f32, c[a].1 as f32, d[ids[a]], grad(c[a].0, c[a].1)));
                    }
                    ring.push(node[ids[a]]);
                }
                if (d[ids[a]] > 0.) != (d[ids[b]] > 0.) {
                    let key = (ids[a].min(ids[b]), ids[a].max(ids[b]));
                    let e = *edge.entry(key).or_insert_with(|| {
                        let t = d[ids[a]] / (d[ids[a]] - d[ids[b]]);
                        let m = |p: usize, q: usize| p as f32 + (q as f32 - p as f32) * t;
                        let (ga, gb) = (grad(c[a].0, c[a].1), grad(c[b].0, c[b].1));
                        let g = (ga.0 + (gb.0 - ga.0) * t, ga.1 + (gb.1 - ga.1) * t);
                        let f = front(m(c[a].0, c[b].0), m(c[a].1, c[b].1), 0., g);
                        let side = |z: f32| Vertex { pos: [f.pos[0], f.pos[1], z], nrm: [-g.0, -g.1, 0.], uv: [0., 0.], face: 0. };
                        let at = v.len() as u32;
                        v.extend([f, side(DEEP - ROUND), side(0.)]);
                        (at, at + 1, at + 2)
                    });
                    ring.push(e.0);
                    cuts.push((e.1, e.2));
                }
            }
            for n in 1..ring.len() - 1 {
                idx.extend([ring[0], ring[n], ring[n + 1]]);
            }
            for p in cuts.chunks_exact(2) {
                idx.extend([p[0].0, p[0].1, p[1].1, p[0].0, p[1].1, p[1].0]);
            }
        }
    }
    (v, idx)
}

#[cfg(test)]
mod tests {
    #[test]
    fn is_one_solid_piece() {
        let (v, i) = super::mesh();
        assert!(v.len() > 5000 && i.len() > 30000 && i.iter().all(|k| (*k as usize) < v.len()));
        let tall = v.iter().map(|p| p.pos[1]).fold(f32::MIN, f32::max) - v.iter().map(|p| p.pos[1]).fold(f32::MAX, f32::min);
        assert!((tall - super::TALL).abs() < 0.01, "{tall}");
        assert!(v.iter().all(|p| p.pos[2] >= 0. && p.pos[2] <= super::DEEP + 1e-5));
    }
}
