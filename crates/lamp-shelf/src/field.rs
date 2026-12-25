//! The "field" visual: a kite on a string, somebody far off who holds it, and what the light does to both.
use crate::viz::Show;

const ROPE: usize = 26;
const TAIL: usize = 14;

pub struct Field {
    /// how far the light has come up, 0..1, and how much of it burns the picture out right now
    light: f32,
    burn: f32,
    burn_to: f32,
    /// seconds since nobody holds the string any more
    loose: Option<f32>,
    /// somebody is there, 0..1; how much closer than at first
    there: f32,
    back: bool,
    /// the most light there has been since the last big moment, and for how long it has been a lot less
    most: f32,
    calm: f32,
    near: f32,
    kite: [f32; 2],
    v: [f32; 2],
    turn: f32,
    /// how big it still looks
    far: f32,
    rope: [[f32; 2]; ROPE],
    was: [[f32; 2]; ROPE],
    tail: [[f32; 2]; TAIL],
    gust: f32,
    t: f32,
    /// how long ago the last big moment was, as of the last step
    since: f32,
}
impl Default for Field {
    fn default() -> Self {
        let kite = [0.30, 0.24];
        let rope = std::array::from_fn(|i| { let k = i as f32 / (ROPE - 1) as f32; [kite[0] + (HAND[0] - kite[0]) * k, kite[1] + (HAND[1] - kite[1]) * k - 0.05 * (k * std::f32::consts::PI).sin()] });
        Self { light: 0., burn: 0., burn_to: 0., loose: None, there: 1., back: false, most: 0., calm: 0., near: 0., kite, v: [0.; 2], turn: 0.5, far: 1., rope, was: rope, tail: [kite; TAIL], gust: 0., t: 0., since: 99. }
    }
}
/// where the string is held, at first
const HAND: [f32; 2] = [-0.418, -0.052];

