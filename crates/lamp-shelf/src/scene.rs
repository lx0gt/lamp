//! The record store: two tiers of long wooden bins with sleeves facing you, a wall of picks behind them, and where every
//! record is as you flip, walk and pick up. Units are metres; X along the aisle, Y up, Z toward you.

use glam::{Mat4, Quat, Vec3};

pub const SLEEVE: f32 = 0.315;
pub const SLEEVE_T: f32 = 0.0060;
pub const DISC_R: f32 = 0.150;
/// One stack of records, wall to wall, and the board between two of them.
pub const STACK_W: f32 = 0.336;
pub const COL: f32 = 0.360;
/// How far apart sleeves stand in a stack: far enough to see a strip of each.
pub const PITCH: f32 = 0.0245;
pub const PER_STACK: usize = 12;
/// Front to back inside a bin.
pub const BIN_D: f32 = 0.60;
pub const TIERS: usize = 2;
/// How deep a sleeve sits below the rim.
pub const RIM: f32 = 0.150;
pub const WALL_Z: f32 = -1.52;
/// The wall is a grid, two covers high and as long as the aisle, and starts over every `WALL_N` columns.
pub const ROW_Y: [f32; 2] = [1.462, 1.840];
pub const PICK_STEP: f32 = 0.430;
pub const WALL_N: i32 = 12;
/// What hangs there instead of covers: the neon lamp and midnite's marble (two columns, both rows), posters (one, both).
pub const NEON_COL: i32 = 1;
pub const MARBLE_COL: i32 = 5;
pub const POSTER_COLS: [i32; 2] = [9, -1];
/// Middle of a two-column piece, from its left column.
pub fn pair_x(c: i32) -> f32 {
    wall_x(c) + PICK_STEP / 2.
}
pub fn wall_x(c: i32) -> f32 {
    c as f32 * PICK_STEP
}
/// Does a cover hang in this column?
fn covers_at(c: i32) -> bool {
    let k = c.rem_euclid(WALL_N);
    ![NEON_COL, NEON_COL + 1, MARBLE_COL, MARBLE_COL + 1].contains(&k) && !POSTER_COLS.iter().any(|p| p.rem_euclid(WALL_N) == k)
}
pub const EGG: [f32; 3] = [1.079, ROW_Y[0] - SLEEVE / 2., WALL_Z + 0.055];

/// Bottom of the records, and the inside of the bin's front board, for each tier (0 = back and higher).
pub fn tier(t: usize) -> (f32, f32) {
    if t == 0 { (0.965, -0.670) } else { (0.655, 0.0) }
}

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
    pub stack: usize,
    pub slot: usize,
    pub pull: Spring, // 0 = in the bin, 1 = lifted by the mouse
    pub open: Spring, // 0 = in the bin, 1 = held up in front of you
    pub disc_out: Spring,
    pub spin: f32, // disc angle
    pub jitter: f32,
}

/// One stack: which records, and how far you've flipped into it.
#[derive(Clone, Debug, Default)]
pub struct Stack {
    pub first: usize,
    pub n: usize,
    pub front: Spring,
    pub want: f32,
}
impl Stack {
    pub fn target(&self) -> f32 {
        self.want.round().clamp(0., self.n.saturating_sub(1) as f32)
    }
}

pub struct Scene {
    pub records: Vec<Record>,
    pub stacks: Vec<Stack>,
    pub hovered: Option<usize>,
    pub opened: Option<usize>,
    pub playing: bool,
    /// The record that's playing: it stands a little proud of the others.
    pub on_deck: Option<usize>,
    /// Records hung on the wall, and where: column and row.
    pub picks: Vec<usize>,
    pub hooks: Vec<(i32, usize)>,
    pub cam_x: Spring,
    pub cam_target_x: f32,
    pub parallax: (Spring, Spring),
    pub time: f32,
}

pub fn hash(i: usize) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    (x & 0xFFFF) as f32 / 65535.0
}

