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

    pub(crate) fn fetch_mix(&mut self, cx: &mut Context<Self>) {
        let Some(seed) = self.queue.tracks().last().cloned() else { return };
        if self.fetching_mix || !self.settings.endless {
            return;
        }
        self.fetching_mix = true;
        let ask = self.ask_mix(&seed);
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let _ = this.update(cx, |this, cx| {
                this.fetching_mix = false;
                // the queue may have been replaced while the mix was on its way
                if this.queue.tracks().last().map(|t| &t.id) != Some(&seed.id) {
                    return;
                }
                if let Ok(mix) = res {
                    let have: std::collections::HashSet<String> = this.queue.tracks().iter().map(matching::key).collect();
                    let mut seen = have;
                    let fresh: Vec<Track> = mix.into_iter().filter(|t| seen.insert(matching::key(t))).collect();
                    this.queue.extend(fresh);
                    cx.notify();
                }
            });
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
        if keep != Service::YouTubeMusic {
            if let Some(p) = &self.player {
                let _ = p.pause();
            }
        }
    }

    pub(crate) fn start_current(&mut self, cx: &mut Context<Self>) {
        self.parked = None;
        self.note_play();
        let Some(t) = self.queue.current().cloned() else {
            self.playing = false;
            cx.notify();
            return;
        };
        self.alt = None;
        self.ad = None;
        self.sp_id = None;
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
            Service::Spotify if self.spotify_plays() && !self.spotify.as_ref().is_some_and(|s| s.cant_play()) => {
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
            self.play_on_web(&t.id.clone());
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

    /// Why a service can't be asked at all right now.
    fn why_not(&self, s: Service) -> String {
        match s {
            Service::Spotify if self.sp_account.is_some() => "Spotify needs Premium".into(),
            Service::AppleMusic if self.am_taste => "no Apple Music subscription".into(),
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

    /// Spotify stumbled: the same song once more, then another copy of it on Spotify, and only then YouTube Music.
    pub(crate) fn spotify_trouble(&mut self, why: &'static str, cx: &mut Context<Self>) {
        let Some(t) = self.queue.current().cloned() else { return };
        self.tries += 1;
        self.loading = true;
        self.sp_anchor = None;
        self.started = Instant::now();
        let n = self.tries;
        tracing::warn!("{why}: {} (try {n})", t.title);
        let still = move |this: &Self, t: &Track| this.tries == n && this.alt.is_none() && this.queue.current().is_some_and(|c| c.id == t.id && c.service == t.service);
        match n {
            1 => {
                let Some(sp) = self.spotify.clone() else { return };
                let id = t.id.clone();
                let look = rt().spawn(async move { sp.look_into(&id).await });
                cx.spawn(async move |this, cx| {
                    let refused = look.await.unwrap_or(false);
                    if !refused {
                        cx.background_executor().timer(Duration::from_millis(700)).await;
                    }
                    let _ = this.update(cx, |this, cx| {
                        if !still(this, &t) {
                        } else if this.spotify.as_ref().is_some_and(|s| s.cant_play()) {
                            this.play_elsewhere(&t, why, cx);
                        } else {
                            this.started = Instant::now();
                            this.spotify_load(t.id.clone());
                        }
                    });
                })
                .detach()
            }
            2 => {
                let ask = self.ask_search(Service::Spotify, &format!("{} {}", t.title, t.artists.first().cloned().unwrap_or_default()));
                cx.spawn(async move |this, cx| {
                    let found: Vec<Track> = ask.await.unwrap_or_default().into_iter().filter(|x| x.id != t.id).collect();
                    let _ = this.update(cx, |this, cx| {
                        if !still(this, &t) {
                            return;
                        }
                        match matching::best(&t, &found).filter(|m| matching::version(m) == matching::version(&t)) {
                            Some(m) => {
                                this.sp_id = Some(m.id.clone());
                                this.spotify_load(m.id.clone());
                            }
                            None => this.play_elsewhere(&t, why, cx),
                        }
                    });
                })
                .detach()
            }
            _ => self.play_elsewhere(&t, why, cx),
        }
        cx.notify();
    }

    /// Twice a second: have the next song ready, and don't wait forever for this one.
    pub(crate) fn look_ahead(&mut self, cx: &mut Context<Self>) {
        let Some(v) = self.voice().filter(|_| self.parked.is_none()) else { return };
        if self.loading {
            let late = self.started.elapsed() > Duration::from_secs(12);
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
        let next = (self.sleep != Sleep::EndOfSong).then(|| self.queue.upcoming()).flatten().filter(|t| t.service == v).map(|t| t.id.clone());
        match v {
            Service::AppleMusic if self.playing && self.pos > 2. && next != self.ahead => {
                if let Some(a) = &self.apple {
                    let _ = a.ahead(next.as_deref());
                }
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
            m.now_playing(&t.title, &t.artist_line(), t.album.as_deref(), t.artwork.as_deref(), Some(self.dur));
        }
        self.load_lyrics(t, cx);
        self.tell_discord();
        self.tell_room();
        let left = self.queue.len() - self.queue.current_index().unwrap_or(0);
        if left < 5 {
            self.fetch_mix(cx);
        }
        cx.notify();
    }

    /// The hidden YouTube Music page, started when it's first needed.
    fn play_on_web(&mut self, id: &str) {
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
            self.play_on_web(&id);
            return;
        }
        let ask = self.ask_search(Service::YouTubeMusic, &format!("{} {}", t.title, t.artist_line()));
        let t = t.clone();
        cx.spawn(async move |this, cx| {
            let res = ask.await;
            let _ = this.update(cx, |this, cx| {
                if this.queue.current().map(|c| &c.id) != Some(&t.id) {
                    return;
                }
                match res.ok().and_then(|f| matching::best(&t, &f).cloned()) {
                    Some(m) => {
                        this.found.insert(t.id.clone(), m.id.clone());
                        this.alt = Some(m.id.clone());
                        this.play_on_web(&m.id);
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
        cx.notify();
    }

    pub(crate) fn state_changed(&mut self) {
        if let Some(m) = &mut self.media {
            m.state(self.playing, self.pos);
        }
        if self.settings.hue_on {
            let _ = self.hue.send(hue::Cmd::Playing(self.playing));
        }
        self.tell_clip();
        self.tell_discord();
    }

    pub(crate) fn seek(&mut self, secs: f64) {
        match self.voice() {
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
        let ahead = if self.playing && !self.loading && self.ad.is_none() { self.pos_at.elapsed().as_secs_f64().min(1.2) } else { 0. };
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
                art: t.artwork.clone(),
                pos: self.pos,
                dur: self.dur,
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
        let t = t.clone();
        let ytm = self.ytm.clone();
        let id = t.id.clone();
        let job = rt().spawn(async move {
            let key = matching::key(&t);
            if let Some(l) = store::get::<String>("lrc", &key, 24 * 90) {
                let lines = lyrics::parse_lrc(&l);
                if !lines.is_empty() {
                    return lyrics::Lyrics::Synced(lines);
                }
            }
            let (title, artist, album, secs) = (t.title.clone(), t.artists.first().cloned().unwrap_or_default(), t.album.clone(), t.duration_ms.map(|m| m as f64 / 1000.));
            let synced = tokio::task::spawn_blocking(move || lyrics::lrclib(&title, &artist, album.as_deref(), secs)).await.ok().flatten();
            if let Some((l @ lyrics::Lyrics::Synced(_), raw)) = synced {
                store::put("lrc", &key, &raw);
                return l;
            }
            if t.service == Service::YouTubeMusic {
                if let Ok(Some(p)) = ytm.plain_lyrics(&t).await {
                    return lyrics::Lyrics::Plain(p);
                }
            }
            synced.map(|s| s.0).unwrap_or(lyrics::Lyrics::None)
        });
        cx.spawn(async move |this, cx| {
            if let Ok(l) = job.await {
                let _ = this.update(cx, |this, cx| {
                    if this.queue.current().is_some_and(|c| c.id == id) {
                        this.lyrics = Some((id, l));
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    /// The song's clock for its lyrics, with your own timing nudge.
    pub(crate) fn lyric_clock(&self) -> f64 {
        let n = self.queue.current().and_then(|t| self.settings.nudge.get(&matching::key(t))).copied().unwrap_or(0.);
        self.clock() + n
    }
    pub(crate) fn nudge_lyrics(&mut self, by: f64, cx: &mut Context<Self>) {
        let Some(k) = self.queue.current().map(matching::key) else { return };
        let n = self.settings.nudge.entry(k.clone()).or_default();
        *n = ((*n + by) * 10.).round() / 10.;
        let v = *n;
        if v == 0. {
            self.settings.nudge.remove(&k);
        }
        self.settings.save();
        self.toast(if v == 0. { "lyrics back on their own time".to_string() } else { format!("lyrics {:.1}s {}", v.abs(), if v > 0. { "earlier" } else { "later" }) }, cx);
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
