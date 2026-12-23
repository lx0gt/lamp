//! Every choice about how lamp looks, each one a button with a small picture of what you get.

use crate::theme::a;
use crate::ui::*;
use crate::*;
use gpui::{linear_color_stop, linear_gradient, Div, FontWeight, Stateful};

/// A choice: its picture, its name under it, and a clear ring when it's the one in use.
pub(crate) fn choice(id: impl Into<gpui::ElementId>, on: bool, accent: u32, w: f32, h: f32, picture: impl IntoElement, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .w(px(w))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.))
        .cursor_pointer()
        .group("choice")
        .active(|s| s.opacity(0.8))
        .child(
            div()
                .relative()
                .w_full()
                .h(px(h))
                .rounded(px(13.))
                .overflow_hidden()
                .border_2()
                .border_color(if on { rgb(accent) } else { rgba(theme::LINE) })
                .when(!on, |d| d.group_hover("choice", |s| s.border_color(rgba(theme::STROKE))))
                .bg(rgb(0x14110f))
                .flex()
                .items_center()
                .justify_center()
                .child(picture)
                .when(on, |d| d.child(div().absolute().right(px(5.)).top(px(5.)).size(px(18.)).rounded_full().bg(rgb(accent)).flex().items_center().justify_center().child(icon("check", 12.).text_color(rgb(theme::INK))))),
        )
        .child(div().text_size(px(12.5)).font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).text_color(rgb(if on { theme::FG } else { theme::MUTED })).child(label.into()))
}

fn bar(w: f32, h: f32, c: gpui::Rgba) -> Div {
    div().w(px(w)).h(px(h)).flex_none().rounded(px(h / 2.)).bg(c)
}
fn row(gap: f32) -> Div {
    div().flex().items_center().justify_center().gap(px(gap))
}

impl Lamp {
    fn set_look_of(&mut self, f: impl FnOnce(&mut settings::Settings), cx: &mut Context<Self>) {
        f(&mut self.settings);
        self.settings.save();
        self.refresh_light();
        cx.notify();
    }

    /// The cover that's on, or lamp's mark on its colour: previews use the real thing when there is one.
    fn sample(&mut self, s: f32, r: f32, cx: &mut Context<Self>) -> Div {
        match self.queue.current().and_then(|t| t.artwork.clone()) {
            Some(u) => self.art(Some(&u), s, r, cx),
            None => div().size(px(s)).flex_none().rounded(px(r)).bg(linear_gradient(150., linear_color_stop(rgb(self.accent), 0.), linear_color_stop(rgb(theme::mix(self.accent, 0x2a1510, 0.7)), 1.))),
        }
    }

    /// What the Now playing page shows.
    pub(crate) fn pick_stage(&mut self, cx: &mut Context<Self>) -> Div {
        let (accent, on) = (self.accent, self.settings.stage.clone());
        let (lit, dim) = (rgb(theme::FG), rgba(0xfff4e44a));
        div().flex().flex_wrap().gap(px(10.)).children([("beside", "cover + lyrics"), ("words", "lyrics"), ("cover", "cover"), ("video", "music video")].map(|(k, l)| {
            let pic: Div = match k {
                "beside" => {
                    let c = self.sample(32., 5., cx);
                    row(9.).child(c).child(div().flex().flex_col().gap(px(5.)).child(bar(26., 4., dim)).child(bar(36., 5., lit)).child(bar(30., 4., dim)))
                }
                "words" => div().flex().flex_col().items_center().gap(px(5.)).child(bar(44., 4., dim)).child(bar(66., 6., lit)).child(bar(52., 4., dim)).child(bar(38., 4., dim)),
                "cover" => {
                    let c = self.sample(46., 6., cx);
                    row(5.).child(bar(7., 30., dim).rounded(px(2.))).child(c).child(bar(7., 30., dim).rounded(px(2.)))
                }
                _ => {
                    let c = self.sample(110., 0., cx);
                    div().relative().w(px(84.)).h(px(47.)).rounded(px(5.)).overflow_hidden().child(c.absolute().top(px(-30.)).left(px(-12.))).child(div().absolute().size_full().bg(rgba(0x00000066)).flex().items_center().justify_center().child(icon("play", 24.)))
                }
            };
            choice(k, on == k, accent, 112., 66., pic, l).on_click(cx.listener(move |this, _, _, cx| {
                this.set_look_of(|s| s.stage = k.into(), cx);
            }))
        }))
    }

