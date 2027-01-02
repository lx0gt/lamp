//! What lamp hears and how it sounds: the music's bands and beats for the lights and visuals, and the equalizer.

use crate::theme::a;
use crate::ui::*;
use crate::*;
use gpui::{AnyElement, FontWeight};
use lamp_core::fine::Fine;
use lamp_core::mood::{Mood, Part};
use lamp_core::night::{night, Ear, Night};
use lamp_core::shape::{thirds, Plan, Shape, STEP};
use lamp_core::space::{self, Phones, Wish};
use lamp_core::sound::{self, Heard, Normal, BANDS, PRESETS, REACH, SPEC, WAVE};
use lamp_core::words::Words;
use crate::lyrics::Lyrics;

/// A moment; at first, long ago enough.
pub(crate) struct Lit(Instant);
impl Default for Lit {
    fn default() -> Self {
        Self(Instant::now())
    }
}
#[derive(Default)]
pub(crate) struct Hearing {
    normal: Normal,
    last: Option<Instant>,
    /// how loud this song is all along, as far as it's known, and which one that is
    pub(crate) shape: Shape,
    shape_of: String,
    /// the same up close, to know exactly when it drops, and how much of it was known when it was last put away
    pub(crate) fine: Fine,
    fine_kept: f32,
    /// every beat of it; from how much of the song and from which drops; and whether that's being worked out right now
    grid: Arc<lamp_core::grid::Grid>,
    grid_from: (f32, String),
    counting: bool,
    /// when the keyboard was last told how it sounds
    lit: Lit,
    /// is it one to hold up a light to?
    mood: Mood,
    mood_kept: f32,
    /// what a shop files it under: which song, and what it says
    kind: (String, Option<String>),
    /// what it's about: which song, and what its words say
    words: (String, Option<Words>),
    /// the same for the big screen, and for what happens when they sing of it
    sung: Arc<lamp_shelf::sung::Sung>,
    /// how much of it was known when it was last put away
    kept: f32,
    pub(crate) plan: Arc<Plan>,
    /// what Spotify says about a song lamp hasn't heard all of: which one, and the plan from it
    told: Option<(String, Plan)>,
    /// Apple's songs can't be heard, or equalized, on this PC
    pub apple_deaf: bool,
    /// when the last beats were, in seconds into the song
    hits: Vec<f32>,
    /// the visuals are on, so the pages send bands too
    pub looking: bool,
    /// headphones, room and speakers as one response, for everyone who plays
    pub space: Option<Placed>,
    spaces: u32,
    /// headphones that match what was typed: name, and where it is in AutoEq's collection
    pub found: Vec<(String, String)>,
    all_phones: Option<Arc<Vec<(String, String)>>>,
    asking: bool,
    /// what the video page was last told
    pub film: (bool, u32, String, Option<String>),
    /// which page sends small pictures for the stage, and of which video
    pub frames: (u32, bool, Option<String>),
    /// the equalizer's graph on screen, and the band being dragged
    graph: Rc<Cell<Bounds<Pixels>>>,
    held: Option<usize>,
}

pub(crate) struct Placed {
    pub id: u32,
    wish: Wish,
    here: Arc<lamp_core::space::Response>,
    /// the same for the pages, as a sound file
    pub wav: String,
    pub gain: f32,
}

/// Do its words count? `sound`: how much it sounds and reads like rap (see mood.rs), `kind`: what a shop calls it.
fn raps(sound: Option<f32>, kind: Option<&str>) -> bool {
    let k = kind.unwrap_or_default().to_lowercase();
    let any = |l: &[&str]| l.iter().any(|w| k.contains(w));
    if any(&["hip-hop", "hip hop", "rap", "trap", "drill", "grime"]) {
        return true;
    }
    sound.is_some_and(|s| s > if any(&["r&b", "soul", "alternative"]) || k.is_empty() { 0. } else { 0.7 })
}

/// A page's analyser gives 0..255 for -100..-30 dB; this puts it on the same scale as lamp's own ear.
fn spec_of(bytes: &[u8]) -> [f32; SPEC] {
    std::array::from_fn(|k| {
        let b = bytes.get(k).copied().unwrap_or(0) as f32;
        if b == 0. { 0. } else { ((b / 255. * 70. - 86.5 + k as f32 * 0.5 + 58.) / 58.).clamp(0., 1.) }
    })
}

