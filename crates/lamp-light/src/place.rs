//! Where the lamps are. Spots in a square with one in the middle are a dice showing five, and get treated like one.

use serde::{Deserialize, Serialize};

/// One light the bridge lets us colour by itself: a bulb, or a piece of a strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    /// what the bridge calls it
    pub id: u8,
    /// seen from below: -1 left .. 1 right, -1 far .. 1 near
    pub x: f32,
    pub y: f32,
    /// a piece of a strip that runs around the others
    #[serde(default)]
    pub strip: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub spot: Spot,
    /// how far from the middle, 0..1
    pub r: f32,
    /// around the middle, clockwise from the top left corner, 0..1
    pub turn: f32,
    /// on a dice: 0 top left, 1 top right, 2 bottom right, 3 bottom left, 4 the middle
    pub pip: Option<u8>,
    /// its place among its own kind, going around
    pub nth: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub lamps: Vec<Lamp>,
    /// how many aren't on a strip
    pub spots: usize,
    pub strips: usize,
    pub dice: bool,
}

/// Clockwise from the top left corner.
fn turn(x: f32, y: f32) -> f32 {
    ((y.atan2(x) + std::f32::consts::PI * 0.75) / std::f32::consts::TAU).rem_euclid(1.)
}

impl Place {
    pub fn new(spots: &[Spot]) -> Self {
        let bulbs: Vec<&Spot> = spots.iter().filter(|s| !s.strip).collect();
        let every: Vec<&Spot> = spots.iter().collect();
        let on = if bulbs.is_empty() { &every } else { &bulbs };
        // the middle of the room for the lights is the middle of the lamps
        let edge = |f: &dyn Fn(&Spot) -> f32| {
            let (a, b) = on.iter().map(|s| f(s)).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
            if on.is_empty() { (0., 1.) } else { ((a + b) / 2., ((b - a) / 2.).max(0.05)) }
        };
        let ((cx, wx), (cy, wy)) = (edge(&|s| s.x), edge(&|s| s.y));
        // a row stays a row: it isn't blown up to a square
        let w = wx.max(wy);
        let (wx, wy) = (wx.max(w * 0.35), wy.max(w * 0.35));
        // a strip has a size of its own: it reaches from -1 to 1, however far outside it runs
        let wide = spots.iter().filter(|s| s.strip).fold(0.05f32, |m, s| m.max(((s.x - cx) / wx).abs()).max(((s.y - cy) / wy).abs()));
        let mut lamps: Vec<Lamp> = spots
            .iter()
            .map(|s| {
                let k = if s.strip { wide } else { 1. };
                let (x, y) = ((s.x - cx) / wx / k, (s.y - cy) / wy / k);
                let far = if s.strip { 1.25 } else { (x.hypot(y) / std::f32::consts::SQRT_2).min(1.) };
                Lamp { spot: Spot { x, y, ..*s }, r: far, turn: turn(x, y), pip: None, nth: 0 }
            })
            .collect();
        let mut place = Self { spots: bulbs.len(), strips: spots.len() - bulbs.len(), dice: false, lamps: vec![] };
        // four corners, with or without one in the middle
        if (4..=5).contains(&place.spots) {
            let pip = |l: &Lamp| match () {
                _ if l.r < 0.36 => 4u8,
                _ if l.spot.x.abs() < 0.4 || l.spot.y.abs() < 0.4 => 9,
                _ => match (l.spot.x > 0., l.spot.y > 0.) { (false, false) => 0, (true, false) => 1, (true, true) => 2, (false, true) => 3 },
            };
            let mut seen: Vec<u8> = lamps.iter().filter(|l| !l.spot.strip).map(pip).collect();
            seen.sort();
            if seen == [0, 1, 2, 3, 4] || seen == [0, 1, 2, 3] {
                place.dice = true;
                lamps.iter_mut().filter(|l| !l.spot.strip).for_each(|l| l.pip = Some(pip(l)));
            }
        }
        for strip in [false, true] {
            let mut by: Vec<usize> = (0..lamps.len()).filter(|i| lamps[*i].spot.strip == strip).collect();
            by.sort_by(|a, b| (lamps[*a].r < 0.2).cmp(&(lamps[*b].r < 0.2)).then(lamps[*a].turn.total_cmp(&lamps[*b].turn)));
            for (n, i) in by.into_iter().enumerate() {
                lamps[i].nth = n;
            }
        }
        place.lamps = lamps;
        place
    }
    /// Five spots like on a dice, and `n` pieces of a strip around them.
    pub fn five(n: usize) -> Self {
        let mut s: Vec<Spot> = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.), (0., 0.)].iter().enumerate().map(|(i, (x, y))| Spot { id: i as u8, x: x * 0.5, y: y * 0.5, strip: false }).collect();
        s.extend((0..n).map(|i| {
            let (x, y) = around((i as f32 + 0.5) / n as f32);
            Spot { id: (5 + i) as u8, x, y, strip: true }
        }));
        Self::new(&s)
    }
    /// Is this lamp lit on the face `k` (1..=6) of a dice? `flip`: two and three go along the other diagonal.
    pub fn face(&self, l: &Lamp, k: u8, flip: bool) -> bool {
        if l.spot.strip {
            // the strip fills up along both sides as the number goes up, and is full at six
            return k >= 6 || (l.spot.y + 1.) / 2. < (k as f32 - 0.5) / 5.;
        }
        let Some(p) = l.pip else {
            return l.nth * 5 < self.spots * k.min(5) as usize;
        };
        let other = flip as u8;
        match k {
            0 => false,
            1 => p == 4 || self.spots == 4 && p == other,
            2 => p % 2 == other && p < 4,
            3 => p % 2 == other && p < 4 || p == 4,
            4 => p < 4,
            _ => true,
        }
    }
}

