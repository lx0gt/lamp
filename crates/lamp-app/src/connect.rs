//! Connecting your music: one sheet, one button per service, and lamp does the rest.
//!
//! - **YouTube Music:** Google's own sign-in page opens inside the sheet. The page behind it is the one that plays the
//!   music, and lamp's library requests use the same sign-in, so once is enough.
//! - **Spotify:** its approval page opens in your browser, once.
//! - **Apple Music:** the same as YouTube Music, with Apple's own page.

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
    /// what some Spotify accounts need before other apps may play their music
    SpotifyStep,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SpStep {
    #[default]
    Key,
    Busy,
    Pick,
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
    /// Spotify only lets Premium accounts play music through other apps.
    pub(crate) fn spotify_plays(&self) -> bool {
        self.sp_account.as_ref().is_some_and(|s| s.premium)
    }

    pub(crate) fn open_connect(&mut self, c: Connect, cx: &mut Context<Self>) {
        self.menu = None;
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
            Some(Connect::With(Service::AppleMusic)) => {
                self.am_asking = false;
                if let Some(ap) = &self.apple {
                    let _ = ap.leave_sign_in();
                }
            }
            // Spotify keeps waiting for the browser: you may still be typing there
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
            self.toast("YouTube signed you out", cx);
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
                // you were in the browser; if you'd given up on it, stay out of the way
                let here = this.connect == Some(Connect::With(Service::Spotify));
                this.want_front = here || this.sp_account.is_some();
                if !here {
                    this.sp_error = None;
                }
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

    /// The key goes straight to Spotify's own player, which keeps it; then lamp waits to be picked in Spotify.
    pub(crate) fn save_spotify_key(&mut self, cx: &mut Context<Self>) {
        let key = self.f.sp_key.read(cx).text().trim().to_string();
        let Some(sp) = self.spotify.clone().filter(|_| !key.is_empty() && self.sp_step != SpStep::Busy) else { return };
        self.sp_step = SpStep::Busy;
        self.sp_error = None;
        let sp2 = sp.clone();
        let ask = services::job(async move { sp.set_key(&key).await });
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let Ok(ok) = this.update(cx, |this, cx| {
                this.f.sp_key.clone().update(cx, |i, cx| i.set_text("", cx));
                let ok = res.is_ok();
                (this.sp_step, this.sp_error) = match res {
                    Ok(()) => (SpStep::Pick, None),
                    Err(e) => (SpStep::Key, Some(e)),
                };
                cx.notify();
                ok
            }) else {
                return;
            };
            if !ok {
                return;
            }
            let res = services::job(async move { sp2.wait_paired().await }).await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(()) => {
                        this.sp_step = SpStep::Key;
                        if this.connect == Some(Connect::SpotifyStep) {
                            this.connected_now(Service::Spotify, cx);
                        }
                    }
                    Err(e) => (this.sp_step, this.sp_error) = (SpStep::Key, Some(e)),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    // ---------- Apple Music ----------

    fn connect_apple(&mut self, cx: &mut Context<Self>) {
        self.am_asking = false;
        let again = self.am_error.take().is_some();
        if self.am_signed_in {
            self.connected_now(Service::AppleMusic, cx);
        } else if self.am_ready {
            self.sign_in_apple(cx);
        } else if let Some(ap) = self.apple.as_ref().filter(|_| again) {
            let _ = ap.restart();
        } else if self.apple.is_none() {
            self.apple_pending = true; // its page starts, then Apple's sign-in opens
        }
    }

    pub(crate) fn sign_in_apple(&mut self, cx: &mut Context<Self>) {
        if let Some(Err(e)) = self.apple.as_ref().map(|a| a.open_sign_in()) {
            self.am_error = Some(e.to_string());
        }
        cx.notify();
    }

    /// The page says whether someone is signed in (twice a second, so this must be cheap).
    pub(crate) fn apple_account(&mut self, on: bool, cx: &mut Context<Self>) {
        let asked = self.connect == Some(Connect::With(Service::AppleMusic));
        if on && !asked && self.am_left.is_some_and(|t| t.elapsed() < Duration::from_secs(8)) {
            return;
        }
        if on == self.am_signed_in && !(on && asked) {
            if !on && self.am_ready && self.settings.apple_linked {
                self.settings.apple_linked = false;
                self.settings.save();
                self.toast("Apple Music signed you out", cx);
            }
            return;
        }
        self.am_signed_in = on;
        if on {
            self.am_taste = false;
            self.am_error = None;
            self.am_asking = false;
            if !self.settings.apple_linked {
                self.settings.apple_linked = true;
                self.settings.save();
            }
            self.library_key.clear();
            if asked {
                self.connected_now(Service::AppleMusic, cx);
            }
            if asked || self.settings.mixed || self.source == Service::AppleMusic {
                self.load_library(cx);
            }
        }
        cx.notify();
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
                self.am_left = Some(Instant::now());
                self.settings.apple_linked = false;
                self.settings.save();
                self.refresh_library(cx);
            }
        }
        self.toast(format!("{} is disconnected", s.name()), cx);
    }

    // ---------- the sheet ----------

    /// lamp's own mark, breathing while something is on its way.
    pub(crate) fn glow(&self, size: f32, busy: bool) -> AnyElement {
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
            Service::YouTubeMusic => ("play", self.yt.photo.clone()),
            Service::Spotify => ("waves", self.sp_account.as_ref().and_then(|a| a.photo.clone())),
            Service::AppleMusic => ("note", None),
        };
        let photo = photo.filter(|_| on);
        let face = match &photo {
            Some(_) => self.art(photo.as_ref(), 42., 21., cx).into_any_element(),
            None => div().size(px(42.)).flex_none().flex().items_center().justify_center().rounded(px(13.)).bg(rgba(0xffffff14)).child(icon(mark, 20.).text_color(rgb(if on { accent } else { theme::MUTED }))).into_any_element(),
        };
        let back = s == Service::Spotify && self.settings.spotify_linked && !on;
        let step = s == Service::Spotify && on && self.spotify_plays() && self.spotify.as_ref().is_some_and(|s| s.needs_step());
        let line: String = match (s, on) {
            (Service::YouTubeMusic, true) => "library and playback".into(),
            (Service::YouTubeMusic, false) => "sign in with Google".into(),
            (Service::Spotify, true) => {
                let who = self.sp_account.clone().unwrap_or_default();
                if step { "one more step to play your music".into() } else if who.premium { who.name } else { format!("{} · free", who.name) }
            }
            (Service::Spotify, false) if back && self.sp_connecting => "coming back\u{2026}".into(),
            (Service::Spotify, false) if back => "can't reach Spotify right now".into(),
            (Service::Spotify, false) => "sign in with your browser".into(),
            (Service::AppleMusic, true) => "library and playback".into(),
            (Service::AppleMusic, false) => "sign in with Apple".into(),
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
            .when(step, |d| {
                d.child(button("sp-step", "finish").border_color(rgb(accent)).on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.sp_error = None;
                    this.open_connect(Connect::SpotifyStep, cx)
                })))
            })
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
                            mid().gap(px(4.)).child(self.glow(54., false)).child(hand(42.).child(if new { "hi, this is lamp" } else { "connect" })),
                        )
                        .children(name)
                        .child(self.service_rows(false, cx))
                        .child(div().flex().justify_center().child(solid("c-go", None, if any { "done" } else if new { "skip" } else { "close" }).on_click(cx.listener(|this, _, _, cx| this.close_connect(cx)))))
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
                            .child(muted(14.).max_w(px(340.)).child("The sign-in didn't finish."))
                            .child(solid("yt-again", None, "try again").on_click(cx.listener(|this, _, _, cx| {
                                this.web_signed_in = None;
                                this.connect_youtube(cx);
                                cx.notify();
                            })))
                            .into_any_element(),
                    ),
                    _ => Some(muted(14.).child(if self.yt.went { "loading\u{2026}" } else { "opening Google\u{2026}" }).into_any_element()),
                };
                (
                    "c-yt",
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .child(hand(30.).pr(px(40.)).child("sign in with Google"))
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
                    None => mid().child(self.glow(54., true)).child(hand(34.).child("check your browser")).child(muted(14.).child("Press Agree on Spotify's page.")).child(
                        div().pt(px(8.)).flex().gap(px(8.)).child(button("sp-re", "open it again").on_click(cx.listener(|this, _, _, cx| this.open_connect(Connect::With(Service::Spotify), cx)))).child(button("sp-no", "cancel").on_click(cx.listener(|this, _, _, cx| this.close_connect(cx)))),
                    ),
                }
                .py(px(18.))
                .into_any_element(),
                460.,
            ),
            Connect::SpotifyStep => {
                let err = self.sp_error.clone();
                let num = |n: &'static str| hand(30.).w(px(26.)).flex_none().text_color(rgb(accent)).child(n);
                let steps = match self.sp_step {
                    SpStep::Pick => div().flex().flex_col().gap(px(14.)).child(mid().child(self.glow(54., true)).child(hand(30.).child("last one")).child(div().text_size(px(15.)).max_w(px(380.)).child("Open Spotify on this PC or your phone, tap the devices icon and pick \u{201c}lamp\u{201d}.")).child(muted(13.).max_w(px(380.)).child("Your phone has to be on the same Wi-Fi. If Windows asks about the network, allow it."))),
                    SpStep::Busy => div().child(mid().py(px(20.)).child(self.glow(54., true)).child(hand(30.).child("setting it up\u{2026}"))),
                    SpStep::Key => {
                        let field = self.boxed(&self.f.sp_key.clone(), window, cx);
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(16.))
                            .child(div().text_size(px(14.5)).child("Spotify wants a key from you before lamp can play its music. You only do this once."))
                            .child(div().flex().items_center().gap(px(12.)).child(num("1")).child(div().flex_1().text_size(px(14.)).child("Make a key on Spotify's page and copy it.")).child(button("sp-page", "open the page").on_click(|_, _, _| lamp_spotify::open_in_browser(lamp_spotify::soloist::KEY_PAGE))))
                            .child(div().flex().items_center().gap(px(12.)).child(num("2")).child(div().flex_1().min_w_0().child(field)).child(solid("sp-key", None, "next").on_click(cx.listener(|this, _, _, cx| this.save_spotify_key(cx)))))
                            .children(err.map(bad))
                    }
                };
                ("c-spkey", div().flex().flex_col().gap(px(16.)).child(hand(32.).pr(px(40.)).child("play from Spotify")).child(steps).into_any_element(), 520.)
            }
            Connect::With(Service::AppleMusic) => {
                let b = self.video_bounds.clone();
                let asking = self.am_asking;
                let err = self.am_error.clone();
                (
                    "c-am",
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .child(hand(30.).pr(px(40.)).child("sign in with Apple"))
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
                                .when(!asking, |d| {
                                    d.child(self.glow(50., err.is_none())).child(match err {
                                        Some(e) => mid()
                                            .child(muted(14.).max_w(px(340.)).child(e))
                                            .child(solid("am-again", None, "try again").on_click(cx.listener(|this, _, _, cx| this.open_connect(Connect::With(Service::AppleMusic), cx))))
                                            .into_any_element(),
                                        None => muted(14.).child("opening Apple\u{2026}").into_any_element(),
                                    })
                                }),
                        )
                        .into_any_element(),
                    520.,
                )
            }
            Connect::Done(s) => {
                let free = s == Service::Spotify && !self.spotify_plays();
                let (songs, lists) = (self.liked.len(), self.lists.len());
                let line = if self.library_loading && songs == 0 {
                    "loading your library\u{2026}".to_string()
                } else if let (Some(e), 0) = (&self.library_error, songs + lists) {
                    format!("Your library didn't load: {e}")
                } else if songs + lists == 0 {
                    "Your library is empty.".to_string()
                } else {
                    let many = |n: usize, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
                    format!("{}, {}", many(songs, "liked song"), many(lists, "playlist"))
                };
                let more = SERVICES.iter().any(|s| !self.connected(*s));
                (
                    "c-done",
                    mid()
                        .py(px(18.))
                        .child(self.glow(66., false))
                        .child(hand(46.).text_color(rgb(accent)).child("you're in"))
                        .child(muted(14.5).max_w(px(360.)).child(line))
                        .when(free, |d| d.child(muted(13.).max_w(px(360.)).child("Free account: songs play from YouTube Music.")))
                        .child(
                            div()
                                .pt(px(12.))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .when(more, |d| d.child(button("c-more", "add another").h(px(40.)).on_click(cx.listener(|this, _, _, cx| this.open_connect(Connect::Pick, cx)))))
                                .child(solid("c-ok", None, "done").on_click(cx.listener(|this, _, _, cx| {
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
            .bg(rgba(0x0d0b0ac4))
            .flex()
            .items_center()
            .justify_center()
            .child(
                arrive(
                    key,
                    sheet().relative().bg(rgb(0x1e1a18)).w(px(wide)).max_w(relative(0.94)).p(px(24.)).rounded(px(28.)).child(body).child(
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
