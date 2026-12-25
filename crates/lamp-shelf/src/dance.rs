//! The skeleton's moves. Where his hips, hands and feet go is written down per move, on the beat; his knees and
//! elbows work themselves out.

use crate::viz::Show;
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Left is index 0 (negative x), right is 1.
#[derive(Clone, Copy, Debug)]
struct Pose {
    hips: Vec3,
    /// turn, tip sideways, bow; the hips, the chest and the head
    tilt: [Vec3; 3],
    /// from the shoulder
    hand: [Vec3; 2],
    elbow: [Vec3; 2],
    /// the ankles, on the floor or off it
    foot: [Vec3; 2],
    knee: [Vec3; 2],
    turn: f32,
}
impl Pose {
    fn each(&mut self, o: &Pose, f: impl Fn(f32, f32) -> f32) {
        let g = |a: &mut Vec3, b: Vec3| *a = v(f(a.x, b.x), f(a.y, b.y), f(a.z, b.z));
        g(&mut self.hips, o.hips);
        for k in 0..3 {
            g(&mut self.tilt[k], o.tilt[k]);
        }
        for k in 0..2 {
            g(&mut self.hand[k], o.hand[k]);
            g(&mut self.elbow[k], o.elbow[k]);
            g(&mut self.foot[k], o.foot[k]);
            g(&mut self.knee[k], o.knee[k]);
        }
        self.turn = f(self.turn, o.turn);
    }
}

/// Goes -1, 1, -1, 1: there exactly on the beat, held a moment, then across.
fn alt(b: f32) -> f32 {
    let side = if b.floor() as i64 % 2 == 0 { 1. } else { -1. };
    side * (1. - 2. * ease(0.35, 1., b.fract()))
}
/// 1 on the beat, 0 between.
fn dip(b: f32) -> f32 {
    (0.5 + 0.5 * (b * TAU).cos()).powf(1.4)
}

