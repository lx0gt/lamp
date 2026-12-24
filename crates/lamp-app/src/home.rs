//! Home: a greeting, your playlists, what you've played, and every row your services put together for you.

use crate::services::job;
use crate::theme::a;
use crate::ui::*;
use crate::*;
use gpui::{AnyElement, FontWeight, ListAlignment, ListOffset, ListState};
use lamp_core::{Album, Card, Shelf};
use lamp_ytm::Chip;

/// lamp's own moods, after YouTube Music's.
const MOODS: [&str; 3] = ["late night drive", "sunset", "throwback"];
/// Rows go stale after this long.
const FRESH: Duration = Duration::from_secs(40 * 60);

#[derive(Default)]
pub(crate) struct FeedState {
    /// YouTube Music's rows, in its order
    rows: Vec<Arc<Shelf>>,
    /// Apple Music's
    picks: Vec<Arc<Shelf>>,
    chips: Vec<Chip>,
    /// the chip that's pressed, and its rows
    lit: Option<(Chip, Vec<Arc<Shelf>>)>,
    /// rows still on their way: Home's own, the chip's
    busy: [bool; 2],
    /// answers to an older question don't count
    run: [u64; 2],
    failed: Option<String>,
    at: Option<Instant>,
    /// YouTube won't have you signed in, so there's no waiting for it
    pub alone: bool,
    list: Option<(ListState, Vec<SharedString>)>,
}
impl FeedState {
    pub fn stale(&self) -> bool {
        self.at.is_none_or(|t| t.elapsed() > FRESH)
    }
    pub fn top(&self) {
        if let Some((l, _)) = &self.list {
            l.scroll_to(ListOffset { item_ix: 0, offset_in_item: px(0.) });
        }
    }
    /// The list for these rows. Only what changed is measured again, so the page stays where it was.
    fn rows_now(&mut self, keys: Vec<SharedString>) -> ListState {
        let (list, old) = self.list.get_or_insert_with(|| (ListState::new(0, ListAlignment::Top, px(500.)), vec![]));
        if *old != keys {
            let (from, to, n) = changed(old, &keys);
            list.splice(from..to, n);
            *old = keys;
        }
        list.clone()
    }
}
/// The part of `old` that has to go, and how many of `new` come instead.
fn changed<T: PartialEq>(old: &[T], new: &[T]) -> (usize, usize, usize) {
    let front = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let back = old[front..].iter().rev().zip(new[front..].iter().rev()).take_while(|(a, b)| a == b).count();
    (front, old.len() - back, new.len() - back - front)
}
/// Apple's rows between YouTube Music's: one after every three. While there's more to come, the ones left over wait.
fn woven<T: Clone>(main: &[T], other: &[T], all: bool) -> Vec<T> {
    let mut out = Vec::new();
    let mut o = other.iter();
    for (i, m) in main.iter().enumerate() {
        out.push(m.clone());
        if i % 3 == 2 {
            out.extend(o.next().cloned());
        }
    }
    if all || main.is_empty() {
        out.extend(o.cloned());
    }
    out
}
fn name_of(s: &Shelf) -> SharedString {
    format!("{} {} {}", s.from.name(), s.over, s.title).into()
}
/// Playlists other people made: their pictures are all over the place, so they get a layout of their own.
fn by_people(s: &Shelf) -> bool {
    s.cards.len() > 4 && s.cards.iter().filter(|c| matches!(c, Card::List { sub, .. } if sub.contains(" views"))).count() * 2 > s.cards.len()
}
/// "Playlist • YouTube Music" without the word everyone can see.
fn plain(sub: &str) -> String {
    let rest = ["Playlist • ", "Song • ", "Video • ", "Artist • ", "Episode • ", "Podcast • "].iter().find_map(|p| sub.strip_prefix(p));
    if matches!(sub, "Playlist" | "Artist" | "Song" | "Video") { String::new() } else { rest.unwrap_or(sub).to_string() }
}

#[derive(Clone)]
enum Row {
    Desk,
    Chips,
    News,
    Connect,
    Quick,
    Recent,
    Shelf(Arc<Shelf>, usize),
    Top,
    Everyone,
    Charts,
    Wait(usize),
    Failed(String),
}

