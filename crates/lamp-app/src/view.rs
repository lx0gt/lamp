//! lamp's frame, and the pages that are mostly lists.
//!
//! The layout borrows what each big player does best: your library always at hand down the side, a player that floats
//! over the page, rows with everything about a song on one line, moods to start from. The look is lamp's.

use crate::find::Place;
use crate::player::Sleep;
use crate::theme::a;
use crate::ui::*;
use crate::*;
use gpui::{AnyElement, FontWeight, StatefulInteractiveElement};
use lamp_core::Repeat;

/// Cover sizes, in pixels.
pub(crate) const BIG: u32 = 640;
pub(crate) const MID: u32 = 320;
pub(crate) const SMALL: u32 = 128;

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
pub(crate) fn long(ms: u64) -> String {
    let m = ms / 60000;
    if m >= 60 { format!("{} h {} min", m / 60, m % 60) } else { format!("{m} min") }
}
/// Which service something comes from: its colour and a sign of its own.
pub(crate) fn badge(id: impl Into<gpui::ElementId>, s: Service, size: f32) -> gpui::Stateful<gpui::Div> {
    let (c, ic) = match s {
        Service::YouTubeMusic => (0xff5a4d, "play"),
        Service::Spotify => (0x45c97a, "waves"),
        Service::AppleMusic => (0xff7590, "note"),
    };
    div().id(id).size(px(size)).flex_none().rounded_full().bg(rgb(c)).flex().items_center().justify_center().tooltip(tip(s.name())).child(icon(ic, size * 0.72).text_color(rgb(theme::INK)))
}

impl Lamp {
    // ---------- small shared pieces ----------

    pub(crate) fn art(&mut self, url: Option<&String>, s: f32, r: f32, cx: &mut Context<Self>) -> gpui::Div {
        let px_ = if s <= 64. { SMALL } else if s <= 180. { MID } else { BIG };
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

    pub(crate) fn scroller(&self, key: &'static str, count: usize) -> gpui::ListState {
        let mut m = self.lists_state.borrow_mut();
        let e = m.entry(key).or_insert_with(|| (gpui::ListState::new(count, gpui::ListAlignment::Top, px(700.)), count));
        if e.1 != count {
            e.0.reset(count);
            e.1 = count;
        }
        e.0.clone()
    }

    /// One song, on one line. The caller adds what a click does.
    pub(crate) fn row(&mut self, id: impl Into<gpui::ElementId>, n: Option<usize>, t: &Track, album: bool, own: Option<String>, also: &[Track], cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let on = self.queue.current().is_some_and(|c| c.id == t.id && c.service == t.service);
        let accent = self.accent;
        let playing = self.playing;
        let cover = self.art(t.artwork.as_ref(), 42., 8., cx);
        let mixed = self.settings.mixed || !also.is_empty() || self.page == Page::Search;
        let from: Vec<Service> = std::iter::once(t.service).chain(also.iter().map(|t| t.service)).collect();
        let heart = self.page == Page::Search && self.likes(t);
        let artists = self.artist_links("ra", t, cx);
        let album_link = t.album.clone().filter(|_| album).map(|n| self.link("rl", n.clone(), Place::Album { name: n, artist: t.artists.first().cloned().unwrap_or_default() }, Some(t.service), cx));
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
                            .when(mixed, |d| d.children(from.iter().enumerate().map(|(i, s)| badge(("sb", i), *s, 15.))))
                            .child(muted(13.).min_w_0().child(artists)),
                    ),
            )
            .when(heart, |d| d.child(icon("heart", 15.).text_color(rgb(accent))))
            .when(album, |d| d.child(muted(13.).w(relative(0.26)).flex_none().flex().min_w_0().children(album_link)))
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
            .child(div().w(px(44.)).flex_none().text_right().text_size(px(13.)).text_color(rgb(theme::MUTED)).child(t.duration_ms.map(|ms| clock(ms as f64 / 1000.)).unwrap_or_default()))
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

