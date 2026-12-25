//! Songs that are files on this computer: which folders to look in, and everything found there.

use crate::ui::*;
use crate::*;
use gpui::{AnyElement, FontWeight};
use lamp_audio::shelf::{self as disk, FileSong};
use lamp_core::Album;
use std::path::{Path, PathBuf};

/// The list with everything in it.
pub(crate) const ALL: &str = "files";

/// What's in your folders, put in order once so nothing has to be counted while drawing.
#[derive(Default, Clone)]
pub(crate) struct Shelf {
    pub songs: Vec<FileSong>,
    /// name, artist, cover, how many songs, year
    pub albums: Vec<(String, String, Option<String>, usize, Option<u16>)>,
    pub artists: Vec<(String, Option<String>, usize)>,
    /// playlist files: where, name, songs in it
    pub lists: Vec<(String, String, Vec<Track>)>,
    /// title, artists and album in lower case, for search
    find: Vec<String>,
}
impl Shelf {
    fn new(mut songs: Vec<FileSong>, lists: Vec<(PathBuf, Vec<PathBuf>)>) -> Self {
        for s in songs.iter_mut().filter(|s| s.track.artwork.is_none()) {
            s.track.artwork = store::get("sleeve", &s.track.id, 24 * 365);
        }
        let (mut at, mut who) = (HashMap::<String, usize>::new(), HashMap::<String, usize>::new());
        let mut s = Self::default();
        for f in &songs {
            let t = &f.track;
            if let Some(a) = &t.album {
                let i = *at.entry(format!("{a}\0{}", f.by).to_lowercase()).or_insert_with(|| {
                    s.albums.push((a.clone(), f.by.clone(), t.artwork.clone(), 0, f.year));
                    s.albums.len() - 1
                });
                s.albums[i].3 += 1;
                if s.albums[i].2.is_none() {
                    s.albums[i].2 = t.artwork.clone();
                }
            }
            if !f.by.is_empty() {
                let i = *who.entry(f.by.to_lowercase()).or_insert_with(|| {
                    s.artists.push((f.by.clone(), t.artwork.clone(), 0));
                    s.artists.len() - 1
                });
                s.artists[i].2 += 1;
            }
        }
        let known: HashMap<&str, &Track> = songs.iter().map(|f| (f.track.id.as_str(), &f.track)).collect();
        for (p, l) in lists {
            let l: Vec<Track> = l.iter().filter_map(|p| known.get(p.to_string_lossy().as_ref()).map(|t| (*t).clone())).collect();
            if !l.is_empty() {
                s.lists.push((p.to_string_lossy().into(), p.file_stem().map(|n| n.to_string_lossy().into()).unwrap_or_default(), l));
            }
        }
        s.find = songs.iter().map(|f| format!("{} {} {} {}", f.track.title, f.track.artist_line(), f.by, f.track.album.as_deref().unwrap_or_default()).to_lowercase()).collect();
        s.songs = songs;
        s
    }
    /// Every word has to be somewhere in it. Titles that start with it go first.
    pub(crate) fn search(&self, q: &str) -> Vec<Track> {
        let q = q.to_lowercase();
        let words: Vec<&str> = q.split_whitespace().collect();
        if words.is_empty() {
            return vec![];
        }
        let mut l: Vec<(u8, &Track)> = self.find.iter().zip(&self.songs).filter(|(f, _)| words.iter().all(|w| f.contains(w))).map(|(f, s)| (if f.starts_with(&q) { 0 } else if f.contains(&q) { 1 } else { 2 }, &s.track)).collect();
        l.sort_by_key(|x| x.0);
        l.into_iter().take(30).map(|x| x.1.clone()).collect()
    }
    pub(crate) fn by(&self, artist: &str) -> Vec<Track> {
        let a = artist.to_lowercase();
        self.songs.iter().filter(|f| f.by.to_lowercase() == a || f.track.artists.iter().any(|x| x.to_lowercase() == a)).map(|f| f.track.clone()).collect()
    }
    pub(crate) fn albums_by(&self, artist: &str) -> Vec<Album> {
        let a = artist.to_lowercase();
        self.albums.iter().filter(|x| x.1.to_lowercase() == a).map(|x| Album { name: x.0.clone(), artist: x.1.clone(), artwork: x.2.clone(), year: x.4, single: false }).collect()
    }
    /// The album, in its own order. `artist` may be the album's or the song's.
    pub(crate) fn album(&self, name: &str, artist: &str) -> (Option<u16>, Vec<Track>) {
        let (n, a) = (name.to_lowercase(), artist.to_lowercase());
        let l: Vec<&FileSong> = self.songs.iter().filter(|f| f.track.album.as_ref().is_some_and(|x| x.to_lowercase() == n)).collect();
        let by = l.iter().find(|f| f.by.to_lowercase() == a || f.track.artists.iter().any(|x| x.to_lowercase() == a)).map(|f| f.by.clone());
        let l: Vec<&FileSong> = l.into_iter().filter(|f| by.as_ref().is_none_or(|b| *b == f.by)).collect();
        (l.iter().find_map(|f| f.year), l.iter().map(|f| f.track.clone()).collect())
    }
    pub(crate) fn lossless(&self, id: &str) -> bool {
        self.songs.iter().any(|f| f.lossless && f.track.id == id)
    }
}

