//! The music video beside a song, whoever plays the sound: YouTube's video for it runs silent in lamp's second page and
//! follows the song's clock. Talking and intros that aren't music are skipped where SponsorBlock's listeners marked them.

use crate::ui::*;
use crate::*;

#[derive(Default)]
pub(crate) struct Clip {
    /// the song it's for
    song: String,
    /// videos that could be it, best first; None while looking
    found: Option<Vec<Track>>,
    at: usize,
    /// parts of the video that aren't in the song
    skip: Vec<(f64, f64)>,
    /// what the page was told to show
    shown: Option<String>,
    pub ad: bool,
    pub live: bool,
    /// this song has no video; while looking, what it was for the song before
    none: bool,
}

/// For trying things where there are no videos: a picture that stands in for one (LAMP_FILM=a file).
pub(crate) fn stand_in() -> Option<std::path::PathBuf> {
    static P: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    P.get_or_init(|| std::env::var_os("LAMP_FILM").map(Into::into)).clone()
}

/// Only on Windows can lamp draw over a video.
fn can_stack() -> bool {
    cfg!(windows) || stand_in().is_some()
}

/// Where the video is when the song is at `pos`.
pub(crate) fn on_video(pos: f64, skip: &[(f64, f64)]) -> f64 {
    skip.iter().fold(pos, |p, (a, b)| if p >= *a { p + (b - a) } else { p })
}

/// Videos that could be this song's own, best first.
pub(crate) fn rank(t: &Track, found: Vec<Track>) -> Vec<Track> {
    let mut l: Vec<(f32, Track)> = found
        .into_iter()
        // the same artist isn't enough: it has to be this song
        .filter(|v| matching::same_title(&t.title, &v.title))
        .map(|v| {
            let title = v.title.to_lowercase();
            let own = matching::same_artist(t, &v) == Some(true) || t.artists.iter().any(|a| title.contains(&a.to_lowercase()));
            let not = ["lyric", "letra", "legendado", "sub.", "cover", "karaoke", "reaction", "8d", "slowed", "sped up", "nightcore", "tutorial", "instrumental", "audio"].iter().filter(|w| title.contains(**w)).count();
            let far = match (t.duration_ms, v.duration_ms) {
                (Some(a), Some(b)) => (a.abs_diff(b) as f32 / 1000. / 60.).min(2.),
                _ => 0.5,
            };
            (matching::alike(t, &v) + own as u8 as f32 * 0.5 - not as f32 * 0.35 - far * 0.25 + title.contains("official") as u8 as f32 * 0.1, v)
        })
        .filter(|(s, _)| *s > 0.45)
        .collect();
    l.sort_by(|a, b| b.0.total_cmp(&a.0));
    l.into_iter().map(|(_, v)| v).take(6).collect()
}

/// Only the first letters of a hash go out, so nobody learns which video it is.
pub(crate) fn not_music(id: &str) -> anyhow::Result<Vec<(f64, f64)>> {
    use sha2::Digest;
    let h: String = sha2::Sha256::digest(id.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    let mut r = ureq::get(format!("https://sponsor.ajay.app/api/skipSegments/{}?category=music_offtopic", &h[..4])).config().timeout_global(Some(Duration::from_secs(8))).build().call()?;
    let v: serde_json::Value = serde_json::from_str(&r.body_mut().read_to_string()?)?;
    let mut l: Vec<(f64, f64)> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["videoID"] == id)
        .flat_map(|x| x["segments"].as_array().cloned().unwrap_or_default())
        .filter(|s| s["actionType"].as_str().is_none_or(|a| a == "skip"))
        .filter_map(|s| Some((s["segment"][0].as_f64()?, s["segment"][1].as_f64()?)))
        .filter(|(a, b)| b > a)
        .collect();
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    // overlapping marks count once
    let mut out: Vec<(f64, f64)> = Vec::new();
    for s in l {
        match out.last_mut() {
            Some(o) if s.0 <= o.1 => o.1 = o.1.max(s.1),
            _ => out.push(s),
        }
    }
    Ok(out)
}