fn pose(which: usize, b: f32, e: f32) -> Pose {
    let (a, d) = (alt(b), dip(b));
    let feet = [v(-0.15, 0.08, 0.), v(0.15, 0.08, 0.02)];
    let mut p = Pose {
        hips: v(0.05 * a, -0.035 - 0.045 * d, 0.),
        tilt: [v(0.10 * a, 0.10 * a, 0.02), v(-0.14 * a, -0.08 * a, 0.05 + 0.05 * d), v(0.10 * a, -0.05 * a, 0.02 + 0.22 * d)],
        hand: [v(-0.16, -0.42, 0.10), v(0.16, -0.42, 0.10)],
        elbow: [v(-0.7, -0.3, -0.7), v(0.7, -0.3, -0.7)],
        foot: feet,
        knee: [v(-0.35, 0., 1.), v(0.35, 0., 1.)],
        turn: 0.,
    };
    match which {
        // two-step, arms swinging
        1 => {
            p.hips = v(0.11 * a, -0.05 - 0.06 * d, 0.);
            p.tilt[0].y = 0.17 * a;
            p.tilt[1] = v(-0.30 * a, -0.13 * a, 0.06 + 0.06 * d);
            for (k, s) in [(0, -1f32), (1, 1.)] {
                p.hand[k] = v(s * 0.10, -0.24 + 0.07 * s * a, 0.24 + 0.14 * s * a);
                p.foot[k].y += 0.07 * (s * a).max(0.) * (1. - d);
                p.foot[k].x += 0.05 * a;
            }
        }
        // hands up, all of him swaying
        2 => {
            let w = (b * PI).sin();
            p.hips = v(-0.10 * a, -0.05 - 0.05 * d, 0.);
            p.tilt[0].y = -0.20 * a;
            p.tilt[1] = v(0.10 * a, 0.16 * a, -0.05);
            p.tilt[2] = v(0.2 * a, 0.12 * a, -0.10 + 0.20 * d);
            for (k, s) in [(0, -1f32), (1, 1.)] {
                p.hand[k] = v(s * 0.13 + 0.19 * a, 0.45 + 0.04 * w * s, 0.08);
                p.elbow[k] = v(s, 0.1, -0.1);
            }
        }
        // running on the spot, knees high
        3 => {
            p.hips = v(0., -0.02 - 0.07 * d, 0.);
            p.tilt[1] = v(-0.32 * a, 0., 0.16);
            p.tilt[2].z = 0.05 + 0.18 * d;
            for (k, s) in [(0, -1f32), (1, 1.)] {
                let up = (s * a).max(0.);
                p.foot[k] = v(s * 0.11, 0.08 + 0.36 * up, 0.16 * up - 0.10 * (1. - up));
                p.knee[k] = v(s * 0.15, 0.2, 1.);
                p.hand[k] = v(s * 0.05, -0.20 + 0.20 * (1. - up), 0.30);
            }
        }
        // knees in and out, hands crossing over them
        4 => {
            let open = a * 0.5 + 0.5;
            p.hips = v(0., -0.27 - 0.03 * d, -0.06);
            p.tilt[0] = Vec3::ZERO;
            p.tilt[1] = v(0., 0., 0.42);
            p.tilt[2] = v(0., 0.10 * a, -0.20 + 0.15 * d);
            for (k, s) in [(0, -1f32), (1, 1.)] {
                p.foot[k] = v(s * 0.21, 0.08, 0.02);
                p.knee[k] = v(s * (-0.42 + 1.55 * open), 0., 1.);
                p.hand[k] = v(s * (-0.36 + 0.40 * open), -0.40, 0.26 + 0.03 * s);
                p.elbow[k] = v(s, 0.1, -0.2);
            }
        }
        // both arms thrown to one side, then the other
        5 => {
            p.hips = v(-0.09 * a, -0.09 - 0.05 * d, 0.);
            p.tilt[0] = v(0.25 * a, -0.10 * a, 0.);
            p.tilt[1] = v(0.55 * a, 0.10 * a, 0.10);
            p.tilt[2] = v(0.50 * a, 0.14 * a, 0.05 + 0.1 * d);
            for (k, s) in [(0, -1f32), (1, 1.)] {
                let far = (s * a + 1.) * 0.5;
                p.hand[k] = v(a * (0.26 + 0.20 * far), 0.02 + 0.20 * far + 0.05 * d, 0.24);
                p.elbow[k] = v(s * 0.8, -0.8, -0.1);
                p.foot[k].x = s * 0.24;
            }
        }
        // head down, hard
        6 => {
            p.hips = v(0., -0.13 - 0.06 * d, -0.05);
            p.tilt[0] = Vec3::ZERO;
            p.tilt[1] = v(0.10 * a, 0., 0.12 + 0.36 * d);
            p.tilt[2] = v(0., 0.08 * a, -0.25 + 0.95 * d);
            for (k, s) in [(0, -1f32), (1, 1.)] {
                p.hand[k] = v(s * 0.14, 0.12 - 0.24 * d, 0.34);
                p.elbow[k] = v(s, -0.4, -0.2);
                p.foot[k] = v(s * 0.27, 0.08, 0.05 * s);
            }
        }
        // arms out like waves, one after the other
        7 => {
            let w = b * PI * 0.5;
            p.tilt[1].y = -0.12 * w.sin();
            for (k, s) in [(0, -1f32), (1, 1.)] {
                p.hand[k] = v(s * 0.50, 0.16 * (w - s * 0.9).sin(), 0.06);
                p.elbow[k] = v(0., (w + 0.4 - s * 0.9).cos(), -0.3);
            }
        }
        _ => {}
    }
    // how much he puts into it
    let k = 0.55 + 0.45 * e;
    p.hips *= v(k, 1., 1.);
    p
}

/// From low to high his hand goes round in front of him, not through his shoulder.
fn round_the_front(h: Vec3) -> Vec3 {
    let short = 0.09 - h.length_squared();
    if short > 0. { v(h.x, h.y, (h.z * h.z + short).sqrt()) } else { h }
}

fn bend(from: Vec3, to: Vec3, a: f32, b: f32, pole: Vec3) -> (Vec3, Vec3) {
    let d = to - from;
    let l = d.length().clamp(0.05, (a + b) * 0.995);
    let n = d.normalize_or(Vec3::NEG_Y);
    let along = (a * a - b * b + l * l) / (2. * l);
    let out = (a * a - along * along).max(0.).sqrt();
    let side = (pole - n * pole.dot(n)).normalize_or(Vec3::Z);
    (from + n * along + side * out, from + n * l)
}

