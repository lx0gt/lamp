//! `walk out_dir [all] [width height] [cover.png...]`: LX22's walk: a wet night while the song goes from quiet to loud, as numbered pictures.
use lamp_shelf::viz::{Sound, Viz};
fn main() -> anyhow::Result<()> {
    let film = std::env::var("FILM").ok().and_then(|p| image::open(p).ok()).map(|p| p.to_rgba8()).map(|p| (p.as_raw().clone(), p.width(), p.height()));
    let mut a = std::env::args().skip(1);
    let out = a.next().unwrap_or("/tmp/walk".into());
    let all = a.next().is_some_and(|a| a == "all");
    std::fs::create_dir_all(&out)?;
    let mut v = Viz::new()?;
    v.eve = std::env::var("EVE").is_ok();
    v.set_colours([0x7a5cff, 0xff3d8b, 0x2fb8ff]);
    v.show(&std::env::var("SCENE").unwrap_or("walk".into()));
    v.finish();
    let mut side = |d| a.next().and_then(|a| a.parse().ok()).unwrap_or(d);
    let (w, h, fps, bpm, mut n) = (side(1280), side(720), 30., 104., 0);
    let long = 18.;
    // SONG: a real one (44.1 kHz stereo floats, raw), from START seconds in; all of it before that is heard, not drawn
    let mut fine = lamp_core::fine::Fine::default();
    let song: Vec<lamp_core::sound::Heard> = std::env::var("SONG").map(|f| {
        let raw = std::fs::read(f).unwrap();
        let s: Vec<f64> = raw.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64).collect();
        let mut sieve = lamp_core::fine::Sieve::new(44_100.);
        fine.put(0., &s.chunks_exact(2).filter_map(|c| sieve.push((c[0] + c[1]) / 2.)).flatten().collect::<Vec<u8>>());
        let mut all = vec![];
        lamp_core::sound::Ear::new(44_100.).listen(&s, 1., |_, h| all.push(h));
        all
    }).unwrap_or_default();
    let from: f32 = std::env::var("START").ok().and_then(|s| s.parse().ok()).unwrap_or(0.);
    let long = std::env::var("LONG").ok().and_then(|s| s.parse().ok()).unwrap_or(long);
    // PLAN: the song is known beforehand
    let plan = std::sync::Arc::new({
        let mut s = lamp_core::shape::Shape::default();
        song.iter().enumerate().for_each(|(i, h)| s.put(i as f32 / 60., lamp_core::shape::thirds(&h.spec)));
        let mut mood = lamp_core::mood::Mood::default();
        song.iter().enumerate().for_each(|(i, h)| mood.hear(i as f32 / 60., &h.spec));
        let mut p = if std::env::var("PLAN").is_ok() { s.plan().sharpen(&fine).beats(&fine) } else { Default::default() };
        // NIGHT: what kind (left out: rock if it sounds like it)
        use lamp_core::night::Night;
        p.night = std::env::var("NIGHT").ok().and_then(|n| Night::from_name(&n)).unwrap_or(match std::env::var("ROCK").map(|r| r != "0").unwrap_or(mood.heavy().is_some_and(|h| h > 0.8)) { true => Night::Band, false => Night::Rave });
        println!("heavy {:?} weeps {:?} tender {:?}", mood.heavy(), mood.weeps(), mood.tender());
        // WORDS: a file with what it says, for rap
        let words = std::env::var("WORDS").ok().and_then(|w| lamp_core::words::Words::read(&std::fs::read_to_string(w).ok()?));
        if let Some(w) = &words {
            println!("raps {:?} aches {:?}", mood.raps(w), mood.aches(w));
        }
        // MOOD: tender or not, whatever it sounds like
        let said: Option<f32> = std::env::var("MOOD").ok().and_then(|m| m.parse().ok());
        let rock = p.night == Night::Band;
        p = p.feel(&mood, |s| said.or_else(|| words.and_then(|w| s.aches(&w))).or_else(|| if rock { s.weeps().map(|w| w - 0.8) } else { s.tender() }));
        // LATE: the drift at night (1) or by day (0)
        let mut p = p;
        // OWN: which stage, and who comes (0..1)
        p.own = std::env::var("OWN").ok().and_then(|o| o.parse().ok()).unwrap_or(0.);
        p = p.at_night(std::env::var("LATE").ok().map(|l| l == "1"));
        println!("parts {}", p.parts.iter().map(|f| format!("{:.1}: {:.1}/{:.1} big {:.2}{}", f.at, f.mood, f.heavy, f.big, if f.drop { " drop" } else { "" })).collect::<Vec<_>>().join("  "));
        println!("drops {:?}", p.drops);
        p
    });
    // MOODS: "0 3 14 -3": tender from the start, not any more from second 14
    let moods: Vec<f32> = std::env::var("MOODS").map(|s| s.split(' ').filter_map(|a| a.parse().ok()).collect()).unwrap_or_default();
    v.plan(plan);
    v.finish(); // (it may be a rock show now)
    // SUNG: what goes on the screen, "43.6 OVER THE;44.1 HILLS;44.6 ", and what they sing of, "=43.7 fire;"
    if let Ok(l) = std::env::var("SUNG") {
        use lamp_shelf::sung::{Card, Cue, Sung};
        let mut s = Sung::default();
        for l in l.split(';').filter_map(|l| l.split_once(' ')) {
            if let Some(at) = l.0.strip_prefix('=') {
                s.cues.push((at.parse().unwrap(), match l.1 { "fire" => Cue::Fire, "money" => Cue::Money, "lights" => Cue::Lights, "jump" => Cue::Jump, _ => Cue::Dark }));
                continue;
            }
            let at: f32 = l.0.parse().unwrap();
            if let Some(c) = s.cards.last_mut() {
                c.till = at;
            }
            s.cards.push(Card { at, till: at + 2., text: l.1.into() });
        }
        v.sing(std::sync::Arc::new(s));
        std::thread::sleep(std::time::Duration::from_millis(1500));
    }
    // PEAK: when its biggest moment is
    if let Some(t) = std::env::var("PEAK").ok().and_then(|s| s.parse().ok()) {
        v.sho.top = Some(t);
    }
    // AT: only these seconds of it, "31.7 32"
    let at_: Vec<f32> = std::env::var("AT").map(|s| s.split(' ').filter_map(|a| a.parse().ok()).collect()).unwrap_or_default();
    let give = |v: &mut Viz, k: usize| if let Some(h) = song.get(k) {
        v.place(k as f32 / 60., 1.);
        v.hear(Sound { spec: h.spec, wave: h.wave, bass: h.bass, mid: h.mid, high: h.high, level: h.level }, h.beat);
    };
    let felt = |v: &mut Viz, at: f32| if let Some(m) = moods.chunks_exact(2).filter(|m| m[0] <= at).last() {
        if v.sho.plan.mood != Some(m[1]) {
            v.sho.plan = std::sync::Arc::new((*v.sho.plan).clone().felt(Some(m[1])));
        }
    };
    for k in 0..(from * 60.) as usize {
        felt(&mut v, k as f32 / 60.);
        v.step(1. / 60., true);
        give(&mut v, k);
    }
    // KEYS: who's driving, "0 U 2.5 UL 4 -": from when, which arrows
    let keys: Vec<(f32, String)> = std::env::var("KEYS").map(|s| s.split(' ').collect::<Vec<_>>().chunks_exact(2).map(|k| (k[0].parse().unwrap(), k[1].to_string())).collect()).unwrap_or_default();
    let covers: Vec<_> = a.filter_map(|f| image::load_from_memory(&std::fs::read(f).ok()?).ok()).map(|p| p.into_rgba8()).collect();
    let mut worn = usize::MAX;
    let t0 = std::time::Instant::now();
    for i in 0..(long * fps) as usize {
        let t = i as f32 / fps;
        let loud = if t < 5. { 0.28 } else if t < 6.5 { 0.28 + 0.11 * (t - 5.) } else if t < 10.5 { 0.72 } else if t < 12.5 { 0.34 } else { 0.74 };
        let at = t * bpm / 60.;
        let wear = (t / long * covers.len() as f32) as usize;
        if (wear != worn || t == 0.) && wear < covers.len() {
            worn = wear;
            v.set_cover(covers[wear].as_raw(), covers[wear].width(), covers[wear].height());
        }
        if let Some(k) = keys.iter().filter(|k| k.0 <= t).last() {
            let on = |c: char| k.1.contains(c);
            v.keys(lamp_shelf::viz_keys(on('U'), on('D'), on('L'), on('R')));
        }
        let kick = (-at.fract() * 4.).exp();
        let mut s = Sound::pretend(t);
        s.level = loud;
        s.bass = 0.6 + kick * loud * 1.6;
        s.spec = std::array::from_fn(|k| (s.spec[k] * loud * 1.5 + kick * loud * (1. - k as f32 / 8.).max(0.)).min(1.));
        if song.is_empty() {
            v.hear(s, at.fract() < bpm / 60. / fps);
        } else {
            for k in 0..2 {
                give(&mut v, ((from + t) * 60.) as usize + k);
            }
        }
        if std::env::var("DRIVE").is_ok() {
            use lamp_shelf::drive::Keys;
            let k = |up, down, left, right| Keys { up, down, left, right };
            v.keys(match t {
                t if t < 1.0 => k(true, false, false, false),
                t if t < 2.6 => k(true, false, true, false),
                t if t < 4.0 => k(true, false, false, true),
                t if t < 5.0 => k(true, false, false, false),
                t if t < 9.0 => k(true, false, false, true), // held: all the way round
                t if t < 10.0 => k(true, false, false, false),
                t if t < 12.2 => k(false, true, false, false), // stop, and backwards
                t if t < 13.4 => k(true, false, true, false),
                t if t < 15.2 => k(true, false, false, true),
                _ => k(true, false, true, false),
            });
        }
        felt(&mut v, from + t);
        // FILM=picture: a still as the song's music video
        if let Some((p, w, h)) = &film {
            v.film(p, *w, *h);
        }
        v.step(1. / fps, true);
        if std::env::var("SAY").is_ok() && i % 15 == 0 {
            let o = &v.sho;
            println!("{:5.1} pit {:.2} top {:.2} energy {:.2} size {:.2} stomp {:.2} party {:.2} build {:.2} tender {:.2} leap {:.2?} low {:.2} bpm {:.0} drop {:.1} hue {:.2} lit {:.2} breath {:.2} count {} ball {:?}", from + t, o.mosh(), v.sho.plan.top(from + t, false), o.energy, o.size, o.stomp, o.party, o.build, o.tender, o.leap, o.low, o.bpm, o.since_drop, o.hue, o.lit, o.breath, o.count, v.ball());
        }
        if !at_.is_empty() && !at_.iter().any(|a| (0. ..0.17).contains(&(a - from - t))) {
            continue;
        }
        if at_.is_empty() && !all && !(i % 60 >= 50 && i % 60 <= 54) {
            continue;
        }
        let mut px = v.draw(w, h, 1. / fps)?;
        if if at_.is_empty() { all || i % 60 == 54 } else { at_.iter().any(|a| (0. ..1. / fps).contains(&(a - from - t))) } {
            px.chunks_mut(4).for_each(|p| p.swap(0, 2));
            image::save_buffer(format!("{out}/{n:04}.png"), &px, w, h, image::ColorType::Rgba8)?;
            n += 1;
        }
    }
    v.plan(Default::default());
    println!("{:?}", v.sho);
    println!("{n} pictures in {:.0?}", t0.elapsed());
    Ok(())
}