/// If this moment is in a part to leave out: where the music goes on. Not worth it for a second or two.
pub(crate) fn past_talk(pos: f64, cuts: &[(f64, f64)]) -> Option<f64> {
    cuts.iter().find(|(a, b)| b - a > 2.5 && pos >= *a && pos < b - 1.).map(|c| c.1)
}

/// Where a colour is on the wheel, in degrees.
pub(crate) fn hue_of(c: u32) -> f32 {
    let [r, g, b] = [16, 8, 0].map(|s| ((c >> s) & 0xff) as f32);
    (3f32.sqrt() * (g - b)).atan2(2. * r - g - b).to_degrees()
}
/// Along its line: tenths of a second round the middle, up to fifteen seconds at the ends.
fn nudge_of(f: f32) -> f64 {
    let x = f as f64 * 2. - 1.;
    (x.abs().powf(1.9) * 15. * x.signum() * 10.).round() / 10.
}
fn nudge_at(s: f64) -> f32 {
    (0.5 + 0.5 * (s.abs() / 15.).powf(1. / 1.9) * s.signum()) as f32
}

impl Lamp {
    /// A music video as the song itself: which parts of it aren't music?
    pub(crate) fn find_talk(&mut self, id: &str, cx: &mut Context<Self>) {
        self.talk = Default::default();
        if !self.settings.skip_talk || self.room.is_some() {
            return;
        }
        let (id, id2) = (id.to_string(), id.to_string());
        let look = rt().spawn_blocking(move || not_music(&id2).unwrap_or_default());
        cx.spawn(async move |this, cx| {
            let l = look.await.unwrap_or_default();
            let _ = this.update(cx, |this, _| this.talk = (id, l));
        })
        .detach();
    }
    /// What plays is a video itself. (A song that has one stays a song: YouTube Music's own switch stops the music to get
    /// the video, so lamp has it come up beside it, silent, and only shows it once it runs.)
    pub(crate) fn own_video(&self) -> bool {
        self.voice() == Some(Service::YouTubeMusic) && self.av == "video"
    }
    /// The colours of the picture, for whichever page shows it.
    pub(crate) fn tell_film(&self) {
        let look = match self.settings.film.as_str() {
            "tint" => {
                format!("tint:{}", (hue_of(self.accent) - 40.).round()) // sepia is about 40 degrees already
            }
            k => k.to_string(),
        };
        for (p, beside) in self.player.as_deref().into_iter().map(|p| (p, false)).chain(self.preview.as_deref().map(|p| (p, true))) {
            let _ = p.film(&look, if self.im.on { self.settings.film_big } else { self.film_under() }, self.film_id().and_then(|id| self.settings.clip_zoom.get(&id)).copied().unwrap_or(1.), beside && !self.watching());
        }
    }

