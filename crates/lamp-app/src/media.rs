//! Media keys and Windows' / macOS' now-playing controls.

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)] // only sent on Windows and macOS
pub enum Key {
    Toggle,
    Play,
    Pause,
    Next,
    Previous,
    /// to this many seconds, or this many further
    To(f64),
    By(f64),
}

#[cfg(any(windows, target_os = "macos"))]
pub struct MediaKeys(souvlaki::MediaControls);

#[cfg(not(any(windows, target_os = "macos")))]
pub struct MediaKeys;

impl MediaKeys {
    #[allow(unused_variables)]
    pub fn new(window: &gpui::Window, send: impl Fn(Key) + Send + 'static) -> Option<Self> {
        #[cfg(any(windows, target_os = "macos"))]
        {
            use souvlaki::{MediaControlEvent as E, MediaControls, PlatformConfig};
            #[cfg(windows)]
            let hwnd = {
                use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                match HasWindowHandle::window_handle(window).ok()?.as_raw() {
                    RawWindowHandle::Win32(h) => Some(h.hwnd.get() as *mut std::ffi::c_void),
                    _ => None,
                }
            };
            #[cfg(not(windows))]
            let hwnd = None;
            let mut c = MediaControls::new(PlatformConfig { display_name: "midnite lamp", dbus_name: "midnite_lamp", hwnd }).ok()?;
            c.attach(move |e| match e {
                E::Toggle => send(Key::Toggle),
                E::Play => send(Key::Play),
                E::Pause => send(Key::Pause),
                E::Next => send(Key::Next),
                E::Previous => send(Key::Previous),
                E::Stop => send(Key::Pause),
                E::SetPosition(p) => send(Key::To(p.0.as_secs_f64())),
                E::Seek(d) => send(Key::By(if matches!(d, souvlaki::SeekDirection::Forward) { 10. } else { -10. })),
                _ => {}
            })
            .ok()?;
            Some(Self(c))
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        None
    }

    #[allow(unused_variables)]
    pub fn now_playing(&mut self, title: &str, artist: &str, album: Option<&str>, cover: Option<&str>, secs: Option<f64>) {
        #[cfg(any(windows, target_os = "macos"))]
        {
            let _ = self.0.set_metadata(souvlaki::MediaMetadata {
                title: Some(title),
                artist: Some(artist),
                album,
                cover_url: cover,
                duration: secs.map(std::time::Duration::from_secs_f64),
            });
        }
    }

    #[allow(unused_variables)]
    pub fn state(&mut self, playing: bool, pos: f64) {
        #[cfg(any(windows, target_os = "macos"))]
        {
            let progress = Some(souvlaki::MediaPosition(std::time::Duration::from_secs_f64(pos.max(0.0))));
            let _ = self.0.set_playback(if playing {
                souvlaki::MediaPlayback::Playing { progress }
            } else {
                souvlaki::MediaPlayback::Paused { progress }
            });
        }
    }
}
