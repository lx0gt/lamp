//! Things that fly about at the other nights: a basketball that bounces over a rap crowd, and the yoola, the rifle that
//! spins in a dancer's hands on a Gulf night, goes up when it drops and is caught again.

use crate::pit::soft;

/// Metres from you: x across, y over the floor, z away.
#[derive(Clone, Debug)]
pub struct Props {
    /// the opening he dances in, and how much of the wait for the drop is on
    open: f32,
    wait: f32,
    /// the ball: where it is, how fast, how far it has rolled in the air, how many hands it still finds
    ball: [f32; 3],
    speed: [f32; 3],
    roll: f32,
    left: u32,
    since_ball: f32,
    /// the yoola: seconds since it was thrown, how long it's up, how far it turned
    up: Option<f32>,
    long: f32,
    turn: f32,
    caught: f32,
    beats: f32,
    phase: f32,
    /// seconds since the last burst of banknotes
    money: f32,
    shake: f32,
    seed: u32,
}
impl Default for Props {
    fn default() -> Self {
        Self { open: 0., wait: 0., ball: [0., 0., 9.], speed: [0.; 3], roll: 0., left: 0, since_ball: 20., up: None, long: 2.4, turn: 0., caught: 99., beats: 0., phase: 0., money: 99., shake: 0., seed: 11 }
    }
}
const G: f32 = 8.0;
/// How high their hands are.
const HANDS: f32 = 2.12;
/// Where he dances, metres from you.
pub const DANCER: f32 = 4.5;

