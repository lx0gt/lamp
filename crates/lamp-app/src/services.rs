//! Libraries, search, playlists and sign-ins. Every service answers the same five questions, so the rest of lamp
//! asks them in one place and never cares who's answering.

use crate::*;

pub(crate) type Ask<T> = std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, String>>>>;

/// Work on tokio's threads, awaited from GPUI's.
pub(crate) fn job<T: Send + 'static>(f: impl std::future::Future<Output = anyhow::Result<T>> + Send + 'static) -> Ask<T> {
    let j = rt().spawn(f);
    Box::pin(async move { j.await.map_err(|e| e.to_string())?.map_err(|e| format!("{e:#}")) })
}
fn no<T: 'static>(why: &str) -> Ask<T> {
    let w = why.to_string();
    Box::pin(async move { Err(w) })
}

pub(crate) fn am_track(t: lamp_webplay::AmTrack) -> Track {
    Track { id: t.id, service: Service::AppleMusic, title: t.title, artists: t.artists, album: t.album, duration_ms: t.duration_ms, artwork: t.artwork }
}

impl Lamp {
    pub(crate) fn connected(&self, s: Service) -> bool {
        match s {
            Service::YouTubeMusic => self.signed_in,
            Service::Spotify => self.sp_account.is_some(),
            Service::AppleMusic => self.am_signed_in,
            Service::Files => !self.settings.folders.is_empty(),
        }
    }

    // ---------- the five questions ----------

