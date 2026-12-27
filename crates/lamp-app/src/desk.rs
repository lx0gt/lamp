//! Settings, and the pieces Home is made of.

use crate::theme::a;
use crate::ui::*;
use crate::*;
use gpui::{AnyElement, FontWeight};

/// A sideways row being dragged with the mouse.
pub(crate) struct Pull {
    key: SharedString,
    row: ScrollHandle,
    /// where the mouse took it, and where the row was then
    x: f32,
    was: f32,
    /// it really moved: letting go isn't a click any more
    moved: bool,
    /// how fast, in pixels a second
    v: f32,
    last: (Instant, f32),
}
fn roll_to(h: &ScrollHandle, x: f32) -> bool {
    let to = x.clamp(-f32::from(h.max_offset().x), 0.);
    h.set_offset(gpui::point(px(to), h.offset().y));
    to == x
}

impl Lamp {
    /// Lets a sideways row be dragged with the mouse. It rolls on a little when it's thrown.
    pub(crate) fn slides(&mut self, key: impl Into<SharedString>, row: gpui::Stateful<gpui::Div>, cx: &mut Context<Self>) -> gpui::Div {
        let key: SharedString = key.into();
        let h = self.strips.borrow_mut().entry(key.clone()).or_default().clone();
        let held = self.pull.as_ref().is_some_and(|p| p.moved && p.key == key);
        let h2 = h.clone();
        div()
            .relative()
            .min_w_0()
            .child(row.overflow_x_scroll().restrict_scroll_to_axis().track_scroll(&h).on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _, _| {
                this.rolls += 1; // a hand on it stops it
                let x = f32::from(e.position.x);
                this.pull = Some(Pull { key: key.clone(), row: h2.clone(), x, was: f32::from(h2.offset().x), moved: false, v: 0., last: (Instant::now(), x) });
            })))
            // over the cards while it's dragged, so letting go doesn't open one
            .when(held, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .occlude()
                        .cursor(gpui::CursorStyle::ClosedHand)
                        .on_mouse_move(cx.listener(|this, e: &gpui::MouseMoveEvent, _, cx| this.pull_row(e, cx)))
                        .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| this.let_go(cx))),
                )
            })
    }
    pub(crate) fn pull_row(&mut self, e: &gpui::MouseMoveEvent, cx: &mut Context<Self>) {
        if e.pressed_button != Some(MouseButton::Left) {
            return self.let_go(cx);
        }
        let Some(p) = &mut self.pull else { return };
        let x = f32::from(e.position.x);
        if !p.moved && (x - p.x).abs() < 6. {
            return;
        }
        if !p.moved {
            (p.moved, p.x) = (true, x);
        }
        let dt = p.last.0.elapsed().as_secs_f32();
        if dt > 0.004 {
            p.v += ((x - p.last.1) / dt - p.v) * (dt * 22.).min(1.);
            p.last = (Instant::now(), x);
        }
        roll_to(&p.row, p.was + x - p.x);
        cx.notify();
    }
    pub(crate) fn let_go(&mut self, cx: &mut Context<Self>) {
        let Some(p) = self.pull.take().filter(|p| p.moved) else { return };
        cx.notify();
        // held still before letting go: it stays there
        let mut v = if p.last.0.elapsed() < Duration::from_millis(70) { p.v.clamp(-5000., 5000.) } else { 0. };
        self.rolls += 1;
        let mine = self.rolls;
        cx.spawn(async move |this, cx| {
            let mut t = Instant::now();
            while v.abs() > 24. {
                cx.background_executor().timer(Duration::from_millis(8)).await;
                let dt = t.elapsed().as_secs_f32().min(0.05);
                t = Instant::now();
                v *= (-dt * 3.6).exp();
                let on = this.update(cx, |this, cx| {
                    let go = this.rolls == mine && roll_to(&p.row, f32::from(p.row.offset().x) + v * dt);
                    cx.notify();
                    go
                });
                if !on.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    pub(crate) fn tile(&self, id: impl Into<gpui::ElementId>, cover: gpui::Div, name: String) -> gpui::Stateful<gpui::Div> {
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
    pub(crate) fn strip(&mut self, key: impl Into<SharedString>, title: impl IntoElement, cards: Vec<AnyElement>, step: f32, cx: &mut Context<Self>) -> gpui::Div {
        let key: SharedString = key.into();
        let h = self.strips.borrow_mut().entry(key.clone()).or_default().clone();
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
                div().flex().items_end().justify_between().child(title).child(
                    div()
                        .flex()
                        .gap(px(4.))
                        .child(round((gpui::ElementId::from(key.clone()), "l"), "left", 32., Some(theme::MUTED), "Back").on_click(cx.listener(move |_, _, _, cx| {
                            nudge(&l, step * 3.);
                            cx.notify();
                        })))
                        .child(round((gpui::ElementId::from(key.clone()), "r"), "right", 32., Some(theme::MUTED), "More").on_click(cx.listener(move |_, _, _, cx| {
                            nudge(&r, -step * 3.);
                            cx.notify();
                        }))),
                ),
            )
            .child(self.slides(key.clone(), div().id(key).flex().gap(px(16.)).pb(px(8.)).children(cards), cx))
    }

    /// Instant photos with the song's name written under them, scattered a little.
    pub(crate) fn polaroid_row(&mut self, key: &'static str, title: &'static str, tracks: &[Track], c: u32, cx: &mut Context<Self>) -> gpui::Div {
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
                    .on_click(cx.listener(move |this, _, _, cx| this.play_one(list[i].clone(), cx)))
                    .on_mouse_down(MouseButton::Right, {
                        let t = t.clone();
                        cx.listener(move |this, e: &MouseDownEvent, _, cx| this.song_menu(&t, e, cx))
                    })
                    .map(|d| match pic {
                        Some((p, w, h)) => d.child(img(p).w(px(w)).h(px(h)).flex_none()),
                        None => d.child(ghost((key, i + 500), Some(160.), 200., 5.)),
                    })
                    .into_any_element()
            })
            .collect();
        self.strip(key, section(title, c), cards, 190., cx).gap(px(4.))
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
    pub(crate) fn chart(&mut self, title: &'static str, tracks: &[Track], c: u32, cx: &mut Context<Self>) -> gpui::Div {
        let mut cols: Vec<Vec<AnyElement>> = vec![Vec::new(), Vec::new(), Vec::new()];
        for (i, t) in tracks.iter().take(12).enumerate() {
            cols[i / 4].push(self.song_cell((title, i), t, Some((i, if i < 3 { c } else { theme::MUTED })), cx));
        }
        div().flex_none().flex().flex_col().gap(px(10.)).child(section(title, c)).child(div().flex().gap(px(14.)).children(cols.into_iter().filter(|c| !c.is_empty()).map(|c| div().flex_1().min_w_0().flex().flex_col().children(c))))
    }
    /// A song in a few columns of them, with its place in the chart if it has one.
    pub(crate) fn song_cell(&mut self, id: impl Into<gpui::ElementId>, t: &Track, place: Option<(usize, u32)>, cx: &mut Context<Self>) -> AnyElement {
        let cover = self.art(t.artwork.as_ref(), 50., 10., cx);
        let on = self.queue.current().is_some_and(|q| q.id == t.id);
        let (t2, t3) = (t.clone(), t.clone());
        div()
            .id(id)
            .h(px(64.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(13.))
            .rounded(px(15.))
            .cursor_pointer()
            .hover(|s| s.bg(rgba(theme::HOVER)))
            .active(|s| s.bg(rgba(theme::PRESSED)))
            .on_click(cx.listener(move |this, _, _, cx| this.play_one(t2.clone(), cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, _, cx| this.song_menu(&t3, e, cx)))
            .child(cover)
            .children(place.map(|(i, c)| hand(26.).w(px(28.)).flex_none().text_center().text_color(rgb(c)).child(format!("{}", i + 1))))
            .child(div().min_w_0().flex_1().child(div().truncate().text_size(px(13.5)).font_weight(FontWeight::MEDIUM).text_color(rgb(if on { self.accent } else { theme::FG })).child(t.title.clone())).child(muted(13.).min_w_0().child(self.artist_links("ca", t, cx))))
            .into_any_element()
    }
    pub(crate) fn song_menu(&mut self, t: &Track, e: &MouseDownEvent, cx: &mut Context<Self>) {
        self.menu = Some(view::Menu { at: e.position, track: t.clone(), queued: None, own: None, lists: false, nights: false });
        cx.notify();
    }

    // ---------- settings ----------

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

    /// Every setting on one page. Type to find one; the names at the top jump to their part.
    pub(crate) fn settings_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let accent = theme::mix(self.accent, 0xffffff, 0.12);
        let q = self.f.option.read(cx).text().trim().to_lowercase();
        if q != self.set_q {
            // what was typed is found at the top
            self.set_q = q.clone();
            self.set_scroll.set_offset(gpui::point(px(0.), px(0.)));
            self.set_at = None;
        }
        let parts: Vec<(&'static str, Vec<Opt>)> = self
            .all_options(window, cx)
            .into_iter()
            .map(|(t, rows)| (t, if q.is_empty() || t.contains(&q) { rows } else { rows.into_iter().filter(|r| q.split_whitespace().all(|w| r.0.contains(w))).collect::<Vec<_>>() }))
            .filter(|p| !p.1.is_empty())
            .collect();
        let names: Vec<&'static str> = parts.iter().map(|p| p.0).collect();
        if let Some(i) = self.jump.take().and_then(|j| names.iter().position(|n| *n == j)) {
            self.set_scroll.scroll_to_item(i);
            // the page has to be laid out once before it knows where things are
            if self.set_scroll.bounds_for_item(i).is_none() {
                self.jump = Some(names[i]);
            }
            window.request_animation_frame();
            self.set_at = Some(i);
        }
        let find = self.boxed(&self.f.option.clone(), window, cx).w(px(320.));
        // the last parts can't get to the top: what you picked stays lit until you scroll
        let here = self.set_at.unwrap_or_else(|| self.set_scroll.top_item());
        let jump = div().flex().flex_wrap().gap(px(2.)).children(names.iter().enumerate().map(|(i, n)| {
            let (n, on) = (*n, i == here);
            div()
                .id(("jump", i))
                .px(px(10.))
                .py(px(5.))
                .rounded(px(10.))
                .cursor_pointer()
                .text_size(px(13.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(if on { theme::FG } else { theme::MUTED }))
                .hover(|s| s.bg(rgba(theme::HOVER)).text_color(rgb(theme::FG)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.jump = Some(n);
                    cx.notify();
                }))
                .child(n)
        }));
        let nothing = parts.is_empty();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().flex_none().w_full().max_w(px(900.)).flex().items_center().justify_between().gap(px(20.)).pt(px(2.)).child(hand(46.).child("settings")).child(find))
            .child(div().flex_none().child(jump))
            .when(nothing, |d| d.child(div().pt(px(40.)).child(muted(15.).child("No setting by that name."))))
            .child(
                div().id("set-body").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.set_scroll).on_scroll_wheel(cx.listener(|this, _, _, _| this.set_at = None)).flex().flex_col().gap(px(26.)).pt(px(6.)).pb(px(40.)).children(parts.into_iter().map(|(t, rows)| {
                    let n = rows.len();
                    div().flex_none().w_full().max_w(px(900.)).flex().flex_col().gap(px(9.)).child(hand(27.).pl(px(4.)).text_color(rgb(accent)).child(t)).child(
                        glass().px(px(20.)).py(px(6.)).flex().flex_col().children(rows.into_iter().enumerate().map(|(i, r)| div().py(px(13.)).when(i + 1 < n, |d| d.border_b_1().border_color(rgba(theme::LINE))).child(r.1))),
                    )
                })),
            )
            .into_any_element()
    }

    /// A setting's row: what it is on the left, its control on the right.
    fn opt(&self, label: &'static str, note: impl Into<SharedString>, control: impl IntoElement) -> Opt {
        let note: SharedString = note.into();
        Opt(
            format!("{} {}", label, note).to_lowercase(),
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(24.))
                .child(div().min_w_0().flex_1().child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).child(label)).when(!note.is_empty(), |d| d.child(muted(13.).pt(px(1.)).child(note))))
                .child(div().flex_none().child(control))
                .into_any_element(),
        )
    }
    /// A setting that needs room: its name, and everything you can pick under it.
    fn wide(&self, label: &'static str, words: &str, body: impl IntoElement) -> Opt {
        Opt(format!("{label} {words}").to_lowercase(), div().flex().flex_col().gap(px(11.)).child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).child(label)).child(body).into_any_element())
    }
    fn flip(&self, id: &'static str, label: &'static str, note: &'static str, get: fn(&settings::Settings) -> bool, set: fn(&mut Lamp, bool, &mut Context<Lamp>), cx: &mut Context<Self>) -> Opt {
        let on = get(&self.settings);
        self.opt(
            label,
            note,
            switch(id, on, self.accent).on_click(cx.listener(move |this, _, _, cx| {
                set(this, !on, cx);
                this.settings.save();
                cx.notify();
            })),
        )
    }

    fn all_options(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<(&'static str, Vec<Opt>)> {
        let me = cx.entity();
        // a few words to choose from, in one row
        let pick = |id: &'static str, choices: &[(&'static str, &'static str)], now: &str, set: fn(&mut settings::Settings, &'static str)| {
            let me = me.clone();
            segments(id, choices, now, move |k, _, cx| {
                me.update(cx, |this, cx| {
                    set(&mut this.settings, k);
                    this.settings.save();
                    cx.notify();
                })
            })
        };
        let (name, ip) = (self.boxed(&self.f.name.clone(), window, cx).w(px(260.)), self.boxed(&self.f.hue_ip.clone(), window, cx).w(px(170.)));
        let services = self.service_rows(true, cx);
        let account = vec![Opt("your music services account connect disconnect sign in out youtube spotify apple".into(), services.into_any_element()), self.opt("Your name", "", name)];

        #[allow(unused_mut)]
        let mut playback = vec![self.flip("t-end", "Endless mix", "Adds similar songs when the queue runs out.", |s| s.endless, |l, v, _| l.settings.endless = v, cx), self.flip("t-stage", "Music video on the rave's screen", "", |s| s.film_stage, |l, v, _| l.settings.film_stage = v, cx), self.flip("t-talk", "Skip talking in music videos", "", |s| s.skip_talk, |l, v, _| { l.settings.skip_talk = v; l.talk = Default::default() }, cx), self.flip("t-echo", "Songs you skip echo away", "", |s| s.echo, |l, v, _| l.settings.echo = v, cx), self.flip("t-hist", "Remember what I play", "For your stats. Stays on this PC.", |s| s.history, |l, v, _| l.settings.history = v, cx)];
        #[cfg(windows)]
        playback.push(self.flip("t-tray", "Keep playing in the tray", "Closing the window hides lamp instead.", |s| s.tray, |l, v, _| l.settings.tray = v, cx));

        let eq = self.equalizer(860., window, cx);
        let speed = self.speed_panel(cx);
        let eq = vec![Opt("equalizer eq bass treble presets sound".into(), eq), Opt("speed slowed reverb sped up nightcore slow fast pitch karaoke singer voice vocals instrumental".into(), speed)];

        let visual = self.pick_visual(cx);
        let (secs, late) = (self.settings.visual_secs.to_string(), self.settings.sound_late.to_string());
        let visuals = vec![
            self.wide("Visual", "visuals visualizer milkdrop shuffle", visual),
            self.opt("When shuffling, change every", "And with every new song.", pick("v-secs", &[("15", "15 s"), ("25", "25 s"), ("60", "1 min"), ("0", "song")], &secs, |s, k| s.visual_secs = k.parse().unwrap_or(25))),
            self.flip("v-flash", "Flashing lights", "For the rave, when a song goes hard. Turn it off if flashing bothers you.", |s| s.flashes, |l, v, _| l.settings.flashes = v, cx),
            self.flip("v-sing", "Words on the big screen", "The hook, at the rave.", |s| s.sing_along, |l, v, _| { l.settings.sing_along = v; l.put_up_words() }, cx),
            self.opt("Timing", "Later, for wireless headphones that play late.", pick("v-late", &[("-60", "−60"), ("0", "auto"), ("60", "+60"), ("120", "+120"), ("180", "+180"), ("240", "+240 ms")], &late, |s, k| s.sound_late = k.parse().unwrap_or(0))),
        ];

        let (room, glow, covers, words, film) = (self.pick_room(cx), self.pick_glow(cx), self.pick_covers(cx), self.pick_words(142., cx), self.pick_film(cx));
        let tones = self.pick_tone(cx);
        let mut look = vec![
            self.wide("Background", "room colour", room),
            self.wide("Brightness", "background glow", glow),
            self.wide("Colour", "accent colour color buttons", tones),
            self.wide("Covers", "cover style flow solo vinyl cassette tape cd case tv television polaroid stack fan", covers),
            self.wide("Lyrics", "words font style lettering chrome gothic neon spray glitch pixel", words),
            self.wide("Music videos", "film noir polaroid look", film),
            self.flip("t-easy", "Performance mode", "Lower frame rate and 3D quality.", |s| s.easy, |l, v, _| l.settings.easy = v, cx),
        ];
        let tongue = {
            let (accent, now) = (theme::mix(self.accent, 0xffffff, 0.12), self.settings.under_in.clone());
            div().flex().flex_wrap().gap(px(7.)).children(under::TONGUES.into_iter().enumerate().map(|(i, (k, name))| {
                tag(("tongue", i), name, now == k, accent).font_family("Inter").text_size(px(14.)).on_click(cx.listener(move |this, _, _, cx| {
                    this.settings.under_in = k.into();
                    if this.settings.under.is_empty() {
                        this.settings.under = "meaning".into();
                    }
                    this.settings.save();
                    this.load_under(cx);
                    cx.notify();
                }))
            }))
        };
        let me = cx.entity();
        let small = segments("t-under", &[("", "nothing"), ("meaning", "what it means"), ("sound", "how it's said")], &self.settings.under.clone(), move |k, _, cx| me.update(cx, |this, cx| this.set_under(k, cx)));
        look.insert(4, self.opt("Under the lyrics", "For songs in another language.", small));
        look.insert(5, self.wide("Meaning in", "translate translation language lyrics english arabic", tongue));
        let me = cx.entity();
        let float = segments("t-float", &[("", "off"), ("bottom", "bottom"), ("top", "top")], &self.settings.float.clone(), move |k, _, cx| me.update(cx, |this, cx| this.float_words(k, cx)));
        look.insert(4, self.opt("Lyrics over your screen", "While you're in something else.", float));
        let immersive = vec![
            self.flip("t-edge", "Light round the edge", "In the cover's colours, with the beat.", |s| s.edge_light, |l, v, _| l.settings.edge_light = v, cx),
            self.flip("t-24", "24-hour clock", "", |s| s.clock24, |l, v, _| l.settings.clock24 = v, cx),
        ];

        let finish = self.pick_finish(cx);
        let out = self.island.is_some();
        let pocket = vec![
            self.opt("Pocket player", "A small player at the edge of your screen. Only its screen stays out; point at it for the rest. Push it into the edge to put it away.", button("t-pocket", if out { "put it away" } else { "take it out" }).on_click(cx.listener(|this, _, _, cx| this.toggle_island(cx)))),
            self.wide("Finish", "pocket player colour", finish),
            self.flip("t-side", "Always screen only", "", |s| s.pocket_side, |l, v, _| l.settings.pocket_side = v, cx),
            self.flip("t-cable", "Earphone cable", "", |s| s.pocket_cable, |l, v, _| l.settings.pocket_cable = v, cx),
            self.flip("t-click", "Wheel clicks", "", |s| s.pocket_click, |l, v, _| l.settings.pocket_click = v, cx),
            self.flip("t-full", "Hide during full-screen games", "", |s| s.pocket_hide_full, |l, v, _| l.settings.pocket_hide_full = v, cx),
        ];

        let linked = !self.settings.hue_key.is_empty();
        let hue = div().flex().items_center().gap(px(8.)).child(ip).child(button("hue-pair", if linked { "pair again" } else { "connect" }).on_click(cx.listener(|this, _, _, cx| this.pair_hue(cx))));
        let mut links = vec![
            self.flip("t-dc", "Discord status", "Shows what you're playing on your profile.", |s| s.discord_on, |l, v, _| {
                l.settings.discord_on = v;
                let _ = l.discord.send(discord::Cmd::App(if v { discord::APP.into() } else { String::new() }));
                l.tell_discord();
            }, cx),
            self.opt("Philips Hue bridge", "Press its button, then connect within 30 seconds. Empty address: lamp looks for it.", hue),
        ];
        links.push(self.flip("t-rgb", "Keyboard, mouse and headset lights", "SteelSeries and Razer.", |s| s.rgb_on, |l, v, _| {
            l.settings.rgb_on = v;
            let p = l.now_art().map_or(l.palette, |a| a.1);
            let _ = l.rgb.send(crate::rgb::Cmd::Colours(p));
            let _ = l.rgb.send(crate::rgb::Cmd::On(v));
            let _ = l.rgb.send(crate::rgb::Cmd::Playing(l.playing));
        }, cx));
        links.insert(0, self.flip("t-phone", "Phone remote", "", |s| s.phone_on, |l, v, cx| l.use_phone(v, cx), cx));
        if let Some(r) = &self.phone {
            let code = div().flex().items_center().gap(px(22.)).child(img(r.code.clone()).size(px(188.)).rounded(px(14.))).child(div().flex().flex_col().gap(px(8.)).child(hand(26.).child("point your phone at it")).child(muted(13.5).child("On the same Wi-Fi. Add it to your home screen to keep it.")).child(muted(13.).text_color(rgb(theme::FG)).child(r.address.clone())));
            links.insert(1, Opt("phone remote qr code address iphone android".into(), code.py(px(10.)).into_any_element()));
        }
        if linked {
            links.push(self.flip("t-hue", "Hue lights follow the music", "", |s| s.hue_on, |l, v, _| {
                l.settings.hue_on = v;
                let _ = l.hue.send(if v { hue::Cmd::Link(l.settings.hue_ip.clone(), l.settings.hue_key.clone()) } else { hue::Cmd::Off });
            }, cx));
        }

        let lamp = {
            let (home, there) = (lamp_win::is_home(), cfg!(windows));
            let runs = lamp_win::starts_with_windows();
            let n = update::build();
            let mut l = vec![self.opt(
                "Version",
                "",
                div().flex().items_center().gap(px(12.)).child(muted(13.5).child(if n > 0 { format!("{}, build {n}", update::CURRENT) } else { format!("{}, made here", update::CURRENT) })).when(n > 0, |d| {
                    d.child(button("a-look", if self.looking_up { "looking\u{2026}" } else if update::ready() { "restart into the new one" } else { "look for an update" }).on_click(cx.listener(|this, _, _, cx| this.look_for_update(cx))))
                }),
            )];
            if there {
                l.push(self.opt("Start with Windows", "Quietly, by the clock.", switch("a-run", runs, self.accent).on_click(cx.listener(move |this, _, _, cx| {
                    if let Err(e) = lamp_win::start_with_windows(!runs) {
                        this.toast(&format!("{e:#}"), cx);
                    }
                    // started that way it waits by the clock, so closing it should put it there as well
                    this.settings.tray |= !runs;
                    this.settings.save();
                    cx.notify();
                }))));
            }
            if there && !home {
                l.push(self.opt("Install lamp", "In the start menu, with its own icon.", button("a-in", "install").on_click(cx.listener(|_, _, _, cx| setup::ask_for("--install", cx)))));
            }
            let folder = YouTubeMusic::default_storage_dir().parent().map(|p| p.to_path_buf());
            l.push(self.opt("lamp's folder", "Settings, covers and the log.", button("a-dir", "open").on_click(cx.listener(move |_, _, _, _| if let Some(f) = &folder { lamp_win::show_folder(f) }))));
            if home {
                l.push(self.opt("Remove lamp", "", button("a-out", "remove").on_click(cx.listener(|_, _, _, cx| setup::ask_for("--uninstall", cx)))));
            }
            l
        };

        vec![("account", account), ("playback", playback), ("equalizer", eq), ("visuals", visuals), ("look", look), ("immersive", immersive), ("pocket player", pocket), ("connections", links), ("this lamp", lamp), ("shortcuts", vec![self.key_list()]), ("what's new", vec![self.news()])]
    }

    /// The visuals, each with its name and what it is.
    fn pick_visual(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let accent = theme::mix(self.accent, 0xffffff, 0.12);
        let on = self.settings.visual.clone();
        let known = on == "auto" || lamp_shelf::viz::SCENES.iter().any(|s| s.0 == on);
        div().flex().flex_col().gap(px(13.)).child(div().grid().grid_cols(5).gap(px(8.)).children([("auto", "one that fits the song"), ("shuffle", "a bit of everything")].into_iter().chain(lamp_shelf::viz::SCENES).enumerate().map(|(i, (k, what))| {
            let lit = if known { on == k } else { k == "shuffle" };
            div()
                .id(("v-pick", i))
                .overflow_hidden()
                .rounded(px(13.))
                .border_2()
                .border_color(if lit { rgb(accent) } else { rgba(theme::LINE) })
                .when(lit, |d| d.bg(rgba(theme::a(accent, 0.16))))
                .hover(|s| s.bg(rgba(theme::HOVER)))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.choose_visual(k);
                    this.settings.save();
                    cx.notify();
                }))
                .child(match visual_picture(k) {
                    Some(p) => img(p).w_full().h(px(86.)).object_fit(gpui::ObjectFit::Cover).into_any_element(),
                    None => div().w_full().h(px(86.)).flex().items_center().justify_center().bg(rgba(0x00000050)).child(icon(if k == "auto" { "note" } else { "shuffle" }, 26.).text_color(rgb(accent))).into_any_element(),
                })
                .child(div().px(px(10.)).py(px(7.)).child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(k)).child(muted(12.).truncate().child(what)))
        }))).child(div().flex().child(button("v-show", "show it").child(icon("bars", 15.)).tooltip(tip("V")).on_click(cx.listener(|this, _, window, cx| this.show_visuals(window, cx)))))
    }

    fn key_list(&self) -> Opt {
        let c = if cfg!(target_os = "macos") { "\u{2318}" } else { "Ctrl" };
        let k: [(String, &str); 24] = [
            (format!("{c} K"), "search"),
            (format!("{c} 1  2  3  4"), "home, now playing, records, your listening"),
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
            ("F".into(), "immersive mode"),
            ("1  2  3  4".into(), "in there: lyrics, music video, visuals, cover"),
            ("B".into(), "the video behind everything"),
            ("V".into(), "visuals"),
            ("T".into(), "in visuals: sliders for everything"),
            ("J".into(), "in visuals: the beat drops here"),
            ("C".into(), "in visuals: copy the picture"),
            ("E".into(), "equalizer, over the visuals too"),
            ("W".into(), "lyrics over your screen"),
            ("Esc".into(), "close what's open"),
            ("right-click".into(), "more for any song"),
        ];
        let words = k.iter().map(|k| format!("{} {}", k.0, k.1)).collect::<Vec<_>>().join(" ").to_lowercase();
        Opt(
            format!("shortcuts keyboard {words}"),
            div().py(px(4.)).grid().grid_cols(2).gap(px(10.)).children(k.into_iter().map(|(k, w)| {
                div().flex().items_center().gap(px(12.)).child(div().min_w(px(96.)).flex().child(div().px(px(10.)).py(px(4.)).rounded(px(9.)).bg(rgba(0xffffff14)).border_1().border_color(rgba(theme::STROKE)).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(k))).child(muted(13.5).child(w))
            })).into_any_element(),
        )
    }

    fn news(&self) -> Opt {
        let accent = self.accent;
        Opt(
            "what's new patch notes version".into(),
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .children(notes::NOTES.iter().flat_map(|n| {
                    std::iter::once(div().flex().items_baseline().gap(px(14.)).child(hand(40.).child(n.name)).child(muted(14.).child(if n.version == update::CURRENT && update::build() > 0 { format!("version {}, build {}", n.version, update::build()) } else { format!("version {}", n.version) })))
                        .chain(n.parts.iter().map(move |(t, lines)| div().flex().flex_col().gap(px(7.)).child(section(*t, accent)).children(lines.iter().map(|l| div().text_size(px(14.)).line_height(relative(1.45)).text_color(rgb(0xdcd8e2)).child(*l)))))
                }))
                .into_any_element(),
        )
    }
}

