// Shared by lamp's hidden player pages: hears the song on its way to the speakers and puts the equalizer in between,
// and a room for it to ring in. Slower or faster is the element's own doing.
// If that ever goes wrong the sound would vanish, so it watches itself; the page decides what to do about it (`onDeaf`).
const lampSound = (send, onDeaf, patience = 6000) => {
  const LIFT = [5200, 10500, 9500, 110, 420, 0.85, 0.3];
  const BANDS = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
  let ctx = null, an = null, big = null, bins = null, shape = null, tapped = null, silent = 0, filters = [], post = null, end = null, pre = 1, vol = 1, on = false, gains = BANDS.map(() => 0), look = false, sent = 0, speed = 1, wet = 0, room = null, door = null, hall = null, made = null, place = 0, asked = 0, much = 0, hush = 0, sing = null, up = null, ears = null, gone = 0;
  const mine = new WeakMap(); // the elements that play through here, each with its way in
  const db = (x) => Math.pow(10, x / 20);
  const ramp = (p, x) => { try { p.setTargetAtTime(x, ctx.currentTime, 0.04); } catch (e) { p.value = x; } };
  function tune() {
    if (!ctx || !post) return;
    filters.forEach((f, i) => ramp(f.gain, on ? gains[i] : 0));
    if (Date.now() > gone) ramp(post.gain, vol * (on ? pre : 1));
    if (hush > 0 && !sing) quiet();
    if (sing) ramp(sing.gain, -hush);
    if (much > 0 && !made) fill();
    if (made) { ramp(made.dry.gain, 1 - 0.1 * much); ramp(made.wet.gain, much * (1 - 0.1 * much)); }
    settle();
    if (wet > 0 && !room) build();
    if (room) { ramp(room.dry.gain, 1 - 0.35 * wet); ramp(room.wet.gain, wet * 0.9); }
  }
  // a voice sits in the middle, the same on both sides: take the middle away, but not the bass under it
  function quiet() {
    const mid = ctx.createGain(), k = Math.tan(Math.PI * 100 / ctx.sampleRate), b = 1 / (1 + k);
    mid.channelCount = 1; mid.channelCountMode = "explicit";
    const hp = ctx.createIIRFilter([b, -b], [1, (k - 1) / (k + 1)]);
    sing = ctx.createGain(); sing.gain.value = 0;
    up.connect(mid); mid.connect(hp); hp.connect(sing); sing.connect(an);
  }
  // new overtones above the highs compression left, and over the lowest notes: made from the song (see space.rs)
  function fill() {
    const F = (type, hz) => { const f = ctx.createBiquadFilter(); f.type = type; f.frequency.value = hz; f.Q.value = -3.0103; return f; };
    const fold = () => { const w = ctx.createWaveShaper(), c = new Float32Array(2049); for (let i = 0; i < 2049; i++) c[i] = Math.abs(i / 1024 - 1); w.curve = c; w.oversample = "2x"; return w; };
    const chain = (...n) => { for (let i = 1; i < n.length; i++) n[i - 1].connect(n[i]); };
    const hi = ctx.createGain(), lo = ctx.createGain(); hi.gain.value = LIFT[5]; lo.gain.value = LIFT[6];
    made = { dry: ctx.createGain(), wet: ctx.createGain() }; made.wet.gain.value = 0;
    an.disconnect(door);
    chain(an, made.dry, door); made.wet.connect(door);
    chain(an, F("highpass", LIFT[0]), F("lowpass", LIFT[1]), fold(), F("highpass", LIFT[2]), hi, made.wet);
    chain(an, F("lowpass", LIFT[3]), fold(), F("highpass", LIFT[3]), F("lowpass", LIFT[4]), lo, made.wet);
  }
  // headphones, a studio, speakers around you: one response, which lamp works out and this page plays
  function settle() {
    if (!hall || hall.id === place) return;
    if (!place) { swap(null, 0); return; }
    if (asked !== place) { asked = place; send({ ev: "want", id: place }); }
  }
  function swap(node, id) {
    const old = hall; hall = { id, gain: ctx.createGain() }; hall.gain.gain.value = 0;
    if (node) { door.connect(node); node.connect(hall.gain); } else door.connect(hall.gain);
    hall.node = node; hall.gain.connect(filters[0]);
    ramp(old.gain.gain, 0); ramp(hall.gain.gain, 1);
    setTimeout(() => { try { door.disconnect(old.node || old.gain); old.gain.disconnect(); if (old.node) old.node.disconnect(); } catch (e) {} }, 500);
  }
  function space(c) {
    place = c.id | 0;
    if (c.wav && ctx && hall) {
      const raw = atob(c.wav), b = new Uint8Array(raw.length); for (let i = 0; i < raw.length; i++) b[i] = raw.charCodeAt(i);
      const id = place;
      ctx.decodeAudioData(b.buffer).then((ir) => {
        if (id !== place || hall.id === id) return;
        const n = ctx.createConvolver(); n.normalize = false; n.channelCount = 2; n.channelCountMode = "explicit";
        for (let k = 0; k < ir.numberOfChannels; k++) { const d = ir.getChannelData(k); for (let i = 0; i < d.length; i++) d[i] *= c.gain * 48000 / ctx.sampleRate; }
        n.buffer = ir; swap(n, id);
      }).catch(() => { asked = 0; });
      return;
    }
    if (typeof c.lift === "number") much = Math.max(0, Math.min(1, c.lift));
    tune();
  }
  // three seconds of noise dying away, duller as it goes: the sound of a big soft room
  function build() {
    const rate = ctx.sampleRate, n = Math.floor(rate * 3), ir = ctx.createBuffer(2, n, rate);
    for (let c = 0; c < 2; c++) {
      const d = ir.getChannelData(c); let low = 0, sum = 0;
      for (let i = 0; i < n; i++) { const t = i / n; low += ((Math.random() * 2 - 1) - low) * (0.62 - 0.5 * Math.sqrt(t)); d[i] = low * Math.pow(10, -3 * t) * Math.min(1, i / (rate * 0.012)); sum += d[i] * d[i]; }
      const k = 1 / Math.sqrt(sum); for (let i = 0; i < n; i++) d[i] *= k;
    }
    room = { dry: ctx.createGain(), wet: ctx.createGain(), ring: ctx.createConvolver(), thin: ctx.createBiquadFilter(), late: ctx.createDelay(0.1) };
    room.ring.normalize = false; room.ring.buffer = ir; room.thin.type = "highpass"; room.thin.frequency.value = 200; room.late.delayTime.value = 0.02;
    room.dry.gain.value = 1; room.wet.gain.value = 0;
    end.disconnect(post); end.connect(room.dry); room.dry.connect(post);
    end.connect(room.thin); room.thin.connect(room.late); room.late.connect(room.ring); room.ring.connect(room.wet); room.wet.connect(post);
  }
  // pages set the speed back whenever they load something: called often, does something only then
  function pace(v) {
    if (!v || Math.abs(v.playbackRate - speed) < 0.001) return;
    v.preservesPitch = v.webkitPreservesPitch = false; v.defaultPlaybackRate = speed; v.playbackRate = speed;
  }
  // the element's sound can only be taken over once, and never given back: true if it's lamp's now
  const level = () => { if (!tapped || !post) return; vol = Math.max(0.02, Math.min(1, tapped.volume || 0)); up.gain.value = 1 / vol; if (Date.now() < gone) return; post.gain.cancelScheduledValues(0); post.gain.value = vol * (on ? pre : 1); };
  // The page may play the next song on another element, and go back to this one after. They all come in by the same door,
  // and there's only one set of works behind it: with one each, the old ones went on telling the time of a song long over
  function enter(v, src) {
    mine.set(v, src); src.connect(up);
    v.addEventListener("volumechange", () => { if (tapped === v) level(); });
    for (const e of ["emptied", "playing"]) v.addEventListener(e, () => { if (tapped === v && gone) { gone = 0; level(); } });
  }
  function tap(v) {
    if (!v || tapped === v) return !!an;
    if (an && mine.has(v)) { tapped = v; silent = 0; gone = 0; level(); return true; }
    try { ctx = ctx || new AudioContext(); } catch (e) { return false; }
    if (ctx.state !== "running") { ctx.resume().catch(() => {}); return false; }
    let src; try { src = ctx.createMediaElementSource(v); } catch (e) { tapped = v; return false; }
    tapped = v; silent = 0; gone = 0;
    if (an) { enter(v, src); level(); return true; }
    try {
      an = ctx.createAnalyser(); an.fftSize = 1024; an.smoothingTimeConstant = 0.5;
      big = ctx.createAnalyser(); big.fftSize = 4096; big.smoothingTimeConstant = 0.62;
      // turned back up before measuring and down again after, so it reads the same at any volume
      up = ctx.createGain(); post = ctx.createGain(); sing = null;
      filters = BANDS.map((f) => { const b = ctx.createBiquadFilter(); b.type = "peaking"; b.frequency.value = f; b.Q.value = 1.1; b.gain.value = 0; return b; });
      level(); enter(v, src);
      up.connect(an); up.connect(big);
      door = ctx.createGain(); door.channelCount = 2; door.channelCountMode = "explicit"; an.connect(door);
      hall = { id: 0, node: null, gain: ctx.createGain() }; door.connect(hall.gain); asked = 0; made = null;
      let last = hall.gain; for (const f of filters) { last.connect(f); last = f; }
      end = last; last.connect(post); post.connect(ctx.destination);
      const two = ctx.createChannelSplitter(2); end.connect(two);
      ears = [0, 1].map((c) => { const a = ctx.createAnalyser(); a.fftSize = 32768; two.connect(a, c); return a; });
      tune();
      bins = new Uint8Array(an.frequencyBinCount); shape = new Uint8Array(1024);
      const fine = new Uint8Array(big.frequencyBinCount), hz = ctx.sampleRate / big.fftSize;
      const edge = (k) => 34 * Math.pow(15000 / 34, k / 32);
      // a hidden page's timers crawl; this node is driven by the sound itself, so it keeps full speed
      const sp = ctx.createScriptProcessor(512, 1, 1), hush = ctx.createGain(); hush.gain.value = 0;
      const kick = ctx.createAnalyser(); kick.fftSize = 512; kick.smoothingTimeConstant = 0;
      an.connect(sp); sp.connect(hush); hush.connect(ctx.destination); an.connect(kick);
      const kb = new Uint8Array(kick.frequencyBinCount); let prev = 0, avg = 0, beatAt = 0, lag = 0;
      // what's measured here still has to go through the sound card: how long until it's heard
      const late = () => {
        let s = 0; try { const o = ctx.getOutputTimestamp(); s = o && o.contextTime > 0 ? ctx.currentTime - o.contextTime - (performance.now() - o.performanceTime) / 1000 : ctx.outputLatency || 0; } catch (e) {}
        if (s >= 0 && s < 0.6) lag += (s - lag) * (lag ? 0.05 : 1); return Math.round(lag * 1000) / 1000;
      };
      sp.onaudioprocess = () => {
        const now = performance.now(); kick.getByteFrequencyData(kb);
        const e = (kb[0] + kb[1] * 1.2 + kb[2]) / 3.2, rise = e - prev; prev = e; avg += (e - avg) * 0.06;
        const beat = rise > 14 && e > 96 && e > avg * 1.1 && now - beatAt > 170; if (beat) beatAt = now;
        if (!beat && now - sent < (look ? 15 : 40)) return; sent = now;
        an.getByteFrequencyData(bins);
        let sum = 0; for (let i = 1; i < 160; i++) sum += bins[i];
        const o = { ev: "levels", e: Math.min(1, sum / 159 / 255 * 2.4), b: beat, p: tapped.currentTime, l: late() };
        big.getByteFrequencyData(fine);
        o.s = []; for (let k = 0; k < 32; k++) { const a = Math.max(1, Math.floor(edge(k) / hz)), b = Math.max(a + 1, Math.ceil(edge(k + 1) / hz)); let m = 0; for (let i = a; i < b && i < fine.length; i++) m = Math.max(m, fine[i]); o.s.push(m); }
        if (look) {
          an.getByteTimeDomainData(shape);
          let z = 0; while (z < 380 && !(shape[z] <= 128 && shape[z + 1] > 128)) z++; if (z >= 380) z = 0;
          o.w = []; for (let k = 0; k < 128; k++) o.w.push(shape[z + k * 5]);
        }
        send(o);
      };
      window.__lampKeep = [sp, hush, kick];
    } catch (e) { an = null; post = null; room = null; hall = null; made = null; filters = []; try { src.disconnect(); src.connect(ctx.destination); } catch (x) {} }
    return !!an;
  }
  // call it now and then with the element that should be heard
  function watch(v) {
    if (ctx && ctx.state === "suspended" && v && !v.paused) ctx.resume().catch(() => {});
    if (!an || !v || v !== tapped || v.paused || v.muted || v.volume === 0 || v.readyState < 3) { silent = 0; return; }
    an.getByteFrequencyData(bins); let n = 0; for (let i = 0; i < 192; i++) n += bins[i];
    if (n) silent = 0; else if (!silent) silent = Date.now(); else if (Date.now() - silent > patience) { silent = 0; onDeaf(); }
  }
  // the song is being skipped: stop it here, and hand over its last beat (see lamp-audio's echo.rs)
  function last(secs) {
    const v = tapped; if (!ears || !v || v.paused || v.muted || v.readyState < 3 || ctx.state !== "running" || gone > Date.now()) return;
    const n = Math.min(32768, Math.floor(ctx.sampleRate * secs)), a = ears.map((e) => { const f = new Float32Array(32768); e.getFloatTimeDomainData(f); return f.subarray(32768 - n); });
    const at = Date.now(), k = (on ? pre : 1) * vol, out = new Uint8Array(n * 4), d = new DataView(out.buffer);
    for (let i = 0; i < n; i++) for (let c = 0; c < 2; c++) d.setInt16(i * 4 + c * 2, Math.max(-1, Math.min(1, a[c][i] * k)) * 32767, true);
    gone = at + 2500; post.gain.cancelScheduledValues(0); post.gain.setTargetAtTime(0, ctx.currentTime, 0.004);
    setTimeout(() => { if (gone) { gone = 0; tune(); } }, 2600);
    let s = ""; for (let i = 0; i < out.length; i += 8192) s += String.fromCharCode.apply(null, out.subarray(i, i + 8192));
    send({ ev: "last", rate: ctx.sampleRate, t: at, pcm: btoa(s) });
  }
  function eq(c) { on = !!c.on; if (Array.isArray(c.gains)) gains = BANDS.map((_, i) => Math.max(-18, Math.min(18, +c.gains[i] || 0))); pre = db(Math.min(0, +c.pre || 0)); tune(); }
  function warp(c) { speed = Math.max(0.5, Math.min(2, +c.speed || 1)); wet = Math.max(0, Math.min(1, +c.room || 0)); hush = typeof c.voice === "number" ? 1 - Math.max(0, Math.min(1, c.voice)) : 0; tune(); }
  const hears = () => { if (!an || !tapped || tapped.paused) return false; an.getByteFrequencyData(bins); for (let i = 0; i < 192; i++) if (bins[i]) return true; return false; };
  return { tap, watch, last, hears, eq, warp, space, pace, speed: () => speed, look: (x) => { look = !!x; }, wanted: () => on || look || wet > 0 || place > 0 || much > 0 || hush > 0 };
};
