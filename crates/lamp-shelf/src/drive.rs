//! Driving for the "drift" visual: a pickup truck on a wide desert road. By itself it always slides and never goes wrong;
//! with somebody at the wheel it's just tyres, weight and power, and it can go wrong.
//! x runs along the road, y away from the one who's filming (he stands at 0, 0), z up. Metres, seconds, radians.
use glam::{vec2, Vec2};

pub const ROAD: (f32, f32) = (43.0, 9.5); // middle and half its width
const END: f32 = 60.0;
/// As far as anyone gets: along the road both ways, and towards and away from the phone. People stand at 62.
const EDGE: (f32, f32, f32) = (160., 12., 55.5);
/// From the middle of the car to the axles, half the track, wheel radius.
pub const AXLE: f32 = 1.537;
pub const TRACK: f32 = 0.80;
pub const WHEEL: f32 = 0.392;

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
    /// how hard it pulls, in g, and how much faster the rear wheels turn than the road goes by
    pull: f32,
    spin: f32,
    turning_back: f32,
    bump: f32,
    /// how close it is to going over: at 1 it does
    tip: f32,
    /// it went over
    pub tumble: Option<Tumble>,
}
/// The truck on its way over and over: a box seen from behind, thrown sideways, that lands on whatever corner comes first.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tumble {
    pub roll: f32,
    spin: f32,
    /// how high its middle is, over where it is on four wheels
    pub up: f32,
    rise: f32,
    /// how fast it goes to its left
    side: f32,
    pub pitch: f32,
    dip: f32,
    pub age: f32,
    /// how hard it just hit the road, m/s
    pub hit: f32,
}
impl Tumble {
    /// Its outline from behind, from the middle: tyres, sides, roof.
    const EDGE: [(f32, f32); 8] = [(-0.86, -0.62), (0.86, -0.62), (-0.97, -0.05), (0.97, -0.05), (-0.95, 0.46), (0.95, 0.46), (-0.72, 1.14), (0.72, 1.14)];
    /// Middle over the road when it stands.
    const HIGH: f32 = 0.62;
    fn new(side: f32) -> Self {
        let w = if side > 0. { -1. } else { 1. };
        Self { spin: w * (3.0 + 0.07 * side.abs()), rise: 2.0 + 0.05 * side.abs(), side: side * 0.72, dip: 0.35, ..Default::default() }
    }
    fn step(&mut self, dt: f32) {
        const ROUND: f32 = 0.62; // how hard it is to turn, squared metres
        self.age += dt;
        self.hit *= (-dt * 9.).exp();
        let n = (dt / 0.0008).ceil().max(1.) as usize;
        let h = dt / n as f32;
        for _ in 0..n {
            let (s, c) = self.roll.sin_cos();
            let (mut fy, mut fz, mut turn, mut down) = (0f32, -9.8f32, 0f32, 0);
            for (y, z) in Self::EDGE {
                let (y, z) = (y * c - z * s, y * s + z * c);
                let deep = -(self.up + Self::HIGH + z);
                if deep > 0. {
                    let (vy, vz) = (self.side - self.spin * z, self.rise + self.spin * y);
                    self.hit = self.hit.max(-vz);
                    let push = if vz < 0. { deep * 900. - vz * 16. } else { deep * 210. };
                    let rub = -0.72 * push * (vy / 0.35).clamp(-1., 1.);
                    fy += rub;
                    fz += push;
                    turn += y * push - z * rub;
                    down += 1;
                }
            }
            self.side += fy * h;
            self.rise += fz * h;
            self.spin += turn / ROUND * h;
            if down > 1 {
                let tired = if self.spin.abs() < 1.6 && self.side.abs() < 1.5 { 9. } else { 0. };
                self.spin *= 1. - (3.0 + tired) * h;
                self.side *= 1. - tired * h;
            }
            self.roll += self.spin * h;
            self.up += self.rise * h;
        }
        // the nose dips and comes up again, less every time
        self.dip += (-self.pitch * 26. - self.dip * 2.2) * dt;
        self.pitch += self.dip * dt;
    }
    /// It lies still.
    pub fn still(&self) -> bool {
        self.age > 1. && self.spin.abs() < 0.6 && self.rise.abs() < 0.5 && self.side.abs() < 0.8
    }
}
impl Default for Car {
    fn default() -> Self {
        Self { at: vec2(-30., ROAD.0 + 0.5), yaw: 0.1, v: vec2(9., 0.), turn: 0., steer: 0., rolled: [0.; 2], rub: 0., sit: [0.; 3], sit_v: [0.; 3], pull: 0., spin: 0., turning_back: 0., bump: 0., tip: 0., tumble: None }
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
    /// A knock from its own engine.
    pub fn kick(&mut self, how: f32) {
        self.sit_v[0] += 0.10 * how;
        self.sit_v[2] -= 0.22 * how;
    }
    /// Over it goes, sideways the way it slides.
    pub fn flip(&mut self) {
        if self.tumble.is_none() {
            let side = self.v.dot(self.nose().perp());
            self.tumble = Some(Tumble::new(if side.abs() < 4. { 4. * if side < 0. { -1. } else { 1. } } else { side }));
        }
    }
    /// Nobody drives a car that lies on its roof.
    fn roll_on(&mut self, dt: f32) -> bool {
        let Some(mut t) = self.tumble else { return false };
        let (h, l) = (self.nose(), self.nose().perp());
        let was = t.hit;
        t.step(dt);
        let mut u = self.v.dot(h);
        if t.hit > 0.4 {
            u -= u.signum() * (5.5 * dt).min(u.abs());
            self.turn *= (-dt * 2.6).exp();
        }
        if t.hit > was + 0.8 {
            t.dip += 0.10 * t.hit * if t.roll.sin() > 0. { 1. } else { -1. };
            self.turn += 0.05 * t.hit * t.spin.signum();
        }
        self.v = h * u + l * t.side;
        self.yaw = wrap(self.yaw + self.turn * dt);
        self.at += self.v * dt;
        self.at = vec2(self.at.x.clamp(-EDGE.0, EDGE.0), self.at.y.clamp(EDGE.1, EDGE.2));
        self.rolled[1] += self.spin.max(6.) * (-t.age * 0.7).exp() / WHEEL * dt;
        self.rolled[0] += u * (-t.age * 0.8).exp() / WHEEL * dt;
        self.rub = 0.;
        self.tumble = Some(t);
        true
    }
    /// One step with somebody at the wheel.
    pub fn drive(&mut self, k: Keys, dt: f32) {
        let n = (dt * 480.).ceil().max(1.) as usize;
        self.turning_back = 0.;
        if self.roll_on(dt) {
            return;
        }
        for _ in 0..n {
            self.feel(k, dt / n as f32);
        }
    }
    /// Two axles, what the tyres can hold, and nothing that helps, except that the front wheels follow the slide a bit
    /// when they're let go, like real ones do.
    fn feel(&mut self, k: Keys, dt: f32) {
        const M: f32 = 1850.;
        const TURNS: f32 = 3700.;
        let h = self.nose();
        let l = h.perp();
        let (u, side) = (self.v.dot(h), self.v.dot(l));
        let speed = self.v.length();
        let sand = smooth(-0.3, 1.2, (self.at.y - ROAD.0).abs() - ROAD.1);
        // the wheel: hands take a moment, and turn less when it's fast
        let s = k.left as i32 as f32 - k.right as i32 as f32;
        let goes = if u > 1.5 { (side + self.turn * AXLE).atan2(u) } else { 0. };
        let most = 0.62 - 0.22 * smooth(9., 24., u);
        let want = if s == 0. { goes.clamp(-0.55, 0.55) * 0.85 } else { s * most + goes.clamp(-0.55, 0.55) * 0.52 };
        let hands = if s == 0. { 6.5 } else { 5.0 };
        self.steer += (want.clamp(-0.68, 0.68) - self.steer).clamp(-hands * dt, hands * dt);
        // how the weight sits: back when it pulls, forward when it brakes
        let shift = (self.pull * 0.24).clamp(-0.22, 0.22);
        let (front, rear) = (M * 9.8 * (0.5 - shift * 0.5), M * 9.8 * (0.5 + shift * 0.5));
        let (hold_f, hold_r) = (1.06 - 0.30 * sand, 0.86 - 0.24 * sand);
        // the engine, only on the rear wheels, and brakes that lock them first
        let (mut push, mut front_brake): (f32, f32);
        front_brake = 0.;
        let mut locked = false;
        if k.down {
            if u > 1.0 {
                push = -hold_r * rear;
                front_brake = 0.38 * hold_f * front;
                locked = true;
            } else {
                push = -5200. * (1. - (-u / 9.).clamp(0., 1.).powi(2));
            }
        } else if k.up {
            push = 18_500. * (1. - (u / 43.).clamp(0., 1.).powf(1.8));
            if u < -0.5 {
                push = 9_000.;
            }
        } else {
            push = -1100. * (u / 1.5).clamp(-1., 1.);
        }
        let grip = hold_r * rear;
        let ask = (push.abs() / grip).min(1.6);
        // spinning or locked wheels hold little sideways
        let left = if locked { 0.30 } else { (1. - (ask * 0.90).min(0.985).powi(2)).sqrt().max(0.36) };
        let along = push.clamp(-grip, grip) * if ask > 1. { 0.94 } else { 1. };
        // sideways: up to a point the harder they're pushed the more they hold, then less
        let slip = |v: f32, over: f32| (v / over.max(1.8)).atan();
        let bite = |a: f32| (1.36 * (7.5 * a).atan()).sin();
        let (fs, fc) = self.steer.sin_cos();
        let (fu, fside) = (u * fc + (side + self.turn * AXLE) * fs, -u * fs + (side + self.turn * AXLE) * fc);
        let ff = -hold_f * front * bite(slip(fside, fu.abs())) * (fside.abs() / 0.25).min(1.);
        let rside = side - self.turn * AXLE;
        let fr = -grip * left * bite(slip(rside, u.abs())) * (rside.abs() / 0.25).min(1.);
        let fb = -front_brake * (fu / 0.5).clamp(-1., 1.);
        let fx = along + fb * fc - ff * fs - (0.40 + 0.5 * sand) * u.abs() * u - (190. + 520. * sand) * (u / 0.5).clamp(-1., 1.);
        let fy = fr + ff * fc + fb * fs - 380. * sand * side;
        let mut a = (h * fx + l * fy) / M;
        self.pull += (fx / M / 9.8 - self.pull) * (dt * 7.).min(1.);
        // deep sand at the end of the world: it only bites when there's no other way to stop
        for (to, out, v) in [(vec2(1., 0.), EDGE.0 - self.at.x, self.v.x), (vec2(-1., 0.), EDGE.0 + self.at.x, -self.v.x), (vec2(0., 1.), EDGE.2 - self.at.y, self.v.y), (vec2(0., -1.), self.at.y - EDGE.1, -self.v.y)] {
            if v > 0. {
                let need = v * v / (2. * out.max(0.25));
                if need > 11. {
                    a -= to * need.min(90.);
                }
            }
            if out < 0. {
                a -= to * -out * 6.;
            }
        }
        // sideways, fast and for too long: the tyres dig in and it goes over. In the sand they dig in sooner
        let hard = smooth(8.0, 13.5, side.abs()) * smooth(0.55, 1.05, self.angle().abs());
        self.tip = (self.tip + (hard * (0.95 + 2.0 * sand) - 0.38) * dt).max(0.);
        if self.tip > 1. {
            self.tip = 0.;
            self.flip();
        }
        self.turn += ((ff * fc + fb * fs) * AXLE - fr * AXLE) / TURNS * dt;
        self.turn -= self.turn * (0.60 + 1.2 * sand) * dt;
        self.yaw = wrap(self.yaw + self.turn * dt);
        self.v += a * dt;
        self.at += self.v * dt;
        // parked is parked
        if speed < 0.25 && !k.up && !k.down {
            self.v *= 1. - 6. * dt;
            self.turn *= 1. - 6. * dt;
        }
        self.rolled[0] += fu / WHEEL * dt;
        let spin = if locked { -u } else if ask > 0.95 && k.up { (4. + 11. * (ask - 0.95).min(0.6)) * (1. - 0.4 * smooth(10., 26., u)) } else { 0. };
        self.spin += (spin - self.spin) * (dt * 12.).min(1.);
        self.rolled[1] += (u + self.spin) / WHEEL * dt;
        let rub = (rside * rside + (self.spin * 0.75).powi(2)).sqrt() * smooth(0.8, 3.0, rside.abs() + self.spin.abs() * 0.30);
        self.rub += (rub - self.rub) * (dt * 14.).min(1.);
        let off = (self.at.y - ROAD.0).abs();
        self.springs(a.dot(l), fx / M, off > ROAD.1, speed, dt);
    }
    /// The body on its springs: high and soft. It leans out of the turn, sits down when it pulls, and takes a while to calm down.
    fn springs(&mut self, side: f32, along: f32, rough: bool, speed: f32, dt: f32) {
        self.bump += speed * dt;
        let b = self.bump;
        let road = 0.009 * smooth(1., 12., speed) * ((b * 1.3).sin() + 0.7 * (b * 3.1 + 1.).sin() + 0.5 * (b * 7.1).sin()) + if rough { 0.030 * smooth(0.5, 6., speed) * ((b * 2.3).sin() + 0.6 * (b * 5.3).sin()) } else { 0. };
        let rest = [road, (side * 0.0125).clamp(-0.088, 0.088) + 0.35 * road * (b * 2.7).sin(), (along * 0.0068).clamp(-0.050, 0.050)];
        for k in 0..3 {
            let (f, damp) = [(8.6, 0.24), (7.2, 0.25), (7.8, 0.27)][k];
            self.sit_v[k] += ((rest[k] - self.sit[k]) * f * f - 2. * damp * f * self.sit_v[k]) * dt;
            self.sit[k] = (self.sit[k] + self.sit_v[k] * dt).clamp(-0.12, 0.12);
        }
    }
    fn step(&mut self, mut w: Want, dt: f32) {
        if self.roll_on(dt) {
            return;
        }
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
        a.y -= off.signum() * (off.abs() - 3.6).max(0.) * 1.9;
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
        self.turn += ((target.clamp(-4.0, 4.0) * slow - self.turn) * 5.6).clamp(-10., 10.) * dt;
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
        self.springs(a.dot(l), along * 0.65 + a.dot(h) * 0.24, off.abs() > ROAD.1, speed, dt);
    }
}

/// Drives by itself while nobody touches the keys: swings from side to side with the song, and goes round when it's loud.
#[derive(Clone, Debug, Default)]
pub struct Show {
    beats: i32,
    way: f32,
    round: f32,
    /// the same, but nobody turns a wheel from one side to the other at once
    lean: [f32; 2],
    gas: f32,
    into: f32,
}
impl Show {
    /// `beat`: one just landed. `wild`: 0..1.
    pub fn drive(&mut self, car: &mut Car, beat: bool, wild: f32, dt: f32) {
        if beat {
            self.beats += 1;
            if self.beats % 8 == 0 {
                self.way = if self.way > 0. { -1. } else { 1. };
                // now and then all the way round, while there's room for it
                if wild > 0.55 && self.beats % 16 == 0 && car.at.x.abs() < 44. {
                    self.round = 0.95 * std::f32::consts::TAU;
                }
            }
        }
        if self.way == 0. {
            self.way = 1.;
        }
        let f = |k: f32| 1. - (-dt * k).exp();
        self.lean[0] += (self.way * (0.42 + 0.45 * wild) - self.lean[0]) * f(3.4);
        self.lean[1] += (self.lean[0] - self.lean[1]) * f(3.4);
        self.gas += (0.62 + 0.38 * wild - self.gas) * f(2.);
        self.into += ((self.round > 0.) as u8 as f32 - self.into) * f(4.);
        let round = if self.round > 0. { self.way * (0.25 + 0.75 * self.into) } else { 0. };
        self.round -= car.turn.abs() * dt;
        let w = Want { angle: self.lean[1], gas: self.gas, round, back: false };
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
            assert!(car.at.y > EDGE.1 - 2. && car.at.y < EDGE.2 + 1.5, "near people at {:?}", car.at);
            assert!(car.at.x.abs() < EDGE.0 + 2., "gone: {:?}", car.at);
            assert!(car.sit.iter().all(|s| s.abs() <= 0.12) && car.v.is_finite(), "{car:?}");
            if car.tumble.is_some_and(|t| t.age > 3.) {
                *car = Car::default();
            }
        }
        (most, round)
    }
    const UP: Keys = Keys { up: true, down: false, left: false, right: false };
    fn fresh(x: f32, v: f32) -> Car {
        Car { at: vec2(x, ROAD.0), yaw: 0., v: vec2(v, 0.), ..Default::default() }
    }
    #[test]
    fn goes_straight_and_turns_without_gas() {
        let mut c = fresh(-45., 0.);
        run(&mut c, UP, 3.);
        assert!(c.v.x > 12. && c.v.x < 30. && c.at.y.abs_diff_eq(ROAD.0, 0.1), "{:?} {:?}", c.v, c.at);
        let mut c = fresh(-30., 11.);
        let (most, round) = run(&mut c, Keys { left: true, ..Default::default() }, 1.2);
        assert!(round > 0.35 && most < 0.5, "{round} {most}");
    }
    trait Near {
        fn abs_diff_eq(self, o: f32, by: f32) -> bool;
    }
    impl Near for f32 {
        fn abs_diff_eq(self, o: f32, by: f32) -> bool {
            (self - o).abs() < by
        }
    }
    #[test]
    fn gas_in_a_turn_slides_and_held_it_spins() {
        let mut c = fresh(-20., 12.);
        let (most, round) = run(&mut c, Keys { left: true, ..UP }, 1.0);
        assert!(most > 0.35, "{most} {round}");
        let mut c = fresh(-10., 6.);
        let (_, round) = run(&mut c, Keys { right: true, ..UP }, 6.);
        assert!(round < -5.5, "{round}");
    }
    /// Somebody who's all right at it: steers into the slide a moment late, and lets off when it's too much.
    #[test]
    fn can_be_held_by_hand() {
        let (mut good, mut worst, mut all) = (0, 0f32, 0);
        for (way, late) in [(1., 6), (-1., 6), (1., 9), (-1., 9)] {
            let mut c = fresh(-34. * way, 11. * way);
            c.yaw = if way > 0. { 0. } else { std::f32::consts::PI };
            c.at.y = ROAD.0 - 5.;
            let mut seen = std::collections::VecDeque::new();
            let was = good;
            for i in 0..60 * 4 {
                seen.push_back((c.angle(), c.turn));
                let (a, r) = if seen.len() > late { seen.pop_front().unwrap() } else { (0., 0.) };
                // turn in, then keep the nose about 35 degrees off
                let k = if i < 24 { Keys { left: true, ..UP } } else { let e = a + r * 0.28 - 0.60; Keys { up: a.abs() < 0.95, down: false, left: e < -0.12, right: e > 0.12 } };
                run(&mut c, k, 1. / 60.);
                if i > 50 {
                    all += 1;
                    good += (c.angle().abs() > 0.22 && c.angle().abs() < 1.35 && c.v.length() > 4.) as i32;
                    worst = worst.max(c.angle().abs());
                }
            }
            println!("  {way} {late}: {} of 189, ends at {:?} {:.1} m/s", good - was, c.at, c.v.length());
        }
        println!("sliding, under control: {:.0}% of the time, at most {:.0} degrees", 100. * good as f32 / all as f32, worst.to_degrees());
        assert!(good as f32 > 0.70 * all as f32, "{good} of {all}, {worst}");
    }
    /// Too hard for too long and it's on its roof or its side, whichever way it went; a good drift isn't.
    #[test]
    fn it_goes_over_and_comes_to_rest() {
        for (way, sand) in [(1., false), (-1., false), (1., true)] {
            let mut c = fresh(-60., 0.);
            c.at.y = if sand { 25. } else { ROAD.0 };
            c.v = vec2(24., 0.);
            c.yaw = 1.25 * way;
            let mut flew = 0f32;
            let mut after = 0.;
            for _ in 0..60 * 8 {
                if c.tumble.is_none() {
                    c.v = Vec2::from_angle(c.v.to_angle()) * 22.;
                    c.yaw = c.v.to_angle() + 1.25 * way;
                    after += 1. / 60.;
                }
                c.drive(UP, 1. / 60.);
                if let Some(t) = c.tumble {
                    flew = flew.max(t.up);
                }
            }
            let t = c.tumble.expect("still on its wheels");
            println!("over after {after:.1} s, turned {:.0} degrees, {flew:.1} m up, still {}", t.roll.to_degrees(), t.still());
            assert!(t.still() && t.roll.abs() > 1.2 && t.roll.abs() < 26. && flew > 0.3 && flew < 4. && t.up > -0.4 && t.up < 1.2, "{t:?}");
            assert!((t.roll > 0.) == (way > 0.) || t.roll.abs() > 1.2);
        }
    }
    #[test]
    fn brakes_then_goes_backwards() {
        let mut c = fresh(0., 12.);
        run(&mut c, Keys { down: true, ..Default::default() }, 5.);
        assert!(c.v.x < -3., "{:?}", c.v);
        run(&mut c, Keys::default(), 8.);
        assert!(c.v.length() < 0.8, "{:?}", c.v);
    }
    #[test]
    fn whatever_is_pressed_it_stays_there() {
        let mut c = Car::default();
        let mut r = 7u32;
        for _ in 0..600 {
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
            left |= c.at.x < -14.;
            right |= c.at.x > 14.;
            assert!((c.at.y - ROAD.0).abs() < ROAD.1 + 0.8, "off the road at {:?}", c.at);
        }
        assert!(left && right && round > 30., "{round}");
    }
}
