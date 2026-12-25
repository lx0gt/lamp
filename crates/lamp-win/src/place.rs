use super::*;
use anyhow::{anyhow, Context};
use std::os::windows::process::CommandExt;
use windows::core::{Interface, GUID, HSTRING};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, IShellLinkW, SHChangeNotify, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
use windows_registry::CURRENT_USER;

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\midnite lamp";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const CLASSES: &str = r"Software\Classes";
const SONG: &str = "midnite.lamp.song";
/// lamp's own window never flashes a console.
const NO_WINDOW: u32 = 0x0800_0000;
const APP_ID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };

fn known(id: &GUID) -> anyhow::Result<PathBuf> {
    // SAFETY: Windows makes the text, it's read, and given back.
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        Ok(PathBuf::from(s?))
    }
}
/// Where lamp lives once it's installed.
pub fn home() -> PathBuf {
    known(&FOLDERID_LocalAppData).unwrap_or_else(|_| std::env::temp_dir()).join("Programs").join(NAME)
}
/// The lamp.exe on this PC, if it was installed and is still there.
pub fn installed() -> Option<PathBuf> {
    let at = CURRENT_USER.open(UNINSTALL).ok()?.get_string("InstallLocation").ok()?;
    let exe = PathBuf::from(at).join("lamp.exe");
    exe.is_file().then_some(exe)
}