    /// How the covers stand.
    pub(crate) fn pick_covers(&mut self, cx: &mut Context<Self>) -> Div {
        let (accent, on) = (self.accent, self.settings.cover_style.clone());
        div().flex().flex_wrap().gap(px(10.)).children(lamp_shelf::flow::STYLES.map(|(_, k)| {
            let dim = rgba(0xfff4e438);
            let pic: Div = match k {
                "flow" => {
                    let c = self.sample(42., 4., cx);
                    row(3.).child(bar(5., 24., dim).rounded(px(1.))).child(bar(7., 30., dim).rounded(px(1.))).child(c).child(bar(7., 30., dim).rounded(px(1.))).child(bar(5., 24., dim).rounded(px(1.)))
                }
                "vinyl" => {
                    let c = self.sample(40., 3., cx);
                    let label = self.sample(13., 7., cx);
                    row(0.).child(c).child(div().ml(px(-22.)).size(px(40.)).rounded_full().bg(rgb(0x050404)).border_1().border_color(rgba(0xffffff30)).flex().items_center().justify_center().child(label))
                }
                "stack" => {
                    let c = self.sample(38., 4., cx);
                    let sheet = |x: f32, c: u32| div().absolute().left(px(x)).top(px(6. - x * 0.5)).size(px(38.)).rounded(px(4.)).bg(rgb(c)).border_1().border_color(rgba(0xffffff28));
                    div().relative().w(px(54.)).h(px(50.)).child(sheet(12., 0x3a2f28)).child(sheet(6., 0x584638)).child(c.absolute().left_0().top(px(8.)))
                }
                "polaroid" => {
                    let c = self.sample(34., 1., cx);
                    div().w(px(42.)).h(px(50.)).pt(px(4.)).flex().justify_center().bg(rgb(0xf3ede0)).rounded(px(2.)).child(c)
                }
                "cd case" => {
                    let c = self.sample(44., 1., cx);
                    div().flex().rounded(px(2.)).border_1().border_color(rgba(0xffffff60)).child(div().w(px(6.)).h(px(44.)).bg(rgb(0x0b0909)).border_r_1().border_color(rgba(0xffffff30))).child(c)
                }
                "fan" | "orbit" | "spiral" | "billboard" | "wall" | "scatter" => {
                    let big = self.sample(if k == "billboard" { 34. } else { 32. }, 4., cx);
                    let card = |x: f32, y: f32, s: f32| div().absolute().left(px(x)).top(px(y)).size(px(s)).rounded(px(3.)).bg(rgb(0x5a4a3d)).border_1().border_color(rgba(0xffffff38));
                    let d = div().relative().w(px(84.)).h(px(56.));
                    match k {
                        "fan" => d.child(card(6., 18., 26.)).child(card(16., 13., 28.)).child(card(52., 18., 26.)).child(card(41., 13., 28.)).child(big.absolute().left(px(26.)).top(px(9.))),
                        "orbit" => d.child(card(2., 20., 15.)).child(card(12., 16., 23.)).child(card(67., 20., 15.)).child(card(49., 16., 23.)).child(big.absolute().left(px(26.)).top(px(12.))),
                        "spiral" => d.child(card(8., 24., 20.)).child(card(20., 4., 14.)).child(card(58., 14., 20.)).child(card(50., 38., 13.)).child(big.absolute().left(px(26.)).top(px(12.))),
                        "billboard" => d.children((0..5).map(|i| card(11. + i as f32 * 13., 43., 10.))).child(big.absolute().left(px(25.)).top(px(4.))),
                        "wall" => d.child(card(1., 6., 40.)).child(card(48., 18., 22.)).child(card(66., 22., 15.)).child(big.absolute().left(px(22.)).top(px(11.))),
                        _ => d.child(card(4., 4., 22.)).child(card(8., 30., 20.)).child(card(58., 2., 21.)).child(card(56., 28., 23.)).child(big.absolute().left(px(26.)).top(px(11.))),
                    }
                }
                _ => {
                    let c = self.sample(54., 6., cx);
                    row(0.).child(c)
                }
            };
            choice(k, on == k, accent, 92., 66., pic, k).on_click(cx.listener(move |this, _, _, cx| this.set_look_of(|s| s.cover_style = k.into(), cx)))
        }))
    }

