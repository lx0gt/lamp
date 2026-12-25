//! A small 2D canvas: shapes, icons, pictures and properly shaped text in any script (Arabic, Japanese, emoji).
//! Everything lamp prints on a 3D surface comes from here: record spines, the pocket player's screen, polaroids.

use cosmic_text::{Attrs, Buffer, Color as CColor, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap};
use resvg::tiny_skia as sk;
use std::sync::{Mutex, OnceLock};

pub const HAND: &str = "Gochi Hand";
pub const SANS: &str = "Inter";

struct Type {
    fonts: FontSystem,
    glyphs: SwashCache,
}

fn typ() -> &'static Mutex<Type> {
    static T: OnceLock<Mutex<Type>> = OnceLock::new();
    T.get_or_init(|| {
        let mut fonts = FontSystem::new();
        let db = fonts.db_mut();
        db.load_font_data(include_bytes!("../../lamp-app/assets/fonts/GochiHand_400Regular.ttf").to_vec());
        db.load_font_data(include_bytes!("../../lamp-app/assets/fonts/Inter_500Medium.ttf").to_vec());
        db.load_font_data(include_bytes!("../../lamp-app/assets/fonts/Inter_700Bold.ttf").to_vec());
        db.load_font_data(include_bytes!("../../lamp-app/assets/fonts/Alexandria_700Bold.ttf").to_vec());
        Mutex::new(Type { fonts, glyphs: SwashCache::new() })
    })
}

/// 0xRRGGBB with an opacity.
pub fn rgb(c: u32, a: f32) -> sk::Color {
    sk::Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, (a.clamp(0., 1.) * 255.) as u8)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy)]
pub struct Font {
    pub family: &'static str,
    pub bold: bool,
    pub size: f32,
}
pub fn sans(size: f32) -> Font {
    Font { family: SANS, bold: false, size }
}
pub fn bold(size: f32) -> Font {
    Font { family: SANS, bold: true, size }
}
pub fn hand(size: f32) -> Font {
    Font { family: HAND, bold: false, size }
}

pub struct Canvas {
    pub pm: sk::Pixmap,
    /// Canvas units to pixels.
    pub k: f32,
}

impl Canvas {
    /// `w`×`h` in your own units, drawn at `k` pixels per unit.
    pub fn new(w: f32, h: f32, k: f32) -> Self {
        Self { pm: sk::Pixmap::new(((w * k).round() as u32).max(1), ((h * k).round() as u32).max(1)).expect("canvas size"), k }
    }
    fn t(&self) -> sk::Transform {
        sk::Transform::from_scale(self.k, self.k)
    }

    pub fn clear(&mut self, c: sk::Color) {
        self.pm.fill(c);
    }

    fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<sk::Path> {
        let r = r.min(w / 2.).min(h / 2.).max(0.);
        let mut p = sk::PathBuilder::new();
        if r < 0.01 {
            p.push_rect(sk::Rect::from_xywh(x, y, w, h)?);
            return p.finish();
        }
        let c = r * 0.5523;
        p.move_to(x + r, y);
        p.line_to(x + w - r, y);
        p.cubic_to(x + w - r + c, y, x + w, y + r - c, x + w, y + r);
        p.line_to(x + w, y + h - r);
        p.cubic_to(x + w, y + h - r + c, x + w - r + c, y + h, x + w - r, y + h);
        p.line_to(x + r, y + h);
        p.cubic_to(x + r - c, y + h, x, y + h - r + c, x, y + h - r);
        p.line_to(x, y + r);
        p.cubic_to(x, y + r - c, x + r - c, y, x + r, y);
        p.close();
        p.finish()
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: sk::Color) {
        let Some(p) = Self::rrect(x, y, w, h, r) else { return };
        let paint = sk::Paint { shader: sk::Shader::SolidColor(c), anti_alias: true, ..Default::default() };
        let t = self.t();
        self.pm.fill_path(&p, &paint, sk::FillRule::Winding, t, None);
    }
    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, c: sk::Color) {
        let Some(p) = Self::rrect(x, y, w, h, r) else { return };
        let paint = sk::Paint { shader: sk::Shader::SolidColor(c), anti_alias: true, ..Default::default() };
        let t = self.t();
        self.pm.stroke_path(&p, &paint, &sk::Stroke { width, ..Default::default() }, t, None);
    }
    /// Vertical gradient.
    pub fn grad(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, top: sk::Color, bottom: sk::Color) {
        let Some(p) = Self::rrect(x, y, w, h, r) else { return };
        let Some(shader) = sk::LinearGradient::new(
            sk::Point::from_xy(x, y),
            sk::Point::from_xy(x, y + h),
            vec![sk::GradientStop::new(0., top), sk::GradientStop::new(1., bottom)],
            sk::SpreadMode::Pad,
            sk::Transform::identity(),
        ) else {
            return;
        };
        let t = self.t();
        self.pm.fill_path(&p, &sk::Paint { shader, anti_alias: true, ..Default::default() }, sk::FillRule::Winding, t, None);
    }
    pub fn dot(&mut self, cx: f32, cy: f32, r: f32, c: sk::Color) {
        self.rect(cx - r, cy - r, r * 2., r * 2., r, c);
    }

    /// An icon (the inside of an SVG with a `view`-unit square viewBox), `s` units wide.
    pub fn icon(&mut self, body: &str, view: f32, x: f32, y: f32, s: f32, c: u32, a: f32) {
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {view} {view}" color="{c}" opacity="{a}">{}</svg>"#, body.replace("currentColor", &format!("#{c:06x}")), c = format_args!("#{c:06x}"));
        let Ok(tree) = resvg::usvg::Tree::from_str(&svg, &Default::default()) else { return };
        let k = self.k * s / view;
        resvg::render(&tree, sk::Transform::from_row(k, 0., 0., k, x * self.k, y * self.k), &mut self.pm.as_mut());
    }

    /// A picture (RGBA, not premultiplied is fine when opaque), cropped to fill the box.
    pub fn image(&mut self, img: &Picture, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let Some(p) = Self::rrect(x, y, w, h, r) else { return };
        let (iw, ih) = (img.0.width() as f32, img.0.height() as f32);
        let s = (w / iw).max(h / ih);
        let shader = sk::Pattern::new(
            img.0.as_ref(),
            sk::SpreadMode::Pad,
            sk::FilterQuality::Bilinear,
            1.,
            sk::Transform::from_row(s, 0., 0., s, x + (w - iw * s) / 2., y + (h - ih * s) / 2.),
        );
        let t = self.t();
        self.pm.fill_path(&p, &sk::Paint { shader, anti_alias: true, ..Default::default() }, sk::FillRule::Winding, t, None);
    }

    /// Lay another drawing in here turned a quarter, so it reads upright on something lying with its top to the left.
    /// `x`, `y`: the top-left of the box it fills (which is as wide as the drawing is tall).
    pub fn turned(&mut self, from: &Canvas, x: f32, y: f32) {
        let (fw, fh) = (from.pm.width() as usize, from.pm.height() as usize);
        let (pw, ph) = (self.pm.width() as usize, self.pm.height() as usize);
        let (x0, y0) = ((x * self.k).round() as usize, (y * self.k).round() as usize);
        let src = from.pm.pixels();
        let dst = self.pm.pixels_mut();
        for v in 0..fh {
            for u in 0..fw {
                let (px, py) = (x0 + fh - 1 - v, y0 + u);
                let s = src[v * fw + u];
                if px < pw && py < ph && s.alpha() > 0 {
                    dst[py * pw + px] = s;
                }
            }
        }
    }

    /// How wide a line of text will be.
    /// How tall it gets in lines this wide.
    pub fn tall(text: &str, w: f32, f: Font) -> f32 {
        let mut t = typ().lock().unwrap();
        let b = shape(&mut t.fonts, text, f, 1., Some(w));
        b.layout_runs().count() as f32 * b.metrics().line_height
    }
    pub fn measure(text: &str, f: Font) -> f32 {
        let mut t = typ().lock().unwrap();
        let b = shape(&mut t.fonts, text, f, 1., None);
        b.layout_runs().map(|r| r.line_w).fold(0., f32::max)
    }

    /// One line in a box: it's cut (fading at the end) if it doesn't fit. `slide` moves it left, for a marquee.
    /// `y` is the top of the line. Returns the text's full width.
    pub fn text(&mut self, text: &str, x: f32, y: f32, w: f32, f: Font, c: sk::Color, align: Align, slide: f32) -> f32 {
        self.lines(text, x, y, w, 1, f, c, align, slide)
    }

    /// Up to `max` wrapped lines. Returns the widest line's width.
    pub fn lines(&mut self, text: &str, x: f32, y: f32, w: f32, max: usize, f: Font, c: sk::Color, align: Align, slide: f32) -> f32 {
        let k = self.k;
        let mut t = typ().lock().unwrap();
        let t = &mut *t;
        let b = shape(&mut t.fonts, text, f, k, (max > 1).then_some(w));
        let (pw, ph) = (self.pm.width() as i32, self.pm.height() as i32);
        let (x0, x1) = (x * k, (x + w) * k);
        let full = b.layout_runs().map(|r| r.line_w).fold(0., f32::max) / k;
        let cu = c.to_color_u8();
        let data = self.pm.pixels_mut();
        let fade = 14. * k;
        for (n, run) in b.layout_runs().enumerate() {
            if n >= max {
                break;
            }
            let fits = run.line_w <= (x1 - x0) + 0.5;
            let ox = match align {
                _ if !fits && run.rtl => x1 - run.line_w + slide * k,
                _ if !fits => x0 - slide * k,
                // wrapped text knows how wide it may be: Arabic already sits against the right side of it
                _ if run.rtl && max > 1 => x0,
                Align::Left => x0,
                Align::Center => x0 + (x1 - x0 - run.line_w) / 2.,
                Align::Right => x1 - run.line_w,
            };
            let oy = y * k + run.line_y;
            for g in run.glyphs.iter() {
                let p = g.physical((ox, oy), 1.0);
                t.glyphs.with_pixels(&mut t.fonts, p.cache_key, CColor::rgba(cu.red(), cu.green(), cu.blue(), 255), |gx, gy, col| {
                    let (px, py) = (p.x + gx, p.y + gy);
                    if px < x0 as i32 || px >= x1 as i32 || px < 0 || py < 0 || px >= pw || py >= ph {
                        return;
                    }
                    let mut a = col.a() as f32 / 255. * c.alpha();
                    if !fits {
                        let e = (px as f32 - x0).min(x1 - px as f32);
                        let start = px as f32 - x0 < x1 - px as f32;
                        if !(start && slide <= 0.01 && !run.rtl) {
                            a *= (e / fade).clamp(0., 1.);
                        }
                    }
                    let i = (py * pw + px) as usize;
                    let d = data[i];
                    let m = |s: u8, d: u8| (s as f32 * a + d as f32 * (1. - a)).round().min(255.) as u8;
                    let (na, r, gg, b) = (m(255, d.alpha()), m(col.r(), d.red()), m(col.g(), d.green()), m(col.b(), d.blue()));
                    if let Some(v) = sk::PremultipliedColorU8::from_rgba(r.min(na), gg.min(na), b.min(na), na) {
                        data[i] = v;
                    }
                });
            }
        }
        full
    }

    /// Straight-alpha RGBA.
    pub fn rgba(&self) -> Vec<u8> {
        self.pm.pixels().iter().flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        }).collect()
    }
    /// Straight-alpha BGRA (what GPUI's pictures use).
    pub fn bgra(&self) -> Vec<u8> {
        self.pm.pixels().iter().flat_map(|p| {
            let c = p.demultiply();
            [c.blue(), c.green(), c.red(), c.alpha()]
        }).collect()
    }
}

