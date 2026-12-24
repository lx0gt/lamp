//! lamp's look, carried over from the original app: paper-white ink in a dark room, a marker for the big words,
//! and whatever song is playing lights everything else.

pub const INK: u32 = 0x0d0b0a; // the room: never pure black
pub const FG: u32 = 0xf8f3ea; // paper white
pub const MUTED: u32 = 0xcdc5ba;
pub const DIM: u32 = 0xa39a8e;
pub const GLASS: u32 = 0x211d1bc4; // panels: tinted glass over the lit wall
pub const GLASS_DEEP: u32 = 0x1b1816f4; // menus and pop-ups, where words must be easy to read
pub const LINE: u32 = 0xfff4e41c;
pub const STROKE: u32 = 0xfff4e436;
pub const HOVER: u32 = 0xffffff10;
pub const PRESSED: u32 = 0xffffff1f;
pub const BAD: u32 = 0xff8d8d;
pub const ACCENT: u32 = 0xffb86b; // lamplight, until a song brings its own colour

pub const HAND: &str = "Gochi Hand";
pub const SANS: &str = "Inter";
pub const FONTS: [&[u8]; 18] = [
    include_bytes!("../assets/fonts/GochiHand_400Regular.ttf"),
    include_bytes!("../assets/fonts/Inter_400Regular.ttf"),
    include_bytes!("../assets/fonts/Inter_500Medium.ttf"),
    include_bytes!("../assets/fonts/Inter_600SemiBold.ttf"),
    include_bytes!("../assets/fonts/Inter_700Bold.ttf"),
    include_bytes!("../assets/fonts/BebasNeue_400Regular.ttf"),
    include_bytes!("../assets/fonts/SpecialElite_400Regular.ttf"),
    include_bytes!("../assets/fonts/PlayfairDisplay_500Medium_Italic.ttf"),
    include_bytes!("../assets/fonts/Rubik_800ExtraBold.ttf"),
    include_bytes!("../assets/fonts/Anton_400Regular.ttf"),
    include_bytes!("../assets/fonts/CabinSketch-Bold.ttf"),
    include_bytes!("../assets/fonts/SairaStencilOne-Regular.ttf"),
    include_bytes!("../assets/fonts/Monoton-Regular.ttf"),
    include_bytes!("../assets/fonts/RockSalt-Regular.ttf"),
    include_bytes!("../assets/fonts/Unbounded-Bold.ttf"),
    include_bytes!("../assets/fonts/Alexandria_700Bold.ttf"),
    include_bytes!("../assets/fonts/ArefRuqaa_700Bold.ttf"),
    include_bytes!("../assets/fonts/Changa_700Bold.ttf"),
];

/// Mix two 0xRRGGBB colours; `k` = 1 is all `b`.
pub fn mix(a: u32, b: u32, k: f32) -> u32 {
    let f = |s: u32| {
        let (x, y) = (((a >> s) & 0xff) as f32, ((b >> s) & 0xff) as f32);
        ((x + (y - x) * k.clamp(0., 1.)).round() as u32) << s
    };
    f(16) | f(8) | f(0)
}
/// The song's colour, bright enough to read as words on the dark wall: full strength first, white only if that's not enough.
pub fn lit(c: u32) -> u32 {
    let lum = |c: u32| {
        let f = |s: u32| (((c >> s) & 0xff) as f32 / 255.).powf(2.2);
        0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
    };
    let top = (c >> 16 & 0xff).max(c >> 8 & 0xff).max(c & 0xff).max(1) as f32;
    let up = |s: u32| ((((c >> s) & 0xff) as f32 * 255. / top).round() as u32) << s;
    let full = up(16) | up(8) | up(0);
    let toward = |a: u32, b: u32| (0..=20).map(|k| mix(a, b, k as f32 * 0.05)).find(|c| lum(*c) >= 0.34);
    toward(c, full).or_else(|| toward(full, 0xffffff)).unwrap_or(0xffffff)
}
/// 0xRRGGBB with an opacity, as GPUI's 0xRRGGBBAA.
pub fn a(c: u32, alpha: f32) -> u32 {
    (c << 8) | (alpha.clamp(0., 1.) * 255.) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_colour_can_be_read() {
        for c in [0xc23850u32, 0x2030c0, 0x7020a0, 0x104020, 0x400000, 0xffb86b, 0xf8f3ea] {
            let l = lit(c);
            let f = |s: u32| (((l >> s) & 0xff) as f32 / 255.).powf(2.2);
            assert!(0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0) > 0.32, "{c:06x} became {l:06x}");
        }
        assert_eq!(lit(0xffb86b), 0xffb86b);
    }
}
