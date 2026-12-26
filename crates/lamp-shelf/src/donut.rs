//! A car doing donuts in a ring of people, for phonk: it idles while the song is quiet, spins its tyres on the spot while
//! it builds, and goes round and round once it has dropped, one turn to four beats. Its smoke stays where it was made.

use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug)]
struct Puff {
    at: [f32; 2],
    go: [f32; 2],
    age: f32,
    much: f32,
}
/// Metres; x across, z away from you.
#[derive(Clone, Debug)]
pub struct Donut {
    /// where its nose points: 0 to the right, a quarter turn is away from you. And how fast that changes
    turn: f32,
    spin: f32,
    way: f32,
    middle: [f32; 2],
    clock: f32,
    /// how hard its wheels spin, and seconds since flames came out of the exhaust
    burn: f32,
    flame: f32,
    puffs: Vec<Puff>,
    due: f32,
    beats: u32,
}
impl Default for Donut {
    fn default() -> Self {
        Self { turn: -0.62 * PI, spin: 0., way: 1., middle: [0., 7.6], clock: 0., burn: 0., flame: 9., puffs: vec![], due: 0., beats: 0 }
    }
}
/// How long smoke stays, and how many clouds of it there are at most.
const STAYS: f32 = 3.4;
const MANY: usize = 26;
impl Donut {
    /// Its middle, and the way it points.
    fn place(&self) -> ([f32; 2], [f32; 2]) {
        let h = [self.turn.cos(), self.turn.sin()];
        // it goes round its front wheels, more or less
        let out = 1.25 * (self.spin.abs() / 2.5).min(1.);
        let side = [-h[1] * self.way, h[0] * self.way];
        ([self.middle[0] - h[0] * out - side[0] * 0.35 * out, self.middle[1] - h[1] * out - side[1] * 0.35 * out], h)
    }
    /// They sing of fire: out of the exhaust it comes.
    pub fn spit(&mut self) {
        self.flame = 0.;
    }
    /// `go`: how much the music goes off, `build`: how far a build-up is. `beat`: seconds to one.
    pub fn step(&mut self, dt: f32, go: f32, build: f32, drop: bool, beat: f32, hit: bool, on: f32) {
        self.clock += dt * on;
        self.flame += dt;
        if hit {
            self.beats += 1;
            // the other way round every sixteen bars
            if go > 0.5 && self.beats % 64 == 0 {
                self.way = -self.way;
                self.flame = 0.;
            }
        }
        if drop {
            self.flame = 0.;
        }
        let wild = ((go - 0.35) / 0.25).clamp(0., 1.) * (1. - build).max(0.) * on;
        let want = self.way * wild * TAU / (beat * if beat < 0.42 { 8. } else { 4. });
        self.spin += (want - self.spin) * (1. - (-dt * if want.abs() > self.spin.abs() { 2.6 } else { 1.7 }).exp());
        self.turn += self.spin * dt;
        if self.spin.abs() < 0.9 && wild < 0.1 {
            // it comes to rest with its lamps on you, a little to one side
            let far = (-0.62 * PI - self.turn).rem_euclid(TAU);
            let far = if self.spin < 0. { far - TAU } else { far };
            let near = if far.abs() > PI { far - TAU * far.signum() } else { far };
            self.turn += near * (1. - (-dt * 1.1).exp()) * on;
        }
        let burn = (wild).max(((build - 0.12) / 0.4).clamp(0., 1.) * on);
        self.burn += (burn - self.burn) * (1. - (-dt * 5.).exp());
        self.middle = [1.1 * (self.clock * 0.21).sin(), 7.6 + 0.7 * (self.clock * 0.16).cos()];
        for p in &mut self.puffs {
            p.age += dt;
            for k in 0..2 {
                p.at[k] += p.go[k] * dt;
                p.go[k] *= (-dt * 1.6).exp();
            }
        }
        self.puffs.retain(|p| p.age < STAYS);
        self.due -= dt;
        if self.burn > 0.08 && self.due <= 0. {
            self.due = STAYS / MANY as f32;
            let (at, h) = self.place();
            let throw = 1.2 + 1.8 * (1. - (self.spin.abs() / 2.5).min(1.));
            if self.puffs.len() >= MANY {
                self.puffs.remove(0);
            }
            self.puffs.push(Puff { at: [at[0] - h[0] * 1.45, at[1] - h[1] * 1.45], go: [-h[0] * throw, -h[1] * throw], age: 0., much: self.burn });
        }
    }
    pub fn numbers(&self) -> [[f32; 4]; 34] {
        let mut o = [[0.; 4]; 34];
        let (at, h) = self.place();
        o[0] = [at[0], at[1], self.turn.rem_euclid(TAU), self.spin];
        o[1] = [h[0], h[1], self.burn, self.flame];
        o[2] = [self.puffs.len() as f32, STAYS, self.middle[0], self.middle[1]];
        for (k, p) in self.puffs.iter().enumerate() {
            o[3 + k] = [p.at[0], p.at[1], p.age, p.much];
        }
        o
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_rests_then_smokes_then_goes_round() {
        let mut d = Donut::default();
        let run = |d: &mut Donut, s: f32, go: f32, build: f32| {
            let from = d.turn;
            for i in 0..(s * 60.) as i32 {
                d.step(1. / 60., go, build, false, 0.5, i % 30 == 0, 1.);
                let (at, _) = d.place();
                assert!(at[0].abs() < 3.5 && (4.5..10.5).contains(&at[1]), "{at:?}");
            }
            (d.turn - from).abs() / TAU
        };
        assert!(run(&mut d, 6., 0.1, 0.) < 0.02 && d.puffs.is_empty());
        assert!(run(&mut d, 4., 0.1, 0.8) < 0.02 && d.puffs.len() > 10);
        let round = run(&mut d, 20., 1., 0.);
        assert!((8.5..10.5).contains(&round), "{round}");
        run(&mut d, 12., 0., 0.);
        assert!(d.puffs.is_empty() && ((d.turn + 0.62 * PI).rem_euclid(TAU) < 0.1 || (d.turn + 0.62 * PI).rem_euclid(TAU) > TAU - 0.1), "{}", d.turn);
        assert!(d.numbers()[2][0] <= MANY as f32 && MANY + 3 <= 34);
    }
}