impl Scene {
    /// `sections`: how many records each section has, in order. Every section starts a new stack.
    pub fn new(sections: &[usize]) -> Self {
        let count: usize = sections.iter().sum();
        // a small library is spread out over the whole front row instead of filling one corner
        let per = PER_STACK.min((count / 8).max(1));
        let mut stacks = Vec::new();
        let mut first = 0;
        for &n in sections.iter().filter(|n| **n > 0) {
            let k = n.div_ceil(per);
            for s in 0..k {
                let (a, b) = (s * n / k, (s + 1) * n / k);
                stacks.push(Stack { first: first + a, n: b - a, ..Default::default() });
            }
            first += n;
        }
        let mut records = Vec::with_capacity(count);
        for (s, st) in stacks.iter().enumerate() {
            for slot in 0..st.n {
                let i = records.len();
                records.push(Record { stack: s, slot, pull: Spring::default(), open: Spring::default(), disc_out: Spring::default(), spin: hash(i + 11) * 6.28, jitter: hash(i + 5) });
            }
        }
        let mut me = Self {
            records,
            stacks,
            hovered: None,
            opened: None,
            playing: false,
            on_deck: None,
            picks: vec![],
            hooks: vec![],
            cam_x: Spring::default(),
            cam_target_x: 0.,
            parallax: (Spring::default(), Spring::default()),
            time: 0.,
        };
        me.cam_target_x = me.walk_range(1.7).0;
        me.cam_x.x = me.cam_target_x;
        // the places for covers, the ones you see first at the front
        let (from, to) = (-3, (me.cols() as f32 * COL / PICK_STEP).ceil() as i32 + 3);
        me.hooks = (from..=to).filter(|c| covers_at(*c)).flat_map(|c| [(c, 0), (c, 1)]).collect();
        let x = me.cam_x.x;
        me.hooks.sort_by(|a, b| {
            let far = |h: &(i32, usize)| (wall_x(h.0) - x).abs() + h.1 as f32 * 0.02;
            far(a).total_cmp(&far(b))
        });
        me
    }

    pub fn cols(&self) -> usize {
        self.stacks.len().div_ceil(TIERS).max(5)
    }
    /// Column and tier of a stack: down the first column, then the next one along.
    pub fn place(s: usize) -> (usize, usize) {
        (s / TIERS, s % TIERS)
    }
    /// How far the camera may walk, so the ends of the aisle stay near the edge of the picture.
    fn walk_range(&self, aspect: f32) -> (f32, f32) {
        let last = (self.cols() - 1) as f32 * COL;
        let half = (aspect * 0.62).min(last / 2.);
        (half, last - half)
    }

    pub fn step(&mut self, dt: f32, aspect: f32) {
        let dt = dt.min(1. / 20.);
        self.time += dt;
        let (a, b) = self.walk_range(aspect);
        self.cam_target_x = self.cam_target_x.clamp(a, b.max(a));
        self.cam_x.step(self.cam_target_x, 7.0, dt);
        for s in &mut self.stacks {
            let t = s.target();
            s.front.step(t, 11., dt);
        }
        for (i, r) in self.records.iter_mut().enumerate() {
            let hovered = self.hovered == Some(i) && self.opened.is_none();
            let open = self.opened == Some(i);
            let rest = if self.on_deck == Some(i) { 0.45 } else { 0. };
            r.pull.step(if hovered || open { 1. } else { rest }, if hovered { 16. } else { 12. }, dt);
            r.open.step(if open { 1. } else { 0. }, if open { 7.5 } else { 9. }, dt);
            r.disc_out.step(if open && r.open.x > 0.75 { 1. } else { 0. }, 6.5, dt);
            if open && self.playing {
                r.spin += dt * 3.4907; // 33⅓ rpm
            }
        }
    }

    pub fn camera(&self, aspect: f32) -> Camera {
        let x = self.cam_x.x;
        let (px, py) = (self.parallax.0.x, self.parallax.1.x);
        let fov = 42.5f32.to_radians();
        // held in a hand that isn't perfectly still
        let (sx, sy) = ((self.time * 0.37).sin() * 0.005 + (self.time * 0.83).sin() * 0.002, (self.time * 0.29).sin() * 0.004);
        // a narrow window steps back, so a few stacks always fit
        let back = 1.66 + (1.45 - aspect).max(0.) * 0.8;
        let eye = Vec3::new(x + px * 0.09 + sx, 1.99 + py * 0.05 + sy, back);
        let target = Vec3::new(x + px * 0.03, 1.235, -0.52);
        let view = Mat4::look_at_rh(eye, target, Vec3::Y);
        let proj = Mat4::perspective_rh(fov, aspect, 0.05, 30.);
        Camera { eye, target, view, proj }
    }

