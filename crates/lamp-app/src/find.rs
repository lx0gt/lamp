//! Search across everything at once, and the pages behind a name: artists, albums and moods.

use crate::ui::*;
use crate::*;
use gpui::{AnyElement, FontWeight};
use lamp_core::{Album, Artist};

const ALL: [Service; 3] = [Service::AppleMusic, Service::Spotify, Service::YouTubeMusic];

/// One song in the results, wherever it can be played.
#[derive(Clone)]
pub(crate) struct Hit {
    pub t: Track,
    /// the same song on other services
    pub also: Vec<Track>,
}

/// What you're looking for, and what came back so far.
#[derive(Default)]
pub(crate) struct Search {
    pub q: String,
    pub turn: usize,
    pub asked: bool,
    /// services that haven't answered yet
    pub waiting: Vec<Service>,
    found: Vec<(Service, Vec<Track>)>,
    pub failed: Vec<(Service, String)>,
    pub hits: Vec<Hit>,
    pub artists: Vec<(String, Option<String>)>,
    pub albums: Vec<Album>,
    pub sel: Option<usize>,
}

/// A page behind a name.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Place {
    Artist(String),
    Album { name: String, artist: String },
    Mood(String),
}
#[derive(Clone)]
pub(crate) struct Spot {
    pub place: Place,
    pub from: Service,
    pub art: Option<String>,
    pub year: Option<u16>,
    pub tracks: Arc<Vec<Track>>,
    pub albums: Vec<Album>,
    pub loading: bool,
    pub failed: Option<String>,
}

