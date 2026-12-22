//! Connecting your music: one sheet, one button per service, and lamp does the rest.
//!
//! - **YouTube Music:** Google's own sign-in page opens inside the sheet. The page behind it is the one that plays the
//!   music, and lamp's library requests use the same sign-in, so once is enough.
//! - **Spotify:** its approval page opens in your browser, once.
//! - **Apple Music:** needs a developer key. Whoever builds lamp can put one in (`LAMP_APPLE_TOKEN` at build time);
//!   without it, whoever has a paid Apple developer account can hand lamp their key file here (see `apple_key`).

use crate::theme::a;
use crate::ui::*;
use crate::*;
use gpui::{pulsating_between, Animation, AnimationExt, AnyElement, FontWeight};

/// What the sheet is showing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Connect {
    Pick,
    With(Service),
    Done(Service),
}

pub(crate) const SERVICES: [Service; 3] = [Service::YouTubeMusic, Service::Spotify, Service::AppleMusic];

/// Google's sign-in, as far as lamp can tell.
#[derive(Default)]
pub(crate) struct YtSignIn {
    /// open Google's page as soon as there is a page to open it in
    pub open: bool,
    /// host and path of where the page is
    pub at: String,
    /// it has been to Google, so coming back signed out means it didn't work
    pub went: bool,
    pub trouble: bool,
    /// sharing the sign-in with lamp's library requests
    pub sharing: bool,
    pub shared: Option<Instant>,
    pub photo: Option<String>,
    /// the song that was playing before the page went to Google, and where
    pub resume: Option<f64>,
}

impl YtSignIn {
    /// Google has something to ask. The hops before and after it are lamp's to cover.
    pub fn asking(&self) -> bool {
        !self.trouble && !self.sharing && !self.at.is_empty() && !["music.youtube.com", "www.youtube.com", "accounts.youtube.com"].iter().any(|h| self.at.starts_with(h))
    }
}

impl Lamp {
    pub(crate) fn apple_token(&self) -> String {
        let now = apple_key::now();
        // the newest one that hasn't run out
        [self.settings.apple_token.as_str(), option_env!("LAMP_APPLE_TOKEN").unwrap_or("").trim()].into_iter().find(|t| !t.is_empty() && apple_key::fresh(t, now)).unwrap_or("").to_string()
    }
    /// Spotify only lets Premium accounts play music through other apps.
    pub(crate) fn spotify_plays(&self) -> bool {
        self.sp_account.as_ref().is_some_and(|s| s.premium)
    }

    pub(crate) fn open_connect(&mut self, c: Connect, cx: &mut Context<Self>) {
        self.menu = None;
        self.bar = None;
        self.connect = Some(c);
        if let Connect::With(s) = c {
            match s {
                Service::YouTubeMusic => self.connect_youtube(cx),
                Service::Spotify => self.connect_spotify(cx),
                Service::AppleMusic => self.connect_apple(cx),
            }
        }
        cx.notify();
    }

    pub(crate) fn close_connect(&mut self, cx: &mut Context<Self>) {
        match self.connect.take() {
            Some(Connect::With(Service::YouTubeMusic)) => self.leave_google(),
            Some(Connect::With(Service::Spotify)) => {
                if let (true, Some(sp)) = (self.sp_connecting, &self.spotify) {
                    sp.cancel();
                }
            }
            _ => {}
        }
        if !self.settings.welcomed {
            self.settings.welcomed = true;
            self.settings.save();
        }
        cx.notify();
    }

    // ---------- YouTube Music ----------

    fn connect_youtube(&mut self, cx: &mut Context<Self>) {
        self.yt.trouble = false;
        self.player_error = None;
        if self.web_signed_in == Some(true) && self.player.is_some() {
            // the page already knows you
            self.yt.shared = None;
            self.share_youtube(cx);
            return;
        }
        if self.yt.resume.is_none() && self.voice() == Some(Service::YouTubeMusic) {
            self.yt.resume = Some(self.clock());
            self.playing = false;
        }
        self.web_wanted = true;
        self.yt.open = true;
        self.yt.went = false;
        self.yt.at.clear();
    }

