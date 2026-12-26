//! The pieces every page is built from.

use crate::theme::{self, a};
use gpui::{
    div, ease_out_quint, linear_color_stop, linear_gradient, prelude::*, px, relative, rgb, rgba, svg, Animation, AnimationExt, AnyElement, AnyView, App,
    BoxShadow, ClickEvent, Context, Div, ElementId, FontWeight, Hsla, MouseButton, Render, SharedString, Stateful, Window,
};
use std::time::Duration;

/// Why something didn't load, in words that mean something. What only its maker understands goes to the log.
pub fn why(e: &str) -> String {
    let inner = ["extraction", "invalid data", "error", "http", "json", "status", "missing field", "os "].iter().any(|w| e.to_lowercase().contains(w));
    if inner { "couldn't load it".into() } else { format!("couldn't load it: {e}") }
}
pub fn icon(name: &str, size: f32) -> gpui::Svg {
    svg().path(SharedString::from(format!("i/{name}.svg"))).size(px(size)).flex_none().text_color(rgb(theme::FG))
}

pub fn shadow(color: u32, y: f32, blur: f32, spread: f32) -> BoxShadow {
    BoxShadow { color: Hsla::from(rgba(color)), offset: gpui::point(px(0.), px(y)), blur_radius: px(blur), spread_radius: px(spread), inset: false }
}
pub fn inner(color: u32, y: f32, blur: f32) -> BoxShadow {
    BoxShadow { color: Hsla::from(rgba(color)), offset: gpui::point(px(0.), px(y)), blur_radius: px(blur), spread_radius: px(0.), inset: true }
}

/// Handwriting, for the words that matter.
pub fn hand(size: f32) -> Div {
    div().font_family(theme::HAND).text_size(px(size)).line_height(relative(1.05))
}
pub fn muted(size: f32) -> Div {
    div().text_size(px(size)).text_color(rgb(theme::MUTED))
}

/// A glass panel: tinted, lit along its top edge.
pub fn glass() -> Div {
    div()
        .bg(rgba(theme::GLASS))
        .border_1()
        .border_color(rgba(theme::LINE))
        .rounded(px(22.))
        .shadow(vec![shadow(0x00000066, 18., 44., -14.), inner(0xffffff1c, 1., 0.)])
}
/// The same for things that float over everything.
pub fn sheet() -> Div {
    div()
        .bg(rgba(theme::GLASS_DEEP))
        .border_1()
        .border_color(rgba(theme::STROKE))
        .rounded(px(18.))
        .shadow(vec![shadow(0x000000a6, 24., 60., -12.), inner(0xffffff1c, 1., 0.)])
        .occlude()
}

/// A small line of text that appears when you rest on something.
pub struct Tip(pub SharedString);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().pt(px(6.)).font_family(theme::SANS).child(
            div().px(px(10.)).py(px(5.)).rounded(px(9.)).bg(rgba(theme::GLASS_DEEP)).border_1().border_color(rgba(theme::STROKE)).text_size(px(12.)).text_color(rgb(theme::FG)).child(self.0.clone()),
        )
    }
}
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let t = text.into();
    move |_, cx| cx.new(|_| Tip(t.clone())).into()
}

pub type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A round icon button. `on`: lit in the song's colour.
pub fn round(id: impl Into<ElementId>, name: &str, size: f32, on: Option<u32>, hint: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .hover(|s| s.bg(rgba(theme::HOVER)))
        .active(|s| s.bg(rgba(theme::PRESSED)).opacity(0.75))
        .tooltip(tip(hint))
        // lit in the song's colour also means a lit ground, so "on" shows without knowing the colour
        .when(on.is_some_and(|c| !matches!(c, theme::FG | theme::MUTED | theme::DIM | 0x5e5e66)), |d| d.bg(rgba(a(on.unwrap_or(0), 0.2))))
        .child(icon(name, size * 0.52).text_color(rgb(on.unwrap_or(theme::FG))))
}

/// A round button there's nothing behind at the moment.
pub fn off(id: impl Into<ElementId>, name: &str, size: f32, hint: &'static str) -> Stateful<Div> {
    div().id(id).size(px(size)).flex_none().flex().items_center().justify_center().opacity(0.26).tooltip(tip(hint)).child(icon(name, size * 0.52).text_color(rgb(theme::FG)))
}

/// A round button that's switched on or off: on, it's filled with the song's colour.
pub fn lit(id: impl Into<ElementId>, name: &str, size: f32, on: bool, accent: u32, hint: &'static str) -> Stateful<Div> {
    if !on {
        return round(id, name, size, None, hint);
    }
    let up = theme::mix(accent, 0xffffff, 0.25);
    div()
        .id(id)
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .bg(rgb(accent))
        .hover(move |s| s.bg(rgb(up)))
        .active(|s| s.opacity(0.75))
        .tooltip(tip(hint))
        .child(icon(name, size * 0.52).text_color(rgb(theme::INK)))
}

/// A button with words on it.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .h(px(34.))
        .px(px(15.))
        .rounded(px(12.))
        .bg(rgba(theme::PRESSED))
        .border_1()
        .border_color(rgba(theme::LINE))
        .cursor_pointer()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(theme::FG))
        .hover(|s| s.bg(rgba(0xffffff30)))
        .active(|s| s.opacity(0.7))
        .child(label.into())
}
/// The one button on a page that matters most: paper white, dark ink, handwritten.
pub fn solid(id: impl Into<ElementId>, name: Option<&str>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .h(px(40.))
        .px(px(20.))
        .rounded(px(14.))
        .bg(rgb(theme::FG))
        .cursor_pointer()
        .font_family(theme::HAND)
        .text_size(px(20.))
        .text_color(rgb(theme::INK))
        .shadow(vec![shadow(0x00000066, 6., 18., -6.)])
        .hover(|s| s.bg(rgb(0xffffff)))
        .active(|s| s.opacity(0.8))
        .when_some(name, |d, n| d.child(icon(n, 18.).text_color(rgb(theme::INK))))
        .child(label.into())
}

