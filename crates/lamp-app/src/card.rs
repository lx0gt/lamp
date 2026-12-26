//! A song as a picture, to paste anywhere.

use crate::*;
use lamp_shelf::canvas::{song_card, verse_card, year_card, Picture, Year};

/// 1234567 as 1,234,567
fn commas(n: u64) -> String {
    let s = n.to_string();
    s.chars().enumerate().flat_map(|(i, c)| (i > 0 && (s.len() - i) % 3 == 0).then_some(',').into_iter().chain([c])).collect()
}
/// A cover as the wall behind a picture: far out of focus.
fn far(art: &image::RgbaImage) -> anyhow::Result<Picture> {
    let far = image::imageops::blur(&image::imageops::resize(art, 36, 36, image::imageops::FilterType::Triangle), 3.2);
    let far = image::imageops::resize(&far, 540, 540, image::imageops::FilterType::CatmullRom);
    Picture::from_rgba(far.as_raw(), 540, 540).ok_or_else(|| anyhow::anyhow!("the cover can't be read"))
}
fn png((px, w, h): (Vec<u8>, u32, u32)) -> anyhow::Result<Vec<u8>> {
    let mut out = Vec::new();
    image::RgbaImage::from_raw(w, h, px).ok_or_else(|| anyhow::anyhow!("no picture"))?.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)?;
    Ok(out)
}
fn year_png(s: &store::Stats, title: &str, accent: u32) -> anyhow::Result<Vec<u8>> {
    let mut wall = None;
    let songs: Vec<_> = s
        .songs
        .iter()
        .take(4)
        .map(|(t, _)| {
            // a cover that won't load leaves its place empty
            let art = t.artwork.as_ref().and_then(|u| art::square(&art::bytes(&art::sized(u, 226)).ok()?, 132).ok());
            if let (None, Some(a)) = (&wall, &art) {
                wall = far(a).ok();
            }
            (t.title.clone(), t.artist_line(), art.and_then(|a| Picture::from_rgba(a.as_raw(), 132, 132)))
        })
        .collect();
    let artists: Vec<String> = s.artists.iter().map(|a| a.0.clone()).collect();
    png(year_card(wall.as_ref(), &Year { title, minutes: &commas(s.minutes), plays: &commas(s.plays as u64), artists: &artists, songs: &songs }, accent))
}

/// The line at this moment and up to three after it, as long as they're sung in one go.
fn together(l: &[lyrics::Line], at: f64) -> Vec<String> {
    let from = l.iter().position(|x| (x.at - at).abs() < 0.05).unwrap_or(0);
    let mut out: Vec<String> = vec![];
    for (i, x) in l.iter().enumerate().skip(from).take(4) {
        let late = i > from && x.at - l[i - 1].end.unwrap_or(l[i - 1].at + 4.) > 2.5;
        if x.text.trim().is_empty() || late {
            break;
        }
        out.push(x.text.trim().to_string());
    }
    out
}

