//! Colours for lamps. What looks good on a cover (grey, brown, black) isn't a colour a bulb can be, and what's pale on
//! a screen is just white in a room.

use lamp_core::night::Night;

pub type Rgb = [f32; 3];

pub fn hex(c: u32) -> Rgb {
    [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as f32 / 255.)
}
/// Hue 0..1, how much of a colour it is, how bright.
pub fn hsv(c: Rgb) -> [f32; 3] {
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let d = hi - lo;
    let h = if d < 1e-5 {
        0.
    } else if hi == c[0] {
        ((c[1] - c[2]) / d).rem_euclid(6.)
    } else if hi == c[1] {
        (c[2] - c[0]) / d + 2.
    } else {
        (c[0] - c[1]) / d + 4.
    };
    [h / 6., if hi > 0. { d / hi } else { 0. }, hi]
}
pub fn rgb(h: f32, s: f32, v: f32) -> Rgb {
    [0., 4., 2.].map(|o| v * (1. - s * (1. - (((h * 6. + o).rem_euclid(6.) - 3.).abs() - 1.).clamp(0., 1.))))
}
/// From one to the other around the colour wheel, so blue to red goes through purple and not through white.
pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let (p, q) = (hsv(a), hsv(b));
    if p[1] < 0.08 || q[1] < 0.08 {
        return std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k);
    }
    let d = (q[0] - p[0] + 0.5).rem_euclid(1.) - 0.5;
    rgb((p[0] + d * k).rem_euclid(1.), p[1] + (q[1] - p[1]) * k, p[2] + (q[2] - p[2]) * k)
}

/// What the bridge wants to hear: x, y and how bright, for the reds, greens and blues Hue bulbs really have.
pub fn xyb(c: Rgb, bright: f32) -> [u16; 3] {
    // screens aren't linear, light is
    let l = c.map(|v| v.clamp(0., 1.).powf(2.2));
    const P: [[f32; 2]; 3] = [[0.6915, 0.3083], [0.17, 0.70], [0.1532, 0.0475]];
    // how much of each makes white (D65)
    const W: [f32; 3] = [0.2684, 0.6743, 0.0573];
    let (mut x, mut y, mut z) = (0., 0., 0.);
    for k in 0..3 {
        let up = l[k] * W[k];
        x += up * P[k][0] / P[k][1];
        y += up;
        z += up * (1. - P[k][0] - P[k][1]) / P[k][1];
    }
    let s = x + y + z;
    let (x, y) = if s < 1e-6 { (0.3127, 0.3290) } else { (x / s, y / s) };
    [x, y, bright.clamp(0., 1.)].map(|v| (v * 65535.).round() as u16)
}

/// Five colours that go together: what most of it is in, a second one, one that stands out, and two more for the depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette(pub [Rgb; 5]);

/// The same lightness on paper is very different in a room: yellow blinds, blue barely shows.
fn lamp_like(c: Rgb) -> Option<(Rgb, f32)> {
    let [h, s, v] = hsv(c);
    // how much of a colour is in it at all
    let much = s * v.powf(0.6);
    if much < 0.16 || v < 0.10 {
        return None;
    }
    // brown is orange that's dark: a lamp can only be the orange
    let s = (0.55 + 0.62 * s).min(1.);
    Some((rgb(h, s, 1.), much))
}
fn apart(a: Rgb, b: Rgb) -> f32 {
    let d = (hsv(a)[0] - hsv(b)[0]).abs();
    d.min(1. - d)
}

