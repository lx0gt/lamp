//! The line being sung, over everything else on your screen: a strip nothing can be clicked on, with no window to see.
//! It's there while a song with words plays and lamp itself isn't in front.

use crate::ghost::Ghost;
use crate::sing::{start, Cmd, Sung};
use crate::*;
use gpui::{Subscription, Task, WindowKind};
use lamp_shelf::verse::Way;
use std::sync::{mpsc, Mutex};

const TALL: f32 = 132.;
/// It stays this long after the last thing worth showing.
const LINGER: f32 = 1.2;

pub(crate) struct Float {
    lamp: Entity<Lamp>,
    _watch: Subscription,
    tx: mpsc::Sender<Cmd>,
    out: Arc<Mutex<Option<Sung>>>,
    now: Option<Sung>,
    on: bool,
    words: (String, usize, bool, usize),
    clock: Option<(f64, Instant, f64)>,
    size: (u32, u32),
    font: &'static str,
    light: (u32, u32),
    wanted: Instant,
}

/// `top`: at the top of the screen instead of the bottom.
pub(crate) fn open(lamp: Entity<Lamp>, top: bool, cx: &mut App) -> Task<anyhow::Result<WindowHandle<Float>>> {
    let b = cx.primary_display().map(|d| d.bounds()).unwrap_or(Bounds { origin: gpui::point(px(0.), px(0.)), size: size(px(1280.), px(800.)) });
    let w = (b.size.width * 0.72).min(px(1100.));
    let place = Bounds { origin: gpui::point(b.origin.x + (b.size.width - w) / 2., if top { b.origin.y + px(12.) } else { b.origin.y + b.size.height - px(TALL + 60.) }), size: size(w, px(TALL)) };
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(place)),
            titlebar: None,
            kind: WindowKind::PopUp,
            is_resizable: false,
            is_minimizable: false,
            focus: false,
            show: true,
            window_background: WindowBackgroundAppearance::Transparent,
            window_decorations: Some(WindowDecorations::Client),
            app_id: Some("com.midnite.lamp.words".into()),
            ..Default::default()
        },
        move |window, cx| {
            let (ghost, scale) = (Ghost::of(window), window.scale_factor());
            cx.new(|cx| {
                let watch = cx.observe(&lamp, |m: &mut Float, _, cx| {
                    if m.on {
                        cx.notify();
                    }
                });
                let (tx, rx) = mpsc::channel();
                let out: Arc<Mutex<Option<Sung>>> = Default::default();
                let (drawn, frames) = async_channel::bounded(1);
                start(rx, out.clone(), move || {
                    let _ = drawn.try_send(());
                });
                let _ = tx.send(Cmd::Way(Way::Over));
                let _ = tx.send(Cmd::Deep);
                cx.spawn(async move |this, cx| {
                    while frames.recv().await.is_ok() {
                        if this.update(cx, |_, cx| cx.notify()).is_err() {
                            break;
                        }
                    }
                })
                .detach();
                cx.spawn(async move |this, cx| {
                    // these make Windows call straight back into lamp: never inside of `update`
                    if let Some(g) = ghost {
                        g.lay(scale, w.into(), TALL, top);
                        g.show(false);
                    }
                    let mut shown = false;
                    loop {
                        cx.background_executor().timer(Duration::from_millis(120)).await;
                        let Ok(on) = this.update(cx, |m: &mut Float, cx| m.look(cx)) else { break };
                        if on != shown {
                            shown = on;
                            if let Some(g) = ghost {
                                g.show(on);
                            }
                        }
                    }
                })
                .detach();
                let long_ago = Instant::now().checked_sub(Duration::from_secs(9)).unwrap_or_else(Instant::now);
                Float { lamp, _watch: watch, tx, out, now: None, on: false, words: Default::default(), clock: None, size: (0, 0), font: "", light: (1, 99), wanted: long_ago }
            })
        },
    )
}

