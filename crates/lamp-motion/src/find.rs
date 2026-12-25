//! What Apple Music's public pages (the ones anyone can open in a browser) show at the top of an artist or an album.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

/// A picture that comes in any size.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pic {
    url: String,
    crop: String,
    pub w: u32,
    pub h: u32,
}
impl Pic {
    /// Its address at `w` pixels across, "png" or "jpg".
    pub fn at(&self, w: u32, kind: &str) -> String {
        let w = w.min(self.w.max(1));
        let h = (w as f32 * self.h as f32 / self.w.max(1) as f32).round().max(1.) as u32;
        self.url.replace("{w}", &w.to_string()).replace("{h}", &h.to_string()).replace("{c}", &self.crop).replace("{f}", kind)
    }
    pub fn shape(&self) -> f32 {
        self.w as f32 / self.h.max(1) as f32
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Film {
    /// its playlist
    pub at: String,
    pub still: Option<Pic>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Found {
    /// the artist's name the way they write it
    pub logo: Option<Pic>,
    pub wide: Option<Film>,
    pub square: Option<Film>,
    /// a wide photo, for artists without a film
    pub photo: Option<Pic>,
}

fn page(url: &str) -> anyhow::Result<Vec<Value>> {
    let text = ureq::get(url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .config()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .call()?
        .into_body()
        .with_config()
        .limit(12 * 1024 * 1024)
        .read_to_string()?;
    items(&text)
}
/// Everything on such a page, top first.
fn items(html: &str) -> anyhow::Result<Vec<Value>> {
    let gone = || anyhow::anyhow!("the page is built differently now");
    let from = html.find("id=\"serialized-server-data\"").ok_or_else(gone)?;
    let rest = &html[from..];
    let rest = &rest[rest.find('>').ok_or_else(gone)? + 1..];
    let mut v: Value = serde_json::from_str(&rest[..rest.find("</script>").ok_or_else(gone)?])?;
    let Value::Array(sections) = v["data"][0]["data"]["sections"].take() else { return Err(gone()) };
    Ok(sections.into_iter().flat_map(|mut s| match s["items"].take() { Value::Array(l) => l, _ => vec![] }).collect())
}

fn pic(v: &Value) -> Option<Pic> {
    let d = &v["dictionary"];
    let d = if d.is_object() { d } else { v };
    Some(Pic { url: d["url"].as_str()?.into(), crop: v["cropStyle"].as_str().unwrap_or("bb").into(), w: d["width"].as_u64()? as u32, h: d["height"].as_u64()? as u32 })
}
fn film(v: &Value) -> Option<Film> {
    let all = v["dictionary"].as_object()?;
    // for a wide one there's a cut for a page's header, and one for a whole screen
    let one = all.iter().find(|(k, _)| k.contains("Wide")).or_else(|| all.iter().next())?.1;
    Some(Film { at: one["video"].as_str()?.into(), still: pic(&one["previewFrame"]) })
}
fn found(i: &Value) -> Found {
    Found { logo: pic(&i["artistLogo"]), wide: film(&i["wideVideoArtwork"]), square: film(&i["videoArtwork"]), photo: pic(&i["wideArtwork"]) }
}

fn plain(s: &str) -> String {
    s.to_lowercase().replace('$', "s").replace('&', "and").chars().filter(|c| c.is_alphanumeric()).collect()
}
fn latin(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_alphabetic())
}
fn title(i: &Value) -> String {
    i["title"].as_str().or(i["titleLinks"][0]["title"].as_str()).unwrap_or_default().into()
}
fn link(i: &Value, kind: &str) -> Option<String> {
    let c = &i["contentDescriptor"];
    (c["kind"] == kind).then(|| {
        c["url"].as_str().map(String::from).or_else(|| {
            let id = &c["identifiers"]["storeAdamID"];
            Some(format!("https://music.apple.com/us/{kind}/{}", id.as_str().map(String::from).or(id.as_u64().map(|n| n.to_string()))?))
        })
    })?
}
fn search(q: &str) -> anyhow::Result<Vec<Value>> {
    let q: String = q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    page(&format!("https://music.apple.com/us/search?term={q}"))
}

fn pick_artist(l: &[Value], name: &str) -> Option<String> {
    let all: Vec<(String, String)> = l.iter().filter_map(|i| Some((title(i), link(i, "artist")?))).collect();
    let same = all.iter().find(|(t, _)| plain(t) == plain(name) && !plain(t).is_empty());
    // the same name in another alphabet: only if it's the first thing the search says
    same.or_else(|| all.first().filter(|(t, _)| latin(t) != latin(name))).map(|a| a.1.clone())
}
fn pick_album(l: &[Value], name: &str, artist: &str) -> Option<String> {
    let cut = |s: &str| plain(s.split(['(', '[']).next().filter(|s| !plain(s).is_empty()).unwrap_or(s).trim_end_matches(" - Single").trim_end_matches(" - EP"));
    let by = |i: &Value| {
        let s: String = [&i["subtitleLinks"], &i["artistName"], &i["subtitle"]].iter().map(|v| v.to_string()).collect();
        plain(&s)
    };
    let all: Vec<(String, String, String)> = l.iter().filter_map(|i| Some((title(i), by(i), link(i, "album")?))).filter(|a| artist.is_empty() || latin(&a.1) != latin(artist) || a.1.contains(&plain(artist))).collect();
    all.iter().find(|a| plain(&a.0) == plain(name)).or_else(|| all.iter().find(|a| cut(&a.0) == cut(name) && !cut(name).is_empty())).map(|a| a.2.clone())
}

/// Blocks. An artist Apple doesn't know, or has nothing for, is an empty answer.
pub fn artist(name: &str) -> anyhow::Result<Found> {
    let Some(url) = pick_artist(&search(name)?, name) else { return Ok(Found::default()) };
    Ok(page(&url)?.first().map(found).unwrap_or_default())
}
pub fn album(name: &str, artist: &str) -> anyhow::Result<Found> {
    let Some(url) = pick_album(&search(&format!("{name} {artist}"))?, name, artist) else { return Ok(Found::default()) };
    Ok(page(&url)?.first().map(|i| Found { photo: None, ..found(i) }).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn the_top_of_an_artist() {
        let p = json!({ "dictionary": { "url": "https://x/{w}x{h}{c}.{f}", "width": 2880, "height": 720 }, "cropStyle": "bb" });
        let html = format!(r#"<html><script type="application/json" id="serialized-server-data">{}</script>"#, json!({ "data": [{ "data": { "sections": [{ "items": [{ "artistLogo": p, "videoArtwork": null,
            "wideVideoArtwork": { "dictionary": { "motionArtistFullscreen16x9": { "video": "a.m3u8" }, "motionArtistWide16x9": { "video": "b.m3u8", "previewFrame": { "url": "s", "width": 16, "height": 9 } } } } }] }] } }] }));
        let f = found(&items(&html).unwrap()[0]);
        assert_eq!(f.logo.unwrap().at(1000, "png"), "https://x/1000x250bb.png");
        assert_eq!(f.wide.unwrap().at, "b.m3u8");
        assert!(f.square.is_none() && f.photo.is_none());
        assert!(items("<html>nothing").is_err());
    }
    #[test]
    fn only_the_right_one() {
        let a = |t: &str, id: &str| json!({ "title": t, "contentDescriptor": { "kind": "artist", "identifiers": { "storeAdamID": id } } });
        let l = [a("Slayyyter", "1"), a("Slayyyter Tribute", "2")];
        assert_eq!(pick_artist(&l, "slayyyter").unwrap(), "https://music.apple.com/us/artist/1");
        assert!(pick_artist(&l, "Slayer").is_none());
        assert!(pick_artist(&[a("Fairouz", "3")], "فيروز").is_some());
        let r = |t: &str, by: &str, id: &str| json!({ "titleLinks": [{ "title": t }], "subtitleLinks": [{ "title": by }], "contentDescriptor": { "kind": "album", "url": id } });
        let l = [r("Utopia (Live)", "Björk", "x"), r("UTOPIA", "Travis Scott", "y")];
        assert_eq!(pick_album(&l, "Utopia", "Travis Scott").unwrap(), "y");
        assert!(pick_album(&l, "Utopia", "Someone").is_none());
        assert_eq!(pick_album(&[r("WOR$T GIRL IN AMERICA", "Slayyyter", "z")], "WOR$T GIRL IN AMERICA (Deluxe)", "Slayyyter").unwrap(), "z");
    }
}