    /// A still of the song's video.
    pub(crate) fn clip_still(&self) -> Option<String> {
        if self.own_video() {
            return self.queue.current().and_then(|t| t.artwork.clone());
        }
        self.clip.found.as_ref()?.get(self.clip.at).map(|v| format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", v.id))
    }

    /// A video is what's being looked at.
    pub(crate) fn watching(&self) -> bool {
        self.film_on() && (self.im.on || self.page == Page::Now)
    }
    /// There's no video for this song: the button is off and the cover shows. The switch itself stays as it was, so
    /// the next song that has one shows it.
    pub(crate) fn filmless(&self) -> bool {
        self.clip.none && !self.own_video() && !self.trying_out()
    }
    /// (on the build machine every song has one)
    fn trying_out(&self) -> bool {
        stand_in().is_some() || std::env::var_os("LAMP_TRY_FILM").is_some()
    }
    pub(crate) fn film_on(&self) -> bool {
        self.settings.show_film && !self.filmless()
    }
    /// There's a picture to show now. Until there is, everything stays the way it was.
    pub(crate) fn film_ready(&self) -> bool {
        self.trying_film() || if self.own_video() { !self.loading } else { self.clip.live && self.clip.shown.is_some() }
    }
    /// The video fills the window and lamp is drawn over it: on the now playing page, or full screen.
    pub(crate) fn film_under(&self) -> bool {
        can_stack() && self.film_on() && if self.im.on { self.scene() == "cinema" && self.settings.film_big } else { self.page == Page::Now && self.settings.film_behind }
    }
    /// From behind lamp to its frame: the page goes away for a moment, or lamp would still be in front of it there.
    pub(crate) fn film_moves(&self) -> bool {
        self.film_top && !self.film_under()
    }
    /// It takes turns with what's on the big screen of the rave.
    pub(crate) fn film_on_stage(&self) -> bool {
        self.settings.film_stage && !self.settings.easy && !self.filmless() && self.on_visual() == "rave" && lamp_shelf::viz::has_screen(self.night())
    }
    /// The pocket player is showing it.
    pub(crate) fn film_in_pocket(&self) -> bool {
        self.pocket_film && self.island.is_some() && !self.filmless()
    }
    /// It shows in a frame of its own on the now playing page.
    pub(crate) fn film_framed(&self) -> bool {
        self.film_on() && self.film_ready() && !self.film_under()
    }
    /// This song has a video and its button is in sight: the page for it is made now, not when the button is pressed.
    pub(crate) fn film_near(&self) -> bool {
        self.front && self.playing && (self.im.on || self.page == Page::Now) && self.clock() > 5. && self.clip.found.as_ref().is_some_and(|f| !f.is_empty())
    }
    pub(crate) fn wants_clip(&self) -> bool {
        (self.watching() || self.film_on_stage() || self.film_in_pocket()) && !(self.voice() == Some(Service::YouTubeMusic) && self.av.is_empty()) && self.queue.current().is_some() && self.parked.is_none() && !self.own_video() && self.ad.is_none() && !self.loading
    }
    /// The video that shows, whichever page it's on.
    pub(crate) fn film_id(&self) -> Option<String> {
        if self.own_video() {
            return self.alt.clone().or(self.queue.current().map(|t| t.id.clone()));
        }
        self.clip.found.as_ref()?.get(self.clip.at).map(|v| v.id.clone())
    }
    pub(crate) fn shape_film(&mut self, own: bool, a: f32, cx: &mut Context<Self>) {
        if own == self.own_video() && (0.3..5.).contains(&a) && a != self.film_shape {
            self.film_shape = a;
            cx.notify();
        }
    }
    fn late(&self) -> f64 {
        self.clip.found.as_ref().and_then(|f| f.get(self.clip.at)).and_then(|v| self.settings.clip_nudge.get(&v.id)).copied().unwrap_or(0.)
    }
    fn clip_at(&self) -> f64 {
        on_video(self.clock() + self.late(), &self.clip.skip)
    }
    /// The song's own video: how close it is, and how far ahead of the song.
    pub(crate) fn turn_film(&mut self, k: view::Knob, f: f32, cx: &mut Context<Self>) {
        let Some(id) = self.film_id() else { return };
        if k == view::Knob::Zoom {
            let z = 1. + (f * 50.).round() / 50.;
            if z > 1.01 { self.settings.clip_zoom.insert(id, z) } else { self.settings.clip_zoom.remove(&id) };
            self.tell_film();
        } else {
            let s = nudge_of(f);
            if s != 0. { self.settings.clip_nudge.insert(id, s) } else { self.settings.clip_nudge.remove(&id) };
            self.tell_clip();
        }
        self.save_soon = true;
        cx.notify();
    }
    pub(crate) fn film_knobs(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let id = self.film_id()?;
        let z = self.settings.clip_zoom.get(&id).copied().unwrap_or(1.);
        let late = self.late();
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(self.turned(view::Knob::Zoom, "zoom", z - 1., format!("{z:.2}\u{d7}"), cx))
                // YouTube's own video for the song is the song
                .when(!self.own_video(), |d| d.child(self.turned(view::Knob::Timing, "timing", nudge_at(late), if late == 0. { "0 s".into() } else { format!("{late:+.1} s") }, cx))),
        )
    }

