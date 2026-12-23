//! The cover's own colours, as they are: what the "walk" visual puts on, like a chameleon.
//! (lamp's palette is made for lettering: always bright, and warm when a cover has no colour at all.)
pub type Skin = [[f32; 3]; 3];
/// Street lamps, until there is a cover.
pub const STREET: Skin = [[1.0, 0.39, 0.10], [1.0, 0.24, 0.10], [0.55, 0.72, 0.62]];
const BINS: usize = 36;

/// Three colours in linear light, strongest part 1. The first is what the cover is mostly seen as, the others the next
/// ones that are clearly something else. A cover without colour gives greys.
pub fn skin(rgba: &[u8], w: u32, h: u32) -> Skin {
    let lin = |v: u8| (v as f32 / 255.).powf(2.2);
    let step = (w.min(h) as usize / 64).max(1);
    // by hue: how much there is, and its sum in linear light
    let mut bins = [[0f32; 4]; BINS];
    let (mut grey, mut all) = ([0f32; 3], 0f32);
    for y in (0..h as usize).step_by(step) {
        for x in (0..w as usize).step_by(step) {
            let i = (y * w as usize + x) * 4;
            let Some(&[r, g, b, _]) = rgba.get(i..i + 4) else { continue };
            let (max, min) = (r.max(g).max(b) as f32 / 255., r.min(g).min(b) as f32 / 255.);
            let chroma = max - min;
            let l = [lin(r), lin(g), lin(b)];
            all += 1.;
            (0..3).for_each(|k| grey[k] += l[k]);
            if chroma < 0.04 || max < 0.10 {
                continue;
            }
            let at = hue([r, g, b]) * BINS as f32;
            let much = chroma * (0.35 + 0.65 * max);
            // what colour it is, the strong bits say best
            // shared by the two nearest, so a colour on the border isn't half as much
            let (a, t) = (at.floor(), at.fract());
            for (k, part) in [(a, 1. - t), (a + 1., t)] {
                let bin = &mut bins[k as usize % BINS];
                (0..3).for_each(|j| bin[j] += l[j] / max.powf(1.6) * much * chroma * chroma * part);
                bin[3] += much * part;
            }
        }
    }
    let near = |i: usize, by: i32| (i as i32 + by).rem_euclid(BINS as i32) as usize;
    let much = |i: usize| bins[near(i, -1)][3] * 0.6 + bins[i][3] + bins[near(i, 1)][3] * 0.6;
    let colour = |i: usize| {
        let mut c = [0f32; 3];
        for (by, k) in [(-1, 0.6), (0, 1.), (1, 0.6)] {
            (0..3).for_each(|j| c[j] += bins[near(i, by)][j] * k);
        }
        // fog thins a colour out: a little deeper to look the same
        let min = c[0].min(c[1]).min(c[2]) * 0.45;
        one(c.map(|v| v - min))
    };
    let mut picked: Vec<usize> = vec![];
    while picked.len() < 3 {
        let far = |i: usize| picked.iter().all(|&p| { let d = (i as i32 - p as i32).abs(); d.min(BINS as i32 - d) >= 4 });
        let Some(best) = (0..BINS).filter(|&i| far(i)).max_by(|&a, &b| much(a).total_cmp(&much(b))) else { break };
        if much(best) <= 0. || picked.first().is_some_and(|&p| much(best) < much(p) * 0.10) {
            break;
        }
        picked.push(best);
    }
    // how much colour there is altogether: a tint on an old photo is hardly any
    let some = picked.first().map_or(0., |&i| much(i) / all.max(1.));
    let k = ((some - 0.004) / 0.014).clamp(0., 1.);
    let k = k * k * (3. - 2. * k);
    let plain = { let g = one(grey); let m = (g[0] + g[1] + g[2]) / 3.; one(g.map(|v| v * 0.6 + m * 0.4)) };
    let mut out = [plain; 3];
    let first = picked.first().map(|&i| colour(i)).unwrap_or(plain);
    for (n, o) in out.iter_mut().enumerate() {
        // one colour only: the other two are neighbours of it
        let c = picked.get(n).map(|&i| colour(i)).unwrap_or_else(|| turn(first, if n == 1 { 0.05 } else { -0.05 }));
        (0..3).for_each(|j| o[j] += (c[j] - o[j]) * k);
        *o = one(*o);
    }
    out
}
fn one(c: [f32; 3]) -> [f32; 3] {
    let m = c[0].max(c[1]).max(c[2]);
    if m < 1e-6 { [1.; 3] } else { c.map(|v| v / m) }
}
fn hue([r, g, b]: [u8; 3]) -> f32 {
    let (r, g, b) = (r as f32, g as f32, b as f32);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = (max - min).max(1.);
    let h = if max == r { (g - b) / d } else if max == g { (b - r) / d + 2. } else { (r - g) / d + 4. };
    (h / 6.).rem_euclid(1.)
}
/// The same colour a bit further round the wheel.
fn turn(c: [f32; 3], by: f32) -> [f32; 3] {
    let (s, k) = ((by * std::f32::consts::TAU).sin(), (by * std::f32::consts::TAU).cos());
    let m = (c[0] + c[1] + c[2]) / 3. * (1. - k);
    let n = s / 3f32.sqrt();
    [c[0] * k + m + (c[2] - c[1]) * n, c[1] * k + m + (c[0] - c[2]) * n, c[2] * k + m + (c[1] - c[0]) * n].map(|v| v.max(0.))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn of(f: impl Fn(u32, u32) -> [u8; 3]) -> Skin {
        let px: Vec<u8> = (0..100 * 100).flat_map(|i| { let [r, g, b] = f(i % 100, i / 100); [r, g, b, 255] }).collect();
        skin(&px, 100, 100)
    }
    #[test]
    fn puts_on_the_colour_of_the_cover() {
        let blue = of(|_, _| [30, 60, 200])[0];
        assert!(blue[2] == 1. && blue[0] < 0.1 && blue[1] < 0.2, "{blue:?}");
        // mostly green with some pink
        let two = of(|x, _| if x < 70 { [40, 140, 60] } else { [230, 90, 160] });
        assert!(two[0][1] == 1. && two[1][0] == 1., "{two:?}");
        // a red name on black is a red cover
        let red = of(|x, y| if y < 12 && x < 60 { [220, 20, 30] } else { [8, 8, 9] })[0];
        assert!(red[0] == 1. && red[1] < 0.1, "{red:?}");
        // black and white stays that way
        for c in of(|x, _| [(x * 2) as u8; 3]) {
            assert!(c.iter().all(|v| *v > 0.95), "{c:?}");
        }
        assert!(of(|_, _| [0; 3]).iter().flatten().all(|v| v.is_finite()));
    }
}