/// A point on the edge of a square, 0..1 clockwise from the top left corner.
pub fn around(k: f32) -> (f32, f32) {
    let k = k.rem_euclid(1.) * 4.;
    let f = k.fract() * 2. - 1.;
    match k as u8 {
        0 => (f, -1.),
        1 => (1., f),
        2 => (-f, 1.),
        _ => (-1., -f),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lit(p: &Place, k: u8) -> Vec<u8> {
        let mut v: Vec<u8> = p.lamps.iter().filter(|l| p.face(l, k, false)).filter_map(|l| l.pip).collect();
        v.sort();
        v
    }
    #[test]
    fn a_dice_is_a_dice() {
        // as somebody would drag them on a phone: not quite square, not quite in the middle
        let p = Place::new(&[(0.31, 0.22), (-0.28, 0.25), (-0.30, -0.24), (0.27, -0.21), (0.02, 0.01)].iter().enumerate().map(|(i, (x, y))| Spot { id: i as u8, x: *x, y: *y, strip: false }).collect::<Vec<_>>());
        assert!(p.dice);
        assert_eq!(p.lamps.iter().map(|l| l.pip.unwrap()).collect::<Vec<_>>(), [2, 3, 0, 1, 4]);
        assert_eq!((1..=5).map(|k| lit(&p, k)).collect::<Vec<_>>(), [vec![4], vec![0, 2], vec![0, 2, 4], vec![0, 1, 2, 3], vec![0, 1, 2, 3, 4]]);
        // corners go around clockwise
        assert_eq!(p.lamps.iter().map(|l| l.nth).collect::<Vec<_>>(), [2, 3, 0, 1, 4]);
    }
    #[test]
    fn other_rooms_work_too() {
        let row = Place::new(&(0..6).map(|i| Spot { id: i, x: i as f32 / 5., y: 0.3, strip: false }).collect::<Vec<_>>());
        assert!(!row.dice && row.lamps.iter().all(|l| l.r <= 1.));
        assert_eq!((1..=5).map(|k| row.lamps.iter().filter(|l| row.face(l, k, false)).count()).collect::<Vec<_>>(), [2, 3, 4, 5, 6]);
        let four = Place::new(&Place::five(0).lamps[..4].iter().map(|l| l.spot).collect::<Vec<_>>());
        assert!(four.dice && four.spots == 4);
        assert_eq!(lit(&four, 1).len(), 1);
        assert_eq!(Place::new(&[]).lamps.len(), 0);
        assert_eq!(Place::new(&[Spot::default()]).lamps.len(), 1);
    }
    #[test]
    fn the_strip_fills_up_with_the_numbers() {
        let p = Place::five(8);
        assert_eq!((p.spots, p.strips), (5, 8));
        let n: Vec<usize> = (1..=6).map(|k| p.lamps.iter().filter(|l| l.spot.strip && p.face(l, k, false)).count()).collect();
        assert!(n[0] <= 2 && n.windows(2).all(|w| w[0] <= w[1]) && n[2] < 7 && n[5] == 8, "{n:?}");
    }
}
