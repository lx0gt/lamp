//! Everything about the visuals that can be set by hand, to find out what looks best. The settings page doesn't have
//! these: they're for getting a visual right, and what's found goes into the code.

/// One line to drag: its key, what it says, which visual it's for ("" for all of them, "drop" for the jump), from, to,
/// where it starts, and what it counts.
pub struct Knob {
    pub key: &'static str,
    pub name: &'static str,
    pub part: &'static str,
    pub lo: f32,
    pub hi: f32,
    pub usual: f32,
    pub unit: &'static str,
}
const fn k(key: &'static str, name: &'static str, part: &'static str, lo: f32, hi: f32, usual: f32, unit: &'static str) -> Knob {
    Knob { key, name, part, lo, hi, usual, unit }
}
pub const COUNT: usize = 26;
pub const KNOBS: [Knob; COUNT] = [
    k("shift", "drop lands", "drop", -400., 400., 0., "ms"),
    k("before", "jump starts", "drop", 2., 12., 3., "beats before"),
    k("high", "jump height", "drop", 0., 2.4, 0.8, "\u{d7}"),
    k("slow", "slow motion", "drop", 0., 1., 0.95, "%"),
    k("power", "drop power", "drop", 0., 2.6, 1.8, "\u{d7}"),
    k("flash", "flash", "drop", 0., 1.6, 1., "\u{d7}"),
    k("dark", "blackout", "drop", 0., 1., 1., "%"),
    k("bright", "brightness", "", 0.4, 1.8, 0.8, "\u{d7}"),
    k("contrast", "contrast", "", 0.6, 2.4, 1.6, "\u{d7}"),
    k("colour", "colour", "", 0., 3., 2., "\u{d7}"),
    k("glow", "glow", "", 0., 2.5, 1.8, "\u{d7}"),
    k("bass", "bass hits", "", 0., 2.5, 1.7, "\u{d7}"),
    k("speed", "movement", "", 0.2, 2.5, 1.25, "\u{d7}"),
    k("stomp", "crowd jumps", "rave", 0., 2., 1., "\u{d7}"),
    k("smoke", "smoke", "rave", 0., 3., 2.2, "\u{d7}"),
    k("beams", "lights", "rave", 0., 2.5, 1., "\u{d7}"),
    k("nod", "nod", "walk", 0., 1., 0.6, "%"),
    k("lands", "nod lands", "walk", -150., 200., 40., "ms"),
    k("rain", "rain", "walk", 0., 2., 0., "\u{d7}"),
    k("car", "truck contrast", "drift", 0.5, 2.2, 1.35, "\u{d7}"),
    k("paint", "truck brightness", "drift", 0.5, 1.8, 0.85, "\u{d7}"),
    k("dust", "dust", "drift", 0., 1.6, 0.6, "\u{d7}"),
    k("rough", "bad video", "drift", 0., 2.5, 1.85, "\u{d7}"),
    k("zoom", "zoom", "drift", 0.3, 2., 0.5, "\u{d7}"),
    k("spin", "spin", "cat", 0., 2.5, 1., "\u{d7}"),
    k("wild", "wild", "bones", 0., 1.5, 1., "\u{d7}"),
];
pub type Knobs = [f32; COUNT];

const fn find(key: &str) -> usize {
    let (a, mut i) = (key.as_bytes(), 0);
    while i < COUNT {
        let b = KNOBS[i].key.as_bytes();
        let mut j = 0;
        while j < a.len() && j < b.len() && a[j] == b[j] {
            j += 1;
        }
        if j == a.len() && j == b.len() {
            return i;
        }
        i += 1;
    }
    panic!("no such knob")
}
macro_rules! named {
    ($($n:ident = $k:literal),*) => { $(pub(crate) const $n: usize = find($k);)* };
}
named!(SHIFT = "shift", BEFORE = "before", HIGH = "high", SLOW = "slow", POWER = "power", FLASH = "flash", DARK = "dark", BRIGHT = "bright", CONTRAST = "contrast", COLOUR = "colour", GLOW = "glow", BASS = "bass", SPEED = "speed", STOMP = "stomp", SMOKE = "smoke", BEAMS = "beams", NOD = "nod", LANDS = "lands", RAIN = "rain", CAR = "car", PAINT = "paint", DUST = "dust", ROUGH = "rough", ZOOM = "zoom", SPIN = "spin", WILD = "wild");

/// Where they all start.
pub fn usual() -> Knobs {
    std::array::from_fn(|i| KNOBS[i].usual)
}
/// With these set by hand, by key.
pub fn with(set: &std::collections::HashMap<String, f32>) -> Knobs {
    std::array::from_fn(|i| set.get(KNOBS[i].key).map_or(KNOBS[i].usual, |v| v.clamp(KNOBS[i].lo, KNOBS[i].hi)))
}
impl Knob {
    /// Its value in words.
    pub fn say(&self, v: f32) -> String {
        match self.unit {
            "ms" => format!("{v:+.0} ms"),
            "%" => format!("{:.0}%", v * 100.),
            "beats before" => format!("{v:.1} beats"),
            u => format!("{v:.2}{u}"),
        }
    }
    /// The nearest value worth stopping at, `f` of the way along.
    pub fn at(&self, f: f32) -> f32 {
        let step = match self.unit { "ms" => 10., "beats before" => 0.5, _ => 0.05 };
        let v = ((self.lo + (self.hi - self.lo) * f) / step).round() * step;
        if (v - self.usual).abs() < (self.hi - self.lo) * 0.012 { self.usual } else { v.clamp(self.lo, self.hi) }
    }
}
/// What a visual thinks of the music right now, to see where it goes wrong.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Live {
    /// seconds into the song, as heard
    pub at: f32,
    pub bpm: f32,
    /// it's sure of the beat
    pub sure: bool,
    /// seconds until the next drop, and how big this part is
    pub left: Option<f32>,
    pub size: f32,
    /// how many beats so far, for a light that blinks with them
    pub beats: f32,
    pub since_drop: f32,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn they_start_where_they_should_and_stay_inside() {
        for (i, k) in KNOBS.iter().enumerate() {
            assert!(k.lo <= k.usual && k.usual <= k.hi && find(k.key) == i, "{}", k.key);
            assert_eq!(k.at((k.usual - k.lo) / (k.hi - k.lo)), k.usual, "{}", k.key);
        }
        let set = [("flash".to_string(), 9.), ("gone".to_string(), 1.)].into_iter().collect();
        assert_eq!(with(&set)[FLASH], 1.6);
        assert_eq!(with(&Default::default()), usual());
    }
}