/// Put this very lamp.exe on the PC. `said`: how far it is, 0..1.
pub fn install(w: &Wish, said: impl Fn(f32)) -> anyhow::Result<PathBuf> {
    let me = std::env::current_exe()?;
    let dir = installed().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(home);
    std::fs::create_dir_all(&dir).with_context(|| format!("making {}", dir.display()))?;
    let exe = dir.join("lamp.exe");
    if !(exe.exists() && same(&me, &exe)) {
        let part = dir.join("lamp.part.exe");
        copy(&me, &part, |f| said(f * 0.8))?;
        if exe.exists() {
            // one that's running can be renamed, not overwritten; it clears that away itself next time
            let old = dir.join("lamp.old.exe");
            let _ = std::fs::remove_file(&old);
            patiently(|| std::fs::rename(&exe, &old))?;
        }
        patiently(|| std::fs::rename(&part, &exe))?;
    }
    for (name, picture) in &w.tiles {
        std::fs::write(dir.join(name), picture)?;
    }
    // Windows 10 takes the colour and pictures of a tile from a file beside the program
    std::fs::write(
        dir.join("lamp.VisualElementsManifest.xml"),
        "<Application xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\r\n  <VisualElements ShowNameOnSquare150x150Logo=\"on\" ForegroundText=\"light\" BackgroundColor=\"#0c0a12\" Square150x150Logo=\"tile-150.png\" Square70x70Logo=\"tile-70.png\" Square44x44Logo=\"tile-70.png\"/>\r\n</Application>\r\n",
    )?;
    said(0.88);
    shortcut(&known(&FOLDERID_Programs)?.join(format!("{NAME}.lnk")), &exe)?;
    let desk = known(&FOLDERID_Desktop)?.join(format!("{NAME}.lnk"));
    if w.desktop {
        shortcut(&desk, &exe)?;
    }
    said(0.94);
    write_down(&exe, &w.version)?;
    start(&exe, w.with_windows)?;
    // SAFETY: tells the desktop to look at its icons again.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    said(1.);
    Ok(exe)
}
fn copy(from: &Path, to: &Path, said: impl Fn(f32)) -> anyhow::Result<()> {
    use std::io::{Read, Write};
    let (mut a, mut b) = (std::fs::File::open(from)?, std::fs::File::create(to)?);
    let (all, mut done, mut buf) = (a.metadata()?.len().max(1), 0u64, vec![0; 1 << 20]);
    loop {
        let n = a.read(&mut buf)?;
        if n == 0 {
            break;
        }
        b.write_all(&buf[..n])?;
        done += n as u64;
        said(done as f32 / all as f32);
    }
    b.sync_all()?;
    Ok(())
}
/// Windows looks a new program over before anyone may touch it.
fn patiently(mut f: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    let mut left = 60;
    loop {
        match f() {
            Err(e) if left > 0 && e.kind() != std::io::ErrorKind::NotFound => {
                left -= 1;
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            r => return r,
        }
    }
}
fn shortcut(at: &Path, exe: &Path) -> anyhow::Result<()> {
    // SAFETY: plain calls to Windows' own shortcut maker, on this thread, with texts that outlive them.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe))?;
        l.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap_or(exe)))?;
        l.SetIconLocation(&HSTRING::from(exe), 0)?;
        l.SetDescription(&HSTRING::from("Your music, from everywhere"))?;
        let p: IPropertyStore = l.cast()?;
        p.SetValue(&APP_ID, &PROPVARIANT::from(ID))?;
        p.Commit()?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true)?;
    }
    Ok(())
}
/// Windows' list of apps, "open with", the name behind the volume pop-up, and Win+R "lamp".
fn write_down(exe: &Path, version: &str) -> anyhow::Result<()> {
    let (path, dir) = (exe.to_string_lossy().to_string(), exe.parent().unwrap_or(exe).to_string_lossy().to_string());
    let k = CURRENT_USER.create(UNINSTALL)?;
    k.set_string("DisplayName", NAME)?;
    k.set_string("DisplayVersion", version)?;
    k.set_string("DisplayIcon", format!("{path},0"))?;
    k.set_string("Publisher", "midnite")?;
    k.set_string("InstallLocation", &dir)?;
    k.set_string("UninstallString", format!("\"{path}\" --uninstall"))?;
    k.set_string("QuietUninstallString", format!("\"{path}\" --uninstall --quiet"))?;
    k.set_string("URLInfoAbout", "https://github.com/lx0gt/lamp")?;
    k.set_u32("NoModify", 1)?;
    k.set_u32("NoRepair", 1)?;
    k.set_u32("EstimatedSize", (std::fs::metadata(exe).map_or(0, |m| m.len()) / 1024) as u32)?;

    let k = CURRENT_USER.create(format!(r"{CLASSES}\AppUserModelId\{ID}"))?;
    k.set_string("DisplayName", NAME)?;
    k.set_string("IconUri", exe.with_file_name("tile-150.png").to_string_lossy())?;
    k.set_string("IconBackgroundColor", "FF0C0A12")?;

    CURRENT_USER.create(r"Software\Microsoft\Windows\CurrentVersion\App Paths\lamp.exe")?.set_string("", &path)?;

    let open = format!("\"{path}\" \"%1\"");
    let k = CURRENT_USER.create(format!(r"{CLASSES}\{SONG}"))?;
    k.set_string("", "Song")?;
    k.create("DefaultIcon")?.set_string("", format!("{path},0"))?;
    k.create(r"shell\open\command")?.set_string("", &open)?;
    let k = CURRENT_USER.create(format!(r"{CLASSES}\Applications\lamp.exe"))?;
    k.set_string("FriendlyAppName", NAME)?;
    k.create(r"shell\open\command")?.set_string("", &open)?;
    let types = k.create("SupportedTypes")?;
    let can = CURRENT_USER.create(r"Software\midnite lamp\Capabilities")?;
    can.set_string("ApplicationName", NAME)?;
    can.set_string("ApplicationDescription", "Your music, from everywhere")?;
    let all = can.create("FileAssociations")?;
    for s in SONGS {
        types.set_string(format!(".{s}"), "")?;
        all.set_string(format!(".{s}"), SONG)?;
        // offered, never taken: what opens songs now goes on doing it
        CURRENT_USER.create(format!(r"{CLASSES}\.{s}\OpenWithProgids"))?.set_string(SONG, "")?;
    }
    CURRENT_USER.create(r"Software\RegisteredApplications")?.set_string(NAME, r"Software\midnite lamp\Capabilities")?;
    Ok(())
}
/// An update came in: what Windows says about lamp should be about this one.
pub fn freshen(version: &str) {
    if !is_home() {
        return;
    }
    let was = CURRENT_USER.open(UNINSTALL).and_then(|k| k.get_string("DisplayVersion")).unwrap_or_default();
    if was != version {
        if let Err(e) = std::env::current_exe().map_err(anyhow::Error::from).and_then(|p| write_down(&p, version)) {
            tracing::warn!("Windows still has the old version written down: {e:#}");
        }
    }
}

pub fn starts_with_windows() -> bool {
    CURRENT_USER.open(RUN).and_then(|k| k.get_string(NAME)).is_ok()
}
/// Open with Windows, quietly, by the clock.
pub fn start_with_windows(on: bool) -> anyhow::Result<()> {
    start(&std::env::current_exe()?, on)
}
fn start(exe: &Path, on: bool) -> anyhow::Result<()> {
    let k = CURRENT_USER.create(RUN)?;
    if on {
        k.set_string(NAME, format!("\"{}\" --hidden", exe.to_string_lossy()))?;
    } else if k.get_string(NAME).is_ok() {
        k.remove_value(NAME)?;
    }
    Ok(())
}

