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
                .bg(rgb(0x0c0c0e))
                .flex()
                .items_center()
                .justify_center()
                .child(picture)
                .when(on, |d| d.child(div().absolute().right(px(5.)).top(px(5.)).size(px(18.)).rounded_full().bg(rgb(accent)).flex().items_center().justify_center().child(icon("check", 12.).text_color(rgb(theme::INK))))),
        )
        .child(div().text_size(px(12.5)).font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).text_color(rgb(if on { theme::FG } else { theme::MUTED })).child(label.into()))
}


impl Lamp {
    fn set_look_of(&mut self, f: impl FnOnce(&mut settings::Settings), cx: &mut Context<Self>) {
        f(&mut self.settings);
        self.settings.save();
        self.refresh_light();
        cx.notify();
    }

    /// How the covers stand.
    pub(crate) fn pick_covers(&mut self, cx: &mut Context<Self>) -> Div {
        self.run_samples(cx);
        let (accent, on) = (self.accent, self.settings.cover_style.clone());
        div().flex().flex_wrap().gap(px(10.)).children(lamp_shelf::flow::STYLES.map(|(_, k)| {
            choice(k, on == k, accent, 91., 68., self.sample(k), k).on_click(cx.listener(move |this, _, _, cx| this.set_look_of(|s| s.cover_style = k.into(), cx)))
        }))
    }

    /// The lettering of the words, each one shown in its own type.
    pub(crate) fn pick_words(&mut self, w: f32, cx: &mut Context<Self>) -> Div {
        let (accent, on) = (self.accent, self.settings.lyric_style.clone());
        let known = stage::WORDS.iter().any(|s| s.0 == on);
        div().flex().flex_wrap().gap(px(10.)).children(stage::WORDS.iter().enumerate().map(|(i, (name, font, k))| {
            let line = div().font_family(*font).text_size(px(19. * k * (w / 140.).min(1.15))).line_height(relative(1.3)).when(matches!(*name, "smooth" | "chrome" | "chalk"), |d| d.font_weight(FontWeight::BOLD)).flex().gap(px(4.)).child(div().flex_none().child("sing it")).child(div().flex_none().text_color(rgba(a(theme::FG, 0.40))).child("back"));
            let name = *name;
            choice(name, if known { on == name } else { i == 0 }, accent, w, 58., line, name).on_click(cx.listener(move |this, _, _, cx| this.set_look_of(|s| s.lyric_style = name.into(), cx)))
        }))
    }

    /// How a music video looks.
    pub(crate) fn pick_film(&mut self, cx: &mut Context<Self>) -> Div {
        self.run_samples(cx);
        let (accent, on) = (self.accent, self.settings.film.clone());
        div().flex().flex_wrap().gap(px(10.)).children([("", "as it is"), ("noir", "noir"), ("tint", "tint"), ("film", "film"), ("vhs", "tape"), ("digicam", "digicam"), ("dream", "dream"), ("polaroid", "polaroid")].map(|(k, l)| {
            let pic = div().relative().size_full().child(self.sample(&format!("film {k}"))).when(k == "digicam", |d| {
                // the day, burnt into the corner by a camera nobody ever set up
                let day = chrono::Local::now().format("'%y %-m %-d").to_string();
                d.child(div().absolute().right(px(7.)).bottom(px(4.)).font_family("Jersey 10").text_size(px(12.)).text_color(rgb(0xffb04a)).child(day))
            });
            choice(SharedString::from(format!("film-{k}")), on == k, accent, 91., 62., pic, l).on_click(cx.listener(move |this, _, _, cx| {
                this.set_look_of(|s| s.film = k.into(), cx);
                this.tell_film();
            }))
        }))
    }

    /// What colours the room, and how brightly.
    pub(crate) fn pick_room(&mut self, cx: &mut Context<Self>) -> Div {
        let accent = self.accent;
        let on = self.settings.room.clone();
        // the cover itself, out of focus: that's what the room is lit with
        let p = self.palette;
        let pics = [self.room_sample(false), self.room_sample(true)];
        let room = |warm: bool| -> gpui::AnyElement {
            let f = |c: u32| rgb(theme::mix(theme::INK, if warm { room::warm_hex(c) } else { c }, 0.42));
            match &pics[warm as usize] {
                Some(i) => img(i.clone()).size_full().object_fit(gpui::ObjectFit::Cover).into_any_element(),
                None => div().size_full().bg(linear_gradient(125., linear_color_stop(f(p[0]), 0.), linear_color_stop(f(p[1]), 1.))).into_any_element(),
            }
        };
        let black = div().size_full().bg(rgb(0x050506)).into_any_element();
        div().flex().flex_wrap().gap(px(10.)).children([("warm", "warm", room(true)), ("cover", "cover colours", room(false)), ("plain", "black", black)].map(|(k, l, pic)| {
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
