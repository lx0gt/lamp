//! The window lamp opens in when it isn't on this PC yet, and the one to take it off again. lamp installs itself: the
//! file you download is lamp, so there's nothing else to fetch.

use crate::ui::*;
use crate::*;
use gpui::{AnyElement, FontWeight};
use gpui_platform::application;

pub(crate) enum Job {
    Install,
    Remove,
}
#[derive(Clone, Copy, PartialEq)]
enum Step {
    Ask,
    Busy,
    Done,
}
struct Setup {
    remove: bool,
    desktop: bool,
    with_windows: bool,
    forget: bool,
    step: Step,
    /// how far the copying is, and how bright the lamp shines
    far: f32,
    light: f32,
    wrong: Option<String>,
    last: Instant,
}
const SIZE: (f32, f32) = (760., 440.);

fn has(a: &str) -> bool {
    std::env::args().skip(1).any(|x| x == a)
}
/// What this lamp.exe was opened to do, if that isn't to play music. Never returns when another lamp takes over.
pub(crate) fn wanted() -> Option<Job> {
    if has("--uninstall") {
        return Some(Job::Remove);
    }
    if has("--install") || std::env::var_os("LAMP_SETUP").is_some() {
        return Some(Job::Install);
    }
    if !cfg!(windows) || update::build() == 0 || std::env::var_os("LAMP_NO_SETUP").is_some() || update::just_updated() || update::start_hidden() || lamp_win::is_home() {
        return None;
    }
    let me = std::env::current_exe().ok()?;
    if me.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("setup")) {
        return Some(Job::Install);
    }
    // lamp is on this PC, and this is an old copy somewhere else: open the real one
    if let Some(home) = lamp_win::installed() {
        if std::process::Command::new(home).args(std::env::args_os().skip(1)).spawn().is_ok() {
            std::process::exit(0);
        }
    }
    (solo::asked().is_empty() && !settings::Settings::load().portable).then_some(Job::Install)
}
fn wish(desktop: bool, with_windows: bool) -> lamp_win::Wish {
    lamp_win::Wish {
        desktop,
        with_windows,
        version: version(),
        tiles: vec![("tile-150.png".into(), include_bytes!("../assets/icon/tile-150.png").to_vec()), ("tile-70.png".into(), include_bytes!("../assets/icon/tile-70.png").to_vec())],
    }
}
pub(crate) fn version() -> String {
    format!("{}.{}", update::CURRENT, update::build())
}
/// The lamp that's open now has to go first, or it would only come to the front again.
fn close_others() {
    if !solo::hand_over(&[std::path::PathBuf::from("--do=quit")]) {
        return;
    }
    for _ in 0..12 {
        std::thread::sleep(Duration::from_millis(250));
        if !solo::hand_over(&[std::path::PathBuf::from("--do=quit")]) {
            return;
        }
    }
    // one from before it knew that word
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill").args(["/f", "/im", "lamp.exe", "/fi", &format!("PID ne {}", std::process::id())]).creation_flags(0x0800_0000).status();
        std::thread::sleep(Duration::from_millis(400));
    }
}
fn folder() -> Option<std::path::PathBuf> {
    YouTubeMusic::default_storage_dir().parent().map(|p| p.to_path_buf())
}

pub(crate) fn run(job: Job) {
    let remove = matches!(job, Job::Remove);
    if has("--quiet") {
        close_others();
        let r = if remove { lamp_win::uninstall(has("--forget").then(folder).flatten().as_deref()) } else { lamp_win::install(&wish(!has("--no-desktop"), has("--with-windows")), |_| {}).map(|_| ()) };
        if let Err(e) = r {
            tracing::error!("{e:#}");
            std::process::exit(1);
        }
        return;
    }
    application().with_assets(icons::Assets).run(move |cx: &mut App| {
        let _ = cx.text_system().add_fonts(theme::FONTS.iter().map(|f| std::borrow::Cow::Borrowed(*f)).collect());
        cx.set_app_identity(lamp_win::ID, lamp_win::NAME);
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(SIZE.0), px(SIZE.1)), cx))),
                titlebar: Some(TitlebarOptions { title: Some("midnite lamp".into()), appears_transparent: true, traffic_light_position: None }),
                window_decorations: Some(WindowDecorations::Client),
                is_resizable: false,
                app_id: Some(lamp_win::ID.into()),
                ..Default::default()
            },
            move |_, cx| cx.new(|_| Setup { remove, desktop: true, with_windows: lamp_win::starts_with_windows(), forget: false, step: Step::Ask, far: 0., light: if remove { 1. } else { 0.05 }, wrong: None, last: Instant::now() }),
        );
        cx.spawn(async move |cx| {
            if opened.await.is_err() {
                let _ = cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
    });
}

