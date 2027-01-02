//! The library beside every page: where you can go, and everything that's yours, as covers you'd recognise.

use crate::theme::a;
use crate::ui::*;
use crate::*;
use gpui::{linear_color_stop, linear_gradient, AnyElement, Div, FontWeight, SpringConfig, SpringState, Stateful};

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
/// A cover among covers, the space between them, and how tall a row is: as a list, as covers, and narrow.
const CELL: f32 = (WIDE - 18. - 12. - 2. * GAP) / ACROSS as f32;
const GAP: f32 = 10.;
const ROW: f32 = 58.;
const THIN: f32 = 54.;

/// What makes the library feel alive: everything glides to where it belongs, comes up under the mouse, and a cover that
/// goes somewhere else goes there as dust.
#[derive(Default)]
pub(crate) struct Lively {
    /// where every cover was drawn last, in the window
    spots: Rc<RefCell<dust::Spots>>,
    pub(crate) dust: Rc<RefCell<dust::Dust>>,
    at: HashMap<String, [SpringState; 2]>,
    to: HashMap<String, (f32, f32)>,
    /// how much it's the one that's open, and how far it's up
    on: HashMap<String, f32>,
    up: HashMap<String, f32>,
    over: Option<String>,
    held: Option<String>,
    look: (String, String, bool, bool),
    open: Option<String>,
    last: Option<Instant>,
}
const GLIDE: SpringConfig = SpringConfig::new(190., 23., 1.);