    pub(crate) fn ask_search(&self, s: Service, q: &str) -> Ask<Vec<Track>> {
        let q = q.to_string();
        match s {
            Service::YouTubeMusic => {
                let y = self.ytm.clone();
                job(async move { y.search_tracks(&q).await })
            }
            Service::Spotify => match self.spotify.clone() {
                Some(sp) => job(async move { sp.search_tracks(&q).await }),
                None => no("Spotify isn't set up yet"),
            },
            Service::AppleMusic => match &self.apple {
                Some(a) => {
                    let f = a.search(&q);
                    Box::pin(async move { f.await.map(|l| l.into_iter().map(am_track).collect()) })
                }
                None => no("Apple Music isn't set up yet"),
            },
            Service::Files => {
                let l = self.disk.search(&q);
                Box::pin(async move { Ok(l) })
            }
        }
    }
    /// What you like there, the newest first, and the day of each song where the service says so.
    pub(crate) fn ask_liked(&self, s: Service) -> Ask<(Vec<Track>, Vec<i64>)> {
        match s {
            Service::YouTubeMusic => {
                let y = self.ytm.clone();
                job(async move { Ok((y.liked(5000).await?, vec![])) })
            }
            Service::Spotify => match self.spotify.clone() {
                Some(sp) => job(async move { Ok((sp.liked(5000).await?, vec![])) }),
                None => no("Spotify isn't set up yet"),
            },
            Service::AppleMusic => match &self.apple {
                Some(a) => {
                    let f = a.liked();
                    Box::pin(async move { f.await.map(|l| { let days = l.iter().map(|t| t.added.unwrap_or(0)).collect(); (l.into_iter().map(am_track).collect(), days) }) })
                }
                None => no("Apple Music isn't set up yet"),
            },
            // your folders have a place of their own in the library
            Service::Files => Box::pin(async { Ok((vec![], vec![])) }),
        }
    }
    /// (not the one with your favourites: those are in Liked songs)
    pub(crate) fn ask_lists(&self, s: Service) -> Ask<Vec<PlaylistSummary>> {
        match s {
            Service::YouTubeMusic => {
                let y = self.ytm.clone();
                job(async move { Ok(y.playlists().await?.into_iter().filter(|p| !matches!(p.id.trim_start_matches("VL"), "LM" | "LL")).collect()) })
            }
            Service::Spotify => match self.spotify.clone() {
                Some(sp) => job(async move { Ok(sp.playlists().await?.into_iter().map(|p| PlaylistSummary { id: p.id, name: p.name, artwork: p.artwork, track_count: p.track_count }).collect()) }),
                None => no("Spotify isn't set up yet"),
            },
            Service::AppleMusic => match &self.apple {
                Some(a) => {
                    let f = a.playlists();
                    Box::pin(async move { f.await.map(|l| l.into_iter().map(|p| PlaylistSummary { id: p.id, name: p.name, artwork: p.artwork, track_count: None }).collect()) })
                }
                None => no("Apple Music isn't set up yet"),
            },
            // your folders have a place of their own in the library
            Service::Files => Box::pin(async { Ok(vec![]) }),
        }
    }
    pub(crate) fn ask_tracks(&self, l: &List) -> Ask<Vec<Track>> {
        let id = l.p.id.clone();
        match l.from {
            From::Own => {
                let t = self.own.iter().find(|o| o.id == id).map(|o| o.tracks.clone()).unwrap_or_default();
                Box::pin(async move { Ok(t) })
            }
            From::On(Service::YouTubeMusic) => {
                let y = self.ytm.clone();
                job(async move { y.playlist_tracks(&id, 5000).await })
            }
            From::On(Service::Spotify) => match self.spotify.clone() {
                Some(sp) => job(async move { sp.playlist_tracks(&id, 5000).await }),
                None => no("Spotify isn't set up yet"),
            },
            From::On(Service::AppleMusic) => match &self.apple {
                Some(a) => {
                    let f = a.playlist_tracks(&id);
                    Box::pin(async move { f.await.map(|l| l.into_iter().map(am_track).collect()) })
                }
                None => no("Apple Music isn't set up yet"),
            },
            From::On(Service::Files) => {
                let t = self.disk_list(&id);
                Box::pin(async move { Ok(t) })
            }
        }
    }
    /// The same recording on YouTube Music.
    pub(crate) fn ask_twin(&self, t: &Track) -> Ask<Track> {
        let (y, t) = (self.ytm.clone(), t.clone());
        job(async move { on_youtube(&y, &t).await })
    }
    /// Songs that go well after this one, best first. YouTube Music's radio is the best at this, so every song uses
    /// it, wherever it's played; the service's own mix is the way out when it can't be found there.
    pub(crate) fn ask_radio(&self, seed: &Track) -> Ask<Vec<Track>> {
        let (y, t) = (self.ytm.clone(), seed.clone());
        let radio = job(async move {
            let m = if t.service == Service::YouTubeMusic {
                t
            } else {
                on_youtube(&y, &t).await?
            };
            y.mix(&m).await
        });
        let own: Ask<Vec<Track>> = match (seed.service, &self.apple, self.spotify.clone()) {
            (Service::AppleMusic, Some(a), _) => {
                let f = a.mix(&seed.id, seed.artists.first().map(|s| s.as_str()).unwrap_or(""));
                Box::pin(async move { f.await.map(|l| l.into_iter().map(am_track).collect()) })
            }
            (Service::Spotify, _, Some(sp)) => {
                let t = seed.clone();
                job(async move { sp.mix(&t).await })
            }
            _ => no("nothing else to ask"),
        };
        Box::pin(async move {
            match radio.await {
                Ok(l) if l.len() > 3 => Ok(l),
                _ => own.await,
            }
        })
    }
    /// These songs on this service, in the same order. One it doesn't have stays as it is: lamp plays them all.
    pub(crate) fn ask_same(&self, songs: Vec<Track>, on: Service) -> Ask<Vec<Track>> {
        let term = |w: &Track| format!("{} {}", w.title, w.artists.first().cloned().unwrap_or_default());
        match (on, &self.apple, self.spotify.clone()) {
            (Service::Spotify, _, Some(sp)) => job(async move {
                let asks: Vec<_> = songs
                    .into_iter()
                    .map(|w| {
                        let (sp, q) = (sp.clone(), term(&w));
                        tokio::spawn(async move {
                            if w.service == Service::Spotify {
                                return w;
                            }
                            let f = sp.search_tracks(&q).await.unwrap_or_default();
                            matching::best(&w, &f).cloned().unwrap_or(w)
                        })
                    })
                    .collect();
                let mut out = Vec::new();
                for a in asks {
                    out.extend(a.await.ok());
                }
                Ok(out)
            }),
            (Service::AppleMusic, Some(a), _) => {
                let asks: Vec<_> = songs.into_iter().map(|w| { let f = (w.service != Service::AppleMusic).then(|| a.search(&term(&w))); (w, f) }).collect();
                Box::pin(async move {
                    let mut out = Vec::new();
                    for (w, f) in asks {
                        let found: Vec<Track> = match f {
                            Some(f) => f.await.map(|l| l.into_iter().map(am_track).collect()).unwrap_or_default(),
                            None => vec![],
                        };
                        out.push(matching::best(&w, &found).cloned().unwrap_or(w));
                    }
                    Ok(out)
                })
            }
            _ => Box::pin(async move { Ok(songs) }),
        }
    }

    // ---------- home ----------

