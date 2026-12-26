//! Playing: the queue, all three players, finding a song elsewhere when its own service can't play it, the sleep
//! timer, history, lyrics, and listening together.

use crate::*;
use lamp_core::Repeat;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Sleep {
    Off,
    At(Instant),
    EndOfSong,
}

/// What you played, newest first, whoever played it; what a service remembers goes after.
pub(crate) fn blend(recent: &mut Vec<Track>, mine: Vec<Track>) {
    let mut seen = std::collections::HashSet::new();
    *recent = mine.into_iter().chain(std::mem::take(recent)).filter(|t| t.artwork.is_some() && seen.insert(matching::key(t))).take(24).collect();
}

impl Lamp {
    /// Who is making the sound for the current song.
    pub(crate) fn voice(&self) -> Option<Service> {
        self.queue.current().map(|t| if self.alt.is_some() { Service::YouTubeMusic } else { t.service })
    }

    // ---------- starting things ----------

    /// Play a list from one of its songs; when it runs out, the endless mix takes over.
    pub(crate) fn play_list(&mut self, tracks: Vec<Track>, i: usize, cx: &mut Context<Self>) {
        if tracks.is_empty() {
            return;
        }
        self.keep_history();
        let (repeat, shuffled) = (self.queue.repeat, self.shuffled);
        self.queue = Queue::new(tracks);
        self.queue.repeat = repeat;
        self.queue.jump(i);
        if shuffled {
            self.queue.shuffle();
        }
        self.start_current(cx);
    }
    /// One song, and an endless mix that starts from it.
    pub(crate) fn play_one(&mut self, t: Track, cx: &mut Context<Self>) {
        self.keep_history();
        let repeat = self.queue.repeat;
        self.queue = Queue::new(vec![t]);
        self.queue.repeat = repeat;
        self.start_current(cx);
        self.fetch_mix(cx);
    }
    pub(crate) fn play_shuffled(&mut self, tracks: Vec<Track>, cx: &mut Context<Self>) {
        if tracks.is_empty() {
            return;
        }
        let i = rand::random_range(0..tracks.len());
        let mut t = tracks;
        t.swap(0, i);
        self.shuffled = true;
        self.play_list(t, 0, cx);
    }
    /// Before the queue is replaced, remember what was played, so Back still goes there.
    fn keep_history(&mut self) {
        if let Some(i) = self.queue.current_index() {
            self.past.extend(self.queue.tracks()[..=i].iter().cloned());
            let n = self.past.len().saturating_sub(200);
            self.past.drain(..n);
        }
    }

    /// Line up what goes well with the song that's on, a few at a time, so there's something next right away.
    pub(crate) fn fetch_mix(&mut self, cx: &mut Context<Self>) {
        // from what you're hearing now; if that's what the last ones came from, from where they led
        let now = self.queue.current().cloned();
        let Some(seed) = now.filter(|t| t.id != self.mix_seed).or_else(|| self.queue.tracks().last().cloned()) else { return };
        if self.fetching_mix || !self.settings.endless {
            return;
        }
        self.fetching_mix = true;
        self.mix_seed = seed.id.clone();
        let ask = self.ask_radio(&seed);
        let plays = rt().spawn_blocking(store::plays);
        let home = self.queue.tracks().first().map(|t| t.id.clone());
        cx.spawn(async move |this, cx| {
            let radio = ask.await;
            let plays = plays.await.unwrap_or_default();
            let ready = this.update(cx, |this, _| {
                let radio = radio.unwrap_or_default();
                let mut taste = upnext::Taste { liked: this.liked_keys.clone(), skipped: this.skipped.iter().cloned().collect(), ..Default::default() };
                let mut add = |t: &Track, n: f32| *taste.artists.entry(t.artists.first().map(|a| a.to_lowercase()).unwrap_or_default()).or_default() += n;
                this.liked.iter().for_each(|t| add(t, 1.));
                plays.iter().rev().take(1500).for_each(|p| add(&p.track, 0.5));
                taste.had = this.queue.tracks().iter().chain(this.past.iter().rev().take(120)).chain(plays.iter().rev().take(40).map(|p| &p.track)).map(matching::key).collect();
                upnext::order(&seed, radio, &taste)
            });
            // a service that can't play them has no use for its own copies: each would have to be found again
            let on = this.update(cx, |this, _| if this.plays(seed.service) { seed.service } else { Service::YouTubeMusic }).unwrap_or(Service::YouTubeMusic);
            for (n, group) in ready.unwrap_or_default().chunks(6).enumerate() {
                // the queue may have been replaced while they were on their way
                let same = |l: &Lamp| l.queue.tracks().first().map(|t| t.id.clone()) == home;
                let Ok(Some(found)) = this.update(cx, |this, _| same(this).then(|| this.ask_same(group.to_vec(), on))) else { break };
                let found = found.await.unwrap_or_default();
                let _ = this.update(cx, |this, cx| {
                    if same(this) {
                        this.queue.extend(found);
                        cx.notify();
                    }
                });
                if n >= 4 {
                    break;
                }
            }
            let _ = this.update(cx, |this, _| this.fetching_mix = false);
        })
        .detach();
    }