impl Field {
    /// Another song: somebody is flying it again.
    pub fn again(&mut self) {
        let (light, burn, t) = (self.light, self.burn, self.t);
        *self = Self { light, burn, t, ..Default::default() };
    }
    fn hand(&self) -> [f32; 2] {
        // coming closer means standing lower and bigger
        [HAND[0] + 0.05 * self.near, HAND[1] + 0.028 * self.near]
    }
    pub fn step(&mut self, dt: f32, sho: &Show, pulse: f32, landed: bool, on: f32) {
        let f = |k: f32| 1. - (-dt * k).exp();
        self.t += dt * (0.15 + 0.85 * on);
        let e = sho.energy * on;
        self.light += (e - self.light) * f(if e > self.light { 0.9 } else { 0.35 });
        // the drop: too much light, all at once, and then it takes its time
        let dropped = sho.since_drop < self.since && sho.since_drop < 0.3 && on > 0.5;
        self.since = sho.since_drop;
        if dropped {
            self.burn_to = (0.60 + 0.50 * sho.power.min(1.)) * if sho.flashes { 1. } else { 0.45 };
            (self.back, self.most) = (false, 0.);
            if sho.power > 0.45 && self.loose.is_none() {
                self.loose = Some(0.);
                self.v = [0.10, 0.22];
            }
        }
        // quick, but never from one picture to the next
        self.burn_to *= (-dt * 0.85).exp();
        self.burn += (self.burn_to - self.burn) * f(if self.burn_to > self.burn { if sho.flashes { 13. } else { 3. } } else { 30. });
        self.gust += ((sho.stomp.max(0.35 * pulse * e)) - self.gust) * f(14.);
        if let Some(l) = &mut self.loose {
            *l += dt * on;
            // gone by the time you can see again. In a quiet part long after, there's somebody after all, only standing
            // there, and each time a little closer
            self.most = self.most.max(self.light);
            self.calm = if self.light < self.most * 0.66 { self.calm + dt * on } else { 0. };
            if !self.back && *l > 20. && self.calm > 4. && self.burn < 0.05 {
                self.back = true;
                self.near = (self.near + 0.34).min(1.);
            }
            self.there = if self.back { self.there + (1. - self.there) * f(0.16) } else if *l < 0.5 { 1. - *l / 0.5 } else { self.there * (1. - f(9.)) };
        } else {
            // whenever it gets quiet and you look away, a little closer
            self.near += ((1. - self.light).powi(2) * 0.02 * on * dt * 60. / 60.).min(1. - self.near);
        }
        let t = self.t;
        let n = |a: f32, b: f32| (t * a + b).sin() * 0.6 + (t * a * 1.83 + b * 2.1).sin() * 0.4;
        let (target, pull) = match self.loose {
            None => ([0.30 + (0.10 + 0.14 * e) * n(0.43, 0.), 0.255 + (0.035 + 0.055 * e) * n(0.71, 1.7)], 5.0),
            // it wanders off over the sun and stays up there
            Some(l) => {
                let k = (l / 26.).min(1.);
                let k = k * k * (3. - 2. * k);
                ([0.30 + 0.16 * k + 0.13 * n(0.27, 0.), 0.255 + 0.075 * k + 0.045 * n(0.37, 1.7)], 1.6)
            }
        };
        self.far += ((if let Some(l) = self.loose { 1. - 0.52 * (l / 30.).min(1.) } else { 1. }) - self.far) * f(1.5);
        if landed && self.loose.is_none() {
            // a tug on the string with every beat
            let h = self.hand();
            let d = [h[0] - self.kite[0], h[1] - self.kite[1]];
            for k in 0..2 {
                self.v[k] += d[k] * (0.10 + 0.55 * e);
            }
        }
        for k in 0..2 {
            self.v[k] += ((target[k] - self.kite[k]) * pull * 2.4 - self.v[k] * pull * 0.62) * dt;
            self.kite[k] += self.v[k] * dt;
        }
        let lean = 0.55 + self.v[0] * 1.5 + 0.10 * n(1.3, 0.4) + if self.loose.is_some() { 0.5 * n(0.6, 2.) } else { 0. };
        self.turn += (lean - self.turn) * f(5.);
        // the string: a rope pulled along by the kite, held at the other end or not
        let (kite, hand) = (self.kite, self.hand());
        let len = ((kite[0] - hand[0]).powi(2) + (kite[1] - hand[1]).powi(2)).sqrt();
        let part = if self.loose.is_none() { len * 1.045 } else { 0.42 * self.far } / (ROPE - 1) as f32;
        let small = dt.min(1. / 60.);
        for i in 0..ROPE {
            let p = self.rope[i];
            let wind = 0.10 + 0.25 * e + 0.12 * n(0.9, i as f32 * 0.35);
            let g = if self.loose.is_none() { -0.10 } else { -0.32 };
            for k in 0..2 {
                let v = (p[k] - self.was[i][k]) * (1. - 1.6 * small);
                self.rope[i][k] += v + [-wind, g][k] * small * small * 4.;
            }
            self.was[i] = p;
        }
        let there = self.loose.is_none();
        if there {
            // taut enough that it only hangs a little and hums
            for i in 0..ROPE {
                let k = i as f32 / (ROPE - 1) as f32;
                let bow = (k * std::f32::consts::PI).sin();
                let to = [kite[0] + (hand[0] - kite[0]) * k + 0.010 * bow * n(1.1, k * 5.), kite[1] + (hand[1] - kite[1]) * k - (0.050 + 0.012 * n(0.6, 0.)) * bow * (0.7 + 0.6 * k) + 0.0025 * (0.4 + e) * bow * (t * 17. + k * 21.).sin()];
                self.was[i] = self.rope[i];
                self.rope[i] = to;
            }
        }
        for _ in 0..if there { 0 } else { 14 } {
            self.rope[0] = kite;
            if there {
                self.rope[ROPE - 1] = hand;
            }
            for i in 0..ROPE - 1 {
                let (a, b) = (self.rope[i], self.rope[i + 1]);
                let d = [b[0] - a[0], b[1] - a[1]];
                let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-5);
                let off = (l - part) / l * 0.5;
                for k in 0..2 {
                    self.rope[i][k] += d[k] * off;
                    self.rope[i + 1][k] -= d[k] * off;
                }
            }
        }
        self.rope[0] = kite;
        if there {
            self.rope[ROPE - 1] = hand;
        }
        // the tail follows where it has been, waving
        let foot = [kite[0] - 0.060 * self.far * self.turn.sin(), kite[1] - 0.060 * self.far * self.turn.cos()];
        self.tail[0] = foot;
        let piece = 0.0145 * self.far;
        for i in 1..TAIL {
            let a = self.tail[i - 1];
            let w = (t * (3.2 + 2.6 * e) - i as f32 * 0.62).sin() * (0.35 + 0.5 * e);
            // blown back and down
            let want = [a[0] - piece * (0.78 + 0.2 * w), a[1] - piece * (0.62 - 0.55 * w)];
            for k in 0..2 {
                self.tail[i][k] += (want[k] - self.tail[i][k]) * f(16.);
            }
            let d = [self.tail[i][0] - a[0], self.tail[i][1] - a[1]];
            let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-5);
            self.tail[i] = [a[0] + d[0] / l * piece, a[1] + d[1] / l * piece];
        }
    }
    /// For the shader: road and gait, then the string and the tail.
    pub fn numbers(&self) -> [[f32; 4]; 2] {
        [[self.light, self.burn, self.gust, self.near], [self.kite[0], self.kite[1], self.turn, self.there]]
    }
    pub fn lines(&self) -> [[f32; 4]; 64] {
        let mut h = [[0.; 4]; 64];
        for (i, p) in self.rope.iter().enumerate() {
            h[i] = [p[0], p[1], 0., 0.];
        }
        for (i, p) in self.tail.iter().enumerate() {
            h[32 + i] = [p[0], p[1], 0., 0.];
        }
        // and for a moment, when it's too bright to look, much too close
        let l = self.loose.unwrap_or(9.);
        let ghost = if (0.35..1.75).contains(&l) { ((l - 0.35) / 1.4 * std::f32::consts::PI).sin() } else { 0. };
        h[63] = [self.far, self.loose.unwrap_or(0.), self.t, ghost];
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_kite_stays_in_the_sky_and_somebody_lets_go_on_the_drop() {
        let (mut sho, mut k, dt) = (Show::default(), Field::default(), 1. / 60.);
        for i in 0..60 * 90 {
            sho.size = if i < 1200 { 0.3 } else { 0.95 };
            sho.step(dt, 1., 1., true);
            if i == 1800 {
                (sho.since_drop, sho.power) = (0., 1.);
            } else {
                sho.since_drop += dt;
            }
            let hit = i % 28 == 0;
            k.step(dt, &sho, 0.3, hit, 1.);
            let [x, y] = k.kite;
            assert!((-0.2..0.85).contains(&x) && (0.05..0.50).contains(&y), "at {i}: {x} {y}");
            assert!(k.rope.iter().chain(&k.tail).all(|p| p[0].abs() < 1.5 && p[1].abs() < 1.2), "the string flew off at {i}");
            assert!(i < 1800 || k.loose.is_some());
            assert!(i >= 1790 || k.there == 1.);
        }
        assert!(k.there < 0.01 && k.burn < 0.1);
        // it goes quiet, and stays quiet
        for _ in 0..60 * 30 {
            sho.size = 0.1;
            sho.step(dt, 1., 1., true);
            sho.since_drop += dt;
            k.step(dt, &sho, 0., false, 1.);
        }
        assert!(k.back && k.there > 0.8, "{} {}", k.light, k.there);
        k.again();
        assert!(k.there == 1. && k.loose.is_none());
    }
}