/// The same window from inside lamp: another lamp.exe opens it, and closes this one when it gets to work.
pub(crate) fn ask_for(what: &str, _: &mut App) {
    if let Ok(me) = std::env::current_exe() {
        let _ = std::process::Command::new(me).arg(what).spawn();
    }
}

impl Setup {
    fn go(&mut self, cx: &mut Context<Self>) {
        (self.step, self.far, self.wrong) = (Step::Busy, 0., None);
        let (tx, rx) = async_channel::unbounded::<Result<f32, String>>();
        let (remove, forget, w) = (self.remove, self.forget, wish(self.desktop, self.with_windows));
        std::thread::spawn(move || {
            close_others();
            let t2 = tx.clone();
            let r = if remove { lamp_win::uninstall(forget.then(folder).flatten().as_deref()).map(|_| None) } else { lamp_win::install(&w, move |f| drop(t2.try_send(Ok(f * 0.99)))).map(Some) };
            match r {
                Ok(exe) => {
                    let _ = tx.try_send(Ok(1.));
                    std::thread::sleep(Duration::from_millis(1100)); // long enough to see it's on
                    if let Some(exe) = exe.filter(|_| cfg!(windows)) {
                        let _ = std::process::Command::new(exe).spawn();
                    }
                    let _ = tx.try_send(Ok(2.));
                }
                Err(e) => drop(tx.try_send(Err(format!("{e:#}")))),
            }
        });
        cx.spawn(async move |this, cx| {
            while let Ok(m) = rx.recv().await {
                let left = this.update(cx, |this, cx| {
                    match m {
                        Ok(f) if f > 1. => return false,
                        Ok(f) => {
                            this.far = f;
                            if f == 1. {
                                this.step = Step::Done;
                            }
                        }
                        Err(e) => (this.step, this.wrong) = (Step::Ask, Some(e)),
                    }
                    cx.notify();
                    true
                });
                if !left.unwrap_or(false) {
                    let _ = cx.update(|cx| cx.quit());
                    return;
                }
            }
        })
        .detach();
        cx.notify();
    }
    /// Don't install, only run: remembered, so it isn't asked again.
    fn just_open(&mut self, cx: &mut Context<Self>) {
        let mut s = settings::Settings::load();
        s.portable = true;
        s.save();
        if let Ok(me) = std::env::current_exe() {
            let _ = std::process::Command::new(me).spawn();
        }
        cx.quit();
    }
    fn tick(&mut self, id: &'static str, name: &'static str, on: bool, set: fn(&mut Setup, bool), cx: &mut Context<Self>) -> gpui::Div {
        div().w(px(300.)).flex().items_center().justify_between().text_size(px(14.5)).child(name).child(switch(id, on, theme::ACCENT).on_click(cx.listener(move |this, _, _, cx| {
            set(this, !on);
            cx.notify();
        })))
    }
}
impl Render for Setup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        // off, warming up while it works, on
        let want = match (self.step, self.remove) {
            (Step::Ask, true) => 1.,
            (Step::Ask, false) => 0.05,
            (Step::Busy, true) => 1. - self.far * 0.6,
            (Step::Busy, false) => 0.10 + 0.55 * self.far,
            (Step::Done, r) => !r as u8 as f32,
        };
        self.light += (want - self.light) * (1. - (-dt * if want > 0.9 { 9. } else { 4. }).exp());
        if (want - self.light).abs() > 0.004 {
            window.request_animation_frame();
        } else {
            self.light = want;
        }
        let k = self.light;
        let warm = theme::ACCENT;
        let glow = |x: f32, y: f32, blur: f32, spread: f32, o: f32| div().absolute().left(px(x)).top(px(y)).size(px(2.)).rounded_full().shadow(vec![shadow(theme::a(warm, o * k), 0., blur, spread)]);
        let lamp = div().relative().w(px(330.)).h_full().flex_none().child(glow(164., 190., 130., 40., 0.55)).child(glow(164., 330., 90., 50., 0.40)).child(
            div().absolute().left(px(59.)).top(px(98.)).size(px(212.))
                .child(div().absolute().size_full().child(icon("shade", 212.).text_color(rgba(theme::a(warm, 0.95 * k)))))
                .child(div().absolute().size_full().child(icon("lamp", 212.).text_color(rgb(theme::mix(0x5a5a62, 0xf6f3ea, k.powf(0.6)))))),
        );
        let title = |t: &'static str| hand(46.).child(t);
        let body: AnyElement = match (self.step, self.remove) {
            (Step::Ask, false) => {
                let place = lamp_win::installed().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_else(lamp_win::home);
                div()
                    .flex()
                    .flex_col()
                    .child(title("midnite lamp"))
                    .child(div().mt(px(26.)).flex().flex_col().gap(px(15.)).child(self.tick("s-desk", "Icon on the desktop", self.desktop, |s, v| s.desktop = v, cx)).child(self.tick("s-run", "Start with Windows", self.with_windows, |s, v| s.with_windows = v, cx)))
                    .child(div().mt(px(30.)).flex().items_center().gap(px(10.)).child(solid("s-go", None, "install").on_click(cx.listener(|this, _, _, cx| this.go(cx)))).child(button("s-no", "just open it").h(px(40.)).on_click(cx.listener(|this, _, _, cx| this.just_open(cx)))))
                    .child(muted(12.5).mt(px(22.)).max_w(px(360.)).truncate().child(place.to_string_lossy().to_string()))
                    .into_any_element()
            }
            (Step::Ask, true) => div()
                .flex()
                .flex_col()
                .child(title("take lamp off this PC?"))
                .child(div().mt(px(26.)).child(self.tick("s-forget", "Forget my settings and sign-ins", self.forget, |s, v| s.forget = v, cx)))
                .child(div().mt(px(30.)).flex().items_center().gap(px(10.)).child(solid("s-off", None, "remove").on_click(cx.listener(|this, _, _, cx| this.go(cx)))).child(button("s-keep", "keep it").h(px(40.)).on_click(cx.listener(|_, _, _, cx| cx.quit()))))
                .into_any_element(),
            (Step::Busy, _) => div()
                .flex()
                .flex_col()
                .child(title(if self.remove { "taking it down" } else { "plugging it in" }))
                .child(div().mt(px(26.)).w(px(300.)).h(px(4.)).rounded_full().bg(rgba(0xffffff20)).child(div().h_full().w(relative(self.far.clamp(0.02, 1.))).rounded_full().bg(rgb(warm))))
                .into_any_element(),
            (Step::Done, r) => title(if r { "good night" } else { "it's on" }).into_any_element(),
        };
        div()
            .size_full()
            .relative()
            .bg(rgb(0x000000))
            .text_color(rgb(theme::FG))
            .font_family(theme::SANS)
            .font_weight(FontWeight::MEDIUM)
            .border_1()
            .border_color(rgba(0xffffff1a))
            .overflow_hidden()
            // the whole window can be dragged by its top
            .child(div().id("s-bar").absolute().top_0().left_0().right(px(50.)).h(px(44.)).window_control_area(gpui::WindowControlArea::Drag).on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move()))
            .child(div().absolute().size_full().flex().items_center().child(lamp).child(
                div().flex_1().min_w_0().pr(px(40.)).flex().flex_col().child(body).when_some(self.wrong.clone(), |d, w| d.child(div().mt(px(14.)).text_size(px(13.)).text_color(rgb(theme::BAD)).child(w))),
            ))
            .when(self.step == Step::Ask, |d| d.child(div().absolute().top(px(10.)).right(px(10.)).child(round("s-x", "x", 32., None, "Close").on_click(cx.listener(|_, _, _, cx| cx.quit())))))
    }
}
