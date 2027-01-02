//! What a handful of lamps can do together. Every move is a plain function of where the music is: the same moment of the
//! same song always looks the same, wherever you jump to. A hit is over before the next one comes: that's what makes a
//! room dark in between, and only a dark room can flash.

use crate::place::{Lamp, Place};
use std::f32::consts::TAU;

/// Where the music is, for a move.
#[derive(Clone, Copy)]
pub struct Cue<'a> {
    pub place: &'a Place,
    /// 64.5 is halfway through the first beat of a bar
    pub beat: f32,
    /// how big it is, 0..1
    pub e: f32,
    /// how long a hit glows, in beats
    pub fade: f32,
    /// beats to the drop, while it builds up to one
    pub left: Option<f32>,
    /// beats since the last one
    pub since: f32,
    /// somebody sings, 0..1
    pub voice: f32,
    /// a word just started, 1 .. 0
    pub word: f32,
    /// how much hiss there is, 1 is normal
    pub high: f32,
    /// seconds, for what doesn't follow the beat
    pub t: f32,
    pub seed: u64,
}
/// What one lamp does: how bright, 0..1, and in which of the part's colours (0 the main one, 1 the other, 2 the one that
/// stands out).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dab {
    pub lev: f32,
    pub col: f32,
}
pub type Do = fn(&Cue, &Lamp) -> Dab;

#[derive(Clone, Copy)]
pub struct Move {
    pub name: &'static str,
    pub go: Do,
    /// it glides: colours run into each other instead of jumping
    pub soft: bool,
}