    /// How far record `i` is behind the one you're looking at; negative once it's flipped toward you.
    pub fn depth(&self, i: usize) -> f32 {
        let r = &self.records[i];
        r.slot as f32 - self.stacks[r.stack].front.x
    }

    /// In the bin: position and turn of the sleeve, cover toward you (+Z) before the turn.
    fn rest(&self, i: usize) -> (Vec3, Quat) {
        let r = &self.records[i];
        let st = &self.stacks[r.stack];
        let (col, t) = Self::place(r.stack);
        let (y0, z0) = tier(t);
        let d = self.depth(i);
        // the stack slides back to make room for what's flipped forward
        let room = 0.300 * ease(st.front.x.min(1.));
        let z = z0 - 0.045 - room;
        let back = -0.27 + (r.jitter - 0.5) * 0.03;
        let fall = ease((-d).clamp(0., 1.));
        let angle = back + (1.17 - back) * fall;
        // what's flipped lies in a pile on the front board, the newest on top
        let pile = (-d - 1.).max(0.);
        let foot = Vec3::new(
            col as f32 * COL + (r.jitter - 0.5) * 0.010,
            y0 + 0.004 * (1. - fall) - 0.0070 * pile * fall,
            z - PITCH * d.max(0.) + (0.022 - 0.0025 * pile) * fall,
        );
        // turn around the bottom edge
        let q = Quat::from_rotation_x(angle);
        let up = q * Vec3::Y;
        (foot + up * (SLEEVE / 2. + 0.085 * r.pull.x * (1. - fall)) + q * Vec3::Z * 0.012 * r.pull.x, q)
    }

    /// Is this record worth drawing? Far down the flipped pile nobody sees it.
    pub fn seen(&self, i: usize) -> bool {
        self.depth(i) > -5.5 || self.records[i].open.x > 0.001
    }

    /// Model matrix of a record's sleeve, and of its disc.
    pub fn record_mats(&self, i: usize, cam: &Camera) -> (Mat4, Mat4) {
        let r = &self.records[i];
        let (pos0, rot0) = self.rest(i);
        // the sleeve's cover looks along its own +X
        let shelf_rot = rot0 * Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
        let fwd = (cam.target - cam.eye).normalize();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        let held_pos = cam.eye + fwd * 0.80 - right * 0.205 + up * 0.012;
        let face = Quat::from_mat4(&Mat4::look_at_rh(Vec3::ZERO, -fwd, up).inverse());
        let held_rot = face * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_z(0.015 * (self.time * 0.9).sin());
        let t = ease(r.open.x);
        // out of the bin along its own slope first, then over to you
        let out = smoothstep(0., 0.35, r.open.x);
        let lift = rot0 * Vec3::Y * 0.26 * out;
        let pos = pos0.lerp(held_pos, smoothstep(0.12, 1.0, r.open.x)) + lift * (1. - t);
        let rot = shelf_rot.slerp(held_rot, smoothstep(0.2, 0.95, r.open.x));
        let sleeve = Mat4::from_rotation_translation(rot, pos);
        // the disc slides out of the open edge, then spins
        let out_d = ease(r.disc_out.x) * DISC_R * 0.95;
        let disc = sleeve * Mat4::from_translation(Vec3::new(0.0, 0.0, -out_d)) * Mat4::from_rotation_x(r.spin) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
        (sleeve, disc)
    }

