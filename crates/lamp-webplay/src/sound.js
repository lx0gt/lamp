// Shared by lamp's hidden player pages: hears the song on its way to the speakers and puts the equalizer in between.
// If that ever goes wrong the sound would vanish, so it watches itself; the page decides what to do about it (`onDeaf`).
const lampSound = (send, onDeaf, patience = 6000) => {
  const BANDS = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
  let ctx = null, an = null, big = null, bins = null, shape = null, tapped = null, silent = 0, filters = [], post = null, pre = 1, vol = 1, on = false, gains = BANDS.map(() => 0), look = false, sent = 0;
  const db = (x) => Math.pow(10, x / 20);
  const ramp = (p, x) => { try { p.setTargetAtTime(x, ctx.currentTime, 0.04); } catch (e) { p.value = x; } };
  function tune() {
    if (!ctx || !post) return;
    filters.forEach((f, i) => ramp(f.gain, on ? gains[i] : 0));
    ramp(post.gain, vol * (on ? pre : 1));
  }
  // the element's sound can only be taken over once, and never given back: true if it's lamp's now
  function tap(v) {
    if (!v || tapped === v) return !!an;
    try { ctx = ctx || new AudioContext(); } catch (e) { return false; }
    if (ctx.state !== "running") { ctx.resume().catch(() => {}); return false; }
    let src; try { src = ctx.createMediaElementSource(v); } catch (e) { tapped = v; return false; }
    tapped = v; silent = 0;
    try {
      an = ctx.createAnalyser(); an.fftSize = 1024; an.smoothingTimeConstant = 0.5;
      big = ctx.createAnalyser(); big.fftSize = 4096; big.smoothingTimeConstant = 0.62;
      // turned back up before measuring and down again after, so it reads the same at any volume
      const up = ctx.createGain(); post = ctx.createGain();
      const level = () => { vol = Math.max(0.02, Math.min(1, v.volume || 0)); up.gain.value = 1 / vol; post.gain.cancelScheduledValues(0); post.gain.value = vol * (on ? pre : 1); };
      filters = BANDS.map((f) => { const b = ctx.createBiquadFilter(); b.type = "peaking"; b.frequency.value = f; b.Q.value = 1.1; b.gain.value = 0; return b; });
      level(); v.addEventListener("volumechange", level);
      src.connect(up); up.connect(an); up.connect(big);
      let last = an; for (const f of filters) { last.connect(f); last = f; }
      last.connect(post); post.connect(ctx.destination);
      tune();
      bins = new Uint8Array(an.frequencyBinCount); shape = new Uint8Array(1024);
      const fine = new Uint8Array(big.frequencyBinCount), hz = ctx.sampleRate / big.fftSize;
      const edge = (k) => 34 * Math.pow(15000 / 34, k / 32);
      // a hidden page's timers crawl; this node is driven by the sound itself, so it keeps full speed
      const sp = ctx.createScriptProcessor(512, 1, 1), hush = ctx.createGain(); hush.gain.value = 0;
      const kick = ctx.createAnalyser(); kick.fftSize = 512; kick.smoothingTimeConstant = 0;
      an.connect(sp); sp.connect(hush); hush.connect(ctx.destination); an.connect(kick);
      const kb = new Uint8Array(kick.frequencyBinCount); let prev = 0, avg = 0, beatAt = 0;
      sp.onaudioprocess = () => {
        const now = performance.now(); kick.getByteFrequencyData(kb);
        const e = (kb[0] + kb[1] * 1.2 + kb[2]) / 3.2, rise = e - prev; prev = e; avg += (e - avg) * 0.06;
        const beat = rise > 14 && e > 96 && e > avg * 1.1 && now - beatAt > 170; if (beat) beatAt = now;
        if (!beat && now - sent < (look ? 15 : 40)) return; sent = now;
        an.getByteFrequencyData(bins);
        let sum = 0; for (let i = 1; i < 160; i++) sum += bins[i];
        const o = { ev: "levels", e: Math.min(1, sum / 159 / 255 * 2.4), b: beat };
        if (look) {
          big.getByteFrequencyData(fine); an.getByteTimeDomainData(shape);
          o.s = []; for (let k = 0; k < 32; k++) { const a = Math.max(1, Math.floor(edge(k) / hz)), b = Math.max(a + 1, Math.ceil(edge(k + 1) / hz)); let m = 0; for (let i = a; i < b && i < fine.length; i++) m = Math.max(m, fine[i]); o.s.push(m); }
          let z = 0; while (z < 380 && !(shape[z] <= 128 && shape[z + 1] > 128)) z++; if (z >= 380) z = 0;
          o.w = []; for (let k = 0; k < 128; k++) o.w.push(shape[z + k * 5]);
        }
        send(o);
      };
      window.__lampKeep = [sp, hush, kick];
    } catch (e) { an = null; post = null; filters = []; try { src.disconnect(); src.connect(ctx.destination); } catch (x) {} }
    return !!an;
  }
  // call it now and then with the element that should be heard
  function watch(v) {
    if (ctx && ctx.state === "suspended" && v && !v.paused) ctx.resume().catch(() => {});
    if (!an || !v || v !== tapped || v.paused || v.muted || v.volume === 0 || v.readyState < 3) { silent = 0; return; }
    an.getByteFrequencyData(bins); let n = 0; for (let i = 0; i < 192; i++) n += bins[i];
    if (n) silent = 0; else if (!silent) silent = Date.now(); else if (Date.now() - silent > patience) { silent = 0; onDeaf(); }
  }
  function eq(c) { on = !!c.on; if (Array.isArray(c.gains)) gains = BANDS.map((_, i) => Math.max(-12, Math.min(12, +c.gains[i] || 0))); pre = db(Math.min(0, +c.pre || 0)); tune(); }
  return { tap, watch, eq, look: (x) => { look = !!x; }, wanted: () => on || look };
};