impl Lamp {
    // ---------- getting the rows ----------

    pub(crate) fn load_feed(&mut self, cx: &mut Context<Self>) {
        // last time's rows at once
        if self.feed.rows.is_empty() {
            if let Some((rows, chips)) = store::get::<(Vec<Shelf>, Vec<Chip>)>("feed", self.whose(), 24 * 14) {
                self.feed.rows = rows.into_iter().map(Arc::new).collect();
                self.feed.chips = chips;
            }
            if let Some(p) = store::get::<Vec<Shelf>>("feed", "apple", 24 * 14).filter(|_| self.settings.apple_linked) {
                self.feed.picks = p.into_iter().map(Arc::new).collect();
            }
        }
        self.load_picks(cx);
        if self.settings.yt_linked && !self.ytm.is_signed_in() && !self.feed.alone {
            return; // the player page brings the sign-in in a moment, and this runs again
        }
        self.feed.at = Some(Instant::now());
        self.fetch_feed(None, cx);
    }
    fn whose(&self) -> &'static str {
        if self.settings.yt_linked { "mine" } else { "anyone" }
    }
    pub(crate) fn page_country(&mut self, code: Option<String>, cx: &mut Context<Self>) {
        let Some(c) = code else { return };
        if self.settings.country != c && self.ytm.set_country(&c) {
            self.settings.country = c;
            self.settings.save();
            self.load_home(cx);
        }
    }

    /// Home's rows, or a chip's: the first few at once, the rest as they come.
    fn fetch_feed(&mut self, chip: Option<Chip>, cx: &mut Context<Self>) {
        let which = chip.is_some() as usize;
        self.feed.run[which] += 1;
        self.feed.busy[which] = true;
        self.feed.failed = None;
        let run = self.feed.run[which];
        let y = self.ytm.clone();
        cx.spawn(async move |this, cx| {
            let (mut rows, mut chips, mut pages): (Vec<Arc<Shelf>>, Vec<Chip>, usize) = (vec![], vec![], 0);
            let (y1, p) = (y.clone(), chip.as_ref().map(|c| c.params.clone()));
            let mut ask = job(async move { y1.feed(p.as_deref()).await });
            loop {
                let (new, more) = match ask.await {
                    Ok(f) => {
                        if pages == 0 {
                            chips = f.chips;
                        }
                        (f.shelves, f.more)
                    }
                    Err(e) => {
                        tracing::warn!("Home, page {pages}: {e}");
                        if rows.is_empty() {
                            let _ = this.update(cx, |this, cx| {
                                if this.feed.run[which] == run {
                                    this.feed.busy[which] = false;
                                    this.feed.failed = Some(e);
                                    cx.notify();
                                }
                            });
                            return;
                        }
                        (vec![], None) // what's here is still good
                    }
                };
                pages += 1;
                for s in new {
                    if !rows.iter().any(|r| name_of(r) == name_of(&s)) {
                        rows.push(Arc::new(s));
                    }
                }
                let more = more.filter(|_| pages < 9 && rows.len() < 45);
                let (r, c, done) = (rows.clone(), chips.clone(), more.is_none());
                if !this.update(cx, |this, cx| this.fed(which, run, r, c, done, cx)).unwrap_or(false) {
                    return;
                }
                let Some(m) = more else { return };
                let y = y.clone();
                ask = job(async move { y.feed_more(&m).await });
            }
        })
        .detach();
    }
    fn fed(&mut self, which: usize, run: u64, rows: Vec<Arc<Shelf>>, chips: Vec<Chip>, done: bool, cx: &mut Context<Self>) -> bool {
        if self.feed.run[which] != run {
            return false;
        }
        self.feed.busy[which] = !done;
        if which == 1 {
            let Some(l) = &mut self.feed.lit else { return false };
            l.1 = rows;
        } else {
            // the page isn't cut short while it's being renewed
            if done || rows.len() >= self.feed.rows.len() {
                self.feed.rows = rows;
            }
            if !chips.is_empty() {
                self.feed.chips = chips;
            }
            if done && !self.feed.rows.is_empty() {
                let keep = (self.feed.rows.clone(), self.feed.chips.clone());
                let who = if self.ytm.is_signed_in() { "mine" } else { "anyone" };
                rt().spawn_blocking(move || store::put("feed", who, &(keep.0.iter().map(|r| &**r).collect::<Vec<_>>(), keep.1)));
            }
        }
        cx.notify();
        true
    }
    /// Apple Music's own Home, when it's connected.
    pub(crate) fn load_picks(&mut self, cx: &mut Context<Self>) {
        let Some(ask) = self.apple.as_ref().filter(|_| self.am_signed_in).map(|a| a.picks()) else { return };
        cx.spawn(async move |this, cx| {
            let rows = match ask.await {
                Ok(r) => r,
                Err(e) => return tracing::info!("Apple Music's Home: {e}"),
            };
            let rows: Vec<Shelf> = rows
                .into_iter()
                .map(|r| Shelf {
                    title: r.title,
                    over: r.over,
                    from: Service::AppleMusic,
                    songs: false,
                    cards: r
                        .items
                        .into_iter()
                        .map(|p| {
                            let a = p.album;
                            if p.list {
                                Card::List { id: a.id, name: a.name, sub: p.by, artwork: a.artwork }
                            } else {
                                Card::Album { sub: a.artist.clone(), album: Album { name: a.name, artist: a.artist, artwork: a.artwork, year: a.year, single: a.single } }
                            }
                        })
                        .collect(),
                })
                .collect();
            if rows.is_empty() {
                return;
            }
            store::put("feed", "apple", &rows);
            let _ = this.update(cx, |this, cx| {
                this.feed.picks = rows.into_iter().map(Arc::new).collect();
                cx.notify();
            });
        })
        .detach();
    }
    fn press_chip(&mut self, c: Chip, cx: &mut Context<Self>) {
        self.feed.run[1] += 1;
        self.feed.busy[1] = false;
        if self.feed.lit.as_ref().is_some_and(|l| l.0 == c) {
            self.feed.lit = None;
        } else {
            self.feed.lit = Some((c.clone(), vec![]));
            self.fetch_feed(Some(c), cx);
        }
        cx.notify();
    }
    /// Play a playlist from its card, without opening it.
    fn play_card(&mut self, l: List, cx: &mut Context<Self>) {
        self.toast(format!("playing {}", l.p.name), cx);
        let ask = self.ask_tracks(&l);
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(t) if !t.is_empty() => {
                    this.touch(format!("list {}", l.p.id));
                    this.play_list(t, 0, cx)
                }
                Ok(_) => this.toast("there's nothing in it lamp can play", cx),
                Err(e) => this.toast(format!("couldn't play it: {e}"), cx),
            });
        })
        .detach();
    }

    // ---------- the page ----------

    pub(crate) fn home_page(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let any = connect::SERVICES.iter().any(|s| self.connected(*s)) || self.connected(Service::Files);
        let mut rows = vec![Row::Desk];
        if self.feed.lit.is_some() || !self.feed.chips.is_empty() {
            rows.push(Row::Chips);
        }
        if self.settings.seen_version != update::CURRENT {
            rows.push(Row::News);
        }
        let busy;
        if let Some((_, r)) = &self.feed.lit {
            busy = self.feed.busy[1];
            rows.extend(r.iter().enumerate().map(|(i, s)| Row::Shelf(s.clone(), i)));
            if busy {
                rows.push(Row::Wait(if r.is_empty() { 2 } else { 1 }));
            }
        } else {
            busy = self.feed.busy[0] || (self.settings.yt_linked && self.feed.at.is_none());
            if !any {
                rows.push(Row::Connect);
            }
            if !self.liked.is_empty() || !self.lists.is_empty() || !self.own.is_empty() {
                rows.push(Row::Quick);
            }
            if self.home.as_ref().is_some_and(|h| !h.recent.is_empty()) {
                rows.push(Row::Recent);
            }
            let (main, other) = if self.connected(Service::YouTubeMusic) || self.feed.picks.is_empty() { (&self.feed.rows, &self.feed.picks) } else { (&self.feed.picks, &self.feed.rows) };
            let feed = woven(main, other, !busy);
            let none = feed.is_empty();
            rows.extend(feed.into_iter().enumerate().map(|(i, s)| Row::Shelf(s, i)));
            if busy {
                rows.push(Row::Wait(if none { 2 } else { 1 }));
            } else if let Some(h) = &self.home {
                if !h.top.is_empty() {
                    rows.push(Row::Top);
                }
                if !h.trending.is_empty() {
                    rows.push(Row::Everyone);
                }
                if !h.playlists.is_empty() {
                    rows.push(Row::Charts);
                }
            }
        }
        if let Some(e) = self.feed.failed.clone().filter(|_| !busy && !rows.iter().any(|r| matches!(r, Row::Shelf(..)))) {
            rows.push(Row::Failed(e));
        }
        let lit = self.feed.lit.as_ref().map(|l| l.0.name.clone()).unwrap_or_default();
        let keys: Vec<SharedString> = rows
            .iter()
            .map(|r| match r {
                Row::Desk => "desk".into(),
                Row::Chips => "chips".into(),
                Row::News => "news".into(),
                Row::Connect => "connect".into(),
                Row::Quick => "quick".into(),
                Row::Recent => "recent".into(),
                Row::Shelf(s, _) => format!("{lit} {}", name_of(s)).into(),
                Row::Top => "top".into(),
                Row::Everyone => "everyone".into(),
                Row::Charts => "charts".into(),
                Row::Wait(n) => format!("wait {n} {lit}").into(),
                Row::Failed(_) => "failed".into(),
            })
            .collect();
        let list = self.feed.rows_now(keys.clone());
        gpui::list(
            list,
            cx.processor(move |this, i: usize, _, cx| {
                let Some(r) = rows.get(i).cloned() else { return div().into_any_element() };
                div().w_full().pb(px(if matches!(r, Row::Desk) { 18. } else { 24. })).pr(px(4.)).child(this.home_row(r, keys[i].clone(), cx)).into_any_element()
            }),
        )
        .size_full()
        .into_any_element()
    }

    fn home_row(&mut self, r: Row, key: SharedString, cx: &mut Context<Self>) -> AnyElement {
        let accent = self.accent;
        let h = self.home.clone();
        match r {
            Row::Desk => self.home_desk(cx),
            Row::Chips => {
                let lit = self.feed.lit.as_ref().map(|l| l.0.clone());
                let theirs: Vec<AnyElement> = self
                    .feed
                    .chips
                    .iter()
                    .map(|c| {
                        let c2 = c.clone();
                        tag(SharedString::from(c.name.clone()), c.name.to_lowercase(), lit.as_ref() == Some(c), accent).on_click(cx.listener(move |this, _, _, cx| this.press_chip(c2.clone(), cx))).into_any_element()
                    })
                    .collect();
                let ours = MOODS.map(|m| tag(m, m, false, accent).on_click(cx.listener(move |this, _, _, cx| this.open_place(find::Place::Mood(m.into()), None, cx))));
                self.slides("moods", div().id("moods").flex().gap(px(9.)).py(px(4.)).children(theirs).children(ours), cx).into_any_element()
            }
            Row::News => glass()
                .rounded(px(18.))
                .pl(px(20.))
                .pr(px(12.))
                .h(px(58.))
                .flex()
                .items_center()
                .gap(px(16.))
                .child(hand(24.).flex_none().text_color(rgb(accent)).child("new in lamp"))
                .child(muted(13.5).flex_1().min_w_0().truncate().child(notes::NOTES[0].short))
                .child(button("notes", "read").on_click(cx.listener(|this, _, _, cx| {
                    this.jump = Some("what's new");
                    this.go(Page::Settings, cx);
                })))
                .child(round("seen", "x", 30., Some(theme::MUTED), "Got it").on_click(cx.listener(|this, _, _, cx| {
                    this.settings.seen_version = update::CURRENT.to_string();
                    this.settings.save();
                    cx.notify();
                })))
                .into_any_element(),
            Row::Connect => glass()
                .p(px(22.))
                .flex()
                .items_center()
                .justify_between()
                .child(hand(27.).child("connect your music"))
                .child(solid("connect", None, "connect").on_click(cx.listener(|this, _, _, cx| this.open_connect(connect::Connect::Pick, cx))))
                .into_any_element(),
            Row::Quick => self.home_quick(cx),
            Row::Recent => self.polaroid_row("recent", "played lately", &h.map(|h| h.recent.clone()).unwrap_or_default(), accent, cx).into_any_element(),
            Row::Shelf(s, i) => {
                let c = [accent, self.palette[1], self.palette[2]][i % 3];
                self.shelf_row(&s, key, c, cx)
            }
            Row::Top => self.chart("top songs", &h.map(|h| h.top.clone()).unwrap_or_default(), self.palette[1], cx).into_any_element(),
            Row::Everyone => self.chart("everyone's playing", &h.map(|h| h.trending.clone()).unwrap_or_default(), self.palette[2], cx).into_any_element(),
            Row::Charts => {
                let lists = h.map(|h| h.playlists.clone()).unwrap_or_default();
                let cards = lists.iter().enumerate().map(|(i, p)| self.square_card(i, &Card::List { id: p.id.clone(), name: p.name.clone(), sub: p.track_count.map(|n| format!("{n} songs")).unwrap_or_default(), artwork: p.artwork.clone() }, Service::YouTubeMusic, cx)).collect();
                self.strip("lists", section("charts", accent), cards, 188., cx).into_any_element()
            }
            Row::Wait(n) => div()
                .flex()
                .flex_col()
                .gap(px(30.))
                .children((0..n).map(|r| div().flex().gap(px(16.)).overflow_hidden().children((0..8).map(|i| ghost(("hg", r * 10 + i), Some(172.), 172., 18.)))))
                .into_any_element(),
            Row::Failed(e) => div()
                .child(hand(26.).child("couldn't load this"))
                .child(muted(13.).child(e))
                .child(div().pt(px(10.)).flex().child(button("retry", "try again").on_click(cx.listener(|this, _, _, cx| match this.feed.lit.clone() {
                    Some((c, _)) => {
                        this.fetch_feed(Some(c), cx);
                        cx.notify();
                    }
                    None => {
                        this.load_home(cx);
                        cx.notify();
                    }
                }))))
                .into_any_element(),
        }
    }

    /// The desk: a greeting in the lamplight, and the last thing you had on.
    fn home_desk(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let accent = self.accent;
        let hour = {
            use chrono::Timelike;
            chrono::Local::now().hour()
        };
        let hi = match hour {
            5..=11 => "good morning",
            12..=16 => "good afternoon",
            17..=21 => "good evening",
            _ => "it's past midnight",
        };
        let name = self.settings.name.trim().to_lowercase();
        let hi = if name.is_empty() { hi.to_string() } else { format!("{hi}, {name}") };
        let last = self.queue.current().or_else(|| self.home.as_ref().and_then(|h| h.recent.first().or(h.top.first()))).cloned();
        let playing_now = self.queue.current().is_some();
        // beside an open panel there's room for the greeting only
        let spot = last.filter(|_| self.wide >= 460.).map(|t| {
            let cover = self.art(t.artwork.as_ref(), 84., 12., cx);
            let t2 = t.clone();
            div()
                .id("spot")
                .flex()
                .flex_none()
                .items_center()
                .gap(px(18.))
                .max_w(px(self.wide * 0.46).min(px(420.)))
                .p(px(10.))
                .pr(px(20.))
                .rounded(px(20.))
                .cursor_pointer()
                .hover(|s| s.bg(rgba(theme::HOVER)))
                .on_click(cx.listener(move |this, _, _, cx| if this.parked.is_some() { this.toggle(cx) } else if playing_now { this.go(Page::Now, cx) } else { this.play_one(t2.clone(), cx) }))
                .child(cover.shadow(vec![shadow(0x000000a0, 14., 30., -10.), shadow(a(accent, 0.5), 0., 40., -8.)]))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(hand(17.).text_color(rgb(accent)).child(if self.parked.is_some() { "where you left off" } else if playing_now { "now playing" } else { "last played" }))
                        .child(div().text_size(px(19.)).font_weight(FontWeight::BOLD).line_clamp(2).text_ellipsis().child(t.title.clone()))
                        .child(muted(13.).truncate().child(t.artist_line())),
                )
        });
        div()
            .w_full()
            .pt(px(8.))
            .pl(px(6.))
            .min_h(px(108.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(24.))
            .child(hand(if self.wide < 460. { 36. } else if self.wide < 780. { 46. } else { 58. }).flex_1().min_w(px(200.)).child(hi))
            .children(spot)
            .into_any_element()
    }

    /// Quick ways in: your playlists, two rows of them.
    fn home_quick(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut quick = self.own_as_lists();
        quick.extend(self.lists.iter().take(8).cloned());
        let mut tiles: Vec<AnyElement> = Vec::new();
        if !self.liked.is_empty() {
            let heart = div().size(px(58.)).flex_none().flex().items_center().justify_center().rounded(px(13.)).bg(gpui::linear_gradient(140., gpui::linear_color_stop(rgb(self.accent), 0.), gpui::linear_color_stop(rgb(self.palette[2]), 1.))).child(icon("heart", 24.).text_color(rgb(theme::INK)));
            tiles.push(self.tile("q-liked", heart, "Liked songs".into()).on_click(cx.listener(|this, _, _, cx| this.go(Page::Library, cx))).into_any_element());
        }
        let left = 8 - tiles.len();
        for (i, l) in quick.into_iter().take(left).enumerate() {
            let c = self.art(l.p.artwork.as_ref(), 58., 13., cx);
            tiles.push(self.tile(("q", i), c, l.p.name.clone()).on_click(cx.listener(move |this, _, _, cx| this.open_list(l.clone(), cx))).into_any_element());
        }
        div().grid().grid_cols(if self.wide < 520. { 2 } else { 4 }).gap(px(12.)).children(tiles).into_any_element()
    }

    // ---------- a row from a service ----------

    fn shelf_row(&mut self, s: &Shelf, key: SharedString, c: u32, cx: &mut Context<Self>) -> AnyElement {
        let both = !self.feed.picks.is_empty() && !self.feed.rows.is_empty();
        let title = div()
            .flex()
            .flex_col()
            .when(!s.over.is_empty(), |d| d.child(muted(12.5).child(s.over.clone())))
            .child(div().flex().gap(px(10.)).child(section(s.title.to_lowercase(), c)).when(both, |d| d.child(view::badge("from", s.from, 15.).mt(px(9.)))));
        if s.songs {
            let n = if self.wide < 780. { 2. } else { 3. };
            let w = ((self.wide - 16. * (n - 1.)) / n).clamp(260., 440.);
            let cells: Vec<AnyElement> = s.cards.iter().enumerate().map(|(i, card)| match card {
                Card::Song { track, .. } => self.song_cell(i, track, None, cx),
                other => self.line_card(i, other, s.from, cx),
            }).collect();
            return self.strip(key, title, columns(cells, 4, w, 0.), (w + 16.) * n / 3., cx).into_any_element();
        }
        if by_people(s) {
            let w = ((self.wide - 252. - 32.) / if self.wide < 900. { 1.6 } else { 3. }).clamp(240., 330.);
            let first = self.big_card(&s.cards[0], s.from, cx);
            let rest: Vec<AnyElement> = s.cards.iter().enumerate().skip(1).map(|(i, c)| self.line_card(i, c, s.from, cx)).collect();
            let mut all = vec![first];
            all.extend(columns(rest, 3, w, 9.));
            return self.strip(key, title, all, w + 16., cx).into_any_element();
        }
        let wide = s.cards.iter().filter(|c| matches!(c, Card::Song { wide: true, .. })).count() * 2 > s.cards.len();
        let cards = s.cards.iter().enumerate().map(|(i, c)| if wide { self.wide_card(i, c, s.from, cx) } else { self.square_card(i, c, s.from, cx) }).collect();
        self.strip(key, title, cards, if wide { 280. } else { 188. }, cx).into_any_element()
    }

    /// What pressing a card does.
    fn open_card(&mut self, c: &Card, from: Service, cx: &mut Context<Self>) {
        match c {
            Card::Song { track, .. } => self.play_one(track.clone(), cx),
            Card::List { .. } => {
                if let Some(l) = as_list(c, from) {
                    self.open_list(l, cx)
                }
            }
            Card::Album { album, .. } => self.open_place(find::Place::Album { name: album.name.clone(), artist: album.artist.clone() }, Some(from), cx),
            Card::Artist { name, .. } => self.open_place(find::Place::Artist(name.clone()), Some(from), cx),
        }
    }
    /// The button that plays a card's playlist, seen when the pointer is on the card.
    fn play_it(&self, c: &Card, from: Service, size: f32, cx: &mut Context<Self>) -> Option<gpui::Stateful<gpui::Div>> {
        let l = as_list(c, from);
        if l.is_none() && !matches!(c, Card::Song { .. }) {
            return None;
        }
        Some(
            div().id("go").size(px(size)).flex_none().rounded_full().bg(rgb(theme::FG)).flex().items_center().justify_center().opacity(0.).group_hover("card", |s| s.opacity(1.)).active(|s| s.opacity(0.7)).child(icon("play", size * 0.45).text_color(rgb(theme::INK))).when_some(l, |d, l| {
                d.on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.play_card(l.clone(), cx);
                }))
            }),
        )
    }
    /// A picture, and its name under it.
    fn card_with(&mut self, i: usize, w: f32, pic: gpui::Div, c: &Card, from: Service, cx: &mut Context<Self>) -> AnyElement {
        let (c2, track) = (c.clone(), if let Card::Song { track, .. } = c { Some(track.clone()) } else { None });
        let artist = matches!(c, Card::Artist { .. });
        let on = track.as_ref().is_some_and(|t| self.queue.current().is_some_and(|q| q.id == t.id));
        let play = self.play_it(c, from, 40., cx);
        div()
            .id(i)
            .group("card")
            .w(px(w))
            .flex_none()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.open_card(&c2, from, cx)))
            .when_some(track, |d, t| d.on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, _, cx| this.song_menu(&t, e, cx))))
            .when(artist, |d| d.text_center())
            .child(
                pic.relative()
                    .shadow(vec![shadow(0x00000090, 14., 30., -12.)])
                    .when(!artist, |d| d.child(scrim().opacity(0.).group_hover("card", |s| s.opacity(1.))))
                    .children(play.map(|p| div().absolute().right(px(10.)).bottom(px(10.)).child(p))),
            )
            .child(div().pt(px(10.)).text_size(px(13.5)).font_weight(FontWeight::MEDIUM).line_clamp(2).text_ellipsis().when(on, |d| d.text_color(rgb(self.accent))).child(title(c)))
            .child(muted(12.).truncate().child(under(c)))
            .into_any_element()
    }
    fn square_card(&mut self, i: usize, c: &Card, from: Service, cx: &mut Context<Self>) -> AnyElement {
        let pic = self.art(picture(c), 172., if matches!(c, Card::Artist { .. }) { 86. } else { 18. }, cx);
        self.card_with(i, 172., pic, c, from, cx)
    }
    /// Videos: 16:9, as they are.
    fn wide_card(&mut self, i: usize, c: &Card, from: Service, cx: &mut Context<Self>) -> AnyElement {
        let img_ = self.cover(picture(c), art::WIDE + 480, cx);
        let pic = div().w(px(264.)).h(px(148.5)).rounded(px(16.)).overflow_hidden().bg(rgba(0xffffff12)).children(img_.map(|i| img(i).size_full().rounded(px(16.))));
        self.card_with(i, 264., pic, c, from, cx)
    }
    /// The first of other people's playlists: big, with its name on the picture.
    fn big_card(&mut self, c: &Card, from: Service, cx: &mut Context<Self>) -> AnyElement {
        let c2 = c.clone();
        let play = self.play_it(c, from, 44., cx);
        self.art(picture(c), 252., 20., cx)
            .id("first")
            .group("card")
            .relative()
            .cursor_pointer()
            .shadow(vec![shadow(0x00000090, 14., 30., -12.)])
            .on_click(cx.listener(move |this, _, _, cx| this.open_card(&c2, from, cx)))
            .child(scrim().rounded(px(20.)))
            .child(
                div()
                    .absolute()
                    .left(px(16.))
                    .right(px(14.))
                    .bottom(px(13.))
                    .child(hand(25.).line_height(px(27.)).line_clamp(2).text_ellipsis().child(title(c)))
                    .child(muted(12.).truncate().child(under(c))),
            )
            .children(play.map(|p| div().absolute().right(px(12.)).top(px(12.)).child(p)))
            .into_any_element()
    }
    /// A small picture and two lines.
    fn line_card(&mut self, i: usize, c: &Card, from: Service, cx: &mut Context<Self>) -> AnyElement {
        let c2 = c.clone();
        let pic = self.art(picture(c), 60., if matches!(c, Card::Artist { .. }) { 30. } else { 12. }, cx);
        let play = self.play_it(c, from, 34., cx);
        div()
            .id(i)
            .group("card")
            .relative()
            .h(px(78.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(13.))
            .rounded(px(18.))
            .cursor_pointer()
            .bg(rgba(0xffffff0c))
            .hover(|s| s.bg(rgba(theme::HOVER)))
            .active(|s| s.bg(rgba(theme::PRESSED)))
            .on_click(cx.listener(move |this, _, _, cx| this.open_card(&c2, from, cx)))
            .child(pic)
            .child(div().flex_1().min_w_0().child(div().text_size(px(13.5)).font_weight(FontWeight::MEDIUM).line_clamp(2).text_ellipsis().child(title(c))).child(muted(12.).truncate().child(under(c))))
            .children(play.map(|p| div().absolute().right(px(12.)).top(px(22.)).child(p)))
            .into_any_element()
    }
}

