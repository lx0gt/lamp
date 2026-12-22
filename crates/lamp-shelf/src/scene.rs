//! The room: a Kallax-style cube shelf full of records, where each record is, how it moves, and what the
//! mouse is pointing at. Units are metres; X right, Y up, Z toward the viewer.

use glam::{Mat4, Quat, Vec3};

// Real sizes, lightly exaggerated where it helps (sleeves are a touch thicker so each one is easy to point at).
pub const SLEEVE: f32 = 0.315;
pub const SLEEVE_T: f32 = 0.0136;
pub const PITCH: f32 = 0.0174; // record-to-record, including a little air
pub const CUBE: f32 = 0.335; // inner opening of one cube
pub const BOARD: f32 = 0.038; // outer frame board
pub const SHELF_IN: f32 = 0.016; // inner dividers are thinner
pub const DEPTH: f32 = 0.39;
pub const COLS: usize = 5;
pub const ROWS: usize = 2;
pub const PER_CUBE: usize = 19;
pub const DISC_R: f32 = 0.150;
/// Cubes with one record turned to show its cover.
pub const SHOWN: [usize; 2] = [3, 6];
// things on top, left to right (metres from the middle of the first unit; the lamp from its left end)
pub const LAMP_X: f32 = 0.150;
pub const SPEAKER_L: f32 = -0.480;
pub const DECK_X: f32 = -0.130;
pub const STAND_X: f32 = 0.275;
pub const SPEAKER_R: f32 = 0.565;
pub const EGG: [f32; 3] = [0.722, 0.0, -0.115];
/// The neon sign on the wall.
pub const SIGN_X: f32 = -0.13;
pub const SIGN_Y: f32 = 0.375;
pub const SIGN_SIZE: f32 = 0.52;

pub fn unit_width() -> f32 {
    BOARD * 2. + CUBE * COLS as f32 + SHELF_IN * (COLS as f32 - 1.)
}
pub fn unit_height() -> f32 {
    BOARD * 2. + CUBE * ROWS as f32 + SHELF_IN * (ROWS as f32 - 1.)
}
/// Gap between two shelf units standing side by side.
pub const UNIT_GAP: f32 = 0.06;
/// The shelf stands on short legs.
pub const PLINTH: f32 = 0.0;

/// A critically damped spring: smooth, no overshoot unless asked (satisfying, never wobbly).
#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
}
impl Spring {
    pub fn step(&mut self, target: f32, omega: f32, dt: f32) {
        // exact integration of a critically damped oscillator
        let x = self.x - target;
        let e = (-omega * dt).exp();
        let nx = (x + (self.v + omega * x) * dt) * e;
        let nv = (self.v - omega * (self.v + omega * x) * dt) * e;
        self.x = nx + target;
        self.v = nv;
    }
}

#[derive(Clone, Debug)]
pub struct Record {
    /// Where it rests on the shelf (centre of the sleeve).
    pub home: Vec3,
    /// Small resting lean around Z (records in a half-full cube lean on each other).
    pub lean: f32,
    pub pull: Spring, // 0 = home, 1 = hover pull
    pub open: Spring, // 0 = on the shelf, 1 = held up in front of you
    pub disc_out: Spring,
    pub spin: f32, // disc angle
    pub jitter: f32,
    /// turned to show its cover
    pub shown: bool,
}

pub struct Scene {
    pub records: Vec<Record>,
    pub units: usize,
    pub hovered: Option<usize>,
    pub opened: Option<usize>,
    pub playing: bool,
    /// The record on the turntable.
    pub on_deck: Option<usize>,
    pub deck_spin: f32,
    pub deck_speed: Spring,
    pub cam_x: Spring,
    pub cam_target_x: f32,
    pub parallax: (Spring, Spring),
    pub time: f32,
}

fn hash(i: usize) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    (x & 0xFFFF) as f32 / 65535.0
}