    /// Back from Google: put the page where it was, song and all.
    fn leave_google(&mut self) {
        self.yt.open = false;
        let Some(p) = &self.player else { return };
        match (self.yt.resume.take(), self.voice(), self.alt.clone().or(self.queue.current().map(|t| t.id.clone()))) {
            (Some(at), Some(Service::YouTubeMusic), Some(id)) => {
                let _ = p.load(&id);
                self.loading = true;
                self.player_error = None;
                self.room_seek = (at > 2.).then_some(at);
            }
            _ if !self.yt.at.starts_with("music.youtube.com") => {
                let _ = p.go_home();
            }
            _ => {}
        }
    }

    pub(crate) fn page_at(&mut self, at: String, cx: &mut Context<Self>) {
        self.yt.went |= at.starts_with("accounts.google.");
        if at.contains("/rejected") {
            self.yt.trouble = true;
        }
        self.yt.at = at;
        cx.notify();
    }

    /// The page says whether someone is signed in (twice a second, so this must be cheap).
    pub(crate) fn page_account(&mut self, signed_in: Option<bool>, photo: Option<String>, cx: &mut Context<Self>) {
        let Some(on) = signed_in else { return };
        let news = self.web_signed_in != Some(on);
        self.web_signed_in = Some(on);
        if on {
            if photo.is_some() && self.yt.photo != photo {
                self.yt.photo = photo;
                cx.notify();
            }
            // Google changes the keys every few minutes, so lamp's copy is renewed too
            if (news || self.settings.yt_linked) && self.yt.shared.is_none_or(|t| t.elapsed() > Duration::from_secs(480)) {
                self.share_youtube(cx);
            }
            return;
        }
        if self.connect == Some(Connect::With(Service::YouTubeMusic)) {
            if self.yt.went && !self.yt.trouble {
                self.yt.trouble = true;
                cx.notify();
            }
        } else if news && self.settings.yt_linked {
            self.forget_youtube(cx);
            self.toast("YouTube signed you out. connect again when you like", cx);
        }
    }

