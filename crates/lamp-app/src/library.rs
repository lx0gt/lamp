//! The library beside every page: where you can go, and everything that's yours, as covers you'd recognise.

use crate::ui::*;
use crate::*;
use gpui::{linear_color_stop, linear_gradient, AnyElement, Div, FontWeight, Stateful};

/// One thing in the library.
#[derive(Clone)]
struct Item {
    key: String,
    name: String,
    sub: String,
    art: Option<String>,
    to: To,
}
#[derive(Clone)]
enum To {
    Liked,
    List(List),
    Place(find::Place, Service),
}

const WIDE: f32 = 272.;
const ACROSS: usize = 3;

impl Lamp {
    /// You opened it: it moves up when the newest go first.
    pub(crate) fn touch(&mut self, key: String) {
        self.settings.opened.insert(key, together::now_ms() as u64);
        if self.settings.opened.len() > 400 {
            let mut t: Vec<u64> = self.settings.opened.values().copied().collect();
            t.sort_unstable();
            let old = t[100];
            self.settings.opened.retain(|_, v| *v > old);
        }
        self.save_soon = true;
    }

    fn items(&self, show: &str) -> Vec<Item> {
        let short = |s: Service| s.name().trim_end_matches(" Music");
        let mut out = Vec::new();
        match show {
            // from the songs you like: nobody has to follow anything twice
            "albums" | "artists" => {
                let mut at = HashMap::<String, usize>::new();
                let mut n = Vec::<usize>::new();
                for t in &self.liked {
                    let Some(by) = t.artists.first() else { continue };
                    let (key, name, place) = if show == "albums" {
                        let Some(al) = t.album.as_ref().filter(|a| !a.is_empty()) else { continue };
                        (format!("album {al} {by}").to_lowercase(), al.clone(), find::Place::Album { name: al.clone(), artist: by.clone() })
                    } else {
                        (format!("artist {by}").to_lowercase(), by.clone(), find::Place::Artist(by.clone()))
                    };
                    match at.get(&key) {
                        Some(&i) => n[i] += 1,
                        None => {
                            at.insert(key.clone(), out.len());
                            n.push(1);
                            out.push(Item { key, name, sub: by.clone(), art: t.artwork.clone(), to: To::Place(place, t.service) });
                        }
                    }
                }
                for (i, n) in out.iter_mut().zip(n) {
                    let songs = format!("{n} liked song{}", if n == 1 { "" } else { "s" });
                    i.sub = if show == "albums" { format!("{} \u{b7} {songs}", i.sub) } else { songs };
                }
                // and everything in your folders
                let count = |n: usize| format!("{n} song{}", if n == 1 { "" } else { "s" });
                if show == "albums" {
                    out.extend(self.disk.albums.iter().map(|(name, by, art, n, _)| {
                        let place = find::Place::Album { name: name.clone(), artist: by.clone() };
                        Item { key: format!("album {name} {by}").to_lowercase(), name: name.clone(), sub: if by.is_empty() { count(*n) } else { format!("{by} \u{b7} {}", count(*n)) }, art: art.clone(), to: To::Place(place, Service::Files) }
                    }).filter(|i| !at.contains_key(&i.key)).collect::<Vec<_>>());
                } else {
                    out.extend(self.disk.artists.iter().map(|(name, art, n)| Item { key: format!("artist {name}").to_lowercase(), name: name.clone(), sub: count(*n), art: art.clone(), to: To::Place(find::Place::Artist(name.clone()), Service::Files) }).filter(|i| !at.contains_key(&i.key)).collect::<Vec<_>>());
                }
            }
            _ => {
                let mut l = self.own_as_lists();
                l.extend(self.disk_as_lists());
                l.extend(self.lists.iter().cloned());
                out.extend(l.into_iter().map(|l| {
                    let from = match l.from {
                        From::Own => "In lamp".to_string(),
                        From::On(s) => short(s).to_string(),
                    };
                    let sub = l.p.track_count.map(|n| format!("{from} \u{b7} {n} song{}", if n == 1 { "" } else { "s" })).unwrap_or(from);
                    Item { key: format!("list {}", l.p.id), name: l.p.name.clone(), sub, art: l.p.artwork.clone(), to: To::List(l) }
                }));
            }
        }
        out
    }

