//! A link pasted into search: the song it's about, or the whole album or playlist, from YouTube, Spotify or Apple Music.
//! Works without being signed in to any of them.

use crate::*;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Link {
    on: Service,
    kind: Kind,
    id: String,
    /// the page itself, without what was tracking you
    url: String,
}
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Song,
    Album,
    Playlist,
}
/// What was behind it. A song has no name of its own here.
pub(crate) struct Behind {
    pub name: Option<(String, Option<String>)>,
    pub tracks: Vec<Track>,
}

/// Is this a link lamp can open?
pub(crate) fn read(q: &str) -> Option<Link> {
    let q = q.trim();
    if q.contains(char::is_whitespace) {
        return None;
    }
    // spotify:track:... is how its own app copies them
    if let Some(r) = q.strip_prefix("spotify:") {
        let (k, id) = r.split_once(':')?;
        return spotify(k, id);
    }
    let rest = q.strip_prefix("https://").or(q.strip_prefix("http://")).unwrap_or(q);
    let (path, ask) = rest.split('#').next()?.split_once('?').unwrap_or((rest, ""));
    let mut p = path.trim_end_matches('/').split('/');
    let host = p.next()?.trim_start_matches("www.").trim_start_matches("m.").to_lowercase();
    let p: Vec<&str> = p.collect();
    let arg = |k: &str| ask.split('&').find_map(|a| a.split_once('=').filter(|a| a.0 == k && !a.1.is_empty())).map(|a| a.1.to_string());
    let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    let yt = |kind, id: String| word(&id).then(|| Link { on: Service::YouTubeMusic, kind, url: String::new(), id });
    match (host.as_str(), &p[..]) {
        ("youtu.be", [id]) => yt(Kind::Song, id.to_string()),
        ("youtube.com" | "music.youtube.com", ["shorts" | "live", id]) => yt(Kind::Song, id.to_string()),
        ("youtube.com" | "music.youtube.com", ["watch"]) => yt(Kind::Song, arg("v")?),
        ("youtube.com" | "music.youtube.com", ["playlist"]) => yt(Kind::Playlist, arg("list")?),
        ("open.spotify.com", l) => {
            let l = if l.first().is_some_and(|x| x.starts_with("intl-")) { &l[1..] } else { l };
            match l {
                [k, id] => spotify(k, id),
                _ => None,
            }
        }
        ("music.apple.com" | "itunes.apple.com" | "geo.music.apple.com", [store, kind, more @ ..]) => {
            let last = more.last()?.trim_start_matches("id");
            let (kind, id) = match (*kind, arg("i")) {
                ("album", Some(i)) => (Kind::Song, i),
                ("album", None) => (Kind::Album, last.to_string()),
                ("song", _) => (Kind::Song, last.to_string()),
                ("playlist", _) => (Kind::Playlist, last.to_string()),
                _ => return None,
            };
            (word(&id) && word(store)).then(|| Link { on: Service::AppleMusic, kind, url: format!("https://{host}/{path}", path = p.join("/")), id })
        }
        _ => None,
    }
}
fn spotify(k: &str, id: &str) -> Option<Link> {
    let kind = match k {
        "track" => Kind::Song,
        "album" => Kind::Album,
        "playlist" => Kind::Playlist,
        _ => return None,
    };
    id.chars().all(|c| c.is_ascii_alphanumeric()).then(|| Link { on: Service::Spotify, kind, id: id.into(), url: format!("https://open.spotify.com/embed/{k}/{id}") })
}

fn page(url: &str) -> anyhow::Result<String> {
    Ok(ureq::get(url).header("User-Agent", "Mozilla/5.0").config().timeout_global(Some(Duration::from_secs(12))).build().call()?.into_body().with_config().limit(12 * 1024 * 1024).read_to_string()?)
}
/// The data a page was made from, kept in a script tag of its own.
fn inside(page: &str, id: &str) -> anyhow::Result<Value> {
    let at = page.find(&format!("id=\"{id}\"")).or(page.find(&format!("id={id}"))).ok_or_else(|| anyhow::anyhow!("the page looks different from what lamp knows"))?;
    let from = at + page[at..].find('>').unwrap_or(0) + 1;
    let to = from + page[from..].find("</script>").unwrap_or(0);
    Ok(serde_json::from_str(&page[from..to])?)
}
fn text(v: &Value) -> String {
    // Spotify puts a hard space after the commas
    v.as_str().unwrap_or_default().replace('\u{a0}', " ").trim().to_string()
}