impl Lamp {
    /// A page said how the music sounds.
    pub(crate) fn on_levels(&mut self, e: f32, beat: bool, spec: &[u8], wave: &[u8], at: Option<f32>, late: f32) {
        self.level = Some(e);
        self.level_at = Instant::now();
        // somewhere else in the song than it is: that's not about what's playing, and the visuals would jump there and back
        let at = at.filter(|p| self.loading || (*p as f64 - self.clock()).abs() < 2.5);
        if let Some(p) = at.filter(|_| self.playing && !self.loading && self.ad.is_none()) {
            self.steady.get_mut().told(p as f64); // far more often, and to the thousandth
        }
        if beat {
            self.on_beat();
            let at = at.unwrap_or(self.clock() as f32);
            if self.snd.hits.last().is_some_and(|l| at < *l) {
                self.snd.hits.clear(); // another song, or further back in this one
            }
            if self.snd.hits.len() >= 32 {
                self.snd.hits.remove(0);
            }
            self.snd.hits.push(at);
        }
        if spec.len() != SPEC {
            return;
        }
        let bands = spec_of(spec);
        self.remember_sound(at, &bands);
        if wave.len() == WAVE {
            let dt = self.snd.last.replace(Instant::now()).map(|t| t.elapsed().as_secs_f32().min(0.1)).unwrap_or(0.016);
            let w = std::array::from_fn(|k| (wave[k] as f32 / 128. - 1.) * 1.5);
            let h = self.snd.normal.read(bands, w, dt, Some(beat));
            // it took a moment to get here as well
            self.show_sound(h, at, (late - 0.012).max(0.));
        }
    }
    /// The song's shape: this much of it is known now.
    fn remember_sound(&mut self, at: Option<f32>, bands: &[f32; SPEC]) {
        self.shape_for_now();
        // whatever still comes from the song before says so with its place
        let Some(at) = at.filter(|p| !self.loading && self.ad.is_none() && (*p as f64 - self.clock()).abs() < 2.5) else { return };
        self.snd.shape.put(at, thirds(bands));
        self.snd.mood.hear(at, bands);
        self.plan_again();
    }
    /// The page has more of the song than it has played.
    pub(crate) fn hear_ahead(&mut self, at: f32, bands: &[u8], from: f32, fine: &[u8]) {
        self.shape_for_now();
        self.snd.fine.put(from, fine);
        for (i, b) in bands.chunks_exact(SPEC).enumerate() {
            let (at, b) = (at + (i as f32 + 0.5) * STEP, spec_of(b));
            self.snd.shape.know(at, thirds(&b));
            self.snd.mood.hear(at, &b);
        }
        self.plan_again();
    }
    /// The same from a file: `every` seconds, already on lamp's own scale.
    pub(crate) fn know_ahead(&mut self, at: f32, every: f32, bands: &[[f32; SPEC]], fine: &(f32, Vec<u8>)) {
        self.shape_for_now();
        self.snd.fine.put(fine.0, &fine.1);
        for (i, b) in bands.iter().enumerate() {
            let at = at + i as f32 * every;
            self.snd.shape.know(at, thirds(b));
            self.snd.mood.hear(at, b);
        }
        self.plan_again();
    }
    /// Slow and tender, or one to jump to: what you said it is, or else what it sounds like.
    fn feels(&self, sound: &Part) -> Option<f32> {
        let said = self.queue.current().and_then(|t| self.settings.slow_ones.get(&matching::key(t)));
        // (what makes a pop song tender makes half of all metal tender: they're told apart by other things)
        said.map(|s| if *s { 4. } else { -4. }).or_else(|| {
            let k = self.queue.current().map(matching::key).unwrap_or_default();
            let kind = Some(&self.snd.kind).filter(|s| s.0 == k).and_then(|s| s.1.as_deref());
            match Some(&self.snd.words).filter(|s| s.0 == k).and_then(|s| s.1) {
                _ if self.night() == Night::Band => sound.weeps().map(|w| w - 0.8),
                // sad songs with rap drums sound like a party, so there it matters what they say
                Some(w) if raps(self.snd.mood.raps(&w), kind) => sound.aches(&w),
                _ => sound.tender(),
            }
        })
    }
    /// What kind of night this song makes of the rave: what you said, or else how it sounds, who it's by and what it's
    /// filed under.
    pub(crate) fn night(&self) -> Night {
        let Some(t) = self.queue.current() else { return Night::Rave };
        let k = matching::key(t);
        if let Some(n) = self.settings.nights.get(&k).and_then(|n| Night::from_name(n)) {
            return n;
        }
        let kind = Some(&self.snd.kind).filter(|s| s.0 == k).and_then(|s| s.1.as_deref());
        let words = Some(&self.snd.words).filter(|s| s.0 == k).and_then(|s| s.1);
        let m = &self.snd.mood;
        let rap = words.and_then(|w| m.raps(&w));
        // (a slow one: by its words if it's rap, or the answer would go round in circles)
        let slow = match self.settings.slow_ones.get(&k) {
            Some(s) => *s,
            None => words.filter(|_| raps(rap, kind)).map_or_else(|| m.tender(), |w| m.aches(&w)).is_some_and(|m| m > 0.),
        };
        let ear = Ear { rock: m.heavy(), rap, slow, bpm: self.im.live().bpm };
        night(ear, &t.artists.join(" "), &t.title, kind, self.snd.plan.night)
    }
    /// Has it been looked up what this song is filed under?
    pub(crate) fn knows_kind(&self) -> bool {
        self.queue.current().is_some_and(|t| self.snd.kind.0 == matching::key(t)) && self.snd.kind.1.is_some()
    }
    /// Only the rave needs to know, so only then is anyone asked. Once for every song.
    pub(crate) fn run_kind(&mut self, cx: &mut Context<Self>) {
        let Some(t) = self.queue.current().filter(|_| self.settings.hue_on || self.settings.show_vis && matches!(self.settings.visual.as_str(), "rave" | "drift" | "bones" | "auto" | "shuffle") && self.front).cloned() else { return };
        let k = matching::key(&t);
        if self.snd.kind.0 == k {
            return;
        }
        self.snd.kind = (k.clone(), store::get("kind", &k, 24 * 90));
        if self.snd.kind.1.is_some() {
            return self.feel_again();
        }
        let ask = services::job(async move { tokio::task::spawn_blocking(move || crate::paste::kind_of(&t)).await? });
        cx.spawn(async move |this, cx| {
            let said = ask.await;
            let _ = this.update(cx, |this, cx| {
                match said {
                    Ok(s) => {
                        let s = s.unwrap_or_default();
                        tracing::info!("{} is filed under {s:?}", k.replace('\u{1}', " by "));
                        store::put("kind", &k, &s);
                        if this.snd.kind.0 == k {
                            this.snd.kind.1 = Some(s);
                            this.feel_again();
                            cx.notify();
                        }
                    }
                    Err(e) => tracing::info!("nobody says what kind of music it is: {e:#}"),
                }
            });
        })
        .detach();
    }
    /// The words are here.
    pub(crate) fn read_words(&mut self) {
        self.put_up_words();
        let (Some(t), Some((id, l))) = (self.queue.current(), &self.lyrics) else { return };
        let k = matching::key(t);
        if t.id != *id || self.snd.words.0 == k && self.snd.words.1.is_some() {
            return;
        }
        let w = match l {
            Lyrics::Synced(l) => Words::read(&l.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n")),
            Lyrics::Plain(p) => Words::read(p),
            Lyrics::None => None,
        };
        self.snd.words = (k, w);
        if self.snd.words.1.is_some() {
            self.feel_again();
        }
    }
    /// The hook for the rave's screen.
    pub(crate) fn put_up_words(&mut self) {
        self.snd.sung = match (self.queue.current(), &self.lyrics) {
            (Some(t), Some((id, Lyrics::Synced(l)))) if t.id == *id => {
                let mut s = lamp_shelf::sung::Sung::of(&crate::lyrics::verses(l, &t.title), &t.title);
                if !self.settings.sing_along {
                    s.cards.clear();
                }
                Arc::new(s)
            }
            _ => Default::default(),
        };
    }
    /// Is the song as a whole a slow one?
    pub(crate) fn slow(&self) -> bool {
        self.feels(&self.snd.mood).is_some_and(|m| m > 0.)
    }
    /// The plan with what the song is like in it.
    fn felt(&self, p: Plan) -> Plan {
        p.feel(&self.snd.mood, |s| self.feels(s)).played(self.night()).of_song(&self.queue.current().map(matching::key).unwrap_or_default()).at_night(self.queue.current().and_then(|t| self.settings.late_ones.get(&matching::key(t)).copied())).with_grid(self.snd.grid.clone())
    }
    /// Looks for its beats again, once a good deal more of the song is known, or where it drops. Somewhere else: for a whole
    /// song that takes longer than one picture may.
    fn count_beats(&mut self) {
        let secs = self.snd.fine.seconds();
        let hints = self.snd.plan.hints();
        let is = hints.iter().map(|h| format!("{:.1} ", h.0)).collect::<String>();
        if self.snd.counting || secs < 20. || secs < self.snd.grid_from.0 + 20. && is == self.snd.grid_from.1 {
            return;
        }
        self.snd.counting = true;
        self.snd.grid_from = (secs, is);
        let (fine, id, tx) = (self.snd.fine.clone(), self.snd.shape_of.clone(), self.msg_tx.clone());
        rt().spawn_blocking(move || {
            let _ = tx.try_send(Msg::Beats(id, lamp_core::grid::Grid::of(&fine, &hints), secs));
        });
    }
    pub(crate) fn beats_of(&mut self, id: String, g: lamp_core::grid::Grid, secs: f32) {
        self.snd.counting = false;
        if id == self.snd.shape_of {
            if let Some(h) = g.at(secs * 0.5) {
                tracing::info!("{id}: {:.1} beats a minute, sure {:.2}, bars {:.2} ({secs:.0} s of it)", h.bpm, g.trust, g.ones);
            }
            self.snd.grid = Arc::new(g);
            self.snd.plan = Arc::new((*self.snd.plan).clone().with_grid(self.snd.grid.clone()));
        }
        self.count_beats(); // more came in meanwhile, or another song
    }
    fn feel_again(&mut self) {
        self.snd.plan = Arc::new(self.felt((*self.snd.plan).clone()));
    }
    /// `None`: lamp decides again.
    pub(crate) fn call_night(&mut self, t: &Track, n: Option<Night>, cx: &mut Context<Self>) {
        match n {
            Some(n) => self.settings.nights.insert(matching::key(t), n.name().into()),
            None => self.settings.nights.remove(&matching::key(t)),
        };
        self.im.settled = false;
        self.settings.save();
        self.feel_again();
        cx.notify();
    }
    pub(crate) fn call_it(&mut self, t: &Track, slow: bool, cx: &mut Context<Self>) {
        self.settings.slow_ones.insert(matching::key(t), slow);
        self.settings.save();
        self.feel_again();
        cx.notify();
    }
    /// The drift to this song by day, or at night.
    pub(crate) fn drift_at_night(&mut self, t: &Track, late: bool, cx: &mut Context<Self>) {
        self.settings.late_ones.insert(matching::key(t), late);
        self.settings.save();
        self.feel_again();
        cx.notify();
    }
    fn plan_again(&mut self) {
        if self.snd.shape.news() {
            self.plan_now();
        }
    }
    pub(crate) fn plan_now(&mut self) {
        {
            self.snd.shape.lasts(if self.dur > 0. { self.dur as f32 } else { self.told_length() });
            let own = self.snd.shape.plan().sharpen(&self.snd.fine);
            let p = match &self.snd.told {
                Some((id, p)) if *id == self.snd.shape_of && !own.whole => p.clone(),
                _ => own,
            };
            // you know best
            let p = match self.queue.current().and_then(|t| self.settings.drops.get(&matching::key(t))) {
                Some(said) => p.said(said),
                None => p,
            };
            let at = |p: &lamp_core::shape::Plan| p.drops.iter().map(|d| format!("{:.2}", d.at)).collect::<Vec<_>>().join(" ");
            if at(&p) != at(&self.snd.plan) {
                tracing::info!("{}: drops at {}", self.snd.shape_of, at(&p));
            }
            self.snd.plan = Arc::new(self.felt(p));
            self.count_beats();
        }
    }
    /// How long whoever it came from says the song is, in seconds.
    fn told_length(&self) -> f32 {
        self.queue.current().and_then(|t| t.duration_ms).unwrap_or(0) as f32 / 1000.
    }
    /// Another song: put away what was learned about the last one, and look for what's known of this one.
    fn shape_for_now(&mut self) {
        let is = match (self.voice(), self.alt.as_ref().or(self.queue.current().map(|t| &t.id))) {
            (Some(s), Some(id)) => format!("{} {id}", s.name()),
            _ => return,
        };
        if is == self.snd.shape_of {
            return;
        }
        self.keep_shape();
        self.snd.shape = store::get_bytes("shape2", &is).map(|b| Shape::from_bytes(&b)).unwrap_or_default();
        self.snd.kept = self.snd.shape.seconds();
        self.snd.fine = store::get_bytes("fine", &is).map(|b| Fine::from_bytes(&b)).unwrap_or_default();
        self.snd.fine_kept = self.snd.fine.seconds();
        self.snd.mood = store::get_bytes("mood2", &is).and_then(|b| Mood::from_bytes(&b)).unwrap_or_default();
        self.snd.mood_kept = self.snd.mood.seconds();
        self.snd.shape.lasts(self.told_length()); // `dur` is still the last song's
        let plan = if self.snd.kept > 0. { self.snd.shape.plan().sharpen(&self.snd.fine) } else { Plan::default() };
        let plan = match self.queue.current().and_then(|t| self.settings.drops.get(&matching::key(t))) {
            Some(said) => plan.said(said),
            None => plan,
        };
        (self.snd.grid, self.snd.grid_from) = Default::default();
        self.snd.plan = Arc::new(self.felt(plan));
        self.snd.shape_of = is.clone();
        self.count_beats();
        // the first time around, somebody else has to say where it drops
        if let (Some(Service::Spotify), Some(sp), true, Some(t)) = (self.voice(), self.spotify.clone(), self.snd.kept < 60., self.queue.current()) {
            let (id, tx) = (t.id.clone(), self.msg_tx.clone());
            rt().spawn(async move {
                match sp.loudness(&id).await {
                    Ok(l) => {
                        let mut s = Shape::default();
                        l.iter().enumerate().for_each(|(i, v)| s.put((i as f32 + 0.5) * STEP, [*v; 3]));
                        let _ = tx.try_send(Msg::Told(is, s.plan()));
                    }
                    Err(e) => tracing::info!("Spotify doesn't say how {id} goes: {e:#}"),
                }
            });
        }
    }
    pub(crate) fn told(&mut self, id: String, p: Plan) {
        if id == self.snd.shape_of && p.whole && !self.snd.plan.whole {
            tracing::info!("Spotify says where it drops: {:?}", p.drops.iter().map(|d| d.at).collect::<Vec<_>>());
            self.snd.plan = Arc::new(self.felt(p.clone()));
            self.snd.told = Some((id, p));
        }
    }
    fn keep_shape(&mut self) {
        let s = &self.snd;
        if s.shape.seconds() > (s.kept + 15.).max(40.) {
            let (k, b) = (s.shape_of.clone(), s.shape.bytes());
            rt().spawn_blocking(move || store::put_bytes("shape2", &k, &b));
        }
        if s.fine.seconds() > (s.fine_kept + 15.).max(40.) {
            let (k, b) = (s.shape_of.clone(), s.fine.bytes());
            rt().spawn_blocking(move || store::put_bytes("fine", &k, &b));
        }
        if s.mood.seconds() > (s.mood_kept + 15.).max(40.) {
            let (k, b) = (s.shape_of.clone(), s.mood.bytes());
            rt().spawn_blocking(move || store::put_bytes("mood2", &k, &b));
        }
    }
    /// The song is about to be left behind while it plays: its last beat echoes away.
    pub(crate) fn echo_away(&mut self) {
        let hits = std::mem::take(&mut self.snd.hits);
        if !self.settings.echo || !self.playing || self.pos < 1. || (self.dur > 0. && self.dur - self.pos < 2.) {
            return;
        }
        // whoever plays has it; the others have nothing to say
        if let Some(l) = self.files.sound.last() {
            return lamp_audio::echo::play(lamp_audio::echo::away(&l, 44_100.), 44_100, Duration::ZERO, self.volume as f32);
        }
        if let Some(l) = self.spotify.as_ref().and_then(|s| s.last()) {
            return lamp_audio::echo::play(lamp_audio::echo::away(&l, 44_100.), 44_100, Duration::ZERO, 1.);
        }
        let secs = lamp_audio::echo::beat_of(&hits) / self.rate() as f32;
        if let Some(p) = &self.player {
            let _ = p.last(secs);
        }
        if let Some(a) = &self.apple {
            let _ = a.last(secs);
        }
    }
    pub(crate) fn echo_page(&self, rate: u32, t: f64, pcm: String) {
        rt().spawn_blocking(move || {
            use base64::Engine;
            let Ok(b) = base64::engine::general_purpose::STANDARD.decode(pcm) else { return };
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |d| d.as_secs_f64() * 1000.);
            let l: Vec<[f32; 2]> = b.chunks_exact(4).map(|f| [i16::from_le_bytes([f[0], f[1]]) as f32 / 32768., i16::from_le_bytes([f[2], f[3]]) as f32 / 32768.]).collect();
            let late = Duration::from_secs_f64((now - t).clamp(0., 400.) / 1000.);
            lamp_audio::echo::play(lamp_audio::echo::away(&l, rate as f32), rate, late, 1.);
        });
    }