    pub(crate) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.f.search.clone().update(cx, |i, cx| {
            i.select_all_text(cx);
            i.focus(window, cx);
        });
        if !self.find.q.is_empty() {
            self.go(Page::Search, cx);
        }
        cx.notify();
    }

    fn top(&mut self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = self.f.search.clone();
        let typing = field.read(cx).is_focused(window);
        let full = !field.read(cx).text().is_empty();
        let search = div()
            .id("search-box")
            .h(px(40.))
            .w(px(460.))
            .flex_shrink(1.)
            .min_w(px(180.))
            .pl(px(14.))
            .pr(px(7.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(px(14.))
            .bg(rgba(if typing { 0x0000006b } else { 0xffffff17 }))
            .border_1()
            .border_color(if typing { rgb(self.accent) } else { rgba(theme::LINE) })
            .cursor_text()
            .text_size(px(14.5))
            .on_click(cx.listener(|this, _, window, cx| {
                this.f.search.clone().update(cx, |i, cx| i.focus(window, cx));
                if !this.find.q.is_empty() {
                    this.go(Page::Search, cx);
                }
            }))
            .child(icon("search", 17.).text_color(rgb(if typing { self.accent } else { theme::MUTED })))
            .child(div().flex_1().min_w_0().child(field))
            .map(|d| {
                if full {
                    d.child(round("s-clear", "x", 27., Some(theme::MUTED), "Clear").on_click(cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.f.search.clone().update(cx, |i, cx| {
                            i.set_text("", cx);
                            i.focus(window, cx);
                        });
                        this.typed(cx);
                    })))
                } else {
                    d.child(div().mr(px(5.)).px(px(6.)).py(px(1.)).rounded(px(6.)).border_1().border_color(rgba(theme::STROKE)).text_size(px(12.)).text_color(rgb(theme::MUTED)).child(if cfg!(target_os = "macos") { "\u{2318} K" } else { "Ctrl K" }))
                }
            });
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
            .child(round("back", "left", 32., Some(if can_back { theme::FG } else { 0x6b635a }), "Back").on_click(cx.listener(|this, _, _, cx| this.go_back(cx))))
            .child(search)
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
                .relative()
                .h(px(42.))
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
                .when(on, |d| d.bg(rgba(0xffffff26)).shadow(vec![inner(0xffffff1c, 1., 0.)]).child(div().absolute().left_0().top(px(11.)).w(px(3.)).h(px(18.)).rounded(px(2.)).bg(rgb(accent))))
                .hover(|s| s.bg(rgba(theme::HOVER)).text_color(rgb(theme::FG)))
                .on_click(cx.listener(move |this, _, _, cx| this.go(p, cx)))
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
            .child(nav("now", "beside", Page::Now, "Now playing", cx))
            .child(nav("records", "records", Page::Records, "Record store", cx))
            .child(nav("stats", "chart", Page::Stats, "Your listening", cx))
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
                                    .when(!small, |d| d.child(div().flex_1().min_w_0().child(div().truncate().text_size(px(13.5)).child(name)).child(muted(12.5).truncate().child(sub))))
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
        let cover = self.art(t.as_ref().and_then(|t| t.artwork.as_ref()), 58., 11., cx);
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
        let title = match (&t, self.ad) {
            (_, Some(left)) => format!("Advert · {} left", view::clock(left)),
            (Some(t), _) => t.title.clone(),
            _ => "nothing playing".into(),
        };
        let line: AnyElement = match (&t, self.ad) {
            (Some(t), Some(_)) => div().truncate().child(format!("then {} · {}", t.title, t.artist_line())).into_any_element(),
            (Some(t), _) => match &self.player_error {
                Some(e) => div().truncate().child(e.clone()).into_any_element(),
                None => self.artist_links("da", t, cx).into_any_element(),
            },
            _ => div().into_any_element(),
        };
        // who is really making the sound, and why if it isn't the song's own service
        let source = self.voice().filter(|_| t.is_some()).map(|s| {
            let say = match (self.loading, &self.why) {
                (true, None) => format!("{} · loading\u{2026}", s.name()),
                (_, Some(w)) => format!("{} · {w}", s.name()),
                _ => s.name().to_string(),
            };
            div().id("dock-from").flex().items_center().gap(px(6.)).min_w_0().text_size(px(12.5)).text_color(rgb(theme::FG)).tooltip(tip(say.clone())).child(badge("dock-badge", s, 14.)).child(div().min_w_0().truncate().child(say))
        });
        let ad = self.ad.is_some();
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
                    .h(px(88.))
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
                                div().min_w_0().flex_1().flex().flex_col().gap(px(1.)).child(div().truncate().text_size(px(14.5)).font_weight(FontWeight::SEMIBOLD).when(ad, |d| d.text_color(rgb(0xffc861))).child(title)).child(muted(13.).min_w_0().when(bad, |d| d.text_color(rgb(theme::BAD))).child(line)).children(source),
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
                                    .text_size(px(12.5))
                                    .text_color(rgb(theme::MUTED))
                                    .when(ad, |d| d.opacity(0.3))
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
                    .child(muted(13.).child("Fades out over the last ten seconds."))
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
                        d.child(div().pt(px(10.)).flex().flex_col().items_center().child(hand(64.).text_color(rgb(accent)).child(view::clock(t.saturating_duration_since(Instant::now()).as_secs_f64()))).child(muted(12.).child("left")))
                    })
            }
            Side::Together => match &self.room {
                Some(r) => {
                    let code = r.code.clone();
                    panel
                        .child(muted(13.).child(if r.hosting { "Send this code to a friend." } else { "The host picks the music." }))
                        .when(r.hosting, |d| {
                            let c = code.clone();
                            d.child(div().p(px(14.)).rounded(px(14.)).bg(rgba(0x00000040)).border_1().border_dashed().border_color(rgba(theme::STROKE)).text_center().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(code)).child(button("copy-code", "copy the code").on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(c.clone()));
                                this.toast("copied", cx);
                            })))
                        })
                        .child(hand(20.).child("here now"))
                        .children(if r.people.is_empty() { vec![muted(13.).child("just you").into_any_element()] } else { r.people.iter().map(|p| div().text_size(px(14.)).child(p.clone()).into_any_element()).collect() })
                        .child(button("leave", "leave the room").on_click(cx.listener(|this, _, _, cx| this.leave_room(cx))))
                }
                None => {
                    let name = self.boxed(&self.f.name.clone(), window, cx);
                    let code = self.boxed(&self.f.code.clone(), window, cx);
                    panel
                        .child(hand(20.).child("your name"))
                        .child(name)
                        .child(solid("host", Some("people"), "open a room").on_click(cx.listener(|this, _, _, cx| this.start_room(None, cx))))
                        .child(hand(20.).pt(px(6.)).child("or join a friend"))
                        .child(code)
                        .child(button("join", "join").on_click(cx.listener(|this, _, _, cx| this.join_typed(cx))))
                }
            },
            Side::Styles => {
                let (show, covers, words) = (self.pick_stage(cx), self.pick_covers(cx), self.pick_words(142., cx));
                panel.child(
                    div()
                        .id("wstyles")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(hand(20.).child("show"))
                        .child(show)
                        .child(hand(20.).pt(px(6.)).child("covers"))
                        .child(covers)
                        .child(hand(20.).pt(px(6.)).child("lyrics"))
                        .child(words),
                )
            }
        };
        arrive(title, panel)
    }

    fn queue_side(&mut self, panel: gpui::Div, cx: &mut Context<Self>) -> gpui::Div {
        let cur = self.queue.current_index().unwrap_or(0);
        let n = self.queue.len().saturating_sub(cur);
        if n == 0 {
            return panel.child(muted(13.5).child("Nothing queued."));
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
                    .child(muted(12.5).flex_1().min_w_0().child("play similar songs after"))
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
                                                .child(muted(12.5).truncate().child(t.artist_line())),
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
            match e {
                E::Changed => this.typed(cx),
                E::Submit => this.search_enter(cx),
                E::Up | E::Down => this.search_pick(matches!(e, E::Down), cx),
                E::Cancel => {
                    this.menu = None;
                    this.blur = true;
                    this.find.sel = None;
                    cx.notify();
                }
            }
        });
        on(&f.filter, cx, |_, e, cx| {
            if let E::Changed = e {
                cx.notify();
            }
        });
        on(&f.shop, cx, |this, e, cx| match e {
            E::Changed => cx.notify(),
            E::Cancel => {
                this.f.shop.clone().update(cx, |i, cx| i.set_text("", cx));
                this.blur = true;
                cx.notify();
            }
            _ => {}
        });
        on(&f.within, cx, |_, e, cx| {
            if let E::Changed = e {
                cx.notify();
            }
        });
        on(&f.code, cx, |this, e, cx| if let E::Submit = e { this.join_typed(cx) });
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
        let others = self.other_players(&t);
        let item = |id: &'static str, ic: &'static str, label: String| {
            div().id(id).h(px(36.)).px(px(10.)).flex().flex_none().items_center().gap(px(11.)).rounded(px(10.)).text_size(px(13.5)).cursor_pointer().hover(|s| s.bg(rgba(0xffffff1c))).child(icon(ic, 16.).text_color(rgb(theme::MUTED))).child(div().min_w_0().truncate().child(label))
        };
        let mut b = sheet().bg(rgb(0x211d1b)).p(px(6.)).w(px(238.)).flex().flex_col();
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
                .children(t.artists.first().cloned().map(|n| {
                    let from = t.service;
                    item("m-artist", "mic", format!("Go to {n}")).on_click(cx.listener(move |this, _, _, cx| this.open_place(Place::Artist(n.clone()), Some(from), cx)))
                }))
                .children(t.album.clone().filter(|a| !a.is_empty()).map(|n| {
                    let (from, artist) = (t.service, t.artists.first().cloned().unwrap_or_default());
                    item("m-album", "records", "Go to the album".into()).on_click(cx.listener(move |this, _, _, cx| this.open_place(Place::Album { name: n.clone(), artist: artist.clone() }, Some(from), cx)))
                }))
                .children(others.into_iter().enumerate().map(|(i, s)| {
                    let t = t.clone();
                    item(["m-p0", "m-p1", "m-p2"][i.min(2)], "play", format!("Play from {}", s.name())).on_click(cx.listener(move |this, _, _, cx| {
                        this.menu = None;
                        this.play_from(t.clone(), s, cx);
                    }))
                }))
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
        let h = 330. + 36. * self.other_players(&t).len() as f32;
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

    /// Whose library this is: one service, or all of them.
    fn sources(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let accent = self.accent;
        let n = [Service::YouTubeMusic, Service::Spotify, Service::AppleMusic].into_iter().filter(|s| self.connected(*s)).count();
        let mixed = self.settings.mixed;
        div()
            .flex()
            .flex_none()
            .gap(px(8.))
            .when(n > 1, |d| d.child(tag("s-all", "everything", mixed, accent).on_click(cx.listener(|this, _, _, cx| this.set_source(None, cx)))))
            .children([(Service::YouTubeMusic, "s-y", "youtube"), (Service::Spotify, "s-s", "spotify"), (Service::AppleMusic, "s-a", "apple")].map(|(s, id, l)| {
                let ready = match s {
                    Service::YouTubeMusic => true,
                    Service::Spotify | Service::AppleMusic => self.connected(s),
                };
                tag(id, l, self.source == s && !mixed, accent).when(!ready, |d| d.opacity(0.5)).on_click(cx.listener(move |this, _, _, cx| {
                    if ready {
                        this.set_source(Some(s), cx);
                    } else {
                        this.open_connect(connect::Connect::With(s), cx);
                    }
                }))
            }))
    }

    /// Rows for a list of songs under a header that scrolls away with them.
    pub(crate) fn song_list(&mut self, key: &'static str, tracks: Arc<Vec<Track>>, own: Option<String>, album: bool, header: impl Fn(&mut Self, &mut Context<Self>) -> AnyElement + 'static, cx: &mut Context<Self>) -> AnyElement {
        let st = self.scroller(key, tracks.len() + 1);
        gpui::list(
            st,
            cx.processor(move |this, i: usize, _, cx| {
                if i == 0 {
                    return header(this, cx);
                }
                let i = i - 1;
                let all = tracks.clone();
                this.row((key, i), Some(i), &tracks[i], album, own.clone(), &[], cx).on_click(cx.listener(move |this, _, _, cx| this.play_list(all.to_vec(), i, cx))).into_any_element()
            }),
        )
        .size_full()
        .into_any_element()
    }

    /// The top of a list page: a big cover, a handwritten name, and the way in.
    pub(crate) fn hero(&mut self, art_: Option<String>, round_: f32, kind: String, name: String, sub: String, tracks: Arc<Vec<Track>>, extra: Vec<AnyElement>, cx: &mut Context<Self>) -> AnyElement {
        let accent = self.accent;
        let cover = self.art(art_.as_ref(), 196., round_, cx);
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

    /// A box that narrows a list, with a way to empty it.
    fn finder(&self, i: &Entity<input::TextInput>, window: &Window, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let full = !i.read(cx).text().is_empty();
        let i2 = i.clone();
        self.boxed(i, window, cx).w(px(280.)).pr(px(6.)).when(full, |d| {
            d.child(div().flex_1()).child(round("f-clear", "x", 26., Some(theme::MUTED), "Show everything").on_click(move |_, _, cx| {
                cx.stop_propagation();
                i2.update(cx, |i, cx| {
                    i.set_text("", cx);
                    cx.emit(input::InputEvent::Changed);
                })
            }))
        })
    }
    fn no_match(&self, q: &str, liked: bool, cx: &mut Context<Self>) -> AnyElement {
        let q2 = q.to_string();
        div()
            .pt(px(90.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.))
            .child(icon("search", 46.).text_color(rgb(theme::DIM)))
            .child(hand(30.).child(format!("nothing here called \u{201c}{q}\u{201d}")))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(solid("nm-all", None, "show everything").on_click(cx.listener(move |this, _, _, cx| {
                        let f = if liked { this.f.filter.clone() } else { this.f.within.clone() };
                        f.update(cx, |i, cx| i.set_text("", cx));
                        cx.notify();
                    })))
                    .child(button("nm-search", "search for it").h(px(40.)).rounded(px(14.)).on_click(cx.listener(move |this, _, _, cx| this.search_for(&q2, cx)))),
            )
            .into_any_element()
    }

    fn library_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let from = self.sources(cx);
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
        let filter = self.finder(&self.f.filter.clone(), window, cx);
        let hunting = !q.is_empty();
        let whole = self.liked.len();
        let top = div().flex().flex_none().items_center().justify_between().gap(px(12.)).px(px(8.)).pb(px(8.)).child(from).child(filter);
        let ms: u64 = tracks.iter().filter_map(|t| t.duration_ms).sum();
        let (n, loading, err, kind) = (tracks.len(), self.library_loading, self.library_error.clone(), shown.iter().map(|s| s.name()).collect::<Vec<_>>().join(" + "));
        let cover = tracks.first().and_then(|t| t.artwork.clone());
        let t2 = tracks.clone();
        let list = self.song_list(
            "liked",
            tracks,
            None,
            true,
            move |this, cx| {
                if hunting && n == 0 {
                    return this.no_match(&q, true, cx);
                }
                let sub = match (&err, loading && n == 0) {
                    (Some(e), _) if n == 0 => e.clone(),
                    (_, true) => "loading\u{2026}".into(),
                    _ if hunting => format!("{n} of {whole} songs match \u{201c}{q}\u{201d}"),
                    _ => format!("{n} songs · {}{}", long(ms), if loading { " · checking for new ones" } else { "" }),
                };
                let h = this.hero(cover.clone(), 18., kind.clone(), "liked songs".into(), sub, t2.clone(), vec![], cx);
                if loading && n == 0 { div().child(h).child(ghost_rows("lg", 7)).into_any_element() } else { h }
            },
            cx,
        );
        div().size_full().flex().flex_col().child(top).child(div().flex_1().min_h_0().child(list)).into_any_element()
    }

    fn playlist_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(o) = &self.open else { return div().into_any_element() };
        let (list, loading, failed) = (o.list.clone(), o.loading, o.failed.clone());
        let q = self.f.within.read(cx).text().trim().to_lowercase();
        let whole = o.tracks.len();
        let hunting = !q.is_empty();
        let tracks: Arc<Vec<Track>> = Arc::new(o.tracks.iter().filter(|t| !hunting || format!("{} {} {}", t.title, t.artist_line(), t.album.clone().unwrap_or_default()).to_lowercase().contains(&q)).cloned().collect());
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
        let finder = (whole > 12).then(|| self.finder(&self.f.within.clone(), window, cx));
        let del = own.clone().map(|id| {
            button("del-list", "delete").on_click(cx.listener(move |this, _, _, cx| {
                // kept for this session in case it was a slip
                if let Some(i) = this.own.iter().position(|o| o.id == id) {
                    let gone = this.own.remove(i);
                    this.save_own();
                    this.toast(format!("{} is gone", gone.name), cx);
                    this.go_back(cx);
                }
            }))
        });
        let head = div().flex().flex_none().items_center().justify_end().gap(px(10.)).pb(px(6.)).children(field).children(del).children(finder);
        let list_ = self.song_list(
            "playlist",
            tracks,
            own,
            true,
            move |this, cx| {
                if hunting && n == 0 && !loading {
                    return this.no_match(&q, false, cx);
                }
                let kind = match list.from {
                    From::Own => "playlist · made in lamp".into(),
                    From::On(s) => format!("playlist · {}", s.name()),
                };
                let sub = match (&failed, loading && n == 0) {
                    (Some(e), _) if n == 0 => format!("couldn't load it: {e}"),
                    (_, true) => "loading\u{2026}".into(),
                    _ if hunting => format!("{n} of {whole} songs match \u{201c}{q}\u{201d}"),
                    _ if n == 0 => "empty. right-click a song to add it".into(),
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
                let h = this.hero(list.p.artwork.clone(), 18., kind, list.p.name.clone(), sub, t2.clone(), extra, cx);
                if loading && n == 0 { div().child(h).child(ghost_rows("pg", 7)).into_any_element() } else { h }
            },
            cx,
        );
        div().size_full().flex().flex_col().child(head).child(div().flex_1().min_h_0().child(list_)).into_any_element()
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
        let head = div().flex().items_end().justify_between().child(hand(52.).child("your listening")).child(segments("span", &[("month", "last 30 days"), ("year", "this year")], if self.stats_year { "year" } else { "month" }, move |k, _, cx| {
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
                div().flex().items_center().child(self.row(("st", i), Some(i), t, false, None, &[], cx).flex_1().min_w_0().on_click(cx.listener(move |this, _, _, cx| this.play_list(all.clone(), i, cx)))).child(muted(12.5).w(px(64.)).flex_none().text_right().child(format!("{n} play{}", if *n == 1 { "" } else { "s" }))).into_any_element()
            })
            .collect();
        let artists: Vec<AnyElement> = s
            .artists
            .iter()
            .take(6)
            .enumerate()
            .map(|(i, (a_, n, art_))| {
                let c = self.art(art_.as_ref(), if i == 0 { 92. } else { 56. }, 46., cx);
                let name = a_.clone();
                div()
                    .id(("sa", i))
                    .p(px(8.))
                    .rounded(px(16.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(theme::HOVER)))
                    .active(|s| s.bg(rgba(theme::PRESSED)))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_place(Place::Artist(name.clone()), None, cx)))
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(c)
                    .child(div().flex_1().min_w_0().child(hand(if i == 0 { 30. } else { 23. }).truncate().child(a_.to_lowercase())).child(muted(13.).child(format!("{n} plays"))))
                    .child(icon("right", 16.).text_color(rgb(theme::MUTED)))
                    .into_any_element()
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
            (true, "k") | (true, "f") | (false, "/") if ctrl || !typing => return self.focus_search(window, cx),
            (true, "right") if !typing => self.next(false, cx),
            (true, "left") if !typing => self.previous(cx),
            (true, "up") if !typing => self.set_volume(self.volume + 0.05),
            (true, "down") if !typing => self.set_volume(self.volume - 0.05),
            (_, "escape") => {
                if self.menu.is_some() {
                    self.menu = None;
                } else if self.page == Page::Records && self.put_back() {
                } else if self.connect.is_some() {
                    self.close_connect(cx);
                } else if self.side.is_some() {
                    self.side = None;
                } else if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                self.focus.focus(window, cx);
            }
            _ if typing || self.connect.is_some() => return, // the text box or the sheet has it
            (false, "space") => self.toggle(cx),
            (false, "right") if self.page == Page::Records => self.walk(1.),
            (false, "left") if self.page == Page::Records => self.walk(-1.),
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
            (false, "?") => {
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
        if window.focused(cx).is_none() || std::mem::take(&mut self.blur) {
            self.focus.focus(window, cx);
        }
        let page = self.page;
        let body = match page {
            Page::Home => self.home_page(window, cx),
            Page::Search => self.search_page(cx),
            Page::Library => self.library_page(window, cx),
            Page::Records => self.records_page(window, cx),
            Page::Playlist => self.playlist_page(window, cx),
            Page::Place => self.place_page(cx),
            Page::Now => self.now_page(window, cx),
            Page::Stats => self.stats_page(cx),
            Page::Settings => self.settings_page(window, cx),
        };
        let accent = self.accent;
        let rail = self.rail(cx);
        let dock = self.dock(cx);
        let side = self.side.map(|s| self.drawer(s, window, cx));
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
            .child(self.top(window, cx))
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
            .children(menu)
            .when(self.updating, |d| {
                d.child(div().absolute().top_0().left_0().size_full().occlude().bg(rgba(0x0d0b0ae6)).flex().flex_col().items_center().justify_center().gap(px(10.)).child(self.glow(60., true)).child(hand(34.).child("updating\u{2026}")))
            })
    }
}
