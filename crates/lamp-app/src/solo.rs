//! One lamp at a time. Opened again, or with songs, it hands them to the one that's already there and goes away. Two of
//! them would play over each other and undo each other's settings.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

const HI: &str = "midnite lamp";

/// Where the lamp that's open says how to reach it: its door, and a word only this user's programs can read.
fn note() -> PathBuf {
    lamp_ytm::YouTubeMusic::default_storage_dir().with_file_name("open.txt")
}
/// Songs and folders lamp was opened with.
pub fn asked() -> Vec<PathBuf> {
    let here = std::env::current_dir().unwrap_or_default();
    std::env::args_os().skip(1).map(PathBuf::from).filter(|p| !p.to_string_lossy().starts_with("--")).map(|p| here.join(p)).filter(|p| p.exists()).collect()
}
/// True if there's a lamp already, and it has taken over.
pub fn hand_over(files: &[PathBuf]) -> bool {
    std::fs::read_to_string(note()).is_ok_and(|s| tell(&s, files).unwrap_or(false))
}
fn tell(note: &str, files: &[PathBuf]) -> anyhow::Result<bool> {
    let (port, word) = note.trim().split_once(' ').ok_or_else(|| anyhow::anyhow!("not a note"))?;
    let mut s = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port.parse()?)), Duration::from_millis(400))?;
    s.set_read_timeout(Some(Duration::from_millis(1500)))?;
    // Windows only lets the program in front pass that on
    #[cfg(windows)]
    // SAFETY: only says who may come to the front.
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX);
    }
    let l = serde_json::to_string(&files.iter().map(|f| f.to_string_lossy()).collect::<Vec<_>>())?;
    writeln!(s, "{HI} {word} {l}")?;
    let mut back = String::new();
    BufReader::new(s).read_line(&mut back)?;
    Ok(back.trim() == HI)
}
/// Be the one that's open. `on` gets what others were opened with; nothing at all means: come to the front.
pub fn stay(on: impl Fn(Vec<PathBuf>) + Send + 'static) {
    if let Err(e) = answer(&note(), on) {
        tracing::warn!("another lamp won't find this one: {e:#}");
    }
}
fn answer(note: &Path, on: impl Fn(Vec<PathBuf>) + Send + 'static) -> anyhow::Result<()> {
    let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let word: String = (0..4).map(|_| format!("{:08x}", rand::random::<u32>())).collect();
    let me = format!("{} {word}", door.local_addr()?.port());
    std::fs::write(note, &me)?;
    std::thread::Builder::new().name("lamp-door".into()).spawn(move || {
        for s in door.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_millis(1000)));
            let Ok(mut back) = s.try_clone() else { continue };
            let mut line = String::new();
            // a web page could knock here too, but it doesn't know the word
            if BufReader::new(s.take(1 << 20)).read_line(&mut line).is_err() {
                continue;
            }
            if let Some(files) = line.trim_end().strip_prefix(HI).and_then(|l| l.trim_start().strip_prefix(word.as_str())) {
                let _ = writeln!(back, "{HI}");
                on(serde_json::from_str::<Vec<PathBuf>>(files.trim()).unwrap_or_default());
            }
        }
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_second_one_hands_over_and_strangers_get_nothing() {
        let note = std::env::temp_dir().join(format!("lamp-door-{}", rand::random::<u32>()));
        let (tx, rx) = std::sync::mpsc::channel();
        answer(&note, move |f| tx.send(f).unwrap()).unwrap();
        let me = std::fs::read_to_string(&note).unwrap();
        let files = vec![PathBuf::from("/m/أغنية \"one\".mp3"), PathBuf::from("/m/two words.flac")];
        assert!(tell(&me, &files).unwrap());
        assert_eq!(rx.recv().unwrap(), files);
        assert!(tell(&me, &[]).unwrap());
        assert!(rx.recv().unwrap().is_empty());
        // the wrong word, and a browser
        let port = me.split(' ').next().unwrap();
        assert!(!tell(&format!("{port} 0000"), &files).unwrap_or(false));
        let mut s = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
        s.write_all(b"POST / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut b = String::new();
        s.read_to_string(&mut b).unwrap();
        assert!(b.is_empty() && rx.try_recv().is_err());
        // nobody home
        assert!(tell("1 word", &[]).is_err());
        let _ = std::fs::remove_file(note);
    }
}
