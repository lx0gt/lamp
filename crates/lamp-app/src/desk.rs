//! Home and Settings.

use crate::theme::a;
use crate::ui::*;
use crate::*;
use gpui::{AnyElement, FontWeight};

const MOODS: [&str; 10] = ["late night drive", "chill", "focus", "energise", "sad hours", "workout", "sunset", "party", "throwback", "sleep"];

impl Lamp {
    pub(crate) fn home_page(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let accent = self.accent;
        let h = self.home.clone();
        let hour = {
            use chrono::Timelike;
            chrono::Local::now().hour()
        };
        let hi = match hour {
            5..=11 => "good morning",
            12..=16 => "good afternoon",
            17..=21 => "good evening",
            _ => "it's past midnight",
        };
        let name = self.settings.name.trim().to_lowercase();
        let hi = if name.is_empty() { hi.to_string() } else { format!("{hi}, {name}") };

        // the desk: a greeting in the lamplight, and the last thing you had on
        let last = self.queue.current().cloned().or_else(|| h.as_ref().and_then(|h| h.recent.first().or(h.top.first())).cloned());
        let playing_now = self.queue.current().is_some();
        let spot = last.map(|t| {
            let cover = self.art(t.artwork.as_ref(), 116., 14., cx);
            let t2 = t.clone();
            div()
                .id("spot")
                .flex()
                .flex_none()
                .items_center()
                .gap(px(18.))
                .max_w(px(420.))
                .p(px(10.))
                .rounded(px(20.))
                .cursor_pointer()
                .hover(|s| s.bg(rgba(theme::HOVER)))
                .on_click(cx.listener(move |this, _, _, cx| if playing_now { this.go(Page::Now, cx) } else { this.play_one(t2.clone(), cx) }))
                .child(cover.shadow(vec![shadow(0x000000a0, 14., 30., -10.), shadow(a(accent, 0.5), 0., 40., -8.)]))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(hand(17.).text_color(rgb(accent)).child(if playing_now { "on right now" } else { "pick up where you left off" }))
                        .child(div().text_size(px(19.)).font_weight(FontWeight::BOLD).line_clamp(2).text_ellipsis().child(t.title.clone()))
                        .child(muted(13.).truncate().child(t.artist_line())),
                )
        });
        let desk = div()
            .w_full()
            .flex_none()
            .p(px(24.))
            .rounded(px(26.))
            .border_1()
            .border_color(rgba(theme::LINE))
            .bg(gpui::linear_gradient(120., gpui::linear_color_stop(rgba(a(accent, 0.20)), 0.), gpui::linear_color_stop(rgba(0xffffff08), 0.85)))
            .shadow(vec![inner(0xffffff1c, 1., 0.)])
            .flex()
            .items_center()
            .justify_between()
            .gap(px(24.))
            .child(
                div().flex_1().min_w(px(240.)).flex().flex_col().gap(px(8.)).child(hand(58.).child(hi)).child(hand(20.).text_color(rgb(theme::MUTED)).child(if self.playing { "the lamp is on. your song is lighting the room" } else { "the lamp's warming up. what are we listening to?" })),
            )
            .children(spot);

        let mood = self.mood;
        let moods = div().id("moods").flex_none().overflow_x_scroll().restrict_scroll_to_axis().flex().gap(px(9.)).py(px(4.)).children(MOODS.map(|m| tag(m, m, mood == Some(m), accent).on_click(cx.listener(move |this, _, _, cx| this.play_mood(m, cx)))));

        let mut page = div().id("home").size_full().overflow_y_scroll().pr(px(4.)).pb(px(30.)).flex().flex_col().gap(px(26.)).child(desk).child(moods);