    /// Give lamp's own YouTube Music requests the page's sign-in.
    fn share_youtube(&mut self, cx: &mut Context<Self>) {
        let Some(p) = self.player.clone().filter(|_| !self.yt.sharing) else { return };
        self.yt.sharing = true;
        let y = self.ytm.clone();
        // reading the page's cookies runs the message loop, so not while lamp is busy: see lamp_webplay::Parent
        cx.spawn(async move |this, cx| {
            let res = match p.sign_in_cookies() {
                Ok(c) => services::job(async move { y.share_sign_in(c).await }).await,
                Err(e) => Err(e.to_string()),
            };
            drop(p);
            let _ = this.update(cx, |this, cx| {
                this.yt.sharing = false;
                let first = this.yt.shared.replace(Instant::now()).is_none();
                let asked = this.connect == Some(Connect::With(Service::YouTubeMusic));
                match res {
                    Ok(()) => {
                        this.signed_in = true;
                        if !this.settings.yt_linked {
                            this.settings.yt_linked = true;
                            this.settings.save();
                        }
                        if first {
                            this.load_library(cx);
                            this.load_home(cx);
                        }
                        if asked {
                            this.connected_now(Service::YouTubeMusic, cx);
                        }
                    }
                    Err(e) => {
                        tracing::warn!("YouTube Music sign-in wasn't accepted for the library: {e}");
                        this.library_loading = false;
                        this.yt.trouble |= asked;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn forget_youtube(&mut self, cx: &mut Context<Self>) {
        self.signed_in = false;
        self.settings.yt_linked = false;
        self.settings.save();
        self.yt.photo = None;
        self.yt.shared = None;
        let y = self.ytm.clone();
        rt().spawn(async move { y.forget_sign_in().await });
        self.refresh_library(cx);
    }

    // ---------- Spotify ----------

    fn connect_spotify(&mut self, cx: &mut Context<Self>) {
        let Some(sp) = self.spotify.clone() else { return };
        if self.sp_account.is_some() {
            self.connected_now(Service::Spotify, cx);
            return;
        }
        self.sp_error = None;
        self.sp_connecting = true;
        self.sp_try += 1;
        let n = self.sp_try;
        let ask = services::job(async move { sp.sign_in().await });
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let _ = this.update(cx, |this, cx| {
                if this.sp_try != n {
                    return; // a newer try took over
                }
                this.sp_connecting = false;
                match res {
                    Ok(who) => {
                        if this.settings.name.is_empty() && !who.name.is_empty() {
                            let first = who.name.split_whitespace().next().unwrap_or_default().to_string();
                            this.f.name.clone().update(cx, |i, cx| i.set_text(&first, cx));
                            this.settings.name = first;
                        }
                        this.sp_account = Some(who);
                        this.settings.spotify_linked = true;
                        this.settings.save();
                        this.send_volume(this.volume);
                        this.library_key.clear();
                        this.connected_now(Service::Spotify, cx);
                        this.load_library(cx);
                    }
                    Err(e) => this.sp_error = Some(e),
                }
                this.want_front = true; // you were in the browser
                cx.notify();
            });
        })
        .detach();
    }

    /// Spotify remembers you: come back quietly at start, or when a song needs it.
    pub(crate) fn wake_spotify(&mut self, then_play: bool, cx: &mut Context<Self>) {
        let Some(sp) = self.spotify.clone().filter(|_| self.settings.spotify_linked && !self.sp_connecting) else { return };
        self.sp_connecting = true;
        self.sp_error = None;
        let ask = services::job(async move { sp.resume().await });
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let _ = this.update(cx, |this, cx| {
                this.sp_connecting = false;
                match res {
                    Ok(who) => {
                        this.sp_account = Some(who);
                        this.send_volume(this.volume);
                        if this.settings.mixed || this.source == Service::Spotify {
                            this.load_library(cx);
                        }
                    }
                    Err(e) => {
                        tracing::warn!("Spotify didn't come back: {e}");
                        this.sp_error = Some(e);
                        this.library_loading = false;
                    }
                }
                if then_play {
                    this.start_current(cx); // on YouTube Music if Spotify still isn't there
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ---------- Apple Music ----------

    fn connect_apple(&mut self, cx: &mut Context<Self>) {
        self.am_error = None;
        if self.am_signed_in {
            self.connected_now(Service::AppleMusic, cx);
        } else if self.apple_token().is_empty() {
            // the sheet asks for a key
        } else if self.am_ready {
            self.sign_in_apple(cx);
        } else {
            self.apple_pending = true; // its page starts, then Apple's sign-in opens
        }
    }
    /// Pick Apple's key file.
    fn pick_apple_key(&mut self, cx: &mut Context<Self>) {
        let ask = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Use this key".into()) });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = ask.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let got = std::fs::metadata(&path)
                .map_err(anyhow::Error::from)
                .and_then(|m| if m.len() > 20_000 { Err(anyhow::anyhow!("that isn't one of Apple's key files (.p8)")) } else { Ok(()) })
                .and_then(|_| Ok(std::fs::read_to_string(&path)?))
                .and_then(|t| apple_key::KeyFile::read(&name, &t));
            let _ = this.update(cx, |this, cx| {
                match got {
                    Ok(k) => (this.am_key, this.am_error) = (Some(Rc::new(k)), None),
                    Err(e) => (this.am_key, this.am_error) = (None, Some(e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Make a pass from the key and the Team ID, see that Apple takes it, and go on to the sign-in.
    pub(crate) fn use_apple_key(&mut self, cx: &mut Context<Self>) {
        if self.am_checking {
            return;
        }
        let typed = self.f.am_team.read(cx).text().trim().to_string();
        let pass = if typed.len() > 60 {
            Ok(typed) // someone pasted a whole pass
        } else {
            match &self.am_key {
                Some(k) => k.pass(&typed.to_uppercase(), apple_key::now()).map_err(|e| e.to_string()),
                None => Err("choose your key file first".into()),
            }
        };
        let pass = match pass {
            Ok(p) => p,
            Err(e) => {
                self.am_error = Some(e);
                cx.notify();
                return;
            }
        };
        self.am_error = None;
        self.am_checking = true;
        let p = pass.clone();
        let ask = rt().spawn_blocking(move || apple_key::check(&p));
        cx.spawn(async move |this, cx| {
            let ok = ask.await.map_err(anyhow::Error::from).and_then(|r| r);
            let _ = this.update(cx, |this, cx| {
                this.am_checking = false;
                match ok {
                    Ok(()) => {
                        this.settings.apple_token = pass;
                        this.settings.save();
                        this.am_key = None;
                        this.am_ready = false;
                        this.apple_pending = true;
                    }
                    Err(e) => this.am_error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(crate) fn sign_in_apple(&mut self, cx: &mut Context<Self>) {
        let Some(ap) = &self.apple else { return };
        let fut = ap.authorize();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(true) => {
                        this.am_signed_in = true;
                        this.library_key.clear();
                        this.connected_now(Service::AppleMusic, cx);
                        this.load_library(cx);
                    }
                    Ok(false) => this.am_error = Some("Apple Music wasn't connected.".into()),
                    Err(e) => this.am_error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ---------- all of them ----------

    fn connected_now(&mut self, s: Service, cx: &mut Context<Self>) {
        // with one service, show that one; with more, show them together
        let n = SERVICES.iter().filter(|s| self.connected(**s)).count();
        if n <= 1 {
            self.set_source(Some(s), cx);
        } else if !self.settings.mixed {
            self.set_source(None, cx);
        }
        if s == Service::YouTubeMusic {
            self.leave_google();
        }
        self.connect = Some(Connect::Done(s));
        self.settings.welcomed = true;
        self.settings.save();
        cx.notify();
    }

    fn refresh_library(&mut self, cx: &mut Context<Self>) {
        self.library_key.clear();
        if let Some(s) = SERVICES.iter().copied().find(|s| self.connected(*s)).filter(|_| !self.connected(self.source)) {
            self.set_source(Some(s), cx);
        } else {
            self.load_library(cx);
        }
        cx.notify();
    }

    pub(crate) fn disconnect(&mut self, s: Service, cx: &mut Context<Self>) {
        match s {
            Service::YouTubeMusic => {
                self.web_signed_in = Some(false);
                self.forget_youtube(cx);
                if self.voice() == Some(Service::YouTubeMusic) {
                    self.yt.resume = Some(self.clock());
                }
                if let Some(p) = self.player.clone() {
                    // clearing the page's memory is another call that must not run while lamp is busy
                    cx.spawn(async move |this, cx| {
                        let _ = p.sign_out();
                        let _ = this.update(cx, |this, _| this.leave_google());
                    })
                    .detach();
                }
            }
            Service::Spotify => {
                if let Some(sp) = self.spotify.clone() {
                    rt().spawn(async move { sp.sign_out().await });
                }
                self.sp_account = None;
                self.settings.spotify_linked = false;
                self.settings.save();
                self.refresh_library(cx);
            }
            Service::AppleMusic => {
                if let Some(ap) = &self.apple {
                    let f = ap.sign_out();
                    cx.spawn(async move |_, _| {
                        let _ = f.await;
                    })
                    .detach();
                }
                self.am_signed_in = false;
                self.refresh_library(cx);
            }
        }
        self.toast(format!("{} is disconnected", s.name()), cx);
    }

    // ---------- the sheet ----------

    /// lamp's own mark, breathing while something is on its way.
    fn glow(&self, size: f32, busy: bool) -> AnyElement {
        let accent = self.accent;
        let mark = div()
            .flex_none()
            .size(px(size * 1.7))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .shadow(vec![shadow(a(accent, 0.40), 0., size * 0.9, -size * 0.35)])
            .child(icon("lamp", size).text_color(rgb(theme::FG)));
        if busy {
            mark.with_animation("glow", Animation::new(Duration::from_millis(1700)).repeat().with_easing(pulsating_between(0.35, 1.)), |d, t| d.opacity(t)).into_any_element()
        } else {
            mark.into_any_element()
        }
    }

    /// One service as a row: its name, how things stand, and the one thing you can do.
    fn service_row(&mut self, s: Service, manage: bool, cx: &mut Context<Self>) -> AnyElement {
        let accent = self.accent;
        let on = self.connected(s);
        let (mark, photo) = match s {
            Service::YouTubeMusic => ("video", self.yt.photo.clone()),
            Service::Spotify => ("radio", self.sp_account.as_ref().and_then(|a| a.photo.clone())),
            Service::AppleMusic => ("words", None),
        };
        let photo = photo.filter(|_| on);
        let face = match &photo {
            Some(_) => self.art(photo.as_ref(), 42., 21., cx).into_any_element(),
            None => div().size(px(42.)).flex_none().flex().items_center().justify_center().rounded(px(13.)).bg(rgba(0xffffff14)).child(icon(mark, 20.).text_color(rgb(if on { accent } else { theme::MUTED }))).into_any_element(),
        };
        let back = s == Service::Spotify && self.settings.spotify_linked && !on;
        let line: String = match (s, on) {
            (Service::YouTubeMusic, true) => "library and playback".into(),
            (Service::YouTubeMusic, false) => "free or Premium. sign in with Google".into(),
            (Service::Spotify, true) => {
                let who = self.sp_account.clone().unwrap_or_default();
                if who.premium { who.name } else { format!("{} · free account, so songs play from YouTube Music", who.name) }
            }
            (Service::Spotify, false) if back && self.sp_connecting => "coming back\u{2026}".into(),
            (Service::Spotify, false) if back => "can't reach Spotify right now".into(),
            (Service::Spotify, false) => "one yes in your browser. Premium to play its own sound".into(),
            (Service::AppleMusic, true) => "library and playback".into(),
            (Service::AppleMusic, false) if self.apple_token().is_empty() => "bring a key from your Apple developer account".into(),
            (Service::AppleMusic, false) => "sign in with your Apple Account".into(),
        };
        let id = s.name();
        let act = if on && manage {
            button((gpui::ElementId::from("svc-off"), id), "disconnect").on_click(cx.listener(move |this, _, _, cx| this.disconnect(s, cx))).into_any_element()
        } else if on {
            icon("check", 20.).text_color(rgb(accent)).mr(px(10.)).into_any_element()
        } else {
            button((gpui::ElementId::from("svc-on"), id), if back { "try again" } else { "connect" })
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if back { this.wake_spotify(false, cx) } else { this.open_connect(Connect::With(s), cx) }
                }))
                .into_any_element()
        };
        div()
            .id((gpui::ElementId::from("svc"), id))
            .flex()
            .items_center()
            .gap(px(14.))
            .p(px(10.))
            .rounded(px(17.))
            .when(!on && !back, |d| d.cursor_pointer().hover(|s| s.bg(rgba(theme::HOVER))).on_click(cx.listener(move |this, _, _, cx| this.open_connect(Connect::With(s), cx))))
            .child(face)
            .child(div().flex_1().min_w_0().child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(s.name())).child(muted(12.5).child(line)))
            .child(act)
            .into_any_element()
    }

    pub(crate) fn service_rows(&mut self, manage: bool, cx: &mut Context<Self>) -> gpui::Div {
        div().flex().flex_col().gap(px(4.)).children(SERVICES.map(|s| self.service_row(s, manage, cx)))
    }

    pub(crate) fn connect_view(&mut self, c: Connect, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let accent = self.accent;
        let bad = |e: String| div().text_size(px(13.)).text_center().text_color(rgb(theme::BAD)).child(e);
        let mid = || div().flex().flex_col().items_center().gap(px(10.)).text_center();
        let (key, body, wide): (&'static str, AnyElement, f32) = match c {
            Connect::Pick => {
                let new = !self.settings.welcomed;
                let name = new.then(|| div().pt(px(6.)).flex().items_center().gap(px(12.)).child(hand(21.).flex_none().child("call me")).child(div().flex_1().min_w_0().child(self.boxed(&self.f.name.clone(), window, cx))));
                let any = SERVICES.iter().any(|s| self.connected(*s));
                (
                    "c-pick",
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(16.))
                        .child(
                            mid().gap(px(4.)).child(self.glow(54., false)).child(hand(42.).child(if new { "hi, this is lamp" } else { "whose music is it?" })).child(
                                muted(14.).max_w(px(360.)).child(if new { "All your music in one warm room. Connect what you use, or just start searching: YouTube Music works without an account." } else { "Connect as many as you like. lamp puts them in one library." }),
                            ),
                        )
                        .children(name)
                        .child(self.service_rows(false, cx))
                        .child(div().flex().justify_center().child(solid("c-go", None, if any { "done" } else if new { "look around first" } else { "not now" }).on_click(cx.listener(|this, _, _, cx| this.close_connect(cx)))))
                        .into_any_element(),
                    460.,
                )
            }
            Connect::With(Service::YouTubeMusic) => {
                let google = self.yt.asking();
                let b = self.video_bounds.clone();
                let note = match &self.player_error {
                    Some(e) if self.player.is_none() => Some(bad(e.clone()).into_any_element()),
                    _ if self.yt.trouble => Some(
                        mid()
                            .child(muted(14.).max_w(px(340.)).child("Google didn't finish the sign-in. That happens if it was closed early, or if Google didn't trust this window."))
                            .child(solid("yt-again", None, "try again").on_click(cx.listener(|this, _, _, cx| {
                                this.web_signed_in = None;
                                this.connect_youtube(cx);
                                cx.notify();
                            })))
                            .into_any_element(),
                    ),
                    _ => Some(muted(14.).child(if self.yt.went { "one second, getting your music\u{2026}" } else { "opening Google\u{2026}" }).into_any_element()),
                };
                (
                    "c-yt",
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .child(div().pr(px(40.)).child(hand(30.).child("sign in with Google")).child(muted(13.).child("This is Google's own page. lamp never sees your password.")))
                        .child(
                            div()
                                .relative()
                                .h((window.viewport_size().height - px(190.)).min(px(600.)).max(px(320.)))
                                .rounded(px(16.))
                                .bg(rgba(0x00000050))
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap(px(16.))
                                .child(canvas(move |r, _, _| b.set(r), |_, _, _, _| {}).absolute().size_full())
                                .when(!google, |d| d.child(self.glow(50., !self.yt.trouble)).children(note)),
                        )
                        .into_any_element(),
                    520.,
                )
            }
            Connect::With(Service::Spotify) => (
                "c-sp",
                match self.sp_error.clone() {
                    Some(e) => mid().child(self.glow(54., false)).child(hand(34.).child("that didn't work")).child(muted(14.).max_w(px(360.)).child(e)).child(
                        div().pt(px(8.)).child(solid("sp-again", None, "try again").on_click(cx.listener(|this, _, _, cx| this.open_connect(Connect::With(Service::Spotify), cx)))),
                    ),
                    None => mid().child(self.glow(54., true)).child(hand(34.).child("say yes in your browser")).child(muted(14.).max_w(px(350.)).child("Spotify's page is open there. Press Agree, and lamp comes back by itself.")).child(
                        div().pt(px(8.)).flex().gap(px(8.)).child(button("sp-re", "open it again").on_click(cx.listener(|this, _, _, cx| this.open_connect(Connect::With(Service::Spotify), cx)))).child(button("sp-no", "cancel").on_click(cx.listener(|this, _, _, cx| this.close_connect(cx)))),
                    ),
                }
                .py(px(18.))
                .into_any_element(),
                460.,
            ),
            Connect::With(Service::AppleMusic) => {
                let need = self.apple_token().is_empty();
                let err = self.am_error.clone().map(bad);
                let m = if need {
                    let field = self.boxed(&self.f.am_team.clone(), window, cx);
                    let key = self.am_key.clone();
                    let busy = self.am_checking;
                    let step = |n: &'static str, t: &'static str| div().w_full().pt(px(4.)).flex().items_baseline().gap(px(9.)).text_left().child(hand(22.).flex_none().text_color(rgb(accent)).child(n)).child(muted(13.5).flex_1().min_w_0().child(t));
                    mid()
                        .child(self.glow(54., busy))
                        .child(hand(34.).child(if busy { "asking Apple\u{2026}" } else { "bring your Apple key" }))
                        .child(muted(14.).max_w(px(380.)).child("Apple only lets apps in with a key from a paid developer account. lamp makes its pass from it, then forgets the key."))
                        .child(step("1", "On Apple's site: Keys, then +, turn on Media Services (MusicKit), and download the file."))
                        .child(step("2", "Choose that file, and type your Team ID (it's under Membership details)."))
                        .child(
                            div().w_full().flex().items_center().gap(px(10.)).child(
                                button("am-file", match &key { Some(k) => format!("key {}", k.id), None => "choose key file".into() }).h(px(40.)).when(key.is_some(), |d| d.child(icon("check", 15.).text_color(rgb(accent)))).on_click(cx.listener(|this, _, _, cx| this.pick_apple_key(cx))),
                            ).child(div().flex_1().min_w_0().child(field)),
                        )
                        .children(err)
                        .child(
                            div()
                                .pt(px(6.))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(button("am-site", "open Apple's site").h(px(40.)).on_click(|_, _, _| lamp_spotify::open_in_browser("https://developer.apple.com/account/resources/authkeys/list")))
                                .child(solid("am-go", None, "connect").when(busy, |d| d.opacity(0.5)).on_click(cx.listener(|this, _, _, cx| this.use_apple_key(cx)))),
                        )
                } else if err.is_some() {
                    mid().child(self.glow(54., false)).child(hand(34.).child("that didn't work")).children(err).child(
                        div()
                            .pt(px(8.))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .when(!self.settings.apple_token.is_empty(), |d| {
                                d.child(button("am-new", "use another key").h(px(40.)).on_click(cx.listener(|this, _, _, cx| {
                                    this.settings.apple_token.clear();
                                    this.settings.save();
                                    this.am_error = None;
                                    cx.notify();
                                })))
                            })
                            .child(solid("am-again", None, "try again").on_click(cx.listener(|this, _, _, cx| {
                                this.am_ready = false;
                                this.open_connect(Connect::With(Service::AppleMusic), cx)
                            }))),
                    )
                } else {
                    mid().child(self.glow(54., true)).child(hand(34.).child("opening Apple\u{2026}")).child(muted(14.).max_w(px(360.)).child("Sign in with the Apple Account that has your Apple Music."))
                };
                ("c-am", m.py(px(14.)).into_any_element(), 480.)
            }
            Connect::Done(s) => {
                let free = s == Service::Spotify && !self.spotify_plays();
                let (songs, lists) = (self.liked.len(), self.lists.len());
                let line = if self.library_loading && songs == 0 {
                    "bringing your music in\u{2026}".to_string()
                } else if let (Some(e), 0) = (&self.library_error, songs + lists) {
                    format!("You're connected, but your library didn't load yet: {e}")
                } else if songs + lists == 0 {
                    "You're connected. There's nothing in this library yet, so let's change that.".to_string()
                } else {
                    let many = |n: usize, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
                    format!("{} and {} are here", many(songs, "liked song"), many(lists, "playlist"))
                };
                let more = SERVICES.iter().any(|s| !self.connected(*s));
                (
                    "c-done",
                    mid()
                        .py(px(18.))
                        .child(self.glow(66., false))
                        .child(hand(46.).text_color(rgb(accent)).child("you're in"))
                        .child(muted(14.5).max_w(px(360.)).child(line))
                        .when(free, |d| d.child(muted(13.).max_w(px(360.)).child("Spotify keeps its sound for Premium accounts, so lamp plays these songs from YouTube Music.")))
                        .child(
                            div()
                                .pt(px(12.))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .when(more, |d| d.child(button("c-more", "add another").h(px(40.)).on_click(cx.listener(|this, _, _, cx| this.open_connect(Connect::Pick, cx)))))
                                .child(solid("c-ok", None, "let's listen").on_click(cx.listener(|this, _, _, cx| {
                                    this.close_connect(cx);
                                    this.go(if this.liked.is_empty() { Page::Home } else { Page::Library }, cx);
                                }))),
                        )
                        .into_any_element(),
                    460.,
                )
            }
        };
        div()
            .id("connect-back")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .bg(rgba(0x0b0910b8))
            .flex()
            .items_center()
            .justify_center()
            .child(
                arrive(
                    key,
                    sheet().relative().bg(rgb(0x1c1923)).w(px(wide)).max_w(relative(0.94)).p(px(24.)).rounded(px(28.)).child(body).child(
                        div().absolute().top(px(14.)).right(px(14.)).child(round("c-x", "x", 32., None, "Close").on_click(cx.listener(|this, _, _, cx| this.close_connect(cx)))),
                    ),
                ),
            )
            .into_any_element()
    }

    /// The bottom of the side panel: who's listening.
    pub(crate) fn account_chip(&mut self, small: bool, cx: &mut Context<Self>) -> AnyElement {
        let on: Vec<Service> = SERVICES.into_iter().filter(|s| self.connected(*s)).collect();
        let photo = self.sp_account.as_ref().and_then(|a| a.photo.clone()).or(self.yt.photo.clone());
        let name = if !self.settings.name.is_empty() { self.settings.name.clone() } else { "your music".into() };
        let sub = if on.is_empty() { "connect your music".to_string() } else { on.iter().map(|s| s.name().trim_end_matches(" Music")).collect::<Vec<_>>().join(" + ") };
        let face = match &photo {
            Some(_) => self.art(photo.as_ref(), 32., 16., cx).into_any_element(),
            None => div().size(px(32.)).flex_none().rounded_full().bg(rgba(a(self.accent, 0.22))).flex().items_center().justify_center().child(icon("lamp", 18.).text_color(rgb(self.accent))).into_any_element(),
        };
        let any = !on.is_empty();
        div()
            .id("who")
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(10.))
            .p(px(6.))
            .rounded(px(14.))
            .cursor_pointer()
            .hover(|s| s.bg(rgba(theme::HOVER)))
            .when(small, |d| d.justify_center().tooltip(tip(if any { "Your accounts" } else { "Connect your music" })))
            .on_click(cx.listener(move |this, _, _, cx| {
                if any {
                    this.tab = "accounts";
                    this.go(Page::Settings, cx);
                } else {
                    this.open_connect(Connect::Pick, cx);
                }
            }))
            .child(face)
            .when(!small, |d| d.child(div().min_w_0().flex_1().child(hand(18.).truncate().child(name)).child(muted(11.5).truncate().child(sub))))
            .into_any_element()
    }
}
