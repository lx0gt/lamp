//! Looks you keep: everything about how lamp looks right now, under a name, to put on again or to have on whenever a
//! certain artist plays. And one at random.

use crate::looks::choice;
use crate::settings::Look;
use crate::ui::*;
use crate::*;
use gpui::{AnyElement, FontWeight};

/// Colours to pick from, instead of the song's own.
const TONES: [(&str, u32); 9] = [("lamplight", 0xffb86b), ("red", 0xff4a43), ("pink", 0xff79b9), ("violet", 0xa88bff), ("blue", 0x6ca6ff), ("cyan", 0x58d8e8), ("green", 0x7bdf86), ("lime", 0xc6f04a), ("white", 0xf4f2ee)];

fn who(t: &Track) -> impl Iterator<Item = String> + '_ {
    t.artists.iter().map(|a| a.to_lowercase())
}

impl Lamp {
    fn look_now(&self) -> Look {
        let s = &self.settings;
        Look {
            name: String::new(),
            covers: s.cover_style.clone(),
            words: s.lyric_style.clone(),
            film: s.film.clone(),
            visual: s.visual.clone(),
            room: s.room.clone(),
            glow: s.room_glow,
            tone: s.tone,
            show: [s.show_words, s.show_cover, s.show_film, s.show_vis],
        }
    }
    fn wearing(&self, l: &Look) -> bool {
        Look { name: String::new(), ..l.clone() } == self.look_now()
    }
    pub(crate) fn wear(&mut self, l: &Look, cx: &mut Context<Self>) {
        self.settings.put_on(l.clone());
        self.settings.save();
        self.refresh_light();
        self.tell_film();
        cx.notify();
    }

    /// Another song: put its artist's look on, or your own back.
    pub(crate) fn look_for(&mut self, t: &Track, cx: &mut Context<Self>) {
        let tied = who(t).find_map(|a| self.settings.artist_looks.get(&a)).and_then(|n| self.settings.looks.iter().find(|l| l.name == *n)).cloned();
        match tied {
            Some(l) => {
                if self.settings.own_look.is_none() {
                    self.settings.own_look = Some(self.look_now());
                }
                self.wear(&l, cx);
            }
            None => {
                if let Some(l) = self.settings.own_look.take() {
                    self.wear(&l, cx);
                }
                self.worn = Some(self.look_now());
            }
        }
    }

    fn keep_look(&mut self, name: String, cx: &mut Context<Self>) {
        let name: String = name.trim().chars().take(24).collect();
        if name.is_empty() {
            return;
        }
        let l = Look { name: name.clone(), ..self.look_now() };
        match self.settings.looks.iter_mut().find(|o| o.name == name) {
            Some(o) => *o = l,
            None => self.settings.looks.push(l),
        }
        self.settings.save();
        cx.notify();
    }
    pub(crate) fn keep_named(&mut self, cx: &mut Context<Self>) {
        let name = self.f.look_name.read(cx).text().to_string();
        self.keep_look(name, cx);
        self.f.look_name.clone().update(cx, |i, cx| i.set_text("", cx));
    }
    fn drop_look(&mut self, name: &str, cx: &mut Context<Self>) {
        self.settings.looks.retain(|l| l.name != name);
        self.settings.artist_looks.retain(|_, n| n != name);
        self.settings.save();
        cx.notify();
    }
    /// This look whenever this artist plays, or not any more.
    fn tie(&mut self, artist: &str, on: bool, cx: &mut Context<Self>) {
        let key = artist.to_lowercase();
        if on {
            // one that's kept already, or a new one with the artist's name
            let name = match self.settings.looks.iter().find(|l| self.wearing(l)) {
                Some(l) => l.name.clone(),
                None => {
                    self.keep_look(artist.to_string(), cx);
                    artist.trim().chars().take(24).collect()
                }
            };
            self.settings.artist_looks.insert(key, name);
            if self.settings.own_look.is_none() {
                // everybody else gets what was on before this song
                self.settings.own_look = self.before.take().or(self.worn.take()).or_else(|| Some(self.look_now()));
            }
        } else {
            self.settings.artist_looks.remove(&key);
            self.settings.own_look = None;
        }
        self.settings.save();
        cx.notify();
    }