    fn hush_others(&self, keep: Service) {
        if keep != Service::AppleMusic {
            if let Some(a) = &self.apple {
                let _ = a.pause();
            }
        }
        if keep != Service::Spotify && self.spotify_plays() {
            if let Some(sp) = self.spotify.clone() {
                rt().spawn(async move { sp.pause().await });
            }
        }
        if keep != Service::Files {
            self.files.stop();
        }
        if keep != Service::YouTubeMusic {
            if let Some(p) = &self.player {
                let _ = p.pause();
            }
        }
    }

    pub(crate) fn start_current(&mut self, cx: &mut Context<Self>) {
        self.parked = None;
        self.echo_away();
        self.note_play();
        let Some(t) = self.queue.current().cloned() else {
            self.playing = false;
            cx.notify();
            return;
        };
        self.look_for(&t, cx);
        self.alt = None;
        self.ad = None;
        self.ahead = None;
        self.tries = 0;
        self.started = Instant::now();
        self.loading = true;
        self.av_switched = false;
        self.pos = 0.;
        self.heard = 0.;
        self.dur = t.duration_ms.map(|ms| ms as f64 / 1000.).unwrap_or(0.);
        self.sp_anchor = None;
        self.level = None;
        self.player_error = None;
        let elsewhere = match t.service {
            Service::YouTubeMusic => false,
            Service::Files if std::path::Path::new(&t.id).is_file() => {
                self.hush_others(Service::Files);
                self.files.load(&t.id, 0.);
                false
            }
            Service::Files => true,
            Service::Spotify if self.spotify_plays() && !self.spotify.as_ref().is_some_and(|s| s.refuses()) => {
                self.hush_others(Service::Spotify);
                self.spotify_load(t.id.clone());
                false
            }
            // signed in before: come back first, then play
            Service::Spotify if self.sp_account.is_none() && self.settings.spotify_linked && self.sp_error.is_none() && !self.sp_connecting => {
                self.wake_spotify(true, cx);
                cx.notify();
                return;
            }
            Service::Spotify => true,
            // Apple's page is still starting: play as soon as it knows you
            Service::AppleMusic if self.settings.apple_linked && !self.am_ready && self.am_error.is_none() => {
                self.apple_pending |= self.apple.is_none();
                self.am_next = true;
                self.hush_others(Service::AppleMusic);
                cx.notify();
                return;
            }
            Service::AppleMusic => match self.apple.as_ref().filter(|_| self.am_signed_in && !self.am_taste) {
                Some(a) => {
                    let _ = a.set_volume(self.volume);
                    let r = a.play(&t.id);
                    self.hush_others(Service::AppleMusic);
                    r.is_err()
                }
                None => true,
            },
        };
        if t.service == Service::YouTubeMusic {
            self.play_on_web(&t.id.clone(), cx);
        } else if elsewhere {
            let why = self.why_not(t.service);
            self.play_elsewhere(&t, &why, cx);
        }
        self.after_start(&t, cx);
    }