    fn on_beat(&mut self) {
        self.beats = self.beats.wrapping_add(1);
    }
    /// Spotify's songs and your own are played by lamp itself: ask what is coming out right now.
    pub(crate) fn listen(&mut self) {
        if !self.playing {
            return;
        }
        let h = match self.voice() {
            Some(Service::Spotify) => self.spotify.as_ref().and_then(|s| s.heard()),
            Some(Service::Files) => self.files.sound.now(),
            _ => None,
        };
        let Some(h) = h else { return };
        self.level = Some(h.level);
        self.level_at = Instant::now();
        if h.beat {
            self.on_beat();
        }
        let at = Some(self.clock() as f32);
        self.remember_sound(at, &h.spec);
        self.show_sound(h, at, 0.);
    }
    /// Where the song is, for the lamps in the room. `when` it's heard.
    pub(crate) fn tell_hue(&self, when: Instant) {
        if self.settings.hue_on {
            let when = when + Duration::from_millis(self.settings.sound_late.max(0) as u64);
            let _ = self.hue.send(hue::Cmd::Clock(self.clock() as f32, self.rate() as f32, self.playing && !self.loading && self.ad.is_none(), when));
        }
    }
    /// What's known of the song, for the lamps in the room, whenever that's a good deal more than it was.
    fn light_song(&mut self) {
        if !self.settings.hue_on || !self.playing || self.loading || self.queue.current().is_none() {
            return;
        }
        self.shape_for_now();
        let Some(t) = self.queue.current() else { return };
        let key = matching::key(t);
        let kind = Some(&self.snd.kind).filter(|s| s.0 == key).and_then(|s| s.1.clone()).unwrap_or_default();
        let cover = self.now_art().map(|a| a.1.to_vec()).unwrap_or_default();
        let known = if self.snd.shape_of.is_empty() { 0. } else { self.snd.fine.seconds() };
        let words = self.lyrics.as_ref().filter(|l| l.0 == t.id).map_or(0, |l| match &l.1 { Lyrics::Synced(v) => v.len(), _ => 0 });
        let is = format!("{key} {kind} {cover:?} {} {words} {} {} {}", (known / 15.) as u32, self.dur as u32, self.snd.grid.ticks.len() / 16, self.snd.plan.whole);
        if is == self.hue_knows {
            return;
        }
        let lyrics = match &self.lyrics {
            Some((id, Lyrics::Synced(v))) if *id == t.id => v.iter().map(|l| format!("[{:02}:{:05.2}] {}\n", (l.at / 60.) as u32, l.at % 60., l.text)).collect(),
            _ => String::new(),
        };
        let about = lamp_light::song::About { key, title: t.title.clone(), who: t.artist_line(), genre: kind, seconds: self.dur as f32, cover, lyrics, words: String::new() };
        let all = lamp_light::song::Known::of(about, &self.snd.shape, &self.snd.fine, &self.snd.mood, self.snd.grid.clone());
        self.hue_knows = is;
        let _ = self.hue.send(hue::Cmd::Song(Box::new(all)));
    }
    /// `late`: how long until this comes out of the speakers.
    fn show_sound(&mut self, h: Heard, at: Option<f32>, late: f32) {
        let at = at.unwrap_or(self.clock() as f32);
        if self.settings.hue_on {
            self.snd.lit = Lit::default();
            self.tell_hue(Instant::now());
            if !self.snd.plan.whole {
                let _ = self.hue.send(hue::Cmd::Heard(Box::new(h.clone()), at));
            }
        }
        if self.settings.rgb_on {
            self.snd.lit = Lit::default();
            let _ = self.rgb.send(rgb::Cmd::Heard(Box::new(h.clone()), at, self.rate() as f32, self.snd.plan.clone(), Instant::now() + Duration::from_secs_f32((late + self.settings.sound_late as f32 / 1000.).clamp(0., 1.))));
        }
        self.im.hear(h, at, self.rate() as f32, self.snd.plan.clone(), self.snd.sung.clone(), late + self.settings.sound_late as f32 / 1000.);
    }

