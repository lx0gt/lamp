//! Driving for the "drift" visual: an old saloon on a desert road, set up so that it always slides and never goes wrong.
//! x runs along the road, y away from the one who's filming (he stands at 0, 0), z up. Metres, seconds, radians.
use glam::{vec2, Vec2};

pub const ROAD: (f32, f32) = (10.0, 5.2); // middle and half its width
const END: f32 = 30.0;
/// From the middle of the car to the axles, half the track, wheel radius.
pub const AXLE: f32 = 1.35;
pub const TRACK: f32 = 0.72;
pub const WHEEL: f32 = 0.327;

/// The arrow keys.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
}
impl Keys {
    pub fn any(&self) -> bool {
        self.up || self.down || self.left || self.right
    }
}
/// What the hands and feet want from the car.
#[derive(Clone, Copy, Debug, Default)]
struct Want {
    /// how far the nose should point away from where the car is going; left is positive
    angle: f32,
    gas: f32,
    /// keep going round this way
    round: f32,
    back: bool,
}
#[derive(Clone, Debug)]
pub struct Car {
    pub at: Vec2,
    pub yaw: f32,
    pub v: Vec2,
    pub turn: f32,
    pub steer: f32,
    /// how far round the wheels are: front, rear
    pub rolled: [f32; 2],
    /// how fast the rear tyres rub over the road
    pub rub: f32,
    /// up, roll, pitch, and how fast each of them moves
    pub sit: [f32; 3],
    sit_v: [f32; 3],
    held: f32,
    turning_back: f32,
    bump: f32,
}
impl Default for Car {
    fn default() -> Self {
        Self { at: vec2(-22., ROAD.0 + 0.5), yaw: 0.1, v: vec2(9., 0.), turn: 0., steer: 0., rolled: [0.; 2], rub: 0., sit: [0.; 3], sit_v: [0.; 3], held: 0., turning_back: 0., bump: 0. }
    }
}
fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    (a + t / 2.).rem_euclid(t) - t / 2.
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl Car {
    pub fn nose(&self) -> Vec2 {
        Vec2::from_angle(self.yaw)
    }
    /// How far the nose points away from where it's going.
    pub fn angle(&self) -> f32 {
        if self.v.length() < 0.8 { 0. } else { wrap(self.yaw - self.v.to_angle()) }
    }
    /// Where a wheel touches the road: front left, front right, rear left, rear right.
    pub fn wheel(&self, i: usize) -> Vec2 {
        let (f, l) = (if i < 2 { AXLE } else { -AXLE }, if i % 2 == 0 { TRACK } else { -TRACK });
        self.at + self.nose() * f + self.nose().perp() * l
    }
    fn keys(&mut self, k: Keys, dt: f32) -> Want {
        let s = k.left as i32 as f32 - k.right as i32 as f32;
        // held for long it goes further and further round, until it spins; let go and it catches itself
        self.held = if s != 0. && s.signum() * self.held >= 0. { self.held + s * dt } else { s * dt };
        let long = self.held.abs();
        let gas = k.up as i32 as f32 + if s != 0. && !k.down && !k.up { 0.55 } else { 0. };
        Want { angle: s * (0.62 + 0.55 * smooth(0.7, 1.9, long)) * (0.55 + 0.45 * gas), gas, round: if long > 1.9 && !k.down { s } else { 0. }, back: k.down }
    }
    /// One step with somebody at the wheel.
    pub fn drive(&mut self, k: Keys, dt: f32) {
        let w = self.keys(k, dt);
        self.step(w, dt);
    }
    fn step(&mut self, mut w: Want, dt: f32) {
        // the road goes on, but the one who's filming doesn't: at the end of it the car swings round and comes back
        let out = self.at.x * self.v.x.signum();
        if self.turning_back == 0. && out > END && self.v.x.abs() > 1. {
            self.turning_back = if (self.at.y > ROAD.0) == (self.v.x > 0.) { -1. } else { 1. };
        }
        if self.turning_back != 0. {
            w = Want { angle: self.turning_back * 1.3, gas: 1., round: self.turning_back, back: false };
            if self.at.x * self.nose().x < 0. && self.nose().x.abs() > 0.80 {
                self.turning_back = 0.;
            }
        }
        let n = (dt * 240.).ceil().max(1.) as usize;
        for _ in 0..n {
            self.tick(w, dt / n as f32);
        }
    }
    fn tick(&mut self, w: Want, dt: f32) {
        let h = self.nose();
        let l = h.perp();
        let (u, side) = (self.v.dot(h), self.v.dot(l));
        let speed = self.v.length();
        // engine and brakes
        let along = if w.back {
            if u > 1.5 { -8.5 } else { -5.5 * (1. - (u / -11.).clamp(0., 1.).powi(2)) }
        } else {
            w.gas * 8.2 * (1. - (u / 21.).clamp(0., 1.).powi(2)) - if w.gas == 0. { 1.4 * (u / 1.).clamp(-1., 1.) } else { 0. }
        };
        // the tyres hold until they slide, and then they hold less
        let hold = 6.6 - 2.3 * smooth(1.0, 4.0, side.abs()) * (0.5 + 0.5 * w.gas);
        let across = -hold * side / (side * side + 0.7).sqrt();
        let mut a = h * along + l * across - self.v * (0.10 + 0.006 * speed);
        // a kind hand: back towards the middle of the road, and never towards people
        let off = self.at.y - ROAD.0;
        a.y -= off.signum() * (off.abs() - 1.6).max(0.) * 2.6;
        let out = self.v.y * off.signum();
        if out > 0. {
            // what it takes to stop before the edge, from early on
            let room = (ROAD.1 - 0.4 - off.abs()).max(0.4);
            a.y -= off.signum() * (out * out / (2. * room) - 1.2).clamp(0., 26.);
        }
        // the same at both ends of the road
        let out = self.v.x * self.at.x.signum();
        if out > 0. && self.at.x.abs() > END - 6. {
            let room = (END + 9. - self.at.x.abs()).max(0.5);
            a.x -= self.at.x.signum() * (out * out / (2. * room) - 1.5).clamp(0., 40.);
        }
        // where the nose should go: round with the path, and as far off it as wanted
        let path = if speed > 2. { self.v.perp_dot(a) / (speed * speed) } else { 0. };
        let now = self.angle();
        let target = if w.round != 0. {
            w.round * (2.9 + 0.8 * smooth(2., 10., speed))
        } else if speed < 3. && w.gas > 0. && !w.back {
            w.angle.signum() * 2.2 * (w.angle != 0.) as i32 as f32
        } else if w.back && u < 0. {
            // backwards: hold it straight, steer it gently
            (wrap(std::f32::consts::PI - now) * 1.6 - w.angle * 1.4).clamp(-1.6, 1.6)
        } else if w.back {
            -now * 1.5
        } else {
            path + wrap(w.angle - now) * 2.9
        };
        let slow = smooth(0.0, 2.5, speed + 2.5 * w.gas * (w.angle != 0.) as i32 as f32);
        self.turn += ((target.clamp(-4.2, 4.2) * slow - self.turn) * 7.5).clamp(-15., 15.) * dt;
        self.yaw = wrap(self.yaw + self.turn * dt);
        self.v += a * dt;
        self.at += self.v * dt;
        // the front wheels point where it's really going
        let steer = if w.round != 0. && now.abs() > 1.2 { w.round * 0.5 } else if w.back && u < 0. { w.angle * 0.5 } else { (-now * 0.95 + w.angle * 0.35).clamp(-0.64, 0.64) };
        self.steer += (steer - self.steer) * (1. - (-dt * 11.).exp());
        self.rolled[0] += (u * self.steer.cos() + side * self.steer.sin()) / WHEEL * dt;
        let wheelspin = if w.back { 0. } else { w.gas * (4. + 9. * smooth(0.5, 5., side.abs())) };
        self.rolled[1] += (u + wheelspin) / WHEEL * dt;
        let rear = side - self.turn * AXLE;
        let rub = (rear * rear + (wheelspin * 0.75).powi(2)).sqrt() * smooth(0.6, 2.5, rear.abs() + wheelspin * 0.25);
        self.rub += (rub - self.rub) * (1. - (-dt * 14.).exp());
        // on its springs: soft and old. It leans out of the turn, sits down when it pulls, and takes a while to calm down
        self.bump += speed * dt;
        let b = self.bump;
        let road = 0.010 * smooth(1., 12., speed) * ((b * 1.9).sin() + 0.7 * (b * 4.3 + 1.).sin() + 0.5 * (b * 9.1).sin()) + if off.abs() > ROAD.1 { 0.02 * (b * 3.1).sin() } else { 0. };
        let rest = [road, (a.dot(l) * 0.0098).clamp(-0.072, 0.072) + 0.35 * road * (b * 2.7).sin(), (along * 0.0044 + a.dot(h) * 0.0016).clamp(-0.045, 0.045)];
        for k in 0..3 {
            let (f, damp) = [(9.5, 0.26), (8.2, 0.27), (8.8, 0.30)][k];
            self.sit_v[k] += ((rest[k] - self.sit[k]) * f * f - 2. * damp * f * self.sit_v[k]) * dt;
            self.sit[k] = (self.sit[k] + self.sit_v[k] * dt).clamp(-0.12, 0.12);
        }
    }
}