    /// Apple didn't play this song: let YouTube Music do it.
    pub(crate) fn not_on_apple(&mut self, id: Option<String>, why: &str, cx: &mut Context<Self>) {
        let Some(t) = self.queue.current().filter(|t| t.service == Service::AppleMusic && self.alt.is_none() && Some(&t.id) == id.as_ref()).cloned() else { return };
        // it often starts the second time
        if self.tries == 0 && !self.am_taste && why.contains("didn't start") {
            self.tries = 1;
            self.started = Instant::now();
            if self.apple.as_ref().is_some_and(|a| a.play(&t.id).is_ok()) {
                return;
            }
        }
        self.play_elsewhere(&t, why, cx);
    }

    /// Can this one play whole songs right now?
    fn plays(&self, s: Service) -> bool {
        match s {
            Service::Spotify => self.spotify_plays(),
            Service::AppleMusic => self.apple.is_some() && !self.am_taste,
            _ => true,
        }
    }
    /// Why a service can't be asked at all right now.
    fn why_not(&self, s: Service) -> String {
        match s {
            Service::Spotify if self.sp_account.is_some() => "Spotify needs Premium".into(),
            Service::AppleMusic if self.am_taste => "no Apple Music subscription".into(),
            Service::Files => "the file isn't here any more".into(),
            s => format!("{} isn't connected", s.name()),
        }
    }

    fn spotify_load(&self, id: String) {
        let (Some(sp), tx) = (self.spotify.clone(), self.msg_tx.clone()) else { return };
        rt().spawn(async move {
            if let Err(e) = sp.load(&id).await {
                let _ = tx.try_send(Msg::SpTrouble(id, format!("{e:#}")));
            }
        });
    }