/// One list out of many answers. A song several services rank high goes first; each song once, played from the first
/// service in `order` that has it.
pub(crate) fn fuse(q: &str, lists: &[(Service, Vec<Track>)], liked: &[Track], order: &[Service]) -> Vec<Hit> {
    let q = q.to_lowercase();
    let mut at = HashMap::<String, usize>::new();
    let mut out: Vec<(f32, Vec<Track>)> = Vec::new();
    let mut put = |t: &Track, w: f32| match at.get(&matching::version(t)) {
        Some(&i) => {
            if !out[i].1.iter().any(|x| x.service == t.service) {
                out[i].0 += w;
                out[i].1.push(t.clone());
            }
        }
        None => {
            at.insert(matching::version(t), out.len());
            let title = t.title.to_lowercase();
            let whole = if title == q { 0.12 } else if title.starts_with(&q) { 0.05 } else { 0. };
            out.push((w + whole + matching::fits(&q, t), vec![t.clone()]));
        }
    };
    for (_, l) in lists {
        for (r, t) in l.iter().enumerate() {
            put(t, 1. / (r as f32 + 4.));
        }
    }
    // a song you like is probably the one you mean
    for t in liked.iter().filter(|t| t.title.to_lowercase().contains(&q) || t.artists.iter().any(|a| a.to_lowercase().starts_with(&q))).take(6) {
        put(t, 0.09);
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.into_iter()
        .map(|(_, mut l)| {
            let i = order.iter().find_map(|s| l.iter().position(|t| t.service == *s)).unwrap_or(0);
            let t = l.remove(i);
            Hit { t, also: l }
        })
        .collect()
}

impl Lamp {
    /// Services that can really play you a whole song, best first.
    pub(crate) fn players(&self) -> Vec<Service> {
        let can = |s: Service| match s {
            Service::AppleMusic => self.am_signed_in && !self.am_taste,
            Service::Spotify => self.spotify_plays(),
            Service::YouTubeMusic => true,
            Service::Files => false,
        };
        let mut l: Vec<Service> = ALL.into_iter().filter(|s| can(*s)).collect();
        // the one you use most goes first, but YouTube only stands in when nothing else can
        l.sort_by_key(|s| (*s == Service::YouTubeMusic, *s != self.source));
        l
    }
    pub(crate) fn likes(&self, t: &Track) -> bool {
        self.liked_keys.contains(&matching::key(t))
    }

    // ---------- search ----------

    /// The box changed: what's on the page no longer fits, so it goes at once; the asking waits for a pause.
    pub(crate) fn typed(&mut self, cx: &mut Context<Self>) {
        let q = self.f.search.read(cx).text().trim().to_string();
        if q == self.find.q {
            return;
        }
        let turn = self.find.turn + 1;
        self.find = Search { q: q.clone(), turn, ..Default::default() };
        if !q.is_empty() && self.page != Page::Search && !self.im.on {
            self.go(Page::Search, cx);
        }
        cx.notify();
        if q.chars().count() < 2 {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(300)).await;
            let _ = this.update(cx, |this, cx| {
                if this.find.turn == turn {
                    this.search_now(cx);
                }
            });
        })
        .detach();
    }

    /// Enter: play the picked result, or look right away.
    pub(crate) fn search_enter(&mut self, cx: &mut Context<Self>) {
        self.typed(cx);
        if self.page != Page::Search && !self.im.on {
            self.go(Page::Search, cx);
        }
        match self.find.sel.and_then(|i| self.find.hits.get(i)).map(|h| h.t.clone()) {
            Some(t) => {
                self.blur = true;
                self.play_one(t, cx)
            }
            None => self.search_now(cx),
        }
    }
    pub(crate) fn search_pick(&mut self, down: bool, cx: &mut Context<Self>) {
        let n = self.find.hits.len();
        if n == 0 || self.page != Page::Search {
            return;
        }
        self.find.sel = match (self.find.sel, down) {
            (None, true) => Some(0),
            (None | Some(0), false) => None,
            (Some(i), true) => Some((i + 1).min(n - 1)),
            (Some(i), false) => Some(i - 1),
        };
        if let Some(i) = self.find.sel {
            self.scroller("search", n).scroll_to_reveal_item(i);
        }
        cx.notify();
    }

    pub(crate) fn search_for(&mut self, q: &str, cx: &mut Context<Self>) {
        let t = q.to_string();
        self.f.search.clone().update(cx, |i, cx| i.set_text(&t, cx));
        self.search_enter(cx);
    }

    fn search_now(&mut self, cx: &mut Context<Self>) {
        let q = self.find.q.clone();
        if q.is_empty() || std::mem::replace(&mut self.find.asked, true) {
            return;
        }
        if let Some(l) = paste::read(&q) {
            return self.open_link(l, cx);
        }
        let turn = self.find.turn;
        if self.connected(Service::Files) {
            self.find.found.push((Service::Files, self.disk.search(&q)));
        }
        let ask_these: Vec<Service> = ALL.into_iter().filter(|s| *s == Service::YouTubeMusic || self.connected(*s)).collect();
        for s in ask_these {
            let key = format!("{s:?}{}", q.to_lowercase());
            if let Some(t) = store::get::<Vec<Track>>("search", &key, 24) {
                self.find.found.push((s, t));
                continue;
            }
            self.find.waiting.push(s);
            let ask = self.ask_search(s, &q);
            cx.spawn(async move |this, cx| {
                let limit = cx.background_executor().timer(Duration::from_secs(12));
                let res = tokio::select! { r = ask => r, _ = limit => Err("took too long".into()) };
                let _ = this.update(cx, |this, cx| {
                    if this.find.turn != turn {
                        return; // something else is being looked for by now
                    }
                    this.find.waiting.retain(|w| *w != s);
                    match res {
                        Ok(t) => {
                            if !t.is_empty() {
                                store::put("search", &key, &t);
                            }
                            this.find.found.push((s, t));
                            this.sort_hits();
                        }
                        Err(e) => {
                            tracing::warn!("{} search: {e}", s.name());
                            this.find.failed.push((s, e));
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        self.sort_hits();
        let key = format!("faces {}", q.to_lowercase());
        if let Some((ar, al)) = store::get("search", &key, 24) {
            (self.find.artists, self.find.albums) = (ar, al);
        } else {
            let y = self.ytm.clone();
            let ask = services::job(async move { y.faces(&q).await });
            cx.spawn(async move |this, cx| {
                if let Ok(f) = ask.await {
                    let _ = this.update(cx, |this, cx| {
                        if this.find.turn == turn {
                            store::put("search", &key, &f);
                            (this.find.artists, this.find.albums) = f;
                            cx.notify();
                        }
                    });
                }
            })
            .detach();
        }
        cx.notify();
    }

    fn sort_hits(&mut self) {
        // a song you have yourself is played from there
        let order: Vec<Service> = std::iter::once(Service::Files).chain(self.players()).collect();
        let hits = fuse(&self.find.q, &self.find.found, &self.liked, &order);
        self.find.hits = hits;
    }

    pub(crate) fn search_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let say = |ic: &'static str, big: String, small: String| div().size_full().flex().flex_col().items_center().justify_center().gap(px(8.)).pb(px(60.)).child(icon(ic, 54.).text_color(rgb(theme::DIM))).child(hand(32.).child(big)).child(muted(14.).child(small));
        let q = self.find.q.clone();
        let q2 = q.to_lowercase();
        let lists: Vec<List> = if q2.is_empty() { vec![] } else { self.own_as_lists().into_iter().chain(self.disk_as_lists()).chain(self.lists.iter().cloned()).filter(|l| l.p.name.to_lowercase().contains(&q2)).take(4).collect() };
        if q.is_empty() {
            return say("search", "search everything".into(), "Songs, artists, albums and your playlists, from all your services at once. Or paste a link.".into()).into_any_element();
        }
        let n = self.find.hits.len();
        let busy = !self.find.asked || !self.find.waiting.is_empty();
        if n == 0 && !busy && lists.is_empty() && self.find.artists.is_empty() && self.find.albums.is_empty() {
            return match self.find.failed.first() {
                Some((s, e)) => say("search", "search didn't work".into(), format!("{}: {e}", s.name())).child(button("s-again", "try again").on_click(cx.listener(|this, _, _, cx| {
                    let q = std::mem::take(&mut this.find.q);
                    this.search_for(&q, cx);
                }))),
                None if paste::read(&q).is_some() => say("search", "nothing behind that link".into(), String::new()),
                None => say("search", format!("nothing for \u{201c}{q}\u{201d}"), "Check the spelling, or try fewer words.".into()),
            }
            .into_any_element();
        }
        let accent = self.accent;
        let songs: AnyElement = if n == 0 && busy {
            ghost_rows("sg", 9).into_any_element()
        } else if n == 0 {
            muted(14.).p(px(12.)).child("No songs with that name.").into_any_element()
        } else {
            let st = self.scroller("search", n);
            gpui::list(
                st,
                cx.processor(move |this, i: usize, _, cx| {
                    let Some(h) = this.find.hits.get(i).cloned() else { return div().into_any_element() };
                    let picked = this.find.sel == Some(i);
                    let t2 = h.t.clone();
                    this.row(("r", i), None, &h.t, true, None, &h.also, cx).when(picked, |d| d.bg(rgba(theme::PRESSED))).on_click(cx.listener(move |this, _, _, cx| this.play_one(t2.clone(), cx))).into_any_element()
                }),
            )
            .size_full()
            .into_any_element()
        };
        let state = match (&self.find.waiting[..], self.find.failed.first()) {
            _ if !self.find.asked => String::new(),
            ([], Some((s, _))) => format!("{} didn't answer", s.name()),
            ([], None) => String::new(),
            (w, _) => format!("still asking {}\u{2026}", w.iter().map(|s| s.name()).collect::<Vec<_>>().join(" and ")),
        };
        let mut side: Vec<AnyElement> = Vec::new();
        if !self.find.artists.is_empty() {
            side.push(section("artists", accent).into_any_element());
            for (i, (name, pic)) in self.find.artists.clone().into_iter().take(4).enumerate() {
                let c = self.art(pic.as_ref(), 46., 23., cx);
                let n2 = name.clone();
                side.push(self.side_row(("fa", i), c, name, "Artist".into()).on_click(cx.listener(move |this, _, _, cx| this.open_place(Place::Artist(n2.clone()), None, cx))).into_any_element());
            }
        }
        if !self.find.albums.is_empty() {
            side.push(section("albums", accent).pt(px(10.)).into_any_element());
            for (i, al) in self.find.albums.clone().into_iter().take(5).enumerate() {
                let c = self.art(al.artwork.as_ref(), 46., 8., cx);
                let sub = [al.artist.clone(), al.year.map(|y| y.to_string()).unwrap_or_default()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                side.push(self.side_row(("fl", i), c, al.name.clone(), sub).on_click(cx.listener(move |this, _, _, cx| this.open_place(Place::Album { name: al.name.clone(), artist: al.artist.clone() }, None, cx))).into_any_element());
            }
        }
        if !lists.is_empty() {
            side.push(section("your playlists", accent).pt(px(10.)).into_any_element());
            for (i, l) in lists.into_iter().enumerate() {
                let c = self.art(l.p.artwork.as_ref(), 46., 8., cx);
                let sub = match l.from {
                    From::Own => "made in lamp".into(),
                    From::On(s) => s.name().to_string(),
                };
                side.push(self.side_row(("fp", i), c, l.p.name.clone(), sub).on_click(cx.listener(move |this, _, _, cx| this.open_list(l.clone(), cx))).into_any_element());
            }
        }
        if side.is_empty() && busy {
            side.push(ghost_rows("sf", 5).into_any_element());
        }
        // beside an open panel in a small window: one above the other
        let thin = self.wide < 520.;
        div()
            .size_full()
            .pt(px(6.))
            .flex()
            .when(thin, |d| d.flex_col())
            .gap(px(if self.wide > 860. { 26. } else { 14. }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .when(!thin, |d| d.h_full())
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(div().flex().flex_none().items_end().justify_between().px(px(10.)).child(section("songs", accent)).child(muted(13.).child(state)))
                    .child(div().flex_1().min_h_0().child(songs)),
            )
            .child(div().id("s-side").flex_none().map(|d| if thin { d.w_full().h(relative(0.42)) } else { d.w(px(if self.wide > 860. { 290. } else { 236. })).h_full() }).overflow_y_scroll().flex().flex_col().gap(px(3.)).children(side))
            .into_any_element()
    }

    fn side_row(&self, id: impl Into<gpui::ElementId>, cover: gpui::Div, name: String, sub: String) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .h(px(60.))
            .flex_none()
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(px(14.))
            .cursor_pointer()
            .hover(|s| s.bg(rgba(theme::HOVER)))
            .active(|s| s.bg(rgba(theme::PRESSED)))
            .child(cover)
            .child(div().flex_1().min_w_0().child(div().truncate().text_size(px(14.)).font_weight(FontWeight::MEDIUM).child(name)).child(muted(12.5).truncate().child(sub)))
            .child(icon("right", 15.).text_color(rgb(theme::DIM)))
    }

    // ---------- artists, albums, moods ----------

    /// `from`: the service the name came from; otherwise your own best one.
    pub(crate) fn open_place(&mut self, place: Place, from: Option<Service>, cx: &mut Context<Self>) {
        self.leave_immersive(); // its page is out there
        cx.notify();
        if self.page == Page::Place && self.spot.as_ref().is_some_and(|s| s.place == place && s.failed.is_none()) {
            return;
        }
        let can = self.players();
        let from = match place {
            Place::Mood(_) => Service::YouTubeMusic,
            _ => from.filter(|s| *s == Service::Files || can.contains(s)).unwrap_or(can[0]),
        };
        match &place {
            Place::Artist(a) => self.touch(format!("artist {a}").to_lowercase()),
            Place::Album { name, artist } => self.touch(format!("album {name} {artist}").to_lowercase()),
            Place::Mood(_) => {}
        }
        self.leave();
        self.page = Page::Place;
        self.menu = None;
        // Where to look, one after the other. A free Spotify account can't play an album, but it knows what's on it
        let mut order = vec![from];
        if !matches!(place, Place::Mood(_)) {
            let knows = [(Service::YouTubeMusic, true), (Service::Spotify, self.spotify.is_some() && self.sp_account.is_some()), (Service::AppleMusic, self.apple.is_some() && self.am_signed_in)];
            order.extend(can.into_iter().chain(knows.into_iter().filter(|k| k.1).map(|k| k.0)));
            let mut seen = vec![];
            order.retain(|s| !seen.contains(s) && { seen.push(*s); true });
        }
        let key = |s: Service| format!("{s:?} {place:?}").to_lowercase();
        let mut spot = Spot { place: place.clone(), from, art: None, year: None, tracks: Arc::default(), albums: vec![], loading: true, failed: None };
        for s in order.iter().filter(|s| **s != Service::Files) {
            if let Some((art, year, tracks, albums)) = store::get::<(Option<String>, Option<u16>, Vec<Track>, Vec<Album>)>("place", &key(*s), 24 * 3) {
                (spot.from, spot.art, spot.year, spot.tracks, spot.albums, spot.loading) = (*s, art, year, Arc::new(tracks), albums, false);
                self.spot = Some(spot);
                return cx.notify();
            }
        }
        self.spot = Some(spot);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (mut res, mut by) = (Err(String::new()), from);
            for (i, s) in order.into_iter().enumerate() {
                let Ok(Some(ask)) = this.update(cx, |this, _| this.spot.as_ref().is_some_and(|s| s.place == place).then(|| this.ask_place(&place, s))) else { return };
                let got = ask.await;
                if matches!(&got, Ok(r) if !r.2.is_empty()) {
                    (res, by) = (got, s);
                    break;
                }
                tracing::info!("{place:?} on {}: {:?}", s.name(), got.as_ref().err());
                // if nobody has it, say what the first one said
                if i == 0 {
                    res = got;
                }
            }
            // no page for it anywhere: then the songs that say they're on it
            if let (Err(_), Place::Album { name, artist }) = (&res, &place) {
                let Ok(y) = this.update(cx, |this, _| this.ytm.clone()) else { return };
                let (name, artist) = (name.clone(), artist.clone());
                if let Ok((a, t)) = services::job(async move { y.album_from_songs(&name, &artist).await }).await {
                    (res, by) = (Ok((a.artwork, a.year, t, vec![])), Service::YouTubeMusic);
                }
            }
            let _ = this.update(cx, |this, cx| {
                let Some(s) = this.spot.as_mut().filter(|s| s.place == place) else { return };
                s.loading = false;
                match res {
                    Ok(r) => {
                        if !r.2.is_empty() && by != Service::Files {
                            store::put("place", &format!("{by:?} {place:?}").to_lowercase(), &r);
                        }
                        (s.from, s.art, s.year, s.tracks, s.albums) = (by, r.0, r.1, Arc::new(r.2), r.3);
                    }
                    Err(e) => {
                        tracing::warn!("didn't load: {e}");
                        s.failed = Some(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    #[allow(clippy::type_complexity)]
    fn ask_place(&self, p: &Place, from: Service) -> services::Ask<(Option<String>, Option<u16>, Vec<Track>, Vec<Album>)> {
        let y = self.ytm.clone();
        let whole = |a: Artist| (a.artwork, None, a.tracks, a.albums);
        let am_album = |a: &lamp_webplay::AmAlbum| Album { name: a.name.clone(), artist: a.artist.clone(), artwork: a.artwork.clone(), year: a.year, single: a.single };
        match (p.clone(), from) {
            (Place::Mood(m), _) => {
                services::job(async move {
                    use lamp_core::Source;
                    let t = y.search_tracks(&format!("{m} songs")).await?;
                    Ok((t.first().and_then(|t| t.artwork.clone()), None, t, vec![]))
                })
            }
            (Place::Artist(n), Service::AppleMusic) if self.apple.is_some() => {
                let f = self.apple.as_ref().unwrap().artist(&n);
                Box::pin(async move { f.await.map(|a| (a.artwork, None, a.tracks.into_iter().map(services::am_track).collect(), a.albums.iter().map(am_album).collect())) })
            }
            (Place::Album { name, artist }, Service::AppleMusic) if self.apple.is_some() => {
                let f = self.apple.as_ref().unwrap().album(&name, &artist);
                Box::pin(async move { f.await.map(|a| (a.artwork, a.year, a.tracks.into_iter().map(services::am_track).collect(), vec![])) })
            }
            (Place::Artist(n), Service::Spotify) if self.spotify.is_some() => {
                let sp = self.spotify.clone().unwrap();
                services::job(async move {
                    // Spotify's songs; the picture and the album list come from YouTube Music, by name
                    let (t, a) = tokio::join!(sp.artist_songs(&n), y.artist(&n));
                    let a = a.unwrap_or_default();
                    Ok((a.artwork, None, t?, a.albums))
                })
            }
            (Place::Album { name, artist }, Service::Spotify) if self.spotify.is_some() => {
                let sp = self.spotify.clone().unwrap();
                services::job(async move {
                    let t = sp.album_songs(&name, &artist).await?;
                    Ok((t.first().and_then(|t| t.artwork.clone()), None, t, vec![]))
                })
            }
            (Place::Artist(n), Service::Files) => {
                let (mine, disk) = (self.disk.by(&n), self.disk.clone());
                services::job(async move {
                    // your songs and albums; the picture, and what else there is, come from YouTube Music, by name
                    let a = if mine.is_empty() { Artist::default() } else { y.artist(&n).await.unwrap_or_default() };
                    let mut albums = disk.albums_by(&n);
                    let more: Vec<Album> = a.albums.into_iter().filter(|x| !albums.iter().any(|m| m.name.eq_ignore_ascii_case(&x.name))).collect();
                    albums.extend(more);
                    Ok((a.artwork.or_else(|| mine.iter().find_map(|t| t.artwork.clone())), None, mine, albums))
                })
            }
            (Place::Album { name, artist }, Service::Files) => {
                let (year, t) = self.disk.album(&name, &artist);
                Box::pin(async move { Ok((t.iter().find_map(|t| t.artwork.clone()), year, t, vec![])) })
            }
            (Place::Artist(n), _) => services::job(async move { Ok(whole(y.artist(&n).await?)) }),
            (Place::Album { name, artist }, _) => {
                services::job(async move {
                    let (a, t) = y.album(&name, &artist).await?;
                    Ok((a.artwork, a.year, t, vec![]))
                })
            }
        }
    }

    pub(crate) fn place_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(s) = self.spot.clone() else { return div().into_any_element() };
        let tracks = s.tracks.clone();
        let n = tracks.len();
        let ms: u64 = tracks.iter().filter_map(|t| t.duration_ms).sum();
        let artist = matches!(s.place, Place::Artist(_));
        if artist {
            return self.artist_page(s, cx);
        }
        self.song_list(
            "place",
            tracks.clone(),
            None,
            !matches!(s.place, Place::Album { .. }),
            move |this, cx| {
                let (kind, name) = match &s.place {
                    Place::Artist(n) => ("artist".to_string(), n.clone()),
                    Place::Album { name, .. } => (s.year.map(|y| format!("album · {y}")).unwrap_or("album".into()), name.clone()),
                    Place::Mood(m) => ("mood".into(), m.clone()),
                };
                let sub = match (&s.failed, s.loading) {
                    (Some(e), _) => why(e),
                    (_, true) => "loading\u{2026}".into(),
                    _ => format!("{} · {} · from {}", view::many(n, "song"), view::long(ms), s.from.name()),
                };
                let mut extra: Vec<AnyElement> = Vec::new();
                if let Place::Album { artist, .. } = &s.place {
                    if !artist.is_empty() {
                        let (a, from) = (artist.clone(), s.from);
                        extra.push(button("al-artist", artist.clone()).h(px(40.)).rounded(px(14.)).child(icon("right", 14.)).on_click(cx.listener(move |this, _, _, cx| this.open_place(Place::Artist(a.clone()), Some(from), cx))).into_any_element());
                    }
                }
                let h = this.hero(s.art.clone(), 18., kind, name, sub, tracks.clone(), extra, cx);
                let page = div().child(h).when(s.loading, |d| d.child(ghost_rows("plg", 7)));
                page.into_any_element()
            },
            cx,
        )
    }

    /// Songs first, then the records they came from.
    fn artist_page(&mut self, s: Spot, cx: &mut Context<Self>) -> AnyElement {
        let Place::Artist(name) = &s.place else { return div().into_any_element() };
        let n = s.tracks.len();
        let sub = match (&s.failed, s.loading) {
            (Some(e), _) => why(e),
            (_, true) => "loading\u{2026}".into(),
            _ if self.has_top() => String::new(),
            _ => format!("{} · {} · from {}", view::many(n, "top song"), view::many(s.albums.len(), "record"), s.from.name()),
        };
        let h = match self.artist_top(name, &sub, &s.tracks, cx) {
            Some(h) => h,
            None => self.hero(s.art.clone(), 98., "artist".into(), name.clone(), sub, s.tracks.clone(), vec![], cx),
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        for i in 0..n.min(30) {
            let all = s.tracks.clone();
            rows.push(self.row(("pa", i), Some(i), &s.tracks[i], true, None, &[], cx).flex_none().on_click(cx.listener(move |this, _, _, cx| this.play_list(all.to_vec(), i, cx))).into_any_element());
        }
        let rest = rows.split_off(rows.len().min(8));
        let mut page = div().id("artist").size_full().overflow_y_scroll().pb(px(30.)).flex().flex_col().child(h);
        if s.loading {
            page = page.child(ghost_rows("pag", 7));
        }
        if n > 0 {
            page = page.child(section("top songs", self.accent).flex_none().px(px(8.)).pb(px(8.))).children(rows);
        }
        for (key, title, single) in [("pl-al", "albums", false), ("pl-si", "singles", true)] {
            let cards = self.album_cards(&s.albums.iter().filter(|a| a.single == single).cloned().collect::<Vec<_>>(), s.from, key, cx);
            if !cards.is_empty() {
                page = page.child(self.strip(key, section(title, self.accent), cards, 170., cx).px(px(8.)).pt(px(26.)));
            }
        }
        if !rest.is_empty() {
            page = page.child(section("more songs", self.accent).flex_none().px(px(8.)).pt(px(26.)).pb(px(8.))).children(rest);
        }
        page.into_any_element()
    }

    fn album_cards(&mut self, l: &[Album], from: Service, key: &'static str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        l.iter()
            .take(30)
            .enumerate()
            .map(|(i, al)| {
                let c = self.art(al.artwork.as_ref(), 152., 14., cx);
                let al = al.clone();
                let (name, year) = (al.name.clone(), al.year);
                div()
                    .id((key, i + 10))
                    .w(px(152.))
                    .flex_none()
                    .cursor_pointer()
                    .rounded(px(14.))
                    .hover(|s| s.opacity(0.86))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_place(Place::Album { name: al.name.clone(), artist: al.artist.clone() }, Some(from), cx)))
                    .child(c.shadow(vec![shadow(0x00000090, 12., 26., -12.)]))
                    .child(div().pt(px(8.)).truncate().text_size(px(13.5)).font_weight(FontWeight::MEDIUM).child(name))
                    .child(muted(12.5).child(year.map(|y| y.to_string()).unwrap_or_default()))
                    .into_any_element()
            })
            .collect()
    }

    /// A name you can go to: it lights up and underlines under the mouse.
    pub(crate) fn link(&self, id: impl Into<gpui::ElementId>, text: String, place: Place, from: Option<Service>, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let accent = theme::mix(self.accent, 0xffffff, 0.35);
        div()
            .id(id)
            .min_w_0()
            .truncate()
            .cursor_pointer()
            .hover(move |s| s.text_color(rgb(accent)).underline())
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.open_place(place.clone(), from, cx);
            }))
            .child(text)
    }
    /// A song's artists, each a way to their page.
    pub(crate) fn artist_links(&self, id: &'static str, t: &Track, cx: &mut Context<Self>) -> gpui::Div {
        let n = t.artists.len().min(4);
        div().flex().min_w_0().max_w_full().overflow_hidden().children(t.artists.iter().take(n).enumerate().map(|(i, a)| {
            let more = i + 1 < n;
            // too long: the last names give way first, before the ones ahead of them
            let name = if more { format!("{a},\u{a0}") } else { a.clone() };
            div().flex().min_w_0().flex_shrink(40f32.powi(i as i32)).child(self.link((id, i), name, Place::Artist(a.clone()), Some(t.service), cx))
        }))
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(s: Service, title: &str, by: &str) -> Track {
        Track { id: format!("{s:?}{title}"), service: s, title: title.into(), artists: vec![by.into()], album: None, duration_ms: None, artwork: None }
    }
    #[test]
    fn one_list_from_three() {
        use Service::*;
        let y = vec![t(YouTubeMusic, "Creep", "Radiohead"), t(YouTubeMusic, "Nude", "Radiohead"), t(YouTubeMusic, "Nude (Live)", "Radiohead")];
        let am = vec![t(AppleMusic, "Nude", "Radiohead"), t(AppleMusic, "Let Down", "Radiohead")];
        let h = fuse("nude", &[(YouTubeMusic, y), (AppleMusic, am)], &[], &[AppleMusic, YouTubeMusic]);
        assert_eq!((h[0].t.title.as_str(), h[0].t.service, h[0].also.len()), ("Nude", AppleMusic, 1));
        // each once, and a live version is its own song
        assert_eq!(h.len(), 4);
        // songs you like come up even when no service answered
        let h = fuse("let", &[], &[t(Spotify, "Let Down", "Radiohead")], &[YouTubeMusic]);
        assert_eq!(h[0].t.service, Spotify);
    }
}
