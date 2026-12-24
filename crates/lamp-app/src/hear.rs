//! What lamp hears and how it sounds: the music's bands and beats for the lights and visuals, and the equalizer.

use crate::theme::a;
use crate::ui::*;
use crate::*;
use gpui::{AnyElement, FontWeight};
use lamp_core::shape::{thirds, Plan, Shape, STEP};
use lamp_core::sound::{self, Heard, Normal, BANDS, PRESETS, REACH, SPEC, WAVE};

#[derive(Default)]
pub(crate) struct Hearing {
    normal: Normal,
    last: Option<Instant>,
    /// how loud this song is all along, as far as it's known, and which one that is
    shape: Shape,
    shape_of: String,
    /// how much of it was known when it was last put away
    kept: f32,
    plan: Arc<Plan>,
    /// Apple's songs can't be heard, or equalized, on this PC
    pub apple_deaf: bool,
    /// the visuals are on, so the pages send bands too
    pub looking: bool,
    /// what the video page was last told
    pub film: (bool, u32, String, Option<String>),
    /// the equalizer's graph on screen, and the band being dragged
    graph: Rc<Cell<Bounds<Pixels>>>,
    held: Option<usize>,
}

/// A page's analyser gives 0..255 for -100..-30 dB; this puts it on the same scale as lamp's own ear.
fn spec_of(bytes: &[u8]) -> [f32; SPEC] {
    std::array::from_fn(|k| {
        let b = bytes.get(k).copied().unwrap_or(0) as f32;
        if b == 0. { 0. } else { ((b / 255. * 70. - 86.5 + k as f32 * 0.5 + 58.) / 58.).clamp(0., 1.) }
    })
}

impl Lamp {
    /// A page said how the music sounds.
    pub(crate) fn on_levels(&mut self, e: f32, beat: bool, spec: &[u8], wave: &[u8], at: Option<f32>) {
        self.level = Some(e);
        self.level_at = Instant::now();
        if beat {
            self.on_beat(e);
        }
        if spec.len() != SPEC {
            return;
        }
        let bands = spec_of(spec);
        self.remember_sound(at, &bands);
        if wave.len() == WAVE {
            let dt = self.snd.last.replace(Instant::now()).map(|t| t.elapsed().as_secs_f32().min(0.1)).unwrap_or(0.016);
            let w = std::array::from_fn(|k| (wave[k] as f32 / 128. - 1.) * 1.5);
            let h = self.snd.normal.read(bands, w, dt, Some(beat));
            self.show_sound(h, at);
        }
    }
    /// The song's shape: this much of it is known now.
    fn remember_sound(&mut self, at: Option<f32>, bands: &[f32; SPEC]) {
        self.shape_for_now();
        // whatever still comes from the song before says so with its place
        let Some(at) = at.filter(|p| !self.loading && self.ad.is_none() && (*p as f64 - self.clock()).abs() < 2.5) else { return };
        self.snd.shape.put(at, thirds(bands));
        self.plan_again();
    }
    /// The page has more of the song than it has played.
    pub(crate) fn hear_ahead(&mut self, at: f32, bands: &[u8]) {
        self.shape_for_now();
        for (i, b) in bands.chunks_exact(SPEC).enumerate() {
            self.snd.shape.put(at + (i as f32 + 0.5) * STEP, thirds(&spec_of(b)));
        }
        self.plan_again();
    }
    fn plan_again(&mut self) {
        if self.snd.shape.news() {
            self.snd.plan = Arc::new(self.snd.shape.plan());
        }
    }
    /// Another song: put away what was learned about the last one, and look for what's known of this one.
    fn shape_for_now(&mut self) {
        let is = match (self.voice(), self.alt.as_ref().or(self.queue.current().map(|t| &t.id))) {
            (Some(s), Some(id)) => format!("{} {id}", s.name()),
            _ => return,
        };
        if is == self.snd.shape_of {
            return;
        }
        self.keep_shape();
        self.snd.shape = store::get_bytes("shape", &is).map(|b| Shape::from_bytes(&b)).unwrap_or_default();
        self.snd.kept = self.snd.shape.seconds();
        self.snd.plan = Arc::new(if self.snd.kept > 0. { self.snd.shape.plan() } else { Plan::default() });
        self.snd.shape_of = is;
    }
    fn keep_shape(&mut self) {
        let s = &self.snd;
        if s.shape.seconds() > (s.kept + 15.).max(40.) {
            let (k, b) = (s.shape_of.clone(), s.shape.bytes());
            rt().spawn_blocking(move || store::put_bytes("shape", &k, &b));
        }
    }
    fn on_beat(&mut self, e: f32) {
        self.beats = self.beats.wrapping_add(1);
        if self.settings.hue_on {
            let _ = self.hue.send(hue::Cmd::Beat(e));
        }
    }
    /// Spotify's songs are played by lamp itself: ask what is coming out right now.
    pub(crate) fn listen(&mut self) {
        if self.voice() != Some(Service::Spotify) || !self.playing {
            return;
        }
        let Some(h) = self.spotify.as_ref().and_then(|s| s.heard()) else { return };
        self.level = Some(h.level);
        self.level_at = Instant::now();
        if h.beat {
            self.on_beat(h.level);
        }
        let at = Some(self.clock() as f32);
        self.remember_sound(at, &h.spec);
        self.show_sound(h, at);
    }
    fn show_sound(&mut self, h: Heard, at: Option<f32>) {
        let at = at.unwrap_or(self.clock() as f32);
        self.im.hear(h, at, self.rate() as f32, self.snd.plan.clone());
    }