/// lamp's mood tags: a dashed outline drawn by hand, filled with light when chosen.
pub fn tag(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool, accent: u32) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(36.))
        .px(px(16.))
        .flex()
        .items_center()
        .rounded(px(13.))
        .border_1()
        .font_family(theme::HAND)
        .text_size(px(18.))
        .cursor_pointer()
        .map(|d| {
            if on {
                d.border_color(rgb(accent)).bg(rgba(a(accent, 0.26))).shadow(vec![shadow(a(accent, 0.45), 0., 18., -4.)])
            } else {
                d.border_dashed().border_color(rgba(0xffffff47)).text_color(rgb(theme::MUTED)).hover(|s| s.bg(rgba(theme::HOVER)).text_color(rgb(theme::FG)))
            }
        })
        .active(|s| s.opacity(0.75))
        .child(label.into())
}

/// A row of choices; the chosen one is raised.
pub fn segments(id: &'static str, choices: &[(&'static str, &'static str)], chosen: &str, pick: impl Fn(&'static str, &mut Window, &mut App) + Clone + 'static) -> Div {
    div().flex().flex_none().p(px(3.)).gap(px(2.)).rounded(px(13.)).bg(rgba(0x00000040)).border_1().border_color(rgba(theme::LINE)).children(choices.iter().map(|(key, label)| {
        let (key, on, pick) = (*key, *key == chosen, pick.clone());
        div()
            .id((id, key.as_ptr() as usize))
            .px(px(12.))
            .h(px(28.))
            .flex()
            .items_center()
            .rounded(px(10.))
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .text_color(rgb(if on { theme::FG } else { theme::MUTED }))
            .when(on, |d| d.bg(rgba(0xffffff2e)).shadow(vec![shadow(0x00000050, 1., 4., 0.), inner(0xffffff22, 1., 0.)]))
            .hover(|s| s.text_color(rgb(theme::FG)))
            .on_click(move |_, w, cx| pick(key, w, cx))
            .child(*label)
    }))
}

/// An on/off switch.
pub fn switch(id: impl Into<ElementId>, on: bool, accent: u32) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(42.))
        .h(px(25.))
        .flex_none()
        .p(px(2.))
        .rounded_full()
        .cursor_pointer()
        .bg(if on { rgb(accent) } else { rgba(0xffffff2a) })
        .flex()
        .when(on, |d| d.justify_end())
        .child(div().size(px(21.)).rounded_full().bg(rgb(0xffffff)).shadow(vec![shadow(0x00000059, 2., 5., 0.)]))
}

/// "Looks like this, but it isn't here yet."
pub fn ghost(id: impl Into<ElementId>, w: Option<f32>, h: f32, r: f32) -> AnyElement {
    div()
        .when_some(w, |d, w| d.w(px(w)))
        .when(w.is_none(), |d| d.w_full())
        .h(px(h))
        .flex_none()
        .rounded(px(r))
        .bg(rgba(0xffffff14))
        .with_animation(id, Animation::new(Duration::from_millis(1500)).repeat().with_max_fps(20.), |d, t| d.opacity(0.45 + 0.55 * (t * std::f32::consts::TAU).cos().abs()))
        .into_any_element()
}
pub fn ghost_rows(id: &'static str, n: usize) -> Div {
    div().flex().flex_col().gap(px(6.)).children((0..n).map(|i| {
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .h(px(54.))
            .px(px(10.))
            .child(ghost((id, i * 3), Some(42.), 42., 9.))
            .child(div().flex().flex_col().gap(px(7.)).child(ghost((id, i * 3 + 1), Some(150. + (i * 47 % 90) as f32), 11., 5.)).child(ghost((id, i * 3 + 2), Some(90. + (i * 31 % 60) as f32), 9., 5.)))
    }))
}

/// Things arrive: a short rise and fade.
pub fn arrive<E: IntoElement + gpui::Styled + 'static>(id: impl Into<ElementId>, e: E) -> AnyElement {
    e.with_animation(id, Animation::new(Duration::from_millis(420)).with_easing(ease_out_quint()), |e, t| e.opacity(t).mt(px(12. * (1. - t)))).into_any_element()
}

/// A heading in handwriting with lamp's squiggle under it.
pub fn section(title: impl Into<SharedString>, accent: u32) -> Div {
    div().flex().flex_col().items_start().child(hand(26.).child(title.into())).child(svg().path("i/squiggle.svg").w(px(74.)).h(px(9.6)).mt(px(-1.)).text_color(rgb(accent)))
}

/// Dark at the bottom, so words over a picture can be read.
pub fn scrim() -> Div {
    div().absolute().left_0().bottom_0().w_full().h(relative(0.65)).bg(linear_gradient(180., linear_color_stop(rgba(0x00000000), 0.), linear_color_stop(rgba(0x000000e6), 1.)))
}

/// Swallow clicks so they don't fall through to what's behind.
pub fn catch(d: Div) -> Div {
    d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}