impl Props {
    fn chance(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }
    fn shake(&mut self, dt: f32) {
        self.shake *= (-dt * 6.).exp();
        self.money += dt;
    }
    /// They sing of money.
    pub fn pay(&mut self) {
        self.money = 0.;
    }
    /// `go`: how much it's going off. `drop`: right now. `beat`: seconds from one to the next, `hit`: one just fell, the
    /// `n`th.
    pub fn ball(&mut self, dt: f32, go: f32, drop: bool, beat: f32, hit: bool, n: f32) {
        self.shake(dt);
        self.beats = n;
        if drop || hit && go > 0.6 && n % 32. == 16. {
            self.money = 0.;
        }
        self.since_ball += dt;
        if self.left == 0 {
            if self.since_ball > 15. && hit && go > 0.35 && n % 8. == 0. {
                // somebody on the stage throws it in
                self.ball = [0.8 - 1.6 * self.chance(), 2.6, 8.8];
                self.left = 9 + (self.chance() * 6.) as u32;
                self.aim(beat * 3.);
            }
            return;
        }
        self.since_ball = 0.;
        for k in 0..3 {
            self.ball[k] += self.speed[k] * dt;
        }
        self.speed[1] -= G * dt;
        self.roll += dt * (4. + self.speed[0].abs() * 2.);
        if self.ball[1] < HANDS && self.speed[1] < 0. {
            self.left -= 1;
            if self.left == 0 || go < 0.1 {
                self.left = 0;
                return;
            }
            self.ball[1] = HANDS;
            let long = if self.chance() > 0.4 { 2. } else { 1. };
            self.aim(beat * long);
        }
    }
    /// To somebody else's hands, `t` seconds from here.
    fn aim(&mut self, t: f32) {
        let t = t.clamp(0.62, 1.2); // (higher, and you'd only see it come down)
        let z = 3.8 + 3.8 * self.chance();
        let to = [(self.chance() - 0.5) * z * 1.05, HANDS, z];
        self.speed = [(to[0] - self.ball[0]) / t, (to[1] - self.ball[1]) / t + G * t / 2., (to[2] - self.ball[2]) / t];
    }
    /// `go`: how much it's going off, `wait`: how close the drop is, 0..1.
    #[allow(clippy::too_many_arguments)]
    pub fn yoola(&mut self, dt: f32, go: f32, wait: f32, drop: bool, beat: f32, hit: bool, n: f32, phase: f32) {
        self.shake(dt);
        let f = |k: f32| 1. - (-dt * k).exp();
        (self.beats, self.phase) = (n, phase);
        let want = soft(0.25, 0.55, go).max(soft(0.15, 0.5, wait)).max(self.up.is_some() as u8 as f32);
        self.open += (want - self.open) * f(if want > self.open { 1.6 } else { 0.5 });
        self.wait += (soft(0.55, 0.95, wait) - self.wait) * f(if drop { 60. } else { 5. });
        // up on the drop, and in long loud parts every sixteen bars
        if self.up.is_none() && self.open > 0.25 && (drop || hit && go > 0.6 && n % 64. == 0. && self.caught > 8.) {
            self.up = Some(0.);
            self.long = (beat * 4.).clamp(1.9, 3.0);
            self.shake = 0.5;
        }
        self.caught += dt;
        if let Some(t) = self.up {
            let t = t + dt;
            // whole turns, so it comes back the way it left
            let k = (t / self.long).min(1.);
            self.turn = (6. * k).fract();
            self.up = Some(t);
            if t >= self.long {
                self.up = None;
                self.caught = 0.;
                self.shake = 1.;
                self.turn = 0.;
            }
        } else {
            // round his hand, one turn to two beats; still while he winds up
            let spin = (0.5 / beat.max(0.25)) * (0.35 + 0.65 * go) * (1. - self.wait);
            self.turn = (self.turn + dt * spin).fract();
        }
    }
    /// For the show: see rave.wgsl.
    pub fn numbers(&self, gulf: bool) -> [[f32; 4]; 34] {
        let mut o = [[0.; 4]; 34];
        if !gulf {
            o[1] = [0., 0., -1., 0.];
            o[2] = [self.ball[0], self.ball[1], self.ball[2], (self.left > 0) as u8 as f32];
            // (and how fast it goes, for the blur)
            o[3] = [self.roll, self.money, self.speed[0], self.speed[1]];
            return o;
        }
        let shove = (self.beats * 1.7).sin() * self.shake;
        o[0] = [self.open, self.wait, 0., 0.];
        o[1] = [shove * 0.12, self.shake * 0.5, -1., 0.];
        // which of his eight pictures: spinning it, down low, up it goes, watching it, wide open, reaching, got it
        let (pic, t) = match self.up {
            Some(t) => {
                let left = self.long - t;
                (if t < 0.22 { 3. } else if t < 0.75 { 4. } else if left > 0.42 { 5. } else { 6. }, t)
            }
            None if self.caught < 0.55 => (7., -1.),
            None if self.wait > 0.5 => (2., -1.),
            None => ((self.beats.rem_euclid(2.) >= 1.) as u8 as f32, -1.),
        };
        o[2] = [0.12 * (self.beats * 0.4).sin(), DANCER, pic, 1.06];
        // over his head, and how fast it goes (for the blur)
        let k = if t >= 0. { t / self.long } else { 0. };
        let high = if t >= 0. { 3.3 * 4. * k * (1. - k) } else { 0. };
        o[3] = [self.turn, high, (t >= 0.) as u8 as f32, if t >= 0. { 6. / self.long } else { 0.9 }];
        // the one who films it looks up after it
        o[4] = [(std::f32::consts::PI * k).sin(), self.caught, self.long, 0.];
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_ball_lands_in_hands() {
        let (mut p, mut seen, mut n) = (Props::default(), 0, 0.);
        for i in 0..60 * 60 {
            let hit = i % 30 == 0;
            n += hit as u8 as f32;
            p.ball(1. / 60., 0.9, false, 0.5, hit, n);
            if p.left > 0 {
                seen += 1;
                assert!(p.ball[1] > HANDS - 0.4 && p.ball[1] < 7., "{:?}", p.ball);
                assert!(p.ball[2] > 2.6 && p.ball[2] < 17. && p.ball[0].abs() < 6., "{:?}", p.ball);
            }
        }
        assert!(seen > 400 && seen < 60 * 50);
    }
    #[test]
    fn the_yoola_comes_back() {
        let (mut p, mut n) = (Props::default(), 0.);
        let mut go = |p: &mut Props, secs: f32, wait: f32, drop: bool| {
            for i in 0..(secs * 60.) as usize {
                let hit = i % 30 == 0;
                n += hit as u8 as f32;
                p.yoola(1. / 60., 0.5, wait, drop && i == 0, 0.5, hit, n, 0.);
            }
        };
        go(&mut p, 4., 0.9, false);
        assert!(p.open > 0.8 && p.wait > 0.7 && p.numbers(true)[2][2] == 2.);
        go(&mut p, 1., 0., true);
        assert!(p.up.is_some() && p.numbers(true)[3][1] > 2., "{:?}", p.numbers(true)[3]);
        go(&mut p, 1.2, 0., false);
        assert!(p.up.is_none() && p.caught < 0.4 && p.numbers(true)[2][2] == 7.);
    }
}