fn shape(fonts: &mut FontSystem, text: &str, f: Font, k: f32, wrap: Option<f32>) -> Buffer {
    let size = f.size * k;
    let mut b = Buffer::new(fonts, Metrics::new(size, size * 1.24));
    let mut b2 = b.borrow_with(fonts);
    b2.set_wrap(if wrap.is_some() { Wrap::WordOrGlyph } else { Wrap::None });
    b2.set_size(wrap.map(|w| w * k), None);
    // Arabic has lettering of its own, as in the lyrics
    let arabic = text.chars().any(|c| matches!(c, '\u{600}'..='\u{77f}' | '\u{8a0}'..='\u{8ff}' | '\u{fb50}'..='\u{feff}'));
    let attrs = Attrs::new().family(Family::Name(if arabic { "Alexandria" } else { f.family })).weight(if arabic || f.bold { Weight::BOLD } else { Weight(if f.family == HAND { 400 } else { 500 }) });
    b2.set_text(text, &attrs, Shaping::Advanced, None);
    b2.shape_until_scroll(true);
    b
}

/// A decoded picture, ready to draw.
#[derive(Clone)]
pub struct Picture(sk::Pixmap);

impl Picture {
    /// From opaque RGBA.
    pub fn from_rgba(rgba: &[u8], w: u32, h: u32) -> Option<Self> {
        let mut pm = sk::Pixmap::new(w, h)?;
        if rgba.len() != (w * h * 4) as usize {
            return None;
        }
        for (d, s) in pm.pixels_mut().iter_mut().zip(rgba.chunks_exact(4)) {
            *d = sk::ColorU8::from_rgba(s[0], s[1], s[2], s[3]).premultiply();
        }
        Some(Self(pm))
    }
}