        if let Some(u) = self.update.clone() {
            page = page.child(
                glass()
                    .flex_none()
                    .p(px(16.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_color(rgb(accent))
                    .child(div().child(hand(23.).child(format!("lamp {} is out", u.version))).child(muted(13.).child(self.updating.clone().unwrap_or_else(|| format!("You have {}.", update::CURRENT)))))
                    .child(solid("do-update", None, "update").on_click(cx.listener(move |this, _, _, cx| {
                        let u = u.clone();
                        this.updating = Some("Downloading the update\u{2026}".into());
                        let job = rt().spawn_blocking(move || update::install(&u));
                        cx.spawn(async move |this, cx| {
                            let res = job.await;
                            let _ = this.update(cx, |this, cx| match res {
                                Ok(Ok(())) if cfg!(windows) => cx.quit(),
                                Ok(Ok(())) => this.updating = None,
                                Ok(Err(e)) => this.updating = Some(format!("Update failed: {e}")),
                                Err(e) => this.updating = Some(format!("Update failed: {e}")),
                            });
                        })
                        .detach();
                        cx.notify();
                    }))),
            );
        }
        if self.settings.seen_version != update::CURRENT {
            let n = &notes::NOTES[0];
            page = page.child(
                glass()
                    .flex_none()
                    .p(px(22.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(div().flex().items_center().justify_between().child(div().flex().items_baseline().gap(px(12.)).child(hand(36.).child(n.name)).child(muted(13.).child(format!("version {}", n.version)))).child(div().flex().gap(px(8.)).child(button("notes", "read all of it").on_click(cx.listener(|this, _, _, cx| {
                        this.tab = "new";
                        this.go(Page::Settings, cx);
                    }))).child(button("seen", "got it").on_click(cx.listener(|this, _, _, cx| {
                        this.settings.seen_version = update::CURRENT.to_string();
                        this.settings.save();
                        cx.notify();
                    })))))
                    .child(div().flex().flex_wrap().gap(px(18.)).children(n.parts.iter().take(4).map(|(t, l)| div().flex_1().min_w(px(210.)).child(hand(20.).text_color(rgb(accent)).child(*t)).child(muted(13.).pt(px(4.)).line_clamp(4).child(l[0]))))),
            );
        }

        let Some(h) = h else {
            return match &self.home_error {
                Some(e) => page.child(div().child(hand(26.).child("couldn't load Home")).child(muted(13.).child(e.clone())).child(div().pt(px(10.)).flex().child(button("retry", "try again").on_click(cx.listener(|this, _, _, cx| {
                    this.home_error = None;
                    this.load_home(cx);
                })))))
                    .into_any_element(),
                None => page.child(div().flex().gap(px(16.)).overflow_hidden().children((0..6).map(|i| ghost(("hg", i as usize), Some(180.), 216., 16.)))).child(ghost_rows("hr", 4)).into_any_element(),
            };
        };

        // quick ways in: your playlists, two rows of them
        let mut quick = self.own_as_lists();
        quick.extend(self.lists.iter().cloned());
        quick.truncate(7);
        if !quick.is_empty() || !self.liked.is_empty() {
            let mut tiles: Vec<AnyElement> = Vec::new();
            if !self.liked.is_empty() {
                tiles.push(
                    self.tile("q-liked", div().size(px(58.)).flex_none().flex().items_center().justify_center().rounded(px(13.)).bg(gpui::linear_gradient(140., gpui::linear_color_stop(rgb(accent), 0.), gpui::linear_color_stop(rgb(self.palette[2]), 1.))).child(icon("heart", 24.).text_color(rgb(theme::INK))), "Liked songs".into())
                        .on_click(cx.listener(|this, _, _, cx| this.go(Page::Library, cx)))
                        .into_any_element(),
                );
            }
            for (i, l) in quick.into_iter().enumerate() {
                let c = self.art(l.p.artwork.as_ref(), 58., 13., cx);
                tiles.push(self.tile(("q", i), c, l.p.name.clone()).on_click(cx.listener(move |this, _, _, cx| this.open_list(l.clone(), cx))).into_any_element());
            }
            page = page.child(div().flex_none().grid().grid_cols(4).gap(px(12.)).children(tiles.into_iter().take(8)));
        }
        if !h.recent.is_empty() {
            page = page.child(self.polaroid_row("recent", "played lately", &h.recent, accent, cx));
        }
        if !h.top.is_empty() {
            page = page.child(self.chart("top songs", &h.top, self.palette[1], cx));
        }
        if !h.trending.is_empty() {
            page = if h.recent.is_empty() { page.child(self.polaroid_row("trend", "everyone's playing", &h.trending, self.palette[2], cx)) } else { page.child(self.chart("everyone's playing", &h.trending, self.palette[2], cx)) };
        }
        if !h.playlists.is_empty() {
            let cards: Vec<AnyElement> = h
                .playlists
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let l = List { p: p.clone(), from: From::On(Service::YouTubeMusic) };
                    let c = self.art(p.artwork.as_ref(), 172., 18., cx);
                    div()
                        .id(("pl", i))
                        .group("card")
                        .w(px(172.))
                        .flex_none()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| this.open_list(l.clone(), cx)))
                        .child(
                            c.relative().shadow(vec![shadow(0x00000090, 14., 30., -12.)]).child(scrim().opacity(0.).group_hover("card", |s| s.opacity(1.))).child(
                                div().absolute().right(px(10.)).bottom(px(10.)).size(px(40.)).rounded_full().bg(rgb(theme::FG)).flex().items_center().justify_center().opacity(0.).group_hover("card", |s| s.opacity(1.)).child(icon("right", 20.).text_color(rgb(theme::INK))),
                            ),
                        )
                        .child(div().pt(px(10.)).text_size(px(13.5)).font_weight(FontWeight::MEDIUM).line_clamp(2).text_ellipsis().child(p.name.clone()))
                        .child(muted(12.).child(p.track_count.map(|n| format!("{n} songs")).unwrap_or_default()))
                        .into_any_element()
                })
                .collect();
            page = page.child(self.strip("lists", "charts", accent, cards, 188., cx));
        }
        if !self.signed_in && !self.sp_signed_in && !self.am_signed_in {
            page = page.child(
                glass().flex_none().p(px(22.)).flex().items_center().justify_between().child(div().child(hand(27.).child("make it yours")).child(muted(13.5).child("Connect a library and Home fills with your own music."))).child(solid("connect", None, "connect").on_click(cx.listener(|this, _, _, cx| {
                    this.tab = "accounts";
                    this.go(Page::Settings, cx);
                }))),
            );
        }
        page.into_any_element()
    }

    fn tile(&self, id: impl Into<gpui::ElementId>, cover: gpui::Div, name: String) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .h(px(70.))
            .min_w_0()
            .p(px(6.))
            .pr(px(14.))
            .flex()
            .items_center()
            .gap(px(13.))
            .rounded(px(18.))
            .bg(rgba(0xffffff12))
            .border_1()
            .border_color(rgba(theme::LINE))
            .cursor_pointer()
            .hover(|s| s.bg(rgba(0xffffff21)))
            .active(|s| s.opacity(0.8))
            .child(cover)
            .child(div().min_w_0().flex_1().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).line_clamp(2).text_ellipsis().child(name))
    }

    /// A sideways row with arrows.
    fn strip(&mut self, key: &'static str, title: &'static str, c: u32, cards: Vec<AnyElement>, step: f32, cx: &mut Context<Self>) -> gpui::Div {
        let h = self.strips.borrow_mut().entry(key).or_default().clone();
        let (l, r) = (h.clone(), h.clone());
        let nudge = move |h: &ScrollHandle, d: f32| {
            let o = h.offset();
            let x = (f32::from(o.x) + d).clamp(-f32::from(h.max_offset().x), 0.);
            h.set_offset(gpui::point(px(x), o.y));
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div().flex().items_end().justify_between().child(section(title, c)).child(
                    div()
                        .flex()
                        .gap(px(4.))
                        .child(round((key, 0usize), "left", 32., Some(theme::MUTED), "Back").on_click(cx.listener(move |_, _, _, cx| {
                            nudge(&l, step * 3.);
                            cx.notify();
                        })))
                        .child(round((key, 1usize), "right", 32., Some(theme::MUTED), "More").on_click(cx.listener(move |_, _, _, cx| {
                            nudge(&r, -step * 3.);
                            cx.notify();
                        }))),
                ),
            )
            .child(div().id(key).overflow_x_scroll().restrict_scroll_to_axis().track_scroll(&h).flex().gap(px(16.)).pb(px(8.)).children(cards))
    }

    /// Instant photos with the song's name written under them, scattered a little.
    fn polaroid_row(&mut self, key: &'static str, title: &'static str, tracks: &[Track], c: u32, cx: &mut Context<Self>) -> gpui::Div {
        let list = tracks.to_vec();
        let cards: Vec<AnyElement> = tracks
            .iter()
            .take(24)
            .enumerate()
            .map(|(i, t)| {
                let list = list.clone();
                let pic = self.polaroid(t, i, cx);
                div()
                    .id((key, i + 10))
                    .flex_none()
                    .w(px(188.))
                    .h(px(240.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .rounded(px(16.))
                    .hover(|s| s.bg(rgba(a(c, 0.13))))
                    .active(|s| s.opacity(0.8))
                    .on_click(cx.listener(move |this, _, _, cx| this.play_list(list.clone(), i, cx)))
                    .on_mouse_down(MouseButton::Right, {
                        let t = t.clone();
                        cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                            this.menu = Some(view::Menu { at: e.position, track: t.clone(), queued: None, own: None, lists: false });
                            cx.notify();
                        })
                    })
                    .map(|d| match pic {
                        Some((p, w, h)) => d.child(img(p).w(px(w)).h(px(h)).flex_none()),
                        None => d.child(ghost((key, i + 500), Some(160.), 200., 5.)),
                    })
                    .into_any_element()
            })
            .collect();
        self.strip(key, title, c, cards, 190., cx).gap(px(4.))
    }

    fn polaroid(&mut self, t: &Track, i: usize, cx: &mut Context<Self>) -> Option<(Arc<gpui::RenderImage>, f32, f32)> {
        let u = t.artwork.clone()?;
        let tilt = [-2.6, 1.8, -1.1, 2.7, -1.9, 0.9][i % 6];
        let key = format!("{tilt} {u} {}", t.title);
        if let Some(p) = self.polaroids.get(&key) {
            return p.clone();
        }
        self.polaroids.insert(key.clone(), None);
        let (title, artist) = (t.title.to_lowercase(), t.artist_line());
        let job = rt().spawn_blocking(move || {
            let img = art::square(&art::bytes(&art::sized(&u, 320)).ok()?, 320).ok()?;
            let pic = lamp_shelf::canvas::Picture::from_rgba(img.as_raw(), 320, 320)?;
            const K: f32 = 2.;
            let (px, w, h) = lamp_shelf::canvas::polaroid(&pic, &title, &artist, tilt, K);
            Some((art::from_bgra(px, w, h)?, w as f32 / K * 0.92, h as f32 / K * 0.92))
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Some(p)) = job.await {
                let _ = this.update(cx, |this, cx| {
                    this.polaroids.insert(key, Some(p));
                    cx.notify();
                });
            }
        })
        .detach();
        None
    }

    /// Numbered songs in columns.
    fn chart(&mut self, title: &'static str, tracks: &[Track], c: u32, cx: &mut Context<Self>) -> gpui::Div {
        let list = tracks.to_vec();
        let n = tracks.len().min(12);
        let mut cols: Vec<Vec<AnyElement>> = vec![Vec::new(), Vec::new(), Vec::new()];
        for (i, t) in tracks.iter().take(n).enumerate() {
            let list = list.clone();
            let cover = self.art(t.artwork.as_ref(), 50., 10., cx);
            let on = self.queue.current().is_some_and(|q| q.id == t.id);
            cols[i / 4].push(
                div()
                    .id((title, i))
                    .h(px(64.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(13.))
                    .rounded(px(15.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(theme::HOVER)))
                    .active(|s| s.bg(rgba(theme::PRESSED)))
                    .on_click(cx.listener(move |this, _, _, cx| this.play_list(list.clone(), i, cx)))
                    .on_mouse_down(MouseButton::Right, {
                        let t = t.clone();
                        cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                            this.menu = Some(view::Menu { at: e.position, track: t.clone(), queued: None, own: None, lists: false });
                            cx.notify();
                        })
                    })
                    .child(cover)
                    .child(hand(26.).w(px(28.)).flex_none().text_center().text_color(rgb(if i < 3 { c } else { theme::MUTED })).child(format!("{}", i + 1)))
                    .child(
                        div().min_w_0().flex_1().child(div().truncate().text_size(px(13.5)).font_weight(FontWeight::MEDIUM).text_color(rgb(if on { self.accent } else { theme::FG })).child(t.title.clone())).child(muted(12.).truncate().child(t.artist_line())),
                    )
                    .into_any_element(),
            );
        }
        div().flex_none().flex().flex_col().gap(px(10.)).child(section(title, c)).child(div().flex().gap(px(14.)).children(cols.into_iter().filter(|c| !c.is_empty()).map(|c| div().flex_1().min_w_0().flex().flex_col().children(c))))
    }

    // ---------- settings ----------

    pub(crate) fn save_discord(&mut self, cx: &mut Context<Self>) {
        self.settings.discord_app_id = self.f.dc_id.read(cx).text().chars().filter(|c| c.is_ascii_digit()).collect();
        self.save_soon = true;
        if self.settings.discord_on {
            let _ = self.discord.send(discord::Cmd::App(self.settings.discord_app_id.clone()));
            self.tell_discord();
        }
    }

    pub(crate) fn pair_hue(&mut self, cx: &mut Context<Self>) {
        let typed = self.f.hue_ip.read(cx).text().trim().to_string();
        self.toast("looking for the bridge\u{2026}", cx);
        let job = rt().spawn_blocking(move || {
            let ip = if typed.is_empty() { hue::find()? } else { typed };
            Ok::<_, anyhow::Error>((ip.clone(), hue::pair(&ip)))
        });
        cx.spawn(async move |this, cx| {
            let res = job.await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(Ok((ip, Ok(key)))) => {
                    this.f.hue_ip.clone().update(cx, |i, cx| i.set_text(&ip, cx));
                    (this.settings.hue_ip, this.settings.hue_key, this.settings.hue_on) = (ip.clone(), key.clone(), true);
                    this.settings.save();
                    let _ = this.hue.send(hue::Cmd::Colours(this.palette));
                    let _ = this.hue.send(hue::Cmd::Link(ip, key));
                    cx.notify();
                }
                Ok(Ok((ip, Err(e)))) => {
                    this.f.hue_ip.clone().update(cx, |i, cx| i.set_text(&ip, cx));
                    this.toast(e.to_string(), cx);
                }
                Ok(Err(e)) => this.toast(e.to_string(), cx),
                Err(e) => this.toast(e.to_string(), cx),
            });
        })
        .detach();
    }

    pub(crate) fn settings_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let accent = self.accent;
        if self.web_signin_open {
            // the hidden page shows itself over the area under this bar
            let b = self.video_bounds.clone();
            return div()
                .size_full()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    div().flex().items_center().justify_between().child(div().child(hand(27.).child("sign in to YouTube Music")).child(muted(13.).child("Once is enough: lamp remembers it."))).child(
                        div().flex().gap(px(8.)).child(button("w-open", "open sign-in").on_click(cx.listener(|this, _, _, _| {
                            if let Some(p) = &this.player {
                                let _ = p.open_sign_in();
                            }
                        }))).child(button("w-done", "done").on_click(cx.listener(|this, _, _, cx| {
                            this.web_signin_open = false;
                            cx.notify();
                        }))),
                    ),
                )
                .child(div().relative().flex_1().min_h_0().rounded(px(16.)).bg(rgb(0x050407)).child(canvas(move |r, _, _| b.set(r), |_, _, _, _| {}).absolute().size_full()))
                .into_any_element();
        }
        let me = cx.entity();
        let tabs = segments(
            "tabs",
            &[("accounts", "accounts"), ("play", "playback"), ("look", "look"), ("lights", "lights"), ("discord", "discord"), ("keys", "shortcuts"), ("new", "what's new")],
            self.tab,
            move |k, _, cx| {
                me.update(cx, |this, cx| {
                    this.tab = k;
                    cx.notify();
                })
            },
        );
        let body = match self.tab {
            "play" => self.set_play(window, cx),
            "look" => self.set_look(cx),
            "lights" => self.set_lights(window, cx),
            "discord" => self.set_discord(window, cx),
            "keys" => self.set_keys(),
            "new" => self.set_new(accent),
            _ => self.set_accounts(window, cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(div().flex_none().flex().items_end().justify_between().flex_wrap().gap(px(10.)).child(hand(48.).child("settings")).child(tabs))
            .child(div().id("set-body").flex_1().min_h_0().overflow_y_scroll().child(div().max_w(px(860.)).pb(px(30.)).flex().flex_col().gap(px(14.)).children(body)))
            .into_any_element()
    }

    fn card(&self, title: &'static str, note: &'static str, state: Option<(&'static str, bool)>) -> gpui::Div {
        let accent = self.accent;
        glass().flex_none().p(px(20.)).flex().flex_col().gap(px(11.)).child(
            div().flex().items_baseline().justify_between().gap(px(12.)).child(hand(25.).child(title)).when_some(state, |d, (s, ok)| d.child(div().flex().flex_none().items_center().gap(px(6.)).text_size(px(12.5)).text_color(rgb(if ok { accent } else { theme::DIM })).when(ok, |d| d.child(icon("check", 14.).text_color(rgb(accent)))).child(s))),
        ).child(muted(13.).child(note))
    }

    fn toggle_row(&self, id: &'static str, label: &'static str, note: &'static str, get: fn(&settings::Settings) -> bool, set: fn(&mut Lamp, bool, &mut Context<Lamp>), cx: &mut Context<Self>) -> AnyElement {
        let on = get(&self.settings);
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(20.))
            .py(px(5.))
            .child(div().min_w_0().child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).child(label)).when(!note.is_empty(), |d| d.child(muted(12.5).child(note))))
            .child(switch(id, on, self.accent).on_click(cx.listener(move |this, _, _, cx| {
                set(this, !on, cx);
                this.settings.save();
                cx.notify();
            })))
            .into_any_element()
    }

    fn set_accounts(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let accent = self.accent;
        let bad = |e: &Option<String>| e.clone().map(|e| div().text_size(px(13.)).text_color(rgb(theme::BAD)).child(e));
        let row = || div().flex().flex_wrap().items_center().gap(px(8.));

        let yt = self.card("YouTube Music", "Works signed out. Connect your library for liked songs, playlists and what you played lately. Google shows a code page; lamp never sees your password.", Some(if self.signed_in { ("library connected", true) } else { ("not connected", false) }));
        let yt = if self.signed_in {
            yt.child(row().child(button("signout", "disconnect").on_click(cx.listener(|this, _, _, cx| {
                let ytm = this.ytm.clone();
                rt().spawn(async move {
                    let _ = ytm.sign_out().await;
                });
                this.signed_in = false;
                this.library_key.clear();
                this.load_library(cx);
                cx.notify();
            }))))
        } else if let Some((url, code)) = self.signin_code.clone() {
            let (u, c) = (url.clone(), code.clone());
            yt.child(
                div()
                    .p(px(18.))
                    .rounded(px(16.))
                    .bg(rgba(0x00000048))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(div().text_size(px(14.)).child(format!("Go to {url} and type this:")))
                    .child(div().text_size(px(34.)).font_weight(FontWeight::BOLD).text_color(rgb(accent)).child(code))
                    .child(row().child(button("g-open", "open the page and copy the code").on_click(cx.listener(move |_, _, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(c.clone()));
                        lamp_spotify::open_in_browser(&u);
                    }))).child(muted(12.5).child("waiting for Google\u{2026}"))),
            )
        } else {
            yt.child(row().child(solid("connect-yt", None, "connect library").on_click(cx.listener(|this, _, _, cx| this.start_sign_in(cx)))))
        };
        let web = self.web_signed_in;
        let audio = self
            .card("the player page", "YouTube Music's sound comes from a hidden page with its own sign-in. Sign in there if songs won't play, or to use your Premium (no ads).", web.map(|s| if s { ("signed in", true) } else { ("signed out", false) }))
            .child(row().child(button("w-signin", if web == Some(true) { "open it" } else { "sign in there" }).on_click(cx.listener(|this, _, _, cx| {
                this.web_wanted = true;
                this.web_signin_open = true;
                cx.notify();
            }))));

        let sp_box = self.boxed(&self.f.sp_id.clone(), window, cx);
        let sp = self
            .card("Spotify", "Premium only. Once: developer.spotify.com \u{2192} Dashboard \u{2192} Create app \u{2192} Redirect URI http://127.0.0.1:8989/login \u{2192} tick Web API \u{2192} copy its Client ID here.", Some(match (self.sp_signed_in, self.sp_playback) {
                (true, true) => ("connected", true),
                (true, false) => ("library connected", true),
                _ => ("not connected", false),
            }))
            .child(sp_box)
            .child(
                row()
                    .child(button("sp-save", "save").on_click(cx.listener(|this, _, _, cx| this.set_spotify_id(cx))))
                    .when(self.spotify.is_some() && !self.sp_signed_in, |d| d.child(button("sp-lib", "connect library").on_click(cx.listener(|this, _, _, cx| this.sign_in_spotify(cx)))))
                    .when(self.spotify.is_some() && !self.sp_playback, |d| d.child(button("sp-play", "connect playback").on_click(cx.listener(|this, _, _, cx| this.connect_spotify_playback(false, cx)))))
                    .when(self.sp_connecting, |d| d.child(muted(12.5).child("waiting for the browser\u{2026}")))
                    .when(self.sp_signed_in || self.sp_playback, |d| {
                        d.child(button("sp-out", "disconnect").on_click(cx.listener(|this, _, _, cx| {
                            if let Some(sp) = this.spotify.clone() {
                                rt().spawn(async move { sp.sign_out().await });
                            }
                            this.sp_signed_in = false;
                            this.sp_playback = false;
                            this.settings.spotify_playback = false;
                            this.settings.save();
                            this.library_key.clear();
                            this.load_library(cx);
                            cx.notify();
                        })))
                    }),
            )
            .children(bad(&self.sp_error));

        let am_box = self.boxed(&self.f.am_token.clone(), window, cx);
        let am = self
            .card("Apple Music", "Needs an Apple Developer account ($99 a year) for a MusicKit token: developer.apple.com \u{2192} Keys \u{2192} MusicKit, then make a developer token from it. Paste it here, save, then sign in.", Some(if self.am_signed_in { ("signed in", true) } else { ("not connected", false) }))
            .child(am_box)
            .child(
                row()
                    .child(button("am-save", "save").on_click(cx.listener(|this, _, _, cx| this.save_apple_token(cx))))
                    .when(self.apple.is_some() && !self.am_signed_in, |d| d.child(button("am-in", "sign in").on_click(cx.listener(|this, _, _, cx| this.sign_in_apple(cx)))))
                    .when(self.apple.is_some() && !self.am_ready && self.am_error.is_none(), |d| d.child(muted(12.5).child("starting MusicKit\u{2026}")))
                    .when(self.am_signed_in, |d| {
                        d.child(button("am-out", "sign out").on_click(cx.listener(|this, _, _, cx| {
                            if let Some(a) = &this.apple {
                                let f = a.sign_out();
                                cx.spawn(async move |_, _| {
                                    let _ = f.await;
                                })
                                .detach();
                            }
                            this.am_signed_in = false;
                            cx.notify();
                        })))
                    }),
            )
            .children(bad(&self.am_error));
        vec![yt.into_any_element(), audio.into_any_element(), sp.into_any_element(), am.into_any_element()]
    }

    fn set_play(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let name = self.boxed(&self.f.name.clone(), window, cx).w(px(320.));
        let relay = self.boxed(&self.f.relay.clone(), window, cx).w(px(320.));
        let rows = [
            self.toggle_row("t-end", "Endless mix", "When the queue runs low, add songs that go well with it.", |s| s.endless, |l, v, _| l.settings.endless = v, cx),
            self.toggle_row("t-else", "Find songs elsewhere", "If Spotify or Apple Music can't play a song, play the same one from YouTube Music.", |s| s.find_elsewhere, |l, v, _| l.settings.find_elsewhere = v, cx),
            self.toggle_row("t-hist", "Remember what I play", "For your stats page. It stays on this PC.", |s| s.history, |l, v, _| l.settings.history = v, cx),
            #[cfg(windows)]
            self.toggle_row("t-tray", "Keep playing in the tray", "Closing the window hides it. The little lamp by the clock brings it back.", |s| s.tray, |l, v, _| l.settings.tray = v, cx),
        ];
        let rows: Vec<AnyElement> = rows.into_iter().collect();
        vec![
            self.card("playing", "", None).children(rows).into_any_element(),
            self.card("listening together", "Your name is what friends see in a room, and how Home greets you.", None).child(name).child(muted(12.5).child("The relay that passes messages between you. Leave it empty for ntfy.sh, or use your own ntfy server.")).child(relay).into_any_element(),
        ]
    }

    fn set_look(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let me = cx.entity();
        let me2 = me.clone();
        let modes: Vec<(&'static str, &'static str)> = room::MODES.iter().map(|m| (m.1, m.1)).collect();
        let glow = format!("{}", (self.settings.room_glow * 100.).round() as i32);
        let glow: &'static str = match glow.as_str() { "50" => "50", "140" => "140", _ => "100" };
        let light = [
            self.toggle_row("t-wall", "Wallpaper from the cover", "The song's cover lights the room.", |s| s.room_wall, |l, v, _| l.settings.room_wall = v, cx),
            self.toggle_row("t-edge", "Light around the edge", "Follows the beat for YouTube Music. Other services don't let lamp listen, so it breathes slowly for them.", |s| s.room_edge, |l, v, _| l.settings.room_edge = v, cx),
            self.toggle_row("t-easy", "Easy on the computer", "Half the frames and smaller 3D pictures. Good while gaming or on battery.", |s| s.easy, |l, v, _| l.settings.easy = v, cx),
        ];
        let pocket = [
            self.toggle_row("t-click", "Wheel clicks", "", |s| s.pocket_click, |l, v, _| l.settings.pocket_click = v, cx),
            self.toggle_row("t-full", "Hide during full-screen games", "", |s| s.pocket_hide_full, |l, v, _| l.settings.pocket_hide_full = v, cx),
        ];
        vec![
            self.card("the lamp", "", None)
                .children(light)
                .child(div().flex().flex_wrap().items_center().gap(px(16.)).child(muted(13.).child("how it moves")).child(segments("mode", &modes, &self.settings.room_mode, move |k, _, cx| {
                    me.update(cx, |this, cx| {
                        this.settings.room_mode = k.into();
                        this.settings.save();
                        cx.notify();
                    })
                })).child(muted(13.).child("how bright")).child(segments("glow", &[("50", "soft"), ("100", "normal"), ("140", "bright")], glow, move |k, _, cx| {
                    me2.update(cx, |this, cx| {
                        this.settings.room_glow = k.parse::<f32>().unwrap_or(100.) / 100.;
                        this.settings.save();
                        cx.notify();
                    })
                })))
                .into_any_element(),
            self.card("pocket player", "Its body, finish and screens are changed on the player itself: press the \u{2261} on the wheel until you reach style.", None).children(pocket).child(div().flex().child(button("t-pocket", if self.island.is_some() { "put it away" } else { "take it out" }).on_click(cx.listener(|this, _, _, cx| this.toggle_island(cx))))).into_any_element(),
            self.card("now playing", "Cover arrangements and lyric styles live beside the song.", None).child(div().flex().child(button("t-style", "choose a style").on_click(cx.listener(|this, _, _, cx| {
                this.go(Page::Now, cx);
                this.side = Some(view::Side::Styles);
            })))).into_any_element(),
        ]
    }

    fn set_lights(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let ip = self.boxed(&self.f.hue_ip.clone(), window, cx).w(px(240.));
        let linked = !self.settings.hue_key.is_empty();
        let on = self.settings.hue_on;
        vec![self
            .card("Philips Hue", "Your lights take the cover's colours and lift with the beat. Press the round button on the bridge, then connect within 30 seconds. Leave the address empty and lamp looks for the bridge itself.", Some(if linked && on { ("following the music", true) } else if linked { ("paired, off", false) } else { ("not connected", false) }))
            .child(
                div().flex().flex_wrap().items_center().gap(px(8.)).child(ip).child(button("hue-pair", if linked { "pair again" } else { "connect" }).on_click(cx.listener(|this, _, _, cx| this.pair_hue(cx)))).when(linked, |d| {
                    d.child(button("hue-on", if on { "turn off" } else { "turn on" }).on_click(cx.listener(move |this, _, _, cx| {
                        this.settings.hue_on = !on;
                        this.settings.save();
                        let _ = this.hue.send(if on { hue::Cmd::Off } else { hue::Cmd::Link(this.settings.hue_ip.clone(), this.settings.hue_key.clone()) });
                        cx.notify();
                    })))
                }),
            )
            .child(muted(12.5).child("Only lights that are already on join in. Bulbs that aren't on the Hue bridge (Tuya, Matter over Wi-Fi) can't be reached this way."))
            .into_any_element()]
    }

    fn set_discord(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let id = self.boxed(&self.f.dc_id.clone(), window, cx).w(px(320.));
        let on = self.settings.discord_on;
        vec![self
            .card("Discord status", "Shows \u{201c}Listening to \u{2026}\u{201d} on your profile. Once: discord.com/developers/applications \u{2192} New Application \u{2192} name it lamp \u{2192} copy its Application ID here.", Some(if on { ("on", true) } else { ("off", false) }))
            .child(id)
            .child(div().flex().child(button("dc", if on { "turn off" } else { "turn on" }).on_click(cx.listener(|this, _, _, cx| {
                this.settings.discord_on = !this.settings.discord_on;
                this.settings.save();
                let id = if this.settings.discord_on { this.settings.discord_app_id.clone() } else { String::new() };
                let _ = this.discord.send(discord::Cmd::App(id));
                this.tell_discord();
                cx.notify();
            }))))
            .into_any_element()]
    }

    fn set_keys(&self) -> Vec<AnyElement> {
        let c = if cfg!(target_os = "macos") { "\u{2318}" } else { "Ctrl" };
        let k: [(String, &str); 15] = [
            (format!("{c} K"), "search or do anything"),
            ("Space".into(), "play or pause"),
            ("\u{2190}  \u{2192}".into(), "back or forward 5 seconds"),
            (format!("{c} \u{2190}  \u{2192}"), "previous or next song"),
            (format!("{c} \u{2191}  \u{2193}"), "volume"),
            ("M".into(), "mute"),
            ("S".into(), "shuffle"),
            ("L".into(), "now playing and lyrics"),
            ("Q".into(), "up next"),
            ("R".into(), "records"),
            ("H".into(), "home"),
            ("P".into(), "pocket player"),
            ("F".into(), "full screen"),
            ("Esc".into(), "close what's open"),
            ("right-click".into(), "more for any song"),
        ];
        vec![self
            .card("shortcuts", "Media keys on your keyboard and headphones work too, even when lamp is in the background.", None)
            .child(div().grid().grid_cols(2).gap(px(10.)).children(k.into_iter().map(|(k, w)| {
                div().flex().items_center().gap(px(12.)).child(div().min_w(px(96.)).flex().child(div().px(px(10.)).py(px(4.)).rounded(px(9.)).bg(rgba(0xffffff14)).border_1().border_color(rgba(theme::STROKE)).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(k))).child(muted(13.5).child(w))
            })))
            .into_any_element()]
    }

    fn set_new(&self, accent: u32) -> Vec<AnyElement> {
        notes::NOTES
            .iter()
            .flat_map(|n| {
                std::iter::once(div().flex().items_baseline().gap(px(14.)).pt(px(4.)).child(hand(46.).child(n.name)).child(muted(14.).child(format!("version {}", n.version))).into_any_element()).chain(n.parts.iter().map(move |(t, lines)| {
                    glass().flex_none().p(px(20.)).flex().flex_col().gap(px(9.)).child(section(*t, accent)).children(lines.iter().map(|l| div().text_size(px(14.)).line_height(relative(1.45)).text_color(rgb(0xdcd8e2)).child(*l))).into_any_element()
                }))
            })
            .collect()
    }
}
