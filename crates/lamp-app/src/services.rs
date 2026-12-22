//! Libraries, search, playlists and sign-ins. Every service answers the same five questions, so the rest of lamp
//! asks them in one place and never cares who's answering.

use crate::*;

pub(crate) type Ask<T> = std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, String>>>>;

/// Work on tokio's threads, awaited from GPUI's.
fn job<T: Send + 'static>(f: impl std::future::Future<Output = anyhow::Result<T>> + Send + 'static) -> Ask<T> {
    let j = rt().spawn(f);
    Box::pin(async move { j.await.map_err(|e| e.to_string())?.map_err(|e| format!("{e:#}")) })
}
fn no<T: 'static>(why: &str) -> Ask<T> {
    let w = why.to_string();
    Box::pin(async move { Err(w) })
}

fn am_track(t: lamp_webplay::AmTrack) -> Track {
    Track { id: t.id, service: Service::AppleMusic, title: t.title, artists: t.artists, album: t.album, duration_ms: t.duration_ms, artwork: t.artwork }
}

impl Lamp {
    pub(crate) fn connected(&self, s: Service) -> bool {
        match s {
            Service::YouTubeMusic => self.signed_in,
            Service::Spotify => self.sp_signed_in,
            Service::AppleMusic => self.am_signed_in,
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
        }
    }
    pub(crate) fn ask_liked(&self, s: Service) -> Ask<Vec<Track>> {
        match s {
            Service::YouTubeMusic => {
                let y = self.ytm.clone();
                job(async move { y.liked(5000).await })
            }
            Service::Spotify => match self.spotify.clone() {
                Some(sp) => job(async move { sp.liked(5000).await }),
                None => no("Spotify isn't set up yet"),
            },
            Service::AppleMusic => match &self.apple {
                Some(a) => {
                    let f = a.liked();
                    Box::pin(async move { f.await.map(|l| l.into_iter().map(am_track).collect()) })
                }
                None => no("Apple Music isn't set up yet"),
            },
        }
    }
    pub(crate) fn ask_lists(&self, s: Service) -> Ask<Vec<PlaylistSummary>> {
        match s {
            Service::YouTubeMusic => {
                let y = self.ytm.clone();
                job(async move { y.playlists().await })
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
        }
    }
    /// Songs that go well after this one. YouTube Music's radio is the best at this, so Spotify songs borrow it:
    /// find the song there, take its radio, and look those songs up on Spotify again.
    pub(crate) fn ask_mix(&self, seed: &Track) -> Ask<Vec<Track>> {
        let y = self.ytm.clone();
        match seed.service {
            Service::YouTubeMusic => {
                let t = seed.clone();
                job(async move { y.mix(&t).await })
            }
            Service::AppleMusic => match &self.apple {
                Some(a) => {
                    let f = a.mix(&seed.id, seed.artists.first().map(|s| s.as_str()).unwrap_or(""));
                    Box::pin(async move { f.await.map(|l| l.into_iter().map(am_track).collect()) })
                }
                None => no("Apple Music isn't set up yet"),
            },
            Service::Spotify => {
                let Some(sp) = self.spotify.clone() else { return no("Spotify isn't set up yet") };
                let t = seed.clone();
                job(async move {
                    let found = y.search_tracks(&format!("{} {}", t.title, t.artist_line())).await?;
                    let Some(m) = matching::best(&t, &found).cloned() else { return sp.mix(&t).await };
                    let radio = y.mix(&m).await?;
                    let mut out = Vec::new();
                    // a few at a time: quick, and polite to Spotify
                    for group in radio.into_iter().take(24).collect::<Vec<_>>().chunks(6) {
                        let asks: Vec<_> = group
                            .iter()
                            .cloned()
                            .map(|w| {
                                let sp = sp.clone();
                                tokio::spawn(async move {
                                    let f = sp.search_tracks(&format!("{} {}", w.title, w.artists.first().cloned().unwrap_or_default())).await.ok()?;
                                    matching::best(&w, &f).cloned()
                                })
                            })
                            .collect();
                        for a in asks {
                            out.extend(a.await.ok().flatten());
                        }
                    }
                    Ok(out)
                })
            }
        }
    }

    // ---------- home ----------

    pub(crate) fn load_home(&mut self, cx: &mut Context<Self>) {
        // yesterday's Home at once, today's a moment later
        if self.home.is_none() {
            if let Some(h) = store::get::<Home>("home", "v2", 24 * 14) {
                self.home = Some(h);
            }
        }
        let y = self.ytm.clone();
        let ask = job(async move { y.home().await });
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(h) => {
                        store::put("home", "v2", &h);
                        this.home = Some(h);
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

    pub(crate) fn check_sign_in(&mut self, cx: &mut Context<Self>) {
        let y = self.ytm.clone();
        let ask = job(async move { Ok(y.is_signed_in().await) });
        cx.spawn(async move |this, cx| {
            let ok = ask.await.unwrap_or(false);
            let _ = this.update(cx, |this, cx| {
                this.signed_in = ok;
                if ok {
                    this.load_library(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The library sign-in: Google shows a code page; the user types the code there (lamp never sees a password).
    pub(crate) fn start_sign_in(&mut self, cx: &mut Context<Self>) {
        let y = self.ytm.clone();
        let ask = job(async move { y.begin_sign_in().await });
        cx.spawn(async move |this, cx| {
            let code = match ask.await {
                Ok(c) => c,
                Err(e) => {
                    let _ = this.update(cx, |this, cx| this.toast(format!("Google didn't give a sign-in code: {e}"), cx));
                    return;
                }
            };
            let shown = (code.url.clone(), code.code.clone());
            let Ok(y) = this.update(cx, |this, cx| {
                this.signin_code = Some(shown);
                cx.notify();
                this.ytm.clone()
            }) else {
                return;
            };
            let done = job(async move { y.finish_sign_in(&code).await }).await;
            let _ = this.update(cx, |this, cx| {
                this.signin_code = None;
                match done {
                    Ok(()) => {
                        this.signed_in = true;
                        this.toast("your YouTube Music library is connected", cx);
                        this.load_library(cx);
                        this.load_home(cx);
                    }
                    Err(_) => this.toast("sign-in didn't finish. the code may have run out, try again", cx),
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
        let from: Vec<Service> = self.showing().into_iter().filter(|s| self.connected(*s)).collect();
        if from.is_empty() {
            self.liked.clear();
            self.lists.clear();
            return;
        }
        let key = format!("{from:?}");
        if self.library_key != key {
            self.library_key = key.clone();
            // what it looked like last time, while the real thing loads
            let (l, p) = store::get("library", &key, 24 * 60).unwrap_or_default();
            self.liked = l;
            self.lists = p;
        }
        self.library_loading = true;
        self.library_error = None;
        let asks: Vec<_> = from.iter().map(|&s| (s, self.ask_liked(s), self.ask_lists(s))).collect();
        cx.spawn(async move |this, cx| {
            let (mut liked, mut lists, mut errors) = (Vec::new(), Vec::new(), Vec::new());
            for (s, l, p) in asks {
                match l.await {
                    Ok(v) => liked.push(v),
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
                if !liked.is_empty() {
                    this.liked = if liked.len() == 1 { liked.pop().unwrap() } else { matching::merge(liked) };
                }
                if errors.is_empty() || !lists.is_empty() {
                    this.lists = lists;
                }
                this.library_error = errors.into_iter().next();
                store::put("library", &key, &(&this.liked, &this.lists));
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
                Service::YouTubeMusic => "youtube".into(),
            };
            if s == Service::AppleMusic && self.apple.is_none() {
                self.apple_pending = true; // its page starts the first time it's needed
            }
        }
        self.settings.save();
        self.results.clear();
        self.load_library(cx);
        cx.notify();
    }

    pub(crate) fn open_list(&mut self, l: List, cx: &mut Context<Self>) {
        self.go(Page::Playlist, cx);
        let mut tracks = Vec::new();
        if let From::On(s) = l.from {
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
                        if let From::On(s) = l.from {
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

    // ---------- search ----------

    pub(crate) fn search(&mut self, q: String, cx: &mut Context<Self>) {
        let q = q.trim().to_string();
        if q.is_empty() {
            return;
        }
        self.go(Page::Search, cx);
        self.search_error = None;
        self.searched = q.clone();
        let s = self.source;
        let key = format!("{s:?}{}", q.to_lowercase());
        self.results = store::get("search", &key, 24).unwrap_or_default();
        self.searching = self.results.is_empty();
        if !self.searching {
            cx.notify();
            return;
        }
        let ask = self.ask_search(s, &q);
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let _ = this.update(cx, |this, cx| {
                if this.searched != q {
                    return; // something else was searched meanwhile
                }
                this.searching = false;
                match res {
                    Ok(t) => {
                        if !t.is_empty() {
                            store::put("search", &key, &t);
                        }
                        this.results = t;
                    }
                    Err(e) => this.search_error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    // ---------- Spotify and Apple sign-ins ----------

    pub(crate) fn check_spotify(&mut self, cx: &mut Context<Self>) {
        let Some(sp) = self.spotify.clone() else { return };
        let ask = job(async move { Ok(sp.library_signed_in().await) });
        cx.spawn(async move |this, cx| {
            let ok = ask.await.unwrap_or(false);
            let _ = this.update(cx, |this, cx| {
                this.sp_signed_in = ok;
                if ok && (this.settings.mixed || this.source == Service::Spotify) {
                    this.load_library(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn set_spotify_id(&mut self, cx: &mut Context<Self>) {
        let id = self.f.sp_id.read(cx).text().trim().to_string();
        self.settings.spotify_client_id = id.clone();
        self.settings.save();
        self.spotify = (!id.is_empty()).then(|| Arc::new(lamp_spotify::Spotify::new(&id, &lamp_spotify::Spotify::default_dir())));
        self.sp_signed_in = false;
        self.sp_playback = false;
        self.sp_error = None;
        self.check_spotify(cx);
        self.toast(if id.is_empty() { "Spotify is off" } else { "Client ID saved. now connect your library" }, cx);
    }

    pub(crate) fn sign_in_spotify(&mut self, cx: &mut Context<Self>) {
        let Some(sp) = self.spotify.clone() else {
            self.sp_error = Some("Paste your Spotify Client ID first.".into());
            cx.notify();
            return;
        };
        self.sp_error = None;
        self.sp_connecting = true;
        let ask = job(async move { sp.sign_in_library().await });
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let _ = this.update(cx, |this, cx| {
                this.sp_connecting = false;
                match res {
                    Ok(()) => {
                        this.sp_signed_in = true;
                        this.load_library(cx);
                    }
                    Err(e) => this.sp_error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Playback has its own one-time approval; after it, songs play through librespot.
    pub(crate) fn connect_spotify_playback(&mut self, then_play: bool, cx: &mut Context<Self>) {
        let Some(sp) = self.spotify.clone() else { return };
        if self.sp_connecting {
            return;
        }
        self.sp_connecting = true;
        self.sp_error = None;
        let tx = self.msg_tx.clone();
        let ask = job(async move {
            sp.connect_playback(move |e| {
                let _ = tx.try_send(Msg::Sp(e));
            })
            .await
        });
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let _ = this.update(cx, |this, cx| {
                this.sp_connecting = false;
                match res {
                    Ok(()) => {
                        this.sp_playback = true;
                        this.settings.spotify_playback = true;
                        this.settings.save();
                        this.send_volume(this.volume);
                        if then_play {
                            this.start_current(cx);
                        }
                    }
                    Err(e) => {
                        this.sp_error = Some(e);
                        this.settings.spotify_playback = false;
                        if then_play {
                            // don't leave the song hanging: find it on YouTube Music instead
                            this.start_current(cx);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn make_apple(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.apple_pending = false;
        self.am_ready = false;
        let old = (self.apple.take(), self._apple_ctx.take());
        let token = self.settings.apple_token.clone();
        let parent = lamp_webplay::Parent::of(window);
        let tx = self.msg_tx.clone();
        let dir = YouTubeMusic::default_storage_dir().with_file_name("apple-webview");
        // never inside a redraw: see lamp_webplay::Parent
        cx.spawn(async move |this, cx| {
            drop(old);
            let Some(parent) = parent.filter(|_| !token.is_empty()) else { return };
            let made = lamp_webplay::ApplePlayer::new_child(&parent, &token, dir, move |e| {
                let _ = tx.try_send(Msg::Am(e));
            });
            let _ = this.update(cx, |this, cx| {
                match made {
                    Ok((p, c)) => {
                        this.apple = Some(p);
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

    pub(crate) fn save_apple_token(&mut self, cx: &mut Context<Self>) {
        self.settings.apple_token = self.f.am_token.read(cx).text().trim().to_string();
        self.settings.save();
        self.am_error = None;
        self.apple_pending = true;
        cx.notify();
    }

    pub(crate) fn sign_in_apple(&mut self, cx: &mut Context<Self>) {
        let Some(a) = &self.apple else {
            self.am_error = Some("Save your Apple Developer token first.".into());
            cx.notify();
            return;
        };
        let fut = a.authorize();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(ok) => {
                        this.am_signed_in = ok;
                        if ok {
                            this.load_library(cx);
                        }
                    }
                    Err(e) => this.am_error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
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