impl Float {
    /// Is there something to show? Several times a second.
    fn look(&mut self, cx: &mut Context<Self>) -> bool {
        if self.lamp.read(cx).words_over() {
            self.wanted = Instant::now();
        }
        let on = self.wanted.elapsed().as_secs_f32() < LINGER && (!self.lamp.read(cx).front || tray::hidden());
        if on != self.on {
            self.on = on;
            let _ = self.tx.send(Cmd::Active(on));
            self.clock = None;
            cx.notify();
        }
        on
    }
    fn tell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let l = self.lamp.read(cx);
        let k = window.scale_factor();
        let b = window.viewport_size();
        let (w, h) = ((f32::from(b.width) * k) as u32, (f32::from(b.height) * k) as u32);
        let (_, font, big) = stage::WORDS.iter().find(|w| w.0 == l.settings.lyric_style).copied().unwrap_or(stage::WORDS[0]);
        if self.font != font {
            self.font = font;
            let _ = self.tx.send(Cmd::Font(font));
        }
        if (w, h) != self.size && w > 16 && h > 16 {
            self.size = (w, h);
            let _ = self.tx.send(Cmd::Size(w, h, 36. * k * big));
        }
        if let Some((id, lyrics::Lyrics::Synced(v))) = &l.lyrics {
            let key = (id.clone(), v.len(), v.iter().any(|l| !l.words.is_empty()), v.iter().map(|l| l.under.len()).sum::<usize>());
            if key != self.words {
                let title = l.queue.current().map(|t| t.title.clone()).unwrap_or_default();
                let _ = self.tx.send(Cmd::Words(lyrics::verses(v, &title)));
                self.words = key;
                self.clock = None;
            }
        }
        let (pos, speed) = (l.lyric_clock(), if l.playing && !l.loading { l.rate() } else { 0. });
        if self.clock.is_none_or(|(p, at, was)| was != speed || (p + at.elapsed().as_secs_f64() * was - pos).abs() > 0.02) {
            self.clock = Some((pos, Instant::now(), speed));
            let _ = self.tx.send(Cmd::Clock(pos as f32, Instant::now(), speed as f32));
        }
        let light = (theme::mix(l.accent, 0xffffff, 0.35), 3);
        if light != self.light {
            self.light = light;
            let c = |s: u32| ((light.0 >> s) & 0xff) as f32 / 255.;
            let _ = self.tx.send(Cmd::Light([c(16), c(8), c(0)], 0.4));
        }
    }
}
impl Render for Float {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.on {
            self.tell(window, cx);
        }
        let new = self.out.lock().unwrap().take();
        if let Some(new) = new {
            if let Some(old) = self.now.replace(new) {
                let _ = window.drop_image(old.img);
            }
        }
        div().size_full().when_some(self.now.as_ref().filter(|_| self.on).map(|s| s.img.clone()), |d, i| d.child(img(i).absolute().size_full().object_fit(gpui::ObjectFit::Fill)))
    }
}

impl Lamp {
    /// A line of the song that's playing could be on the screen now.
    fn words_over(&self) -> bool {
        let id = self.queue.current().map(|t| t.id.as_str());
        self.playing && !self.loading && self.ad.is_none() && matches!(&self.lyrics, Some((i, lyrics::Lyrics::Synced(_))) if Some(i.as_str()) == id)
    }
    /// "" for not at all, "top" or "bottom".
    pub(crate) fn float_words(&mut self, at: &str, cx: &mut Context<Self>) {
        if let Some(h) = self.float.take() {
            let _ = h.update(cx, |_, window, _| window.remove_window());
        }
        self.settings.float = at.into();
        self.settings.save();
        cx.notify();
        if at.is_empty() {
            return;
        }
        let task = open(cx.entity(), at == "top", cx);
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |this, cx| match r {
                // asked for twice, or not wanted any more
                Ok(h) if this.float.is_some() || this.settings.float.is_empty() => {
                    let _ = h.update(cx, |_, window, _| window.remove_window());
                }
                Ok(h) => this.float = Some(h),
                Err(e) => tracing::warn!("words over the screen: {e:#}"),
            });
        })
        .detach();
    }
}
