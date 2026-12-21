//! The island: a small always-on-top player that floats over everything, top centre.
//! It's a view of the same Lamp state as the main window, so both always agree.

use crate::{theme, ArtSlot, Lamp};
use gpui::{
    div, img, point, prelude::*, px, relative, rgb, rgba, size, App, Bounds, Context, Entity, Subscription, Task,
    Window, WindowBackgroundAppearance, WindowBounds, WindowControlArea, WindowDecorations, WindowHandle, WindowKind,
    WindowOptions,
};

pub struct Island {
    lamp: Entity<Lamp>,
    _watch: Subscription,
}

const W: f32 = 380.;
const H: f32 = 72.;

pub fn open(lamp: Entity<Lamp>, cx: &mut App) -> Task<anyhow::Result<WindowHandle<Island>>> {
    let origin = cx
        .primary_display()
        .map(|d| {
            let b = d.bounds();
            point(b.origin.x + (b.size.width - px(W)) / 2., b.origin.y + px(14.))
        })
        .unwrap_or_else(|| point(px(200.), px(14.)));
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds { origin, size: size(px(W), px(H)) })),
            titlebar: None,
            kind: WindowKind::PopUp,
            is_resizable: false,
            is_minimizable: false,
            focus: false,
            window_background: WindowBackgroundAppearance::Transparent,
            window_decorations: Some(WindowDecorations::Client),
            app_id: Some("com.midnite.lamp.island".into()),
            ..Default::default()
        },
        move |_, cx| {
            cx.new(|cx| {
                let watch = cx.observe(&lamp, |_, _, cx| cx.notify());
                Island { lamp, _watch: watch }
            })
        },
    )
}

impl Render for Island {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = self.lamp.read(cx);
        let accent = l.accent;
        let t = l.queue.current().cloned();
        let playing = l.playing;
        let frac = if l.dur > 0. { (l.pos / l.dur).clamp(0., 1.) } else { 0. };
        let art = t.as_ref().and_then(|t| t.artwork.as_ref()).and_then(|u| l.art.get(u)).and_then(|a| match a {
            ArtSlot::Ready(i, _) => Some(i.clone()),
            _ => None,
        });
        let btn = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .size(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .text_color(rgb(theme::TEXT))
                .hover(|s| s.bg(rgba(theme::HOVER)))
                .child(label)
        };
        let lamp = self.lamp.clone();
        let (l1, l2, l3) = (lamp.clone(), lamp.clone(), lamp);
        div()
            .size_full()
            .rounded(px(18.))
            .overflow_hidden()
            .bg(rgba(0x0d0d12f2))
            .border_1()
            .border_color(rgba(theme::LINE))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.))
                    .px(px(10.))
                    .child(
                        // art + words: drag the island from here
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.))
                            .window_control_area(WindowControlArea::Drag)
                            .child(
                                div()
                                    .size(px(48.))
                                    .flex_none()
                                    .rounded(px(10.))
                                    .overflow_hidden()
                                    .bg(rgba(theme::LINE))
                                    .when_some(art, |d, a| d.child(img(a).size_full())),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(div().truncate().text_sm().text_color(rgb(theme::TEXT)).child(t.as_ref().map(|t| t.title.clone()).unwrap_or_else(|| "midnite lamp".into())))
                                    .child(div().truncate().text_xs().text_color(rgb(theme::DIM)).child(t.as_ref().map(|t| t.artist_line()).unwrap_or_default())),
                            ),
                    )
                    .child(btn("i-prev", "⏮").on_click(move |_, _, cx| l1.update(cx, |l, cx| l.previous(cx))))
                    .child(btn("i-play", if playing { "⏸" } else { "▶" }).on_click(move |_, _, cx| l2.update(cx, |l, cx| l.toggle(cx))))
                    .child(btn("i-next", "⏭").on_click(move |_, _, cx| l3.update(cx, |l, cx| l.next(false, cx)))),
            )
            .child(div().h(px(3.)).w_full().bg(rgba(theme::LINE)).child(div().h_full().w(relative(frac as f32)).bg(rgb(accent))))
    }
}
