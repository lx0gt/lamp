//! A song as a picture, to paste anywhere.

use crate::*;
use lamp_shelf::canvas::{song_card, Picture};

impl Lamp {
    pub(crate) fn copy_card(&mut self, t: Track, cx: &mut Context<Self>) {
        let Some(u) = t.artwork.clone() else { return self.toast("this one has no cover", cx) };
        let job = rt().spawn_blocking(move || -> anyhow::Result<Vec<u8>> {
            let art = art::square(&art::bytes(&art::sized(&u, 1200))?, 900)?;
            let pic = Picture::from_rgba(art.as_raw(), 900, 900).ok_or_else(|| anyhow::anyhow!("the cover can't be read"))?;
            // the wall behind it: the cover itself, far out of focus
            let far = image::imageops::blur(&image::imageops::resize(&art, 36, 36, image::imageops::FilterType::Triangle), 3.2);
            let far = image::imageops::resize(&far, 540, 540, image::imageops::FilterType::CatmullRom);
            let far = Picture::from_rgba(far.as_raw(), 540, 540).ok_or_else(|| anyhow::anyhow!("the cover can't be read"))?;
            let (px, w, h) = song_card(&pic, &far, &t.title, &t.artist_line());
            let mut out = Vec::new();
            image::RgbaImage::from_raw(w, h, px).ok_or_else(|| anyhow::anyhow!("no picture"))?.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)?;
            Ok(out)
        });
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
