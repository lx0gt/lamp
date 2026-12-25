//! If lamp dies, it says why: `lamp.log` (warnings and errors) and `crash.txt`, both next to lamp's settings.

use std::io::Write;

/// Start the log and catch crashes. Call once, first thing.
pub fn watch() {
    let dir = crate::store::dir();
    let log = dir.join("lamp.log");
    // keep the run before this one too: it may be the one that crashed
    let _ = std::fs::rename(&log, dir.join("lamp-before.log"));
    let filter = tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn,lamp=info".into());
    let start = tracing_subscriber::fmt().with_env_filter(filter).with_ansi(false);
    match std::fs::File::create(&log) {
        Ok(f) if cfg!(not(debug_assertions)) => start.with_writer(std::sync::Mutex::new(f)).init(),
        _ => start.init(),
    }

    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let thread = std::thread::current();
        write(&format!("{p}\nthread: {}\n{}", thread.name().unwrap_or("?"), std::backtrace::Backtrace::force_capture()));
        before(p);
        // a problem on a helper thread doesn't take lamp down; one on the main thread does
        if thread.name() == Some("main") {
            tell();
        }
    }));
    #[cfg(windows)]
    // SAFETY: installs a handler that lives as long as the program.
    unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::SetUnhandledExceptionFilter(Some(fault));
    }
}

fn write(what: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(crate::store::dir().join("crash.txt")) {
        let _ = writeln!(f, "==== lamp {} · {}\n{what}\n", env!("CARGO_PKG_VERSION"), chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}

/// A crash below Rust (a driver, the browser part): note what and where.
#[cfg(windows)]
unsafe extern "system" fn fault(info: *const windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 {
    // SAFETY: Windows passes a valid record to this handler.
    let (code, at) = unsafe {
        let r = &*(*info).ExceptionRecord;
        (r.ExceptionCode, r.ExceptionAddress as usize)
    };
    write(&format!("fault {code:#010x} at {at:#x}\n{}", std::backtrace::Backtrace::force_capture()));
    tell();
    0 // let Windows carry on with its own report
}

fn tell() {
    #[cfg(windows)]
    {
        if std::env::var_os("LAMP_QUIET").is_some() {
            return;
        }
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND};
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let text = wide(&format!("lamp crashed, sorry.\n\nWhat happened is written in:\n{}", crate::store::dir().join("crash.txt").display()));
        let title = wide("midnite lamp");
        // on its own thread: this one is in the middle of something
        let _ = std::thread::spawn(move || {
            // SAFETY: both strings end in 0 and outlive the call.
            unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR | MB_SETFOREGROUND) };
        })
        .join();
    }
}
