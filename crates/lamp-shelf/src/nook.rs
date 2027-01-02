//! What stands on the walnut shelf between the covers: a brass lamp with a linen shade, lit, a plant that hangs over the
//! edge, and a few records on their side. The lamp is lamp's own: the shade sits a little crooked, with its scribble on.
//! Everything here is measured from the middle of the shelf's top, in metres.

use crate::{scene::hash, Vertex};
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::{PI, TAU};

/// The shelf: half its width, how deep, and how high its top is.
pub const HALF: f32 = 0.395;
pub const DEEP: f32 = 0.165;
pub const TOP: f32 = 1.560;
/// The lamp's place on it, and its bulb.
pub const LAMP: Vec3 = Vec3::new(-0.055, 0., 0.088);
pub const BULB: f32 = 0.318;
pub const PLANT: Vec3 = Vec3::new(0.268, 0., 0.082);

type Shape = (Vec<Vertex>, Vec<u32>);

/// Turned on a lathe: radius and height, from the foot up. Sharp corners are given twice.
fn lathe(line: &[(f32, f32)], seg: u32) -> Shape {
    let (mut v, mut idx) = (vec![], vec![]);
    for w in line.windows(2).filter(|w| w[0] != w[1]) {
        let ((r0, y0), (r1, y1)) = (w[0], w[1]);
        let n = Vec3::new(y1 - y0, r0 - r1, 0.).normalize_or_zero();
        let base = v.len() as u32;
        for s in 0..=seg {
            let a = s as f32 / seg as f32 * TAU;
            for (r, y) in [(r0, y0), (r1, y1)] {
                v.push(Vertex { pos: [a.cos() * r, y, a.sin() * r], nrm: [a.cos() * n.x, n.y, a.sin() * n.x], uv: [s as f32 / seg as f32, y], face: 6. });
            }
        }
        for s in 0..seg {
            let i = base + s * 2;
            idx.extend_from_slice(&[i, i + 1, i + 3, i, i + 3, i + 2]);
        }
    }
    // smooth where two bands meet: the same normal on both sides of the joint, unless it's a corner
    let ring = (seg as usize + 1) * 2;
    for b in 1..v.len() / ring {
        for s in 0..=seg as usize {
            let (i, j) = ((b - 1) * ring + s * 2 + 1, b * ring + s * 2);
            let (a, c) = (Vec3::from(v[i].nrm), Vec3::from(v[j].nrm));
            if v[i].pos == v[j].pos && a.dot(c) > 0.55 {
                let n: [f32; 3] = (a + c).normalize().into();
                (v[i].nrm, v[j].nrm) = (n, n);
            }
        }
    }
    (v, idx)
}

/// The lamp's foot and stem.
pub fn foot() -> Shape {
    let mut l = vec![(0.0001, 0.), (0.082, 0.), (0.084, 0.004), (0.083, 0.011), (0.078, 0.0145), (0.050, 0.0185), (0.026, 0.024), (0.013, 0.033), (0.0085, 0.046), (0.0078, 0.060)];
    // a turned knob on the way up
    for k in 0..=8 {
        let a = k as f32 / 8. * PI;
        l.push((0.0078 + 0.0115 * a.sin(), 0.066 + 0.0115 * (1. - a.cos())));
    }
    l.extend([(0.0070, 0.096), (0.0070, 0.205), (0.0105, 0.208), (0.0105, 0.214), (0.0160, 0.218), (0.0175, 0.226), (0.0175, 0.262), (0.0120, 0.268), (0.0001, 0.268)]);
    lathe(&l, 40)
}
/// How the shade narrows: its radius and height at the bottom and the top.
pub const SHADE: [(f32, f32); 2] = [(0.158, 0.212), (0.096, 0.418)];
pub fn shade() -> Shape {
    let [(r0, y0), (r1, y1)] = SHADE;
    // (a hair's bow inward, as cloth hangs between two rings)
    let l: Vec<(f32, f32)> = (0..=10).map(|k| { let t = k as f32 / 10.; (r0 + (r1 - r0) * t - 0.006 * (t * PI).sin(), y0 + (y1 - y0) * t) }).collect();
    lathe(&l, 96)
}
pub fn pot() -> Shape {
    lathe(&[(0.0001, 0.), (0.044, 0.), (0.046, 0.003), (0.058, 0.078), (0.058, 0.080), (0.066, 0.080), (0.068, 0.083), (0.0695, 0.101), (0.067, 0.104), (0.062, 0.104), (0.060, 0.101), (0.059, 0.092), (0.0001, 0.094)], 40)
}
/// One leaf, a metre long, from its stalk along +Y: a heart with a fold down the middle, its tip hanging.
pub fn leaf() -> Shape {
    let (mut v, mut idx) = (vec![], vec![]);
    const N: usize = 9;
    for k in 0..=N {
        let t = k as f32 / N as f32;
        let wide = 0.46 * (PI * t.powf(0.58)).sin().max(0.).powf(0.72) * (1. - 0.18 * t);
        let y = t - 0.10 * (1. - t) * (wide / 0.46);
        let hang = -0.30 * t * t;
        for s in -2i32..=2 {
            let x = s as f32 / 2.;
            let n = Vec3::new(-0.42 * x.signum() * x.abs().min(1.), 0.55 * t, 1.).normalize();
            v.push(Vertex { pos: [x * wide, y - 0.13 * x.abs() * (1. - t).powi(3), hang + 0.16 * x.abs() * wide], nrm: n.into(), uv: [x * 0.5 + 0.5, t], face: 6. });
        }
    }
    for k in 0..N as u32 {
        for s in 0..4 {
            let i = k * 5 + s;
            idx.extend_from_slice(&[i, i + 1, i + 6, i, i + 6, i + 5]);
        }
    }
    (v, idx)
}

