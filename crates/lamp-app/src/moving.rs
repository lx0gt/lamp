//! The top of an artist's page: their own film (or a wide photo) with their name the way they write it; and albums whose
//! cover moves. Both as Apple Music shows them, whatever service you play from.

use crate::find::Place;
use crate::ui::*;
use crate::*;
use lamp_motion::{cut, Cut, Found, Player};

/// What's known about a place, kept for a week.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct Known {
    found: Found,
    /// YouTube Music's wide picture, for artists Apple has nothing for
    wide: Option<String>,
}

#[derive(Default)]
pub(crate) struct Moving {
    place: Option<Place>,
    film: Option<Player>,
    /// what shows: a film's latest picture, or the photo
    img: Option<Arc<gpui::RenderImage>>,
    photo: Option<Arc<image::RgbaImage>>,
    logo: Option<(Arc<gpui::RenderImage>, f32)>,
    cut: Cut,
    /// there will be a picture, it's on its way
    coming: bool,
}

struct Kept;
impl lamp_motion::Keep for Kept {
    fn get(&self, key: &str) -> Option<Vec<u8>> {
        store::get_bytes("film", key)
    }
    fn put(&self, key: &str, film: &[u8]) {
        store::put_bytes("film", key, film);
    }
}

/// Lettering made for a white page can't be read on a dark one: it's turned white. And nothing empty is left round it.
fn on_dark(mut l: image::RgbaImage) -> image::RgbaImage {
    let (mut sum, mut n, mut grey) = (0u64, 0u64, 0u64);
    let mut b = [u32::MAX, u32::MAX, 0, 0];
    for (x, y, p) in l.enumerate_pixels() {
        if p[3] > 40 {
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
            sum += (p[0] as u64 * 30 + p[1] as u64 * 59 + p[2] as u64 * 11) / 100;
            grey += (p.0[..3].iter().max().unwrap() - p.0[..3].iter().min().unwrap() < 40) as u64;
            n += 1;
        }
    }
    if n == 0 {
        return l;
    }
    if sum / n < 80 && grey * 10 > n * 8 {
        l.pixels_mut().for_each(|p| p.0 = [255, 255, 255, p[3]]);
    }
    image::imageops::crop_imm(&l, b[0], b[1], b[2] - b[0] + 1, b[3] - b[1] + 1).to_image()
}