    fn surprise(&mut self, cx: &mut Context<Self>) {
        fn any<T: Copy>(l: &[T]) -> T {
            l[rand::random_range(0..l.len())]
        }
        let was = self.look_now();
        let mut l = was.clone();
        while l.covers == was.covers {
            l.covers = any(&lamp_shelf::flow::STYLES).1.into();
        }
        while l.words == was.words {
            l.words = any(&stage::WORDS).0.into();
        }
        l.tone = if rand::random_range(0..5) < 2 { 0 } else { any(&TONES).1 };
        if l.show[2] {
            l.film = any(&["", "noir", "tint", "film", "vhs", "dream", "digicam", "polaroid"]).into();
        }
        if l.show[3] {
            l.visual = any(&lamp_shelf::viz::SCENES).0.into();
        }
        if self.before.is_none() {
            self.before = Some(was);
        }
        self.wear(&l, cx);
    }

    pub(crate) fn pick_tone(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let now = self.settings.tone;
        let song = theme::lit(self.palette[0]);
        div().flex().flex_wrap().gap(px(9.)).children(std::iter::once(("the song's", 0, song)).chain(TONES.map(|(n, c)| (n, c, c))).map(|(n, v, c)| {
            let on = now == v;
            div()
                .id(("tone", v as usize))
                .size(px(34.))
                .rounded_full()
                .border_2()
                .border_color(if on { rgb(theme::FG) } else { rgba(0x00000000) })
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .active(|s| s.opacity(0.8))
                .tooltip(tip(n))
                .child(div().size(px(26.)).rounded_full().bg(rgb(c)).flex().items_center().justify_center().when(v == 0, |d| d.child(icon("note", 14.).text_color(rgb(theme::INK)))))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings.tone = v;
                    this.settings.save();
                    cx.notify();
                }))
        }))
    }

    /// Your own looks, on top of the looks panel.
    pub(crate) fn own_looks(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let accent = self.accent;
        let looks = self.settings.looks.clone();
        let kept = looks.iter().any(|l| self.wearing(l));
        let tiles = looks.into_iter().enumerate().map(|(i, l)| {
            let on = self.wearing(&l);
            let c = self.quick_art(cx);
            let (_, font, k) = stage::WORDS.iter().find(|w| w.0 == l.words).copied().unwrap_or(stage::WORDS[0]);
            let ink = if l.tone == 0 { theme::lit(self.palette[0]) } else { theme::lit(l.tone) };
            let pic = div().relative().size_full().flex().items_center().justify_center().child(div().absolute().size_full().overflow_hidden().opacity(0.34).child(c)).child(div().relative().font_family(font).text_size(px(23. * k)).text_color(rgb(ink)).child("Aa"));
            let (l2, name) = (l.clone(), l.name.clone());
            choice(("look", i), on, accent, 88., 58., pic, div_name(&l.name))
                .group("look")
                .child(
                    div().absolute().left(px(5.)).top(px(5.)).opacity(0.).group_hover("look", |s| s.opacity(1.)).child(round(("look-x", i), "x", 20., None, "Remove").bg(rgba(0x000000b0)).on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.drop_look(&name, cx);
                    }))),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.before = None;
                    this.wear(&l2, cx);
                }))
        });
        let tiles: Vec<_> = tiles.collect();
        let field = self.boxed(&self.f.look_name.clone(), window, cx);
        let artist = self.queue.current().and_then(|t| t.artists.first().cloned()).filter(|a| !a.is_empty());
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(button("surprise", "surprise me").h(px(34.)).child(icon("shuffle", 14.)).on_click(cx.listener(|this, _, _, cx| this.surprise(cx))))
                    .when(self.before.is_some(), |d| {
                        d.child(button("surprise-undo", "undo").h(px(34.)).on_click(cx.listener(|this, _, _, cx| {
                            if let Some(l) = this.before.take() {
                                this.wear(&l, cx);
                            }
                        })))
                    }),
            )
            .when(!tiles.is_empty(), |d| d.child(div().flex().flex_wrap().gap(px(10.)).children(tiles)))
            .when(!kept, |d| d.child(div().flex().items_center().gap(px(8.)).child(div().flex_1().min_w_0().child(field)).child(button("look-keep", "save").on_click(cx.listener(|this, _, _, cx| this.keep_named(cx))))))
            .when_some(artist, |d, a| {
                let on = self.settings.artist_looks.contains_key(&a.to_lowercase());
                let a2 = a.clone();
                d.child(div().flex().items_center().justify_between().gap(px(12.)).child(div().min_w_0().truncate().text_size(px(13.5)).font_weight(FontWeight::MEDIUM).child(format!("Always for {a}"))).child(switch("look-tie", on, accent).on_click(cx.listener(move |this, _, _, cx| this.tie(&a2, !on, cx)))))
            })
            .into_any_element()
    }
    fn quick_art(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let u = self.queue.current().and_then(|t| t.artwork.clone());
        self.art(u.as_ref(), 88., 0., cx)
    }
}
fn div_name(n: &str) -> SharedString {
    n.chars().take(13).collect::<String>().into()
}