    /// Twice a second: whoever plays may not say how it sounds while lamp is out of sight. The beat goes on.
    pub(crate) fn keep_lit(&mut self) {
        self.light_song();
        if self.playing && self.snd.lit.0.elapsed() > Duration::from_secs(1) {
            self.tell_hue(Instant::now());
        }
        if self.settings.rgb_on && self.playing && self.snd.lit.0.elapsed() > Duration::from_secs(1) {
            let h = Heard { spec: [0.25; SPEC], level: 0.6, ..Default::default() };
            let _ = self.rgb.send(rgb::Cmd::Heard(Box::new(h), self.clock() as f32, self.rate() as f32, self.snd.plan.clone(), Instant::now()));
        }
    }
    /// Everyone who makes sound hears how it should sound.
    pub(crate) fn tell_sound(&self) {
        let gains = self.settings.eq_on.then(|| sound::settle(&self.settings.eq));
        let pre = gains.map(|g| sound::headroom(&g)).unwrap_or(0.);
        let (speed, room) = (self.rate() as f32, self.warp.1);
        let (space, lift) = (self.snd.space.as_ref().map_or(0, |s| s.id), self.settings.lift);
        if let Some(s) = &self.spotify {
            s.set_eq(gains);
            s.set_space(space, self.snd.space.as_ref().map(|s| s.here.clone()), lift);
            s.set_warp(speed, room);
            s.set_voice(self.singer);
        }
        self.files.sound.set_voice(self.singer);
        self.files.sound.set_eq(gains);
        self.files.sound.set_space(space, self.snd.space.as_ref().map(|s| s.here.clone()), lift);
        self.files.sound.set_warp(speed, room);
        if let Some(p) = &self.player {
            let _ = p.eq(gains, pre);
            let _ = p.warp(speed, room, self.singer);
            let _ = p.space(space, lift);
            let _ = p.look(self.snd.looking);
        }
        if let Some(p) = &self.apple {
            let _ = p.eq(gains, pre);
            let _ = p.warp(speed, room, self.singer);
            let _ = p.space(space, lift);
            let _ = p.look(self.snd.looking);
        }
    }