    /// Everyone who makes sound hears how it should sound.
    pub(crate) fn tell_sound(&self) {
        let gains = self.settings.eq_on.then(|| sound::settle(&self.settings.eq));
        let pre = gains.map(|g| sound::headroom(&g)).unwrap_or(0.);
        let (speed, room) = (self.rate() as f32, self.warp.1);
        if let Some(s) = &self.spotify {
            s.set_eq(gains);
            s.set_warp(speed, room);
        }
        if let Some(p) = &self.player {
            let _ = p.eq(gains, pre);
            let _ = p.warp(speed, room);
            let _ = p.look(self.snd.looking);
        }
        if let Some(p) = &self.apple {
            let _ = p.eq(gains, pre);
            let _ = p.warp(speed, room);
            let _ = p.look(self.snd.looking);
        }
    }

    fn set_eq(&mut self, g: [f32; 10], cx: &mut Context<Self>) {
        self.settings.eq = g;
        self.settings.eq_on = true;
        self.save_soon = true;
        self.tell_sound();
        cx.notify();
    }
    pub(crate) fn keep_eq(&mut self, cx: &mut Context<Self>) {
        let name = self.f.eq_name.read(cx).text().trim().chars().take(24).collect::<String>();
        if name.is_empty() {
            return;
        }
        self.settings.eq_own.retain(|o| o.0 != name);
        self.settings.eq_own.push((name, self.settings.eq));
        self.settings.save();
        self.f.eq_name.clone().update(cx, |i, cx| i.set_text("", cx));
        cx.notify();
    }

