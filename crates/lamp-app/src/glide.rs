//! Scrolling that glides, everywhere at once. A notch of the wheel is caught before anything sees it and handed out
//! again in small steps, so every list, page and panel moves the same way without knowing about it. The mouse's side
//! buttons are caught here too: they work wherever the pointer is.

use gpui::{canvas, point, Bounds, Pixels, prelude::*, App, DispatchPhase, Modifiers, MouseButton, MouseDownEvent, NavigationDirection, PlatformInput, Point, ScrollDelta, ScrollEvent, TouchPhase, Window};
use std::{cell::RefCell, rc::Rc, time::Instant};

/// Pixels for a line. Windows says three lines for a notch.
const LINE: f32 = 36.;
/// What a notch comes to, for things that count in notches.
pub const NOTCH: f32 = LINE * 3.;

#[derive(Default)]
pub struct Glide {
    left: Point<f32>,
    keys: Modifiers,
    last: Option<Instant>,
    /// where the wheel stays as it is
    pub raw: Option<Bounds<Pixels>>,
}
pub type Gliding = Rc<RefCell<Glide>>;

/// Put this first in a window. `thumb`: a side button was pressed, forward or not.
pub fn catch(g: Gliding, thumb: impl Fn(bool, &mut Window, &mut App) + 'static) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
                let (DispatchPhase::Capture, ScrollDelta::Lines(l)) = (phase, e.delta) else { return };
                let mut s = g.borrow_mut();
                if s.raw.is_some_and(|b| b.contains(&e.position)) {
                    return;
                }
                cx.stop_propagation();
                // the other way: it turns around at once
                let add = |left: f32, l: f32| if left * l < 0. { l * LINE } else { left + l * LINE };
                s.left = point(add(s.left.x, l.x), add(s.left.y, l.y));
                s.keys = e.modifiers;
                if s.last.is_none() {
                    s.last = Some(Instant::now());
                    let g = g.clone();
                    window.on_next_frame(move |window, cx| go_on(g, window, cx));
                }
            });
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                if let (DispatchPhase::Capture, MouseButton::Navigate(d)) = (phase, e.button) {
                    cx.stop_propagation();
                    thumb(d == NavigationDirection::Forward, window, cx);
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// How much of `left` goes in this step, `dt` seconds after the last: fast at first, then it settles.
fn part(left: f32, dt: f32) -> f32 {
    let s = left * (1. - (-dt * 15.).exp());
    if left.abs() < 0.6 || s.abs() < 0.25 { if left.abs() < 1.5 { left } else { left.signum() * 0.25f32.max(s.abs()) } } else { s }
}

fn go_on(g: Gliding, window: &mut Window, cx: &mut App) {
    let (step, keys, more) = {
        let mut s = g.borrow_mut();
        let dt = s.last.map_or(0.016, |l| l.elapsed().as_secs_f32()).clamp(0.004, 0.05);
        let step = point(part(s.left.x, dt), part(s.left.y, dt));
        s.left.x -= step.x;
        s.left.y -= step.y;
        let more = s.left.x.abs() + s.left.y.abs() > 0.01;
        s.last = more.then(Instant::now);
        (step, s.keys, more)
    };
    let e = ScrollEvent { position: window.mouse_position(), delta: ScrollDelta::Pixels(step.map(gpui::px)), modifiers: keys, touch_phase: TouchPhase::Moved, ..Default::default() };
    window.dispatch_event(PlatformInput::Scroll(e), cx);
    if more {
        window.on_next_frame(move |window, cx| go_on(g, window, cx));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_notch_is_a_notch() {
        for (start, hz) in [(108f32, 60.), (-108., 144.), (36., 30.), (0.4, 60.)] {
            let (mut left, mut n, mut sum) = (start, 0, 0.);
            while left.abs() > 0.01 && n < 999 {
                let p = super::part(left, 1. / hz);
                assert!(p * start > 0., "{p}");
                left -= p;
                sum += p;
                n += 1;
            }
            assert!((sum - start).abs() < 0.02 && (n as f32) < hz * 0.5, "{start} {hz}: {sum} after {n}");
        }
    }
}
