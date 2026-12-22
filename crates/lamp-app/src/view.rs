//! lamp's frame, and the pages that are mostly lists.
//!
//! The layout borrows what each big player does best: your library always at hand down the side, a player that floats
//! over the page, rows with everything about a song on one line, moods to start from. The look is lamp's.

use crate::player::Sleep;
use crate::theme::a;
use crate::ui::*;
use crate::*;
use gpui::{AnyElement, FontWeight, StatefulInteractiveElement};
use lamp_core::Repeat;

/// Cover sizes, in pixels.
pub(crate) const BIG: u32 = 320;
pub(crate) const SMALL: u32 = 96;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Side {
    Queue,
    Sleep,
    Together,
    Styles,
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Knob {
    Seek,
    Volume,
}
/// The Ctrl K box.
pub(crate) struct Bar {
    pub sel: usize,
    pub found: Vec<Track>,
    pub asked: String,
}
/// A right-click menu for a song.
pub(crate) struct Menu {
    pub at: gpui::Point<Pixels>,
    pub track: Track,
    /// where it is in the queue, if that's where it was clicked
    pub queued: Option<usize>,
    /// which lamp playlist it was clicked in
    pub own: Option<String>,
    pub lists: bool,
}
/// Something the Ctrl K box can do.
#[derive(Clone)]
enum Do {
    Go(Page),
    Run(&'static str),
    Song(Track),
    Open(List),
    Search(String),
}
/// A queue row being dragged.
#[derive(Clone)]
struct Drag(usize, SharedString);
impl Render for Drag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().px(px(14.)).py(px(8.)).rounded(px(12.)).bg(rgba(theme::GLASS_DEEP)).border_1().border_color(rgba(theme::STROKE)).font_family(theme::SANS).text_size(px(13.)).text_color(rgb(theme::FG)).child(self.1.clone())
    }
}