    pub(crate) fn load_home(&mut self, cx: &mut Context<Self>) {
        self.load_feed(cx);
        // yesterday's Home at once, today's a moment later
        if self.home.is_none() {
            if let Some(h) = store::get::<Home>("home", "v2", 24 * 14) {
                self.home = Some(Arc::new(h));
            }
        }
        let y = self.ytm.clone();
        let ask = job(async move { y.home().await });
        // Spotify and Apple songs too: YouTube Music only knows its own
        let mine = rt().spawn_blocking(|| store::plays().into_iter().rev().take(200).map(|p| p.track).collect::<Vec<_>>());
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let mine = mine.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(mut h) => {
                        player::blend(&mut h.recent, mine);
                        store::put("home", "v2", &h);
                        this.home = Some(Arc::new(h));
                        this.home_error = None;
                    }
                    Err(e) if this.home.is_none() => this.home_error = Some(e),
                    Err(_) => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ---------- library ----------

    /// The services Library is showing.
    pub(crate) fn showing(&self) -> Vec<Service> {
        if self.settings.mixed {
            [Service::YouTubeMusic, Service::Spotify, Service::AppleMusic].into_iter().filter(|s| self.connected(*s)).collect()
        } else {
            vec![self.source]
        }
    }

    pub(crate) fn load_library(&mut self, cx: &mut Context<Self>) {
        // somebody's library from a file, to look at the app with something in it
        if let Some(l) = std::env::var_os("LAMP_LIBRARY").and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()) {
            (self.liked_on, self.lists) = l;
            return self.blend_favs();
        }
        let from: Vec<Service> = self.showing().into_iter().filter(|s| self.connected(*s)).collect();
        if from.is_empty() {
            self.liked_on.clear();
            self.lists.clear();
            self.blend_favs();
            return;
        }
        let key = format!("{from:?}");
        if self.library_key != key {
            self.library_key = key.clone();
            // what it looked like last time, while the real thing loads
            let (l, p) = store::get("library 2", &key, 24 * 60).unwrap_or_default();
            self.liked_on = l;
            self.lists = p;
            self.blend_favs();
        }
        self.library_loading = true;
        self.library_error = None;
        if from.contains(&Service::YouTubeMusic) && !self.ytm.is_signed_in() {
            cx.notify();
            return; // the player page brings the sign-in in a moment, and this runs again
        }
        let asks: Vec<_> = from.iter().map(|&s| (s, self.ask_liked(s), self.ask_lists(s))).collect();
        cx.spawn(async move |this, cx| {
            let (mut liked, mut lists, mut errors) = (Vec::new(), Vec::new(), Vec::new());
            for (s, l, p) in asks {
                match l.await {
                    Ok(v) => liked.push((s, v)),
                    Err(e) => errors.push(format!("{} songs: {e}", s.name())),
                }
                match p.await {
                    Ok(v) => lists.extend(v.into_iter().map(|p| List { p, from: From::On(s) })),
                    Err(e) => errors.push(format!("{} playlists: {e}", s.name())),
                }
            }
            let _ = this.update(cx, |this, cx| {
                if this.library_key != key {
                    return; // the source changed while this was loading
                }
                this.library_loading = false;
                // (an empty answer doesn't wipe out what was there: YouTube has bad moments)
                let mut new = false;
                for (s, (songs, days)) in liked.into_iter().filter(|l: &(Service, (Vec<Track>, Vec<i64>))| !l.1.0.is_empty()) {
                    new = true;
                    this.note_days(s, &songs, &days);
                    match this.liked_on.iter_mut().find(|l| l.0 == s) {
                        Some(l) => l.1 = songs,
                        None => this.liked_on.push((s, songs)),
                    }
                }
                if new {
                    this.liked_on.retain(|l| from.contains(&l.0));
                    this.blend_favs();
                }
                if errors.is_empty() || !lists.is_empty() {
                    this.lists = lists;
                }
                this.library_error = errors.into_iter().next();
                store::put("library 2", &key, &(&this.liked_on, &this.lists));
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn set_source(&mut self, s: Option<Service>, cx: &mut Context<Self>) {
        self.settings.mixed = s.is_none();
        if let Some(s) = s {
            self.source = s;
            self.settings.source = match s {
                Service::Spotify => "spotify".into(),
                Service::AppleMusic => "apple".into(),
                Service::YouTubeMusic | Service::Files => "youtube".into(),
            };
            if s == Service::AppleMusic && self.apple.is_none() {
                self.apple_pending = true; // its page starts the first time it's needed
            }
        }
        self.settings.save();
        self.load_library(cx);
        cx.notify();
    }

    pub(crate) fn open_list(&mut self, l: List, cx: &mut Context<Self>) {
        self.touch(format!("list {}", l.p.id));
        self.leave();
        self.page = Page::Playlist;
        self.menu = None;
        self.f.within.clone().update(cx, |i, cx| i.set_text("", cx));
        let mut tracks = Vec::new();
        if let From::On(Service::Files) = l.from {
            self.look_in_folders(cx);
        } else if let From::On(s) = l.from {
            tracks = store::get("tracks", &format!("{s:?}{}", l.p.id), 24 * 30).unwrap_or_default();
        }
        self.open = Some(Open { list: l.clone(), tracks, loading: true, failed: None });
        let ask = self.ask_tracks(&l);
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let _ = this.update(cx, |this, cx| {
                let Some(o) = this.open.as_mut().filter(|o| o.list == l) else { return };
                o.loading = false;
                match res {
                    Ok(t) => {
                        if let From::On(s @ (Service::YouTubeMusic | Service::Spotify | Service::AppleMusic)) = l.from {
                            store::put("tracks", &format!("{s:?}{}", l.p.id), &t);
                        }
                        o.tracks = t;
                    }
                    Err(e) => o.failed = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    // ---------- Apple's page ----------

    pub(crate) fn make_apple(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.apple_pending = false;
        self.am_error = None;
        self.am_ready = false;
        let old = (self.apple.take(), self._apple_ctx.take());
        let parent = lamp_webplay::Parent::of(window);
        let tx = self.msg_tx.clone();
        let dir = YouTubeMusic::default_storage_dir().with_file_name("apple-webview");
        // never inside a redraw: see lamp_webplay::Parent
        cx.spawn(async move |this, cx| {
            drop(old);
            let Some(parent) = parent else { return };
            let made = lamp_webplay::ApplePlayer::new_child(&parent, dir, move |e| {
                let _ = tx.try_send(Msg::Am(e));
            });
            let _ = this.update(cx, |this, cx| {
                match made {
                    Ok((p, c)) => {
                        this.apple = Some(Rc::new(p));
                        this._apple_ctx = Some(lamp_webplay::WebContextHolder(c));
                    }
                    Err(e) => {
                        tracing::error!("the Apple Music page didn't start: {e:#}");
                        this.am_error = Some(format!("couldn't start the Apple Music page: {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ---------- favourites ----------

    /// Your favourites are one list, whichever service a song came from: what you liked on each of them, and what you
    /// kept here.
    pub(crate) fn blend_favs(&mut self) {
        let hide: std::collections::HashSet<&String> = self.favs.hide.iter().collect();
        let lists: Vec<Vec<Track>> = std::iter::once(&self.favs.add).chain(self.liked_on.iter().map(|l| &l.1)).filter(|l| !l.is_empty()).cloned().collect();
        self.liked = matching::by_date(&lists, &self.favs.when);
        self.liked.retain(|t| !hide.contains(&matching::key(t)));
        self.liked_keys = self.liked.iter().map(matching::key).collect();
    }
    /// The day each song was liked: what the service says, or today for one that's new on top of its list.
    fn note_days(&mut self, s: Service, songs: &[Track], days: &[i64]) {
        let before = self.favs.when.len();
        let mut changed = false;
        for (t, d) in songs.iter().zip(days).filter(|d| *d.1 > 0) {
            changed |= self.favs.when.insert(matching::key(t), *d) != Some(*d);
        }
        if days.iter().all(|d| *d == 0) {
            if let Some((_, old)) = self.liked_on.iter().find(|l| l.0 == s).filter(|l| !l.1.is_empty()) {
                let old: std::collections::HashSet<String> = old.iter().map(matching::key).collect();
                let now = together::now_ms();
                for (i, t) in songs.iter().take_while(|t| !old.contains(&matching::key(t))).take(200).enumerate() {
                    self.favs.when.entry(matching::key(t)).or_insert(now - i as i64);
                }
            }
        }
        if changed || self.favs.when.len() != before {
            store::save_favs(&self.favs);
        }
    }
    /// Keep this song, or let it go again.
    pub(crate) fn fav(&mut self, t: &Track, cx: &mut Context<Self>) {
        let k = matching::key(t);
        if self.likes(t) {
            self.favs.add.retain(|x| matching::key(x) != k);
            self.favs.hide.push(k);
            self.toast("removed from favourites", cx);
        } else {
            self.favs.hide.retain(|x| *x != k);
            self.favs.add.insert(0, t.clone());
            self.favs.when.insert(k.clone(), together::now_ms());
            self.toast("added to favourites", cx);
        }
        store::save_favs(&self.favs);
        self.blend_favs();
        cx.notify();
    }

    // ---------- lamp's own playlists ----------

    pub(crate) fn save_own(&mut self) {
        store::save_own_lists(&self.own);
    }

    pub(crate) fn add_to_own(&mut self, id: Option<String>, tracks: Vec<Track>, name: &str, cx: &mut Context<Self>) {
        let i = match id.and_then(|id| self.own.iter().position(|o| o.id == id)) {
            Some(i) => i,
            None => {
                self.own.push(store::OwnList { id: format!("lamp-{:x}", together::now_ms()), name: name.into(), tracks: vec![] });
                self.own.len() - 1
            }
        };
        let o = &mut self.own[i];
        let before = o.tracks.len();
        for t in tracks {
            if !o.tracks.iter().any(|x| x.id == t.id && x.service == t.service) {
                o.tracks.push(t);
            }
        }
        let (n, name) = (o.tracks.len() - before, o.name.clone());
        self.save_own();
        self.toast(if n == 0 { format!("already in {name}") } else { format!("added to {name}") }, cx);
    }

    /// Copy the open playlist to another service's songs, as a playlist in lamp. Songs that can't be found there
    /// stay as they are, so nothing is lost.
    pub(crate) fn bring_over(&mut self, to: Service, cx: &mut Context<Self>) {
        let Some(o) = &self.open else { return };
        if self.bringing.is_some() || o.tracks.is_empty() {
            return;
        }
        let (tracks, name) = (o.tracks.clone(), format!("{} · {}", o.list.p.name, to.name()));
        let total = tracks.len();
        self.bringing = Some((0, total));
        cx.spawn(async move |this, cx| {
            let mut out = Vec::with_capacity(total);
            let mut missing = 0;
            for group in tracks.chunks(5) {
                let Ok(asks) = this.update(cx, |this, cx| {
                    this.bringing = Some((out.len(), total));
                    cx.notify();
                    group
                        .iter()
                        .map(|t| (t.service != to).then(|| this.ask_search(to, &format!("{} {}", t.title, t.artists.first().cloned().unwrap_or_default()))))
                        .collect::<Vec<_>>()
                }) else {
                    return;
                };
                for (t, ask) in group.iter().zip(asks) {
                    let found = match ask {
                        Some(a) => a.await.ok().and_then(|f| matching::best(t, &f).cloned()),
                        None => Some(t.clone()),
                    };
                    missing += found.is_none() as usize;
                    out.push(found.unwrap_or_else(|| t.clone()));
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.bringing = None;
                this.add_to_own(None, out, &name, cx);
                this.toast(
                    if missing == 0 { format!("{total} songs copied to \u{201c}{name}\u{201d}") } else { format!("{} of {total} songs found on {}. the rest stayed as they were", total - missing, to.name()) },
                    cx,
                );
            });
        })
        .detach();
        cx.notify();
    }
}

/// This song on YouTube Music, by the same people. The first search doesn't always have it, however well known it is,
/// and what it has then are covers: so it's asked once more in fewer words, and after that among the videos.
async fn on_youtube(y: &lamp_ytm::YouTubeMusic, t: &Track) -> anyhow::Result<Track> {
    let first = y.search_tracks(&format!("{} {}", t.title, t.artist_line())).await;
    if let Some(m) = first.as_ref().ok().and_then(|f| matching::best(t, f)) {
        return Ok(m.clone());
    }
    let short = format!("{} {}", t.artists.first().cloned().unwrap_or_default(), matching::core_title(&t.title));
    let second = y.search_tracks(&short).await;
    if let Some(m) = second.as_ref().ok().and_then(|f| matching::best(t, f)) {
        return Ok(m.clone());
    }
    if let Some(v) = y.videos(&short).await.ok().and_then(|f| f.into_iter().find(|v| matching::same_artist(t, v) == Some(true) && matching::score(t, v) >= 0.6)) {
        return Ok(v);
    }
    let found = first?;
    tracing::info!("nothing by {} among {} for {}", t.artist_line(), found.len(), t.title);
    matching::perhaps(t, &found).cloned().ok_or_else(|| anyhow::anyhow!("not on YouTube Music"))
}