    /// How the words are set: each one shown in its own type.
    pub(crate) fn pick_words(&mut self, w: f32, cx: &mut Context<Self>) -> Div {
        let (accent, pal, on) = (self.accent, self.palette, self.settings.lyric_style.clone());
        div().flex().flex_wrap().gap(px(10.)).children(stage::WORDS.map(|(name, font, sz, _)| {
            let size = sz * 0.60 * (w / 140.).min(1.15);
            let word = |t: &'static str| div().flex_none().child(t);
            let line = div().font_family(font).text_size(px(size)).line_height(relative(1.05));
            let pic: Div = match name {
                "karaoke" => line.font_weight(FontWeight::EXTRA_BOLD).flex().gap(px(4.)).child(word("sing it").text_color(rgb(accent))).child(word("back").text_color(rgb(theme::DIM))),
                "marker" => line.flex().flex_col().items_center().child(word("sing it back")).child(gpui::svg().path("i/squiggle.svg").w(px(size * 4.)).h(px(7.)).text_color(rgb(accent))),
                "typewriter" => line.flex().items_end().child(word("sing it b")).child(div().ml(px(2.)).w(px(size * 0.42)).h(px(size * 0.9)).bg(rgb(accent))),
                "chalk" => line.font_weight(FontWeight::BOLD).border_b_2().border_color(rgba(a(accent, 0.8))).text_color(rgb(0xf6f3ea)).child("sing it back"),
                "stencil" => line.text_color(rgb(accent)).child("SING IT BACK"),
                "vapor" => line.child(div().relative().child(div().absolute().whitespace_nowrap().left(px(1.5)).top(px(2.)).text_color(rgba(0x28dcffb0)).child("sing it")).child(div().relative().text_color(rgb(0xff7ac6)).child("sing it"))),
                "ink" => line.line_height(relative(1.6)).child(div().relative().child(div().absolute().whitespace_nowrap().left(px(1.)).top(px(1.5)).text_color(rgb(accent)).child("sing it back")).child(div().relative().child("sing it back"))),
                "frost" => line.font_weight(FontWeight::BOLD).text_color(rgb(0xd9f1ff)).text_size(px(size * 0.86)).child("sing it back"),
                "story" => line.italic().border_l_2().border_color(rgb(accent)).pl(px(6.)).child("sing it back"),
                "echo" => line.child(div().relative().children([(3., pal[2]), (1.5, pal[1])].map(|(o, c)| div().absolute().whitespace_nowrap().left(px(o)).top(px(o)).text_color(rgb(c)).child("SING IT BACK"))).child(div().relative().child("SING IT BACK"))),
                "poster" => line.border_b_2().border_color(rgb(accent)).child("SING IT BACK"),
                "cinema" => div().relative().size_full().child(div().absolute().top_0().w_full().h(px(9.)).bg(rgb(0))).child(div().absolute().bottom_0().w_full().h(px(9.)).bg(rgb(0))).child(line.italic().size_full().flex().items_center().justify_center().child("sing it back")),
                "neon" => line.child(div().relative().children([-1.6f32, 1.6].map(|o| div().absolute().whitespace_nowrap().left(px(o)).text_color(rgba(a(accent, 0.4))).child("sing it back"))).child(div().relative().text_color(rgb(theme::mix(accent, 0xffffff, 0.7))).child("sing it back"))),
                _ => div().flex().flex_col().items_center().gap(px(3.)).font_weight(FontWeight::BOLD).text_size(px(size * 0.72)).child(div().text_color(rgba(a(theme::FG, 0.45))).child("yeah")).child(div().text_size(px(size * 0.86)).child("sing it back")),
            };
            choice(name, on == name, accent, w, 66., pic, name).on_click(cx.listener(move |this, _, _, cx| this.set_look_of(|s| s.lyric_style = name.into(), cx)))
        }))
    }

