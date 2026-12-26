//! The "highway" visual: a car going through a city at night (viz/highway.wgsl draws it). A street lamp goes by on every
//! beat, a tunnel begins when the song builds up and ends exactly where it drops, and slow songs get rain and wipers.

use crate::viz::Show;

/// Metres from one street lamp to the next.
pub const LAMPS: f32 = 28.;
/// How long before a drop the tunnel begins at the latest, in beats, and how long it may be at most.
const SOON: f32 = 16.;
const LONG: f32 = 32.;

pub struct Highway {
    /// through the city, along the sea, or out through the dunes
    pub place: Place,
    /// how far it has come, and how fast it goes (metres, metres a second)
    pub way: f32,
    pub fast: f32,
    /// lamps a beat: a half when it's calm, two when it goes off
    rate: f32,
    /// where the tunnel begins and ends, as `way` counts
    pub tunnel: Option<(f32, f32)>,
    /// across the road, where it wants to be, and how the wheel is turned
    x: f32,
    lane: i32,
    wheel: f32,
    rain: f32,
    wipe: f32,
    boost: f32,
    swing: (f32, f32),
    count: f32,
    dial: f32,
}
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Place {
    #[default]
    City,
    Sea,
    Sand,
}
impl Place {
    /// Where a song is driven to: songs from the Gulf go through the dunes, the beach's along the sea, and the others
    /// wherever they like, but always to the same place.
    pub fn of(night: lamp_core::night::Night, own: f32) -> Self {
        use lamp_core::night::Night::*;
        match (night, (own * 11.3).fract()) {
            (Gulf | Camp, _) => Place::Sand,
            (Beach | Wedding, _) => Place::Sea,
            (_, k) if k < 0.52 => Place::City,
            (_, k) if k < 0.80 => Place::Sea,
            _ => Place::Sand,
        }
    }
}
impl Default for Highway {
    fn default() -> Self {
        Self { place: Place::City, way: 0., fast: 20., rate: 1., tunnel: None, x: 1.8, lane: 0, wheel: 0., rain: 0., wipe: 0., boost: 0., swing: (0., 0.), count: 0., dial: 0. }
    }
}
impl Highway {
    pub fn step(&mut self, dt: f32, s: &Show, on: f32) {
        let f = |k: f32| 1. - (-dt * k).exp();
        let beat = 60. / s.bpm;
        // whole beats are where lamps are, so the pace only changes on one
        let slow = s.tender > 0.5;
        if s.count != self.count {
            self.count = s.count;
            let bar = s.count.rem_euclid(2.) < 0.5;
            let want = if s.energy > 0.72 && !slow { 2. } else if s.energy > 0.30 && !slow { 1. } else { 0.5 };
            if bar {
                self.rate = want;
            }
            // another lane every eight bars, and at once when it drops
            if s.count.rem_euclid(32.) < 0.5 || s.since_drop < beat {
                self.lane = 1 - self.lane;
            }
            self.swing.1 += (0.9 + 1.6 * s.energy) * if s.count.rem_euclid(2.) < 0.5 { 1. } else { -1. } * on;
        }
        let want = LAMPS * self.rate / beat;
        self.fast += (want - self.fast) * f(3.);
        // it glides from lamp to lamp with the beat instead of drifting off it
        let at = (s.count + s.phase) * self.rate;
        let off = (at - self.way / LAMPS).rem_euclid(1.);
        let off = if off > 0.5 { off - 1. } else { off };
        self.way += dt * on * self.fast * (1. + (off * 1.6).clamp(-0.4, 0.5));

        // ---- the tunnel
        let next = s.plan.drops.iter().map(|d| (d.at - s.at) / s.rate.max(0.1)).find(|t| *t > 0.02);
        let dropped = s.since_drop < dt * 1.5;
        match &mut self.tunnel {
            Some((from, to)) => {
                if dropped {
                    *to = self.way; // out, right now
                } else if let Some(t) = next.filter(|t| *t < LONG * beat) {
                    let want = self.way + self.fast * t;
                    *to += (want - *to) * f(if t < 1. { 30. } else { 6. });
                } else if s.build < 0.05 && *to > self.way + 200. && self.way > *from + 60. {
                    *to = self.way + 120.; // nothing came of it
                }
                if self.way > *to + 40. {
                    self.tunnel = None;
                }
            }
            None => {
                let known = next.filter(|t| *t < SOON * beat && *t > 5. * beat);
                if known.is_some() || (s.build > 0.30 && next.is_none()) {
                    let to = known.map_or(self.way + 4000., |t| self.way + self.fast * t);
                    self.tunnel = Some((self.way + (self.fast * 2.5 * beat).max(35.), to));
                }
            }
        }
        self.boost += (if s.since_drop < 1.6 && s.power > 0.4 { 1. } else { 0.25 * s.energy } - self.boost) * f(if s.since_drop < 1.6 { 12. } else { 1.2 });

        let x = if self.lane == 0 { 1.8 } else { 5.4 };
        let went = (x - self.x) * f(1.3);
        self.x += went;
        self.wheel += ((x - self.x) * 0.16 - self.wheel) * f(3.);
        self.rain += ((slow && self.place != Place::Sand) as u8 as f32 - self.rain) * f(0.35);
        // once over in two beats (it's counted double when it's slow)
        self.wipe = (s.count + s.phase) * 0.25;
        self.dial += ((0.18 + 0.30 * self.rate + 0.12 * self.boost).min(1.) * on - self.dial) * f(1.8);
        // what hangs from the mirror: a pendulum the beat pushes
        self.swing.1 += (-self.swing.0 * 26. - self.swing.1 * 1.1 - went / dt * 0.6) * dt;
        self.swing.0 = (self.swing.0 + self.swing.1 * dt).clamp(-0.9, 0.9);
    }
    pub fn numbers(&self) -> [[f32; 4]; 34] {
        let mut o = [[0.; 4]; 34];
        let (from, to) = self.tunnel.map_or((-1e4, -1e4), |t| (t.0 - self.way, t.1 - self.way));
        // (kept small: a long night on the road would run out of digits)
        o[0] = [self.way.rem_euclid(LAMPS * 4096.), self.fast, from, to];
        o[1] = [self.x, self.wheel, self.rain, self.wipe.fract()];
        o[2] = [self.boost, self.swing.0, self.dial, self.rate];
        o[3][0] = self.place as u8 as f32;
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_song_has_its_road() {
        use lamp_core::night::Night;
        assert_eq!(Place::of(Night::Gulf, 0.4), Place::Sand);
        assert_eq!(Place::of(Night::Beach, 0.4), Place::Sea);
        let n = |p| (1..=9973).filter(|h| Place::of(Night::Rave, *h as f32 / 9975.) == p).count();
        assert!(n(Place::City) > 4500 && n(Place::Sea) > 2000 && n(Place::Sand) > 1500);
    }
    #[test]
    fn out_of_the_tunnel_on_the_drop() {
        let mut s = Show::default();
        s.bpm = 128.;
        let mut p = lamp_core::shape::Plan::default();
        p.drops = vec![lamp_core::shape::Drop { at: 30., power: 1., exact: true, hit: 1. }];
        s.plan = std::sync::Arc::new(p);
        s.rate = 1.;
        s.energy = 0.6;
        let (mut h, dt, mut inside) = (Highway::default(), 1. / 60., 0.);
        for i in 0..60 * 31 {
            s.at = i as f32 * dt;
            let b = s.at * s.bpm / 60.;
            (s.count, s.phase) = (b.floor(), b.fract());
            s.since_drop = if s.at >= 30. { s.at - 30. } else { 99. };
            h.step(dt, &s, 1.);
            if let Some((a, z)) = h.tunnel {
                if h.way > a && h.way < z {
                    inside += dt;
                }
                if (s.at - 29.9).abs() < dt {
                    assert!((z - h.way - h.fast * 0.1).abs() < 3., "{} m to go a tenth of a second before the drop", z - h.way);
                }
                if s.at > 30.05 {
                    assert!(h.way >= z, "still in there");
                }
            }
            // a lamp on every beat
            if s.at > 10. && s.at < 29. && s.phase < 0.02 {
                let off = (h.way / LAMPS).rem_euclid(1.);
                assert!(!(0.08..0.92).contains(&off), "{off} at {}", s.at);
            }
        }
        assert!((3. ..9.).contains(&inside), "{inside} s in the tunnel");
    }
}