    /// Where pick `k` stands on its ledge, leaning back on the wall.
    pub fn pick_mat(&self, k: usize) -> Mat4 {
        let (c, row) = self.hooks[k];
        Mat4::from_translation(Vec3::new(wall_x(c), ROW_Y[row], WALL_Z + 0.040)) * Mat4::from_rotation_x(-0.10) * Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2)
    }

    fn ray(&self, ndc: (f32, f32), aspect: f32) -> (Vec3, Vec3) {
        let cam = self.camera(aspect);
        let inv = (cam.proj * cam.view).inverse();
        let near = inv.project_point3(Vec3::new(ndc.0, ndc.1, 0.0));
        let far = inv.project_point3(Vec3::new(ndc.0, ndc.1, 1.0));
        (near, (far - near).normalize())
    }

    /// Which record is under the mouse (ndc -1..1, y up).
    pub fn pick(&self, ndc: (f32, f32), aspect: f32) -> Option<usize> {
        let cam = self.camera(aspect);
        let (near, dir) = self.ray(ndc, aspect);
        let half = Vec3::new(SLEEVE_T / 2. + 0.0015, SLEEVE / 2., SLEEVE / 2.);
        let mut best: Option<(f32, usize)> = None;
        let mut hit = |m: Mat4, i: usize| {
            let inv = m.inverse();
            if let Some(t) = ray_box(inv.transform_point3(near), inv.transform_vector3(dir), half) {
                if best.is_none_or(|(bt, _)| t < bt) {
                    best = Some((t, i));
                }
            }
        };
        for i in 0..self.records.len() {
            if self.seen(i) && (Scene::place(self.records[i].stack).0 as f32 * COL - self.cam_x.x).abs() < 2.6 {
                hit(self.record_mats(i, &cam).0, i);
            }
        }
        for (k, &i) in self.picks.iter().enumerate() {
            hit(self.pick_mat(k), i);
        }
        best.map(|(_, i)| i)
    }

    /// Which stack the mouse is over, anywhere in its part of the bin.
    pub fn stack_at(&self, ndc: (f32, f32), aspect: f32) -> Option<usize> {
        let (near, dir) = self.ray(ndc, aspect);
        let mut best: Option<(f32, usize)> = None;
        for s in 0..self.stacks.len() {
            let (c, t) = Self::place(s);
            let (y, z) = tier(t);
            let o = near - Vec3::new(c as f32 * COL, y + 0.17, z - BIN_D / 2.);
            if let Some(t) = ray_box(o, dir, Vec3::new(COL / 2., 0.17, BIN_D / 2.)) {
                if best.is_none_or(|(b, _)| t < b) {
                    best = Some((t, s));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Walk to a record and flip to it.
    pub fn show(&mut self, i: usize) {
        let Some(r) = self.records.get(i) else { return };
        self.cam_target_x = Self::place(r.stack).0 as f32 * COL;
        self.stacks[r.stack].want = r.slot as f32;
    }

    /// Is the mouse on the egg?
    pub fn on_egg(&self, ndc: (f32, f32), aspect: f32) -> bool {
        let cam = self.camera(aspect);
        let c = Vec3::from(EGG) + Vec3::new(0., 0.05, 0.);
        let vp = cam.proj * cam.view;
        let (a, b) = (vp.project_point3(c), vp.project_point3(c + Vec3::new(0., 0.045, 0.)));
        ((ndc.0 - a.x) * aspect).hypot(ndc.1 - a.y) < (b.y - a.y).abs()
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

pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    pub view: Mat4,
    pub proj: Mat4,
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
    fn stacks_hold_everyone_once() {
        for sections in [&[240usize][..], &[3], &[100, 0, 41], &[1, 1, 1]] {
            let s = Scene::new(sections);
            let n: usize = sections.iter().sum();
            assert_eq!(s.records.len(), n);
            assert_eq!(s.stacks.iter().map(|s| s.n).sum::<usize>(), n);
            assert!(s.stacks.iter().all(|s| s.n >= 1 && s.n <= PER_STACK));
        }
    }
    #[test]
    fn flip_and_pick() {
        let mut s = Scene::new(&[120]);
        let a = 16. / 9.;
        s.stacks[1].want = 4.;
        for _ in 0..200 {
            s.step(1. / 60., a);
        }
        let i = s.stacks[1].first + 4;
        assert!(s.depth(i).abs() < 1e-3);
        // the middle of the cover you flipped to is what's under the mouse there: nothing stands in its way
        let cam = s.camera(a);
        let (m, _) = s.record_mats(i, &cam);
        let c = (cam.proj * cam.view).project_point3(m.transform_point3(Vec3::new(SLEEVE_T / 2., 0., 0.)));
        assert_eq!(s.pick((c.x, c.y), a), Some(i));
        assert_eq!(s.stack_at((c.x, c.y), a), Some(1));
        s.show(119);
        for _ in 0..200 {
            s.step(1. / 60., a);
        }
        assert!(s.depth(119).abs() < 1e-3);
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