    /// How a music video looks.
    pub(crate) fn pick_film(&mut self, cx: &mut Context<Self>) -> Div {
        let (accent, on) = (self.accent, self.settings.film.clone());
        div().flex().flex_wrap().gap(px(10.)).children([("", "as it is"), ("noir", "noir"), ("tint", "tint"), ("film", "film"), ("vhs", "tape"), ("polaroid", "polaroid"), ("glow", "glow")].map(|(k, l)| {
            let scene = |sky: u32, sun: u32, land: u32| div().relative().w(px(64.)).h(px(38.)).rounded(px(4.)).overflow_hidden().bg(rgb(sky)).child(div().absolute().left(px(36.)).top(px(8.)).size(px(14.)).rounded_full().bg(rgb(sun))).child(div().absolute().bottom_0().w_full().h(px(13.)).bg(rgb(land)));
            let plain = || scene(0x3c5a78, 0xffc46b, 0x23402f);
            let pic: Div = match k {
                "noir" => scene(0x565656, 0xdddddd, 0x222222),
                "tint" => scene(theme::mix(0x101010, accent, 0.45), theme::mix(accent, 0xffffff, 0.5), theme::mix(0x080808, accent, 0.2)),
                "film" => scene(0x4e5560, 0xe8bd7c, 0x3a382c).child(div().absolute().top_0().w_full().h(px(5.)).bg(rgb(0))).child(div().absolute().bottom_0().w_full().h(px(5.)).bg(rgb(0))),
                "vhs" => plain().children((0..10).map(|i| div().absolute().w_full().top(px(i as f32 * 4.)).h(px(1.)).bg(rgba(0x00000050)))),
                "polaroid" => div().bg(rgb(0xf3ede0)).p(px(4.)).pb(px(11.)).rounded(px(2.)).child(plain().w(px(52.)).h(px(33.)).rounded(px(0.))),
                "glow" => plain().shadow(vec![shadow(a(accent, 0.9), 0., 16., 2.)]),
                _ => plain(),
            };
            choice(("film", k.len() * 7 + l.len()), on == k, accent, 92., 62., pic, l).on_click(cx.listener(move |this, _, _, cx| {
                this.set_look_of(|s| s.film = k.into(), cx);
                this.tell_film();
            }))
        }))
    }

    /// What colours the room, and how brightly.
    pub(crate) fn pick_room(&mut self, cx: &mut Context<Self>) -> Div {
        let accent = self.accent;
        let on = self.settings.room.clone();
        let real = self.now_art().map(|n| n.1).unwrap_or([0x3f7ad9, 0x2f9e6b, 0x9b6bff]);
        let room = |p: [u32; 3], k: f32| {
            let f = |c: u32| rgb(theme::mix(theme::INK, c, k));
            div().size_full().relative().bg(linear_gradient(125., linear_color_stop(f(p[0]), 0.), linear_color_stop(f(p[1]), 1.))).child(div().absolute().left(px(9.)).top(px(9.)).w(px(20.)).bottom(px(9.)).rounded(px(5.)).bg(rgba(theme::GLASS))).child(div().absolute().left(px(35.)).right(px(9.)).top(px(9.)).h(px(17.)).rounded(px(5.)).bg(rgba(theme::GLASS)))
        };
        let warm = real.map(room::warm_hex);
        div().flex().flex_wrap().gap(px(10.)).children([("warm", "warm", room(warm, 0.42)), ("cover", "cover colours", room(real, 0.42)), ("plain", "plain dark", room([0x2a2522; 3], 0.5))].map(|(k, l, pic)| {
            choice(k, on == k, accent, 112., 66., pic, l).on_click(cx.listener(move |this, _, _, cx| this.set_look_of(|s| s.room = k.into(), cx)))
        }))
    }
    pub(crate) fn pick_glow(&mut self, cx: &mut Context<Self>) -> Div {
        let (accent, now, p) = (self.accent, self.settings.room_glow, self.palette);
        div().flex().gap(px(10.)).children([(0.5f32, "soft", 0.18), (1.0, "normal", 0.40), (1.4, "bright", 0.62)].map(|(v, l, k)| {
            let f = |c: u32| rgb(theme::mix(theme::INK, c, k));
            let pic = div().size_full().bg(linear_gradient(125., linear_color_stop(f(p[0]), 0.), linear_color_stop(f(p[1]), 1.)));
            choice(l, (now - v).abs() < 0.05, accent, 84., 48., pic, l).on_click(cx.listener(move |this, _, _, cx| this.set_look_of(|s| s.room_glow = v, cx)))
        }))
    }