    fn open_item(&mut self, i: &Item, cx: &mut Context<Self>) {
        match i.to.clone() {
            To::Liked => self.go(Page::Library, cx),
            To::List(l) => {
                self.leave_immersive();
                self.open_list(l, cx)
            }
            To::Place(p, s) => self.open_place(p, Some(s), cx),
        }
    }
    fn is_open(&self, i: &Item) -> bool {
        match &i.to {
            To::Liked => self.page == Page::Library,
            To::List(l) => self.page == Page::Playlist && self.open.as_ref().is_some_and(|o| o.list.p.id == l.p.id && o.list.from == l.from),
            To::Place(p, _) => self.page == Page::Place && self.spot.as_ref().is_some_and(|s| s.place == *p),
        }
    }
    fn item_art(&mut self, i: &Item, size: f32, cx: &mut Context<Self>) -> Div {
        let r = if matches!(i.to, To::Place(find::Place::Artist(_), _)) { size / 2. } else { size * 0.18 };
        match (&i.to, &i.art) {
            (To::Liked, _) => {
                let (p, q) = (self.accent, theme::mix(self.palette[1], theme::INK, 0.25));
                div().size(px(size)).flex_none().rounded(px(r)).bg(linear_gradient(140., linear_color_stop(rgb(theme::mix(p, 0xffffff, 0.15)), 0.), linear_color_stop(rgb(q), 1.))).flex().items_center().justify_center().child(icon("heart", size * 0.46).text_color(rgb(theme::INK)))
            }
            (_, None) => div().size(px(size)).flex_none().rounded(px(r)).bg(rgba(0xffffff14)).flex().items_center().justify_center().child(icon("note", size * 0.42).text_color(rgb(theme::DIM))),
            (_, art) => self.art(art.as_ref(), size, r, cx),
        }
    }