pub(crate) fn clock(secs: f64) -> String {
    let s = secs.max(0.) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
fn long(ms: u64) -> String {
    let m = ms / 60000;
    if m >= 60 { format!("{} h {} min", m / 60, m % 60) } else { format!("{m} min") }
}
fn mark(s: Service) -> u32 {
    match s {
        Service::YouTubeMusic => 0xff5c5c,
        Service::Spotify => 0x4fdc84,
        Service::AppleMusic => 0xff7a9c,
    }
}

impl Lamp {
    // ---------- small shared pieces ----------

    pub(crate) fn art(&mut self, url: Option<&String>, s: f32, r: f32, cx: &mut Context<Self>) -> gpui::Div {
        let px_ = if s <= 60. { SMALL } else { BIG };
        let img_ = self.cover(url, px_, cx);
        div().size(px(s)).flex_none().rounded(px(r)).overflow_hidden().bg(rgba(0xffffff12)).map(|d| match img_ {
            Some(i) => d.child(img(i).size_full().rounded(px(r))),
            None => d.flex().items_center().justify_center().child(icon("lamp", s * 0.42).text_color(rgba(0xffffff26))),
        })
    }

    pub(crate) fn own_as_lists(&self) -> Vec<List> {
        self.own
            .iter()
            .map(|o| List { p: PlaylistSummary { id: o.id.clone(), name: o.name.clone(), artwork: o.tracks.first().and_then(|t| t.artwork.clone()), track_count: Some(o.tracks.len() as u64) }, from: From::Own })
            .collect()
    }

    fn scroller(&self, key: &'static str, count: usize) -> gpui::ListState {
        let mut m = self.lists_state.borrow_mut();
        let e = m.entry(key).or_insert_with(|| (gpui::ListState::new(count, gpui::ListAlignment::Top, px(700.)), count));
        if e.1 != count {
            e.0.reset(count);
            e.1 = count;
        }
        e.0.clone()
    }

    /// One song, on one line. The caller adds what a click does.
    pub(crate) fn row(&mut self, id: impl Into<gpui::ElementId>, n: Option<usize>, t: &Track, album: bool, own: Option<String>, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let on = self.queue.current().is_some_and(|c| c.id == t.id && c.service == t.service);
        let accent = self.accent;
        let playing = self.playing;
        let cover = self.art(t.artwork.as_ref(), 42., 8., cx);
        let mixed = self.settings.mixed;
        let t2 = t.clone();
        let (t3, own2) = (t.clone(), own.clone());
        div()
            .id(id)
            .group("row")
            .h(px(56.))
            .w_full()
            .flex()
            .items_center()
            .gap(px(13.))
            .px(px(10.))
            .rounded(px(14.))
            .cursor_pointer()
            .when(on, |d| d.bg(rgba(a(accent, 0.13))))
            .hover(|s| s.bg(rgba(theme::HOVER)))
            .active(|s| s.bg(rgba(theme::PRESSED)))
            .when_some(n, |d, n| {
                d.child(div().w(px(26.)).flex_none().flex().justify_center().text_size(px(13.)).text_color(rgb(if on { accent } else { theme::DIM })).child(if on {
                    icon(if playing { "volume" } else { "pause" }, 15.).text_color(rgb(accent)).into_any_element()
                } else {
                    div().child(format!("{}", n + 1)).into_any_element()
                }))
            })
            .child(cover)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(div().truncate().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(rgb(if on { accent } else { theme::FG })).child(t.title.clone()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .min_w_0()
                            .when(mixed, |d| d.child(div().w(px(3.)).h(px(10.)).flex_none().rounded(px(2.)).bg(rgb(mark(t.service)))))
                            .child(muted(12.5).truncate().child(t.artist_line())),
                    ),
            )
            .when(album, |d| d.child(muted(12.5).w(relative(0.28)).flex_none().truncate().child(t.album.clone().unwrap_or_default())))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .opacity(0.)
                    .group_hover("row", |s| s.opacity(1.))
                    .child(round("nx", "next-up", 30., None, "Play next").on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.queue.play_next(t2.clone());
                        this.toast("up next", cx);
                    })))
                    .child(round("mr", "more", 30., None, "More").on_click(cx.listener(move |this, e: &gpui::ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.menu = Some(Menu { at: e.position(), track: t3.clone(), queued: None, own: own2.clone(), lists: false });
                        cx.notify();
                    }))),
            )
            .child(div().w(px(44.)).flex_none().text_right().text_size(px(12.5)).text_color(rgb(theme::DIM)).child(t.duration_ms.map(|ms| clock(ms as f64 / 1000.)).unwrap_or_default()))
            .on_mouse_down(MouseButton::Right, {
                let t = t.clone();
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.menu = Some(Menu { at: e.position, track: t.clone(), queued: None, own: own.clone(), lists: false });
                    cx.notify();
                })
            })
    }

    // ---------- the frame ----------

    fn top(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let lit = self.playing;
        let accent = self.accent;
        let win = |id: &'static str, name: &'static str, area: WindowControlArea, hover: u32| {
            div()
                .id(id)
                .w(px(44.))
                .h(px(34.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(10.))
                .hover(move |s| s.bg(rgba(hover)))
                .window_control_area(area)
                .child(icon(name, 15.).text_color(rgb(theme::MUTED)))
        };
        let can_back = !self.back.is_empty();
        div()
            .h(px(58.))
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .pl(px(20.))
            .pr(px(10.))
            .gap(px(12.))
            .child(
                div()
                    .h_full()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .relative()
                            .size(px(34.))
                            // the lamp in the logo is on while music plays
                            .when(lit, |d| d.child(div().absolute().left(px(7.)).top(px(5.)).size(px(18.)).rounded_full().bg(rgba(a(accent, 0.35))).shadow(vec![shadow(a(accent, 0.75), 0., 24., 3.)])))
                            .child(icon("lamp", 34.).absolute().text_color(rgb(if lit { theme::mix(theme::FG, accent, 0.18) } else { theme::FG }))),
                    )
                    .child(hand(29.).child("lamp"))
                    .child(hand(14.).text_color(rgb(theme::MUTED)).pt(px(9.)).child("by midnite")),
            )
            .child(div().w(px(24.)).h_full().window_control_area(WindowControlArea::Drag))
            .child(round("back", "left", 32., Some(if can_back { theme::FG } else { 0x57536a }), "Back").on_click(cx.listener(|this, _, _, cx| this.go_back(cx))))
            .child(
                div()
                    .id("open-bar")
                    .h(px(38.))
                    .w(px(400.))
                    .flex_shrink(1.)
                    .min_w(px(160.))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(14.))
                    .bg(rgba(0xffffff12))
                    .border_1()
                    .border_color(rgba(theme::LINE))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(0xffffff1c)))
                    .on_click(cx.listener(|this, _, window, cx| this.open_bar(window, cx)))
                    .child(icon("search", 16.).text_color(rgb(theme::MUTED)))
                    .child(muted(13.5).flex_1().min_w_0().truncate().child("search, or tell lamp what to do"))
                    .child(div().px(px(6.)).py(px(1.)).rounded(px(6.)).border_1().border_color(rgba(theme::LINE)).text_size(px(11.)).text_color(rgb(theme::DIM)).child(if cfg!(target_os = "macos") { "⌘ K" } else { "Ctrl K" })),
            )
            .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag))
            .child(
                button("room", match &self.room {
                    Some(r) if r.people.is_empty() => "room open".to_string(),
                    Some(r) => format!("with {}", r.people.join(", ")),
                    None => "together".into(),
                })
                .when(self.room.is_some(), |d| d.border_color(rgb(accent)))
                .on_click(cx.listener(|this, _, _, cx| this.flip_side(Side::Together, cx))),
            )
            .child(round("pocket", "pocket", 36., self.island.is_some().then_some(accent), "Pocket player").on_click(cx.listener(|this, _, _, cx| this.toggle_island(cx))))
            .child(round("set", "settings", 36., (self.page == Page::Settings).then_some(accent), "Settings").on_click(cx.listener(|this, _, _, cx| this.go(Page::Settings, cx))))
            .child(div().flex().flex_none().child(win("min", "min", WindowControlArea::Min, theme::HOVER)).child(win("max", "max", WindowControlArea::Max, theme::HOVER)).child(win("close", "x", WindowControlArea::Close, 0xe8112399)))
    }

    pub(crate) fn flip_side(&mut self, s: Side, cx: &mut Context<Self>) {
        self.side = if self.side == Some(s) { None } else { Some(s) };
        cx.notify();
    }

    fn rail(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let small = self.settings.rail_small;
        let accent = self.accent;
        let here = self.page;
        let nav = |id: &'static str, name: &'static str, p: Page, label: &'static str, cx: &mut Context<Self>| {
            let on = here == p;
            div()
                .id(id)
                .h(px(40.))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(13.))
                .px(px(12.))
                .when(small, |d| d.justify_center().px(px(0.)).tooltip(tip(label)))
                .rounded(px(13.))
                .cursor_pointer()
                .text_size(px(14.))
                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                .text_color(rgb(if on { theme::FG } else { theme::MUTED }))
                .when(on, |d| d.bg(rgba(0xffffff1f)).shadow(vec![inner(0xffffff1c, 1., 0.)]))
                .hover(|s| s.bg(rgba(theme::HOVER)).text_color(rgb(theme::FG)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.go(p, cx);
                    if p == Page::Search {
                        this.f.search.clone().update(cx, |i, cx| i.focus(window, cx));
                    }
                }))
                .child(icon(name, 19.).text_color(rgb(if on { accent } else { theme::MUTED })))
                .when(!small, |d| d.child(label))
        };
        let mut lists = self.own_as_lists();
        lists.extend(self.lists.iter().cloned());
        let open = self.open.as_ref().filter(|_| here == Page::Playlist).map(|o| o.list.clone());
        let n = lists.len();
        glass()
            .w(px(if small { 68. } else { 236. }))
            .h_full()
            .flex_none()
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(nav("home", "home", Page::Home, "Home", cx))
            .child(nav("search", "search", Page::Search, "Search", cx))
            .child(nav("now", "beside", Page::Now, "Now playing", cx))
            .child(nav("records", "records", Page::Records, "Records", cx))
            .child(nav("stats", "chart", Page::Stats, "Your lamp", cx))
            .child(div().h(px(1.)).mx(px(8.)).my(px(8.)).flex_none().bg(rgba(theme::LINE)))
            .child(nav("library", "heart", Page::Library, "Liked songs", cx))
            .when(!small, |d| {
                d.child(
                    div().flex().items_center().justify_between().pl(px(12.)).pr(px(4.)).pt(px(8.)).pb(px(2.)).child(hand(19.).child("your playlists")).child(round("new-list", "plus", 28., None, "New playlist").on_click(cx.listener(
                        |this, _, _, cx| {
                            let n = this.own.len() + 1;
                            this.own.push(store::OwnList { id: format!("lamp-{:x}", together::now_ms()), name: format!("mixtape {n}"), tracks: vec![] });
                            this.save_own();
                            if let Some(l) = this.own_as_lists().pop() {
                                this.open_list(l, cx);
                            }
                        },
                    ))),
                )
            })
            .child(
                gpui::uniform_list(
                    "rail-lists",
                    n,
                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|i| {
                                let l = lists[i].clone();
                                let on = open.as_ref() == Some(&l);
                                let cover = this.art(l.p.artwork.as_ref(), 38., 8., cx);
                                let sub = match (l.from, l.p.track_count) {
                                    (From::Own, Some(n)) => format!("in lamp · {n}"),
                                    (From::On(s), Some(n)) => format!("{} · {n}", s.name()),
                                    (From::On(s), None) => s.name().into(),
                                    (From::Own, None) => "in lamp".into(),
                                };
                                let name = l.p.name.clone();
                                div()
                                    .id(("rl", i))
                                    .w_full()
                                    .h(px(50.))
                                    .px(px(if small { 5. } else { 8. }))
                                    .flex()
                                    .items_center()
                                    .gap(px(11.))
                                    .rounded(px(12.))
                                    .cursor_pointer()
                                    .when(on, |d| d.bg(rgba(0xffffff1f)))
                                    .hover(|s| s.bg(rgba(theme::HOVER)))
                                    .when(small, |d| d.tooltip(tip(name.clone())))
                                    .on_click(cx.listener(move |this, _, _, cx| this.open_list(l.clone(), cx)))
                                    .child(cover)
                                    .when(!small, |d| d.child(div().flex_1().min_w_0().child(div().truncate().text_size(px(13.)).child(name)).child(muted(11.5).truncate().child(sub))))
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .flex_1()
                .min_h_0(),
            )
            .child(div().h(px(1.)).mx(px(8.)).my(px(6.)).flex_none().bg(rgba(theme::LINE)))
            .child(div().flex().flex_none().items_center().when(small, |d| d.flex_col().gap(px(4.))).child(self.account_chip(small, cx)).child(round("rail-size", "side", 30., None, if small { "Wider" } else { "Narrower" }).on_click(cx.listener(|this, _, _, cx| {
                this.settings.rail_small = !this.settings.rail_small;
                this.settings.save();
                cx.notify();
            }))))
            .into_any_element()
    }

    /// The floating player.
    fn dock(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let accent = self.accent;
        let t = self.queue.current().cloned();
        let pos = match (self.dragging, self.seek_hover) {
            (Some(Knob::Seek), Some(f)) => f * self.dur,
            _ => self.clock(),
        };
        let frac = if self.dur > 0. { (pos / self.dur).clamp(0., 1.) } else { 0. };
        let (seek_b, vol_b) = (self.seek_bounds.clone(), self.vol_bounds.clone());
        let cover = self.art(t.as_ref().and_then(|t| t.artwork.as_ref()), 50., 11., cx);
        let slider = |frac: f64, group: &'static str, c: u32| {
            div()
                .w_full()
                .h(px(4.))
                .rounded_full()
                .bg(rgba(0xffffff2b))
                .relative()
                .group_hover(group, |s| s.h(px(6.)))
                .child(div().h_full().w(relative(frac as f32)).rounded_full().bg(rgb(c)))
                .child(div().absolute().top(px(-3.5)).left(relative(frac as f32)).ml(px(-6.)).size(px(12.)).rounded_full().bg(rgb(0xffffff)).shadow(vec![shadow(0x00000070, 1., 5., 0.)]).opacity(0.).group_hover(group, |s| s.opacity(1.)))
        };
        let hover = self.seek_hover.filter(|_| self.dur > 0.);
        let seek = div()
            .id("seek")
            .group("seek")
            .relative()
            .flex_1()
            .h(px(18.))
            .flex()
            .items_center()
            .cursor_pointer()
            .child(canvas(move |b, _, _| seek_b.set(b), |_, _, _, _| {}).absolute().size_full())
            .child(slider(frac, "seek", theme::FG))
            .when_some(hover, |d, f| {
                d.child(div().absolute().bottom(px(20.)).left(relative(f as f32)).ml(px(-22.)).w(px(44.)).py(px(2.)).rounded(px(8.)).bg(rgba(theme::GLASS_DEEP)).border_1().border_color(rgba(theme::STROKE)).text_size(px(11.)).text_center().child(view::clock(f * self.dur)))
            })
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                this.seek_hover = Some(along(this.seek_bounds.get(), e.position));
                cx.notify();
            }))
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                if !*over && this.dragging != Some(Knob::Seek) {
                    this.seek_hover = None;
                    cx.notify();
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| {
                this.dragging = Some(Knob::Seek);
                this.seek_hover = Some(along(this.seek_bounds.get(), e.position));
                cx.notify();
            }));
        let vol = div()
            .id("vol")
            .group("vol")
            .relative()
            .w(px(96.))
            .h(px(18.))
            .flex()
            .items_center()
            .cursor_pointer()
            .child(canvas(move |b, _, _| vol_b.set(b), |_, _, _, _| {}).absolute().size_full())
            .child(slider(self.volume, "vol", theme::FG))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| {
                this.dragging = Some(Knob::Volume);
                this.set_volume(along(this.vol_bounds.get(), e.position));
                cx.notify();
            }));
        let vicon = if self.volume <= 0.001 { "mute" } else if self.volume < 0.5 { "volume1" } else { "volume" };
        let sleep = match self.sleep {
            Sleep::At(t) => Some(format!("{}m", (t.saturating_duration_since(Instant::now()).as_secs() + 59) / 60)),
            Sleep::EndOfSong => Some("song".into()),
            Sleep::Off => None,
        };
        let (title, sub) = match &t {
            Some(t) if self.loading => (t.title.clone(), format!("{} · loading\u{2026}", t.artist_line())),
            Some(t) => (t.title.clone(), self.player_error.clone().unwrap_or_else(|| t.artist_line())),
            None => ("the lamp is off".into(), "pick a song to switch it on".into()),
        };
        let bad = self.player_error.is_some() && t.is_some();
        let t2 = t.clone();
        div()
            .w_full()
            .flex_none()
            .px(px(16.))
            .pb(px(14.))
            .flex()
            .justify_center()
            .child(
                glass()
                    .w_full()
                    .max_w(px(1240.))
                    .h(px(82.))
                    .px(px(18.))
                    .flex()
                    .items_center()
                    .gap(px(18.))
                    .rounded(px(26.))
                    .on_scroll(cx.listener(|this, e: &gpui::ScrollEvent, _, cx| {
                        let d = f32::from(e.delta.pixel_delta(px(20.)).y);
                        if d != 0. {
                            this.set_volume(this.volume + d.signum() as f64 * 0.04);
                            cx.notify();
                        }
                    }))
                    .child(
                        div()
                            .id("np")
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(13.))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| if this.page == Page::Now { this.go_back(cx) } else { this.go(Page::Now, cx) }))
                            .when_some(t2, |d, t| {
                                d.on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                                    this.menu = Some(Menu { at: e.position, track: t.clone(), queued: None, own: None, lists: false });
                                    cx.notify();
                                }))
                            })
                            .child(cover.shadow(vec![shadow(a(if self.playing { accent } else { 0 }, 0.45), 4., 20., -4.)]))
                            .child(
                                div().min_w_0().flex_1().child(div().truncate().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(title)).child(muted(12.5).truncate().when(bad, |d| d.text_color(rgb(theme::BAD))).child(sub)),
                            ),
                    )
                    .child(
                        div()
                            .w(relative(0.40))
                            .flex_none()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(1.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(round("shuf", "shuffle", 34., Some(if self.shuffled { accent } else { theme::DIM }), "Shuffle").on_click(cx.listener(|this, _, _, cx| this.toggle_shuffle(cx))))
                                    .child(round("prev", "prev", 36., None, "Previous").on_click(cx.listener(|this, _, _, cx| this.previous(cx))))
                                    .child(
                                        div()
                                            .id("play")
                                            .size(px(44.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .rounded_full()
                                            .bg(rgb(0xffffff))
                                            .cursor_pointer()
                                            .shadow(vec![shadow(if self.playing { a(accent, 0.55) } else { 0x00000080 }, 3., 18., -3.)])
                                            .hover(|s| s.bg(rgb(theme::FG)))
                                            .active(|s| s.opacity(0.8))
                                            .on_click(cx.listener(|this, _, _, cx| this.toggle(cx)))
                                            .child(icon(if self.playing { "pause" } else { "play" }, 23.).text_color(rgb(theme::INK))),
                                    )
                                    .child(round("next", "next", 36., None, "Next").on_click(cx.listener(|this, _, _, cx| this.next(false, cx))))
                                    .child(
                                        round("rep", if self.queue.repeat == Repeat::One { "repeat1" } else { "repeat" }, 34., Some(if self.queue.repeat == Repeat::Off { theme::DIM } else { accent }), "Repeat")
                                            .on_click(cx.listener(|this, _, _, cx| this.cycle_repeat(cx))),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .text_size(px(11.))
                                    .text_color(rgb(theme::MUTED))
                                    .child(div().w(px(40.)).text_right().child(view::clock(pos)))
                                    .child(seek)
                                    .child(div().w(px(40.)).child(view::clock(self.dur))),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(2.))
                            .child(round("words", "words", 34., Some(if self.page == Page::Now { accent } else { theme::FG }), "Lyrics").on_click(cx.listener(|this, _, _, cx| {
                                if this.page == Page::Now {
                                    this.go_back(cx)
                                } else {
                                    this.go(Page::Now, cx)
                                }
                            })))
                            .child(round("queue", "queue", 34., Some(if self.side == Some(Side::Queue) { accent } else { theme::FG }), "Up next").on_click(cx.listener(|this, _, _, cx| this.flip_side(Side::Queue, cx))))
                            .child(
                                div().relative().child(round("sleep", "moon", 34., Some(if sleep.is_some() { accent } else { theme::FG }), "Sleep timer").on_click(cx.listener(|this, _, _, cx| this.flip_side(Side::Sleep, cx)))).when_some(sleep, |d, s| {
                                    d.child(div().absolute().bottom(px(-3.)).w_full().text_center().text_size(px(9.5)).text_color(rgb(accent)).child(s))
                                }),
                            )
                            .child(round("mute", vicon, 34., None, "Mute").on_click(cx.listener(|this, _, _, cx| this.toggle_mute(cx))))
                            .child(vol),
                    ),
            )
            .into_any_element()
    }

    // ---------- the drawer on the right ----------

    fn drawer(&mut self, s: Side, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let accent = self.accent;
        let title = match s {
            Side::Queue => "up next",
            Side::Sleep => "sleep timer",
            Side::Together => "listen together",
            Side::Styles => "how it looks",
        };
        let head = div().flex().flex_none().items_center().justify_between().child(hand(27.).child(title)).child(round("side-x", "x", 30., None, "Close").on_click(cx.listener(|this, _, _, cx| {
            this.side = None;
            cx.notify();
        })));
        let panel = glass().w(px(332.)).h_full().flex_none().p(px(18.)).flex().flex_col().gap(px(14.)).child(head);
        let panel = match s {
            Side::Queue => self.queue_side(panel, cx),
            Side::Sleep => {
                let on = |x: &str, me: &Self| match me.sleep {
                    Sleep::Off => x == "off",
                    Sleep::EndOfSong => x == "end of song",
                    Sleep::At(_) => false,
                };
                panel
                    .child(muted(13.).child("The music fades out over the last ten seconds, then the lamp goes out."))
                    .child(
                        div().flex().flex_wrap().gap(px(8.)).children([("off", 0u64), ("15 min", 15), ("30 min", 30), ("45 min", 45), ("1 hour", 60), ("2 hours", 120), ("end of song", 0)].map(|(l, m)| {
                            tag(l, l, on(l, self), accent).on_click(cx.listener(move |this, _, _, cx| {
                                let s = match (l, m) {
                                    ("off", _) => Sleep::Off,
                                    ("end of song", _) => Sleep::EndOfSong,
                                    (_, m) => Sleep::At(Instant::now() + Duration::from_secs(m * 60)),
                                };
                                this.set_sleep(s, cx);
                            }))
                        })),
                    )
                    .when_some(if let Sleep::At(t) = self.sleep { Some(t) } else { None }, |d, t| {
                        d.child(div().pt(px(10.)).flex().flex_col().items_center().child(hand(64.).text_color(rgb(accent)).child(view::clock(t.saturating_duration_since(Instant::now()).as_secs_f64()))).child(muted(12.).child("until lights out")))
                    })
            }
            Side::Together => match &self.room {
                Some(r) => {
                    let code = r.code.clone();
                    panel
                        .child(muted(13.).child(if r.hosting { "Friends who type this code hear what you play, in step with you." } else { "You're hearing what the host plays. Your own controls still work, but the host's next song takes over." }))
                        .when(r.hosting, |d| {
                            let c = code.clone();
                            d.child(div().p(px(14.)).rounded(px(14.)).bg(rgba(0x00000040)).border_1().border_dashed().border_color(rgba(theme::STROKE)).text_center().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(code)).child(button("copy-code", "copy the code").on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(c.clone()));
                                this.toast("copied", cx);
                            })))
                        })
                        .child(hand(20.).child("here now"))
                        .children(if r.people.is_empty() { vec![muted(13.).child("just you, so far").into_any_element()] } else { r.people.iter().map(|p| div().text_size(px(14.)).child(p.clone()).into_any_element()).collect() })
                        .child(button("leave", "leave the room").on_click(cx.listener(|this, _, _, cx| this.leave_room(cx))))
                }
                None => {
                    let name = self.boxed(&self.f.name.clone(), window, cx);
                    let code = self.boxed(&self.f.code.clone(), window, cx);
                    panel
                        .child(muted(13.).child("Hear the same song at the same moment. Everyone plays it from their own service, so nobody needs the same one as you."))
                        .child(hand(20.).child("your name"))
                        .child(name)
                        .child(solid("host", Some("people"), "open a room").on_click(cx.listener(|this, _, _, cx| this.start_room(None, cx))))
                        .child(hand(20.).pt(px(6.)).child("or join a friend"))
                        .child(code)
                        .child(button("join", "join").on_click(cx.listener(|this, _, _, cx| this.join_typed(cx))))
                        .child(div().flex_1())
                        .child(muted(11.5).child("Messages pass through ntfy.sh, a public relay, locked with a key that only the room code holds. Set your own relay in Settings."))
                }
            },
            Side::Styles => {
                let me = cx.entity();
                let me2 = me.clone();
                let covers: Vec<(&'static str, &'static str)> = lamp_shelf::flow::STYLES.iter().map(|s| (s.1, s.1)).collect();
                panel
                    .child(hand(20.).child("the covers"))
                    .child(div().flex().child(segments("cv", &covers, &self.settings.cover_style, move |k, _, cx| {
                        me.update(cx, |this, cx| {
                            this.settings.cover_style = k.into();
                            this.settings.save();
                            cx.notify();
                        })
                    })))
                    .child(hand(20.).child("the words"))
                    .child(div().id("wstyles").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap(px(8.)).children(stage::WORDS.map(|(name, font, sz, note)| {
                        let on = self.settings.lyric_style == name;
                        let me = me2.clone();
                        div()
                            .id(name)
                            .flex_none()
                            .p(px(12.))
                            .rounded(px(15.))
                            .bg(rgba(0x00000048))
                            .border_1()
                            .border_color(if on { rgb(accent) } else { rgba(theme::LINE) })
                            .cursor_pointer()
                            .hover(|s| s.border_color(rgba(theme::STROKE)))
                            .on_click(move |_, _, cx| {
                                me.update(cx, |this, cx| {
                                    this.settings.lyric_style = name.into();
                                    this.settings.save();
                                    cx.notify();
                                })
                            })
                            .child(
                                div()
                                    .h(px(40.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .font_family(font)
                                    .text_size(px(sz * 0.62))
                                    .when(name == "rise", |d| d.font_weight(FontWeight::BOLD))
                                    .when(name == "karaoke", |d| d.font_weight(FontWeight::EXTRA_BOLD).text_color(rgb(accent)))
                                    .when(name == "cinema", |d| d.italic())
                                    .when(name == "neon", |d| d.text_color(rgb(theme::mix(accent, 0xffffff, 0.6))))
                                    .child(if matches!(name, "poster" | "echo") { "SING IT BACK TO ME" } else { "sing it back to me" }),
                            )
                            .child(div().flex().justify_between().child(div().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child(name)).child(muted(11.5).child(note)))
                    })))
            }
        };
        arrive(title, panel)
    }

    fn queue_side(&mut self, panel: gpui::Div, cx: &mut Context<Self>) -> gpui::Div {
        let cur = self.queue.current_index().unwrap_or(0);
        let n = self.queue.len().saturating_sub(cur);
        if n == 0 {
            return panel.child(muted(13.5).child("Nothing here yet. Play something, or right-click any song to line it up."));
        }
        let endless = self.settings.endless;
        let accent = self.accent;
        panel
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(10.))
                    .child(switch("endless", endless, accent).on_click(cx.listener(|this, _, _, cx| {
                        this.settings.endless = !this.settings.endless;
                        this.settings.save();
                        if this.settings.endless {
                            this.fetch_mix(cx);
                        }
                        cx.notify();
                    })))
                    .child(muted(12.5).flex_1().min_w_0().child("keep going with songs like these"))
                    .child(button("clear-q", "clear").h(px(28.)).on_click(cx.listener(|this, _, _, cx| {
                        this.queue.clear_upcoming();
                        cx.notify();
                    }))),
            )
            .child(
                gpui::uniform_list(
                    "queue",
                    n,
                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                        range
                            .filter_map(|k| {
                                let i = cur + k;
                                let t = this.queue.tracks().get(i)?.clone();
                                let on = k == 0;
                                let cover = this.art(t.artwork.as_ref(), 38., 8., cx);
                                let (drag, t2) = (Drag(i, t.title.clone().into()), t.clone());
                                Some(
                                    div()
                                        .id(("q", i))
                                        .group("qrow")
                                        .w_full()
                                        .h(px(52.))
                                        .px(px(6.))
                                        .flex()
                                        .items_center()
                                        .gap(px(10.))
                                        .rounded(px(12.))
                                        .cursor_pointer()
                                        .when(on, |d| d.bg(rgba(a(accent, 0.15))))
                                        .hover(|s| s.bg(rgba(theme::HOVER)))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if this.queue.current_index() == Some(i) {
                                                this.toggle(cx);
                                            } else {
                                                this.queue.jump(i);
                                                this.start_current(cx);
                                            }
                                        }))
                                        .on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                                            this.menu = Some(Menu { at: e.position, track: t2.clone(), queued: Some(i), own: None, lists: false });
                                            cx.notify();
                                        }))
                                        .when(!on, |d| d.on_drag(drag, |d, _, _, cx| cx.new(|_| d.clone())))
                                        .drag_over::<Drag>(move |s, _, _, _| s.border_t_2().border_color(rgb(accent)))
                                        .on_drop(cx.listener(move |this, d: &Drag, _, cx| {
                                            // dropping on the song playing now means "right after it"
                                            let to = if Some(i) == this.queue.current_index() { i + 1 } else if d.0 < i { i - 1 } else { i };
                                            this.queue.move_to(d.0, to.min(this.queue.len() - 1));
                                            cx.notify();
                                        }))
                                        .child(cover)
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .child(div().truncate().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(rgb(if on { accent } else { theme::FG })).child(t.title.clone()))
                                                .child(muted(11.5).truncate().child(t.artist_line())),
                                        )
                                        .when(!on, |d| {
                                            d.child(div().opacity(0.).group_hover("qrow", |s| s.opacity(1.)).child(round("qx", "x", 26., Some(theme::MUTED), "Remove").on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.queue.remove(i);
                                                cx.notify();
                                            }))))
                                        }),
                                )
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .flex_1()
                .min_h_0(),
            )
    }

    pub(crate) fn join_typed(&mut self, cx: &mut Context<Self>) {
        let c = self.f.code.read(cx).text().to_string();
        match together::clean(&c) {
            Some(_) => self.start_room(Some(c), cx),
            None => self.toast("a room code is 20 letters and numbers, like abcde-fghjk-mnpqr-stuvw", cx),
        }
    }

    // ---------- text boxes ----------

    pub(crate) fn wire_fields(f: &Fields, cx: &mut Context<Self>) {
        use input::InputEvent as E;
        let on = |i: &Entity<input::TextInput>, cx: &mut Context<Self>, go: fn(&mut Self, &E, &mut Context<Self>)| {
            cx.subscribe(i, move |this, _, e: &E, cx| go(this, e, cx)).detach();
        };
        on(&f.search, cx, |this, e, cx| {
            if let E::Submit = e {
                let q = this.f.search.read(cx).text().to_string();
                this.search(q, cx);
            }
        });
        on(&f.filter, cx, |_, e, cx| {
            if let E::Changed = e {
                cx.notify();
            }
        });
        on(&f.bar, cx, |this, e, cx| match e {
            E::Changed => this.bar_changed(cx),
            E::Submit => this.bar_run(None, cx),
            E::Cancel if this.menu.is_some() => this.menu = None,
            E::Cancel => {
                this.bar = None;
                cx.notify();
            }
            E::Up | E::Down => {
                let n = this.bar_items(cx).len();
                if let Some(b) = &mut this.bar {
                    b.sel = if matches!(e, E::Up) { (b.sel + n.max(1) - 1) % n.max(1) } else { (b.sel + 1) % n.max(1) };
                    cx.notify();
                }
            }
        });
        on(&f.am_token, cx, |this, e, cx| if let E::Submit = e { this.save_apple_token(cx) });
        on(&f.code, cx, |this, e, cx| if let E::Submit = e { this.join_typed(cx) });
        on(&f.dc_id, cx, |this, e, cx| if let E::Changed | E::Submit = e { this.save_discord(cx) });
        on(&f.hue_ip, cx, |this, e, cx| if let E::Submit = e { this.pair_hue(cx) });
        on(&f.name, cx, |this, e, cx| {
            if let (E::Submit, Some(connect::Connect::Pick)) = (e, this.connect) {
                return this.close_connect(cx);
            }
            this.settings.name = this.f.name.read(cx).text().to_string();
            this.save_soon = true;
        });
        on(&f.relay, cx, |this, _, cx| {
            this.settings.relay = this.f.relay.read(cx).text().to_string();
            this.save_soon = true;
        });
        on(&f.list_name, cx, |this, e, cx| {
            if let E::Changed | E::Submit = e {
                let name = this.f.list_name.read(cx).text().trim().to_string();
                let id = this.open.as_ref().filter(|o| o.list.from == From::Own).map(|o| o.list.p.id.clone());
                if let (Some(id), false) = (id, name.is_empty()) {
                    if let Some(o) = this.own.iter_mut().find(|o| o.id == id) {
                        o.name = name.clone();
                    }
                    if let Some(o) = &mut this.open {
                        o.list.p.name = name;
                    }
                    this.save_own();
                    cx.notify();
                }
            }
        });
    }

    pub(crate) fn boxed(&self, i: &Entity<input::TextInput>, window: &Window, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let on = i.read(cx).is_focused(window);
        let i2 = i.clone();
        div()
            .id(("box", i.entity_id()))
            .h(px(40.))
            .w_full()
            .px(px(14.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(13.))
            .bg(rgba(0x0000004d))
            .border_1()
            .border_color(if on { rgb(self.accent) } else { rgba(theme::STROKE) })
            .text_size(px(14.))
            .cursor_text()
            .on_click(move |_, window, cx| i2.update(cx, |i, cx| i.focus(window, cx)))
            .child(i.clone())
    }

    // ---------- Ctrl K ----------

    pub(crate) fn open_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.bar = Some(Bar { sel: 0, found: vec![], asked: String::new() });
        self.menu = None;
        self.f.bar.clone().update(cx, |i, cx| {
            i.set_text("", cx);
            i.focus(window, cx);
        });
        cx.notify();
    }

    fn bar_changed(&mut self, cx: &mut Context<Self>) {
        let q = self.f.bar.read(cx).text().trim().to_string();
        let Some(b) = &mut self.bar else { return };
        b.sel = 0;
        b.asked = q.clone();
        cx.notify();
        if q.chars().count() < 3 {
            b.found.clear();
            return;
        }
        // wait for a pause in the typing, then look for songs
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(320)).await;
            let Ok(Some(ask)) = this.update(cx, |this, _| (this.bar.as_ref().is_some_and(|b| b.asked == q)).then(|| this.ask_search(this.source, &q))) else { return };
            if let Ok(t) = ask.await {
                let _ = this.update(cx, |this, cx| {
                    if let Some(b) = this.bar.as_mut().filter(|b| b.asked == q) {
                        b.found = t.into_iter().take(6).collect();
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    fn bar_items(&self, cx: &App) -> Vec<(&'static str, String, String, Do)> {
        let raw = self.f.bar.read(cx).text().trim().to_string();
        let q = raw.to_lowercase();
        let all: [(&str, &str, Do); 25] = [
            ("home", "Home", Do::Go(Page::Home)),
            ("beside", "Now playing", Do::Go(Page::Now)),
            ("records", "Records", Do::Go(Page::Records)),
            ("heart", "Liked songs", Do::Go(Page::Library)),
            ("chart", "Your lamp (stats)", Do::Go(Page::Stats)),
            ("settings", "Settings", Do::Go(Page::Settings)),
            ("play", "Play or pause", Do::Run("toggle")),
            ("next", "Next song", Do::Run("next")),
            ("prev", "Previous song", Do::Run("prev")),
            ("shuffle", "Shuffle", Do::Run("shuffle")),
            ("repeat", "Repeat", Do::Run("repeat")),
            ("radio", "Start a mix from this song", Do::Run("mix")),
            ("queue", "Up next (queue)", Do::Run("queue")),
            ("moon", "Sleep in 30 minutes", Do::Run("sleep30")),
            ("moon", "Sleep at the end of this song", Do::Run("sleepend")),
            ("moon", "Sleep timer off", Do::Run("sleepoff")),
            ("pocket", "Pocket player", Do::Run("pocket")),
            ("people", "Listen together", Do::Run("room")),
            ("words", "Lyric and cover styles", Do::Run("styles")),
            ("mute", "Mute", Do::Run("mute")),
            ("heart", "Shuffle my liked songs", Do::Run("liked")),
            ("bulb", "Light around the edge", Do::Run("edge")),
            ("people", "Sign in or connect a service", Do::Run("connect")),
            ("keys", "Keyboard shortcuts", Do::Run("keys")),
            ("full", "Full screen", Do::Run("full")),
        ];
        let mut out: Vec<(&'static str, String, String, Do)> = Vec::new();
        let hit = |s: &str| q.split_whitespace().all(|w| s.to_lowercase().contains(w));
        if let Some(b) = &self.bar {
            out.extend(b.found.iter().map(|t| ("play", t.title.clone(), t.artist_line(), Do::Song(t.clone()))));
        }
        if !q.is_empty() {
            let mut l = self.own_as_lists();
            l.extend(self.lists.iter().cloned());
            out.extend(l.into_iter().filter(|l| hit(&l.p.name)).take(4).map(|l| ("library", l.p.name.clone(), "playlist".into(), Do::Open(l))));
        }
        let acts = all.into_iter().filter(|x| q.is_empty() || hit(x.1)).map(|(i, l, d)| {
            let i: &'static str = i;
            (i, l.to_string(), String::new(), d)
        });
        if q.is_empty() {
            out.extend(acts.take(9));
        } else {
            // an exact-looking command beats songs that happen to contain the word
            let acts: Vec<_> = acts.take(6).collect();
            let first = acts.iter().any(|x| x.1.to_lowercase().starts_with(&q));
            if first { out.splice(0..0, acts); } else { out.extend(acts); }
            out.push(("search", format!("Search for \u{201c}{raw}\u{201d}"), self.source.name().into(), Do::Search(raw)));
        }
        out
    }

    fn bar_run(&mut self, i: Option<usize>, cx: &mut Context<Self>) {
        let items = self.bar_items(cx);
        let i = i.unwrap_or(self.bar.as_ref().map(|b| b.sel).unwrap_or(0));
        let Some((.., d)) = items.into_iter().nth(i) else { return };
        self.bar = None;
        match d {
            Do::Go(p) => self.go(p, cx),
            Do::Song(t) => self.play_one(t, cx),
            Do::Open(l) => self.open_list(l, cx),
            Do::Search(q) => {
                self.f.search.clone().update(cx, |s, cx| s.set_text(&q, cx));
                self.search(q, cx);
            }
            Do::Run(r) => self.run_action(r, cx),
        }
        cx.notify();
    }

    fn run_action(&mut self, r: &str, cx: &mut Context<Self>) {
        match r {
            "toggle" => self.toggle(cx),
            "next" => self.next(false, cx),
            "prev" => self.previous(cx),
            "shuffle" => self.toggle_shuffle(cx),
            "repeat" => self.cycle_repeat(cx),
            "mix" => {
                if let Some(t) = self.queue.current().cloned() {
                    self.queue.clear_upcoming();
                    self.toast(format!("a mix from {}", t.title), cx);
                    self.fetch_mix(cx);
                }
            }
            "queue" => self.flip_side(Side::Queue, cx),
            "room" => self.flip_side(Side::Together, cx),
            "styles" => self.flip_side(Side::Styles, cx),
            "sleep30" => self.set_sleep(Sleep::At(Instant::now() + Duration::from_secs(1800)), cx),
            "sleepend" => self.set_sleep(Sleep::EndOfSong, cx),
            "sleepoff" => self.set_sleep(Sleep::Off, cx),
            "pocket" => self.toggle_island(cx),
            "mute" => self.toggle_mute(cx),
            "liked" => self.play_shuffled(self.liked.clone(), cx),
            "edge" => {
                self.settings.room_edge = !self.settings.room_edge;
                self.settings.save();
            }
            "connect" => self.open_connect(connect::Connect::Pick, cx),
            "keys" => {
                self.tab = "keys";
                self.go(Page::Settings, cx);
            }
            "full" => self.want_full = true,
            _ => {}
        }
    }

    fn bar_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let items = self.bar_items(cx);
        let sel = self.bar.as_ref().map(|b| b.sel).unwrap_or(0).min(items.len().saturating_sub(1));
        let accent = self.accent;
        let rows: Vec<AnyElement> = items
            .into_iter()
            .enumerate()
            .take(14)
            .map(|(i, (ic, label, sub, d))| {
                let lead = match &d {
                    Do::Song(t) => self.art(t.artwork.as_ref(), 32., 7., cx).into_any_element(),
                    _ => div().size(px(32.)).flex().items_center().justify_center().child(icon(ic, 17.).text_color(rgb(if i == sel { accent } else { theme::MUTED }))).into_any_element(),
                };
                div()
                    .id(("bar", i))
                    .h(px(42.))
                    .px(px(8.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(11.))
                    .rounded(px(12.))
                    .cursor_pointer()
                    .when(i == sel, |d| d.bg(rgba(0xffffff1c)))
                    .hover(|s| s.bg(rgba(0xffffff14)))
                    .on_click(cx.listener(move |this, _, _, cx| this.bar_run(Some(i), cx)))
                    .child(lead)
                    .child(div().min_w_0().truncate().text_size(px(14.)).child(label))
                    .child(muted(12.5).flex_1().min_w_0().truncate().child(sub))
                    .into_any_element()
            })
            .collect();
        div()
            .id("bar-back")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .bg(rgba(0x0b0910a0))
            .flex()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.bar = None;
                cx.notify();
            }))
            .child(
                div().id("bar-box").mt(px(92.)).w(px(620.)).max_w(relative(0.92)).on_click(|_, _, cx| cx.stop_propagation()).child(arrive(
                    "bar-in",
                    sheet()
                        .p(px(10.))
                        .flex()
                        .flex_col()
                        .child(div().h(px(48.)).px(px(10.)).flex().items_center().gap(px(12.)).text_size(px(17.)).child(icon("search", 19.).text_color(rgb(accent))).child(div().flex_1().child(self.f.bar.clone())))
                        .child(div().h(px(1.)).my(px(6.)).bg(rgba(theme::LINE)))
                        .children(rows),
                )),
            )
            .into_any_element()
    }

    // ---------- right-click ----------

    /// A menu line: close the menu, then do it.
    fn menu_act(f: fn(&mut Self, Track, &mut Context<Self>), t: &Track, cx: &mut Context<Self>) -> Click {
        let t = t.clone();
        Box::new(cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, _, cx| {
            this.menu = None;
            f(this, t.clone(), cx);
            cx.notify();
        }))
    }

    fn menu_view(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(m) = &self.menu else { return div().into_any_element() };
        let (t, at, queued, own, lists) = (m.track.clone(), m.at, m.queued, m.own.clone(), m.lists);
        let vp = window.viewport_size();
        let item = |id: &'static str, ic: &'static str, label: String| {
            div().id(id).h(px(36.)).px(px(10.)).flex().flex_none().items_center().gap(px(11.)).rounded(px(10.)).text_size(px(13.5)).cursor_pointer().hover(|s| s.bg(rgba(0xffffff1c))).child(icon(ic, 16.).text_color(rgb(theme::MUTED))).child(div().min_w_0().truncate().child(label))
        };
        let mut b = sheet().bg(rgb(0x1f1c26)).p(px(6.)).w(px(238.)).flex().flex_col();
        if lists {
            let t0 = t.clone();
            b = b
                .child(hand(19.).px(px(10.)).py(px(6.)).child("add to"))
                .child(item("m-new", "plus", "a new playlist".into()).on_click(cx.listener(move |this, _, _, cx| {
                    this.menu = None;
                    let name = format!("mixtape {}", this.own.len() + 1);
                    this.add_to_own(None, vec![t0.clone()], &name, cx);
                })))
                .children(self.own.iter().enumerate().take(12).map(|(i, o)| {
                    let (id, t) = (o.id.clone(), t.clone());
                    div().id(("mo", i)).h(px(34.)).px(px(10.)).flex().items_center().rounded(px(10.)).text_size(px(13.5)).cursor_pointer().hover(|s| s.bg(rgba(0xffffff1c))).on_click(cx.listener(move |this, _, _, cx| {
                        this.menu = None;
                        this.add_to_own(Some(id.clone()), vec![t.clone()], "", cx);
                    })).child(div().truncate().child(o.name.clone()))
                }));
        } else {
            b = b
                .child(item("m-next", "next-up", "Play next".into()).on_click(Self::menu_act(
                    |this, t, cx| {
                        this.queue.play_next(t);
                        this.toast("up next", cx);
                    },
                    &t,
                    cx,
                )))
                .child(item("m-add", "queue", "Add to queue".into()).on_click(Self::menu_act(
                    |this, t, cx| {
                        this.queue.extend([t]);
                        this.toast("added to the queue", cx);
                    },
                    &t,
                    cx,
                )))
                .child(item("m-mix", "radio", "Start a mix".into()).on_click(Self::menu_act(|this, t, cx| this.play_one(t, cx), &t, cx)))
                .child(item("m-list", "plus", "Add to a playlist".into()).on_click(cx.listener(|this, _, _, cx| {
                    if let Some(m) = &mut this.menu {
                        m.lists = true;
                    }
                    cx.notify();
                })))
                .child(item("m-copy", "copy", "Copy link".into()).on_click(Self::menu_act(
                    |this, t, cx| {
                        let url = match t.service {
                            Service::YouTubeMusic => format!("https://music.youtube.com/watch?v={}", t.id),
                            Service::Spotify => format!("https://open.spotify.com/track/{}", t.id),
                            Service::AppleMusic => format!("https://music.apple.com/song/{}", t.id),
                        };
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(url));
                        this.toast("link copied", cx);
                    },
                    &t,
                    cx,
                )))
                .when_some(queued, |b, i| {
                    b.child(item("m-rm", "x", "Remove from queue".into()).on_click(cx.listener(move |this, _, _, cx| {
                        this.menu = None;
                        if this.queue.current_index() != Some(i) {
                            this.queue.remove(i);
                        }
                        cx.notify();
                    })))
                })
                .when_some(own, |b, id| {
                    let t = t.clone();
                    b.child(item("m-own", "x", "Remove from this playlist".into()).on_click(cx.listener(move |this, _, _, cx| {
                        this.menu = None;
                        if let Some(o) = this.own.iter_mut().find(|o| o.id == id) {
                            o.tracks.retain(|x| x.id != t.id || x.service != t.service);
                        }
                        if let Some(o) = this.open.as_mut().filter(|o| o.list.p.id == id) {
                            o.tracks.retain(|x| x.id != t.id || x.service != t.service);
                        }
                        this.save_own();
                        cx.notify();
                    })))
                });
        }
        let h = 250.;
        div()
            .id("menu-back")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.menu = None;
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| {
                this.menu = None;
                cx.notify();
            }))
            .child(
                div()
                    .absolute()
                    .left(px(f32::from(at.x).min(f32::from(vp.width) - 254.)))
                    .top(px(f32::from(at.y).min(f32::from(vp.height) - h - 12.).max(8.)))
                    .child(catch(b)),
            )
            .into_any_element()
    }

    // ---------- pages ----------

    /// Where the library and search look: one service, or all of them.
    fn sources(&mut self, all: bool, cx: &mut Context<Self>) -> gpui::Div {
        let accent = self.accent;
        let n = [Service::YouTubeMusic, Service::Spotify, Service::AppleMusic].into_iter().filter(|s| self.connected(*s)).count();
        let mixed = self.settings.mixed;
        div()
            .flex()
            .flex_none()
            .gap(px(8.))
            .when(all && n > 1, |d| d.child(tag("s-all", "everything", mixed, accent).on_click(cx.listener(|this, _, _, cx| this.set_source(None, cx)))))
            .children([(Service::YouTubeMusic, "s-y", "youtube"), (Service::Spotify, "s-s", "spotify"), (Service::AppleMusic, "s-a", "apple")].map(|(s, id, l)| {
                let ready = match s {
                    Service::YouTubeMusic => true,
                    Service::Spotify | Service::AppleMusic => self.connected(s),
                };
                tag(id, l, self.source == s && !(all && mixed), accent).when(!ready, |d| d.opacity(0.5)).on_click(cx.listener(move |this, _, _, cx| {
                    if ready {
                        this.set_source(Some(s), cx);
                        let q = this.searched.clone();
                        if this.page == Page::Search && !q.is_empty() {
                            this.search(q, cx);
                        }
                    } else {
                        this.open_connect(connect::Connect::With(s), cx);
                    }
                }))
            }))
    }

    fn search_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let field = self.boxed(&self.f.search.clone(), window, cx).h(px(52.)).text_size(px(17.)).rounded(px(17.));
        let from = self.sources(false, cx);
        let head = div().flex().flex_col().flex_none().gap(px(14.)).px(px(6.)).child(field).child(from);
        let body: AnyElement = if self.searching {
            ghost_rows("sg", 8).into_any_element()
        } else if let Some(e) = &self.search_error {
            div().pt(px(30.)).flex().flex_col().gap(px(6.)).child(hand(28.).child("that didn't work")).child(muted(13.5).child(e.clone())).into_any_element()
        } else if self.results.is_empty() {
            let line = if self.searched.is_empty() { ("what are we listening to?", "Type and press Enter. Or press Ctrl K from anywhere.") } else { ("nothing by that name", "Try fewer words, or another service.") };
            div().flex_1().flex().flex_col().items_center().justify_center().gap(px(8.)).pb(px(80.)).child(icon("search", 54.).text_color(rgb(theme::DIM))).child(hand(30.).child(line.0)).child(muted(14.).child(line.1)).into_any_element()
        } else {
            let list = self.results.clone();
            let n = list.len();
            let st = self.scroller("search", n);
            let top = list[0].clone();
            let big = self.art(top.artwork.as_ref(), 176., 14., cx);
            let (accent, t2) = (self.accent, top.clone());
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(20.))
                .child(
                    div()
                        .id("top-hit")
                        .w(px(236.))
                        .flex_none()
                        .self_start()
                        .p(px(18.))
                        .rounded(px(20.))
                        .bg(rgba(theme::GLASS))
                        .border_1()
                        .border_color(rgba(theme::LINE))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgba(0x34303fc0)))
                        .on_click(cx.listener(move |this, _, _, cx| this.play_one(t2.clone(), cx)))
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(hand(20.).text_color(rgb(accent)).child("best match"))
                        .child(div().flex().justify_center().child(big.shadow(vec![shadow(0x00000090, 14., 30., -10.)])))
                        .child(div().child(div().text_size(px(17.)).font_weight(FontWeight::BOLD).line_clamp(2).text_ellipsis().child(top.title.clone())).child(muted(13.).truncate().child(top.artist_line()))),
                )
                .child(
                    gpui::list(
                        st,
                        cx.processor(move |this, i: usize, _, cx| {
                            let Some(t) = this.results.get(i).cloned() else { return div().into_any_element() };
                            let t2 = t.clone();
                            this.row(("r", i), None, &t, false, None, cx).on_click(cx.listener(move |this, _, _, cx| this.play_one(t2.clone(), cx))).into_any_element()
                        }),
                    )
                    .flex_1()
                    .h_full(),
                )
                .into_any_element()
        };
        div().size_full().flex().flex_col().gap(px(20.)).child(head).child(body).into_any_element()
    }

    /// Rows for a list of songs under a header that scrolls away with them.
    fn song_list(&mut self, key: &'static str, tracks: Arc<Vec<Track>>, own: Option<String>, header: impl Fn(&mut Self, &mut Context<Self>) -> AnyElement + 'static, cx: &mut Context<Self>) -> AnyElement {
        let st = self.scroller(key, tracks.len() + 1);
        gpui::list(
            st,
            cx.processor(move |this, i: usize, _, cx| {
                if i == 0 {
                    return header(this, cx);
                }
                let i = i - 1;
                let all = tracks.clone();
                this.row((key, i), Some(i), &tracks[i], true, own.clone(), cx).on_click(cx.listener(move |this, _, _, cx| this.play_list(all.to_vec(), i, cx))).into_any_element()
            }),
        )
        .size_full()
        .into_any_element()
    }

    /// The top of a list page: a big cover, a handwritten name, and the way in.
    fn hero(&mut self, art_: Option<String>, kind: String, name: String, sub: String, tracks: Arc<Vec<Track>>, extra: Vec<AnyElement>, cx: &mut Context<Self>) -> AnyElement {
        let accent = self.accent;
        let cover = self.art(art_.as_ref(), 196., 18., cx);
        let (a1, a2) = (tracks.clone(), tracks.clone());
        let ready = !tracks.is_empty();
        div()
            .w_full()
            .flex()
            .items_end()
            .gap(px(26.))
            .px(px(8.))
            .pt(px(10.))
            .pb(px(22.))
            .child(cover.shadow(vec![shadow(0x000000a0, 22., 48., -14.), shadow(a(accent, 0.30), 0., 60., -10.)]))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(muted(13.).child(kind))
                    .child(hand(if name.chars().count() > 26 { 42. } else { 60. }).line_clamp(2).text_ellipsis().child(name))
                    .child(muted(13.5).child(sub))
                    .child(
                        div()
                            .pt(px(8.))
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(10.))
                            .child(solid("hero-play", Some("play"), "play").when(!ready, |d| d.opacity(0.4)).on_click(cx.listener(move |this, _, _, cx| this.play_list(a1.to_vec(), 0, cx))))
                            .child(button("hero-shuf", "shuffle").h(px(40.)).rounded(px(14.)).child(icon("shuffle", 15.)).when(!ready, |d| d.opacity(0.4)).on_click(cx.listener(move |this, _, _, cx| this.play_shuffled(a2.to_vec(), cx))))
                            .children(extra),
                    ),
            )
            .into_any_element()
    }

    fn library_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let from = self.sources(true, cx);
        let shown = self.showing();
        if !shown.iter().any(|s| self.connected(*s)) {
            let s = self.source;
            return div()
                .size_full()
                .flex()
                .flex_col()
                .child(from)
                .child(
                    div().flex_1().flex().flex_col().items_center().justify_center().gap(px(10.)).pb(px(60.)).child(icon("heart", 60.).text_color(rgb(theme::DIM))).child(hand(34.).child("your songs go here")).child(muted(14.).child(format!("Connect {} to see your liked songs and playlists.", s.name()))).child(
                        solid("lib-connect", None, format!("connect {}", s.name())).on_click(cx.listener(move |this, _, _, cx| this.open_connect(connect::Connect::With(s), cx))),
                    ),
                )
                .into_any_element();
        }
        let q = self.f.filter.read(cx).text().trim().to_lowercase();
        let tracks: Arc<Vec<Track>> = Arc::new(if q.is_empty() {
            self.liked.clone()
        } else {
            self.liked.iter().filter(|t| format!("{} {} {}", t.title, t.artist_line(), t.album.clone().unwrap_or_default()).to_lowercase().contains(&q)).cloned().collect()
        });
        let filter = self.boxed(&self.f.filter.clone(), window, cx).w(px(260.));
        let top = div().flex().flex_none().items_center().justify_between().gap(px(12.)).px(px(8.)).pb(px(8.)).child(from).child(filter);
        let ms: u64 = tracks.iter().filter_map(|t| t.duration_ms).sum();
        let (n, loading, err, kind) = (tracks.len(), self.library_loading, self.library_error.clone(), shown.iter().map(|s| s.name()).collect::<Vec<_>>().join(" + "));
        let cover = tracks.first().and_then(|t| t.artwork.clone());
        let t2 = tracks.clone();
        let list = self.song_list(
            "liked",
            tracks,
            None,
            move |this, cx| {
                let sub = match (&err, loading && n == 0) {
                    (Some(e), _) if n == 0 => e.clone(),
                    (_, true) => "loading\u{2026}".into(),
                    _ => format!("{n} songs · {}{}", long(ms), if loading { " · checking for new ones" } else { "" }),
                };
                let h = this.hero(cover.clone(), kind.clone(), "liked songs".into(), sub, t2.clone(), vec![], cx);
                if loading && n == 0 { div().child(h).child(ghost_rows("lg", 7)).into_any_element() } else { h }
            },
            cx,
        );
        div().size_full().flex().flex_col().child(top).child(div().flex_1().min_h_0().child(list)).into_any_element()
    }

    fn playlist_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(o) = &self.open else { return div().into_any_element() };
        let tracks = Arc::new(o.tracks.clone());
        let (list, loading, failed) = (o.list.clone(), o.loading, o.failed.clone());
        let own = (list.from == From::Own).then(|| list.p.id.clone());
        let ms: u64 = tracks.iter().filter_map(|t| t.duration_ms).sum();
        let n = tracks.len();
        let t2 = tracks.clone();
        let bringing = self.bringing;
        let spot = self.sp_account.is_some();
        let field = own.is_some().then(|| self.boxed(&self.f.list_name.clone(), window, cx).w(px(240.)).into_any_element());
        if own.is_some() && self.f.list_name.read(cx).text() != list.p.name && !self.f.list_name.read(cx).is_focused(window) {
            let name = list.p.name.clone();
            self.f.list_name.clone().update(cx, |i, cx| i.set_text(&name, cx));
        }
        let head = own.clone().map(|id| {
            div().flex().flex_none().items_center().justify_end().gap(px(10.)).pb(px(6.)).children(field).child(button("del-list", "delete").on_click(cx.listener(move |this, _, _, cx| {
                // kept for this session in case it was a slip
                if let Some(i) = this.own.iter().position(|o| o.id == id) {
                    let gone = this.own.remove(i);
                    this.save_own();
                    this.toast(format!("{} is gone", gone.name), cx);
                    this.go_back(cx);
                }
            })))
        });
        let list_ = self.song_list(
            "playlist",
            tracks,
            own,
            move |this, cx| {
                let kind = match list.from {
                    From::Own => "playlist · made in lamp".into(),
                    From::On(s) => format!("playlist · {}", s.name()),
                };
                let sub = match (&failed, loading && n == 0) {
                    (Some(e), _) if n == 0 => format!("couldn't load it: {e}"),
                    (_, true) => "loading\u{2026}".into(),
                    _ if n == 0 => "empty. right-click any song to add it here".into(),
                    _ => format!("{n} songs · {}", long(ms)),
                };
                let mut extra: Vec<AnyElement> = Vec::new();
                match bringing {
                    Some((a, b)) => extra.push(muted(13.).child(format!("copying\u{2026} {a} of {b}")).into_any_element()),
                    None if n > 0 => {
                        let to: Vec<Service> = [Service::YouTubeMusic, Service::Spotify, Service::AppleMusic].into_iter().filter(|s| list.from != From::On(*s) && (*s == Service::YouTubeMusic || (*s == Service::Spotify && spot) || (*s == Service::AppleMusic && this.am_signed_in))).collect();
                        extra.extend(to.into_iter().enumerate().map(|(i, s)| {
                            button(("bring", i), format!("copy to {}", s.name())).h(px(40.)).rounded(px(14.)).tooltip(tip("Finds each song there and keeps the copy in lamp")).on_click(cx.listener(move |this, _, _, cx| this.bring_over(s, cx))).into_any_element()
                        }));
                    }
                    _ => {}
                }
                let h = this.hero(list.p.artwork.clone(), kind, list.p.name.clone(), sub, t2.clone(), extra, cx);
                if loading && n == 0 { div().child(h).child(ghost_rows("pg", 7)).into_any_element() } else { h }
            },
            cx,
        );
        div().size_full().flex().flex_col().children(head).child(div().flex_1().min_h_0().child(list_)).into_any_element()
    }

    fn stats_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let accent = self.accent;
        if self.plays_dirty || self.stats.is_none() {
            self.plays_dirty = false;
            let year = self.stats_year;
            let now = chrono::Local::now();
            let since = if year {
                use chrono::{Datelike, TimeZone};
                chrono::Local.with_ymd_and_hms(now.year(), 1, 1, 0, 0, 0).single().map(|t| t.timestamp()).unwrap_or(0)
            } else {
                now.timestamp() - 30 * 86400
            };
            let job = rt().spawn_blocking(move || store::stats(&store::plays(), now, since));
            cx.spawn(async move |this, cx| {
                if let Ok(s) = job.await {
                    let _ = this.update(cx, |this, cx| {
                        this.stats = Some(s);
                        cx.notify();
                    });
                }
            })
            .detach();
        }
        let s = self.stats.clone().unwrap_or_default();
        let me = cx.entity();
        let head = div().flex().items_end().justify_between().child(hand(52.).child("your lamp")).child(segments("span", &[("month", "last 30 days"), ("year", "this year")], if self.stats_year { "year" } else { "month" }, move |k, _, cx| {
            me.update(cx, |this, cx| {
                this.stats_year = k == "year";
                this.plays_dirty = true;
                cx.notify();
            })
        }));
        if s.plays == 0 {
            return div()
                .size_full()
                .px(px(8.))
                .flex()
                .flex_col()
                .child(head)
                .child(div().flex_1().flex().flex_col().items_center().justify_center().gap(px(8.)).child(icon("chart", 56.).text_color(rgb(theme::DIM))).child(hand(30.).child("nothing to count yet")).child(muted(14.).child("Play a few songs. This stays on your PC and nobody else sees it.")))
                .into_any_element();
        }
        let big = |n: String, l: &'static str| glass().flex_1().p(px(20.)).child(hand(54.).text_color(rgb(accent)).child(n)).child(muted(13.).child(l));
        let max = *s.hours.iter().max().unwrap_or(&1).max(&1) as f32;
        let peak = s.hours.iter().enumerate().max_by_key(|h| h.1).map(|h| h.0).unwrap_or(0);
        let when = match peak {
            5..=11 => "a morning listener",
            12..=16 => "an afternoon listener",
            17..=21 => "an evening listener",
            _ => "a midnight listener",
        };
        let all: Vec<Track> = s.songs.iter().map(|x| x.0.clone()).collect();
        let songs: Vec<AnyElement> = s
            .songs
            .iter()
            .take(10)
            .enumerate()
            .map(|(i, (t, n))| {
                let all = all.clone();
                div().flex().items_center().child(self.row(("st", i), Some(i), t, false, None, cx).flex_1().min_w_0().on_click(cx.listener(move |this, _, _, cx| this.play_list(all.clone(), i, cx)))).child(muted(12.5).w(px(64.)).flex_none().text_right().child(format!("{n} play{}", if *n == 1 { "" } else { "s" }))).into_any_element()
            })
            .collect();
        let artists: Vec<AnyElement> = s
            .artists
            .iter()
            .take(6)
            .enumerate()
            .map(|(i, (a_, n, art_))| {
                let c = self.art(art_.as_ref(), if i == 0 { 92. } else { 56. }, 46., cx);
                div().flex().items_center().gap(px(14.)).child(c).child(div().min_w_0().child(hand(if i == 0 { 30. } else { 21. }).truncate().child(a_.to_lowercase())).child(muted(12.5).child(format!("{n} plays")))).into_any_element()
            })
            .collect();
        div()
            .id("stats")
            .size_full()
            .overflow_y_scroll()
            .px(px(8.))
            .pb(px(30.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(head)
            .child(div().flex().gap(px(14.)).child(big(format!("{}", s.minutes), "minutes listened")).child(big(format!("{}", s.plays), "songs played")).child(big(format!("{}", s.people), if s.people == 1 { "artist" } else { "artists" })).child(big(format!("{}", s.streak), "days in a row")))
            .child(
                glass()
                    .p(px(20.))
                    .child(div().flex().items_baseline().justify_between().child(hand(26.).child(format!("you're {when}"))).child(muted(12.5).child("plays by hour of the day")))
                    .child(div().pt(px(14.)).h(px(110.)).flex().items_end().gap(px(5.)).children(s.hours.iter().enumerate().map(|(h, n)| {
                        div()
                            .id(("hr", h))
                            .flex_1()
                            .h(px(4. + 96. * *n as f32 / max))
                            .rounded(px(5.))
                            .bg(if h == peak { rgb(accent) } else { rgba(0xffffff30) })
                            .tooltip(tip(format!("{h:02}:00 · {n} plays")))
                    })))
                    .child(div().pt(px(6.)).flex().justify_between().children(["midnight", "6 am", "noon", "6 pm", "midnight"].map(|l| muted(11.).child(l)))),
            )
            .child(
                div()
                    .flex()
                    .gap(px(24.))
                    .child(div().flex_1().min_w_0().flex().flex_col().child(div().pb(px(8.)).child(section("your songs", accent))).children(songs))
                    .child(div().w(px(300.)).flex_none().flex().flex_col().gap(px(14.)).child(section("your people", self.palette[1])).children(artists)),
            )
            .into_any_element()
    }

    // ---------- keys ----------

    fn on_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let ctrl = k.modifiers.control || k.modifiers.platform;
        let typing = !self.focus.is_focused(window);
        match (ctrl, k.key.as_str()) {
            (true, "k") | (true, "f") => return self.open_bar(window, cx),
            (true, "right") if !typing => self.next(false, cx),
            (true, "left") if !typing => self.previous(cx),
            (true, "up") if !typing => self.set_volume(self.volume + 0.05),
            (true, "down") if !typing => self.set_volume(self.volume - 0.05),
            (_, "escape") => {
                if self.menu.is_some() {
                    self.menu = None;
                } else if self.connect.is_some() {
                    self.close_connect(cx);
                } else if self.bar.is_some() {
                    self.bar = None;
                } else if self.side.is_some() {
                    self.side = None;
                } else if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                self.focus.focus(window, cx);
            }
            _ if typing || self.connect.is_some() => return, // the text box or the sheet has it
            (false, "space") => self.toggle(cx),
            (false, "right") => self.seek((self.clock() + 5.).min(self.dur.max(0.))),
            (false, "left") => self.seek((self.clock() - 5.).max(0.)),
            (false, "l") => {
                if self.page == Page::Now { self.go_back(cx) } else { self.go(Page::Now, cx) }
            }
            (false, "q") => self.flip_side(Side::Queue, cx),
            (false, "r") => self.go(Page::Records, cx),
            (false, "h") => self.go(Page::Home, cx),
            (false, "i") | (false, "p") => self.toggle_island(cx),
            (false, "m") => self.toggle_mute(cx),
            (false, "s") => self.toggle_shuffle(cx),
            (false, "f") => window.toggle_fullscreen(),
            (false, "?") | (false, "/") => {
                self.tab = "keys";
                self.go(Page::Settings, cx);
            }
            _ => return,
        }
        cx.notify();
    }
}

