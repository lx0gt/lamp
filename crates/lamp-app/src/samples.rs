//! What's on the buttons where you pick a look: no drawings of it, the thing itself. The covers are drawn by what draws
//! them on the page, with the songs around you; a video's looks are a still of this song's own video, put through the
//! same filters as the video.

use crate::*;
use image::{Rgb32FImage, RgbaImage};

/// Width and height of a button's picture, twice what it's shown at.
pub(crate) const COVER: (u32, u32) = (200, 148);
pub(crate) const STILL: (u32, u32) = (176, 122);

#[derive(Default)]
pub(crate) struct Samples {
    /// what the pictures are of: the covers around the song, a still of its video, the colour
    of: (Vec<String>, Option<String>, u32),
    got: HashMap<String, Arc<gpui::RenderImage>>,
    busy: bool,
    /// the cover out of focus, kept warm and as it is
    room: Option<(usize, [Arc<gpui::RenderImage>; 2])>,
}

type Mat = [[f32; 3]; 3];
fn times(m: &Mat, c: [f32; 3]) -> [f32; 3] {
    m.map(|r| r[0] * c[0] + r[1] * c[1] + r[2] * c[2])
}
// the same sums a browser does
fn saturate(s: f32) -> Mat {
    [[0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s], [0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s], [0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s]]
}
fn sepia(a: f32) -> Mat {
    let k = 1. - a;
    [[0.393 + 0.607 * k, 0.769 - 0.769 * k, 0.189 - 0.189 * k], [0.349 - 0.349 * k, 0.686 + 0.314 * k, 0.168 - 0.168 * k], [0.272 - 0.272 * k, 0.534 - 0.534 * k, 0.131 + 0.869 * k]]
}
fn turn(deg: f32) -> Mat {
    let (s, c) = deg.to_radians().sin_cos();
    [
        [0.213 + c * 0.787 - s * 0.213, 0.715 - c * 0.715 - s * 0.715, 0.072 - c * 0.072 + s * 0.928],
        [0.213 - c * 0.213 + s * 0.143, 0.715 + c * 0.285 + s * 0.140, 0.072 - c * 0.072 - s * 0.283],
        [0.213 - c * 0.213 - s * 0.787, 0.715 - c * 0.715 + s * 0.715, 0.072 + c * 0.928 + s * 0.072],
    ]
}
fn contrast(k: f32, c: [f32; 3]) -> [f32; 3] {
    c.map(|v| (v - 0.5) * k + 0.5)
}
fn bright(k: f32, c: [f32; 3]) -> [f32; 3] {
    c.map(|v| v * k)
}
fn held(c: [f32; 3]) -> [f32; 3] {
    c.map(|v| v.clamp(0., 1.))
}

