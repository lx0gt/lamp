//! The see-through layer the pocket player and its cable live on: a strip down the right edge of the screen with no
//! frame and no shadow. Clicks go straight through it to whatever is behind, except over the player and the cable.
//!
//! None of these may be called while a window is being drawn: they send it messages at once.

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// How wide the strip is.
pub const STRIP: f32 = 640.;

/// The layer's window, kept by value so it can be used outside of drawing.
#[derive(Clone, Copy)]
pub struct Ghost(#[allow(dead_code)] RawWindowHandle);

impl Ghost {
    pub fn of(window: &Window) -> Option<Self> {
        HasWindowHandle::window_handle(window).ok().map(|h| Self(h.as_raw()))
    }
}

#[cfg(windows)]
mod os {
    use super::*;
    use windows_sys::Win32::Foundation::{HWND, POINT};
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY};
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    impl Ghost {
        fn hwnd(&self) -> Option<HWND> {
            match self.0 {
                RawWindowHandle::Win32(h) => Some(h.hwnd.get() as HWND),
                _ => None,
            }
        }

        /// Take off the frame Windows gives every window, and lay the strip along the screen's right edge.
        pub fn prepare(&self, scale: f32) {
            self.bare(|m| {
                let w = ((STRIP * scale).round() as i32).min(m.rcMonitor.right - m.rcMonitor.left);
                [m.rcMonitor.right - w, m.rcMonitor.top, w, m.rcMonitor.bottom - m.rcMonitor.top]
            })
        }
        /// The same, but in the middle at the top or the bottom, clear of the taskbar.
        pub fn lay(&self, scale: f32, w: f32, h: f32, top: bool) {
            self.bare(|m| {
                let (r, w, h, gap) = (m.rcWork, (w * scale).round() as i32, (h * scale).round() as i32, (10. * scale) as i32);
                [(r.left + r.right - w) / 2, if top { r.top + gap } else { r.bottom - h - gap }, w, h]
            })
        }
        /// `place`: left, top, width and height on the main screen.
        fn bare(&self, place: impl Fn(&MONITORINFO) -> [i32; 4]) {
            let Some(h) = self.hwnd() else { return };
            // SAFETY: h is this program's own window (Windows refuses a dead one), and every pointer outlives its call.
            unsafe {
                // a "normal" window has a caption even when nothing draws one, and Windows 10 gives that a border and shadow
                let shown = GetWindowLongPtrW(h, GWL_STYLE) & WS_VISIBLE as isize;
                SetWindowLongPtrW(h, GWL_STYLE, WS_POPUP as isize | shown);
                let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
                SetWindowLongPtrW(h, GWL_EXSTYLE, (ex | (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE) as isize) & !((WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_DLGMODALFRAME) as isize));
                SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
                let off = DWMNCRP_DISABLED;
                DwmSetWindowAttribute(h, DWMWA_NCRENDERING_POLICY as u32, &off as *const _ as *const _, 4);
                // GPUI asks for a tinted see-through backdrop; the picture is see-through by itself, so no backdrop at all
                if ex & WS_EX_NOREDIRECTIONBITMAP as isize != 0 {
                    no_backdrop(h);
                }
                let mut m: MONITORINFO = std::mem::zeroed();
                m.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(MonitorFromWindow(std::ptr::null_mut(), MONITOR_DEFAULTTOPRIMARY), &mut m) != 0 {
                    let [x, y, w, t] = place(&m);
                    SetWindowPos(h, HWND_TOPMOST, x, y, w, t, SWP_NOACTIVATE | SWP_FRAMECHANGED);
                }
            }
        }

        /// Whether clicks go through to what's behind.
        pub fn let_through(&self, yes: bool) {
            let Some(h) = self.hwnd() else { return };
            // SAFETY: as above.
            unsafe {
                let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
                let t = WS_EX_TRANSPARENT as isize;
                let new = if yes { ex | t } else { ex & !t };
                if new != ex {
                    SetWindowLongPtrW(h, GWL_EXSTYLE, new);
                }
            }
        }

        pub fn show(&self, yes: bool) {
            let Some(h) = self.hwnd() else { return };
            // SAFETY: as above.
            unsafe { ShowWindow(h, if yes { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        }

        /// The mouse, in the layer's own pixels, wherever it is.
        pub fn mouse(&self, scale: f32) -> Option<(f32, f32)> {
            let h = self.hwnd()?;
            let mut p = POINT { x: 0, y: 0 };
            // SAFETY: as above.
            unsafe { (GetCursorPos(&mut p) != 0 && ScreenToClient(h, &mut p) != 0).then_some((p.x as f32 / scale, p.y as f32 / scale)) }
        }
    }

    /// `SetWindowCompositionAttribute` isn't in Microsoft's headers; GPUI finds it the same way.
    unsafe fn no_backdrop(h: HWND) {
        #[repr(C)]
        struct Accent {
            state: u32,
            flags: u32,
            color: u32,
            animation: u32,
        }
        #[repr(C)]
        struct Data {
            attrib: u32,
            data: *mut std::ffi::c_void,
            size: usize,
        }
        // SAFETY: both names end in 0; the function has had this shape since Windows 7, and the data outlives the call.
        unsafe {
            let user32 = GetModuleHandleA(c"user32.dll".as_ptr() as *const u8);
            if let Some(f) = GetProcAddress(user32, c"SetWindowCompositionAttribute".as_ptr() as *const u8) {
                let f: unsafe extern "system" fn(HWND, *mut Data) -> i32 = std::mem::transmute(f);
                let mut a = Accent { state: 0, flags: 0, color: 0, animation: 0 };
                f(h, &mut Data { attrib: 0x13, data: &mut a as *mut _ as *mut _, size: std::mem::size_of::<Accent>() });
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod os {
    use super::*;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::{NSPoint, NSRect};

    impl Ghost {
        fn window(&self) -> Option<*mut AnyObject> {
            let RawWindowHandle::AppKit(h) = self.0 else { return None };
            let view = h.ns_view.as_ptr() as *mut AnyObject;
            // SAFETY: the view belongs to lamp's own window, and this only runs on the main thread.
            let w: *mut AnyObject = unsafe { msg_send![view, window] };
            (!w.is_null()).then_some(w)
        }
        pub fn prepare(&self, _scale: f32) {
            if let Some(w) = self.window() {
                // SAFETY: as above.
                unsafe {
                    let _: () = msg_send![w, setHasShadow: false];
                    let _: () = msg_send![w, setIgnoresMouseEvents: true];
                }
            }
        }
        pub fn lay(&self, scale: f32, _w: f32, _h: f32, _top: bool) {
            self.prepare(scale);
        }
        pub fn let_through(&self, yes: bool) {
            if let Some(w) = self.window() {
                // SAFETY: as above.
                unsafe {
                    let _: () = msg_send![w, setIgnoresMouseEvents: yes];
                }
            }
        }
        pub fn show(&self, yes: bool) {
            if let Some(w) = self.window() {
                // SAFETY: as above.
                unsafe {
                    let _: () = msg_send![w, setAlphaValue: if yes { 1.0f64 } else { 0.0 }];
                }
            }
        }
        pub fn mouse(&self, _scale: f32) -> Option<(f32, f32)> {
            let w = self.window()?;
            // SAFETY: as above.
            let (m, f): (NSPoint, NSRect) = unsafe { (msg_send![class!(NSEvent), mouseLocation], msg_send![w, frame]) };
            Some(((m.x - f.origin.x) as f32, (f.origin.y + f.size.height - m.y) as f32))
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
impl Ghost {
    pub fn prepare(&self, _scale: f32) {}
    pub fn lay(&self, _scale: f32, _w: f32, _h: f32, _top: bool) {}
    pub fn let_through(&self, _yes: bool) {}
    pub fn show(&self, _yes: bool) {}
    /// Here the layer hears about the mouse like any window.
    pub fn mouse(&self, _scale: f32) -> Option<(f32, f32)> {
        None
    }
}
