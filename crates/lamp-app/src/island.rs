//! The pocket player: lamp's mini player as a little 2000s music player that lives at the edge of your screen.
//!
//! It tucks away with just its side showing; point at it and it peeks, click and it slides out. Turn the wheel for
//! volume (or to move through a list), click its edges for menu / back / skip / play, and the middle to select.
//! Four bodies of lamp's own design, eight finishes, five screens. Same state as the main window.

use crate::{clock, lyrics, scene_spring::Spring, theme, tick, ArtSlot, Lamp};
use gpui::{
    canvas, div, img, linear_color_stop, linear_gradient, point, prelude::*, px, relative, rgb, rgba, size, AnyElement, App, Bounds,
    BoxShadow, Context, Entity, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, SharedString,
    Subscription, Task, Window, WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowHandle, WindowKind,
    WindowOptions,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
enum Body {
    Tall,
    Wide,
    Stick,
    Tile,
}
const BODIES: [(Body, &str, &str); 4] = [(Body::Tall, "tall", "Tall"), (Body::Wide, "wide", "Wide"), (Body::Stick, "stick", "Stick"), (Body::Tile, "tile", "Tile")];

impl Body {
    /// Case size, screen size, wheel diameter.
    fn dims(self) -> ((f32, f32), (f32, f32), f32) {
        match self {
            Body::Tall => ((190., 420.), (166., 208.), 150.),
            Body::Wide => ((270., 318.), (246., 156.), 126.),
            Body::Stick => ((440., 128.), (296., 104.), 104.),
            Body::Tile => ((232., 232.), (212., 212.), 0.),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Now,
    Cover,
    Lyrics,
    Queue,
    Style,
}
const SCREENS: [(Screen, &str); 5] = [(Screen::Now, "now"), (Screen::Cover, "cover"), (Screen::Lyrics, "lyrics"), (Screen::Queue, "queue"), (Screen::Style, "style")];

/// Finishes: name, metal colour. "match" follows the album art.
const COLORS: [(&str, u32); 8] = [
    ("graphite", 0x55575c), ("silver", 0xc9cbce), ("rose", 0xd98a9b), ("cobalt", 0x3a63b8), ("lime", 0x9cc04a), ("amber", 0xe09a3c), ("violet", 0x8162b5), ("match", 0),
];

const MARGIN: f32 = 22.; // room for the shadow
const SHOWING: f32 = 15.; // how much stays on screen when tucked

#[derive(Clone, Copy)]
struct Turn {
    last: f32,
    total: f32,
    carry: f32,
    start: (f32, f32),
}

pub struct Island {
    lamp: Entity<Lamp>,
    _watch: Subscription,
    out: bool,
    hover: bool,
    /// 0 = fully out, 1 = tucked
    slide: Spring,
    last: Instant,
    turn: Option<Turn>,
    wheel: Rc<Cell<Bounds<Pixels>>>,
    sel: usize,
    /// shows the volume bar for a moment after turning
    vol_until: Option<Instant>,
    /// bumps whenever the mouse comes or goes, so an old "tuck away" timer does nothing
    visit: u64,
    press: Spring,
    pressed: bool,
    #[cfg(windows)]
    right_edge: Option<(i32, i32)>,
}

fn body_of(l: &Lamp) -> Body {
    BODIES.iter().find(|b| b.1 == l.settings.pocket_body).map(|b| b.0).unwrap_or(Body::Tall)
}
fn screen_of(l: &Lamp) -> Screen {
    SCREENS.iter().find(|s| s.1 == l.settings.pocket_screen).map(|s| s.0).unwrap_or(Screen::Now)
}
fn win_size(b: Body) -> (f32, f32) {
    let ((w, h), _, _) = b.dims();
    (w + MARGIN * 2., h + MARGIN * 2.)
}

/// `body` is passed in because lamp is mid-update when it opens this (so it can't be read here).
pub fn open(lamp: Entity<Lamp>, body: &str, cx: &mut App) -> Task<anyhow::Result<WindowHandle<Island>>> {
    let (w, h) = win_size(BODIES.iter().find(|b| b.1 == body).map(|b| b.0).unwrap_or(Body::Tall));
    let origin = cx
        .primary_display()
        .map(|d| {
            let b = d.bounds();
            point(b.origin.x + b.size.width - px(w), b.origin.y + (b.size.height - px(h)) * 0.42)
        })
        .unwrap_or_else(|| point(px(800.), px(200.)));
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds { origin, size: size(px(w), px(h)) })),
            titlebar: None,
            kind: WindowKind::PopUp,
            is_resizable: false,
            is_minimizable: false,
            focus: false,
            window_background: WindowBackgroundAppearance::Transparent,
            window_decorations: Some(WindowDecorations::Client),
            app_id: Some("com.midnite.lamp.pocket".into()),
            ..Default::default()
        },
        move |_, cx| {
            cx.new(|cx| {
                let watch = cx.observe(&lamp, |_, _, cx| cx.notify());
                let mut me = Island {
                    lamp,
                    _watch: watch,
                    out: true,
                    hover: false,
                    slide: Spring { x: 1., v: 0. },
                    last: Instant::now(),
                    turn: None,
                    wheel: Rc::default(),
                    sel: 0,
                    vol_until: None,
                    visit: 0,
                    press: Spring::default(),
                    pressed: false,
                    #[cfg(windows)]
                    right_edge: None,
                };
                me.tuck_later(cx); // it says hello, then gets out of the way
                // look now and then whether the mouse has gone (see render)
                cx.spawn(async move |this, cx| loop {
                    cx.background_executor().timer(Duration::from_millis(600)).await;
                    if this.update(cx, |m: &mut Island, cx| if m.hover { cx.notify() }).is_err() {
                        break;
                    }
                })
                .detach();
                me
            })
        },
    )
}

