//! "Keep playing in the tray" (Windows): closing the window hides it; the little lamp by the clock brings it back.

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)] // only sent on Windows
pub enum Cmd {
    Show,
    Toggle,
    Next,
    Quit,
}

#[cfg(windows)]
mod win {
    use super::Cmd;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, SetForegroundWindow, ShowWindow, SW_HIDE, SW_RESTORE, SW_SHOW};

    static HIDDEN: AtomicIsize = AtomicIsize::new(0);
    static MAIN: AtomicIsize = AtomicIsize::new(0);
    thread_local! { static ICON: RefCell<Option<TrayIcon>> = const { RefCell::new(None) }; }
    static SEND: std::sync::OnceLock<Box<dyn Fn(Cmd) + Send + Sync>> = std::sync::OnceLock::new();

    pub fn start(send: impl Fn(Cmd) + Send + Sync + 'static) {
        let _ = SEND.set(Box::new(send));
        TrayIconEvent::set_event_handler(Some(|e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                back();
            }
        }));
        MenuEvent::set_event_handler(Some(|e: MenuEvent| {
            let Some(send) = SEND.get() else { return };
            match e.id.0.as_str() {
                "show" => back(),
                "toggle" => send(Cmd::Toggle),
                "next" => send(Cmd::Next),
                "quit" => {
                    back();
                    send(Cmd::Quit)
                }
                _ => {}
            }
        }));
    }

    /// Which window is lamp's own.
    pub fn know(window: &gpui::Window) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(RawWindowHandle::Win32(h)) = HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
            MAIN.store(h.hwnd.get(), Ordering::SeqCst);
        }
    }
    /// To the front, from wherever it is. Not from lamp's own thread: Windows asks that one.
    pub fn show() {
        if hidden() {
            return back();
        }
        let h = MAIN.load(Ordering::SeqCst);
        if h != 0 {
            // SAFETY: h is lamp's own main window; Windows ignores the calls if it's gone.
            unsafe {
                if IsIconic(h as _) != 0 {
                    ShowWindow(h as _, SW_RESTORE);
                }
                SetForegroundWindow(h as _);
            }
        }
    }

    fn back() {
        let h = HIDDEN.swap(0, Ordering::SeqCst);
        if h != 0 {
            // SAFETY: h is lamp's own main window; Windows ignores the call if it's gone.
            unsafe {
                ShowWindow(h as _, SW_SHOW);
                SetForegroundWindow(h as _);
            }
        }
        if let Some(send) = SEND.get() {
            send(Cmd::Show);
        }
    }

    pub fn hide(window: &gpui::Window) -> bool {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(h) = HasWindowHandle::window_handle(window) else { return false };
        let RawWindowHandle::Win32(h) = h.as_raw() else { return false };
        let shown = ICON.with(|i| {
            let mut i = i.borrow_mut();
            if i.is_none() {
                *i = build().ok();
            }
            i.is_some()
        });
        // no icon means no way back: close normally instead
        if !shown {
            return false;
        }
        HIDDEN.store(h.hwnd.get(), Ordering::SeqCst);
        // SAFETY: hides this process's own window.
        unsafe { ShowWindow(h.hwnd.get() as _, SW_HIDE) };
        true
    }

    pub fn hidden() -> bool {
        HIDDEN.load(Ordering::SeqCst) != 0
    }

    fn build() -> anyhow::Result<TrayIcon> {
        let mut c = lamp_shelf::canvas::Canvas::new(32., 32., 1.);
        c.icon(lamp_shelf::canvas::LAMP_MARK, 64., 0., 0., 32., 0xf6f3ea, 1.);
        let menu = Menu::new();
        for (id, label) in [("show", "Open lamp"), ("toggle", "Play / pause"), ("next", "Next song"), ("quit", "Quit")] {
            menu.append(&MenuItem::with_id(id, label, true, None))?;
        }
        Ok(TrayIconBuilder::new().with_tooltip("midnite lamp").with_icon(Icon::from_rgba(c.rgba(), 32, 32)?).with_menu(Box::new(menu)).with_menu_on_left_click(false).build()?)
    }
}

#[cfg(windows)]
pub use win::{hidden, hide, know, show, start};

#[cfg(not(windows))]
pub fn know(_window: &gpui::Window) {}
#[cfg(not(windows))]
pub fn show() {}
#[cfg(not(windows))]
pub fn hidden() -> bool {
    false
}

#[cfg(not(windows))]
pub fn start(_send: impl Fn(Cmd) + Send + Sync + 'static) {}
/// True if the window was hidden instead of needing to close.
#[cfg(not(windows))]
pub fn hide(_window: &gpui::Window) -> bool {
    false
}