/// A still the way `look` shows it: see FILMS and OVER in ytm_bridge.js.
fn develop(still: &RgbaImage, look: &str, hue: f32) -> RgbaImage {
    let (w, h) = still.dimensions();
    let mut p = Rgb32FImage::from_fn(w, h, |x, y| { let c = still.get_pixel(x, y).0; image::Rgb([c[0] as f32 / 255., c[1] as f32 / 255., c[2] as f32 / 255.]) });
    if look == "vhs" {
        // tape smears colour sideways
        let src = image::imageops::blur(&p, 0.8);
        let wide = image::imageops::blur(&p, 2.6);
        for (x, y, c) in p.enumerate_pixels_mut() {
            let (a, b) = (src.get_pixel(x, y).0, wide.get_pixel(x.saturating_sub(3), y).0);
            let (l, m) = (0.3 * a[0] + 0.59 * a[1] + 0.11 * a[2], 0.3 * b[0] + 0.59 * b[1] + 0.11 * b[2]);
            c.0 = std::array::from_fn(|k| l + b[k] - m);
        }
    }
    let noise = |x: u32, y: u32| { let n = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263)); ((n ^ (n >> 13)).wrapping_mul(1274126177) >> 16 & 255) as f32 / 255. - 0.5 };
    for (x, y, c) in p.enumerate_pixels_mut() {
        let (u, v) = (x as f32 / w as f32 * 2. - 1., y as f32 / h as f32 * 2. - 1.);
        let far = (u * u * 0.7 + v * v).sqrt();
        c.0 = held(match look {
            "noir" => bright(0.92, held(contrast(1.25, times(&saturate(0.), c.0)))),
            "tint" => bright(0.9, held(times(&saturate(2.2), held(times(&turn(hue), held(times(&sepia(1.), times(&saturate(0.), c.0)))))))),
            "film" => { let k = bright(0.96, held(times(&saturate(0.86), held(contrast(1.12, times(&sepia(0.28), c.0)))))); let g = noise(x, y) * 0.05; k.map(|k| (k + g) * (1. - 0.60 * ((far - 0.5) / 0.7).clamp(0., 1.))) }
            "vhs" => { let k = times(&turn(-6.), held(contrast(1.08, held(times(&saturate(1.5), c.0))))); let l = if y % 3 == 0 { 0.80 } else { 1. }; let g = noise(x / 3, y) * 0.06; k.map(|k| (k + g) * l) }
            "digicam" => { let k = times(&turn(-4.), held(bright(1.07, held(times(&saturate(1.28), held(contrast(1.22, c.0))))))); let d = ((u.abs().max(v.abs()) - 0.55) / 0.45).clamp(0., 1.).powi(2) * 0.55; std::array::from_fn(|i| k[i] * (1. - d) + [0.02, 0.05, 0.13][i] * d) }
            "dream" => contrast(0.94, held(bright(1.06, held(times(&saturate(1.22), c.0))))),
            _ => c.0,
        });
    }
    if look == "dream" {
        let soft = image::imageops::blur(&p, 7.);
        for (x, y, c) in p.enumerate_pixels_mut() {
            let s = held(times(&saturate(1.35), held(bright(1.28, soft.get_pixel(x, y).0))));
            c.0 = std::array::from_fn(|k| c.0[k] * 0.54 + s[k] * 0.46);
        }
    }
    let mut out = RgbaImage::from_fn(w, h, |x, y| { let c = p.get_pixel(x, y).0; image::Rgba([(c[0] * 255.) as u8, (c[1] * 255.) as u8, (c[2] * 255.) as u8, 255]) });
    if look == "polaroid" {
        // the picture on its card, on the dark
        let (cw, ch) = (w * 3 / 4, h * 9 / 10);
        let (pw, ph) = (cw - cw / 9, ch * 3 / 4);
        let small = image::imageops::resize(still, pw, pw * h / w, image::imageops::FilterType::Triangle);
        let small = image::imageops::crop_imm(&small, 0, (small.height().saturating_sub(ph)) / 2, pw, ph.min(small.height())).to_image();
        out = RgbaImage::from_pixel(w, h, image::Rgba([16, 15, 15, 255]));
        let (x0, y0) = ((w - cw) / 2, (h - ch) / 2);
        for y in 0..ch { for x in 0..cw { let g = (noise(x, y) * 7.) as i32; out.put_pixel(x0 + x, y0 + y, image::Rgba([(243 + g).clamp(0, 255) as u8, (237 + g).clamp(0, 255) as u8, (224 + g).clamp(0, 255) as u8, 255])); } }
        image::imageops::replace(&mut out, &small, (x0 + cw / 18) as i64, (y0 + cw / 18) as i64);
    }
    out
}

/// Every way the covers can stand, small. Needs the graphics card, like the page does.
fn stand(covers: &[RgbaImage], name: &str, accent: u32) -> anyhow::Result<Vec<(String, RgbaImage)>> {
    use lamp_shelf::flow::{Flow, Style, STYLES};
    let mut f = Flow::new()?;
    (f.accent, f.playing, f.through) = (accent, true, 0.35);
    let n = covers.len();
    f.go(n / 2, n);
    let mut out = vec![];
    for named in [false, true] {
        for (i, c) in covers.iter().enumerate() {
            let mut c = c.clone();
            if named {
                stage::write_on(&mut c, name);
            }
            f.set_picture(i, i as u64 * 2 + named as u64 + 1, c.as_raw(), c.width(), c.height());
        }
        for (style, key) in STYLES.into_iter().filter(|s| (s.0 == Style::Tape) == named) {
            (f.style, f.named) = (style, named);
            for _ in 0..90 {
                f.step(1. / 30.);
            }
            let (w, h) = (COVER.0 * 2, COVER.1 * 2);
            let mut px = f.render(w, h)?;
            for p in px.chunks_exact_mut(4) {
                // it comes see-through, blue first
                let a = p[3] as f32 / 255.;
                let g = |v: u8| (v as f32 * a + 13. * (1. - a)) as u8;
                let c = [g(p[2]), g(p[1]), g(p[0]), 255];
                p.copy_from_slice(&c);
            }
            if let Some(i) = RgbaImage::from_raw(w, h, px) {
                out.push((key.to_string(), image::imageops::resize(&i, COVER.0, COVER.1, image::imageops::FilterType::Triangle)));
            }
        }
    }
    Ok(out)
}

