//! Slowed, sped up, a room for the song to ring in, and the singer turned down so you can sing: whoever plays it.

use crate::theme::a;
use crate::ui::*;
use crate::view::{along, slider, Knob};
use crate::*;
use gpui::{AnyElement, MouseDownEvent};

const SPEEDS: [(&str, (f32, f32)); 4] = [("normal", (1., 0.)), ("slowed", (0.85, 0.)), ("slowed + reverb", (0.82, 0.45)), ("sped up", (1.22, 0.))];
const SLOW: f32 = 0.6;
const FAST: f32 = 1.5;

/// Which of the lines it is.
fn at(k: Knob) -> usize {
    match k {
        Knob::Room => 1,
        Knob::Voice => 2,
        Knob::Zoom => 3,
        Knob::Timing => 4,
        _ => 0,
    }
}

impl Lamp {
    /// Seconds of song in a second. Listening together, everyone stays at the normal one.
    pub(crate) fn rate(&self) -> f64 {
        if self.room.is_some() { 1. } else { self.warp.0 as f64 }
    }
    pub(crate) fn warped(&self) -> bool {
        self.warp != (1., 0.)
    }
    fn set_warp(&mut self, w: (f32, f32), cx: &mut Context<Self>) {
        // the clock runs differently from here on
        let at = self.clock();
        self.warp = w;
        self.pos = at;
        self.clock(); // it runs at the new speed from here
        if self.sp_anchor.is_some() {
            self.sp_anchor = Some((Instant::now(), at));
        }
        self.tell_sound();
        self.tell_clip();
        self.tell_discord();
        cx.notify();
    }
    pub(crate) fn turn_warp(&mut self, k: Knob, mouse: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        let f = along(self.warp_bounds[at(k)].get(), mouse) as f32;
        if matches!(k, Knob::Zoom | Knob::Timing) {
            return self.turn_film(k, f, cx);
        }
        if k == Knob::Voice {
            let v = (f * 20.).round() / 20.;
            if v != self.singer {
                self.singer = v;
                self.tell_sound();
                cx.notify();
            }
            return;
        }
        let mut w = self.warp;
        match k {
            Knob::Room => w.1 = (f * 20.).round() / 20.,
            _ => {
                w.0 = ((SLOW + (FAST - SLOW) * f) * 50.).round() / 50.;
                if (w.0 - 1.).abs() < 0.03 {
                    w.0 = 1.; // easy to find again
                }
            }
        }
        if w != self.warp {
            self.set_warp(w, cx);
        }
    }

    /// A line to drag, with its name before it and what it says after.
    pub(crate) fn turned(&self, k: Knob, label: &'static str, f: f32, say: String, cx: &mut Context<Self>) -> gpui::Div {
        let accent = theme::mix(self.accent, 0xffffff, 0.12);
        let b = self.warp_bounds[at(k)].clone();
        div().flex().items_center().gap(px(12.)).child(muted(13.).w(px(50.)).flex_none().child(label)).child(
            div()
                .id(label)
                .group(label)
                .relative()
                .flex_1()
                .h(px(22.))
                .flex()
                .items_center()
                .cursor_pointer()
                .child(canvas(move |r, _, _| b.set(r), |_, _, _, _| {}).absolute().size_full())
                .child(slider(f as f64, label, accent))
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    this.dragging = Some(k);
                    this.turn_warp(k, e.position, cx);
                })),
        ).child(div().w(px(44.)).flex_none().text_right().text_size(px(13.)).child(say))
    }

    /// Normal, slowed, with reverb, sped up: one press each.
    pub(crate) fn speeds(&self, part: &'static str, cx: &mut Context<Self>) -> gpui::Div {
        let accent = theme::mix(self.accent, 0xffffff, 0.12);
        div().flex().flex_wrap().gap(px(7.)).children(SPEEDS.iter().enumerate().map(|(i, (n, w))| tag((part, i), *n, self.warp == *w, accent).on_click(cx.listener(move |this, _, _, cx| this.set_warp(*w, cx)))))
    }

    pub(crate) fn speed_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let accent = theme::mix(self.accent, 0xffffff, 0.12);
        let (speed, room) = self.warp;
        let together = self.room.is_some();
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(hand(22.).child("speed"))
            .child(self.speeds("speeds", cx))
            .child(
                div()
                    .px(px(14.))
                    .py(px(10.))
                    .rounded(px(16.))
                    .bg(rgba(0x00000052))
                    .border_1()
                    .border_color(rgba(if self.warped() || self.singer < 1. { a(accent, 0.4) } else { theme::LINE }))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(self.turned(Knob::Speed, "speed", (speed - SLOW) / (FAST - SLOW), format!("{speed:.2}\u{d7}"), cx))
                    .child(self.turned(Knob::Room, "reverb", room, format!("{:.0}%", room * 100.), cx))
                    .child(self.turned(Knob::Voice, "singer", self.singer, format!("{:.0}%", self.singer * 100.), cx)),
            )
            .when(together, |d| d.child(muted(12.5).child("Normal speed while you listen together.")))
            .into_any_element()
    }
}
