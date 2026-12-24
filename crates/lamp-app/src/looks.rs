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

    /// The lettering of the words, each one shown in its own type.
    pub(crate) fn pick_words(&mut self, w: f32, cx: &mut Context<Self>) -> Div {
        let (accent, on) = (self.accent, self.settings.lyric_style.clone());
        let known = stage::WORDS.iter().any(|s| s.0 == on);
        div().flex().flex_wrap().gap(px(10.)).children(stage::WORDS.iter().enumerate().map(|(i, (name, font, k))| {
            let line = div().font_family(*font).text_size(px(19. * k * (w / 140.).min(1.15))).line_height(relative(1.3)).when(i < 3 || *name == "chalk", |d| d.font_weight(FontWeight::BOLD)).flex().gap(px(4.)).child(div().flex_none().child("sing it")).child(div().flex_none().text_color(rgba(a(theme::FG, 0.40))).child("back"));
            let name = *name;
            choice(name, if known { on == name } else { i == 0 }, accent, w, 58., line, name).on_click(cx.listener(move |this, _, _, cx| this.set_look_of(|s| s.lyric_style = name.into(), cx)))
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

    pub(crate) fn pick_finish(&mut self, cx: &mut Context<Self>) -> Div {
        let (accent, on) = (self.accent, self.settings.pocket_color.clone());
        div().flex().flex_wrap().gap(px(9.)).children(island::finishes().map(|k| {
            let (metal, wheel) = island::finish(k, accent);
            let pic = div().size_full().bg(linear_gradient(150., linear_color_stop(rgb(theme::mix(metal, 0xffffff, 0.28)), 0.), linear_color_stop(rgb(theme::mix(metal, 0, 0.18)), 1.))).flex().items_center().justify_center().child(div().size(px(22.)).rounded_full().bg(rgb(wheel)));
            choice(k, on == k, accent, 62., 40., pic, if k == "match" { "song" } else { k }).on_click(cx.listener(move |this, _, _, cx| this.set_look_of(|s| s.pocket_color = k.into(), cx)))
        }))
    }
}