impl Palette {
    /// Out of a cover's colours, the most important one first. `None`: there's no colour in it.
    pub fn of_cover(cover: &[u32]) -> Option<Self> {
        let mut c: Vec<(Rgb, f32)> = cover.iter().enumerate().filter_map(|(i, c)| lamp_like(hex(*c)).map(|(c, m)| (c, m * (1. - 0.08 * i as f32)))).collect();
        c.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut own: Vec<Rgb> = vec![];
        for (k, _) in &c {
            if own.iter().all(|o| apart(*o, *k) > 0.055) {
                own.push(*k);
            }
        }
        let first = *own.first()?;
        let h = hsv(first)[0];
        // a cover in one colour stays in that colour: its neighbours on the wheel, not its opposite
        let more = [0.075, -0.075, 0.15, -0.14].map(|d| rgb((h + d).rem_euclid(1.), 0.95, 1.));
        let mut all = own;
        all.truncate(5);
        for m in more {
            if all.len() < 5 {
                all.push(m);
            }
        }
        Some(Self(all.try_into().ok()?))
    }
    /// What a kind of music looks like when its cover says nothing.
    pub fn of_night(n: Night) -> Self {
        let c = match n {
            Night::Rave => [0xff1a8c, 0x18c8ff, 0x8a2bff, 0x2a3cff, 0xff4fd0],
            Night::Club => [0xff1020, 0x2b1bff, 0xff3a5e, 0x7a14ff, 0xff5a10],
            Night::Rap => [0xff1c2e, 0x7a22ff, 0xffa31a, 0xc01040, 0x3a30ff],
            Night::Gulf => [0xffb020, 0x10c078, 0xe01838, 0xff7a18, 0x20a8b0],
            Night::Wedding => [0xffb830, 0xff3f8a, 0x18c8b8, 0xff7030, 0x9a3cff],
            Night::Band => [0xff2a14, 0xff8a1c, 0xd01030, 0xffb648, 0x3a40ff],
            Night::Disco => [0xff3aa8, 0xffb42a, 0x2a6aff, 0xa030ff, 0x20d8d0],
            Night::Pop => [0xff5ab0, 0x4ac0ff, 0xb070ff, 0xffa04a, 0x5ae8c8],
            Night::Yard => [0x8cff14, 0xff1a2a, 0x18d860, 0xffc414, 0x2a40ff],
            Night::Meet => [0x8a1cff, 0xff1038, 0x30b8ff, 0x4a20e0, 0xff30a0],
            Night::Hall => [0xffa838, 0x2848ff, 0xffc870, 0x6a38ff, 0xff7a28],
            Night::Lounge => [0xffa030, 0xb01838, 0xff7a30, 0x702878, 0xffc060],
            Night::Den => [0xff9a68, 0x28b0a8, 0xb888ff, 0xff7890, 0x5a88ff],
            Night::Beach => [0xff8a20, 0x18c8c0, 0xff5a60, 0xffc030, 0x20a0ff],
            Night::Camp => [0xff8a1c, 0xff4a14, 0xffb850, 0xd82810, 0xffa038],
        };
        Self(c.map(hex))
    }
    /// For the ones people cry to.
    pub fn of_tears() -> Self {
        Self([0x3a48ff, 0x7a4aff, 0xff5a8a, 0x2090e8, 0xb060ff].map(hex))
    }
    /// One of them, never something in between.
    pub fn pick(&self, k: f32) -> Rgb {
        self.0[(k.floor() as i32).rem_euclid(5) as usize]
    }
    /// Wanders from one to the next.
    pub fn flow(&self, k: f32) -> Rgb {
        let (a, f) = (k.floor(), k - k.floor());
        mix(self.pick(a), self.pick(a + 1.), f * f * (3. - 2. * f))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_cover_gives_colours_a_lamp_can_be() {
        // mostly black, some brown, a little blue
        let p = Palette::of_cover(&[0x0a0a0a, 0x5a3418, 0xd8d0c8, 0x1c3a7a]).unwrap();
        for c in p.0 {
            let [_, s, v] = hsv(c);
            assert!(s > 0.6 && v > 0.99, "{c:?}");
        }
        let h: Vec<f32> = p.0.iter().take(2).map(|c| hsv(*c)[0]).collect();
        assert!(h.iter().any(|h| (0.55..0.7).contains(h)) && h.iter().any(|h| (0.02..0.12).contains(h)), "{h:?}");
        assert_eq!(Palette::of_cover(&[0x101010, 0x888888, 0xf4f0ee]), None);
    }
    #[test]
    fn the_bridge_gets_real_colours() {
        let x = |c: u32| { let v = xyb(hex(c), 1.); [v[0] as f32 / 65535., v[1] as f32 / 65535.] };
        let close = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.01;
        assert!(close(x(0xff0000), [0.6915, 0.3083]) && close(x(0x0000ff), [0.1532, 0.0475]) && close(x(0xffffff), [0.3127, 0.3290]), "{:?} {:?} {:?}", x(0xff0000), x(0x0000ff), x(0xffffff));
        assert_eq!(xyb([0.; 3], 0.)[2], 0);
    }
    #[test]
    fn from_blue_to_red_through_purple() {
        let m = mix(hex(0x2020ff), hex(0xff2020), 0.5);
        assert!(m[0] > 0.6 && m[2] > 0.6 && m[1] < 0.3, "{m:?}");
        let p = Palette::of_night(Night::Rave);
        assert!(p.flow(2.).iter().zip(p.pick(2.)).all(|(a, b)| (a - b).abs() < 1e-4));
        assert_eq!(p.pick(-1.), p.0[4]);
    }
}