/// lamp's mark: a lamp with midnite's m scribbled out of it, in the hand of couch's logo (tools/icon/make.py). 64-unit square.
pub const LAMP_MARK: &str = r#"<path fill="currentColor" fill-rule="evenodd" d="M44.80 57.24L44.22 55.35L43.93 54.76L43.64 54.47L43.13 54.47L41.96 54.84L39.78 55.05L35.93 56.36L32.73 56.95L30.40 56.87L28.95 56.15L28.15 56.15L25.02 56.80L21.02 56.95L17.53 57.60L16.80 57.96L16.22 58.69L15.85 59.85L15.85 61.02L16.36 61.96L17.45 62.91L18.55 63.49L19.78 63.78L21.67 63.78L24.65 63.42L26.40 63.42L30.11 63.71L32.87 63.56L34.69 63.64L35.78 63.56L38.18 63.05L42.18 62.98L43.64 62.69L44.15 62.18L44.22 60.58L44.73 58.55ZM55.35 53.67L54.18 53.24L52.15 53.16L48.58 53.45L48.00 53.75L47.93 54.18L48.44 55.49L48.58 56.22L48.58 58.11L48.15 60.95L48.36 61.31L49.02 61.38L51.35 60.87L52.44 60.51L54.62 59.56L55.42 59.05L55.93 58.55L56.58 57.31L56.65 55.85L56.22 54.69ZM38.91 41.53L37.67 41.53L33.53 42.91L29.53 45.02L29.38 45.31L29.53 48.95L30.04 50.40L30.84 51.64L31.27 52.07L32.44 52.07L33.96 51.56L36.51 50.47L37.75 50.18L39.42 50.04L39.78 49.82L40.00 49.24L40.07 48.07L40.00 45.96L39.42 42.47L39.20 41.82ZM36.80 2.18L36.51 2.04L36.07 2.04L34.91 2.47L31.85 2.91L28.22 3.93L24.15 4.44L21.82 5.16L21.31 5.45L20.80 5.96L18.11 10.18L17.75 11.20L17.38 12.87L15.42 18.62L14.47 20.44L13.53 22.84L12.73 24.44L11.05 26.98L10.40 28.29L9.45 30.98L8.80 34.11L7.85 36.00L7.05 38.47L6.62 39.35L5.53 40.95L5.38 41.45L5.67 41.89L6.18 42.04L10.76 42.11L16.65 41.82L20.00 41.89L24.95 41.24L28.87 40.51L31.42 39.78L34.91 39.05L40.51 37.02L43.78 36.29L47.27 35.05L48.22 34.47L48.29 33.89L47.85 32.65L47.05 29.53L45.60 25.89L45.09 23.35L41.60 13.09L40.15 9.89L39.49 7.42L38.62 5.02L38.11 4.07ZM40.58 13.31L40.95 14.18L40.65 15.20L38.69 17.38L36.80 20.00L34.04 25.38L33.45 26.98L32.87 28.15L32.15 29.24L31.35 30.04L30.47 30.55L29.89 30.69L29.02 30.62L28.44 30.33L27.85 29.75L27.20 28.58L26.76 26.62L26.47 26.11L26.25 26.18L25.67 27.05L24.65 27.93L23.85 28.07L22.91 27.71L21.96 26.69L20.95 24.87L20.65 24.58L20.29 24.73L19.93 25.75L19.20 30.62L17.75 34.91L17.24 35.56L16.51 36.00L15.78 36.00L15.05 35.42L14.76 34.84L14.62 33.89L14.91 30.76L16.87 22.91L17.45 19.56L17.89 18.55L18.47 17.96L18.91 17.75L19.56 17.67L20.15 17.82L20.65 18.11L21.53 19.05L22.91 21.60L23.42 22.11L23.71 21.82L23.93 20.36L24.87 17.82L25.24 16.07L25.60 15.13L26.33 14.33L26.91 14.04L27.93 14.04L28.51 14.33L28.95 14.76L29.31 15.64L29.38 19.49L29.60 22.91L29.96 24.73L30.33 24.95L30.69 24.58L31.64 22.62L32.36 21.45L33.89 18.18L35.27 16.36L38.62 12.95L39.42 12.73L40.00 12.87ZM40.36 0.29L40.15 0.51L40.22 1.31L41.67 4.07L43.13 8.29L44.87 12.29L45.24 13.53L45.60 15.56L46.91 19.35L48.22 22.04L49.02 25.38L51.35 32.44L51.71 32.80L52.29 32.80L55.35 31.42L56.95 30.98L58.18 30.47L58.40 30.25L58.55 29.75L57.89 28.00L57.24 27.05L53.38 22.55L50.33 17.38L49.67 15.71L46.69 9.67L46.33 8.65L45.82 6.18L45.38 4.73L43.78 1.24L43.49 0.80L42.76 0.22L41.16 0.07Z"/>"#;