    fn wish(&self) -> Wish {
        Wish { phones: self.settings.phones.clone(), room: self.settings.studio.clone(), around: self.settings.around.clone() }
    }
    /// Headphones, room or speakers changed (or lamp just opened): work out the sound of it, then tell everyone.
    pub(crate) fn new_space(&mut self, cx: &mut Context<Self>) {
        let w = self.wish();
        if w.none() {
            self.snd.space = None;
            return self.tell_sound();
        }
        if self.snd.space.as_ref().is_some_and(|s| s.wish == w) {
            return self.tell_sound();
        }
        let (w2, make) = (w.clone(), rt().spawn_blocking(move || {
            use base64::Engine;
            let (here, there) = (space::response(&w, 44_100.)?, space::response(&w, 48_000.)?);
            let (wav, gain) = space::wav(&there, 48_000);
            Some((here, base64::engine::general_purpose::STANDARD.encode(wav), gain))
        }));
        cx.spawn(async move |this, cx| {
            let Ok(Some((here, wav, gain))) = make.await else { return };
            let _ = this.update(cx, |this, cx| {
                // something else was picked meanwhile
                if this.wish() == w2 {
                    this.snd.spaces += 1;
                    this.snd.space = Some(Placed { id: this.snd.spaces, wish: w2, here: Arc::new(here), wav, gain });
                    this.tell_sound();
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn change_space(&mut self, cx: &mut Context<Self>) {
        self.settings.save();
        self.new_space(cx);
        cx.notify();
    }
    /// The list of everything AutoEq has, once.
    fn all_phones(&mut self, cx: &mut Context<Self>) {
        if self.snd.all_phones.is_some() || std::mem::replace(&mut self.snd.asking, true) {
            return;
        }
        let get = rt().spawn_blocking(|| {
            store::get::<Vec<(String, String)>>("phones", "all", 24 * 30).or_else(|| {
                let l = phones::list(&phones::get("results/INDEX.md")?);
                (l.len() > 100).then(|| store::put("phones", "all", &l))?;
                Some(l)
            })
        });
        cx.spawn(async move |this, cx| {
            let l = get.await.ok().flatten();
            let _ = this.update(cx, |this, cx| {
                this.snd.asking = false;
                if let Some(l) = l {
                    this.snd.all_phones = Some(Arc::new(l));
                    this.find_phones(cx);
                }
            });
        })
        .detach();
    }
    pub(crate) fn find_phones(&mut self, cx: &mut Context<Self>) {
        let q = self.f.phones.read(cx).text().to_string();
        self.snd.found = match (&self.snd.all_phones, q.trim().is_empty()) {
            (_, true) => vec![],
            (Some(l), _) => phones::find(l, &q, 7),
            (None, _) => { self.all_phones(cx); vec![] }
        };
        cx.notify();
    }
    pub(crate) fn pick_phones(&mut self, (name, from): (String, String), cx: &mut Context<Self>) {
        self.f.phones.clone().update(cx, |i, cx| i.set_text("", cx));
        self.snd.found.clear();
        let (n2, get) = (name.clone(), rt().spawn_blocking(move || Phones::parse(&name, &from, &phones::get(&phones::file(&from))?)));
        cx.spawn(async move |this, cx| {
            let p = get.await.ok().flatten();
            let _ = this.update(cx, |this, cx| match p {
                Some(p) => {
                    this.settings.phones = Some(p);
                    this.change_space(cx);
                }
                None => this.toast(format!("couldn't get {n2}"), cx),
            });
        })
        .detach();
        cx.notify();
    }
    /// Filled-in highs, your headphones, a studio, and speakers around you.
    pub(crate) fn space_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let accent = theme::mix(self.accent, 0xffffff, 0.12);
        let part = |title: &'static str, line: &'static str| div().w_full().flex_none().flex().flex_col().gap(px(8.)).child(div().flex().flex_col().gap(px(1.)).child(hand(22.).child(title)).child(muted(12.5).child(line)));
        let lift = self.settings.lift;
        let typed = !self.f.phones.read(cx).text().trim().is_empty();
        let phones = match &self.settings.phones {
            Some(p) => div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(12.))
                .h(px(40.))
                .rounded(px(12.))
                .bg(rgba(0xffffff0d))
                .child(icon("check", 15.).text_color(rgb(accent)))
                .child(div().flex_1().min_w_0().truncate().text_size(px(13.5)).child(p.name.clone()))
                .child(round("no-phones", "x", 26., None, "Remove").on_click(cx.listener(|this, _, _, cx| {
                    this.settings.phones = None;
                    this.change_space(cx);
                })))
                .into_any_element(),
            None => {
                let field = self.boxed(&self.f.phones.clone(), window, cx);
                let found = self.snd.found.clone();
                let none = typed && found.is_empty();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(field)
                    .children(found.into_iter().enumerate().map(|(i, p)| {
                        div().id(("phones", i)).px(px(12.)).h(px(34.)).flex().items_center().rounded(px(10.)).cursor_pointer().hover(|s| s.bg(rgba(theme::HOVER))).text_size(px(13.5)).child(div().min_w_0().truncate().child(p.0.clone())).on_click(cx.listener(move |this, _, _, cx| this.pick_phones(p.clone(), cx)))
                    }))
                    .when(none, |d| d.child(muted(12.5).px(px(12.)).child(if self.snd.all_phones.is_some() { "nothing by that name" } else { "looking\u{2026}" })))
                    .into_any_element()
            }
        };
        let (studio, around) = (self.settings.studio.clone(), self.settings.around.clone());
        let pick = |all: &'static [&'static str], now: String, studio: bool, cx: &mut Context<Self>| {
            div().flex().flex_wrap().gap(px(7.)).children(std::iter::once("off").chain(all.iter().copied()).map(|n| {
                let name = if n == "off" { "" } else { n };
                tag((if studio { "studio" } else { "around" }, n.len() * 100 + n.as_bytes()[0] as usize), n, now == name, accent).on_click(cx.listener(move |this, _, _, cx| {
                    *if studio { &mut this.settings.studio } else { &mut this.settings.around } = name.into();
                    this.change_space(cx);
                }))
            }))
        };
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(part("enhance", "Fills in highs that compression cuts.").child(div().flex().gap(px(7.)).children([("off", 0.), ("light", 0.5), ("full", 1.)].map(|(n, v)| {
                tag(("lift", n.len()), n, lift == v, accent).on_click(cx.listener(move |this, _, _, cx| {
                    this.settings.lift = v;
                    this.settings.save();
                    this.tell_sound();
                    cx.notify();
                }))
            }))))
            .child(part("headphones", "Makes yours sound even. Measurements from AutoEq.").child(phones))
            .child(part("studio", "The song in another room.").child(pick(&space::ROOMS, studio, true, cx)))
            .child(part("around you", "For headphones.").child(pick(&space::AROUND, around, false, cx)))
            .into_any_element()
    }

    fn set_eq(&mut self, g: [f32; 10], cx: &mut Context<Self>) {
        self.settings.eq = g;
        self.settings.eq_on = true;
        self.save_soon = true;
        self.tell_sound();
        cx.notify();
    }
    pub(crate) fn keep_eq(&mut self, cx: &mut Context<Self>) {
        let name = self.f.eq_name.read(cx).text().trim().chars().take(24).collect::<String>();
        if name.is_empty() {
            return;
        }
        self.settings.eq_own.retain(|o| o.0 != name);
        self.settings.eq_own.push((name, self.settings.eq));
        self.settings.save();
        self.f.eq_name.clone().update(cx, |i, cx| i.set_text("", cx));
        cx.notify();
    }

    /// The curve, to drag, and what's low and high on it.
    fn eq_graph(&mut self, h: f32, cx: &mut Context<Self>) -> gpui::Div {
        let (on, g) = (self.settings.eq_on, self.settings.eq);
        let accent = theme::mix(self.accent, 0xffffff, 0.12);
        let ink = if on { accent } else { theme::DIM };
        let held = self.snd.held;
        let bounds = self.snd.graph.clone();
        let real = sound::settle(&g);
        let y_of = move |db: f32, h: f32| h * (0.5 - db / (REACH * 2.) * 0.84);
        let graph = div()
            .id("eq-graph")
            .relative()
            .w_full()
            .h(px(h))
            .rounded(px(16.))
            .bg(rgba(0x00000052))
            .border_1()
            .border_color(rgba(theme::LINE))
            .cursor(gpui::CursorStyle::ResizeUpDown)
            .child(
                canvas(
                    move |b, _, _| bounds.set(b),
                    move |b, _, window, _| {
                        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
                        let at = |x: f32, y: f32| gpui::point(b.origin.x + px(x), b.origin.y + px(y));
                        let line = |window: &mut Window, pts: &[(f32, f32)], width: f32, c: u32| {
                            let mut p = gpui::PathBuilder::stroke(px(width));
                            p.move_to(at(pts[0].0, pts[0].1));
                            pts[1..].iter().for_each(|q| p.line_to(at(q.0, q.1)));
                            if let Ok(p) = p.build() {
                                window.paint_path(p, rgba(c));
                            }
                        };
                        for db in [-12., -6., 0., 6., 12.] {
                            line(window, &[(0., y_of(db, h)), (w, y_of(db, h))], 1., if db == 0. { 0xffffff2e } else { 0xffffff10 });
                        }
                        // the curve is what really happens to the sound, not just the dots joined up
                        let n = 120;
                        let curve: Vec<(f32, f32)> = (0..=n)
                            .map(|i| {
                                let x = i as f32 / n as f32;
                                let hz = BANDS[0] * (BANDS[9] / BANDS[0]).powf(((x - 0.05) / 0.9).min(1.));
                                (x * w, y_of(sound::response(&real, hz).clamp(-14., 14.), h))
                            })
                            .collect();
                        let mut fill = gpui::PathBuilder::fill();
                        fill.move_to(at(0., y_of(0., h)));
                        curve.iter().for_each(|q| fill.line_to(at(q.0, q.1)));
                        fill.line_to(at(w, y_of(0., h)));
                        if let Ok(p) = fill.build() {
                            window.paint_path(p, rgba(a(ink, if on { 0.20 } else { 0.07 })));
                        }
                        line(window, &curve, 2.4, a(ink, if on { 1. } else { 0.6 }));
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(g.iter().enumerate().map(|(i, db)| {
                let x = 0.05 + 0.1 * i as f32;
                let big = held == Some(i);
                div()
                    .absolute()
                    .left(relative(x))
                    .top(px(y_of(*db, h)))
                    .child(div().absolute().left(px(if big { -8. } else { -6. })).top(px(if big { -8. } else { -6. })).size(px(if big { 16. } else { 12. })).rounded_full().bg(rgb(if on { 0xffffff } else { theme::DIM })).shadow(vec![shadow(a(ink, 0.7), 0., 10., 0.)]))
                    .when(big, |d| d.child(div().absolute().top(px(-34.)).left(px(-26.)).w(px(52.)).text_center().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(format!("{db:+.1}"))))
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| {
                let b = this.snd.graph.get();
                let i = ((f32::from(e.position.x - b.origin.x) / f32::from(b.size.width).max(1.) - 0.05) / 0.1).round().clamp(0., 9.) as usize;
                if e.click_count > 1 {
                    let mut g = this.settings.eq;
                    g[i] = 0.;
                    this.snd.held = None;
                    return this.set_eq(g, cx);
                }
                this.snd.held = Some(i);
                this.drag_eq(e.position, cx);
            }));
        let labels = div().flex().w_full().px(px(0.)).children(["32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"].map(|l| div().flex_1().text_center().text_size(px(11.)).text_color(rgb(theme::DIM)).child(l)));
        div().flex().flex_col().gap(px(5.)).child(graph).child(labels)
    }
    /// The one over the visuals: the curve and the sounds, nothing else.
    pub(crate) fn mini_eq(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (on, g, accent) = (self.settings.eq_on, self.settings.eq, self.accent);
        let same = |p: &[f32; 10]| p.iter().zip(&g).all(|(a, b)| (a - b).abs() < 0.05);
        let all: Vec<(SharedString, [f32; 10])> = self.settings.eq_own.iter().map(|(n, p)| (n.clone().into(), *p)).chain(PRESETS.iter().map(|(n, p)| (SharedString::from(*n), *p))).collect();
        let row = div().id("mini-eq-sounds").flex().gap(px(7.)).children(all.into_iter().enumerate().map(|(i, (n, p))| tag(("mini-eq", i), n, on && same(&p), accent).on_click(cx.listener(move |this, _, _, cx| this.set_eq(p, cx)))));
        let graph = self.eq_graph(150., cx);
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div().flex().items_center().gap(px(10.)).child(hand(24.).flex_1().child("mixer")).child(switch("mini-eq-on", on, accent).on_click(cx.listener(|this, _, _, cx| {
                    this.settings.eq_on = !this.settings.eq_on;
                    this.settings.save();
                    this.tell_sound();
                    cx.notify();
                }))).child(round("mini-eq-x", "x", 30., None, "Close").on_click(cx.listener(|this, _, _, cx| {
                    this.im.tuned = false;
                    cx.notify();
                }))),
            )
            .child(graph)
            .child(self.slides("mini-eq-row", row, cx))
            .when(self.room.is_none(), |d| d.child(div().h(px(1.)).bg(rgba(0xffffff1c))).child(self.speeds("mini-speeds", cx)))
            .into_any_element()
    }

    /// The equalizer: drag the curve itself, or pick a sound.
    pub(crate) fn equalizer(&mut self, w: f32, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (on, g) = (self.settings.eq_on, self.settings.eq);
        let accent = theme::mix(self.accent, 0xffffff, 0.12);
        let graph = self.eq_graph(if w > 500. { 210. } else { 168. }, cx);
        let same = |p: &[f32; 10]| p.iter().zip(&g).all(|(a, b)| (a - b).abs() < 0.05);
        let any = PRESETS.iter().any(|p| same(&p.1)) || self.settings.eq_own.iter().any(|p| same(&p.1));
        let presets = div().flex().flex_wrap().gap(px(7.)).children(PRESETS.iter().map(|(n, p)| tag(*n, *n, on && same(p), accent).on_click(cx.listener(move |this, _, _, cx| this.set_eq(*p, cx))))).children(self.settings.eq_own.clone().into_iter().enumerate().map(|(i, (n, p))| {
            tag(("own-eq", i), n.clone(), on && same(&p), accent)
                .on_click(cx.listener(move |this, _, _, cx| this.set_eq(p, cx)))
                .child(div().id(("own-eq-x", i)).ml(px(6.)).child(icon("x", 11.).text_color(rgb(theme::MUTED))).on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if i < this.settings.eq_own.len() {
                        this.settings.eq_own.remove(i);
                        this.settings.save();
                    }
                    cx.notify();
                })))
        }));
        let apple = self.snd.apple_deaf && self.settings.apple_linked;
        let name = self.boxed(&self.f.eq_name.clone(), window, cx);
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(13.))
            .child(
                div().flex().items_center().justify_between().gap(px(12.)).child(muted(13.).flex_1().min_w_0().child("Drag the curve. Double-click a dot to reset it.")).child(switch("eq-on", on, accent).on_click(cx.listener(|this, _, _, cx| {
                    this.settings.eq_on = !this.settings.eq_on;
                    this.settings.save();
                    this.tell_sound();
                    cx.notify();
                }))),
            )
            .child(graph)
            .child(presets)
            .when(on && !any, |d| d.child(div().flex().items_center().gap(px(8.)).child(div().flex_1().min_w_0().max_w(px(280.)).child(name)).child(button("eq-keep", "save").on_click(cx.listener(|this, _, _, cx| this.keep_eq(cx))))))
            .when(apple, |d| d.child(muted(12.5).child("Windows keeps Apple Music's sound to itself on this PC, so Apple songs play as they are.")))
            .into_any_element()
    }

    /// The mouse moved with a band held, wherever it is by now. True if one is.
    pub(crate) fn drag_eq(&mut self, at: gpui::Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let Some(i) = self.snd.held else { return false };
        let b = self.snd.graph.get();
        let f = f32::from(at.y - b.origin.y) / f32::from(b.size.height).max(1.);
        let mut g = self.settings.eq;
        let db = ((0.5 - f) / 0.84 * REACH * 2.).clamp(-REACH, REACH);
        g[i] = if db.abs() < 0.4 { 0. } else { (db * 2.).round() / 2. };
        self.set_eq(g, cx);
        true
    }
    pub(crate) fn drop_eq(&mut self) {
        self.snd.held = None;
    }
}

/// AutoEq's collection: how to make thousands of headphones sound even, measured by several people. MIT, on GitHub.
mod phones {
    const AT: &str = "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/";
    pub fn get(path: &str) -> Option<String> {
        ureq::get(format!("{AT}{path}")).config().timeout_global(Some(std::time::Duration::from_secs(20))).build().call().ok()?.into_body().read_to_string().ok()
    }
    /// "./oratory1990/over-ear/Sony%20WH-1000XM5" and the file with its filters.
    pub fn file(from: &str) -> String {
        let p = from.trim_start_matches("./");
        format!("results/{p}/{}%20ParametricEQ.txt", p.rsplit('/').next().unwrap_or(p))
    }
    /// Every pair once, from whoever measures best.
    pub fn list(index: &str) -> Vec<(String, String)> {
        let rank = |from: &str| ["./oratory1990/", "./crinacle/GRAS", "./crinacle/", "./Rtings/"].iter().position(|w| from.starts_with(w)).unwrap_or(9);
        let mut all = std::collections::BTreeMap::<String, String>::new();
        for l in index.lines() {
            let Some((name, rest)) = l.strip_prefix("- [").and_then(|l| l.split_once("](")) else { continue };
            let Some(from) = rest.rsplit_once(") by ").map(|r| r.0) else { continue };
            let at = all.entry(name.to_string()).or_insert_with(|| from.to_string());
            if rank(from) < rank(at) {
                *at = from.to_string();
            }
        }
        all.into_iter().collect()
    }
    /// Every word typed has to be in the name; short names first.
    pub fn find(all: &[(String, String)], q: &str, n: usize) -> Vec<(String, String)> {
        let plain = |s: &str| s.to_lowercase().replace(['-', '_'], "");
        let words: Vec<String> = q.split_whitespace().map(plain).filter(|w| !w.is_empty()).collect();
        if words.is_empty() {
            return vec![];
        }
        let mut hits: Vec<_> = all.iter().filter(|p| { let l = plain(&p.0); words.iter().all(|w| l.contains(w.as_str())) || l.replace(' ', "").contains(&words.concat()) }).collect();
        let begins = |p: &str| { let l: Vec<String> = p.split_whitespace().map(plain).collect(); words.iter().all(|w| l.iter().any(|x| x.starts_with(w.as_str()))) };
        hits.sort_by_key(|p| (p.0.contains('('), !begins(&p.0), p.0.len()));
        hits.into_iter().take(n).cloned().collect()
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn finds_headphones() {
            let l = list("# Index\n- [Sony WH-1000XM5](./Rtings/HMS%20II.3%20over-ear/Sony%20WH-1000XM5) by Rtings on HMS II.3\n- [Sony WH-1000XM5](./oratory1990/over-ear/Sony%20WH-1000XM5) by oratory1990\n- [1MORE Aero (ANC On)](./HypetheSonics/GRAS%20RA0045%20in-ear/1MORE%20Aero%20(ANC%20On)) by HypetheSonics on GRAS RA0045\n");
            assert_eq!(l.len(), 2);
            assert_eq!(l[0].1, "./HypetheSonics/GRAS%20RA0045%20in-ear/1MORE%20Aero%20(ANC%20On)");
            let f = find(&l, "sony wh1000", 5);
            assert_eq!(file(&f[0].1), "results/oratory1990/over-ear/Sony%20WH-1000XM5/Sony%20WH-1000XM5%20ParametricEQ.txt");
            assert_eq!(find(&l, "xm5 sony", 5).len(), 1);
        }
        /// cargo test -p lamp-app --bins real_headphones -- --ignored
        #[test]
        #[ignore]
        fn real_headphones() {
            let l = list(&get("results/INDEX.md").unwrap());
            println!("{} pairs", l.len());
            for q in ["airpods max", "wh-1000xm5", "ath m50x", "moondrop chu", "arctis nova pro", "hd 600"] {
                let f = find(&l, q, 3);
                let p = lamp_core::space::Phones::parse(&f[0].0, &f[0].1, &get(&file(&f[0].1)).unwrap()).unwrap();
                println!("{q}: {:?} -> {} dB, {} bands", f.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), p.pre, p.bands.len());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::raps;
    #[test]
    fn knows_when_the_words_count() {
        assert!(raps(None, Some("Hip-Hop/Rap")) && raps(Some(-2.), Some("Hip-Hop/Rap")));
        assert!(raps(Some(0.4), None) && raps(Some(0.4), Some("Alternative")) && !raps(Some(0.4), Some("Pop")) && raps(Some(1.), Some("Pop")));
        assert!(!raps(None, None) && !raps(None, Some("R&B/Soul")) && !raps(Some(-1.), Some("R&B/Soul")));
    }
}