/// A number 0..1 that's always the same for the same three.
pub fn dice(seed: u64, a: i64, b: i64) -> f32 {
    let mut h = seed ^ (a as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ (b as u64).wrapping_mul(0xc2b2ae3d27d4eb4f);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((h ^ (h >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}
/// Beats since something that happens every `every` beats, `at` beats after the bar starts.
fn age(c: &Cue, every: f32, at: f32) -> f32 {
    (c.beat - at).rem_euclid(every)
}
/// How much is left of a hit after `age` beats: all of it at once, and nothing after `len`.
pub fn hit(age: f32, len: f32) -> f32 {
    if age < 0. { 0. } else { (1. - age / len.max(0.05)).max(0.).powf(1.5) }
}
fn dab(lev: f32, col: f32) -> Dab {
    Dab { lev: lev.clamp(0., 1.), col }
}
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn middle(l: &Lamp) -> bool {
    !l.spot.strip && l.r < 0.36
}
/// How many lamps go around the middle.
fn outer(p: &Place) -> usize {
    p.lamps.iter().filter(|l| !l.spot.strip && !middle(l)).count().max(1)
}
/// A light that runs around the strip: `head` is where it is, 0..1, `tail` how long it is.
fn comet(l: &Lamp, head: f32, tail: f32) -> f32 {
    let d = (head - l.turn).rem_euclid(1.);
    (1. - d / tail).max(0.).powf(1.4)
}

/// The dice counts the beats: one, two, three, four. The last bar of four goes up to five.
fn count(c: &Cue, l: &Lamp) -> Dab {
    let (bar, b) = ((c.beat / 4.).floor() as i64, age(c, 4., 0.));
    let k = b as u8 + 1 + (bar.rem_euclid(4) == 3) as u8;
    let on = c.place.face(l, k, bar % 2 != 0);
    dab(if on { hit(b.fract(), c.fade) * if l.spot.strip { 0.55 } else { 1. } } else { 0. }, if middle(l) { 2. } else { (bar.rem_euclid(2)) as f32 })
}
/// It's rolled: faces tumble past, and one stays up on the last beat.
fn roll(c: &Cue, l: &Lamp) -> Dab {
    let (bar, b) = ((c.beat / 4.).floor() as i64, age(c, 4., 0.));
    let step = if b < 2. { (b * 2.).floor() } else if b < 3. { 4. } else { 5. };
    let from = if step < 4. { step / 2. } else { step - 2. };
    let k = 1 + (dice(c.seed, bar, step as i64) * if step == 5. { 5.99 } else { 5. }) as u8;
    let len = if step < 4. { 0.42 } else { c.fade };
    let on = c.place.face(l, k, dice(c.seed, bar, step as i64 + 50) > 0.5);
    dab(if on { hit(b - from, len) * if step == 5. { 1. } else { 0.7 } * if l.spot.strip { 0.55 } else { 1. } } else { 0. }, if step == 5. { 2. } else { step % 2. })
}
/// Around the corners, one after the other, and the middle on the one.
fn round(c: &Cue, l: &Lamp) -> Dab {
    let rate = if c.e > 0.74 { 2. } else { 1. };
    let back = (c.beat / 16.).floor() as i64 % 2 != 0;
    let n = outer(c.place);
    if l.spot.strip {
        let h = c.beat * rate / n as f32;
        return dab(comet(&Lamp { turn: if back { 1. - l.turn } else { l.turn }, ..*l }, h, 0.38) * 0.6, 1.);
    }
    if middle(l) {
        return dab(hit(age(c, 4., 0.), c.fade * 1.2) * 0.85, 2.);
    }
    let s = c.beat * rate;
    let at = if back { n - 1 - l.nth % n } else { l.nth % n };
    let d = (s - at as f32).rem_euclid(n as f32) / rate;
    dab(hit(d, c.fade.min(0.95)), (s.floor() as i64).rem_euclid(2 * n as i64).div_euclid(n as i64) as f32)
}
/// One diagonal, then the other; the middle on two and four.
fn cross(c: &Cue, l: &Lamp) -> Dab {
    let (n, h) = (c.beat.floor() as i64, hit(age(c, 1., 0.), c.fade));
    let odd = n.rem_euclid(2) == 1;
    if l.spot.strip {
        return dab(if ((l.turn * 4.) as i64 % 2 == 1) == odd { h * 0.5 } else { 0. }, odd as i32 as f32);
    }
    if middle(l) {
        return dab(if odd { h * 0.75 } else { 0. }, 2.);
    }
    dab(if (l.nth % 2 == 1) == odd { h } else { 0. }, odd as i32 as f32)
}
/// Out of the middle to the edges.
fn ripple(c: &Cue, l: &Lamp) -> Dab {
    let every = if c.e < 0.45 { 2. } else { 1. };
    let far = l.r * 0.46 * every;
    dab(hit(age(c, every, 0.) - far, c.fade * 0.95) * if l.spot.strip { 0.6 } else { 1. - 0.15 * l.r }, if l.spot.strip { 1. } else if middle(l) { 2. } else { 0. })
}
/// From the edges into the middle.
fn inward(c: &Cue, l: &Lamp) -> Dab {
    let every = if c.e < 0.45 { 2. } else { 1. };
    dab(hit(age(c, every, 0.) - (1.25 - l.r) * 0.42 * every, c.fade) * if l.spot.strip { 0.6 } else { 1. }, if middle(l) { 2. } else { (1. - l.r).round() })
}
/// A wave across the room, from another side every bar.
fn sweep(c: &Cue, l: &Lamp) -> Dab {
    let every = if c.e > 0.7 { 1. } else { 2. };
    let (sin, cos) = ((c.beat / 4.).floor() * 0.25 * TAU + 0.12 * TAU + (dice(c.seed, 0, 0) * 4.).floor() * TAU / 4.).sin_cos();
    let p = (l.spot.x * cos + l.spot.y * sin) / 1.41;
    dab(hit(age(c, every, 0.) - (p + 1.) / 2. * 0.62 * every, c.fade) * if l.spot.strip { 0.6 } else { 1. }, if p > 0.2 { 1. } else { 0. })
}
/// Left, right, far, near.
fn sides(c: &Cue, l: &Lamp) -> Dab {
    let n = (c.beat.floor() as i64).rem_euclid(4);
    let on = match n { 0 => l.spot.x < -0.2, 1 => l.spot.x > 0.2, 2 => l.spot.y < -0.2, _ => l.spot.y > 0.2 };
    let h = hit(age(c, 1., 0.), c.fade);
    dab(if on { h * if l.spot.strip { 0.6 } else { 1. } } else if middle(l) { h * 0.4 } else { 0. }, if middle(l) { 2. } else { (n % 2) as f32 })
}
/// It beats: twice, close together, and waits.
fn heart(c: &Cue, l: &Lamp) -> Dab {
    let b = age(c, 2., 0.);
    let h = hit(b, 0.55).max(0.72 * hit(b - 0.36, 0.95));
    dab(if middle(l) || c.place.spots < 3 { h * 0.95 } else if l.spot.strip { hit(b - 0.45, 1.1) * 0.3 } else { hit(b - 0.12, 0.8) * 0.28 }, if middle(l) { 0. } else { 1. })
}
/// Slow light going around.
fn tide(c: &Cue, l: &Lamp) -> Dab {
    let k = c.beat / 16.;
    let w = 0.5 + 0.5 * ((if middle(l) { k * 1.5 } else { l.turn - k }) * TAU).cos();
    dab(0.10 + 0.62 * smooth(w) * if l.spot.strip { 0.7 } else { 1. }, l.turn * 1.2 + c.beat / 24.)
}
/// Five candles in a draught.
fn candle(c: &Cue, l: &Lamp) -> Dab {
    let id = l.spot.id as i64;
    let n = |hz: f32, k: i64| { let x = c.t * hz + dice(9, id, k) * 50.; let (a, f) = (x.floor() as i64, smooth(x.fract())); let g = |i: i64| dice(77 + k as u64, id, i); g(a) * (1. - f) + g(a + 1) * f };
    let v = 0.30 + 0.34 * n(0.9, 1) + 0.16 * n(4.5, 2) - 0.12 * smooth(n(2.1, 3) * 3. - 2.);
    dab(v * if l.spot.strip { 0.45 } else { 1. }, 0.7 * n(0.4, 4))
}
/// Drops falling here and there.
fn rain(c: &Cue, l: &Lamp) -> Dab {
    let id = l.spot.id as i64;
    let p = 0.10 + 0.20 * c.e + 0.06 * c.high.min(2.);
    let one = |k: f32| { let n = (c.beat * 2.).floor() - k; if dice(c.seed, id, n as i64) < p { hit(c.beat - n / 2., 1.15) } else { 0. } };
    dab((one(0.).max(one(1.)).max(one(2.))) * if l.spot.strip { 0.5 } else { 0.85 }, (dice(c.seed ^ 5, id, (c.beat * 2.).floor() as i64) * 2.).floor())
}
/// One lamp for the one who sings. The rest of the room can barely be seen.
fn lone(c: &Cue, l: &Lamp) -> Dab {
    let me = middle(l) || c.place.lamps.iter().all(|l| !middle(l)) && l.nth == 0 && !l.spot.strip;
    let b = hit(age(c, 1., 0.), 0.9);
    if me { dab(0.18 + 0.32 * c.voice + 0.26 * c.word + 0.08 * b, 0.) } else { dab((0.05 + 0.05 * (0.5 + 0.5 * ((l.turn + c.beat / 16.) * TAU).cos())) * (0.6 + c.e), 1.) }
}
/// From one lamp to another, never in a hurry.
fn wander(c: &Cue, l: &Lamp) -> Dab {
    let every = if c.e > 0.5 { 1. } else { 2. };
    let n = (c.beat / every).floor() as i64;
    let k = c.place.spots.max(1) as i64;
    // never the same one twice
    let on = |n: i64| { let a = (dice(c.seed, n, 0) * k as f32) as i64; let b = (dice(c.seed, n - 1, 0) * k as f32) as i64; if a == b { (a + 1) % k } else { a } };
    let f = (c.beat / every).rem_euclid(1.);
    let me = |n: i64| (!l.spot.strip && l.nth as i64 == on(n)) as i32 as f32;
    let lev = me(n) * smooth(f * 3.) + me(n - 1) * (1. - smooth(f * 1.6));
    dab(if l.spot.strip { 0.06 } else { lev * (0.6 + 0.25 * c.e) }, (n.rem_euclid(3) == 2) as i32 as f32 + l.spot.strip as i32 as f32)
}
/// Everything on the one. Then the dark.
fn slam(c: &Cue, l: &Lamp) -> Dab {
    let one = hit(age(c, 4., 0.), c.fade * 1.25);
    let two = if c.e > 0.6 { 0.8 * hit(age(c, 4., 2.5), c.fade) } else { 0. };
    let tick = if middle(l) { 0.45 * hit(age(c, 2., 1.), c.fade * 0.8) } else { 0. };
    dab(one.max(two).max(tick) * if l.spot.strip { 0.65 } else { 1. }, if tick > one.max(two) { 2. } else if two > one { 1. } else { 0. })
}
/// All of it, then once around as fast as it goes.
fn burst(c: &Cue, l: &Lamp) -> Dab {
    let b = age(c, 2., 0.);
    let n = outer(c.place);
    if l.spot.strip {
        return dab((hit(b, c.fade) * 0.6).max(if b >= 1. { comet(l, b - 1., 0.3) * 0.7 } else { 0. }), 1.);
    }
    if b < 1. {
        return dab(hit(b, c.fade.max(0.5)), if middle(l) { 2. } else { 0. });
    }
    if middle(l) {
        return dab(0., 2.);
    }
    dab(hit(b - 1. - (l.nth % n) as f32 / n as f32, 0.36), 1.)
}
/// Dum, tak, dum-tak-tak: how it goes in the Gulf.
fn swing(c: &Cue, l: &Lamp) -> Dab {
    let b = age(c, 2., 0.);
    let len = c.fade.min(0.62);
    let (a, z) = (hit(b, len), hit(b - 1., len));
    let tak = (0.65 * hit(b - 0.667, 0.3)).max(0.8 * hit(b - 1.333, 0.3)).max(0.6 * hit(b - 1.667, 0.3));
    if middle(l) {
        return dab(tak, 2.);
    }
    if l.spot.strip {
        return dab(comet(l, c.beat / 4., 0.5) * 0.5 + 0.15 * tak, 1.);
    }
    dab(if l.nth % 2 == 0 { a } else { z }, (l.nth % 2) as f32)
}
/// The whole room breathes, the corners after the middle.
fn swell(c: &Cue, l: &Lamp) -> Dab {
    let x = (c.beat - l.r * 1.2) / 8.;
    dab(0.16 + 0.62 * smooth(0.5 - 0.5 * (x * TAU).cos()) * if l.spot.strip { 0.6 } else { 1. }, (c.beat / 16.) + l.r * 0.8)
}
/// Mostly dark, and now and then something glints.
fn stars(c: &Cue, l: &Lamp) -> Dab {
    let id = l.spot.id as i64;
    let one = |k: i64| { let n = (c.t * 3.2).floor() as i64 - k; if dice(c.seed ^ 3, id, n) < 0.16 { hit((c.t * 3.2 - n as f32) / 2.4, 1.) } else { 0. } };
    dab(0.05 + 0.75 * one(0).max(one(1)).max(one(2)), dice(c.seed, id, 3) * 1.4)
}
/// Hands on the strings: every lamp shakes by itself, all of them on the beat.
fn quake(c: &Cue, l: &Lamp) -> Dab {
    let n = (c.beat * 2.).floor() as i64;
    let k = dice(c.seed, l.spot.id as i64, n);
    let one = hit(age(c, 1., 0.), c.fade);
    let half = if k > 0.55 { 0.6 * hit(age(c, 1., 0.5), 0.42) } else { 0. };
    dab((one * (0.35 + 0.65 * k)).max(half) * if l.spot.strip { 0.6 } else { 1. }, if k > 0.8 { 2. } else { (n.div_euclid(2) % 2) as f32 })
}
/// On the way to the drop: around, faster and faster, the strip filling up, then the dice counts it in, and a breath of
/// nothing before it lands.
fn climb(c: &Cue, l: &Lamp) -> Dab {
    let left = c.left.unwrap_or(16.);
    if left < 0.55 {
        return dab(0., 0.);
    }
    let up = 1. - (left / 16.).min(1.);
    if left <= 4.02 {
        let k = (5. - left.ceil().max(1.)) as u8;
        let b = (-left).rem_euclid(1.);
        return dab(if c.place.face(l, k, false) { hit(b, 0.8) * (0.55 + 0.1 * k as f32) * if l.spot.strip { 0.7 } else { 1. } } else { 0. }, if middle(l) { 2. } else { 0. });
    }
    let rate = if left > 12. { 1. } else if left > 8. { 2. } else { 4. };
    let n = outer(c.place);
    if l.spot.strip {
        return dab(if 1. - (l.spot.y + 1.) / 2. >= 1. - up { 0.16 + 0.24 * up } else { 0. }, 1.);
    }
    if middle(l) {
        return dab(0.25 * up * hit(age(c, 1., 0.), 0.6), 2.);
    }
    let d = (-left * rate - (l.nth % n) as f32).rem_euclid(n as f32) / rate;
    dab(hit(d, (1.1 / rate).max(0.32)) * (0.32 + 0.38 * up), 0.)
}

pub const ALL: [Move; 21] = [
    Move { name: "count", go: count, soft: false },
    Move { name: "roll", go: roll, soft: false },
    Move { name: "round", go: round, soft: false },
    Move { name: "cross", go: cross, soft: false },
    Move { name: "ripple", go: ripple, soft: false },
    Move { name: "inward", go: inward, soft: false },
    Move { name: "sweep", go: sweep, soft: false },
    Move { name: "sides", go: sides, soft: false },
    Move { name: "slam", go: slam, soft: false },
    Move { name: "burst", go: burst, soft: false },
    Move { name: "swing", go: swing, soft: false },
    Move { name: "quake", go: quake, soft: false },
    Move { name: "rain", go: rain, soft: false },
    Move { name: "heart", go: heart, soft: true },
    Move { name: "lone", go: lone, soft: true },
    Move { name: "wander", go: wander, soft: true },
    Move { name: "tide", go: tide, soft: true },
    Move { name: "swell", go: swell, soft: true },
    Move { name: "candle", go: candle, soft: true },
    Move { name: "stars", go: stars, soft: true },
    Move { name: "climb", go: climb, soft: false },
];
pub fn named(n: &str) -> Option<Move> {
    ALL.into_iter().find(|m| m.name == n)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cue(p: &Place, beat: f32) -> Cue<'_> {
        Cue { place: p, beat, e: 0.6, fade: 0.55, left: None, since: 99., voice: 1., word: 0., high: 1., t: beat * 0.5, seed: 7 }
    }
    fn lit(p: &Place, m: &str, c: Cue) -> Vec<u8> {
        let mut v: Vec<u8> = p.lamps.iter().filter(|l| l.pip.is_some() && (named(m).unwrap().go)(&c, l).lev > 0.3).map(|l| l.pip.unwrap()).collect();
        v.sort();
        v
    }
    #[test]
    fn the_dice_counts_and_the_corners_go_around() {
        let p = Place::five(0);
        let at = |b: f32| lit(&p, "count", cue(&p, b + 0.05));
        assert_eq!([at(0.), at(1.), at(2.), at(3.), at(15.)].map(|v| v.len()), [1, 2, 3, 4, 5]);
        let c: Vec<u8> = (1..4).chain(5..8).map(|b| lit(&p, "round", cue(&p, b as f32 + 0.05))[0]).collect();
        assert_eq!(c, [1, 2, 3, 1, 2, 3]);
        assert_eq!(lit(&p, "round", cue(&p, 4.05)), [0, 4]);
    }
    #[test]
    fn dark_before_every_beat() {
        let p = Place::five(7);
        for m in ["count", "round", "cross", "ripple", "sides", "slam", "quake"] {
            for b in 0..16 {
                let c = cue(&p, b as f32 + 0.97);
                let l: f32 = p.lamps.iter().filter(|l| !l.spot.strip).map(|l| (named(m).unwrap().go)(&c, l).lev).sum::<f32>() / 5.;
                assert!(l < 0.06, "{m} at {b}: {l}");
            }
        }
    }
    #[test]
    fn it_counts_the_drop_in() {
        let p = Place::five(0);
        let at = |left: f32| lit(&p, "climb", Cue { left: Some(left), ..cue(&p, 100. - left) });
        assert_eq!([at(3.95), at(2.95), at(1.95), at(0.95)], [vec![4], vec![0, 2], vec![0, 2, 4], vec![0, 1, 2, 3]]);
        assert!(at(0.4).is_empty());
    }
    #[test]
    fn nothing_breaks_in_any_room() {
        let rooms = [Place::new(&[]), Place::new(&[Default::default()]), Place::five(0), Place::five(12), Place::new(&(0..3).map(|i| crate::place::Spot { id: i, x: i as f32, y: 0., strip: true }).collect::<Vec<_>>())];
        for p in &rooms {
            for m in ALL {
                for k in 0..200 {
                    let c = Cue { left: (k % 3 == 0).then_some(k as f32 / 10.), ..cue(p, k as f32 * 0.37 - 9.) };
                    for l in &p.lamps {
                        let d = (m.go)(&c, l);
                        assert!((0. ..=1.).contains(&d.lev) && d.col.is_finite(), "{} {d:?}", m.name);
                    }
                }
            }
        }
    }
}