impl Lamp {
    pub(crate) fn copy_card(&mut self, t: Track, cx: &mut Context<Self>) {
        let Some(u) = t.artwork.clone() else { return self.toast("this one has no cover", cx) };
        let job = rt().spawn_blocking(move || -> anyhow::Result<Vec<u8>> {
            let art = art::square(&art::bytes(&art::sized(&u, 1200))?, 900)?;
            let pic = Picture::from_rgba(art.as_raw(), 900, 900).ok_or_else(|| anyhow::anyhow!("the cover can't be read"))?;
            png(song_card(&pic, &far(&art)?, &t.title, &t.artist_line()))
        });
        self.hand_out(job, cx);
    }
    /// The visual, as it is on screen right now.
    pub(crate) fn copy_visual(&mut self, cx: &mut Context<Self>) {
        let Some(i) = self.im.visual() else { return };
        let job = rt().spawn_blocking(move || {
            let (size, px) = (i.size(0), i.as_bytes(0).ok_or_else(|| anyhow::anyhow!("no picture"))?);
            let px = px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
            png((px, i32::from(size.width) as u32, i32::from(size.height) as u32))
        });
        self.hand_out(job, cx);
    }
    /// These words and the ones that belong to them, as a picture. `at`: when they're sung.
    pub(crate) fn copy_words(&mut self, at: f64, cx: &mut Context<Self>) {
        let (Some(t), Some((_, lyrics::Lyrics::Synced(l)))) = (self.queue.current().cloned(), &self.lyrics) else { return };
        let lines = together(l, at);
        let Some(u) = t.artwork.clone().filter(|_| !lines.is_empty()) else { return self.toast("this one has no cover", cx) };
        let job = rt().spawn_blocking(move || -> anyhow::Result<Vec<u8>> {
            let art = art::square(&art::bytes(&art::sized(&u, 400))?, 300)?;
            let pic = Picture::from_rgba(art.as_raw(), 300, 300).ok_or_else(|| anyhow::anyhow!("the cover can't be read"))?;
            png(verse_card(&pic, &far(&art)?, &lines, &t.title, &t.artist_line()))
        });
        self.hand_out(job, cx);
    }
    /// The year (or month) on the listening page, as a picture.
    pub(crate) fn copy_year(&mut self, cx: &mut Context<Self>) {
        use chrono::Datelike;
        let Some(s) = self.stats.clone().filter(|s| s.plays > 0) else { return };
        let title = if self.stats_year { format!("my {}", chrono::Local::now().year()) } else { "my month".into() };
        let accent = self.palette[0];
        let job = rt().spawn_blocking(move || year_png(&s, &title, accent));
        self.hand_out(job, cx);
    }
    fn hand_out(&mut self, job: tokio::task::JoinHandle<anyhow::Result<Vec<u8>>>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let made = job.await;
            let _ = this.update(cx, |this, cx| match made {
                Ok(Ok(png)) => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_image(&gpui::Image::from_bytes(gpui::ImageFormat::Png, png)));
                    this.toast("picture copied, paste it anywhere", cx);
                }
                e => {
                    tracing::warn!("song picture: {e:?}");
                    this.toast("couldn't make the picture", cx);
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// cargo test -p lamp-app --bins verse_picture -- --ignored: writes /tmp/out/verse*.png
    #[test]
    #[ignore]
    fn verse_picture() {
        let art = art::square(&std::fs::read("/tmp/show/c.png").unwrap(), 300).unwrap();
        let p = Picture::from_rgba(art.as_raw(), 300, 300).unwrap();
        for (i, l) in [vec!["I left the kitchen light on", "so you could find your way home"], vec!["نسم علينا الهوى", "من مفرق الوادي"], vec!["a line of words so long that nobody could ever hope to fit it", "short", "and then another one that goes on and on", "and the end"]].iter().enumerate() {
            let l: Vec<String> = l.iter().map(|s| s.to_string()).collect();
            std::fs::write(format!("/tmp/out/verse{i}.png"), png(verse_card(&p, &far(&art).unwrap(), &l, "Night Drive", "Midnite, LX22")).unwrap()).unwrap();
        }
    }
    /// cargo test -p lamp-app --bins year_picture -- --ignored: needs the internet, writes /tmp/out/year.png
    #[test]
    #[ignore]
    fn year_picture() {
        let yt = YouTubeMusic::new(None).unwrap();
        let hits: Vec<Track> = ["SAKAR Heisenberg slayyyter", "حسين الجسمي بشرة خير", "The Weeknd Blinding Lights", "Mitski My Love Mine All Mine"]
            .iter()
            .filter_map(|q| rt().block_on(yt.search_tracks(q)).ok()?.into_iter().next())
            .collect();
        let s = store::Stats { plays: 3127, minutes: 11482, artists: hits.iter().map(|t| (t.artist_line(), 9, None)).collect(), songs: hits.into_iter().map(|t| (t, 3)).collect(), ..Default::default() };
        std::fs::write("/tmp/out/year.png", year_png(&s, "my 2026", 0xffb86b).unwrap()).unwrap();
    }
    #[test]
    fn big_numbers_are_readable() {
        let l = |at: f64, text: &str| lyrics::Line { at, text: text.into(), end: Some(at + 2.), words: vec![], back: vec![], right: false, under: String::new() };
        let song = [l(1., "a"), l(4., "b"), l(12., "c"), l(14.5, ""), l(16., "d")];
        assert_eq!(together(&song, 1.), ["a", "b"]);
        assert_eq!(together(&song, 12.), ["c"]);
        assert_eq!([0, 999, 1000, 1234567].map(commas), ["0", "999", "1,000", "1,234,567"]);
    }
}
