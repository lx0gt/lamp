//! midnite lamp: the GPUI app.
//!
//! Phase 0: the window shell (frameless, blurred, lamp's own title bar, sidebar and now-playing bar).
//! Phase 1 wires the player in; Phase 2 fills it with YouTube Music.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui::{
    div, prelude::*, px, rgb, rgba, size, App, Bounds, Context, Hsla, SharedString, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowControlArea, WindowDecorations, WindowOptions,
};
use gpui_platform::application;
use lamp_core::Service;

/// lamp's colours. The accent will follow the album art (Phase 1); this is the resting one.
mod theme {
    pub const PANEL: u32 = 0x12121acc; // rgba: dark, a little see-through so the blur shows
    pub const PANEL_SOLID: u32 = 0x16161f;
    pub const TEXT: u32 = 0xe8e8ee;
    pub const DIM: u32 = 0x8a8a99;
    pub const LINE: u32 = 0xffffff14;
    pub const ACCENT: u32 = 0xffb86b;
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Search,
    Library,
}

struct Lamp {
    page: Page,
    service: Service,
}

impl Lamp {
    fn title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, label: &'static str, area: WindowControlArea, hover: Hsla| {
            div()
                .id(id)
                .w(px(46.))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(theme::DIM))
                .hover(move |s| s.bg(hover).text_color(rgb(theme::TEXT)))
                .window_control_area(area)
                .child(label)
        };
        let _ = cx;
        div()
            .h(px(38.))
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .pl(px(16.))
                    .gap(px(8.))
                    .window_control_area(WindowControlArea::Drag)
                    .child(div().size(px(10.)).rounded_full().bg(rgb(theme::ACCENT)))
                    .child(div().text_sm().text_color(rgb(theme::DIM)).child("midnite lamp")),
            )
            .child(button("min", "—", WindowControlArea::Min, rgba(theme::LINE).into()))
            .child(button("max", "▢", WindowControlArea::Max, rgba(theme::LINE).into()))
            .child(button("close", "✕", WindowControlArea::Close, rgb(0xe81123).into()))
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let nav = |this: &Self, id: &'static str, page: Page, label: &'static str, cx: &mut Context<Self>| {
            let active = this.page == page;
            div()
                .id(id)
                .px(px(12.))
                .py(px(8.))
                .rounded(px(8.))
                .cursor_pointer()
                .text_color(rgb(if active { theme::TEXT } else { theme::DIM }))
                .when(active, |d| d.bg(rgba(theme::LINE)))
                .hover(|s| s.text_color(rgb(theme::TEXT)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.page = page;
                    cx.notify();
                }))
                .child(label)
        };
        let svc = |this: &Self, id: &'static str, s: Service, ready: bool, cx: &mut Context<Self>| {
            let active = this.service == s;
            div()
                .id(id)
                .px(px(12.))
                .py(px(6.))
                .rounded(px(8.))
                .flex()
                .justify_between()
                .text_sm()
                .text_color(rgb(if active { theme::ACCENT } else { theme::DIM }))
                .when(ready, |d| {
                    d.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| {
                        this.service = s;
                        cx.notify();
                    }))
                })
                .child(s.name())
                .when(!ready, |d| d.child(div().text_xs().child("soon")))
        };
        div()
            .w(px(220.))
            .h_full()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(12.))
            .border_r_1()
            .border_color(rgba(theme::LINE))
            .child(nav(self, "home", Page::Home, "Home", cx))
            .child(nav(self, "search", Page::Search, "Search", cx))
            .child(nav(self, "library", Page::Library, "Library", cx))
            .child(div().h(px(20.)))
            .child(div().px(px(12.)).text_xs().text_color(rgb(theme::DIM)).child("SOURCE"))
            .child(svc(self, "ytm", Service::YouTubeMusic, true, cx))
            .child(svc(self, "sp", Service::Spotify, false, cx))
            .child(svc(self, "am", Service::AppleMusic, false, cx))
    }

    fn content(&self) -> impl IntoElement {
        let (title, note): (&str, SharedString) = match self.page {
            Page::Home => ("Home", format!("Your {} home lands here in Phase 2.", self.service.name()).into()),
            Page::Search => ("Search", "Search lands in Phase 2.".into()),
            Page::Library => ("Library", "Liked songs and playlists land in Phase 2.".into()),
        };
        div()
            .flex_1()
            .h_full()
            .p(px(32.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().text_3xl().text_color(rgb(theme::TEXT)).child(title))
            .child(div().text_color(rgb(theme::DIM)).child(note))
    }

    fn now_playing(&self) -> impl IntoElement {
        div()
            .h(px(76.))
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(14.))
            .px(px(16.))
            .border_t_1()
            .border_color(rgba(theme::LINE))
            .bg(rgb(theme::PANEL_SOLID))
            .child(div().size(px(48.)).rounded(px(6.)).bg(rgba(theme::LINE)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_color(rgb(theme::TEXT)).child("Nothing playing"))
                    .child(div().text_sm().text_color(rgb(theme::DIM)).child("Pick a song to start")),
            )
            .child(div().flex_1())
            .child(div().text_xl().text_color(rgb(theme::DIM)).child("⏮   ▶   ⏭"))
            .child(div().flex_1())
    }
}

impl Render for Lamp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgba(theme::PANEL))
            .text_color(rgb(theme::TEXT))
            .child(self.title_bar(cx))
            .child(div().flex_1().flex().flex_row().child(self.sidebar(cx)).child(self.content()))
            .child(self.now_playing())
    }
}

fn main() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1360.), px(820.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("midnite lamp".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                window_background: WindowBackgroundAppearance::MicaBackdrop,
                window_decorations: Some(WindowDecorations::Client),
                window_min_size: Some(size(px(900.), px(600.))),
                app_id: Some("com.midnite.lamp".into()),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Lamp { page: Page::Home, service: Service::YouTubeMusic }),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