impl Scene {
    pub fn new(count: usize) -> Self {
        let cubes = COLS * ROWS;
        let per_unit = (cubes - SHOWN.len()) * PER_CUBE + SHOWN.len();
        let units = count.div_ceil(per_unit).max(1);
        // spread them over every cube, so a small library fills the shelf loosely instead of one corner of it
        let mut fill = vec![0usize; units * cubes];
        let mut left = count;
        let mut round = 0;
        while left > 0 {
            for (c, n) in fill.iter_mut().enumerate() {
                let cap = if SHOWN.contains(&(c % cubes)) { 1 } else { PER_CUBE };
                // a few cubes get a head start, so they don't all hold the same number
                let want = if cap == 1 { 1 } else { round + 1 + (hash(c * 31 + count) * 3.) as usize };
                while left > 0 && *n < want.min(cap) {
                    *n += 1;
                    left -= 1;
                }
            }
            round += 1;
        }
        let mut records = Vec::with_capacity(count);
        for (c, &n) in fill.iter().enumerate() {
            let (unit, cube) = (c / cubes, c % cubes);
            let (col, row) = (cube % COLS, ROWS - 1 - cube / COLS);
            let (cx, cy) = cube_origin(unit, col, row);
            let shown = SHOWN.contains(&cube);
            for slot in 0..n {
                let i = records.len();
                // records gather against one wall of the cube; the last few of a part-full cube lean on the rest
                let leaning = n < PER_CUBE - 1 && slot + 3 >= n && n > 1;
                let k = if leaning { (slot + 4 - n.max(3)) as f32 / 3. } else { 0. };
                let lean = if leaning { 0.055 * k + 0.02 } else { (hash(i + 7) - 0.5) * 0.010 };
                let x = cx + SLEEVE_T / 2. + 0.002 + slot as f32 * PITCH + (hash(i) - 0.5) * 0.0016 + if leaning { SLEEVE / 2. * lean.sin() + 0.006 * k } else { 0. };
                let z = DEPTH / 2. - SLEEVE / 2. - 0.012 + (hash(i + 3) - 0.5) * 0.006;
                let home = if shown {
                    Vec3::new(cx + CUBE / 2., cy + SLEEVE / 2. + 0.002, -DEPTH * 0.62)
                } else {
                    Vec3::new(x, cy + SLEEVE / 2. + 0.001, z - DEPTH / 2.)
                };
                records.push(Record {
                    home,
                    lean: if shown { 0. } else { lean },
                    pull: Spring::default(),
                    open: Spring::default(),
                    disc_out: Spring::default(),
                    spin: hash(i + 11) * 6.28,
                    jitter: hash(i + 5),
                    shown,
                });
            }
        }
        Self {
            records,
            units,
            hovered: None,
            opened: None,
            playing: false,
            on_deck: None,
            deck_spin: 0.,
            deck_speed: Spring::default(),
            cam_x: Spring { x: 0., v: 0. },
            cam_target_x: 0.,
            parallax: (Spring::default(), Spring::default()),
            time: 0.,
        }
    }

    pub fn total_width(&self) -> f32 {
        self.units as f32 * unit_width() + (self.units as f32 - 1.) * UNIT_GAP
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.min(1. / 20.);
        self.time += dt;
        let max_x = (self.total_width() - unit_width()).max(0.);
        self.cam_target_x = self.cam_target_x.clamp(0., max_x);
        self.cam_x.step(self.cam_target_x, 7.0, dt);
        // a real platter takes a moment to come up to speed, and coasts down
        self.deck_speed.step(if self.playing { 1. } else { 0. }, 2.6, dt);
        self.deck_spin += dt * 3.4907 * self.deck_speed.x;
        for (i, r) in self.records.iter_mut().enumerate() {
            let hovered = self.hovered == Some(i) && self.opened.is_none();
            let open = self.opened == Some(i);
            r.pull.step(if hovered || open { 1. } else { 0. }, if hovered { 16. } else { 12. }, dt);
            r.open.step(if open { 1. } else { 0. }, if open { 7.5 } else { 9. }, dt);
            r.disc_out.step(if open && r.open.x > 0.75 { 1. } else { 0. }, 6.5, dt);
            if open && self.playing {
                r.spin += dt * 3.4907; // 33⅓ rpm
            }
        }
    }