fn from_spotify(l: &Link, raw: &str) -> anyhow::Result<Behind> {
    let d = inside(raw, "__NEXT_DATA__")?;
    let e = &d["props"]["pageProps"]["state"]["data"]["entity"];
    let covers = e["visualIdentity"]["image"].as_array().or(e["coverArt"]["sources"].as_array()).cloned().unwrap_or_default();
    let art = covers.iter().max_by_key(|c| c["maxWidth"].as_u64().unwrap_or(1)).and_then(|c| c["url"].as_str()).map(Into::into);
    let track = |id: &str, title: String, artists: Vec<String>, ms: u64, album: Option<String>, art: Option<String>| Track { id: id.into(), service: Service::Spotify, title, artists, album, duration_ms: (ms > 0).then_some(ms), artwork: art };
    if l.kind == Kind::Song {
        let by = e["artists"].as_array().map(|a| a.iter().map(|a| text(&a["name"])).collect()).unwrap_or_default();
        let t = track(&l.id, text(&e["name"]), by, e["duration"].as_u64().unwrap_or(0), None, art);
        anyhow::ensure!(!t.title.is_empty(), "nothing there");
        return Ok(Behind { name: None, tracks: vec![t] });
    }
    let name = text(&e["name"]);
    let album = (l.kind == Kind::Album).then(|| name.clone());
    let tracks: Vec<Track> = e["trackList"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| Some(track(t["uri"].as_str()?.strip_prefix("spotify:track:")?, text(&t["title"]), text(&t["subtitle"]).split(", ").map(Into::into).collect(), t["duration"].as_u64().unwrap_or(0), album.clone(), album.as_ref().and(art.clone()))))
        .collect();
    Ok(Behind { name: Some((name, art)), tracks })
}
/// Which country's shop the link is from: some songs are only there.
fn shop(url: &str) -> String {
    url.split('/').nth(3).filter(|c| c.len() == 2).map(|c| format!("&country={c}")).unwrap_or_default()
}
/// Apple's public shop knows every song and album by its number.
fn from_itunes(raw: &str, whole: bool) -> anyhow::Result<Behind> {
    let d: Value = serde_json::from_str(raw)?;
    let l = d["results"].as_array().cloned().unwrap_or_default();
    let art = |v: &Value| v["artworkUrl100"].as_str().map(|u| u.replace("100x100bb", "600x600bb"));
    let tracks: Vec<Track> = l
        .iter()
        .filter(|t| t["kind"] == "song")
        .map(|t| Track { id: t["trackId"].as_u64().unwrap_or(0).to_string(), service: Service::AppleMusic, title: text(&t["trackName"]), artists: vec![text(&t["artistName"])], album: Some(text(&t["collectionName"])), duration_ms: t["trackTimeMillis"].as_u64(), artwork: art(t) })
        .collect();
    let name = l.iter().find(|t| whole && t["wrapperType"] == "collection").map(|c| (text(&c["collectionName"]), art(c)));
    Ok(Behind { name, tracks })
}
/// What kind of music Apple's shop files a song under, if it has it.
pub(crate) fn kind_of(t: &Track) -> anyhow::Result<Option<String>> {
    let ask = format!("{} {}", t.artists.first().cloned().unwrap_or_default(), crate::matching::core_title(&t.title));
    let raw = page(&format!("https://itunes.apple.com/search?entity=song&limit=8&term={}", crate::lyrics::enc(&ask)))?;
    let (found, all): (Behind, Value) = (from_itunes(&raw, false)?, serde_json::from_str(&raw)?);
    // a remix or a live one is still the same kind of music
    let same = |b: &Track| (crate::matching::score(t, b), b.id.clone());
    let Some((_, id)) = found.tracks.iter().map(same).filter(|s| s.0 >= 0.45).max_by(|a, b| a.0.total_cmp(&b.0)) else { return Ok(None) };
    Ok(all["results"].as_array().into_iter().flatten().find(|v| v["trackId"].as_u64().is_some_and(|x| x.to_string() == id)).and_then(|v| v["primaryGenreName"].as_str().map(Into::into)))
}
fn from_apple_page(raw: &str) -> anyhow::Result<Behind> {
    let d = inside(raw, "serialized-server-data")?;
    let parts = d["data"].as_array().or(d.as_array()).and_then(|l| l.first()).map(|p| p["data"]["sections"].clone()).unwrap_or_default();
    let art = |v: &Value| v["artwork"]["dictionary"]["url"].as_str().map(|u| u.replace("{w}", "600").replace("{h}", "600").replace("{f}", "jpg").replace("{c}", ""));
    let (mut name, mut tracks) = (None, vec![]);
    for s in parts.as_array().into_iter().flatten() {
        for i in s["items"].as_array().into_iter().flatten() {
            if s["itemKind"] == "trackLockup" {
                let Some(id) = i["contentDescriptor"]["identifiers"]["storeAdamID"].as_str() else { continue };
                tracks.push(Track { id: id.into(), service: Service::AppleMusic, title: text(&i["title"]), artists: vec![text(&i["artistName"])], album: i["tertiaryLinks"][0]["title"].as_str().map(|a| a.trim_end_matches(" - Single").into()), duration_ms: i["duration"].as_u64(), artwork: art(i) });
            } else if name.is_none() && i["id"].as_str().is_some_and(|x| x.contains("detail-header")) {
                name = Some((text(&i["title"]), art(i)));
            }
        }
    }
    Ok(Behind { name: Some(name.unwrap_or_default()), tracks })
}
/// Playlists come without their covers from Spotify's public page; each song has its own.
fn cover(id: &str) -> Option<String> {
    let v: Value = serde_json::from_str(&page(&format!("https://open.spotify.com/oembed?url=https://open.spotify.com/track/{id}")).ok()?).ok()?;
    v["thumbnail_url"].as_str().map(Into::into)
}