/// Take lamp off this PC. `also`: a folder of its own to forget as well (settings, sign-ins). The program itself goes a
/// moment after it has closed.
pub fn uninstall(also: Option<&Path>) -> anyhow::Result<()> {
    let exe = installed().ok_or_else(|| anyhow!("lamp isn't installed here"))?;
    let dir = exe.parent().unwrap().to_path_buf();
    for p in [known(&FOLDERID_Programs), known(&FOLDERID_Desktop)].into_iter().flatten() {
        let _ = std::fs::remove_file(p.join(format!("{NAME}.lnk")));
    }
    let _ = start(&exe, false);
    for s in SONGS {
        if let Ok(k) = CURRENT_USER.options().read().write().open(format!(r"{CLASSES}\.{s}\OpenWithProgids")) {
            let _ = k.remove_value(SONG);
        }
    }
    if let Ok(k) = CURRENT_USER.options().read().write().open(r"Software\RegisteredApplications") {
        let _ = k.remove_value(NAME);
    }
    for t in [format!(r"{CLASSES}\{SONG}"), format!(r"{CLASSES}\Applications\lamp.exe"), format!(r"{CLASSES}\AppUserModelId\{ID}"), r"Software\midnite lamp".into(), r"Software\Microsoft\Windows\CurrentVersion\App Paths\lamp.exe".into(), UNINSTALL.into()] {
        let _ = CURRENT_USER.remove_tree(t);
    }
    // SAFETY: tells the desktop to look at its icons again.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    if let Some(p) = also.filter(|p| p.file_name().is_some_and(|n| n == NAME)) {
        let _ = std::fs::remove_dir_all(p);
    }
    // only what lamp put there, and the folder only if that leaves it empty
    let mut line = String::from("ping -n 3 127.0.0.1 >nul");
    for f in ["lamp.exe", "lamp.old.exe", "lamp.new.exe", "lamp.part.exe", "lamp.VisualElementsManifest.xml", "tile-150.png", "tile-70.png"] {
        line += &format!(" & del /f /q \"{}\" 2>nul", dir.join(f).display());
    }
    line += &format!(" & rmdir \"{}\" 2>nul", dir.display());
    std::process::Command::new("cmd").raw_arg(format!("/d /c \"{line}\"")).current_dir(std::env::temp_dir()).creation_flags(NO_WINDOW).spawn()?;
    Ok(())
}

/// The screen stays on while there's something to watch.
pub fn stay_awake(on: bool) {
    // SAFETY: only says what this thread needs.
    unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
}
pub fn show_folder(p: &Path) {
    let _ = std::process::Command::new("explorer").arg(p).spawn();
}

/// Right-click lamp on the taskbar: play or pause, next song.
pub fn jump_list() {
    if let Err(e) = tasks() {
        tracing::debug!("no jump list: {e:#}");
    }
}
fn tasks() -> anyhow::Result<()> {
    use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
    use windows::Win32::UI::Shell::{DestinationList, EnumerableObjectCollection, ICustomDestinationList};
    const TITLE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xf29f85e0_4ff9_1068_ab91_08002b27b3d9), pid: 2 };
    let exe = std::env::current_exe()?;
    // SAFETY: as in `shortcut`.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let list: ICustomDestinationList = CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
        list.SetAppID(&HSTRING::from(ID))?;
        let mut room = 0;
        let _gone: IObjectArray = list.BeginList(&mut room)?;
        let all: IObjectCollection = CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
        for (name, does) in [("Play or pause", "--do=toggle"), ("Next song", "--do=next"), ("Previous song", "--do=previous"), ("Pocket player", "--do=pocket")] {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            l.SetPath(&HSTRING::from(exe.as_path()))?;
            l.SetArguments(&HSTRING::from(does))?;
            l.SetIconLocation(&HSTRING::from(exe.as_path()), 0)?;
            let p: IPropertyStore = l.cast()?;
            p.SetValue(&TITLE, &PROPVARIANT::from(name))?;
            p.Commit()?;
            all.AddObject(&l)?;
        }
        list.AddUserTasks(&all.cast::<IObjectArray>()?)?;
        list.CommitList()?;
    }
    Ok(())
}