/// Cells one under the other, `n` to a column.
fn columns(cells: Vec<AnyElement>, n: usize, w: f32, gap: f32) -> Vec<AnyElement> {
    let mut out: Vec<Vec<AnyElement>> = Vec::new();
    for (i, c) in cells.into_iter().enumerate() {
        if i % n == 0 {
            out.push(vec![]);
        }
        out.last_mut().unwrap().push(c);
    }
    out.into_iter().map(|c| div().w(px(w)).flex_none().flex().flex_col().gap(px(gap)).children(c).into_any_element()).collect()
}
fn as_list(c: &Card, from: Service) -> Option<List> {
    let Card::List { id, name, artwork, .. } = c else { return None };
    Some(List { p: PlaylistSummary { id: id.clone(), name: name.clone(), artwork: artwork.clone(), track_count: None }, from: From::On(from) })
}
fn picture(c: &Card) -> Option<&String> {
    match c {
        Card::Song { track, .. } => track.artwork.as_ref(),
        Card::List { artwork, .. } | Card::Artist { artwork, .. } => artwork.as_ref(),
        Card::Album { album, .. } => album.artwork.as_ref(),
    }
}
fn title(c: &Card) -> String {
    match c {
        Card::Song { track, .. } => track.title.clone(),
        Card::List { name, .. } | Card::Artist { name, .. } => name.clone(),
        Card::Album { album, .. } => album.name.clone(),
    }
}
fn under(c: &Card) -> String {
    match c {
        Card::Song { sub, .. } | Card::List { sub, .. } | Card::Album { sub, .. } | Card::Artist { sub, .. } => plain(sub),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_change_in_place() {
        // more rows at the end: nothing before them is touched
        assert_eq!(changed(&["a", "b", "wait"], &["a", "b", "c", "d", "wait"]), (2, 2, 2));
        assert_eq!(changed(&["a", "b", "c"], &["a", "c"]), (1, 2, 0));
        assert_eq!(changed(&[] as &[&str], &["a"]), (0, 0, 1));
        assert_eq!(changed(&["a", "a"], &["a"]), (1, 2, 0));
        assert_eq!(changed(&["a", "x", "b"], &["a", "y", "z", "b"]), (1, 2, 2));
    }
    #[test]
    fn two_services_share_the_page() {
        assert_eq!(woven(&[1, 2, 3, 4], &[10, 20], false), [1, 2, 3, 10, 4]);
        assert_eq!(woven(&[1, 2, 3, 4], &[10, 20], true), [1, 2, 3, 10, 4, 20]);
        assert_eq!(woven(&[], &[10], false), [10]);
    }
    #[test]
    fn words_under_a_card() {
        assert_eq!(plain("Playlist • YouTube Music"), "YouTube Music");
        assert_eq!(plain("Playlist"), "");
        assert_eq!(plain("Album • Radiohead"), "Album • Radiohead");
        assert_eq!(plain("xnite • 41K views"), "xnite • 41K views");
    }
}