    pub fn camera(&self, aspect: f32) -> Camera {
        let base_x = -unit_width() / 2. + unit_width() / 2.; // unit 0 centred at x = 0
        let x = base_x + self.cam_x.x;
        let (px, py) = (self.parallax.0.x, self.parallax.1.x);
        let fov = 38f32.to_radians();
        // far enough back to see the whole shelf, however wide the window is
        let back = (unit_width() * 0.60 / ((fov / 2.).tan() * aspect)).max(1.84);
        // held in a hand that isn't perfectly still
        let (sx, sy) = ((self.time * 0.37).sin() * 0.006 + (self.time * 0.83).sin() * 0.0025, (self.time * 0.29).sin() * 0.004);
        let eye = Vec3::new(x + 0.06 + px * 0.07 + sx, unit_height() + 0.17 + py * 0.04 + sy, back);
        let target = Vec3::new(x + px * 0.02, unit_height() * 0.80, -0.10);
        let view = Mat4::look_at_rh(eye, target, Vec3::Y);
        let proj = Mat4::perspective_rh(fov, aspect, 0.05, 30.);
        Camera { eye, target, view, proj, fov }
    }

    /// Model matrix of a record's sleeve, and of its disc.
    pub fn record_mats(&self, i: usize, cam: &Camera) -> (Mat4, Mat4) {
        let r = &self.records[i];
        let pull = r.pull.x;
        // on the shelf: pull it toward you, tipping it back a little as it comes
        let (shelf_pos, shelf_rot) = if r.shown {
            (
                r.home + Vec3::new(0., 0.006 * pull, 0.13 * pull),
                Quat::from_rotation_x(-0.15 * (1. - pull) - 0.03) * Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
            )
        } else {
            (r.home + Vec3::new(0., 0.004 * pull, 0.085 * pull), Quat::from_rotation_z(r.lean * (1. - pull)) * Quat::from_rotation_x(-0.05 * pull))
        };
        // held up: in front of the camera, cover toward you
        let fwd = (cam.target - cam.eye).normalize();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        let held_pos = cam.eye + fwd * 0.80 - right * 0.205 + up * 0.012;
        let face = Quat::from_mat4(&Mat4::look_at_rh(Vec3::ZERO, -fwd, up).inverse());
        let held_rot = face * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_z(0.015 * (self.time * 0.9).sin());
        let t = ease(r.open.x);
        // leave the shelf along a gentle arc: out first, then up and over to you
        let out = smoothstep(0., 0.35, r.open.x);
        let lift = Vec3::new(0., 0.06 * (std::f32::consts::PI * t).sin(), 0.18 * out);
        let pos = shelf_pos.lerp(held_pos, t) + lift * (1. - t);
        let rot = shelf_rot.slerp(held_rot, smoothstep(0.15, 0.9, r.open.x));
        let sleeve = Mat4::from_rotation_translation(rot, pos);
        // the disc slides out of the open edge (the edge away from the spine), then spins
        let out_d = ease(r.disc_out.x) * DISC_R * 0.95;
        let disc_local = Mat4::from_translation(Vec3::new(0.0, 0.0, -out_d))
            * Mat4::from_rotation_x(r.spin)
            * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let disc = sleeve * disc_local;
        (sleeve, disc)
    }