fn keep() -> PathBuf {
    store::dir().join("files")
}

impl Lamp {
    pub(crate) fn wake_files(&mut self, cx: &mut Context<Self>) {
        if self.settings.folders.is_empty() {
            return;
        }
        let was = rt().spawn_blocking(|| Shelf::new(disk::kept(&keep()), vec![]));
        cx.spawn(async move |this, cx| {
            let was = was.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.disk = Arc::new(was);
                this.look_in_folders(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// See what's new in your folders.
    pub(crate) fn look_in_folders(&mut self, cx: &mut Context<Self>) {
        if self.disk_busy {
            self.disk_again = true;
            return;
        }
        self.disk_busy = true;
        let folders: Vec<PathBuf> = self.settings.folders.iter().map(PathBuf::from).collect();
        let look = rt().spawn_blocking(move || Shelf::new(disk::scan(&folders, &keep()), disk::lists(&folders)));
        cx.spawn(async move |this, cx| {
            let found = look.await;
            let _ = this.update(cx, |this, cx| {
                this.disk_busy = false;
                if let Ok(s) = found {
                    this.disk = Arc::new(s);
                }
                // the page that shows them
                let shown = this.open.as_ref().filter(|o| o.list.from == From::On(Service::Files)).map(|o| o.list.p.id.clone());
                if let Some(l) = shown {
                    let t = this.disk_list(&l);
                    if let Some(o) = &mut this.open {
                        (o.tracks, o.loading) = (t, false);
                    }
                }
                if std::mem::take(&mut this.disk_again) {
                    this.look_in_folders(cx);
                } else {
                    this.dress(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Files that came without a cover get the one the song has on YouTube Music, one at a time and not in a hurry.
    fn dress(&mut self, cx: &mut Context<Self>) {
        let bare: Vec<Track> = self.disk.songs.iter().map(|s| &s.track).filter(|t| t.artwork.is_none() && !t.artists.is_empty() && !self.undressed.contains(&t.id)).take(400).cloned().collect();
        if bare.is_empty() || std::mem::replace(&mut self.dressing, true) {
            return;
        }
        let y = self.ytm.clone();
        cx.spawn(async move |this, cx| {
            for t in bare {
                let (y2, t2) = (y.clone(), t.clone());
                let found = services::job(async move { y2.search_tracks(&format!("{} {}", t2.title, t2.artist_line())).await }).await;
                let art = found.ok().and_then(|l| matching::best(&t, &l).and_then(|m| m.artwork.clone()));
                let ok = this.update(cx, |this, cx| {
                    let Some(a) = art else { return drop(this.undressed.insert(t.id.clone())) };
                    store::put("sleeve", &t.id, &a);
                    this.put_on(&t.id, &a);
                    cx.notify();
                });
                if ok.is_err() {
                    return;
                }
                cx.background_executor().timer(Duration::from_millis(900)).await;
            }
            let _ = this.update(cx, |this, _| this.dressing = false);
        })
        .detach();
    }
    /// This song's cover, everywhere it's shown.
    fn put_on(&mut self, id: &str, art: &str) {
        let set = |t: &mut Track| {
            if t.id == id && t.artwork.is_none() {
                t.artwork = Some(art.into());
            }
        };
        let d = Arc::make_mut(&mut self.disk);
        d.songs.iter_mut().for_each(|s| set(&mut s.track));
        if let Some(s) = d.songs.iter().find(|s| s.track.id == id) {
            let (al, by) = (s.track.album.clone().unwrap_or_default(), s.by.clone());
            d.albums.iter_mut().filter(|a| a.0 == al && a.1 == by && a.2.is_none()).for_each(|a| a.2 = Some(art.into()));
            d.artists.iter_mut().filter(|a| a.0 == by && a.1.is_none()).for_each(|a| a.1 = Some(art.into()));
        }
        d.lists.iter_mut().flat_map(|l| &mut l.2).for_each(set);
        self.queue.each_mut().for_each(set);
        if let Some(o) = self.open.as_mut().filter(|o| o.list.from == From::On(Service::Files)) {
            o.tracks.iter_mut().for_each(set);
        }
    }

    pub(crate) fn disk_list(&self, id: &str) -> Vec<Track> {
        if id == ALL {
            return self.disk.songs.iter().map(|s| s.track.clone()).collect();
        }
        self.disk.lists.iter().find(|l| l.0 == id).map(|l| l.2.clone()).unwrap_or_default()
    }
    pub(crate) fn disk_as_lists(&self) -> Vec<List> {
        if self.settings.folders.is_empty() {
            return vec![];
        }
        let list = |id: &str, name: &str, art: Option<String>, n: usize| List { p: PlaylistSummary { id: id.into(), name: name.into(), artwork: art, track_count: Some(n as u64) }, from: From::On(Service::Files) };
        std::iter::once(list(ALL, "On this PC", self.disk.songs.iter().find_map(|s| s.track.artwork.clone()), self.disk.songs.len()))
            .chain(self.disk.lists.iter().map(|l| list(&l.0, &l.1, l.2.iter().find_map(|t| t.artwork.clone()), l.2.len())))
            .collect()
    }

    /// Ask for a folder, and look in it.
    pub(crate) fn pick_folder(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let Ok(ask) = this.update(cx, |_, cx| cx.prompt_for_paths(gpui::PathPromptOptions { files: false, directories: true, multiple: true, prompt: None })) else { return };
            if let Ok(Ok(Some(l))) = ask.await {
                let _ = this.update(cx, |this, cx| this.add_folders(l, cx));
            }
        })
        .detach();
    }
    pub(crate) fn add_folders(&mut self, l: Vec<PathBuf>, cx: &mut Context<Self>) {
        for p in l {
            // one inside another is already looked through
            let f = &mut self.settings.folders;
            if !f.iter().any(|h| p.starts_with(h)) {
                f.retain(|h| !Path::new(h).starts_with(&p));
                f.push(p.to_string_lossy().into());
            }
        }
        self.settings.save();
        self.look_in_folders(cx);
        cx.notify();
    }
    pub(crate) fn drop_folder(&mut self, f: &str, cx: &mut Context<Self>) {
        self.settings.folders.retain(|h| h != f);
        self.settings.save();
        self.look_in_folders(cx);
        cx.notify();
    }
    /// Files or folders let go of over lamp: songs play right away, folders join the library.
    pub(crate) fn dropped(&mut self, l: &[PathBuf], cx: &mut Context<Self>) {
        let (dirs, files): (Vec<PathBuf>, Vec<PathBuf>) = l.iter().cloned().partition(|p| p.is_dir());
        let files: Vec<PathBuf> = files.into_iter().filter(|p| disk::is_song(p)).collect();
        if !dirs.is_empty() {
            let name = dirs[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            self.toast(if dirs.len() == 1 { format!("added {name}") } else { format!("added {} folders", dirs.len()) }, cx);
            self.add_folders(dirs, cx);
        }
        if files.is_empty() {
            return;
        }
        let read = rt().spawn_blocking(move || files.iter().filter_map(|p| disk::read(p, &keep())).map(|s| s.track).collect::<Vec<_>>());
        cx.spawn(async move |this, cx| {
            let t = read.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| if t.is_empty() { this.toast("lamp can't play that", cx) } else { this.play_list(t, 0, cx) });
        })
        .detach();
    }

    pub(crate) fn on_file(&mut self, e: lamp_audio::player::Event, cx: &mut Context<Self>) {
        use lamp_audio::player::Event as E;
        let cur = self.queue.current().filter(|_| self.voice() == Some(Service::Files)).map(|t| t.id.clone()).unwrap_or_default();
        match e {
            E::Playing { id, secs } if id == cur => {
                self.loading = false;
                self.report(secs, true, cx);
                if let Some(s) = self.room_seek.take() {
                    self.seek(s);
                }
            }
            E::Paused { id, secs } if id == cur => self.report(secs, false, cx),
            E::Length { id, secs } if id == cur => self.dur = secs,
            E::Ended { id } if id == cur => self.next(true, cx),
            E::Failed { id, why } if id == cur => {
                if let Some(t) = self.queue.current().cloned() {
                    self.play_elsewhere(&t, &why, cx);
                }
            }
            E::Ahead { id, at, bands, fine } if id == cur => self.know_ahead(at, 1. / 60., &bands, &fine),
            _ => return,
        }
        cx.notify();
    }

    /// Your folders, as a row next to the services.
    pub(crate) fn folder_row(&mut self, manage: bool, cx: &mut Context<Self>) -> AnyElement {
        let folders = self.settings.folders.clone();
        let n = self.disk.songs.len();
        let line = match (folders.is_empty(), self.disk_busy) {
            (true, _) => "songs you have as files".to_string(),
            (_, true) if n == 0 => "looking\u{2026}".into(),
            _ => format!("{n} song{}", if n == 1 { "" } else { "s" }),
        };
        let rows = folders.iter().filter(|_| manage).enumerate().map(|(i, f)| {
            let f = f.clone();
            let gone = !Path::new(&f).is_dir();
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .pl(px(66.))
                .pr(px(10.))
                .child(muted(12.5).flex_1().min_w_0().truncate().when(gone, |d| d.text_color(rgb(theme::BAD))).child(f.clone()))
                .child(round(("fold-x", i), "x", 24., None, "Remove").on_click(cx.listener(move |this, _, _, cx| this.drop_folder(&f, cx))))
        });
        let rows: Vec<_> = rows.collect();
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("svc-files")
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .p(px(10.))
                    .rounded(px(17.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(theme::HOVER)))
                    .on_click(cx.listener(|this, _, _, cx| this.pick_folder(cx)))
                    .child(div().size(px(42.)).flex_none().flex().items_center().justify_center().child(view::badge("svc-files-mark", Service::Files, 36.)))
                    .child(div().flex_1().min_w_0().child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(Service::Files.name())).child(muted(12.5).child(line)))
                    .child(button("svc-files-add", "add folder").on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.pick_folder(cx)
                    }))),
            )
            .children(rows)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_songs_by_words_and_albums_by_any_artist() {
        let s = |title: &str, by: &str, album: &str, artists: &[&str]| -> FileSong {
            let t = Track { id: format!("/m/{title}"), service: Service::Files, title: title.into(), artists: artists.iter().map(|a| a.to_string()).collect(), album: Some(album.into()), duration_ms: None, artwork: None };
            FileSong::for_test(t, by)
        };
        let l = Shelf::new(vec![s("Night Drive", "Midnite", "Tape", &["Midnite", "LX22"]), s("Slow One", "Midnite", "Tape", &["Midnite"]), s("Tape Hiss", "Other", "Tape", &["Other"])], vec![]);
        assert_eq!(l.albums.len(), 2);
        assert_eq!(l.search("lx22 night")[0].title, "Night Drive");
        assert_eq!(l.search("tape")[0].title, "Tape Hiss");
        assert_eq!(l.album("tape", "lx22").1.len(), 2);
        assert_eq!(l.by("LX22").len(), 1);
        assert!(l.search("nothing like it").is_empty());
    }
}