/// Mix a colour toward white (k > 0) or black (k < 0).
fn shade(c: u32, k: f32) -> u32 {
    let t = if k > 0. { 255. } else { 0. };
    let f = |s: u32| {
        let v = ((c >> s) & 0xff) as f32;
        ((v + (t - v) * k.abs()) as u32) << s
    };
    f(16) | f(8) | f(0)
}
fn grad(angle: f32, a: u32, b: u32) -> gpui::Background {
    linear_gradient(angle, linear_color_stop(rgb(a), 0.), linear_color_stop(rgb(b), 1.))
}
fn shadow(color: u32, y: f32, blur: f32, inset: bool) -> BoxShadow {
    BoxShadow { color: Hsla::from(rgba(color)), offset: point(px(0.), px(y)), blur_radius: px(blur), spread_radius: px(0.), inset }
}

impl Island {
    fn tuck_later(&mut self, cx: &mut Context<Self>) {
        self.visit += 1;
        let visit = self.visit;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(3500)).await;
            let _ = this.update(cx, |this, cx| {
                if this.visit == visit && !this.hover && this.turn.is_none() {
                    this.out = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn click_sound(&self, cx: &App) {
        if self.lamp.read(cx).settings.pocket_click {
            tick::play();
        }
    }

    fn set_screen(&mut self, s: &str, cx: &mut Context<Self>) {
        let s = s.to_string();
        self.lamp.update(cx, |l, cx| {
            l.settings.pocket_screen = s;
            l.settings.save();
            cx.notify();
        });
        self.sel = self.lamp.read(cx).queue.current_index().unwrap_or(0);
        if screen_of(self.lamp.read(cx)) == Screen::Style {
            let c = &self.lamp.read(cx).settings.pocket_color;
            self.sel = COLORS.iter().position(|x| x.0 == c).unwrap_or(0);
        }
    }

    fn menu(&mut self, cx: &mut Context<Self>) {
        let cur = screen_of(self.lamp.read(cx));
        let i = SCREENS.iter().position(|s| s.0 == cur).unwrap_or(0);
        self.set_screen(SCREENS[(i + 1) % SCREENS.len()].1, cx);
    }

    fn set_body(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let name = name.to_string();
        self.lamp.update(cx, |l, cx| {
            l.settings.pocket_body = name;
            l.settings.save();
            cx.notify();
        });
        let (w, h) = win_size(body_of(self.lamp.read(cx)));
        window.resize(size(px(w), px(h)));
    }

    /// One notch of the wheel.
    fn notch(&mut self, dir: i32, cx: &mut Context<Self>) {
        self.click_sound(cx);
        match screen_of(self.lamp.read(cx)) {
            Screen::Queue => {
                let n = self.lamp.read(cx).queue.len();
                self.sel = (self.sel as i32 + dir).clamp(0, n.saturating_sub(1) as i32) as usize;
            }
            Screen::Style => {
                self.sel = (self.sel as i32 + dir).rem_euclid(COLORS.len() as i32) as usize;
                let c = COLORS[self.sel].0.to_string();
                self.lamp.update(cx, |l, cx| {
                    l.settings.pocket_color = c;
                    l.settings.save();
                    cx.notify();
                });
            }
            _ => {
                self.lamp.update(cx, |l, cx| {
                    let v = l.volume + dir as f64 * 0.03;
                    l.set_volume(v);
                    cx.notify();
                });
                self.vol_until = Some(Instant::now() + Duration::from_millis(1300));
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(1350)).await;
                    let _ = this.update(cx, |_, cx| cx.notify());
                })
                .detach();
            }
        }
        cx.notify();
    }