#[derive(Clone, Debug)]
pub struct Dance {
    now: Option<Pose>,
    /// beats danced
    clock: f32,
    half: bool,
    mv: usize,
    since: f32,
    spin: f32,
    /// how much he means it, 0 standing about
    into: f32,
    energy: f32,
    was: f32,
    /// seconds into this move: he eases out of the last one
    new: f32,
    /// which way his elbows point, turning there instead of flipping over
    side: [Vec3; 2],
}
impl Default for Dance {
    fn default() -> Self {
        Self { now: None, clock: 0., half: false, mv: 1, since: 0., spin: 0., into: 0., energy: 0., was: 0., new: 9., side: [v(-0.7, -0.3, -0.7), v(0.7, -0.3, -0.7)] }
    }
}
impl Dance {
    pub fn step(&mut self, dt: f32, sho: &Show, on: f32) {
        let f = |k: f32| 1. - (-dt * k).exp();
        self.half = sho.double || sho.bpm > if self.half { 138. } else { 146. };
        let k = if self.half { 0.5 } else { 1. };
        let off = (sho.count + sho.phase) * k - self.clock;
        let off = off - off.round();
        self.was = self.clock;
        self.clock += dt * on * sho.bpm / 60. * k * (1. + (off * 1.8).clamp(-0.6, 0.7));
        // the bass is what makes him dance; without it he only sways, and in a break he stands and waits
        let e = sho.stomp.max(0.45 * sho.groove) * sho.knobs[crate::tune::WILD];
        self.energy = e;
        self.into += (on * (0.12 + 0.88 * ease(0.05, 0.40, e)) - self.into) * f(if e > self.into { 9. } else { 2.4 });
        if self.clock.floor() > self.was.floor() {
            self.since += 1.;
            let kind = if e < 0.30 { 0 } else if e < 0.72 { 1 } else { 2 };
            let sets: [&[usize]; 3] = [&[0, 7, 1], &[1, 2, 5, 4, 7], &[3, 6, 2, 5, 4]];
            // eight beats of each, or at once when the song changes how it feels
            if self.since >= 8. || (self.since >= 2. && !sets[kind].contains(&self.mv)) {
                let s = sets[kind];
                let at = s.iter().position(|m| *m == self.mv).map(|i| i + 1).unwrap_or(self.clock as usize);
                self.mv = s[at % s.len()];
                self.since = 0.;
                self.new = 0.;
            }
        }
        self.new += dt;
        let quick = 5. + 12. * ease(0., 0.4, self.new);
        // the drop: up in the air, round once, and straight into the biggest move there is
        if sho.since_drop < dt * 0.5 {
            (self.spin, self.mv, self.since, self.new) = (1., 3, 0., 0.);
            self.into = 1.;
        }
        self.spin = (self.spin - dt * sho.bpm / 60. * k * 0.5).max(0.);
        // his arms and legs arrive a moment after they're sent, so they're sent early
        let mut to = pose(self.mv, self.clock + 0.065 * sho.bpm / 60. * k, e);
        let still = pose(0, 0.5, 0.);
        let breath = (self.clock * 0.7).sin() * 0.01;
        let into = self.into;
        to.each(&still, |a, b| b + (a - b) * into);
        to.hips.y += breath * (1. - into);
        // while it builds he winds up: lower and lower, head down, fists in
        let b = sho.build * sho.build;
        to.hips.y -= 0.20 * b;
        to.tilt[1].z += 0.34 * b;
        to.tilt[2].z += 0.30 * b;
        for (k, s) in [(0, -1f32), (1, 1.)] {
            to.hand[k] += (v(s * 0.10, -0.16, 0.26) - to.hand[k]) * 0.85 * b;
        }
        // and lets go
        let up = 0.34 * (std::f32::consts::PI * (sho.since_drop / 0.46).clamp(0., 1.)).sin() * (0.5 + 0.5 * sho.power) * on;
        to.hips.y += up;
        to.foot[0].y += up;
        to.foot[1].y += up;
        to.turn = 0.32 * (self.clock * 0.13).sin();
        match &mut self.now {
            None => self.now = Some(to),
            Some(n) => n.each(&to, |a, b| a + (b - a) * f(quick)),
        }
        if let Some(p) = &self.now {
            for k in 0..2 {
                let n = round_the_front(p.hand[k]).normalize_or(Vec3::NEG_Y);
                let want = (p.elbow[k] - n * p.elbow[k].dot(n)).normalize_or(self.side[k]);
                self.side[k] = (self.side[k] + (want - self.side[k]) * f(12.)).normalize_or(want);
            }
        }
    }
    /// For the shader: see bones.wgsl for which is which.
    pub fn joints(&self) -> [[f32; 4]; 56] {
        let mut o = [[0f32; 4]; 56];
        let Some(p) = &self.now else { return o };
        let whirl = Quat::from_rotation_y(p.turn + TAU * ease(0., 1., 1. - self.spin) * (self.spin > 0.) as u8 as f32);
        let q = |t: Vec3| Quat::from_rotation_y(t.x) * Quat::from_rotation_z(-t.y) * Quat::from_rotation_x(t.z);
        let (qh, qc, qn) = (q(p.tilt[0]), q(p.tilt[1]), q(p.tilt[1] * 0.4 + p.tilt[2]));
        let hips = v(0., 0.95, 0.) + p.hips;
        // the back bends between the two
        let waist = hips + qh * v(0., 0.13, -0.015);
        let chest = waist + (qh.slerp(qc, 0.6)) * v(0., 0.20, -0.01);
        let neck = chest + qc * v(0., 0.20, -0.015);
        let head = neck + qn * v(0., 0.155, 0.02);
        let mut pts = [Vec3::ZERO; 30];
        (pts[0], pts[3], pts[6], pts[25], pts[26]) = (hips, chest, head, neck, waist);
        for (k, s) in [(0usize, -1f32), (1, 1.)] {
            let sh = chest + qc * v(s * 0.185, 0.145, -0.02);
            let (el, wr) = bend(sh, sh + round_the_front(p.hand[k]), 0.30, 0.255, self.side[k]);
            let point = (wr - el).normalize_or(Vec3::Y);
            let hip = hips + qh * v(s * 0.095, -0.05, 0.);
            let (kn, an) = bend(hip, p.foot[k], 0.43, 0.42, p.knee[k]);
            let lift = (p.foot[k].y - 0.08).max(0.);
            pts[9 + k] = sh;
            pts[11 + k] = el;
            pts[13 + k] = wr;
            pts[15 + k] = wr + point * 0.17;
            pts[17 + k] = hip;
            pts[19 + k] = kn;
            pts[21 + k] = an;
            pts[23 + k] = an + v(s * 0.05, -0.06 - lift * 0.35, 0.17).normalize() * 0.18;
        }
        for (k, x) in pts.iter().enumerate() {
            let w = whirl * *x;
            // nearer is bigger
            let n = 1. / (1. - w.z * 0.16);
            o[k] = [w.x * n, (w.y - 1.) * n + 1., w.z, n];
        }
        for (k, r) in [(1, qh), (4, qc), (7, qn)] {
            o[k] = (whirl * r * Vec3::X).extend(0.).into();
            o[k + 1] = (whirl * r * Vec3::Y).extend(0.).into();
        }
        o[30] = [self.clock.fract(), self.into, self.energy, self.spin];
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn he_keeps_his_bones_together() {
        let (mut s, mut d) = (Show::default(), Dance::default());
        let mut last: Option<[[f32; 4]; 56]> = None;
        for i in 0..60 * 60 {
            let e = 0.5 + 0.5 * (i as f32 / 600.).sin();
            s.energy = e;
            s.follow(lamp_core::tempo::Beat { bpm: 118., phase: (i as f32 / 60. * 118. / 60.).fract(), sure: 1., hits: 1. }, e);
            s.step(1. / 60., 1., 1., true);
            d.step(1. / 60., &s, 1.);
            let j = d.joints();
            assert!(j.iter().flatten().all(|x| x.is_finite()));
            let p = |k: usize| v(j[k][0] / j[k][3], (j[k][1] - 1.) / j[k][3], j[k][2]);
            for k in 0..2 {
                assert!((p(9 + k).distance(p(11 + k)) - 0.30).abs() < 0.01 && (p(17 + k).distance(p(19 + k)) - 0.43).abs() < 0.01);
            }
            if let Some(l) = last {
                let (k, most) = (0..27).filter(|k| ![1, 2, 4, 5, 7, 8].contains(k)).map(|k| (k, (l[k][0] - j[k][0]).hypot(l[k][1] - j[k][1]))).fold((0, 0f32), |a, b| if b.1 > a.1 { b } else { a });
                assert!(most < 0.13, "{k} moved {most} in one picture, move {} at {}, spin {}", d.mv, d.clock, d.spin);
            }
            last = Some(j);
        }
    }
}