    /// The camera the record store is seen through.
    pub(crate) fn pick_camera(&mut self, w: f32, cx: &mut Context<Self>) -> Div {
        let (accent, on) = (self.accent, self.settings.shelf_look.clone());
        let mono = if cfg!(windows) { "Consolas" } else if cfg!(target_os = "macos") { "Menlo" } else { "DejaVu Sans Mono" };
        div().flex().flex_wrap().gap(px(8.)).children([("clean", "clean"), ("vhs", "VHS tape"), ("digicam", "2000s digicam")].map(|(k, l)| {
            let sleeves = |soft: bool| {
                div().absolute().bottom(px(9.)).left_0().right_0().flex().justify_center().gap(px(4.)).children([0xb5533c, 0xd9a441, 0x7a8f6a, 0xc9b79c].map(|c| div().size(px(w * 0.17)).rounded(px(1.)).bg(rgb(if soft { theme::mix(c, 0x6b4d3c, 0.35) } else { c }))))
            };
            let base = div().size_full().relative().bg(linear_gradient(180., linear_color_stop(rgb(0x4a3426), 0.), linear_color_stop(rgb(0x1d1410), 1.)));
            let pic = match k {
                "vhs" => base.child(sleeves(true)).children((0..14).map(|i| div().absolute().left_0().w_full().top(px(i as f32 * 5.)).h(px(1.)).bg(rgba(0x00000048)))).child(div().absolute().left(px(6.)).top(px(4.)).font_family(mono).text_size(px(9.5)).child("PLAY \u{25b6}")),
                "digicam" => base.bg(linear_gradient(180., linear_color_stop(rgb(0x7a5a3e), 0.), linear_color_stop(rgb(0x2a1c14), 1.))).child(sleeves(false)).child(div().absolute().right(px(6.)).bottom(px(2.)).font_family(mono).text_size(px(8.5)).text_color(rgb(0xff9a2e)).child("'06 12 23")),
                _ => base.child(sleeves(false)),
            };
            choice(k, on == k, accent, w, w * 0.56, pic, l).on_click(cx.listener(move |this, _, _, cx| {
                this.set_look_of(|s| s.shelf_look = k.into(), cx);
                this.tell_look();
            }))
        }))
    }

    /// The pocket player's shape and finish.
    pub(crate) fn pick_body(&mut self, cx: &mut Context<Self>) -> Div {
        let accent = self.accent;
        let (on, col) = (self.settings.pocket_body.clone(), self.settings.pocket_color.clone());
        let (metal, wheel) = island::finish(&col, accent);
        div().flex().flex_wrap().gap(px(10.)).children(["tall", "wide", "stick", "tile"].map(|k| {
            let screen = |w: f32, h: f32| div().w(px(w)).h(px(h)).flex_none().rounded(px(2.)).bg(rgb(0x120f0d)).border_1().border_color(rgba(0xffffff20));
            let dial = |s: f32| div().size(px(s)).flex_none().rounded_full().bg(rgb(wheel)).flex().items_center().justify_center().child(div().size(px(s * 0.36)).rounded_full().bg(rgb(metal)));
            let case = |w: f32, h: f32| div().w(px(w)).h(px(h)).flex().items_center().justify_center().gap(px(4.)).rounded(px(5.)).bg(rgb(metal)).border_1().border_color(rgba(0xffffff50));
            let pic = match k {
                "tall" => case(27., 56.).flex_col().child(screen(21., 20.)).child(dial(21.)),
                "wide" => case(42., 54.).flex_col().child(screen(34., 23.)).child(dial(20.)),
                "stick" => case(78., 26.).child(screen(38., 18.)).child(dial(18.)),
                _ => case(44., 44.).child(screen(36., 36.)),
            };
            choice(k, on == k, accent, 92., 72., pic, k).on_click(cx.listener(move |this, _, _, cx| this.set_look_of(|s| s.pocket_body = k.into(), cx)))
        }))
    }
    pub(crate) fn pick_finish(&mut self, cx: &mut Context<Self>) -> Div {
        let (accent, on) = (self.accent, self.settings.pocket_color.clone());
        div().flex().flex_wrap().gap(px(9.)).children(island::finishes().map(|k| {
            let (metal, wheel) = island::finish(k, accent);
            let pic = div().size_full().bg(linear_gradient(150., linear_color_stop(rgb(theme::mix(metal, 0xffffff, 0.28)), 0.), linear_color_stop(rgb(theme::mix(metal, 0, 0.18)), 1.))).flex().items_center().justify_center().child(div().size(px(22.)).rounded_full().bg(rgb(wheel)));
            choice(k, on == k, accent, 62., 40., pic, if k == "match" { "song" } else { k }).on_click(cx.listener(move |this, _, _, cx| this.set_look_of(|s| s.pocket_color = k.into(), cx)))
        }))
    }
}
