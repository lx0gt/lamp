//! Lines to drag, to get a visual exactly right while it plays, and a button for the moment the beat really drops.

use crate::ui::*;
use crate::view::{along, slider, Knob};
use crate::*;
use gpui::{AnyElement, Div, FontWeight, MouseDownEvent};
use lamp_shelf::tune::{self, Live, COUNT, KNOBS};
use std::cell::Cell;
use std::rc::Rc;

/// The one that isn't the engine's: how much later the visuals are than the sound.
const LATE: usize = COUNT;
const LATEST: (f32, f32) = (-150., 350.);

pub(crate) struct Tuning {
    pub open: bool,
    lines: [Rc<Cell<Bounds<Pixels>>>; COUNT + 1],
}
impl Default for Tuning {
    fn default() -> Self {
        Self { open: false, lines: std::array::from_fn(|_| Default::default()) }
    }
}

impl Lamp {
    pub(crate) fn flip_tuning(&mut self, cx: &mut Context<Self>) {
        self.tuning.open = !self.tuning.open;
        (self.im.picking, self.im.finding, self.im.tuned) = (false, false, false);
        cx.notify();
    }
    pub(crate) fn turn_tune(&mut self, i: usize, mouse: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        let f = along(self.tuning.lines[i].get(), mouse) as f32;
        if i == LATE {
            self.settings.sound_late = ((LATEST.0 + (LATEST.1 - LATEST.0) * f) / 10.).round() as i32 * 10;
        } else {
            let k = &KNOBS[i];
            let v = k.at(f);
            if v == k.usual { self.settings.tune.remove(k.key) } else { self.settings.tune.insert(k.key.into(), v) };
        }
        self.save_soon = true;
        cx.notify();
    }
    fn untune(&mut self, i: usize, cx: &mut Context<Self>) {
        if i == LATE { self.settings.sound_late = 0 } else { self.settings.tune.remove(KNOBS[i].key); }
        self.save_soon = true;
        cx.notify();
    }
    /// Now, in the song, as it's heard.
    fn heard_at(&self) -> f32 {
        let l = self.im.live();
        if self.im.on && self.settings.show_vis && l.at > 0. { l.at } else { self.clock() as f32 }
    }
    /// The beat drops here, or what lamp took for a drop isn't one. It's kept for the song.
    pub(crate) fn mark_drop(&mut self, real: bool, cx: &mut Context<Self>) {
        let Some(key) = self.queue.current().map(matching::key) else { return };
        let now = self.heard_at();
        let at = if real {
            self.snd.fine.tap(now).unwrap_or_else(|| self.snd.shape.snap(now))
        } else {
            // the last one that came, or the one they're jumping into
            let Some(d) = self.snd.plan.drops.iter().map(|d| d.at).filter(|a| *a < now + 4. && *a > now - 25.).min_by(|a, b| (a - now).abs().total_cmp(&(b - now).abs())) else {
                return self.toast("no drop just now", cx);
            };
            d
        };
        let said = self.settings.drops.entry(key).or_default();
        said.retain(|d| (d.0 - at).abs() > 7.);
        said.push((at, real));
        self.settings.save();
        self.plan_now();
        let when = format!("{}:{:04.1}", (at / 60.) as u32, at % 60.);
        tracing::info!("{} at {at:.2}", if real { "a drop, says the listener," } else { "not a drop, says the listener," });
        self.toast(&if real { format!("drops at {when}") } else { format!("no drop at {when}") }, cx);
    }
    /// What was changed, as text to send to someone.
    fn tuned(&self) -> String {
        let mut o = String::from("lamp sliders\n");
        if let Some(t) = self.queue.current() {
            let l = self.im.live();
            o += &format!("{} · {} · {:.2} s · {:.1} bpm\n", t.title, t.artist_line(), self.heard_at(), l.bpm);
            o += &format!("drops: {}\n", self.snd.plan.drops.iter().map(|d| format!("{:.2}", d.at)).collect::<Vec<_>>().join(" "));
            for (at, real) in self.settings.drops.get(&matching::key(t)).into_iter().flatten() {
                o += &format!("{} {at:.2}\n", if *real { "drop here:" } else { "no drop:" });
            }
        }
        if self.settings.sound_late != 0 {
            o += &format!("late = {}\n", self.settings.sound_late);
        }
        for k in &KNOBS {
            if let Some(v) = self.settings.tune.get(k.key) {
                o += &format!("{} = {v:.2}\n", k.key);
            }
        }
        o
    }