/// Where the plant's leaves are, how big and how green, and the stalks between them: two ends each.
pub struct Plant {
    pub leaves: Vec<(Mat4, f32, f32)>,
    pub stalks: Vec<(Vec3, Vec3)>,
}
pub fn plant() -> Plant {
    let (mut leaves, mut stalks) = (vec![], vec![]);
    let h = |i: usize| hash(i + 900);
    let mut put = |at: Vec3, along: Vec3, face: Vec3, size: f32, tone: f32| {
        let y = along.normalize();
        let x = y.cross(face).normalize();
        let z = x.cross(y);
        leaves.push((Mat4::from_cols(x.extend(0.), y.extend(0.), z.extend(0.), at.extend(1.)), size, tone));
    };
    // the crown
    let soil = PLANT + Vec3::Y * 0.094;
    for k in 0..17 {
        let a = k as f32 * 2.39996 + h(k) * 0.5;
        let out = 0.25 + 0.75 * (k as f32 / 16.);
        let rise = 0.105 - 0.055 * out + 0.03 * h(k + 50);
        let tip = soil + Vec3::new(a.cos() * 0.075 * out, rise, (a.sin() * 0.062 * out).max(-0.045));
        stalks.push((soil + Vec3::new(a.cos() * 0.018, 0., a.sin() * 0.018), tip));
        let along = Vec3::new(a.cos(), 0.35 - 0.75 * out, a.sin() * 0.8 + 0.25);
        put(tip, along, Vec3::new(a.cos() * 0.25, 0.9, 0.65), 0.056 + 0.022 * h(k + 20), h(k + 70));
    }
    // three that hang over the edge, each as long as it got
    for (n, (x, long)) in [(-0.046f32, 0.40f32), (0.018, 0.27), (0.060, 0.52)].into_iter().enumerate() {
        let edge = DEEP - PLANT.z + 0.012 + 0.010 * n as f32;
        let at = |t: f32| {
            // out of the pot, over the shelf's edge, then straight down with a sway
            let s = t * (long + 0.16);
            let over = (s / 0.16).min(1.);
            let down = (s - 0.11).max(0.);
            soil + Vec3::new(x * (0.35 + 0.65 * over) + 0.016 * (down * 16. + n as f32 * 2.).sin(), 0.035 * (over * PI).sin() - down * (1. - 0.35 * (1. - over)), edge * (over * PI / 2.).sin() + 0.006 * (down * 21. + n as f32).cos())
        };
        let steps = (long / 0.030) as usize + 4;
        for k in 0..steps {
            let (a, b) = (at(k as f32 / steps as f32), at((k + 1) as f32 / steps as f32));
            stalks.push((a, b));
            if k > 1 {
                let i = n * 40 + k + 200;
                let side = if k % 2 == 0 { 1. } else { -1. };
                // the young ones at the end are small and light
                let young = k as f32 / steps as f32;
                put(b, Vec3::new(side * (0.9 + 0.3 * h(i)), -0.55 - 0.5 * h(i + 9), 0.35), Vec3::new(side * 0.22, 0.30, 1.), (0.062 - 0.026 * young) * (0.85 + 0.3 * h(i + 5)), (0.35 + 0.65 * young) * (0.7 + 0.3 * h(i + 3)));
            }
        }
    }
    Plant { leaves, stalks }
}
/// A stick from `a` to `b`, for the disc mesh.
pub fn stick(a: Vec3, b: Vec3) -> (Mat4, f32) {
    let d = b - a;
    (Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)), (a + b) / 2.), d.length() / 2.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nothing_is_broken() {
        for (v, i) in [foot(), shade(), pot(), leaf()] {
            assert!(i.iter().all(|i| (*i as usize) < v.len()));
            assert!(v.iter().all(|v| v.pos.iter().chain(&v.nrm).all(|x| x.is_finite()) && Vec3::from(v.nrm).length() > 0.9));
        }
        let p = plant();
        assert!(p.leaves.len() + p.stalks.len() < 190, "{}", p.leaves.len() + p.stalks.len());
        // none of it is in the wall
        assert!(p.leaves.iter().all(|l| l.0.w_axis.z > 0.01 && l.0.is_finite()));
    }
}
