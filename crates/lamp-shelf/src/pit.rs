//! The pit at a rock show: an opening in the crowd with people running into each other in it. It opens when the song gets
//! heavy. Before a drop they part and stand on its two sides, and on the drop both sides run at each other. After that
//! it's everyone for himself, or all of them in a circle.

pub const MANY: usize = 16;
/// Where it is, metres from you: how far away its middle is, how wide and how deep it gets.
pub const PLACE: [f32; 3] = [3.85, 2.55, 1.85];
/// Their pictures (the sheet's second layer): who runs sideways, and the ones for running away from you and at you.
const SIDE: [f32; 4] = [0., 1., 7., 0.];
const SHOVE: f32 = 2.;
const AWAY: f32 = 3.;
const TOWARD: f32 = 4.;

#[derive(Clone, Copy, Default, Debug)]
struct One {
    at: [f32; 2],
    v: [f32; 2],
    /// how far through a step, and which picture he had: they don't flicker between two
    step: f32,
    row: f32,
    kept: f32,
    left: bool,
    /// just ran into somebody
    hit: f32,
    lean: f32,
}
#[derive(Clone, Debug)]
pub struct Pit {
    who: [One; MANY],
    /// how far it has opened, how much of the wait for the drop is on, how much of the circle
    pub open: f32,
    pub wait: f32,
    pub round: f32,
    /// seconds since the two sides ran
    clash: f32,
    /// what you feel of it: sideways and back
    pub shoved: [f32; 2],
    push: [f32; 2],
    /// someone carried over their heads: how far he has come (0..1), or nobody
    pub carried: Option<f32>,
    since_carried: f32,
    seed: u32,
}
impl Default for Pit {
    fn default() -> Self {
        let mut p = Pit { who: Default::default(), open: 0., wait: 0., round: 0., clash: 99., shoved: [0.; 2], push: [0.; 2], carried: None, since_carried: 12., seed: 7 };
        for i in 0..MANY {
            let a = i as f32 / MANY as f32 * std::f32::consts::TAU;
            p.who[i].at = [a.cos() * 1.5, PLACE[0] + a.sin() * 1.1];
            p.who[i].step = i as f32 * 0.37 % 1.;
        }
        p
    }
}
pub(crate) fn soft(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl Pit {
    fn chance(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }
    /// `hard`: how much this part of the song asks for it. `wait`: how close the drop is, 0..1. `drop`: it's now.
    /// `beat`: a beat just fell, the `n`th.
    pub fn step(&mut self, dt: f32, hard: f32, wait: f32, drop: bool, beat: bool, n: f32) {
        let f = |k: f32| 1. - (-dt * k).exp();
        // (only just before the drop, not all through the build)
        let part = soft(0.55, 0.85, wait);
        let want = hard.max(part);
        self.open += (want - self.open) * f(if want <= self.open { 0.5 } else if part > hard { 2.6 } else { 1.5 });
        self.wait += (soft(0.50, 0.80, wait) - self.wait) * f(if drop { 60. } else { 2.4 });
        self.clash += dt;
        if drop && self.open > 0.3 {
            self.clash = 0.;
            self.wait = 0.;
        }
        // eight bars of everyone for himself, eight of the circle
        let circle = hard > 0.5 && self.clash > 6. && (n / 32.) as i32 % 2 == 1;
        self.round += (circle as u8 as f32 - self.round) * f(1.2);
        let small = (dt / 0.012).ceil().max(1.);
        for _ in 0..small as usize {
            self.run(dt / small, hard, beat);
        }
        for k in 0..2 {
            self.push[k] *= (-dt * 9.).exp();
            self.shoved[k] += (self.push[k] - self.shoved[k]) * f(14.);
        }
        self.since_carried += dt;
        if self.carried.is_none() && beat && hard > 0.7 && self.since_carried > 26. && n % 16. == 0. {
            self.carried = Some(0.);
        }
        self.carried = self.carried.map(|c| c + dt / 9.5).filter(|c| *c < 1.);
        if self.carried.is_some() {
            self.since_carried = 0.;
        }
    }
    fn run(&mut self, dt: f32, hard: f32, beat: bool) {
        let [far, wide, deep] = PLACE;
        let was = self.who;
        for i in 0..MANY {
            let side = if i % 2 == 0 { -1. } else { 1. };
            let me = was[i];
            let (x, z) = (me.at[0], me.at[1] - far);
            let (mut a, mut top) = ([0f32; 2], 1.1 + 2.0 * hard);
            // what he'd like to do
            let (sx, sz) = ((x / wide), (z / deep));
            let r = sx.hypot(sz).max(0.05);
            let turn = [-sz / r * wide, sx / r * deep];
            let len = turn[0].hypot(turn[1]).max(0.1);
            let rush = (-self.clash * 1.9).exp();
            let calm = 1. - self.wait;
            let own = [self.chance() - 0.5, self.chance() - 0.5];
            for k in 0..2 {
                // the circle, and a pull that keeps it one
                a[k] += self.round * calm * (turn[k] / len * 13. - [sx, sz][k] * (r - 0.62) * 16.);
                // for himself: wherever he was going, more or less, and back into the middle
                a[k] += (1. - self.round) * calm * hard * (me.v[k] * 1.6 + own[k] * 95. - [sx, sz][k] * 7.5);
            }
            // the wait: each side draws back to its edge
            let spot = [side * (wide - 0.42 - 0.34 * ((i / 2) % 2) as f32), (((i / 2) as f32 + 0.5) / (MANY / 2) as f32 - 0.5) * 2. * deep * 0.72];
            for k in 0..2 {
                a[k] += self.wait * ((spot[k] - [x, z][k]) * 16. - me.v[k] * 5.);
            }
            // and into the others, not past them
            a[0] -= side * rush * 52. * (side * x > 0.15) as u8 as f32;
            if self.clash < 1.4 && side * x < 0.15 {
                a[0] -= me.v[0] * 6.;
            }
            top += 2.6 * rush + 0.9 * self.round;
            // the others are in the way
            for (j, o) in was.iter().enumerate() {
                let d = [me.at[0] - o.at[0], me.at[1] - o.at[1]];
                let l = d[0].hypot(d[1]).max(0.02);
                if j != i && l < 0.60 {
                    let hard_ = (0.60 - l) / 0.60;
                    for k in 0..2 {
                        a[k] += d[k] / l * hard_ * 150.;
                    }
                    let into = (me.v[0] - o.v[0]) * d[0] + (me.v[1] - o.v[1]) * d[1];
                    if into < -0.9 * l && self.who[i].hit <= 0. {
                        self.who[i].hit = 0.42;
                        // close to you: you feel it
                        let near = (1. - (me.at[1] - 1.6) / 1.5).clamp(0., 1.) * (1. - me.at[0].abs() / 1.6).clamp(0., 1.);
                        self.push[0] -= (d[0] / l) * near * 1.1;
                        self.push[1] += near * 0.7;
                    }
                }
            }
            // whoever stands round it pushes them back in
            let edge = 0.40 + 0.52 * self.open;
            if r > edge {
                let out = [sx / r / wide, sz / r / deep];
                let l = out[0].hypot(out[1]);
                let v = (me.v[0] * out[0] + me.v[1] * out[1]) / l;
                for k in 0..2 {
                    a[k] -= out[k] / l * ((r - edge) * 260. + v.max(0.) * 14.);
                }
                if v > 1.4 && z < -deep * 0.6 && x.abs() < 0.9 {
                    self.push[0] += me.v[0] * 0.10;
                    self.push[1] += 0.25;
                }
            }
            let w = &mut self.who[i];
            for k in 0..2 {
                w.v[k] += a[k] * dt;
                w.v[k] *= (-dt * (1.1 + 3. * (1. - hard) * calm)).exp();
            }
            let s = w.v[0].hypot(w.v[1]);
            if s > top {
                for v in &mut w.v {
                    *v *= 1. - (1. - top / s) * (dt * 14.).min(1.);
                }
            }
            for k in 0..2 {
                w.at[k] += w.v[k] * dt;
            }
            w.hit -= dt;
            w.kept -= dt;
            let s = w.v[0].hypot(w.v[1]);
            w.step = (w.step + dt * (s / 1.75).max(0.55 + 0.9 * hard)).fract();
            w.lean += ((-a[0] * 0.006).clamp(-0.22, 0.22) - w.lean) * (1. - (-dt * 9.).exp());
            // which picture: one of his own when he can, turned the way he goes
            let row = match i {
                5 | 10 => 5.,
                3 | 12 if self.wait < 0.3 => 6.,
                _ if w.hit > 0. && w.v[0].abs() > 0.3 => SHOVE,
                _ if w.v[0].abs() > w.v[1].abs() * 0.75 || self.wait > 0.4 => SIDE[i % 4],
                _ if w.v[1] > 0. => AWAY,
                _ => TOWARD,
            };
            if row != w.row && (w.kept <= 0. || row == SHOVE) {
                (w.row, w.kept) = (row, 0.30);
            }
            // waiting, they look at the other side
            let left = if self.wait > 0.4 { side > 0. } else if w.v[0].abs() > 0.35 { w.v[0] < 0. } else { w.left };
            w.left = left;
        }
        let _ = beat;
    }
    /// For the shader: what goes on, then two lines for each of them, the nearest first.
    pub fn numbers(&self, fast: bool) -> [[f32; 4]; 34] {
        let mut o = [[0.; 4]; 34];
        o[0] = [self.open, self.wait, self.round, fast as u8 as f32];
        o[1] = [self.shoved[0], self.shoved[1], self.carried.unwrap_or(-1.), (-self.clash * 1.6).exp()];
        let mut l: Vec<usize> = (0..MANY).collect();
        l.sort_by(|a, b| self.who[*a].at[1].total_cmp(&self.who[*b].at[1]));
        for (k, i) in l.into_iter().enumerate() {
            let w = &self.who[i];
            let tall = 0.95 + 0.11 * ((i * 7) % 5) as f32 / 4.;
            o[2 + k * 2] = [w.at[0], w.at[1], w.step * 8., w.row];
            o[3 + k * 2] = [if w.left { -1. } else { 1. }, w.lean, w.v[0], tall];
        }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn go(p: &mut Pit, secs: f32, hard: f32, wait: f32) {
        let mut n = 0.;
        for i in 0..(secs * 60.) as usize {
            let beat = i % 28 == 0;
            n += beat as u8 as f32;
            p.step(1. / 60., hard, wait, false, beat, n);
        }
    }
    #[test]
    fn they_stay_in_it_and_keep_going() {
        let mut p = Pit::default();
        for hard in [1., 1., 0.6, 1.] {
            go(&mut p, 20., hard, 0.);
            for w in &p.who {
                assert!(w.at[0].abs() < PLACE[1] + 0.35 && (w.at[1] - PLACE[0]).abs() < PLACE[2] + 0.35, "{w:?}");
                assert!(w.v[0].hypot(w.v[1]) < 5.);
            }
            assert!(p.who.iter().map(|w| w.v[0].hypot(w.v[1])).sum::<f32>() / MANY as f32 > 0.5, "nobody moves");
        }
        assert!(p.shoved[0].is_finite());
    }
    #[test]
    fn two_sides_and_then_they_run() {
        let mut p = Pit::default();
        go(&mut p, 6., 0.2, 1.);
        let apart = |p: &Pit| p.who.iter().enumerate().all(|(i, w)| if i % 2 == 0 { w.at[0] < -1. } else { w.at[0] > 1. });
        assert!(apart(&p), "{:?}", p.who.map(|w| w.at[0]));
        p.step(1. / 60., 1., 0., true, true, 0.);
        go(&mut p, 0.5, 1., 0.);
        assert!(p.who.iter().filter(|w| w.at[0].abs() < 1.).count() > 5, "{:?}", p.who.map(|w| w.at[0]));
    }
    #[test]
    fn it_closes_again() {
        let mut p = Pit::default();
        go(&mut p, 10., 1., 0.);
        assert!(p.open > 0.9);
        go(&mut p, 12., 0., 0.);
        assert!(p.open < 0.1);
    }
}