impl Lamp {
    pub(crate) fn open_link(&mut self, l: Link, cx: &mut Context<Self>) {
        let turn = self.find.turn;
        self.find.asked = true;
        self.find.waiting.push(l.on);
        let (y, sp, l2) = (self.ytm.clone(), self.spotify.clone().filter(|_| self.sp_account.is_some()), l.clone());
        let ask = services::job(async move {
            match (l2.on, l2.kind) {
                (Service::YouTubeMusic, Kind::Song) => Ok(Behind { name: None, tracks: vec![y.track(&l2.id).await?] }),
                (Service::YouTubeMusic, _) => {
                    let (name, tracks) = tokio::join!(y.playlist_name(&l2.id), y.playlist_tracks(&l2.id, 5000));
                    Ok(Behind { name: Some(name.unwrap_or_default()), tracks: tracks? })
                }
                (on, kind) => {
                    let l3 = l2.clone();
                    let mut b = tokio::task::spawn_blocking(move || match (on, kind) {
                        (Service::Spotify, _) => from_spotify(&l3, &page(&l3.url)?),
                        (_, Kind::Playlist) => from_apple_page(&page(&l3.url)?),
                        (_, k) => from_itunes(&page(&format!("https://itunes.apple.com/lookup?id={}&entity=song&limit=200{}", l3.id, shop(&l3.url)))?, k == Kind::Album),
                    })
                    .await??;
                    // the page stops after fifty or a hundred; signed in, all of it is there
                    if let (Some(sp), Service::Spotify, Kind::Playlist) = (sp, on, kind) {
                        if let Ok(all) = sp.playlist_tracks(&l2.id, 5000).await {
                            if all.len() >= b.tracks.len() {
                                b.tracks = all;
                            }
                        }
                    }
                    Ok(b)
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let _ = this.update(cx, |this, cx| {
                if this.find.turn != turn {
                    return;
                }
                this.find.waiting.clear();
                match res {
                    Ok(Behind { name: None, tracks }) => this.find.hits = tracks.into_iter().take(1).map(|t| find::Hit { t, also: vec![] }).collect(),
                    Ok(Behind { name: Some((name, artwork)), tracks }) if !tracks.is_empty() => {
                        this.f.search.clone().update(cx, |i, cx| i.set_text("", cx));
                        this.find = Default::default();
                        this.show_found(l, name, artwork, tracks, cx);
                    }
                    Ok(_) => {}
                    Err(e) => {
                        tracing::warn!("a pasted link: {e}");
                        this.find.failed.push((l.on, "couldn't open that link".into()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The playlist page, with songs that are already here.
    fn show_found(&mut self, l: Link, name: String, artwork: Option<String>, tracks: Vec<Track>, cx: &mut Context<Self>) {
        self.leave();
        self.page = Page::Playlist;
        let name = if name.is_empty() { "from a link".into() } else { name };
        let art = artwork.or_else(|| tracks.iter().find_map(|t| t.artwork.clone()));
        let bare: Vec<String> = tracks.iter().filter(|t| t.artwork.is_none() && t.service == Service::Spotify).map(|t| t.id.clone()).take(100).collect();
        let list = List { p: PlaylistSummary { id: l.id.clone(), name, artwork: art, track_count: Some(tracks.len() as u64) }, from: From::On(l.on) };
        self.open = Some(Open { list: list.clone(), tracks, loading: false, failed: None });
        if bare.is_empty() {
            return;
        }
        let (tx, rx) = async_channel::unbounded();
        let bare = Arc::new(std::sync::Mutex::new(bare));
        for _ in 0..6 {
            let (bare, tx) = (bare.clone(), tx.clone());
            rt().spawn_blocking(move || {
                loop {
                    let Some(id) = bare.lock().unwrap().pop() else { return };
                    if let Some(c) = cover(&id) {
                        if tx.send_blocking((id, c)).is_err() {
                            return;
                        }
                    }
                }
            });
        }
        drop(tx);
        cx.spawn(async move |this, cx| {
            while let Ok((id, c)) = rx.recv().await {
                let there = this.update(cx, |this, cx| {
                    for t in this.queue.each_mut().filter(|t| t.id == id) {
                        t.artwork = Some(c.clone());
                    }
                    let Some(o) = this.open.as_mut().filter(|o| o.list == list) else { return false };
                    o.tracks.iter_mut().filter(|t| t.id == id).for_each(|t| t.artwork = Some(c.clone()));
                    cx.notify();
                    true
                });
                if !there.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knows_links_from_words() {
        let k = |s: &str| read(s).map(|l| (l.on, l.kind, l.id));
        use Service::*;
        assert_eq!(k("https://www.youtube.com/watch?v=4NRXx6U8ABQ&t=3s"), Some((YouTubeMusic, Kind::Song, "4NRXx6U8ABQ".into())));
        assert_eq!(k("https://youtu.be/4NRXx6U8ABQ?si=abc"), Some((YouTubeMusic, Kind::Song, "4NRXx6U8ABQ".into())));
        assert_eq!(k("https://music.youtube.com/playlist?list=PLx_y-1&si=1"), Some((YouTubeMusic, Kind::Playlist, "PLx_y-1".into())));
        assert_eq!(k("https://open.spotify.com/intl-ar/track/0VjIjW4GlUZAMYd2vXMi3b?si=1"), Some((Spotify, Kind::Song, "0VjIjW4GlUZAMYd2vXMi3b".into())));
        assert_eq!(k("spotify:playlist:37i9dQZF1DXcBWIGoYBM5M"), Some((Spotify, Kind::Playlist, "37i9dQZF1DXcBWIGoYBM5M".into())));
        assert_eq!(k("https://music.apple.com/ae/album/blinding-lights/1488408555?i=1488408568"), Some((AppleMusic, Kind::Song, "1488408568".into())));
        assert_eq!(k("https://music.apple.com/us/album/after-hours/1499378108"), Some((AppleMusic, Kind::Album, "1499378108".into())));
        assert_eq!(k("music.apple.com/us/playlist/todays-hits/pl.f4d106fed2bd41149aaacabb233eb5eb"), Some((AppleMusic, Kind::Playlist, "pl.f4d106fed2bd41149aaacabb233eb5eb".into())));
        for not in ["blinding lights", "https://example.com/watch?v=1", "youtube", "spotify:user:me", "https://open.spotify.com/artist/1Xyo4u8uXC1ZmMpatF05PJ", "https://www.youtube.com/@TheWeekndVEVO", "https://music.apple.com/", "watch?v="] {
            assert_eq!(k(not), None, "{not}");
        }
    }
    #[test]
    #[ignore = "asks the real services"]
    fn opens_real_links() {
        for u in ["https://open.spotify.com/track/0VjIjW4GlUZAMYd2vXMi3b", "https://open.spotify.com/album/4yP0hdKOZPNshxUOjY0cZj", "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M"] {
            let l = read(u).unwrap();
            let b = from_spotify(&l, &page(&l.url).unwrap()).unwrap();
            println!("{:?} {} {:?}", b.name, b.tracks.len(), b.tracks[0]);
            assert!(!b.tracks[0].artists[0].is_empty());
        }
        println!("{:?}", cover("0VjIjW4GlUZAMYd2vXMi3b"));
        for (id, whole) in [("1488408568", false), ("1499378108", true)] {
            let b = from_itunes(&page(&format!("https://itunes.apple.com/lookup?id={id}&entity=song&limit=200")).unwrap(), whole).unwrap();
            println!("{:?} {} {:?}", b.name, b.tracks.len(), b.tracks[0]);
        }
        let b = from_apple_page(&page("https://music.apple.com/us/playlist/todays-hits/pl.f4d106fed2bd41149aaacabb233eb5eb").unwrap()).unwrap();
        println!("{:?} {} {:?}", b.name, b.tracks.len(), b.tracks[0]);
        assert!(b.tracks.len() > 20);
    }
}