    /// The equalizer: drag the curve itself, or pick a sound.
    pub(crate) fn equalizer(&mut self, w: f32, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (on, g) = (self.settings.eq_on, self.settings.eq);
        let accent = theme::mix(self.accent, 0xffffff, 0.12);
        let ink = if on { accent } else { theme::DIM };
        let h = if w > 500. { 210. } else { 168. };
        let held = self.snd.held;
        let bounds = self.snd.graph.clone();
        let real = sound::settle(&g);
        let y_of = move |db: f32, h: f32| h * (0.5 - db / (REACH * 2.) * 0.84);
        let graph = div()
            .id("eq-graph")
            .relative()
            .w_full()
            .h(px(h))
            .rounded(px(16.))
            .bg(rgba(0x00000052))
            .border_1()
            .border_color(rgba(theme::LINE))
            .cursor(gpui::CursorStyle::ResizeUpDown)
            .child(
                canvas(
                    move |b, _, _| bounds.set(b),
                    move |b, _, window, _| {
                        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
                        let at = |x: f32, y: f32| gpui::point(b.origin.x + px(x), b.origin.y + px(y));
                        let line = |window: &mut Window, pts: &[(f32, f32)], width: f32, c: u32| {
                            let mut p = gpui::PathBuilder::stroke(px(width));
                            p.move_to(at(pts[0].0, pts[0].1));
                            pts[1..].iter().for_each(|q| p.line_to(at(q.0, q.1)));
                            if let Ok(p) = p.build() {
                                window.paint_path(p, rgba(c));
                            }
                        };
                        for db in [-12., -6., 0., 6., 12.] {
                            line(window, &[(0., y_of(db, h)), (w, y_of(db, h))], 1., if db == 0. { 0xffffff2e } else { 0xffffff10 });
                        }
                        // the curve is what really happens to the sound, not just the dots joined up
                        let n = 120;
                        let curve: Vec<(f32, f32)> = (0..=n)
                            .map(|i| {
                                let x = i as f32 / n as f32;
                                let hz = BANDS[0] * (BANDS[9] / BANDS[0]).powf(((x - 0.05) / 0.9).min(1.));
                                (x * w, y_of(sound::response(&real, hz).clamp(-14., 14.), h))
                            })
                            .collect();
                        let mut fill = gpui::PathBuilder::fill();
                        fill.move_to(at(0., y_of(0., h)));
                        curve.iter().for_each(|q| fill.line_to(at(q.0, q.1)));
                        fill.line_to(at(w, y_of(0., h)));
                        if let Ok(p) = fill.build() {
                            window.paint_path(p, rgba(a(ink, if on { 0.20 } else { 0.07 })));
                        }
                        line(window, &curve, 2.4, a(ink, if on { 1. } else { 0.6 }));
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(g.iter().enumerate().map(|(i, db)| {
                let x = 0.05 + 0.1 * i as f32;
                let big = held == Some(i);
                div()
                    .absolute()
                    .left(relative(x))
                    .top(px(y_of(*db, h)))
                    .child(div().absolute().left(px(if big { -8. } else { -6. })).top(px(if big { -8. } else { -6. })).size(px(if big { 16. } else { 12. })).rounded_full().bg(rgb(if on { 0xffffff } else { theme::DIM })).shadow(vec![shadow(a(ink, 0.7), 0., 10., 0.)]))
                    .when(big, |d| d.child(div().absolute().top(px(-34.)).left(px(-26.)).w(px(52.)).text_center().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(format!("{db:+.1}"))))
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| {
                let b = this.snd.graph.get();
                let i = ((f32::from(e.position.x - b.origin.x) / f32::from(b.size.width).max(1.) - 0.05) / 0.1).round().clamp(0., 9.) as usize;
                if e.click_count > 1 {
                    let mut g = this.settings.eq;
                    g[i] = 0.;
                    this.snd.held = None;
                    return this.set_eq(g, cx);
                }
                this.snd.held = Some(i);
                this.drag_eq(e.position, cx);
            }));
        let labels = div().flex().w_full().px(px(0.)).children(["32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"].map(|l| div().flex_1().text_center().text_size(px(11.)).text_color(rgb(theme::DIM)).child(l)));
        let same = |p: &[f32; 10]| p.iter().zip(&g).all(|(a, b)| (a - b).abs() < 0.05);
        let any = PRESETS.iter().any(|p| same(&p.1)) || self.settings.eq_own.iter().any(|p| same(&p.1));
        let presets = div().flex().flex_wrap().gap(px(7.)).children(PRESETS.iter().map(|(n, p)| tag(*n, *n, on && same(p), accent).on_click(cx.listener(move |this, _, _, cx| this.set_eq(*p, cx))))).children(self.settings.eq_own.clone().into_iter().enumerate().map(|(i, (n, p))| {
            tag(("own-eq", i), n.clone(), on && same(&p), accent)
                .on_click(cx.listener(move |this, _, _, cx| this.set_eq(p, cx)))
                .child(div().id(("own-eq-x", i)).ml(px(6.)).child(icon("x", 11.).text_color(rgb(theme::MUTED))).on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if i < this.settings.eq_own.len() {
                        this.settings.eq_own.remove(i);
                        this.settings.save();
                    }
                    cx.notify();
                })))
        }));
        let apple = self.snd.apple_deaf && self.settings.apple_linked;
        let name = self.boxed(&self.f.eq_name.clone(), window, cx);
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(13.))
            .child(
                div().flex().items_center().justify_between().gap(px(12.)).child(muted(13.).flex_1().min_w_0().child("Drag the curve. Double-click a dot to reset it.")).child(switch("eq-on", on, accent).on_click(cx.listener(|this, _, _, cx| {
                    this.settings.eq_on = !this.settings.eq_on;
                    this.settings.save();
                    this.tell_sound();
                    cx.notify();
                }))),
            )
            .child(div().flex().flex_col().gap(px(5.)).child(graph).child(labels))
            .child(presets)
            .when(on && !any, |d| d.child(div().flex().items_center().gap(px(8.)).child(div().flex_1().min_w_0().max_w(px(280.)).child(name)).child(button("eq-keep", "save").on_click(cx.listener(|this, _, _, cx| this.keep_eq(cx))))))
            .when(apple, |d| d.child(muted(12.5).child("Windows keeps Apple Music's sound to itself on this PC, so Apple songs play as they are.")))
            .into_any_element()
    }

    /// The mouse moved with a band held, wherever it is by now. True if one is.
    pub(crate) fn drag_eq(&mut self, at: gpui::Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let Some(i) = self.snd.held else { return false };
        let b = self.snd.graph.get();
        let f = f32::from(at.y - b.origin.y) / f32::from(b.size.height).max(1.);
        let mut g = self.settings.eq;
        let db = ((0.5 - f) / 0.84 * REACH * 2.).clamp(-REACH, REACH);
        g[i] = if db.abs() < 0.4 { 0. } else { (db * 2.).round() / 2. };
        self.set_eq(g, cx);
        true
    }
    pub(crate) fn drop_eq(&mut self) {
        self.snd.held = None;
    }
}