impl Lively {
    /// A frame further. `want`: who goes where. True while anything still moves.
    fn step(&mut self, look: (String, String, bool, bool), want: &[(String, f32, f32)], open: Option<String>, img: &dyn Fn(&str) -> Option<Arc<gpui::RenderImage>>) -> bool {
        let dt = self.last.replace(Instant::now()).map_or(0.016, |l| l.elapsed().as_secs_f32()).min(0.04);
        let fresh = self.look != look || self.at.is_empty();
        if fresh {
            self.look = look;
            self.at.clear();
            self.to.clear();
        }
        let still = |v: f32| SpringState { position: v, velocity: 0. };
        // who has to go far: a few of them go as dust, when everyone moves they all just glide
        let far: Vec<&(String, f32, f32)> = want.iter().filter(|(k, _, y)| self.to.get(k).is_some_and(|t| (t.1 - y).abs() > ROW * 1.5)).collect();
        if far.len() <= 3 {
            for (k, x, y) in far {
                let from = self.spots.borrow().get(k).copied();
                if let (Some(b), Some(i)) = (from, img(k)) {
                    self.dust.borrow_mut().send(b, k, &i);
                    self.at.insert(k.clone(), [still(*x), still(*y)]);
                }
            }
        } 
        if open != self.open {
            if let (Some(k), false) = (&open, fresh) {
                if self.dust.borrow().gathered(k).is_none() {
                    if let (Some(b), Some(i)) = (self.spots.borrow().get(k).copied(), img(k)) {
                        self.dust.borrow_mut().lift(b, &i);
                    }
                }
            }
            self.open = open;
        }
        let mut moving = false;
        for (k, x, y) in want {
            self.to.insert(k.clone(), (*x, *y));
            let s = self.at.entry(k.clone()).or_insert([still(*x), still(*y)]);
            for (s, to) in s.iter_mut().zip([*x, *y]) {
                *s = GLIDE.step(*s, to, dt);
                if (s.position - to).abs() < 0.3 && s.velocity.abs() < 4. { *s = still(to) } else { moving = true }
            }
            for (m, yes, pace) in [(&mut self.on, self.open.as_ref() == Some(k), 11.), (&mut self.up, self.over.as_ref() == Some(k), 15.)] {
                let goal = yes as u8 as f32;
                let v = m.get(k).copied().unwrap_or(0.);
                let n = v + (goal - v) * (1. - (-dt * pace).exp());
                if (n - goal).abs() < 0.004 {
                    if yes { m.insert(k.clone(), 1.); } else { m.remove(k); }
                } else {
                    m.insert(k.clone(), n);
                    moving = true;
                }
            }
        }
        let mut d = self.dust.borrow_mut();
        if d.alive() {
            d.step(dt, &self.spots.borrow());
            moving = true;
        }
        self.spots.borrow_mut().clear();
        if !moving {
            self.last = None;
        }
        moving
    }
    /// Over everything: what's in the air.
    pub(crate) fn air(&self) -> Option<impl IntoElement> {
        self.dust.borrow().alive().then(|| {
            let d = self.dust.clone();
            canvas(|_, _, _| {}, move |_, _, window, cx| d.borrow().paint(window, cx)).absolute().size_full()
        })
    }
    fn put(&self, k: &str) -> (f32, f32) {
        self.at.get(k).map_or((0., 0.), |s| (s[0].position, s[1].position))
    }
}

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

    /// Its cover, the way it stands right now: up under the mouse, darker toward the edges when it's the one that's open.
    fn lively_art(&mut self, i: &Item, size: f32, cx: &mut Context<Self>) -> Div {
        let round = matches!(i.to, To::Place(find::Place::Artist(_), _));
        let r = if round { size / 2. } else { size * 0.18 };
        let k = &i.key;
        let (on, up) = (self.lib.on.get(k).copied().unwrap_or(0.), self.lib.up.get(k).copied().unwrap_or(0.));
        let down = if self.lib.held.as_ref() == Some(k) { 3. } else { 0. };
        let there = self.lib.dust.borrow().gathered(k).unwrap_or(1.);
        let (spots, key) = (self.lib.spots.clone(), k.clone());
        let art = self.item_art(i, size, cx);
        let clear = |v: f32, c: u32| rgba(a(c, v.clamp(0., 1.)));
        // light running over it as the mouse comes
        let x = size * (-0.9 + 1.9 * up);
        let shine = (up * std::f32::consts::PI).sin().max(0.) * 0.30;
        div()
            .relative()
            .size(px(size))
            .flex_none()
            .child(canvas(move |b, _, _| { spots.borrow_mut().insert(key, b); }, |_, _, _, _| {}).absolute().size_full())
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(down - 3. * up))
                    .size(px(size))
                    .rounded(px(r))
                    .opacity(there)
                    .shadow(vec![shadow(a(0, 0.28 + 0.4 * up), 2. + 5. * up, 6. + 12. * up, -2.)])
                    .child(art)
                    .when(shine > 0.01, |d| {
                        d.child(div().absolute().top_0().left_0().size_full().rounded(px(r)).overflow_hidden().child(
                            div().absolute().top_0().left(px(x)).h_full().w(px(size * 0.9)).flex().child(div().flex_1().h_full().bg(linear_gradient(100., linear_color_stop(rgba(0xffffff00), 0.), linear_color_stop(clear(shine, 0xffffff), 1.)))).child(div().flex_1().h_full().bg(linear_gradient(100., linear_color_stop(clear(shine, 0xffffff), 0.), linear_color_stop(rgba(0xffffff00), 1.)))),
                        ))
                    })
                    .when(on > 0., |d| {
                        d.child(div().absolute().top_0().left_0().size_full().rounded(px(r)).shadow(vec![inner(a(0, 0.72 * on), 0., size * 0.34), inner(a(0, 0.45 * on), 0., size * 0.12)]))
                            .child(div().absolute().inset(px(-3.)).rounded(px(r + 3.)).border_2().border_color(clear(0.92 * on, 0xffffff)))
                    }),
            )
    }
    /// What every item does: open when clicked, come up under the mouse, go down when it's pressed.
    fn lively<E: gpui::StatefulInteractiveElement + gpui::InteractiveElement>(&self, e: E, i: &Item, cx: &mut Context<Self>) -> E {
        let (a, b, i) = (i.key.clone(), i.key.clone(), i.clone());
        e.on_hover(cx.listener(move |this, over: &bool, _, cx| {
            if *over { this.lib.over = Some(a.clone()) } else if this.lib.over.as_ref() == Some(&a) { (this.lib.over, this.lib.held) = (None, None) }
            cx.notify();
        }))
        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
            this.lib.held = Some(b.clone());
            cx.notify();
        }))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.lib.held = None;
            this.open_item(&i, cx)
        }))
    }

    fn item_row(&mut self, n: usize, i: Item, cx: &mut Context<Self>) -> Stateful<Div> {
        let pinned = self.settings.pins.contains(&i.key);
        let art = self.lively_art(&i, 44., cx);
        let liked = matches!(i.to, To::Liked);
        let (on, up) = (self.lib.on.get(&i.key).copied().unwrap_or(0.), self.lib.up.get(&i.key).copied().unwrap_or(0.));
        let there = self.lib.dust.borrow().gathered(&i.key).unwrap_or(1.);
        let (_, y) = self.lib.put(&i.key);
        let (key, name, sub) = (i.key.clone(), i.name.clone(), i.sub.clone());
        let row = div()
            .id(("lib", n))
            .group("lib-row")
            .relative()
            .top(px(y - n as f32 * ROW))
            .w_full()
            .h(px(ROW))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(13.))
            .cursor_pointer();
        self.lively(row, &i, cx)
            // the ground under it: no colour, a little light that falls off toward the edges
            .child(div().absolute().top(px(2.)).bottom(px(2.)).left_0().right_0().rounded(px(13.)).bg(rgba(a(0xffffff, 0.055 * up.max(on * 0.4) + 0.095 * on))).when(on > 0.02, |d| d.shadow(vec![inner(a(0, 0.5 * on), 0., 22.)])))
            .child(art)
            .child(
                div()
                    .relative()
                    .left(px(2.5 * up))
                    .flex_1()
                    .min_w_0()
                    .opacity(there)
                    .child(div().truncate().text_size(px(14.5)).font_weight(if on > 0.5 { FontWeight::BOLD } else { FontWeight::MEDIUM }).text_color(rgb(theme::FG)).child(name))
                    .child(div().text_size(px(12.5)).text_color(rgb(theme::mix(theme::MUTED, theme::FG, 0.35 * on))).truncate().child(sub)),
            )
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
                        .child(icon("pin", 14.).text_color(rgb(if pinned { theme::FG } else { theme::MUTED })))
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
        match self.settings.lib_order.as_str() {
            "name" => items.sort_by_key(|i| i.name.to_lowercase()),
            // what you haven't opened yet keeps the order its service has it in
            "opened" => items.sort_by_key(|i| std::cmp::Reverse(self.settings.opened.get(&i.key).copied().unwrap_or(0))),
            // the order your apps have it in: the newest first
            _ => {}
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
        let (order, said) = match self.settings.lib_order.as_str() {
            "name" => ("name", "A to Z"),
            "opened" => ("opened", "Last opened first"),
            _ => ("", "As in your apps"),
        };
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
            .child(round("lib-sort", "sort", 30., None, said).on_click(cx.listener(move |this, _, _, cx| {
                this.settings.lib_order = match order { "" => "opened", "opened" => "name", _ => "" }.into();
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
        let want: Vec<(String, f32, f32)> = items.iter().enumerate().map(|(k, i)| {
            let (x, y) = if grid { ((k % ACROSS) as f32 * (CELL + GAP), (k / ACROSS) as f32 * (CELL + GAP)) } else { (0., k as f32 * if small { THIN } else { ROW }) };
            (i.key.clone(), x, y)
        }).collect();
        let open = items.iter().find(|i| self.is_open(i)).map(|i| i.key.clone());
        let pics: HashMap<&str, &String> = items.iter().filter_map(|i| Some((i.key.as_str(), i.art.as_ref()?))).collect();
        let art = &self.art;
        let seen = |k: &str| pics.get(k).and_then(|u| [view::SMALL, view::MID].iter().find_map(|s| match art.get(&format!("{s} {u}")) { Some(ArtSlot::Ready(i, ..)) => Some(i.clone()), _ => None }));
        if self.lib.step((show.clone(), q.clone(), grid, small), &want, open, &seen) {
            window.request_animation_frame();
        }
        let list = gpui::uniform_list(
            "lib-items",
            rows,
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|r| -> AnyElement {
                        if small {
                            let i = items[r].clone();
                            let art = this.lively_art(&i, 42., cx);
                            let (_, y) = this.lib.put(&i.key);
                            let d = div().id(("lib-s", r)).relative().top(px(y - r as f32 * THIN)).cursor_pointer().tooltip(tip(i.name.clone()));
                            return div().w_full().h(px(THIN)).flex().items_center().justify_center().child(this.lively(d, &i, cx).child(art)).into_any_element();
                        }
                        if grid {
                            let cells = (r * ACROSS..((r + 1) * ACROSS).min(items.len())).map(|k| {
                                let i = items[k].clone();
                                let art = this.lively_art(&i, CELL, cx);
                                let (x, y) = this.lib.put(&i.key);
                                let d = div().id(("lib-g", k)).absolute().left(px(6. + x)).top(px(7. + y - r as f32 * (CELL + GAP))).size(px(CELL)).cursor_pointer().tooltip(tip(i.name.clone()));
                                this.lively(d, &i, cx).child(art)
                            });
                            return div().relative().w_full().h(px(CELL + GAP)).children(cells.collect::<Vec<_>>()).into_any_element();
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
