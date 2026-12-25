use super::*;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{DefSubclassProc, ITaskbarList3, SetWindowSubclass, TaskbarList, THBF_DISABLED, THBF_ENABLED, THB_FLAGS, THB_ICON, THB_TOOLTIP, THUMBBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, RegisterWindowMessageW, HICON, ICONINFO, WM_COMMAND};
use windows::Win32::Graphics::Gdi::{CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const FIRST: u32 = 7100;
const CLICKED: u32 = 0x1800;

struct Bar {
    list: ITaskbarList3,
    icons: [HICON; 4],
    on: Box<dyn Fn(Button)>,
    /// playing, and is there anything to play
    now: Cell<(bool, bool)>,
    there: Cell<bool>,
    made: u32,
}
/// Previous, play and next under the small picture of lamp on the taskbar.
pub struct Taskbar(Rc<Bar>, HWND);
thread_local! { static BAR: RefCell<Option<Rc<Bar>>> = const { RefCell::new(None) }; }

impl Taskbar {
    /// On the window's own thread, and not while it's drawing: Windows is asked things on the way.
    pub fn new(window: isize, icons: Icons, on: impl Fn(Button) + 'static) -> anyhow::Result<Self> {
        let h = HWND(window as _);
        let mut made = [HICON::default(); 4];
        for (m, (px, w)) in made.iter_mut().zip(&icons) {
            *m = icon(px, *w)?;
        }
        // SAFETY: the window is lamp's own, and what's told about it stays for as long as lamp runs.
        unsafe {
            let list: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
            list.HrInit()?;
            let bar = Rc::new(Bar { list, icons: made, on: Box::new(on), now: Cell::new((false, false)), there: Cell::new(false), made: RegisterWindowMessageW(windows::core::w!("TaskbarButtonCreated")) });
            BAR.with(|b| *b.borrow_mut() = Some(bar.clone()));
            anyhow::ensure!(SetWindowSubclass(h, Some(heard), 0x6c616d70, 0).as_bool(), "the window wouldn't listen");
            bar.show(h);
            Ok(Self(bar, h))
        }
    }
    pub fn playing(&self, playing: bool, any: bool) {
        if self.0.now.replace((playing, any)) != (playing, any) {
            self.0.show(self.1);
        }
    }
}
impl Bar {
    fn show(&self, h: HWND) {
        let (playing, any) = self.now.get();
        let b: [THUMBBUTTON; 3] = std::array::from_fn(|i| {
            let (icon, tip) = match i {
                0 => (self.icons[0], "Previous"),
                1 if playing => (self.icons[2], "Pause"),
                1 => (self.icons[1], "Play"),
                _ => (self.icons[3], "Next"),
            };
            let mut t = THUMBBUTTON { dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS, iId: FIRST + i as u32, hIcon: icon, dwFlags: if any { THBF_ENABLED } else { THBF_DISABLED }, ..Default::default() };
            tip.encode_utf16().zip(t.szTip.iter_mut()).for_each(|(c, o)| *o = c);
            t
        });
        // SAFETY: the buttons are copied before this returns.
        unsafe {
            if self.there.get() {
                let _ = self.list.ThumbBarUpdateButtons(h, &b);
            } else if self.list.ThumbBarAddButtons(h, &b).is_ok() {
                self.there.set(true);
            }
        }
    }
}
unsafe extern "system" fn heard(h: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    if let Some(bar) = BAR.with(|b| b.borrow().clone()) {
        if msg == bar.made {
            // the taskbar is there now, or it's a new one after it crashed
            bar.there.set(false);
            bar.show(h);
        } else if msg == WM_COMMAND && (w.0 >> 16) as u32 == CLICKED {
            match (w.0 as u32 & 0xffff).wrapping_sub(FIRST) {
                0 => (bar.on)(Button::Previous),
                1 => (bar.on)(Button::Toggle),
                2 => (bar.on)(Button::Next),
                _ => {}
            }
            return LRESULT(0);
        }
    }
    DefSubclassProc(h, msg, w, l)
}
fn icon(px: &[u8], w: u32) -> anyhow::Result<HICON> {
    anyhow::ensure!(px.len() == (w * w * 4) as usize, "not a square picture");
    // SAFETY: the picture is copied into one of Windows' own, of exactly that size.
    unsafe {
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(w as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let colour = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let to = std::slice::from_raw_parts_mut(bits as *mut u8, px.len());
        for (o, i) in to.chunks_exact_mut(4).zip(px.chunks_exact(4)) {
            o.copy_from_slice(&[i[2], i[1], i[0], i[3]]);
        }
        let mask = CreateBitmap(w as i32, w as i32, 1, 1, None);
        let i = CreateIconIndirect(&ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: colour });
        let _ = (DeleteObject(colour.into()), DeleteObject(mask.into()));
        Ok(i?)
    }
}