    /// Which record is under the mouse (ndc -1..1, y up).
    pub fn pick(&self, ndc: (f32, f32), aspect: f32) -> Option<usize> {
        let cam = self.camera(aspect);
        let inv = (cam.proj * cam.view).inverse();
        let near = inv.project_point3(Vec3::new(ndc.0, ndc.1, 0.0));
        let far = inv.project_point3(Vec3::new(ndc.0, ndc.1, 1.0));
        let dir = (far - near).normalize();
        let mut best: Option<(f32, usize)> = None;
        for i in 0..self.records.len() {
            let (m, _) = self.record_mats(i, &cam);
            let inv_m = m.inverse();
            let o = inv_m.transform_point3(near);
            let d = inv_m.transform_vector3(dir);
            let half = Vec3::new(SLEEVE_T / 2. + 0.0015, SLEEVE / 2., SLEEVE / 2.);
            if let Some(t) = ray_box(o, d, half) {
                if best.is_none_or(|(bt, _)| t < bt) {
                    best = Some((t, i));
                }
            }
        }
        best.map(|(_, i)| i)
    }

    /// Is the mouse on the egg?
    pub fn on_egg(&self, ndc: (f32, f32), aspect: f32) -> bool {
        let cam = self.camera(aspect);
        let c = Vec3::from(EGG) + Vec3::new(0., unit_height() + 0.05, 0.);
        let vp = cam.proj * cam.view;
        let (a, b) = (vp.project_point3(c), vp.project_point3(c + Vec3::new(0., 0.045, 0.)));
        let r = (b.y - a.y).abs();
        ((ndc.0 - a.x) * aspect).hypot(ndc.1 - a.y) < r
    }

    /// Where the held record's cover sits on screen (ndc rect), so the app can put its buttons beside it.
    pub fn held_rect(&self, aspect: f32) -> Option<[f32; 4]> {
        let i = self.opened?;
        let cam = self.camera(aspect);
        let (m, _) = self.record_mats(i, &cam);
        let vp = cam.proj * cam.view;
        let mut lo = (f32::MAX, f32::MAX);
        let mut hi = (f32::MIN, f32::MIN);
        for &(y, z) in &[(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)] {
            let p = vp.project_point3(m.transform_point3(Vec3::new(0., y * SLEEVE / 2., z * SLEEVE / 2.)));
            lo = (lo.0.min(p.x), lo.1.min(p.y));
            hi = (hi.0.max(p.x), hi.1.max(p.y));
        }
        Some([lo.0, lo.1, hi.0, hi.1])
    }
}

pub fn cube_origin(unit: usize, col: usize, row: usize) -> (f32, f32) {
    let ux = unit as f32 * (unit_width() + UNIT_GAP) - unit_width() / 2.;
    let x = ux + BOARD + col as f32 * (CUBE + SHELF_IN);
    let y = PLINTH + BOARD + row as f32 * (CUBE + SHELF_IN);
    (x, y)
}

pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    pub view: Mat4,
    pub proj: Mat4,
    #[allow(dead_code)]
    pub fov: f32,
}

pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    ease((x - a) / (b - a))
}

fn ray_box(o: Vec3, d: Vec3, half: Vec3) -> Option<f32> {
    let inv = Vec3::ONE / d;
    let t1 = (-half - o) * inv;
    let t2 = (half - o) * inv;
    let tmin = t1.min(t2).max_element();
    let tmax = t1.max(t2).min_element();
    (tmax >= tmin.max(0.)).then_some(tmin.max(0.))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_and_pick() {
        let s = Scene::new(40);
        assert_eq!(s.units, 1);
        // every record sits inside the shelf
        for r in &s.records {
            assert!(r.home.x > -unit_width() / 2. && r.home.x < unit_width() / 2.);
            assert!(r.home.y > 0. && r.home.y < unit_height());
        }
        // pointing at a record's spine picks it
        let cam = s.camera(16. / 9.);
        let (m, _) = s.record_mats(5, &cam);
        assert!(!s.records[5].shown);
        let spine = m.transform_point3(Vec3::new(0., 0., SLEEVE / 2.));
        let ndc = (cam.proj * cam.view).project_point3(spine);
        assert_eq!(s.pick((ndc.x, ndc.y), 16. / 9.), Some(5));
    }
    #[test]
    fn spring_settles() {
        let mut sp = Spring::default();
        for _ in 0..200 {
            sp.step(1., 12., 1. / 60.);
        }
        assert!((sp.x - 1.).abs() < 1e-3);
    }
}