impl Lamp {
    /// Look for a place's film and lettering. Nothing waits for it.
    pub(crate) fn find_moving(&mut self, place: &Place, cx: &mut Context<Self>) {
        let old = std::mem::take(&mut self.mov);
        let gone: Vec<_> = old.img.into_iter().chain(old.logo.map(|l| l.0)).collect();
        cx.defer(move |cx| gone.into_iter().for_each(|i| cx.drop_image(i, None)));
        self.mov.place = Some(place.clone());
        let (kind, key) = match place {
            Place::Artist(n) => ("artist", n.to_lowercase()),
            Place::Album { name, artist } => ("album", format!("{name}\u{1}{artist}").to_lowercase()),
            Place::Mood(_) => return,
        };
        let known: Option<Known> = store::get(&format!("moving-{kind}"), &key, 24 * 7);
        self.mov.coming = known.as_ref().is_none_or(|k| k.found.wide.is_some() || k.found.photo.is_some() || k.wide.is_some());
        let (p, y) = (place.clone(), self.ytm.clone());
        let look = async move {
            let k = match known {
                Some(k) => k,
                None => {
                    let p2 = p.clone();
                    let found = rt()
                        .spawn_blocking(move || match &p2 {
                            Place::Artist(n) => lamp_motion::artist(n),
                            Place::Album { name, artist } => lamp_motion::album(name, artist),
                            _ => Ok(Default::default()),
                        })
                        .await;
                    let failed = !matches!(&found, Ok(Ok(_)));
                    if let Ok(Err(e)) = &found {
                        tracing::info!("nothing moving for {p:?}: {e:#}");
                    }
                    let mut k = Known { found: found.ok().and_then(|f| f.ok()).unwrap_or_default(), wide: None };
                    if let (Place::Artist(n), None, None) = (&p, &k.found.wide, &k.found.photo) {
                        let n = n.clone();
                        k.wide = rt().spawn(async move { y.artist_wide(&n).await.ok().flatten() }).await.ok().flatten();
                    }
                    if !failed {
                        store::put(&format!("moving-{kind}"), &key, &k);
                    }
                    k
                }
            };
            // the pictures that stand still
            let k2 = k.clone();
            let artist = matches!(p, Place::Artist(_));
            let still = rt().spawn_blocking(move || {
                let open = |url: &str| Some(image::load_from_memory(&art::bytes(url).ok()?).ok()?.to_rgba8());
                let logo = k2.found.logo.as_ref().and_then(|l| open(&l.at(1400, "png"))).map(on_dark);
                let photo = artist
                    .then(|| {
                        let own = k2.found.wide.as_ref().and_then(|f| f.still.as_ref()).or(k2.found.photo.as_ref()).map(|p| p.at(1920, "jpg"));
                        open(&own.or(k2.wide.map(|w| match w.rfind("=w") { Some(i) => format!("{}=w1920-h800-p-l90-rj", &w[..i]), None => w }))?)
                    })
                    .flatten();
                (logo, photo)
            });
            let (logo, photo) = still.await.unwrap_or_default();
            (k.found, logo, photo)
        };
        let place = place.clone();
        cx.spawn(async move |this, cx| {
            let (found, logo, photo) = look.await;
            let _ = this.update(cx, |this, cx| {
                if this.mov.place.as_ref() != Some(&place) {
                    return;
                }
                this.mov.logo = logo.map(|l| (l.width() as f32 / l.height().max(1) as f32, l)).map(|(a, l)| (art::to_image(l), a));
                this.mov.photo = photo.map(Arc::new);
                this.mov.coming = false;
                let artist = matches!(place, Place::Artist(_));
                let film = if artist { found.wide } else { found.square };
                if let Some(f) = film.filter(|_| !this.settings.easy) {
                    let tx = this.msg_tx.clone();
                    this.mov.film = Some(Player::start(&f.at, if artist { 1280 } else { 540 }, Kept, move || {
                        let _ = tx.try_send(Msg::Frame);
                    }));
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Once per redraw: the film's next picture, or the photo cut to size.
    pub(crate) fn run_moving(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on = self.page == Page::Place && !self.im.on;
        if let Some(p) = self.spot.as_ref().map(|s| s.place.clone()).filter(|p| on && self.mov.place.as_ref() != Some(p)) {
            self.find_moving(&p, cx);
        }
        if let Some(f) = &self.mov.film {
            f.set_on(on);
        }
        if !on {
            return;
        }
        let artist = matches!(self.mov.place, Some(Place::Artist(_)));
        let c = if artist { Cut { shape: ((self.wide / top_height(self.wide)) * 50.).round() / 50., melt: 0.46 } } else { Cut { shape: 1., melt: 0. } };
        let new = c != self.mov.cut;
        self.mov.cut = c;
        let next = match &self.mov.film {
            Some(f) => {
                f.set_cut(c);
                f.take()
            }
            None => None,
        };
        let next = next.or_else(|| {
            let p = self.mov.photo.as_ref().filter(|_| artist && (self.mov.img.is_none() || new))?;
            Some(cut(p, p.width() as usize, p.height() as usize, c))
        });
        if let Some(i) = next.and_then(|f| art::from_bgra(f.px, f.w, f.h)) {
            if let Some(old) = self.mov.img.replace(i) {
                let _ = window.drop_image(old);
            }
        }
    }

    pub(crate) fn moving_cover(&self) -> Option<Arc<gpui::RenderImage>> {
        matches!(self.mov.place, Some(Place::Album { .. })).then(|| self.mov.img.clone()).flatten()
    }

    pub(crate) fn has_top(&self) -> bool {
        self.mov.img.is_some() || self.mov.logo.is_some() || self.mov.coming
    }
    /// An artist's page starts with them. None: there's no picture wide enough.
    pub(crate) fn artist_top(&mut self, name: &str, sub: &str, tracks: &Arc<Vec<Track>>, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if !self.has_top() {
            return None;
        }
        let (w, h) = (self.wide, top_height(self.wide));
        let ready = !tracks.is_empty();
        let (a1, a2) = (tracks.clone(), tracks.clone());
        // as big as it looks good: wide ones by their width, stacked ones by their height
        let title = match &self.mov.logo {
            Some((i, a)) => {
                let lh = (w * 0.44 / a).min(h * 0.34).min((w * h * 0.055 / a).sqrt() * 1.25);
                img(i.clone()).w(px(lh * a)).h(px(lh)).into_any_element()
            }
            None if self.mov.coming => div().h(px(70.)).into_any_element(),
            None => {
                let n = name.chars().count();
                hand(if n > 26 { 50. } else if n > 14 { 74. } else { 96. }).max_w(px(w * 0.8)).line_clamp(2).text_ellipsis().child(name.to_string()).into_any_element()
            }
        };
        Some(
            div()
                .relative()
                .flex_none()
                .w_full()
                .h(px(h))
                .mb(px(18.))
                .when_some(self.mov.img.clone(), |d, i| {
                    let pic = div().absolute().size_full().child(img(i).size_full().object_fit(gpui::ObjectFit::Cover).rounded_t(px(20.)));
                    d.child(arrive("moving-in", pic))
                })
                .child(
                    div()
                        .absolute()
                        .left(px(26.))
                        .right(px(26.))
                        .bottom(px(4.))
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(14.))
                        .child(title)
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(solid("hero-play", Some("play"), "play").when(!ready, |d| d.opacity(0.4)).on_click(cx.listener(move |this, _, _, cx| this.play_list(a1.to_vec(), 0, cx))))
                                .child(button("hero-shuf", "shuffle").h(px(40.)).rounded(px(14.)).child(icon("shuffle", 15.)).when(!ready, |d| d.opacity(0.4)).on_click(cx.listener(move |this, _, _, cx| this.play_shuffled(a2.to_vec(), cx))))
                                .child(muted(13.5).pl(px(6.)).min_w_0().truncate().child(sub.to_string())),
                        ),
                )
                .into_any_element(),
        )
    }
}

fn top_height(w: f32) -> f32 {
    (w * 0.40).clamp(250., 470.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn black_lettering_turns_white() {
        let l = image::RgbaImage::from_fn(60, 30, |x, y| if (10..40).contains(&x) && (5..25).contains(&y) { image::Rgba([10, 10, 12, 255]) } else { image::Rgba([0; 4]) });
        let o = on_dark(l);
        assert_eq!((o.width(), o.height(), o.get_pixel(3, 3).0), (30, 20, [255; 4]));
        // colours stay
        let red = on_dark(image::RgbaImage::from_pixel(20, 10, image::Rgba([150, 0, 0, 255])));
        assert_eq!(red.get_pixel(3, 3).0, [150, 0, 0, 255]);
    }
}