    fn select(&mut self, cx: &mut Context<Self>) {
        self.click_sound(cx);
        self.press.x = 1.;
        let (screen, sel) = (screen_of(self.lamp.read(cx)), self.sel);
        self.lamp.update(cx, |l, cx| {
            if screen == Screen::Queue && l.queue.current_index() != Some(sel) && sel < l.queue.len() {
                l.queue.jump(sel);
                l.start_current(cx);
            } else {
                l.toggle(cx);
            }
        });
    }

    /// Mouse relative to the wheel's centre.
    fn from_center(&self, p: gpui::Point<Pixels>) -> (f32, f32) {
        let b = self.wheel.get();
        (f32::from(p.x - b.origin.x) - f32::from(b.size.width) / 2., f32::from(p.y - b.origin.y) - f32::from(b.size.height) / 2.)
    }

    fn wheel_down(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let (x, y) = self.from_center(e.position);
        self.turn = Some(Turn { last: y.atan2(x), total: 0., carry: 0., start: (x, y) });
        cx.notify();
    }

    fn wheel_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(mut t) = self.turn else { return };
        if e.pressed_button != Some(MouseButton::Left) {
            self.turn = None; // let go outside the window
            return;
        }
        let (x, y) = self.from_center(e.position);
        let a = y.atan2(x);
        let mut d = a - t.last;
        if d > std::f32::consts::PI {
            d -= std::f32::consts::TAU;
        }
        if d < -std::f32::consts::PI {
            d += std::f32::consts::TAU;
        }
        t.last = a;
        t.total += d.abs();
        t.carry += d;
        let step = 16f32.to_radians();
        // a small dead zone, so a click never nudges the volume
        while t.total > 0.12 && t.carry.abs() >= step {
            let dir = t.carry.signum();
            t.carry -= dir * step;
            self.notch(dir as i32, cx);
        }
        self.turn = Some(t);
    }

    fn wheel_up(&mut self, cx: &mut Context<Self>) {
        let Some(t) = self.turn.take() else { return };
        if t.total < 0.12 {
            // a click on the ring: which edge?
            self.click_sound(cx);
            let (x, y) = t.start;
            if y.abs() > x.abs() {
                if y < 0. {
                    self.menu(cx);
                } else {
                    self.lamp.update(cx, |l, cx| l.toggle(cx));
                }
            } else if x < 0. {
                self.lamp.update(cx, |l, cx| l.previous(cx));
            } else {
                self.lamp.update(cx, |l, cx| l.next(false, cx));
            }
        }
        cx.notify();
    }

    /// Slide the real window along the screen edge (so the part that's hidden never blocks your clicks).
    #[cfg(windows)]
    fn place(&mut self, window: &Window, width: f32) -> f32 {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows_sys::Win32::Foundation::{HWND, RECT};
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER};
        let Ok(h) = HasWindowHandle::window_handle(window) else { return 0. };
        let RawWindowHandle::Win32(h) = h.as_raw() else { return 0. };
        let hwnd = h.hwnd.get() as HWND;
        let (right, top) = *self.right_edge.get_or_insert_with(|| {
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            // SAFETY: hwnd is this live window's own handle, and r outlives the call.
            unsafe { GetWindowRect(hwnd, &mut r) };
            (r.right, r.top)
        });
        let sf = window.scale_factor();
        let hidden = (width - MARGIN - SHOWING) * self.slide.x;
        let x = right - ((width - hidden) * sf).round() as i32;
        // SAFETY: moves this process's own window; no pointers are passed.
        unsafe { SetWindowPos(hwnd, std::ptr::null_mut(), x, top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
        0.
    }
    /// Elsewhere the window stays put and the player slides inside it.
    #[cfg(not(windows))]
    fn place(&mut self, _window: &Window, width: f32) -> f32 {
        (width - MARGIN - SHOWING) * self.slide.x
    }

    fn screen(&self, body: Body, cx: &mut Context<Self>) -> AnyElement {
        let l = self.lamp.read(cx);
        let accent = l.accent;
        let which = screen_of(l);
        let (_, (sw, sh), _) = body.dims();
        let t = l.queue.current();
        let art = t.and_then(|t| t.artwork.as_ref()).and_then(|u| l.art.get(u)).and_then(|a| match a {
            ArtSlot::Ready(i, _) => Some(i.clone()),
            _ => None,
        });
        let frac = if l.dur > 0. { (l.pos / l.dur).clamp(0., 1.) as f32 } else { 0. };
        let title: SharedString = t.map(|t| t.title.clone()).unwrap_or_else(|| "midnite lamp".into()).into();
        let artist: SharedString = t.map(|t| t.artist_line()).unwrap_or_else(|| "pick a song".into()).into();
        let bar = |f: f32, c: u32| div().w_full().h(px(4.)).rounded(px(2.)).bg(rgba(0xffffff26)).child(div().h_full().rounded(px(2.)).w(relative(f)).bg(rgb(c)));
        let cover = |s: f32| div().size(px(s)).flex_none().rounded(px(5.)).overflow_hidden().bg(rgba(0xffffff14)).when_some(art.clone(), |d, a| d.child(img(a).size_full()));
        let words = || {
            div()
                .min_w_0()
                .w_full()
                .flex()
                .flex_col()
                .child(div().truncate().text_sm().text_color(rgb(theme::TEXT)).child(title.clone()))
                .child(div().truncate().text_xs().text_color(rgb(theme::DIM)).child(artist.clone()))
        };
        let times = || div().flex().justify_between().text_xs().text_color(rgb(theme::DIM)).child(clock(l.pos)).child(format!("-{}", clock((l.dur - l.pos).max(0.))));

        let inner: AnyElement = match which {
            Screen::Now if body == Body::Tall => {
                div().size_full().p(px(10.)).flex().flex_col().justify_between().child(div().flex().justify_center().child(cover(112.))).child(words()).child(bar(frac, accent)).child(times()).into_any_element()
            }
            Screen::Now => div()
                .size_full()
                .p(px(10.))
                .flex()
                .flex_col()
                .justify_between()
                .child(div().flex().gap(px(10.)).items_center().child(cover(if body == Body::Stick { 48. } else { 84. })).child(words()))
                .child(div().flex().flex_col().gap(px(4.)).child(bar(frac, accent)).child(times()))
                .into_any_element(),
            Screen::Cover => div()
                .relative()
                .size_full()
                .overflow_hidden()
                .when_some(art.clone(), |d, a| d.child(img(a).absolute().size_full().object_fit(gpui::ObjectFit::Cover)))
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .w_full()
                        .p(px(10.))
                        .pt(px(30.))
                        .bg(linear_gradient(180., linear_color_stop(rgba(0x00000000), 0.), linear_color_stop(rgba(0x000000d8), 0.75)))
                        .child(words()),
                )
                .into_any_element(),
            Screen::Lyrics => {
                let lines: Vec<(String, bool)> = match l.lyrics.as_ref().map(|(_, y)| y) {
                    Some(y @ lyrics::Lyrics::Synced(v)) => {
                        let c = y.current(l.pos).unwrap_or(0);
                        let n = if body == Body::Tall { 6 } else { 3 };
                        let from = c.saturating_sub(1);
                        v.iter().enumerate().skip(from).take(n).map(|(i, x)| (if x.text.is_empty() { "♪".into() } else { x.text.clone() }, i == c)).collect()
                    }
                    Some(lyrics::Lyrics::Plain(p)) => p.lines().take(5).map(|x| (x.to_string(), false)).collect(),
                    _ => vec![(if t.is_some() { "No lyrics for this one" } else { "Nothing playing" }.into(), false)],
                };
                div()
                    .size_full()
                    .p(px(10.))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(lines.into_iter().map(|(s, on)| div().text_sm().text_color(rgb(if on { accent } else { theme::DIM })).child(s)))
                    .into_any_element()
            }
            Screen::Queue => {
                let row = 26.;
                let fit = ((sh - 8.) / row) as usize;
                let n = l.queue.len();
                let from = self.sel.saturating_sub(fit / 2).min(n.saturating_sub(fit));
                let cur = l.queue.current_index();
                let me = cx.entity();
                if n == 0 {
                    div().p(px(12.)).text_sm().text_color(rgb(theme::DIM)).child("Queue is empty").into_any_element()
                } else {
                    div()
                        .size_full()
                        .p(px(4.))
                        .flex()
                        .flex_col()
                        .children(l.queue.tracks().iter().enumerate().skip(from).take(fit).map(|(i, t)| {
                            let on = i == self.sel;
                            let me = me.clone();
                            div()
                                .id(SharedString::from(format!("pq{i}")))
                                .h(px(row))
                                .px(px(8.))
                                .flex()
                                .items_center()
                                .rounded(px(4.))
                                .text_xs()
                                .cursor_pointer()
                                .when(on, |d| d.bg(grad(180., shade(accent, 0.08), shade(accent, -0.18))).text_color(rgb(0x101015)))
                                .when(!on, |d| d.text_color(rgb(if cur == Some(i) { accent } else { theme::TEXT })))
                                .on_click(move |_, _, cx| {
                                    me.update(cx, |m, cx| {
                                        m.sel = i;
                                        m.select(cx);
                                    })
                                })
                                .child(div().truncate().child(t.title.clone()))
                        }))
                        .into_any_element()
                }
            }
            Screen::Style => {
                let me = cx.entity();
                let cur_c = l.settings.pocket_color.clone();
                let click_on = l.settings.pocket_click;
                div()
                    .size_full()
                    .p(px(9.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(div().flex().flex_wrap().gap(px(3.)).children(BODIES.iter().map(|(b, id, name)| {
                        let (me, on) = (me.clone(), *b == body);
                        div()
                            .id(SharedString::from(format!("pb-{id}")))
                            .px(px(7.))
                            .py(px(3.))
                            .rounded(px(5.))
                            .text_xs()
                            .cursor_pointer()
                            .text_color(rgb(if on { 0x101015 } else { theme::TEXT }))
                            .bg(if on { rgb(accent) } else { rgba(0xffffff14) })
                            .on_click(move |_, w, cx| me.update(cx, |m, cx| m.set_body(id, w, cx)))
                            .child(*name)
                    })))
                    .child(div().flex().flex_wrap().gap(px(7.)).children(COLORS.iter().enumerate().map(|(i, (id, c))| {
                        let me = me.clone();
                        let c = if *c == 0 { accent } else { *c };
                        div()
                            .id(SharedString::from(format!("pc-{id}")))
                            .size(px(24.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .bg(grad(150., shade(c, 0.25), shade(c, -0.2)))
                            .border_2()
                            .border_color(if *id == cur_c { rgb(theme::TEXT) } else { rgba(0xffffff1a) })
                            .on_click(move |_, _, cx| {
                                me.update(cx, |m, cx| {
                                    m.sel = i;
                                    m.notch(0, cx);
                                })
                            })
                    })))
                    .when(body != Body::Stick, |d| {
                        let me = me.clone();
                        d.child(
                            div()
                                .id("p-click")
                                .text_xs()
                                .cursor_pointer()
                                .text_color(rgb(theme::DIM))
                                .hover(|s| s.text_color(rgb(theme::TEXT)))
                                .on_click(move |_, _, cx| {
                                    me.update(cx, |m, cx| {
                                        m.lamp.update(cx, |l, cx| {
                                            l.settings.pocket_click = !l.settings.pocket_click;
                                            l.settings.save();
                                            cx.notify();
                                        });
                                        m.click_sound(cx);
                                    })
                                })
                                .child(if click_on { "Click sound: on" } else { "Click sound: off" }),
                        )
                    })
                    .into_any_element()
            }
        };
        let vol = self.vol_until.is_some_and(|u| Instant::now() < u).then_some(l.volume as f32);
        div()
            .relative()
            .w(px(sw))
            .h(px(sh))
            .flex_none()
            .rounded(px(9.))
            .overflow_hidden()
            .bg(rgb(0x07070a))
            .border_1()
            .border_color(rgba(0x000000c0))
            .child(inner)
            .when_some(vol, |d, v| {
                d.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .w_full()
                        .h(px(34.))
                        .px(px(12.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .bg(rgba(0x07070af0))
                        .child(bar(v, accent))
                        .child(div().w(px(24.)).flex_none().text_xs().text_color(rgb(theme::TEXT)).child(format!("{}", (v * 100.).round()))),
                )
            })
            // a soft reflection across the glass
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(relative(0.42))
                    .bg(linear_gradient(180., linear_color_stop(rgba(0xffffff14), 0.), linear_color_stop(rgba(0xffffff03), 1.))),
            )
            .into_any_element()
    }

    /// lamp's dial: a dark machined ring with a run of small lights for the volume, and a lamp in the middle that
    /// glows in the song's colour while it plays.
    fn wheel_view(&self, d: f32, playing: bool, cx: &mut Context<Self>) -> AnyElement {
        let (accent, volume) = {
            let l = self.lamp.read(cx);
            (l.accent, l.volume as f32)
        };
        let b = self.wheel.clone();
        let hub = d * 0.34 * (1. - 0.07 * self.press.x);
        const LIGHTS: usize = 31;
        // from lower left, over the top, to lower right: like a volume knob
        let lights = (0..LIGHTS).map(|i| {
            let f = i as f32 / (LIGHTS - 1) as f32;
            let a = (135. + 270. * f).to_radians();
            let (r, s) = (d * 0.445, d * 0.024);
            let on = volume > 0.001 && f <= volume + 0.004;
            div()
                .absolute()
                .left(px(d / 2. + a.cos() * r - s / 2.))
                .top(px(d / 2. + a.sin() * r - s / 2.))
                .size(px(s))
                .rounded_full()
                .bg(if on { rgb(accent) } else { rgba(0xffffff24) })
        });
        let mark = |s: &'static str, x: f32, y: f32| {
            div()
                .absolute()
                .left(px(d / 2. + x * d - 12.))
                .top(px(d / 2. + y * d - 10.))
                .w(px(24.))
                .h(px(20.))
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(rgb(0xb4b5bb))
                .child(s)
        };
        let (h1, h2, glow) = if playing { (shade(accent, 0.45), shade(accent, -0.10), 0xaa) } else { (0x4a4b51, 0x2c2d31, 0x00) };
        div()
            .id("wheel")
            .relative()
            .size(px(d))
            .flex_none()
            .rounded_full()
            .cursor_pointer()
            .bg(grad(165., 0x33343a, 0x17181b))
            .border_1()
            .border_color(rgba(0x00000099))
            .shadow(vec![shadow(0x00000077, 1., 3., false), shadow(0xffffff2e, 1., 1., true)])
            .child(canvas(move |r, _, _| b.set(r), |_, _, _, _| {}).absolute().size_full())
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| this.wheel_down(e, cx)))
            .children(lights)
            .child(mark("≡", 0., -0.295))
            .child(mark("⏮", -0.295, 0.))
            .child(mark("⏭", 0.295, 0.))
            .child(mark(if playing { "⏸" } else { "▶" }, 0., 0.295))
            .child(
                div()
                    .id("hub")
                    .absolute()
                    .left(px((d - hub) / 2.))
                    .top(px((d - hub) / 2.))
                    .size(px(hub))
                    .rounded_full()
                    .bg(grad(170., h1, h2))
                    .shadow(vec![shadow((accent << 8) | glow, 0., 16., false), shadow(0x00000088, 0., 2., false)])
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| this.select(cx))),
            )
            .into_any_element()
    }
}