    /// Find the video and tell its page what to play. Also asked for by the pocket player, which may be all there is to see.
    pub(crate) fn seek_clip(&mut self, cx: &mut Context<Self>) {
        let want = self.wants_clip();
        // whether there is one is worth knowing before anyone presses the button
        let ask = want || self.pocket_film || self.front && (self.im.on || self.page == Page::Now) && self.parked.is_none() && self.ad.is_none() && !self.loading && !self.own_video() && self.clock() > 1.;
        if self.own_video() {
            self.clip.none = false;
        }
        let (stage, pocket) = (self.film_on_stage(), self.film_in_pocket());
        let film = (self.watching() || stage || pocket, self.accent, format!("{}{}{}{stage}{pocket}{}", self.settings.film, self.im.on, self.film_under() || self.settings.film_big, self.watching()), self.film_id());
        if film.0 && film != self.snd.film {
            self.snd.film = film;
            self.tell_film();
        }
        if let Some(t) = self.queue.current().filter(|_| ask).cloned() {
            if self.clip.song != t.id {
                self.clip = Clip { song: t.id.clone(), shown: self.clip.shown.take(), none: self.clip.none, ..Default::default() };
                self.find_clip(t, cx);
            }
        }
        let id = self.clip.found.as_ref().filter(|_| want).and_then(|f| f.get(self.clip.at)).map(|v| v.id.clone());
        if let Some(p) = &self.preview {
            if id != self.clip.shown {
                match &id {
                    Some(v) => {
                        let _ = p.set_volume(0.);
                        let _ = p.clip(v, self.clip_at());
                    }
                    None => {
                        let _ = p.unfollow();
                    }
                }
                self.clip.shown = id.clone();
                (self.clip.live, self.clip.ad) = (false, false);
                self.pocket_still.1 = None;
            }
        }
        // the stage and the pocket player get small pictures of it, from whichever page plays it
        let ready = self.film_ready();
        let ask = (if pocket && ready { 24 } else if stage && ready { 15 } else { 0 }, self.own_video(), self.film_id());
        if ask != self.snd.frames {
            for (p, own) in self.player.iter().map(|p| (p, true)).chain(self.preview.iter().map(|p| (p, false))) {
                let _ = p.frames(if ask.1 == own { ask.0 } else { 0 }, pocket);
            }
            self.pocket_still.1 = None;
            self.snd.frames = ask;
        }
    }