/// A tilted instant photo with a handwritten caption. Returns BGRA and its size in pixels.
pub fn polaroid(img: &Picture, caption: &str, sub: &str, tilt_deg: f32, k: f32) -> (Vec<u8>, u32, u32) {
    let (w, h, pad) = (176., 218., 14.);
    let mut card = Canvas::new(w, h, k * 1.5);
    card.rect(0., 0., w, h, 4., rgb(0xf1ece2, 1.));
    card.image(img, 9., 9., w - 18., w - 18., 2.);
    // a hint of gloss, and a thin shadow where the paper meets the picture
    card.grad(9., 9., w - 18., 60., 2., rgb(0xffffff, 0.12), rgb(0xffffff, 0.));
    card.stroke_rect(9., 9., w - 18., w - 18., 2., 0.6, rgb(0x000000, 0.22));
    card.text(caption, 11., 171., w - 22., hand(19.), rgb(0x17171d, 1.), Align::Left, 0.);
    card.text(sub, 11., 194., w - 22., sans(10.5), rgb(0x5c5a63, 1.), Align::Left, 0.);

    let mut out = Canvas::new(w + pad * 2., h + pad * 2., k);
    // soft shadow: a few faint, growing layers
    let rot = |dy: f32| {
        sk::Transform::from_scale(k, k).pre_translate(pad + w / 2., pad + h / 2. + dy).pre_rotate(tilt_deg).pre_translate(-w / 2., -h / 2.)
    };
    for i in 0..7 {
        let g = i as f32 * 1.4;
        if let Some(p) = Canvas::rrect(-g, -g, w + g * 2., h + g * 2., 5. + g) {
            let paint = sk::Paint { shader: sk::Shader::SolidColor(rgb(0, 0.055)), anti_alias: true, ..Default::default() };
            out.pm.fill_path(&p, &paint, sk::FillRule::Winding, rot(5.), None);
        }
    }
    let s = 1. / card.k;
    out.pm.draw_pixmap(0, 0, card.pm.as_ref(), &sk::PixmapPaint { quality: sk::FilterQuality::Bicubic, ..Default::default() }, rot(0.).pre_scale(s, s), None);
    let (pw, ph) = (out.pm.width(), out.pm.height());
    (out.bgra(), pw, ph)
}