impl Render for Island {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // a fast mouse can leave without its element hearing about it; the window always knows
        if self.hover && !window.is_window_hovered() && self.turn.is_none() {
            self.hover = false;
            self.tuck_later(cx);
        }
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        let target = if self.out { 0. } else if self.hover { 0.86 } else { 1. };
        self.slide.step(target, 13., dt);
        self.press.step(0., 22., dt);
        if (self.slide.x - target).abs() > 0.002 || self.slide.v.abs() > 0.01 || self.press.x > 0.01 {
            window.request_animation_frame();
        } else {
            self.slide = Spring { x: target, v: 0. };
        }

        let (body, metal, playing) = {
            let l = self.lamp.read(cx);
            let c = COLORS.iter().find(|c| c.0 == l.settings.pocket_color).map(|c| c.1).unwrap_or(COLORS[0].1);
            (body_of(l), if c == 0 { l.accent } else { c }, l.playing)
        };
        let ((w, h), _, wheel_d) = body.dims();
        let shift = self.place(window, w + MARGIN * 2.);
        let screen = self.screen(body, cx);
        let wheel = (wheel_d > 0.).then(|| self.wheel_view(wheel_d, playing, cx));
        let out = self.out;

        let case = div()
            .id("case")
            .relative()
            .w(px(w))
            .h(px(h))
            .flex_none()
            .rounded(px(if body == Body::Tile { 26. } else { 20. }))
            .overflow_hidden()
            // brushed metal: a broad sheen across the case, a bright top edge and a shaded lower one
            .bg(grad(112., shade(metal, 0.30), shade(metal, -0.20)))
            .border_1()
            .border_color(rgb(shade(metal, 0.42)))
            .shadow(vec![shadow(0x00000088, 6., 16., false)])
            .flex()
            .items_center()
            .justify_between()
            .p(px(11.))
            .when(body != Body::Stick, |d| d.flex_col())
            .child(screen)
            .when_some(wheel, |d, w| d.child(w))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| this.wheel_move(e, cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, cx| this.wheel_up(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, _| this.turn = None))
            .when(body == Body::Tile, |d| {
                // no wheel: click for play, scroll for volume, double-click for the next screen
                d.on_click(cx.listener(|this, e: &gpui::ClickEvent, _, cx| {
                    if screen_of(this.lamp.read(cx)) == Screen::Style || screen_of(this.lamp.read(cx)) == Screen::Queue {
                        if e.click_count() == 2 {
                            this.menu(cx);
                        }
                    } else if e.click_count() == 2 {
                        this.lamp.update(cx, |l, cx| l.toggle(cx)); // undo the first click's toggle
                        this.menu(cx);
                    } else {
                        this.select(cx);
                    }
                }))
            })
            .on_scroll_wheel(cx.listener(|this, e: &gpui::ScrollWheelEvent, _, cx| {
                let d = f32::from(e.delta.pixel_delta(px(20.)).y);
                if d != 0. {
                    let list = matches!(screen_of(this.lamp.read(cx)), Screen::Queue | Screen::Style);
                    this.notch(if (d > 0.) != list { 1 } else { -1 }, cx);
                }
            }))
            // tucked away: the whole thing is one big "come here" button
            .when(!out, |d| {
                d.child(div().id("pull").absolute().top_0().left_0().size_full().occlude().cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.out = true;
                    this.click_sound(cx);
                    cx.notify();
                })))
            });

        div()
            .id("pocket")
            .size_full()
            .overflow_hidden()
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                this.hover = *over;
                this.visit += 1;
                if !*over && this.out {
                    this.tuck_later(cx);
                }
                cx.notify();
            }))
            .child(div().pl(px(MARGIN + shift)).pt(px(MARGIN)).child(case))
    }
}