    fn item_row(&mut self, n: usize, i: Item, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = self.is_open(&i);
        let pinned = self.settings.pins.contains(&i.key);
        let art = self.item_art(&i, 46., cx);
        let (accent, liked) = (theme::mix(self.accent, 0xffffff, 0.2), matches!(i.to, To::Liked));
        let (key, name, sub) = (i.key.clone(), i.name.clone(), i.sub.clone());
        div()
            .id(("lib", n))
            .group("lib-row")
            .relative()
            .w_full()
            .h(px(58.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(px(13.))
            .cursor_pointer()
            .when(on, |d| d.bg(rgba(0xffffff1f)))
            .hover(|s| s.bg(rgba(if on { 0xffffff28 } else { theme::HOVER })))
            .on_click(cx.listener(move |this, _, _, cx| this.open_item(&i, cx)))
            .child(art)
            .child(div().flex_1().min_w_0().child(div().truncate().text_size(px(14.5)).font_weight(FontWeight::MEDIUM).text_color(rgb(if on { accent } else { theme::FG })).child(name)).child(muted(12.5).truncate().child(sub)))
            .when(!liked, |d| {
                d.child(
                    div()
                        .id(("pin", n))
                        .absolute()
                        .right(px(6.))
                        .top(px(17.))
                        .bg(rgba(0x1c1c1ff0))
                        .p(px(5.))
                        .rounded(px(8.))
                        .when(!pinned, |d| d.opacity(0.).group_hover("lib-row", |s| s.opacity(1.)))
                        .hover(|s| s.bg(rgb(0x2e2e33)))
                        .tooltip(tip(if pinned { "Unpin" } else { "Keep at the top" }))
                        .child(icon("pin", 14.).text_color(rgb(if pinned { accent } else { theme::MUTED })))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if pinned { this.settings.pins.retain(|k| *k != key) } else { this.settings.pins.push(key.clone()) }
                            this.settings.save();
                            cx.notify();
                        })),
                )
            })
    }

    pub(crate) fn rail(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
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
                .gap(px(14.))
                .px(px(12.))
                .when(small, |d| d.justify_center().px(px(0.)).tooltip(tip(label)))
                .rounded(px(12.))
                .cursor_pointer()
                .text_size(px(15.))
                .font_weight(if on { FontWeight::BOLD } else { FontWeight::MEDIUM })
                .text_color(rgb(if on { theme::FG } else { theme::MUTED }))
                .when(on, |d| d.bg(rgba(0xffffff1f)))
                .hover(|s| s.bg(rgba(theme::HOVER)).text_color(rgb(theme::FG)))
                .on_click(cx.listener(move |this, _, _, cx| this.go(p, cx)))
                .child(icon(name, 20.).text_color(rgb(if on { theme::mix(accent, 0xffffff, 0.2) } else { theme::MUTED })))
                .when(!small, |d| d.child(label))
        };
        let places = glass().flex_none().p(px(8.)).flex().flex_col().gap(px(1.)).child(nav("home", "home", Page::Home, "Home", cx)).child(nav("now", "beside", Page::Now, "Now playing", cx)).child(nav("records", "records", Page::Records, "Record store", cx)).child(nav("stats", "chart", Page::Stats, "Your listening", cx));

        let show = self.settings.lib_show.clone();
        let q = if self.lib_find && !small { self.f.library.read(cx).text().trim().to_lowercase() } else { String::new() };
        let mut items = self.items(&show);
        if !q.is_empty() {
            items.retain(|i| i.name.to_lowercase().contains(&q) || i.sub.to_lowercase().contains(&q));
        }
        if self.settings.lib_sort == "name" {
            items.sort_by_key(|i| i.name.to_lowercase());
        } else {
            // what you haven't opened yet keeps the order its service has it in
            items.sort_by_key(|i| std::cmp::Reverse(self.settings.opened.get(&i.key).copied().unwrap_or(0)));
        }
        items.sort_by_key(|i| !self.settings.pins.contains(&i.key));
        let songs = self.liked.len();
        if show == "lists" && (q.is_empty() || "liked songs".contains(&q)) {
            items.insert(0, Item { key: "liked".into(), name: "Liked songs".into(), sub: if songs == 0 { "Every song you like".into() } else { format!("{songs} song{}", if songs == 1 { "" } else { "s" }) }, art: None, to: To::Liked });
        }
        let n = items.len();
        let items = Rc::new(items);
        let grid = self.settings.lib_grid && !small;

        // the pick is underlined with a marker, the way you'd do it on paper
        let word = |k: &'static str, l: &'static str, cx: &mut Context<Self>| {
            let on = show == k;
            div()
                .id(("lib-show", k.len()))
                .px(px(6.))
                .flex()
                .flex_col()
                .items_center()
                .cursor_pointer()
                .text_size(px(13.5))
                .font_weight(if on { FontWeight::BOLD } else { FontWeight::MEDIUM })
                .text_color(rgb(if on { theme::FG } else { theme::MUTED }))
                .hover(|s| s.text_color(rgb(theme::FG)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings.lib_show = k.into();
                    this.settings.save();
                    cx.notify();
                }))
                .child(l)
                .child(gpui::svg().path("i/squiggle.svg").w(px(l.len() as f32 * 7.2)).h(px(7.)).text_color(if on { rgb(accent) } else { rgba(0) }))
        };
        let find = self.lib_find;
        let by_name = self.settings.lib_sort == "name";
        let head = div()
            .flex_none()
            .flex()
            .items_center()
            .pl(px(8.))
            .child(hand(25.).flex_1().child("library"))
            .child(round("lib-find", "search", 30., find.then_some(accent), "Find in your library").on_click(cx.listener(|this, _, window, cx| {
                this.lib_find = !this.lib_find;
                let i = this.f.library.clone();
                i.update(cx, |i, cx| {
                    i.set_text("", cx);
                    if this.lib_find {
                        i.focus(window, cx);
                    }
                });
                this.blur = !this.lib_find;
                cx.notify();
            })))
            .child(round("lib-sort", "sort", 30., by_name.then_some(accent), if by_name { "Sorted A to Z" } else { "Newest opened first" }).on_click(cx.listener(|this, _, _, cx| {
                this.settings.lib_sort = if this.settings.lib_sort == "name" { "recent" } else { "name" }.into();
                this.settings.save();
                cx.notify();
            })))
            .child(round("lib-grid", if grid { "list" } else { "grid" }, 30., None, if grid { "Show as a list" } else { "Show as covers" }).on_click(cx.listener(|this, _, _, cx| {
                this.settings.lib_grid = !this.settings.lib_grid;
                this.settings.save();
                cx.notify();
            })))
            .child(round("new-list", "plus", 30., None, "New playlist").on_click(cx.listener(|this, _, _, cx| {
                let n = this.own.len() + 1;
                this.own.push(store::OwnList { id: format!("lamp-{:x}", together::now_ms()), name: format!("mixtape {n}"), tracks: vec![] });
                this.save_own();
                if let Some(l) = this.own_as_lists().into_iter().find(|l| l.p.name == format!("mixtape {n}")) {
                    this.open_list(l, cx);
                }
            })));
        let empty = match show.as_str() {
            _ if !q.is_empty() => "Nothing by that name.",
            "lists" => "",
            _ => "Fills up from the songs you like.",
        };
        let rows = if grid { n.div_ceil(ACROSS) } else { n };
        let cell = (WIDE - 20. - 8. * (ACROSS as f32 - 1.)) / ACROSS as f32;
        let list = gpui::uniform_list(
            "lib-items",
            rows,
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|r| -> AnyElement {
                        if small {
                            let i = items[r].clone();
                            let art = this.item_art(&i, 44., cx);
                            let on = this.is_open(&i);
                            return div().w_full().h(px(54.)).flex().items_center().justify_center().child(div().id(("lib-s", r)).p(px(3.)).rounded(px(12.)).cursor_pointer().when(on, |d| d.bg(rgba(0xffffff2c))).hover(|s| s.bg(rgba(0xffffff20))).tooltip(tip(i.name.clone())).on_click(cx.listener(move |this, _, _, cx| this.open_item(&i, cx))).child(art)).into_any_element();
                        }
                        if grid {
                            let cells = (r * ACROSS..((r + 1) * ACROSS).min(items.len())).map(|k| {
                                let i = items[k].clone();
                                let art = this.item_art(&i, cell, cx);
                                let on = this.is_open(&i);
                                div().id(("lib-g", k)).rounded(px(cell * 0.18 + 2.)).border_2().border_color(if on { rgb(this.accent) } else { rgba(0) }).cursor_pointer().hover(|s| s.border_color(rgba(0xffffff50))).tooltip(tip(i.name.clone())).on_click(cx.listener(move |this, _, _, cx| this.open_item(&i, cx))).child(art)
                            });
                            return div().h(px(cell + 10.)).flex().gap(px(4.)).children(cells.collect::<Vec<_>>()).into_any_element();
                        }
                        this.item_row(r, items[r].clone(), cx).into_any_element()
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .flex_1()
        .min_h_0();
        let field = (find && !small).then(|| self.boxed(&self.f.library.clone(), window, cx).h(px(34.)));
        let words = (!small).then(|| div().flex_none().flex().gap(px(6.)).pl(px(2.)).child(word("lists", "Playlists", cx)).child(word("albums", "Albums", cx)).child(word("artists", "Artists", cx)));
        let foot = div().flex().flex_none().items_center().pt(px(4.)).border_t_1().border_color(rgba(theme::LINE)).when(small, |d| d.flex_col().gap(px(4.))).child(self.account_chip(small, cx)).child(round("rail-size", "side", 30., None, if small { "Wider" } else { "Narrower" }).on_click(cx.listener(|this, _, _, cx| {
            this.settings.rail_small = !this.settings.rail_small;
            this.settings.save();
            cx.notify();
        })));
        let shelf = glass()
            .flex_1()
            .min_h_0()
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(7.))
            .when(!small, |d| d.child(head))
            .children(field)
            .children(words)
            .when(n == 0 && !small && !empty.is_empty(), |d| d.child(muted(13.).px(px(8.)).pt(px(8.)).child(empty)))
            .child(list)
            .child(foot);
        div().w(px(if small { 72. } else { WIDE })).h_full().flex_none().flex().flex_col().gap(px(10.)).child(places).child(shelf).into_any_element()
    }
}