/// A song as a picture to share: its cover on its own colours. `far` is the cover, blurred. Returns RGBA and its size.
pub fn song_card(img: &Picture, far: &Picture, title: &str, artist: &str) -> (Vec<u8>, u32, u32) {
    let (w, h) = (360., 460.);
    let mut c = Canvas::new(w, h, 3.);
    c.image(far, -50., 0., h, h, 0.);
    c.rect(0., 0., w, h, 0., rgb(0x0d0b0a, 0.52));
    let (x, y, s) = (40., 40., 280.);
    for i in 0..9 {
        let g = i as f32 * 2.2;
        c.rect(x - g, y - g + 9., s + g * 2., s + g * 2., 16. + g, rgb(0x000000, 0.045));
    }
    c.image(img, x, y, s, s, 16.);
    c.stroke_rect(x, y, s, s, 16., 0.8, rgb(0xffffff, 0.14));
    // a long name gets smaller letters before it gets cut
    let size = [25f32, 22., 19.].into_iter().find(|z| Canvas::measure(title, bold(*z)) <= s).unwrap_or(19.);
    c.text(title, x, 338. + (25. - size) * 0.5, s, bold(size), rgb(0xf8f3ea, 1.), Align::Left, 0.);
    c.text(artist, x, 371., s, sans(15.), rgb(0xf8f3ea, 0.74), Align::Left, 0.);
    c.icon(LAMP_MARK, 64., x - 5., 412., 25., 0xf8f3ea, 0.92);
    c.text("lamp", x + 21., 411., 80., hand(20.), rgb(0xf8f3ea, 0.92), Align::Left, 0.);
    let (pw, ph) = (c.pm.width(), c.pm.height());
    (c.rgba(), pw, ph)
}

/// A few lines of a song as a picture to share, on the colours of its cover. Returns RGBA and its size.
pub fn verse_card(img: &Picture, far: &Picture, lines: &[String], title: &str, artist: &str) -> (Vec<u8>, u32, u32) {
    let (w, m) = (400., 36.);
    // short lines get big letters
    let long = lines.iter().map(|l| Canvas::measure(l, bold(30.))).fold(0f32, f32::max);
    let f = bold(if long < w - m * 2. { 33. } else if long < (w - m * 2.) * 2.2 && lines.len() < 4 { 29. } else { 25. });
    let gap = f.size * 0.34;
    let tall: Vec<f32> = lines.iter().map(|l| Canvas::tall(l, w - m * 2., f)).collect();
    let words = tall.iter().sum::<f32>() + gap * (lines.len().max(1) - 1) as f32;
    let h = (m + 58. + 30. + words + 34. + 30.).max(300.);
    let mut c = Canvas::new(w, h, 3.);
    let s = w.max(h);
    c.image(far, (w - s) / 2., (h - s) / 2., s, s, 0.);
    c.rect(0., 0., w, h, 0., rgb(0x0d0b0a, 0.46));
    c.image(img, m, m, 52., 52., 8.);
    c.stroke_rect(m, m, 52., 52., 8., 0.8, rgb(0xffffff, 0.16));
    c.text(title, m + 66., m + 5., w - m * 2. - 66., bold(16.), rgb(0xf8f3ea, 1.), Align::Left, 0.);
    c.text(artist, m + 66., m + 27., w - m * 2. - 66., sans(13.5), rgb(0xf8f3ea, 0.74), Align::Left, 0.);
    let mut y = m + 58. + 30. + (h - (m + 58. + 30. + words + 34. + 30.)) / 2.;
    for (l, t) in lines.iter().zip(&tall) {
        c.lines(l, m, y, w - m * 2., 9, f, rgb(0xfdf9f1, 1.), Align::Left, 0.);
        y += t + gap;
    }
    c.icon(LAMP_MARK, 64., m - 5., h - 50., 25., 0xf8f3ea, 0.92);
    c.text("lamp", m + 21., h - 51., 80., hand(20.), rgb(0xf8f3ea, 0.92), Align::Left, 0.);
    let (pw, ph) = (c.pm.width(), c.pm.height());
    (c.rgba(), pw, ph)
}