/// Drives by itself while nobody touches the keys: swings from side to side with the song, and goes round when it's loud.
#[derive(Clone, Debug, Default)]
pub struct Show {
    beats: i32,
    way: f32,
    round: f32,
}
impl Show {
    /// `beat`: one just landed. `wild`: 0..1.
    pub fn drive(&mut self, car: &mut Car, beat: bool, wild: f32, dt: f32) {
        if beat {
            self.beats += 1;
            if self.beats % 4 == 0 {
                self.way = if self.way > 0. { -1. } else { 1. };
                // now and then all the way round, while there's room for it
                if wild > 0.55 && self.beats % 8 == 0 && car.at.x.abs() < 16. {
                    self.round = 0.95 * std::f32::consts::TAU;
                }
            }
        }
        if self.way == 0. {
            self.way = 1.;
        }
        let round = if self.round > 0. { self.way } else { 0. };
        self.round -= car.turn.abs() * dt;
        let w = Want { angle: self.way * (0.42 + 0.45 * wild), gas: 0.62 + 0.38 * wild, round, back: false };
        car.step(w, dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(car: &mut Car, k: Keys, secs: f32) -> (f32, f32) {
        let (mut most, mut round) = (0f32, 0f32);
        for _ in 0..(secs * 60.) as usize {
            car.drive(k, 1. / 60.);
            most = most.max(car.angle().abs());
            round += car.turn / 60.;
            assert!((car.at.y - ROAD.0).abs() < ROAD.1 + 0.6, "off the road at {:?}", car.at);
            assert!(car.at.x.abs() < END + 14., "gone: {:?}", car.at);
            assert!(car.sit.iter().all(|s| s.abs() <= 0.12), "{:?}", car.sit);
        }
        (most, round)
    }
    const UP: Keys = Keys { up: true, down: false, left: false, right: false };
    #[test]
    fn slides_when_steered_and_catches_itself() {
        let mut c = Car::default();
        run(&mut c, UP, 0.6);
        let (most, _) = run(&mut c, Keys { left: true, ..UP }, 1.2);
        assert!(most > 0.45 && most < 1.5, "{most}");
        run(&mut c, UP, 1.6);
        assert!(c.angle().abs() < 0.15, "{}", c.angle());
    }
    #[test]
    fn held_down_it_goes_round() {
        let mut c = Car { at: vec2(-10., ROAD.0), ..Default::default() };
        let (_, round) = run(&mut c, Keys { right: true, ..UP }, 5.);
        assert!(round < -std::f32::consts::TAU, "{round}");
    }
    #[test]
    fn goes_backwards_and_whips_round() {
        let mut c = Car { at: vec2(5., ROAD.0), v: Vec2::ZERO, ..Default::default() };
        run(&mut c, Keys { down: true, ..Default::default() }, 2.);
        assert!(c.v.dot(c.nose()) < -5., "{:?}", c.v);
        run(&mut c, Keys { left: true, ..UP }, 1.6);
        assert!(c.v.dot(c.nose()) > 0., "{:?} {:?}", c.v, c.nose());
    }
    #[test]
    fn whatever_is_pressed_it_stays_there() {
        let mut c = Car::default();
        let mut r = 7u32;
        for _ in 0..400 {
            r = r.wrapping_mul(1664525).wrapping_add(1013904223);
            let b = r >> 20;
            run(&mut c, Keys { up: b & 3 != 0, down: b & 28 == 28, left: b & 32 != 0, right: b & 64 != 0 }, 0.1 + (b & 7) as f32 * 0.12);
        }
    }
    #[test]
    fn the_show_goes_on() {
        let (mut c, mut s, mut due, mut round) = (Car::default(), Show::default(), 0f32, 0f32);
        let (mut left, mut right) = (false, false);
        for i in 0..60 * 90 {
            due -= 1. / 60.;
            let beat = due <= 0.;
            if beat {
                due += 60. / 104.;
            }
            s.drive(&mut c, beat, if i % 1800 < 900 { 0.1 } else { 0.9 }, 1. / 60.);
            round += c.turn.abs() / 60.;
            left |= c.at.x < -8.;
            right |= c.at.x > 8.;
            assert!((c.at.y - ROAD.0).abs() < ROAD.1 + 0.6, "off the road at {:?}", c.at);
        }
        assert!(left && right && round > 30., "{round}");
    }
}
