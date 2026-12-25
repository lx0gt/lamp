//! What makes lamp a proper Windows program: putting it on a PC and taking it off again, the start menu, "open with",
//! starting with Windows, and its buttons on the taskbar. Everything is for one user, so nobody is asked for a
//! password. On other systems all of it does nothing.
//!
//! It's a crate of its own because this much of lamp can be checked for Windows from any machine:
//! `cargo check --target x86_64-pc-windows-msvc -p lamp-win`.

use std::path::{Path, PathBuf};

/// Who Windows thinks lamp is: the volume pop-up, the taskbar and the start menu go by this.
pub const ID: &str = "com.midnite.lamp";
pub const NAME: &str = "midnite lamp";
/// What lamp plays from a disk.
pub const SONGS: [&str; 9] = ["mp3", "flac", "m4a", "aac", "ogg", "opus", "wav", "aiff", "aif"];

/// How lamp should be put on this PC.
#[derive(Clone, Debug)]
pub struct Wish {
    pub desktop: bool,
    pub with_windows: bool,
    /// the number of this build, for Windows' list of apps
    pub version: String,
    /// for the tile in the start menu of Windows 10: file name and picture
    pub tiles: Vec<(String, Vec<u8>)>,
}
/// A button under lamp's picture on the taskbar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Previous,
    Toggle,
    Next,
}
/// Square pictures for those, as RGBA and how wide: previous, play, pause, next.
pub type Icons = [(Vec<u8>, u32); 4];

/// This lamp.exe is the one that was put on the PC.
pub fn is_home() -> bool {
    let (Some(home), Ok(me)) = (installed(), std::env::current_exe()) else { return false };
    same(&home, &me)
}
fn same(a: &Path, b: &Path) -> bool {
    let f = |p: &Path| p.canonicalize().unwrap_or(p.to_path_buf()).to_string_lossy().to_lowercase();
    f(a) == f(b)
}

#[cfg(windows)]
mod place;
#[cfg(windows)]
mod taskbar;
#[cfg(windows)]
pub use place::*;
#[cfg(windows)]
pub use taskbar::*;

#[cfg(not(windows))]
mod nothing {
    use super::*;
    pub fn home() -> PathBuf {
        PathBuf::from("/opt/midnite lamp")
    }
    pub fn installed() -> Option<PathBuf> {
        None
    }
    pub fn install(_: &Wish, said: impl Fn(f32)) -> anyhow::Result<PathBuf> {
        // so the window can be looked at here
        (0..=30).for_each(|i| {
            std::thread::sleep(std::time::Duration::from_millis(40));
            said(i as f32 / 30.)
        });
        std::env::current_exe().map_err(Into::into)
    }
    pub fn uninstall(_: Option<&Path>) -> anyhow::Result<()> {
        Ok(())
    }
    pub fn freshen(_: &str) {}
    pub fn starts_with_windows() -> bool {
        false
    }
    pub fn start_with_windows(_: bool) -> anyhow::Result<()> {
        Ok(())
    }
    pub fn stay_awake(_: bool) {}
    pub fn show_folder(_: &Path) {}
    pub struct Taskbar;
    impl Taskbar {
        pub fn new(_: isize, _: Icons, _: impl Fn(Button) + 'static) -> anyhow::Result<Self> {
            anyhow::bail!("only on Windows")
        }
        pub fn playing(&self, _: bool, _: bool) {}
    }
    pub fn jump_list() {}
}
#[cfg(not(windows))]
pub use nothing::*;