fn make(covers: Vec<String>, name: String, still: Option<String>, accent: u32) -> Vec<(String, RgbaImage)> {
    let mut out = vec![];
    let pics: Vec<RgbaImage> = covers.iter().filter_map(|u| art::bytes(&art::sized(u, 600)).and_then(|b| art::square(&b, lamp_shelf::flow::PIC)).ok()).collect();
    if !pics.is_empty() {
        match stand(&pics, &name, accent) {
            Ok(l) => out.extend(l),
            Err(e) => tracing::warn!("pictures for the buttons: {e:#}"),
        }
    }
    let (w, h) = STILL;
    let fill = |i: image::DynamicImage| i.resize_to_fill(w, h, image::imageops::FilterType::Triangle).to_rgba8();
    let pic = still.and_then(|u| art::bytes(&u).ok()).and_then(|b| image::load_from_memory(&b).ok()).map(|i| fill(art::unboxed(i))).or_else(|| pics.get(pics.len() / 2).map(|p| fill(p.clone().into())));
    if let Some(p) = pic {
        let hue = clip::hue_of(accent) - 40.;
        for k in ["", "noir", "tint", "film", "vhs", "digicam", "dream", "polaroid"] {
            out.push((format!("film {k}"), develop(&p, k, hue)));
        }
    }
    out
}

impl Lamp {
    /// Ask for the pictures of what's on now, if they're of something else.
    pub(crate) fn run_samples(&mut self, cx: &mut Context<Self>) {
        let q = self.queue.tracks();
        let i = self.queue.current_index().unwrap_or(0);
        let mut covers: Vec<String> = (i.saturating_sub(2)..(i + 3).min(q.len())).map(|k| q[k].artwork.clone().unwrap_or_else(|| art::BLANK.into())).collect();
        // the song in the middle, whatever is around it
        let own = q.get(i).and_then(|t| t.artwork.clone()).unwrap_or_else(|| art::BLANK.into());
        let before = i.min(2);
        while covers.len() < 5 { covers.push(own.clone()) }
        covers.rotate_right(2 - before);
        let still = self.clip_still();
        let of = (covers, still, self.accent);
        if self.samples.of == of || self.samples.busy {
            return;
        }
        (self.samples.busy, self.samples.of) = (true, of.clone());
        let name = q.get(i).map(|t| t.title.clone()).unwrap_or_else(|| "lamp".into());
        let job = rt().spawn_blocking(move || make(of.0, name, of.1, of.2).into_iter().map(|(k, i)| (k, art::to_image(i))).collect::<Vec<_>>());
        cx.spawn(async move |this, cx| {
            let l = job.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.samples.busy = false;
                this.samples.got.extend(l);
                cx.notify();
            });
        })
        .detach();
    }
    /// What the room is lit with: the cover out of focus, as it is or kept warm.
    pub(crate) fn room_sample(&mut self, warm: bool) -> Option<Arc<gpui::RenderImage>> {
        let (_, _, real, kept) = self.now_art()?;
        let of = Arc::as_ptr(real) as usize;
        if self.samples.room.as_ref().is_none_or(|r| r.0 != of) {
            let n = room::TINY;
            let pic = |t: &room::Tiny| art::from_bgra(t.iter().flat_map(|c| [c[2] as u8 / 2 + 5, c[1] as u8 / 2 + 5, c[0] as u8 / 2 + 5, 255]).collect(), n, n);
            self.samples.room = Some((of, [pic(real)?, pic(kept)?]));
        }
        self.samples.room.as_ref().map(|r| r.1[warm as usize].clone())
    }
    pub(crate) fn sample(&self, k: &str) -> gpui::AnyElement {
        match self.samples.got.get(k) {
            Some(i) => img(i.clone()).size_full().object_fit(gpui::ObjectFit::Cover).into_any_element(),
            None => ui::ghost(SharedString::from(format!("sample {k}")), None, 70., 0.),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Writes them to look at: SAMPLES=dir STILL=picture cargo test -p lamp-app --bins every_look -- --nocapture
    #[test]
    fn every_look_is_its_own() {
        let still = match std::env::var("STILL") {
            Ok(p) => image::open(p).unwrap().resize_to_fill(STILL.0, STILL.1, image::imageops::FilterType::Triangle).to_rgba8(),
            _ => RgbaImage::from_fn(STILL.0, STILL.1, |x, y| image::Rgba([(x * 255 / STILL.0) as u8, (y * 255 / STILL.1) as u8, 120, 255])),
        };
        let all: Vec<_> = ["", "noir", "tint", "film", "vhs", "digicam", "dream", "polaroid"].iter().map(|k| (k, develop(&still, k, 200.))).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|b| a.1 != b.1), "{}", a.0);
            if let Ok(d) = std::env::var("SAMPLES") {
                a.1.save(format!("{d}/film_{}.png", a.0)).unwrap();
            }
        }
        let grey = all[1].1.pixels().all(|p| p[0].abs_diff(p[2]) < 3);
        assert!(grey && all[0].1 == still);
    }
}