fn along(b: Bounds<Pixels>, p: gpui::Point<Pixels>) -> f64 {
    let w = f32::from(b.size.width);
    if w <= 0. { 0. } else { (f32::from(p.x - b.origin.x) / w).clamp(0., 1.) as f64 }
}

impl Render for Lamp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.before_draw(window, cx);
        if std::mem::take(&mut self.want_front) {
            window.activate_window();
        }
        if std::mem::take(&mut self.want_full) {
            window.toggle_fullscreen();
        }
        // when nothing is being typed, the shortcuts are listening
        if window.focused(cx).is_none() || (self.bar.is_none() && self.f.bar.read(cx).is_focused(window)) {
            self.focus.focus(window, cx);
        }
        let page = self.page;
        let body = match page {
            Page::Home => self.home_page(window, cx),
            Page::Search => self.search_page(window, cx),
            Page::Library => self.library_page(window, cx),
            Page::Records => self.records_page(cx),
            Page::Playlist => self.playlist_page(window, cx),
            Page::Now => self.now_page(window, cx),
            Page::Stats => self.stats_page(cx),
            Page::Settings => self.settings_page(window, cx),
        };
        let accent = self.accent;
        let rail = self.rail(cx);
        let dock = self.dock(cx);
        let side = self.side.map(|s| self.drawer(s, window, cx));
        let bar = self.bar.is_some().then(|| self.bar_view(cx));
        let menu = self.menu.is_some().then(|| self.menu_view(window, cx));
        let join = self.connect.map(|c| self.connect_view(c, window, cx));
        // the room keeps moving as you change pages; only the page itself arrives
        let arriving = ("page", page as usize * 1000 + self.back.len());
        div()
            .id("lamp")
            .size_full()
            .relative()
            .track_focus(&self.focus)
            // a click that lands on lamp means the keyboard is lamp's
            .capture_any_mouse_down(cx.listener(|this, _, window, cx| this.keyboard_back(window, cx)))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.on_key(e, window, cx)))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| match this.dragging {
                Some(_) if e.pressed_button != Some(MouseButton::Left) => this.dragging = None,
                Some(Knob::Seek) => {
                    this.seek_hover = Some(along(this.seek_bounds.get(), e.position));
                    cx.notify();
                }
                Some(Knob::Volume) => {
                    this.set_volume(along(this.vol_bounds.get(), e.position));
                    cx.notify();
                }
                None => {}
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| {
                if let (Some(Knob::Seek), Some(f)) = (this.dragging.take(), this.seek_hover) {
                    if this.dur > 0. {
                        this.seek(f * this.dur);
                        this.tell_room();
                    }
                    cx.notify();
                }
            }))
            .flex()
            .flex_col()
            .child(self.top(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(px(14.))
                    .px(px(16.))
                    .pb(px(12.))
                    .child(rail)
                    .child(div().flex_1().min_w_0().h_full().overflow_hidden().child(if page == Page::Records { body } else { arrive(arriving, div().size_full().child(body)) }))
                    .children(side),
            )
            .child(dock)
            .child(div().absolute().bottom(px(112.)).w_full().flex().flex_col().items_center().gap(px(8.)).children(self.toasts.iter().enumerate().map(|(i, t)| {
                arrive(("toast", t.1.duration_since(self.opened_at).as_millis() as usize * 4 + i), div().px(px(18.)).py(px(9.)).max_w(px(620.)).rounded(px(15.)).bg(rgba(theme::GLASS_DEEP)).border_1().border_color(rgba(a(accent, 0.45))).shadow(vec![shadow(0x00000080, 10., 30., -8.)]).font_family(theme::HAND).text_size(px(19.)).child(t.0.clone()))
            })))
            .children(join)
            .children(bar)
            .children(menu)
    }
}
