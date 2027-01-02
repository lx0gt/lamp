//! The room on a keyboard: looked down on, the lamps over their keys. Same colours, same moment.

use crate::{colour::Rgb, place::Place, show::Lit};
use lamp_core::keys::{Frame, COLS, REST, ROWS};

/// What a light under a key has to get to look like the lamp.
fn led(c: Rgb, lev: f32) -> [u8; 3] {
    c.map(|v| ((v.clamp(0., 1.) * lev.clamp(0., 1.).powf(0.62)) * 255.).round() as u8)
}

/// `x`, `y`: where on the keyboard, -1 left .. 1 right and -1 top .. 1 bottom.
fn at(place: &Place, lit: &[Lit], x: f32, y: f32) -> (Rgb, f32) {
    let edge = x.abs().max(y.abs());
    let (mut c, mut lev, mut all) = ([0f32; 3], 0., 0.);
    for (l, v) in place.lamps.iter().zip(lit) {
        // a strip runs round the edge, the bulbs are inside it
        let near = if l.spot.strip { ((edge - 0.72) / 0.2).clamp(0., 1.) } else { 1. };
        let d = (x - l.spot.x).powi(2) + ((y - l.spot.y) * 0.8).powi(2);
        let w = near * (-d * if l.spot.strip { 7. } else { 2.6 }).exp().powi(2);
        // (by how bright they are, or a dark lamp would pull the colour of a bright one)
        (0..3).for_each(|k| c[k] += w * v.lev * v.col[k]);
        lev += w * v.lev;
        all += w;
    }
    if all < 1e-6 || lev < 1e-6 { ([0.; 3], 0.) } else { (c.map(|v| v / lev), lev / all) }
}

pub fn keys(place: &Place, lit: &[Lit]) -> Frame {
    let mut f = Frame::default();
    for (i, k) in f.keys.iter_mut().enumerate() {
        let (r, c) = (i / COLS, i % COLS);
        let (col, lev) = at(place, lit, c as f32 / (COLS - 1) as f32 * 2. - 1., r as f32 / (ROWS - 1) as f32 * 2. - 1.);
        *k = led(col, lev);
    }
    // the mouse is on the right, the headset over the middle, the mat under the near side, the rest wherever
    const AT: [(f32, f32); REST] = [(1., 0.3), (0., 0.), (0., 1.), (-1., -0.5)];
    for (r, (x, y)) in f.rest.iter_mut().zip(AT) {
        let (col, lev) = at(place, lit, x * 0.7, y * 0.7);
        *r = led(col, lev);
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_lamp_is_over_its_keys() {
        let p = Place::five(0);
        let mut lit = vec![Lit { col: [0., 0., 1.], lev: 0. }; 5];
        // the far left one
        lit[0] = Lit { col: [1., 0., 0.], lev: 1. };
        let f = keys(&p, &lit);
        let (near, far) = (f.keys[1], f.keys[5 * COLS + 20]);
        assert!(near[0] > 150 && near[2] == 0 && far[0] < 60, "{near:?} {far:?}");
        lit.iter_mut().for_each(|l| l.lev = 0.);
        assert!(keys(&p, &lit).keys.iter().all(|k| *k == [0; 3]));
        lit.iter_mut().for_each(|l| *l = Lit { col: [0.; 3].map(|_| 1.), lev: 1. });
        assert!(keys(&p, &lit).keys.iter().all(|k| *k == [255; 3]));
    }
}