    /// Spotify stumbled: once more if it was only a hiccup, otherwise the song just comes from YouTube Music.
    pub(crate) fn spotify_trouble(&mut self, why: &'static str, cx: &mut Context<Self>) {
        let Some(t) = self.queue.current().cloned() else { return };
        self.tries += 1;
        self.loading = true;
        self.sp_anchor = None;
        self.started = Instant::now();
        let n = self.tries;
        tracing::warn!("{why}: {} (try {n})", t.title);
        let Some(sp) = self.spotify.clone().filter(|sp| n == 1 && !sp.refuses()) else {
            return self.play_elsewhere(&t, why, cx);
        };
        let id = t.id.clone();
        let look = rt().spawn(async move { sp.look_into(&id).await });
        cx.spawn(async move |this, cx| {
            let refused = look.await.unwrap_or(false);
            let _ = this.update(cx, |this, cx| {
                if this.tries != n || this.alt.is_some() || !this.queue.current().is_some_and(|c| c.id == t.id && c.service == t.service) {
                } else if refused {
                    this.play_elsewhere(&t, why, cx);
                } else {
                    this.started = Instant::now();
                    this.spotify_load(t.id.clone());
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Twice a second: have the next song ready, and don't wait forever for this one.
    pub(crate) fn look_ahead(&mut self, cx: &mut Context<Self>) {
        let Some(v) = self.voice().filter(|_| self.parked.is_none()) else { return };
        if self.loading {
            let late = self.started.elapsed() > Duration::from_secs(if v == Service::Spotify { 6 } else { 12 });
            match v {
                Service::AppleMusic if late && !self.am_next => {
                    let id = self.queue.current().map(|t| t.id.clone());
                    self.not_on_apple(id, "Apple Music didn't start it", cx);
                }
                Service::Spotify if late && self.sp_account.is_some() => self.spotify_trouble("Spotify didn't start it", cx),
                _ => {}
            }
            return;
        }
        let left = self.dur - self.clock();
        // a song on repeat follows itself
        let again = (v == Service::Files && self.queue.repeat == Repeat::One && self.sleep != Sleep::EndOfSong).then(|| self.queue.current().map(|t| t.id.clone())).flatten();
        let next = again.or_else(|| (self.sleep != Sleep::EndOfSong).then(|| self.queue.upcoming()).flatten().filter(|t| t.service == v).map(|t| t.id.clone()));
        match v {
            Service::AppleMusic if self.playing && self.pos > 2. && next != self.ahead => {
                if let Some(a) = &self.apple {
                    let _ = a.ahead(next.as_deref());
                }
                self.ahead = next;
            }
            Service::Files if self.playing && self.dur > 0. && left < 15. && next != self.ahead => {
                self.files.ahead(next.as_deref());
                self.ahead = next;
            }
            Service::Spotify if self.playing && self.dur > 0. && left < 40. && next.is_some() && next != self.ahead => {
                if let (Some(sp), Some(id)) = (self.spotify.clone(), next.clone()) {
                    rt().spawn(async move { sp.preload(&id).await });
                }
                self.ahead = next;
            }
            _ => {}
        }
    }

    /// Everything that follows a new song, whoever plays it.
    fn after_start(&mut self, t: &Track, cx: &mut Context<Self>) {
        if let Some(m) = &mut self.media {
            // a cover that is a file here is a file for Windows too
            let art = t.artwork.as_ref().map(|a| a.strip_prefix("file:").map_or(a.clone(), |p| format!("file://{p}")));
            m.now_playing(&t.title, &t.artist_line(), t.album.as_deref(), art.as_deref(), Some(self.dur));
        }
        self.load_lyrics(t, cx);
        self.tell_discord();
        self.tell_room();
        self.remember();
        let left = self.queue.len() - self.queue.current_index().unwrap_or(0);
        if left < 5 {
            self.fetch_mix(cx);
        }
        cx.notify();
    }

    /// The hidden YouTube Music page, started when it's first needed.
    fn play_on_web(&mut self, id: &str, cx: &mut Context<Self>) {
        self.find_talk(id, cx);
        self.hush_others(Service::YouTubeMusic);
        match &self.player {
            Some(p) => {
                if let Err(e) = p.load(id) {
                    self.player_error = Some(e.to_string());
                }
            }
            None => {
                self.web_wanted = true;
                self.web_next = Some(id.to_string());
            }
        }
    }

    /// This song's own service can't play it: find the same recording on YouTube Music and play that.
    pub(crate) fn play_elsewhere(&mut self, t: &Track, why: &str, cx: &mut Context<Self>) {
        tracing::info!("playing {} from YouTube Music: {why}", t.title);
        self.loading = true;
        self.sp_anchor = None;
        if let Some(id) = self.found.get(&t.id).cloned() {
            self.alt = Some(id.clone());
            self.play_on_web(&id, cx);
            return;
        }
        let ask = self.ask_twin(t);
        let t = t.clone();
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let _ = this.update(cx, |this, cx| {
                if this.queue.current().map(|c| &c.id) != Some(&t.id) {
                    return;
                }
                match res.ok() {
                    Some(m) => {
                        tracing::info!("that's {} by {} there", m.title, m.artist_line());
                        this.found.insert(t.id.clone(), m.id.clone());
                        this.alt = Some(m.id.clone());
                        this.play_on_web(&m.id, cx);
                    }
                    None => {
                        this.loading = false;
                        this.toast(format!("couldn't find \u{201c}{}\u{201d} anywhere. skipping", t.title), cx);
                        this.next(false, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ---------- controls ----------

    pub(crate) fn next(&mut self, ended: bool, cx: &mut Context<Self>) {
        if ended && self.sleep == Sleep::EndOfSong {
            self.sleep = Sleep::Off;
            self.playing = false;
            if let Some(a) = &self.apple {
                let _ = a.pause(); // it may be on the next one already
            }
            self.toast("good night", cx);
            self.tell_discord();
            cx.notify();
            return;
        }
        // gone within half a minute: not what you wanted now, so it won't be suggested again tonight
        if let Some(t) = self.queue.current().filter(|_| !ended && self.heard < 30. && self.heard > 1.) {
            let k = matching::key(t);
            self.skipped.push(k);
            if self.skipped.len() > 120 {
                self.skipped.remove(0);
            }
        }
        if self.queue.advance(ended).is_some() {
            self.start_current(cx);
        } else {
            self.note_play();
            self.playing = false;
            cx.notify();
        }
    }

    pub(crate) fn previous(&mut self, cx: &mut Context<Self>) {
        if self.pos > 3.0 {
            self.seek(0.0);
            self.tell_room();
        } else if self.queue.current_index().unwrap_or(0) == 0 {
            // further back than this queue: what you were playing before it
            let cur = self.queue.current().map(|t| t.id.clone());
            while self.past.last().map(|t| &t.id) == cur.as_ref() && cur.is_some() {
                self.past.pop();
            }
            if let Some(t) = self.past.pop() {
                self.queue.insert(0, t);
                self.queue.jump(0);
                self.start_current(cx);
            }
        } else if self.queue.back().is_some() {
            self.start_current(cx);
        }
        cx.notify();
    }

    pub(crate) fn toggle(&mut self, cx: &mut Context<Self>) {
        if let Some(at) = self.parked.take() {
            self.start_current(cx);
            self.room_seek = (at > 2.).then_some(at);
            return;
        }
        match self.voice() {
            None => return,
            Some(Service::Files) => {
                self.playing = !self.playing;
                if self.playing { self.files.play() } else { self.files.pause() }
            }
            Some(Service::AppleMusic) => {
                let Some(a) = &self.apple else { return };
                let _ = if self.playing { a.pause() } else { a.resume() };
                self.playing = !self.playing;
            }
            Some(Service::Spotify) => {
                let Some(sp) = self.spotify.clone() else { return };
                let play = !self.playing;
                rt().spawn(async move { if play { sp.play().await } else { sp.pause().await } });
                self.playing = play;
                self.sp_anchor = play.then(|| (Instant::now(), self.pos));
            }
            Some(Service::YouTubeMusic) => {
                let Some(p) = &self.player else { return };
                let _ = if self.playing { p.pause() } else { p.play() };
                self.playing = !self.playing;
            }
        }
        self.state_changed();
        self.tell_room();
        self.remember();
        cx.notify();
    }

    pub(crate) fn state_changed(&mut self) {
        if let Some(m) = &mut self.media {
            m.state(self.playing, self.pos);
        }
        if self.settings.hue_on {
            let _ = self.hue.send(hue::Cmd::Playing(self.playing));
        }
        if self.settings.rgb_on {
            let _ = self.rgb.send(rgb::Cmd::Playing(self.playing));
        }
        self.tell_clip();
        self.tell_discord();
    }

    pub(crate) fn seek(&mut self, secs: f64) {
        match self.voice() {
            Some(Service::Files) => self.files.seek(secs),
            Some(Service::AppleMusic) => {
                if let Some(a) = &self.apple {
                    let _ = a.seek(secs);
                }
            }
            Some(Service::Spotify) => {
                if let Some(sp) = self.spotify.clone() {
                    rt().spawn(async move { sp.seek(secs).await });
                }
                if self.playing {
                    self.sp_anchor = Some((Instant::now(), secs));
                }
            }
            Some(Service::YouTubeMusic) => {
                if let Some(p) = &self.player {
                    let _ = p.seek(secs);
                }
            }
            None => {}
        }
        self.pos = secs;
        self.pos_at = Instant::now();
        self.tell_clip();
    }

    /// The clock between the players' reports, so the seek bar and lyrics glide instead of stepping.
    pub(crate) fn clock(&self) -> f64 {
        let ahead = if self.playing && !self.loading && self.ad.is_none() { self.pos_at.elapsed().as_secs_f64().min(1.2) * self.rate() } else { 0. };
        let p = self.pos + ahead;
        if self.dur > 0. { p.min(self.dur) } else { p }
    }

    pub(crate) fn set_volume(&mut self, v: f64) {
        self.volume = v.clamp(0., 1.);
        self.settings.volume = self.volume;
        self.save_soon = true;
        self.send_volume(self.volume * self.duck_sent);
    }
    pub(crate) fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        if self.volume > 0. {
            self.unmute_to = self.volume;
            self.set_volume(0.);
        } else {
            self.set_volume(if self.unmute_to > 0. { self.unmute_to } else { 0.7 });
        }
        cx.notify();
    }

    /// Tell every player how loud to be, without changing the volume you set.
    pub(crate) fn send_volume(&self, v: f64) {
        if let Some(p) = &self.player {
            let _ = p.set_volume(v);
        }
        if let (Some(sp), true) = (self.spotify.clone(), self.spotify_plays()) {
            rt().spawn(async move { sp.set_volume(v).await });
        }
        if let Some(a) = &self.apple {
            let _ = a.set_volume(v);
        }
        self.files.set_volume(v);
    }

    pub(crate) fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        self.shuffled = !self.shuffled;
        if self.shuffled {
            self.queue.shuffle();
        }
        self.toast(if self.shuffled { "shuffled what's coming up" } else { "shuffle is off" }, cx);
    }
    pub(crate) fn cycle_repeat(&mut self, cx: &mut Context<Self>) {
        self.queue.repeat = match self.queue.repeat {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        };
        self.toast(
            match self.queue.repeat {
                Repeat::Off => "repeat is off",
                Repeat::All => "repeating the queue",
                Repeat::One => "repeating this song",
            },
            cx,
        );
    }

    // ---------- the sleep timer ----------

    pub(crate) fn set_sleep(&mut self, s: Sleep, cx: &mut Context<Self>) {
        self.sleep = s;
        self.toast(
            match s {
                Sleep::Off => "sleep timer is off".to_string(),
                Sleep::EndOfSong => "stops when this song ends".into(),
                Sleep::At(t) => format!("stops in {} minutes", (t.saturating_duration_since(Instant::now()).as_secs() + 30) / 60),
            },
            cx,
        );
    }
    /// Twice a second: fade the last ten seconds, then stop.
    pub(crate) fn run_sleep(&mut self, cx: &mut Context<Self>) {
        let Sleep::At(t) = self.sleep else { return };
        let left = t.saturating_duration_since(Instant::now());
        if left.is_zero() {
            self.sleep = Sleep::Off;
            if self.playing {
                self.toggle(cx);
            }
            self.send_volume(self.volume);
            self.toast("good night", cx);
        } else if left < Duration::from_secs(10) && self.playing {
            self.send_volume(self.volume * (left.as_secs_f64() / 10.).powi(2));
        }
    }

    // ---------- history, Discord, lyrics ----------

    /// Half a song, or half a minute, counts as a play.
    fn note_play(&mut self) {
        let heard = std::mem::take(&mut self.heard);
        let Some(t) = self.heard_track.take() else { return };
        if self.settings.history && (heard >= 30. || (self.dur > 0. && heard > self.dur * 0.5)) {
            let p = store::Play { at: chrono::Local::now().timestamp(), secs: heard as u32, track: t };
            self.plays_dirty = true;
            if let Some(h) = &mut self.home {
                blend(&mut Arc::make_mut(h).recent, vec![p.track.clone()]);
            }
            rt().spawn_blocking(move || store::add_play(&p));
        }
    }
    /// Called with each report from a player: add up what was really heard.
    pub(crate) fn hear(&mut self, new_pos: f64) {
        let d = new_pos - self.pos;
        if self.playing && d > 0. && d < 3. {
            self.heard += d;
            if self.heard_track.is_none() {
                self.heard_track = self.queue.current().cloned();
            }
        }
        self.pos = new_pos;
        self.pos_at = Instant::now();
    }

    pub(crate) fn tell_discord(&mut self) {
        if !self.settings.discord_on {
            return;
        }
        let cmd = match self.queue.current() {
            Some(t) if self.playing || self.loading => discord::Cmd::Set(discord::NowPlaying {
                title: t.title.clone(),
                artist: t.artist_line(),
                album: t.album.clone(),
                art: t.artwork.clone().filter(|a| a.starts_with("http")),
                // in real seconds, however fast it runs
                pos: self.pos / self.rate(),
                dur: self.dur / self.rate(),
            }),
            _ => discord::Cmd::Clear,
        };
        let _ = self.discord.send(cmd);
    }

    fn load_lyrics(&mut self, t: &Track, cx: &mut Context<Self>) {
        if self.lyrics.as_ref().is_some_and(|(id, _)| *id == t.id) {
            return;
        }
        self.lyrics = None;
        self.put_up_words();
        let t0 = t.clone();
        let t = t.clone();
        let ytm = self.ytm.clone();
        let id = t.id.clone();
        let job = rt().spawn(async move {
            let key = matching::key(&t);
            if t.service == Service::Files {
                // the ones that came with it
                let p = t.id.clone();
                if let Ok(Some(raw)) = tokio::task::spawn_blocking(move || lamp_audio::shelf::lyrics(p.as_ref())).await {
                    let lines = lyrics::parse_lrc(&raw);
                    return if lines.is_empty() { lyrics::Lyrics::Plain(raw) } else { lyrics::Lyrics::Synced(lines) };
                }
            }
            // word by word if someone has timed it that way, line by line otherwise
            if let Some((kind, raw)) = store::get::<(String, String)>("words", &key, 24 * 90) {
                let lines = lyrics::parse(&kind, &raw);
                if !lines.is_empty() {
                    return lyrics::Lyrics::Synced(lines);
                }
            }
            let (title, artist, album, secs) = (t.title.clone(), t.artists.first().cloned().unwrap_or_default(), t.album.clone(), t.duration_ms.map(|m| m as f64 / 1000.));
            let (t2, a2) = (title.clone(), artist.clone());
            let words = tokio::task::spawn_blocking(move || lyrics::by_word(&t2, &a2, secs));
            let kept = store::get::<String>("lrc", &key, 24 * 90);
            let had = kept.is_some();
            let lines = tokio::task::spawn_blocking(move || match kept {
                Some(l) => Some((lyrics::Lyrics::Synced(lyrics::parse_lrc(&l)), l)),
                None => lyrics::lrclib(&title, &artist, album.as_deref(), secs),
            });
            let words = words.await.ok().flatten();
            if let Some((kind, raw)) = words.as_ref().filter(|w| w.0 != "lrc") {
                store::put("words", &key, &(kind, raw));
                return lyrics::Lyrics::Synced(lyrics::parse(kind, raw));
            }
            let synced = lines.await.ok().flatten();
            if let Some((l @ lyrics::Lyrics::Synced(_), raw)) = synced {
                if !had {
                    store::put("lrc", &key, &raw);
                }
                return l;
            }
            if let Some((kind, raw)) = words {
                return lyrics::Lyrics::Synced(lyrics::parse(&kind, &raw));
            }
            if t.service == Service::YouTubeMusic {
                if let Ok(Some(p)) = ytm.plain_lyrics(&t).await {
                    return lyrics::Lyrics::Plain(p);
                }
            }
            synced.map(|s| s.0).unwrap_or(lyrics::Lyrics::None)
        });
        let apple = self.ask_apple_words(&t0, cx);
        cx.spawn(async move |this, cx| {
            let l = job.await.unwrap_or(lyrics::Lyrics::None);
            let _ = this.update(cx, |this, cx| {
                // Apple's, word by word, may have come first
                if this.queue.current().is_some_and(|c| c.id == id) && this.lyrics.as_ref().is_none_or(|l| l.0 != id) {
                    this.lyrics = Some((id, l));
                    this.read_words();
                    this.load_under(cx);
                    cx.notify();
                }
            });
        })
        .detach();
        apple.detach();
    }

    /// Apple Music's lyrics for this song, whoever is playing it: they know when each word is sung.
    fn ask_apple_words(&self, t: &Track, cx: &mut Context<Self>) -> gpui::Task<()> {
        let (id, key) = (t.id.clone(), matching::version(t));
        let kept = store::get::<String>("ttml", &key, 24 * 120);
        let here = self.am_signed_in && !self.am_taste;
        let own = (t.service == Service::AppleMusic).then(|| t.id.clone());
        let ask = self.apple.clone().filter(|_| here && kept.is_none());
        let found = ask.as_ref().filter(|_| own.is_none()).map(|a| a.search(&format!("{} {}", t.title, t.artists.first().cloned().unwrap_or_default())));
        let t = t.clone();
        cx.spawn(async move |this, cx| {
            let ttml = match (kept, ask) {
                (Some(k), _) => k,
                (None, Some(a)) => {
                    let am = match (own, found) {
                        (Some(id), _) => Some(id),
                        (None, Some(f)) => {
                            let l: Vec<Track> = f.await.unwrap_or_default().into_iter().map(services::am_track).collect();
                            // the same recording, or its words would drift
                            matching::best(&t, &l).filter(|m| match (m.duration_ms, t.duration_ms) { (Some(a), Some(b)) => a.abs_diff(b) < 2500, _ => true }).map(|m| m.id.clone())
                        }
                        _ => None,
                    };
                    let Some(am) = am else { return };
                    let Ok(words) = this.update(cx, |_, _| a.lyrics(&am)) else { return };
                    let w = words.await.unwrap_or_default();
                    if w.is_empty() {
                        return;
                    }
                    store::put("ttml", &key, &w);
                    w
                }
                _ => return,
            };
            let lines = lyrics::parse_ttml(&ttml);
            if lines.is_empty() {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                if this.queue.current().is_some_and(|c| c.id == id) {
                    this.lyrics = Some((id, lyrics::Lyrics::Synced(lines)));
                    this.read_words();
                    this.under_is.clear();
                    this.load_under(cx);
                    cx.notify();
                }
            });
        })
    }

    /// The song's clock for its lyrics, with your own timing nudge.
    pub(crate) fn lyric_clock(&self) -> f64 {
        let n = self.queue.current().and_then(|t| self.settings.nudge.get(&matching::key(t))).copied().unwrap_or(0.);
        self.clock() + n
    }

    // ---------- listening together ----------

    fn my_name(&self) -> String {
        if self.settings.name.trim().is_empty() { "a friend".into() } else { self.settings.name.trim().into() }
    }
    pub(crate) fn tell_room(&self) {
        let (Some(r), Some(t)) = (self.room.as_ref().filter(|r| r.hosting), self.queue.current()) else { return };
        r.send(together::Msg::Play { track: t.clone(), pos: self.pos, playing: self.playing || self.loading, at: together::now_ms() });
    }
    pub(crate) fn start_room(&mut self, code: Option<String>, cx: &mut Context<Self>) {
        let hosting = code.is_none();
        let code = code.unwrap_or_else(together::new_code);
        let relay = if self.settings.relay.trim().is_empty() { together::RELAY.to_string() } else { self.settings.relay.trim().to_string() };
        let tx = self.msg_tx.clone();
        match together::Room::join(&relay, &code, hosting, &self.my_name(), move |m| {
            let _ = tx.try_send(Msg::Room(m));
        }) {
            Ok(r) => {
                self.room = Some(r);
                self.tell_sound(); // everyone hears it at the same speed
                if hosting {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(code));
                    self.toast("code copied", cx);
                    self.tell_room();
                } else {
                    self.toast("joining the room", cx);
                }
            }
            Err(e) => self.toast(e.to_string(), cx),
        }
        cx.notify();
    }
    pub(crate) fn leave_room(&mut self, cx: &mut Context<Self>) {
        if let Some(r) = self.room.take() {
            r.leave(&self.my_name());
            self.tell_sound();
            self.toast("left the room", cx);
        }
    }
    pub(crate) fn on_room(&mut self, m: Result<together::Msg, String>, cx: &mut Context<Self>) {
        let me = self.my_name();
        let Some(r) = &mut self.room else { return };
        match m {
            Err(e) => self.toast(e, cx),
            Ok(together::Msg::Hello { name }) if name != me => {
                if !r.people.contains(&name) {
                    r.people.push(name.clone());
                }
                let hosting = r.hosting;
                self.toast(format!("{name} is here"), cx);
                if hosting {
                    self.tell_room(); // catch them up
                }
            }
            Ok(together::Msg::Bye { name }) => {
                r.people.retain(|p| *p != name);
                self.toast(format!("{name} left"), cx);
            }
            Ok(together::Msg::Play { track, pos, playing, at }) if !r.hosting => {
                let now = pos + if playing { ((together::now_ms() - at).clamp(0, 60_000)) as f64 / 1000. } else { 0. };
                if self.queue.current().map(matching::key) != Some(matching::key(&track)) {
                    self.play_list(vec![track], 0, cx);
                    self.room_seek = Some(now);
                } else {
                    if (self.clock() - now).abs() > 1.2 {
                        self.seek(now);
                    }
                    if self.playing != playing && !self.loading {
                        self.toggle(cx);
                    }
                }
            }
            Ok(_) => {}
        }
        cx.notify();
    }
}
