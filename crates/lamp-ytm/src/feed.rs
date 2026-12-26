//! YouTube Music's own Home: the rows it puts together for you, in its order, and more of them as you go down.
//! rustypipe has no call for this page, so it's read here: whatever looks like a row becomes one, and what lamp can't
//! open is left out.

use crate::YouTubeMusic;
use anyhow::Context;
use lamp_core::{Album, Card, Service, Shelf, Track};
use rustypipe::client::ClientType;
use serde_json::{json, Value};

/// The buttons over the rows: Relax, Workout and so on. Each brings a Home of its own.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Chip {
    pub name: String,
    pub params: String,
}
/// Where the next rows are, for the visitor who got the first ones.
#[derive(Debug, Clone)]
pub struct More {
    token: String,
    visitor: String,
}
#[derive(Debug, Clone, Default)]
pub struct Feed {
    pub shelves: Vec<Shelf>,
    pub chips: Vec<Chip>,
    pub more: Option<More>,
}

fn runs(t: &Value) -> String {
    t["runs"].as_array().map(|r| r.iter().filter_map(|r| r["text"].as_str()).collect::<String>()).unwrap_or_default().trim().to_string()
}
/// The biggest picture anywhere in here.
fn picture(v: &Value) -> Option<String> {
    let t = find(v, "thumbnails", 0)?.as_array()?;
    let best = t.iter().max_by_key(|t| t["width"].as_u64().unwrap_or(0))?;
    let u = best["url"].as_str()?;
    Some(if let Some(rest) = u.strip_prefix("//") { format!("https://{rest}") } else { u.to_string() })
}
fn find<'a>(v: &'a Value, key: &str, depth: usize) -> Option<&'a Value> {
    if depth > 14 {
        return None;
    }
    match v {
        Value::Object(m) => m.get(key).or_else(|| m.values().find_map(|v| find(v, key, depth + 1))),
        Value::Array(a) => a.iter().find_map(|v| find(v, key, depth + 1)),
        _ => None,
    }
}
/// "PAGE_TYPE_ALBUM" and its id, of a link.
fn page(nav: &Value) -> Option<(&str, &str)> {
    let b = &nav["browseEndpoint"];
    let kind = b["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]["pageType"].as_str().unwrap_or("");
    Some((kind.trim_start_matches("MUSIC_"), b["browseId"].as_str()?))
}
/// Who made it: the names that lead to an artist, or, when none do, the first words that aren't a kind of thing.
fn people(sub: &Value) -> Vec<String> {
    let Some(r) = sub["runs"].as_array() else { return vec![] };
    let named: Vec<String> = r.iter().filter(|r| page(&r["navigationEndpoint"]).is_some_and(|p| matches!(p.0, "PAGE_TYPE_ARTIST" | "PAGE_TYPE_USER_CHANNEL" | "PAGE_TYPE_UNKNOWN"))).filter_map(|r| r["text"].as_str()).map(|s| s.trim().to_string()).collect();
    if !named.is_empty() {
        return named;
    }
    let all = runs(sub);
    let mut parts = all.split('•').map(|p| p.trim()).filter(|p| !p.is_empty() && !matches!(*p, "Song" | "Video" | "Single" | "Album" | "EP" | "Playlist" | "Episode" | "Artist"));
    parts.next().map(|p| p.split(" & ").flat_map(|p| p.split(", ")).map(|s| s.trim().to_string()).collect()).unwrap_or_default()
}
fn song(id: &str, title: String, sub: &Value, art: Option<String>, wide: bool) -> Card {
    let album = sub["runs"].as_array().and_then(|r| r.iter().find(|r| page(&r["navigationEndpoint"]).is_some_and(|p| p.0 == "PAGE_TYPE_ALBUM"))).and_then(|r| r["text"].as_str()).map(|s| s.to_string());
    Card::Song { track: Track { id: id.into(), service: Service::YouTubeMusic, title, artists: people(sub), album, duration_ms: None, artwork: art }, wide, sub: runs(sub) }
}

impl YouTubeMusic {
    /// One thing in a row, if lamp knows what to do with it.
    fn card(&self, v: &Value) -> Option<Card> {
        if let Some(r) = v.get("musicTwoRowItemRenderer") {
            let (title, nav) = (runs(&r["title"]), &r["navigationEndpoint"]);
            let art = picture(&r["thumbnailRenderer"]);
            let wide = r["aspectRatio"].as_str().is_some_and(|a| a.contains("16_9"));
            if title.is_empty() {
                return None;
            }
            if let Some(id) = nav["watchEndpoint"]["videoId"].as_str() {
                return Some(song(id, title, &r["subtitle"], art, wide));
            }
            if let Some(id) = nav["watchPlaylistEndpoint"]["playlistId"].as_str() {
                return Some(Card::List { id: id.into(), name: title, sub: runs(&r["subtitle"]), artwork: art });
            }
            return self.linked(page(nav)?, title, &r["subtitle"], art);
        }
        if let Some(r) = v.get("musicResponsiveListItemRenderer") {
            let col = |i: usize| &r["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"];
            let title = runs(col(0));
            let art = picture(&r["thumbnail"]);
            if title.is_empty() {
                return None;
            }
            let id = r["playlistItemData"]["videoId"].as_str().or_else(|| col(0)["runs"][0]["navigationEndpoint"]["watchEndpoint"]["videoId"].as_str());
            if let Some(id) = id {
                let Card::Song { mut track, sub, .. } = song(id, title, col(1), art, false) else { return None };
                if let Some(a) = (2..4).map(col).find(|c| c["runs"].as_array().is_some_and(|r| r.iter().any(|r| page(&r["navigationEndpoint"]).is_some_and(|p| p.0 == "PAGE_TYPE_ALBUM")))) {
                    track.album = Some(runs(a));
                }
                track.duration_ms = r["fixedColumns"][0]["musicResponsiveListItemFixedColumnRenderer"]["text"]["runs"][0]["text"].as_str().and_then(clock);
                return Some(Card::Song { track, wide: false, sub });
            }
            return self.linked(page(&r["navigationEndpoint"])?, title, col(1), art);
        }
        // an episode: a picture, a few lines, how long
        if let Some(r) = v.get("musicMultiRowListItemRenderer") {
            let id = r["onTap"]["watchEndpoint"]["videoId"].as_str()?;
            return Some(song(id, runs(&r["title"]), &r["subtitle"], picture(&r["thumbnail"]), true));
        }
        None
    }
    fn linked(&self, (kind, id): (&str, &str), title: String, sub: &Value, art: Option<String>) -> Option<Card> {
        let line = runs(sub);
        Some(match kind {
            "PAGE_TYPE_ALBUM" | "PAGE_TYPE_AUDIOBOOK" => {
                let artist = people(sub).into_iter().next().unwrap_or_default();
                // it opens by name; this is how it's found again without guessing
                self.known.lock().unwrap().insert(key(&title, &artist), id.into());
                let year = line.rsplit('•').next().and_then(|y| y.trim().parse().ok());
                Card::Album { album: Album { single: line.starts_with("Single") || line.starts_with("EP"), name: title, artist, artwork: art, year }, sub: line }
            }
            "PAGE_TYPE_ARTIST" => Card::Artist { name: title, sub: line, artwork: art },
            "PAGE_TYPE_PLAYLIST" => Card::List { id: id.trim_start_matches("VL").into(), name: title, sub: line, artwork: art },
            // a show is a playlist of its episodes
            "PAGE_TYPE_PODCAST_SHOW_DETAIL_PAGE" => Card::List { id: id.trim_start_matches("MPSP").into(), name: title, sub: line, artwork: art },
            _ => return None,
        })
    }

    fn shelves(&self, v: &Value, out: &mut Vec<Shelf>, depth: usize) {
        if depth > 30 || out.len() >= 40 {
            return;
        }
        match v {
            Value::Array(a) => a.iter().for_each(|v| self.shelves(v, out, depth + 1)),
            Value::Object(m) => {
                for k in ["musicCarouselShelfRenderer", "musicImmersiveCarouselShelfRenderer", "musicShelfRenderer"] {
                    if let Some(c) = m.get(k) {
                        let h = c["header"].as_object().and_then(|h| h.values().next()).unwrap_or(&Value::Null);
                        let items = c["contents"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
                        let cards: Vec<Card> = items.iter().filter_map(|i| self.card(i)).collect();
                        let songs = items.iter().filter(|i| i.get("musicResponsiveListItemRenderer").is_some()).count() * 2 > items.len();
                        let title = [runs(&h["title"]), runs(&c["title"])].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
                        if !cards.is_empty() && !title.is_empty() {
                            out.push(Shelf { title, over: runs(&h["strapline"]), from: Service::YouTubeMusic, songs, cards });
                        } else if !items.is_empty() {
                            tracing::info!("home: left out \"{title}\" ({k}, {:?})", items[0].as_object().and_then(|o| o.keys().next()));
                        }
                        return;
                    }
                }
                m.values().for_each(|v| self.shelves(v, out, depth + 1));
            }
            _ => {}
        }
    }

    fn read(&self, s: &str, visitor: String) -> anyhow::Result<Feed> {
        let v: Value = serde_json::from_str(s).context("YouTube Music's Home wasn't readable")?;
        let mut feed = Feed::default();
        self.shelves(&v, &mut feed.shelves, 0);
        let mut chips = vec![&v];
        while let Some(v) = chips.pop() {
            match v {
                Value::Object(m) => {
                    if let Some(c) = m.get("chipCloudChipRenderer") {
                        let (name, p) = (runs(&c["text"]), c["navigationEndpoint"]["browseEndpoint"]["params"].as_str());
                        if let (false, Some(p)) = (name.is_empty(), p) {
                            feed.chips.push(Chip { name, params: p.into() });
                        }
                    } else {
                        chips.extend(m.iter().filter(|(k, _)| !k.ends_with("ShelfRenderer")).map(|x| x.1));
                    }
                }
                Value::Array(a) => chips.extend(a.iter()),
                _ => {}
            }
        }
        feed.chips.reverse();
        let token = find(&v, "nextContinuationData", 0).and_then(|n| n["continuation"].as_str()).or_else(|| find(&v, "continuationCommand", 0).and_then(|n| n["token"].as_str()));
        feed.more = token.map(|t| More { token: t.into(), visitor });
        Ok(feed)
    }

    /// Home, or what's under one of its chips. Your own when you're signed in.
    pub async fn feed(&self, chip: Option<&str>) -> anyhow::Result<Feed> {
        let q = self.query();
        let visitor = q.get_visitor_data(false).await?;
        let mut body = json!({ "browseId": "FEmusic_home" });
        if let Some(p) = chip {
            body["params"] = p.into();
        }
        let s = q.visitor_data(&visitor).raw(ClientType::DesktopMusic, "browse", &body).await.context("asking YouTube Music for Home")?;
        self.read(&s, visitor)
    }
    /// The rows further down.
    pub async fn feed_more(&self, m: &More) -> anyhow::Result<Feed> {
        let q = self.query().visitor_data(&m.visitor);
        let body = json!({ "continuation": m.token });
        let f = self.read(&q.raw(ClientType::DesktopMusic, "browse", &body).await?, m.visitor.clone())?;
        if !f.shelves.is_empty() {
            return Ok(f);
        }
        // the older way of asking for more
        let t = m.token.replace('%', "%25").replace('+', "%2B").replace('=', "%3D").replace("%253D", "%3D");
        self.read(&q.raw(ClientType::DesktopMusic, &format!("browse?ctoken={t}&continuation={t}&type=next&x="), &body).await?, m.visitor.clone())
    }

    /// The songs with a thumbs up. None at all isn't an error.
    pub(crate) async fn liked_songs(&self, limit: usize) -> anyhow::Result<Vec<Track>> {
        match self.songs_on("VLLM", limit).await {
            Err(e) if e.to_string() == EMPTY => {
                tracing::info!("no liked songs on this YouTube Music account");
                Ok(vec![])
            }
            r => r,
        }
    }

    /// The songs on a page rustypipe can't read: shows, and some mixes.
    pub(crate) async fn songs_on(&self, browse: &str, limit: usize) -> anyhow::Result<Vec<Track>> {
        let q = self.query();
        let s = q.raw(ClientType::DesktopMusic, "browse", &json!({ "browseId": browse })).await?;
        let v: Value = serde_json::from_str(&s)?;
        if v.get("contents").is_none() && v.get("continuationContents").is_none() {
            // nothing there, or not for whoever YouTube takes us for
            anyhow::ensure!(find(&v, "mainAppWebResponseContext", 0).is_none_or(|c| c["loggedOut"] != true), "YouTube Music doesn't see the sign-in");
            anyhow::bail!(EMPTY);
        }
        // only the list itself, not what's suggested under it
        let list = find(&v, "musicPlaylistShelfRenderer", 0).unwrap_or(&v);
        let mut out = self.songs_in(list);
        let mut more = next_part(list);
        while let Some(t) = more.take().filter(|_| out.len() < limit) {
            let Ok(s) = q.raw(ClientType::DesktopMusic, "browse", &json!({ "continuation": t })).await else { break };
            let v: Value = serde_json::from_str(&s)?;
            let new = self.songs_in(&v);
            if new.is_empty() {
                break;
            }
            out.extend(new);
            more = next_part(&v).filter(|n| *n != t);
        }
        out.truncate(limit);
        anyhow::ensure!(!out.is_empty(), EMPTY);
        Ok(out)
    }
    fn songs_in(&self, v: &Value) -> Vec<Track> {
        let (mut out, mut left) = (Vec::new(), vec![v]);
        while let Some(v) = left.pop() {
            match self.card(v) {
                Some(Card::Song { track, .. }) => out.push(track),
                Some(_) => {}
                None => match v {
                    Value::Object(m) => left.extend(m.values().rev()),
                    Value::Array(a) => left.extend(a.iter().rev()),
                    _ => {}
                },
            }
        }
        out
    }
}
const EMPTY: &str = "there's nothing on that page lamp can play";
fn next_part(v: &Value) -> Option<String> {
    find(v, "continuationCommand", 0).and_then(|n| n["token"].as_str()).or_else(|| find(v, "nextContinuationData", 0).and_then(|n| n["continuation"].as_str())).map(|s| s.to_string())
}

pub(crate) fn key(name: &str, artist: &str) -> String {
    format!("{} {}", name.to_lowercase(), artist.to_lowercase())
}
fn clock(s: &str) -> Option<u64> {
    s.split(':').try_fold(0u64, |t, p| p.trim().parse::<u64>().ok().map(|p| t * 60 + p)).map(|s| s * 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"{"contents":{"sectionListRenderer":{
      "header":{"chipCloudRenderer":{"chips":[
        {"chipCloudChipRenderer":{"text":{"runs":[{"text":"Relax"}]},"navigationEndpoint":{"browseEndpoint":{"browseId":"FEmusic_home","params":"abc"}}}},
        {"chipCloudChipRenderer":{"text":{"runs":[{"text":"Party"}]},"navigationEndpoint":{"browseEndpoint":{"browseId":"FEmusic_home","params":"def"}}}}]}},
      "contents":[
        {"musicCarouselShelfRenderer":{"header":{"musicCarouselShelfBasicHeaderRenderer":{"title":{"runs":[{"text":"Forgotten favorites"}]},"strapline":{"runs":[{"text":"SOMEONE"}]}}},"contents":[
          {"musicTwoRowItemRenderer":{"title":{"runs":[{"text":"A Record"}]},"subtitle":{"runs":[{"text":"Album"},{"text":" • "},{"text":"A Band","navigationEndpoint":{"browseEndpoint":{"browseId":"UC1","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ARTIST"}}}}}]},
            "navigationEndpoint":{"browseEndpoint":{"browseId":"MPREb1","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ALBUM"}}}}}},
          {"musicTwoRowItemRenderer":{"title":{"runs":[{"text":"A Mix"}]},"subtitle":{"runs":[{"text":"Someone • 41K views"}]},
            "navigationEndpoint":{"browseEndpoint":{"browseId":"VLPL2","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_PLAYLIST"}}}}}},
          {"musicTwoRowItemRenderer":{"title":{"runs":[{"text":"A Video"}]},"subtitle":{"runs":[{"text":"A Band • 3M views"}]},"aspectRatio":"MUSIC_TWO_ROW_ITEM_THUMBNAIL_ASPECT_RATIO_RECTANGLE_16_9",
            "navigationEndpoint":{"watchEndpoint":{"videoId":"vid1"}}}},
          {"somethingNewRenderer":{}}]}},
        {"musicCarouselShelfRenderer":{"header":{"musicCarouselShelfBasicHeaderRenderer":{"title":{"runs":[{"text":"Trending songs for you"}]}}},"contents":[
          {"musicResponsiveListItemRenderer":{"playlistItemData":{"videoId":"vid2"},"flexColumns":[
            {"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"A Song"}]}}},
            {"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"One & Two"}]}}}]}}]}}],
      "continuations":[{"nextContinuationData":{"continuation":"go on"}}]}}}"#;

    /// cargo test -p lamp-ytm long_lists -- --ignored --nocapture
    #[test]
    #[ignore]
    fn long_lists() {
        let y = YouTubeMusic::new(Some(&std::env::temp_dir().join("lamp-feed-test"))).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        for id in ["VLPL4fGSI1pDJn69On1f-8NAvX_CYlx7QyZc", "VLPLFgquLnL59alCl_2TQvOiD5Vgm1hCaGSI", "VLPLDcnymzs18LU4Kexrs91TVdfnplU3I5zs"] {
            let t = rt.block_on(y.songs_on(id, 1000));
            println!("{id}: {:?}", t.map(|t| (t.len(), t.first().map(|t| t.title.clone()), t.last().map(|t| t.title.clone()))));
        }
    }
    #[test]
    fn home_is_read() {
        let y = YouTubeMusic::new(Some(&std::env::temp_dir().join("lamp-feed-test"))).unwrap();
        let f = y.read(PAGE, "someone".into()).unwrap();
        assert_eq!(f.chips.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Relax", "Party"]);
        assert_eq!(f.more.unwrap().token, "go on");
        assert_eq!((f.shelves.len(), f.shelves[0].over.as_str(), f.shelves[0].songs, f.shelves[1].songs), (2, "SOMEONE", false, true));
        let c = &f.shelves[0].cards;
        assert_eq!(c.len(), 3);
        assert!(matches!(&c[0], Card::Album { album, .. } if album.artist == "A Band"));
        assert!(matches!(&c[1], Card::List { id, sub, .. } if id == "PL2" && sub == "Someone • 41K views"));
        assert!(matches!(&c[2], Card::Song { track, wide: true, .. } if track.id == "vid1" && track.artists == ["A Band"]));
        assert!(matches!(&f.shelves[1].cards[0], Card::Song { track, .. } if track.artists == ["One", "Two"]));
    }
}