/// One setting: the words it can be found by, and how it looks.
struct Opt(String, AnyElement);

/// What a visual looks like, taken from the real thing.
pub(crate) fn visual_jpeg(k: &str) -> Option<&'static [u8]> {
    Some(match k {
        "embers" => include_bytes!("../assets/visuals/embers.jpg"),
        "glass" => include_bytes!("../assets/visuals/glass.jpg"),
        "void" => include_bytes!("../assets/visuals/void.jpg"),
        "sea" => include_bytes!("../assets/visuals/sea.jpg"),
        "field" => include_bytes!("../assets/visuals/field.jpg"),
        "mirror" => include_bytes!("../assets/visuals/mirror.jpg"),
        "rain" => include_bytes!("../assets/visuals/rain.jpg"),
        "rave" => include_bytes!("../assets/visuals/rave.jpg"),
        "record" => include_bytes!("../assets/visuals/record.jpg"),
        "lava" => include_bytes!("../assets/visuals/lava.jpg"),
        "acid" => include_bytes!("../assets/visuals/acid.jpg"),
        "tunnel" => include_bytes!("../assets/visuals/tunnel.jpg"),
        "walk" => include_bytes!("../assets/visuals/walk.jpg"),
        "cat" => include_bytes!("../assets/visuals/cat.jpg"),
        "drift" => include_bytes!("../assets/visuals/drift.jpg"),
        "bones" => include_bytes!("../assets/visuals/bones.jpg"),
        "highway" => include_bytes!("../assets/visuals/highway.jpg"),
        _ => return None,
    })
}
fn visual_picture(k: &str) -> Option<Arc<gpui::Image>> {
    let b = visual_jpeg(k)?;
    static KEPT: std::sync::OnceLock<std::sync::Mutex<HashMap<usize, Arc<gpui::Image>>>> = std::sync::OnceLock::new();
    Some(KEPT.get_or_init(Default::default).lock().unwrap().entry(b.as_ptr() as usize).or_insert_with(|| Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Jpeg, b.to_vec()))).clone())
}