/// What `year_card` says.
pub struct Year<'a> {
    pub title: &'a str,
    pub minutes: &'a str,
    pub plays: &'a str,
    pub artists: &'a [String],
    pub songs: &'a [(String, String, Option<Picture>)],
}
/// A year (or a month) of listening as one tall picture. `far` is the most played song's cover, blurred.
pub fn year_card(far: Option<&Picture>, y: &Year, accent: u32) -> (Vec<u8>, u32, u32) {
    let (w, h, m) = (360., 640., 30.);
    let cream = |a: f32| rgb(0xf8f3ea, a);
    let mut c = Canvas::new(w, h, 3.);
    c.rect(0., 0., w, h, 0., rgb(0x0a0a0b, 1.));
    if let Some(f) = far {
        c.image(f, -140., 0., h, h, 0.);
        c.rect(0., 0., w, h, 0., rgb(0x08080a, 0.62));
    }
    c.text(y.title, m, 26., w - m * 2., hand(50.), cream(1.), Align::Left, 0.);
    c.text(y.minutes, m, 104., w * 0.58, hand(58.), rgb(accent, 1.), Align::Left, 0.);
    c.text("minutes", m, 170., 150., sans(13.), cream(0.7), Align::Left, 0.);
    c.text(y.plays, 218., 120., w - 218. - m, hand(40.), cream(1.), Align::Left, 0.);
    c.text("songs played", 218., 170., 120., sans(13.), cream(0.7), Align::Left, 0.);
    let mut at = 214.;
    c.text("on repeat", m, at, 200., hand(24.), rgb(accent, 1.), Align::Left, 0.);
    at += 36.;
    for (t, by, pic) in y.songs.iter().take(4) {
        match pic {
            Some(p) => c.image(p, m, at, 44., 44., 7.),
            None => c.rect(m, at, 44., 44., 7., cream(0.12)),
        }
        c.text(t, m + 56., at + 3., w - m * 2. - 56., bold(15.), cream(1.), Align::Left, 0.);
        c.text(by, m + 56., at + 23., w - m * 2. - 56., sans(12.5), cream(0.7), Align::Left, 0.);
        at += 53.;
    }
    at += 10.;
    c.text("my people", m, at, 200., hand(24.), rgb(accent, 1.), Align::Left, 0.);
    at += 34.;
    for (i, a) in y.artists.iter().take(3).enumerate() {
        let size = if i == 0 { 26. } else { 20. };
        c.text(&a.to_lowercase(), m, at, w - m * 2., hand(size), cream(if i == 0 { 1. } else { 0.86 }), Align::Left, 0.);
        at += size + 6.;
    }
    c.icon(LAMP_MARK, 64., m - 5., h - 45., 25., 0xf8f3ea, 0.92);
    c.text("lamp", m + 21., h - 46., 80., hand(20.), cream(0.92), Align::Left, 0.);
    let (pw, ph) = (c.pm.width(), c.pm.height());
    (c.rgba(), pw, ph)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_draws_and_clips() {
        let mut c = Canvas::new(100., 30., 2.);
        let full = c.text("a long title that will not fit in here", 4., 4., 60., sans(14.), rgb(0xffffff, 1.), Align::Left, 0.);
        assert!(full > 60.);
        let px = c.rgba();
        let lit = |x0: usize, x1: usize| (0..60).any(|y| (x0..x1).any(|x| px[(y * 200 + x) * 4 + 3] > 20));
        assert!(lit(8, 100));
        assert!(!lit(130, 200)); // nothing past the box
    }
}