    fn tune_row(&self, i: usize, cx: &mut Context<Self>) -> Div {
        let (key, name, f, say, set) = match KNOBS.get(i) {
            Some(k) => {
                let v = self.settings.tune.get(k.key).copied().unwrap_or(k.usual);
                (k.key, k.name, (v - k.lo) / (k.hi - k.lo), k.say(v), v != k.usual)
            }
            None => {
                let v = self.settings.sound_late as f32;
                ("late", "everything later", (v - LATEST.0) / (LATEST.1 - LATEST.0), format!("{v:+.0} ms"), v != 0.)
            }
        };
        let what = match key {
            "dark" => "How black it gets between two flashes",
            "bass" => "How hard everything jumps with the bass",
            "speed" => "How fast lights, smoke and people move, not the song",
            _ => "",
        };
        let b = self.tuning.lines[i].clone();
        let colour = if set { self.accent } else { 0xd8d8dc };
        div().h(px(26.)).flex().items_center().gap(px(10.)).child(muted(13.).id(("tune-name", i)).w(px(108.)).flex_none().truncate().when(!what.is_empty(), |d| d.tooltip(tip(what))).child(name)).child(
            div()
                .id(("tune", i))
                .group(key)
                .relative()
                .flex_1()
                .h(px(24.))
                .flex()
                .items_center()
                .cursor_pointer()
                .child(canvas(move |r, _, _| b.set(r), |_, _, _, _| {}).absolute().size_full())
                .child(slider(f as f64, key, colour))
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.dragging = Some(Knob::Tune(i));
                    this.turn_tune(i, e.position, cx);
                })),
        ).child(
            // the number puts it back
            div().id(("tune-back", i)).w(px(66.)).flex_none().flex().justify_end().text_size(px(12.5)).text_color(rgb(if set { theme::FG } else { theme::DIM })).when(set, |d| d.cursor_pointer().tooltip(tip("Put it back")).on_click(cx.listener(move |this, _, _, cx| this.untune(i, cx)))).child(say),
        )
    }

    pub(crate) fn tune_panel(&mut self, h: f32, cx: &mut Context<Self>) -> AnyElement {
        let on = self.im.showing();
        let l: Live = self.im.live();
        let part = |name: &'static str, rows: Vec<Div>| div().flex().flex_col().child(div().pt(px(12.)).pb(px(3.)).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(name)).children(rows);
        let of = |p: &str| -> Vec<usize> { (0..COUNT).filter(|i| KNOBS[*i].part == p).collect() };
        let mut parts = vec![part("timing", vec![self.tune_row(LATE, cx)])];
        parts.push(part("the drop", of("drop").into_iter().map(|i| self.tune_row(i, cx)).collect()));
        let own = of(on);
        if !own.is_empty() {
            parts.push(part(on, own.into_iter().map(|i| self.tune_row(i, cx)).collect()));
        }
        parts.push(part("every visual", of("").into_iter().map(|i| self.tune_row(i, cx)).collect()));
        let beat = 1. - l.beats.fract() * 1.6;
        let next = match l.left {
            _ if l.since_drop < 1.5 => "drop".into(),
            Some(s) => format!("drop in {s:.1}"),
            None => "no drop ahead".to_string(),
        };
        let fact = |s: String, w: f32| div().w(px(w)).flex_none().child(s);
        div()
            .id("tune")
            .absolute()
            .top(px(96.))
            .right(px(28.))
            .w(px(364.))
            .max_h(px((h - 96. - 150.).max(220.)))
            .flex()
            .flex_col()
            .rounded(px(22.))
            .bg(rgba(0x101012ee))
            .border_1()
            .border_color(rgba(0xffffff1f))
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                div().px(px(18.)).pt(px(14.)).flex().items_center().gap(px(4.)).child(hand(24.).flex_1().child("sliders"))
                    .child(round("tune-copy", "copy", 32., None, "Copy the values").on_click(cx.listener(|this, _, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(this.tuned()));
                        this.toast("copied", cx);
                    })))
                    .child(round("tune-reset", "undo", 32., None, "Put everything back").on_click(cx.listener(|this, _, _, cx| {
                        this.settings.tune.clear();
                        this.settings.sound_late = 0;
                        this.save_soon = true;
                        cx.notify();
                    })))
                    .child(round("tune-x", "x", 32., None, "Close").on_click(cx.listener(|this, _, _, cx| this.flip_tuning(cx)))),
            )
            .child(
                div().px(px(18.)).pt(px(6.)).flex().items_center().text_size(px(13.)).text_color(rgb(theme::MUTED))
                    .child(div().size(px(9.)).mr(px(9.)).flex_none().rounded(px(2.5)).bg(rgba(theme::a(if l.sure { 0xffffff } else { 0x808088 }, (0.12 + 0.88 * beat).clamp(0.12, 1.)))))
                    .child(fact(format!("{}:{:04.1}", (l.at.max(0.) / 60.) as u32, l.at.max(0.) % 60.), 62.))
                    .child(fact(if l.sure { format!("{:.0} bpm", l.bpm) } else { "no beat".into() }, 74.))
                    .child(fact(next, 110.)),
            )
            .child(
                div().px(px(18.)).pt(px(10.)).pb(px(4.)).flex().gap(px(8.))
                    .child(button("drop-yes", "beat drops here  J").on_click(cx.listener(|this, _, _, cx| this.mark_drop(true, cx))))
                    .child(button("drop-no", "that wasn't one").on_click(cx.listener(|this, _, _, cx| this.mark_drop(false, cx)))),
            )
            .child(div().id("tune-list").flex_1().min_h_0().overflow_y_scroll().px(px(18.)).pb(px(16.)).children(parts))
            .into_any_element()
    }
    pub(crate) fn knobs(&self) -> tune::Knobs {
        tune::with(&self.settings.tune)
    }
}