    /// Once per redraw: show the video, put it away.
    pub(crate) fn run_clip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.seek_clip(cx);
        let mut out = false;
        if let Some(p) = self.preview.clone() {
            out = self.clip.shown.is_some() && self.watching() && !self.film_moves() && self.clip.live && (self.menu.is_none() && self.setting.is_none() || self.film_top) && self.connect.is_none() && (self.film_top || !self.film_under());
            let b = self.film_bounds(window);
            if out && b.size.width > px(10.) {
                let _ = p.show_at(f32::from(b.origin.x) as f64, f32::from(b.origin.y) as f64, f32::from(b.size.width) as f64, f32::from(b.size.height) as f64);
            } else if self.clip_out {
                if self.may_hide(window, cx) {
                    let _ = p.hide();
                    self.keyboard_back(window, cx);
                } else {
                    out = true;
                }
            }
        }
        self.clip_out = out;
    }

    /// The picture is on the screen.
    pub(crate) fn film_live(&self) -> bool {
        self.clip_out || (self.web_out && self.video_shown)
    }
    /// The build machine can't play a video: there the page itself stands in for one, whatever is on it.
    pub(crate) fn trying_film(&self) -> bool {
        static TRY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *TRY.get_or_init(|| std::env::var_os("LAMP_TRY_FILM").is_some() || stand_in().is_some()) && self.watching()
    }
    /// Where the picture goes: its frame, or the whole window.
    pub(crate) fn film_bounds(&self, window: &Window) -> Bounds<Pixels> {
        if !self.im.on && self.film_under() { Bounds { origin: Default::default(), size: window.viewport_size() } } else { self.video_bounds.get() }
    }
    /// How far lamp's own wall is open for the picture behind it, 0..1.
    pub(crate) fn film_open(&self) -> f32 {
        // (a moment for the page to be where it should)
        self.film_since.map_or(0., |s| ((s.elapsed().as_secs_f32() - 0.10) / 0.7).clamp(0., 1.))
    }
    /// The picture may go. Behind lamp the wall comes back in front of it first, or the desktop would show for a moment.
    pub(crate) fn may_hide(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.film_top || self.film_since.take().is_none() {
            return true;
        }
        let me = cx.entity();
        window.on_next_frame(move |_, cx| me.update(cx, |_, cx| cx.notify()));
        window.request_animation_frame();
        false
    }
    /// With the video behind everything, lamp draws over it and not beside it, and gets the clicks.
    pub(crate) fn run_film(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // back beside it only once it's gone: it would be in front of everything
        let live = self.film_live() || stand_in().is_some() && self.film_under();
        let on = self.film_under() || self.film_top && live;
        if on && live && self.film_top && self.film_under() {
            if self.film_since.is_none() {
                self.film_since = Some(Instant::now());
            }
            if self.film_open() < 1. {
                let me = cx.entity();
                window.on_next_frame(move |_, cx| me.update(cx, |_, cx| cx.notify()));
                window.request_animation_frame();
            }
        } else {
            self.film_since = None;
        }
        if on == self.film_top {
            return;
        }
        self.film_top = on;
        window.on_next_frame(move |window, _| {
            window.set_background_appearance(if on { gpui::WindowBackgroundAppearance::Transparent } else { gpui::WindowBackgroundAppearance::Opaque });
        });
        let pages: Vec<_> = self.player.iter().chain(&self.preview).cloned().collect();
        cx.spawn(async move |_, _| pages.iter().for_each(|p| p.let_through(on))).detach();
        // the window behind lamp was painted before this was known
        let me = cx.entity();
        window.on_next_frame(move |_, cx| me.update(cx, |_, cx| cx.notify()));
        window.request_animation_frame();
    }
    /// Bigger, behind everything; or back in its frame.
    pub(crate) fn size_film(&mut self, big: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.im.on || !can_stack() {
            self.settings.film_big = big;
        } else {
            self.settings.film_behind = big;
        }
        self.settings.save();
        if big && !self.im.on && !can_stack() {
            self.immerse(window, cx);
        }
        cx.notify();
    }

    fn find_clip(&mut self, t: Track, cx: &mut Context<Self>) {
        let key = matching::version(&t);
        if let Some(v) = store::get::<Vec<Track>>("clip", &key, 24 * 14) {
            self.clip.none = v.is_empty();
            self.clip.found = Some(v);
            return self.clip_marks(cx);
        }
        // looked not long ago and there was none
        if store::get::<bool>("clipless", &key, 72).is_some() {
            (self.clip.none, self.clip.found) = (true, Some(vec![]));
            return;
        }
        let y = self.ytm.clone();
        let t2 = t.clone();
        let ask = services::job(async move { y.videos(&format!("{} {}", t2.artists.first().cloned().unwrap_or_default(), t2.title)).await });
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let _ = this.update(cx, |this, cx| {
                if this.clip.song != t.id {
                    return;
                }
                let looked = res.is_ok();
                let l = rank(&t, res.unwrap_or_default());
                match l.is_empty() {
                    false => store::put("clip", &key, &l),
                    true if looked => store::put("clipless", &key, &true),
                    _ => {}
                }
                this.clip.none = looked && l.is_empty();
                this.clip.found = Some(l);
                this.clip_marks(cx);
                cx.notify();
            });
        })
        .detach();
    }
    fn clip_marks(&mut self, cx: &mut Context<Self>) {
        self.clip.skip.clear();
        let Some(id) = self.clip.found.as_ref().and_then(|f| f.get(self.clip.at)).map(|v| v.id.clone()) else { return };
        let i2 = id.clone();
        let job = rt().spawn_blocking(move || not_music(&i2));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(s)) = job.await {
                let _ = this.update(cx, |this, _| {
                    if this.clip.found.as_ref().and_then(|f| f.get(this.clip.at)).is_some_and(|v| v.id == id) {
                        this.clip.skip = s;
                    }
                });
            }
        })
        .detach();
    }

    /// Twice a second, and whenever the song jumps: tell the video where to be.
    pub(crate) fn tell_clip(&self) {
        if let (Some(p), true) = (&self.preview, self.clip.shown.is_some()) {
            let _ = p.follow(self.clip_at(), self.playing && !self.loading && self.ad.is_none(), self.rate());
        }
    }

    pub(crate) fn on_clip(&mut self, ev: lamp_webplay::Event, cx: &mut Context<Self>) {
        if let lamp_webplay::Event::Time { id, ready, ad, playing, .. } = &ev {
            self.snippet_heard(id.as_deref(), *playing && *ready && !*ad, cx);
        }
        if self.clip.shown.is_none() {
            return;
        }
        match ev {
            lamp_webplay::Event::Time { id, ready, ad, .. } if id == self.clip.shown => {
                if (ready, ad) != (self.clip.live, self.clip.ad) {
                    (self.clip.live, self.clip.ad) = (ready, ad);
                    cx.notify();
                }
            }
            // the page started over on the way: say it again
            lamp_webplay::Event::Page { .. } => self.tell_clip(),
            lamp_webplay::Event::Stuck { id, status, says, .. } if id == self.clip.shown => {
                tracing::warn!("the video didn't start: {status} {says}");
                self.other_clip(cx);
            }
            _ => {}
        }
    }

    fn other_clip(&mut self, cx: &mut Context<Self>) {
        let n = self.clip.found.as_ref().map(|f| f.len()).unwrap_or(0);
        if n > 1 {
            self.clip.at = (self.clip.at + 1) % n;
            self.clip_marks(cx);
        }
        cx.notify();
    }
    /// What there is to say about the video.
    pub(crate) fn film_line(&self) -> String {
        let own = self.own_video();
        let now = (!own).then_some(self.clip.found.as_ref()).flatten();
        let pick = now.and_then(|f| f.get(self.clip.at));
        if self.ad.is_some() {
            "Advert first".to_string()
        } else if own {
            String::new()
        } else {
            match (now, pick) {
                (None, _) => "Looking for the video\u{2026}".into(),
                (_, None) => "No music video for this song.".into(),
                (_, Some(_)) if self.clip.ad => "Advert before the video. Your song keeps playing.".into(),
                (_, Some(v)) => format!("{} \u{b7} {}", v.title, v.artist_line()),
            }
        }
    }

    pub(crate) fn video(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let b = self.video_bounds.clone();
        let own = self.own_video();
        let now = (!own).then(|| self.clip.found.clone()).flatten();
        let pick = now.as_ref().and_then(|f| f.get(self.clip.at)).cloned();
        let line = self.film_line();
        let waits = !own && (now.is_none() || (pick.is_some() && !self.clip.live));
        let art = self.queue.current().and_then(|t| t.artwork.clone());
        let still = self.art(art.as_ref(), 220., 16., cx);
        // the frame is the shape of the picture, as big as fits
        let room = self.film_room.clone();
        let (rw, rh) = (f32::from(room.get().size.width), f32::from(room.get().size.height));
        let (ex, ey) = match self.settings.film.as_str() { "polaroid" => (32., 74.), _ => (0., 0.) };
        let shape = if own || self.clip.live { self.film_shape } else { 16. / 9. };
        let fw = (rw - ex).min((rh - ey) * shape).max(40.);
        let size = (rw > 60. && rh > 60.).then(|| (fw + ex, fw / shape + ey));
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div().relative().flex_1().min_h_0().w_full().flex().items_center().justify_center().child(canvas(move |r, window, cx| if room.replace(r).size != r.size { window.on_next_frame(|window, _| window.refresh()); let _ = cx; }, |_, _, _, _| {}).absolute().size_full()).child(div()
                    .flex_none()
                    .map(|d| match size { Some((w, h)) => d.w(px(w)).h(px(h)), None => d.size_full() })
                    .map(|d| match self.settings.film.as_str() {
                        // the picture is a window of its own: lamp draws what goes round it
                        "polaroid" => d.p(px(16.)).pb(px(58.)).rounded(px(5.)).bg(rgb(0xf3ede0)).shadow(vec![shadow(0x000000a0, 14., 40., -8.)]),
                        _ => d,
                    })
                    .child(div()
                    .relative()
                    .size_full()
                    .rounded(px(if self.settings.film == "polaroid" { 2. } else { 18. }))
                    .bg(rgb(0x000000))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(14.))
                    .child(canvas(move |r, _, _| b.set(r), |_, _, _, _| {}).absolute().size_full())
                    .when(!self.im.on && !self.settings.show_cover, |d| d.child(still)) // otherwise the cover is beside it
                    .child(muted(13.5).max_w(relative(0.8)).truncate().child(line))
                    // the page has one just like it, for when the picture is there
                    .child(div().absolute().right(px(10.)).top(px(10.)).child(round("film-big", "grow", 36., None, "Behind everything").bg(rgba(0x000000a0)).on_click(cx.listener(|this, _, window, cx| this.size_film(true, window, cx)))))
                    .when(waits, |d| d.child(ghost("clip-wait", Some(120.), 6., 3.))))),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_nudge_stays_where_it_was_put() {
        for s in [-15., -3.2, -0.1, 0., 0.3, 1.5, 9.9] {
            assert!((nudge_of(nudge_at(s)) - s).abs() < 0.11, "{s}");
        }
    }
    #[test]
    fn talking_is_left_out_but_not_a_second_of_it() {
        let cuts = [(0., 14.), (90., 91.5), (200., 230.)];
        assert_eq!(super::past_talk(0.4, &cuts), Some(14.));
        assert_eq!(super::past_talk(13.5, &cuts), None); // nearly over anyway
        assert_eq!(super::past_talk(90.5, &cuts), None);
        assert_eq!(super::past_talk(150., &cuts), None);
        assert_eq!(super::past_talk(205., &cuts), Some(230.));
    }
    #[test]
    fn the_video_waits_for_its_intro() {
        let s = [(0., 20.), (100., 130.)];
        assert_eq!(on_video(0., &s), 20.);
        assert_eq!(on_video(79., &s), 99.);
        assert_eq!(on_video(81., &s), 131.);
        assert_eq!(on_video(5., &[]), 5.);
    }
    #[test]
    fn the_real_video_wins() {
        let v = |title: &str, by: &str, s: u64| Track { id: title.into(), service: Service::YouTubeMusic, title: title.into(), artists: vec![by.into()], album: None, duration_ms: Some(s * 1000), artwork: None };
        let l = rank(&v("Nude", "Radiohead", 255), vec![v("Nude - Radiohead (cover)", "Someone", 240), v("Radiohead - Nude (Lyrics)", "GTL", 256), v("Nude", "Radiohead", 257), v("Creep", "Radiohead", 240)]);
        assert_eq!(l[0].title, "Nude");
        assert!(!l.iter().any(|x| x.title == "Creep"));
    }
}
