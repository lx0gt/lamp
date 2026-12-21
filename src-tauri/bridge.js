// Runs inside the YouTube Music window, before the page's own scripts.
// It reports what is playing to the lamp window and carries out lamp's button presses.
// It never reads or sends your Google account details: only the song, the queue and the sound levels.
(() => {
  if (window.top !== window) return;
  if (location.hostname !== "music.youtube.com") return;
  if (window.__lampBridge) return;
  window.__lampBridge = true;

  const T = () => window.__TAURI__ || null;
  const emit = (name, payload) => {
    try {
      const t = T();
      if (t && t.event) { t.event.emit(name, payload).catch(() => {}); return; }
      const i = window.__TAURI_INTERNALS__;
      if (i && i.invoke) i.invoke("plugin:event|emit", { event: name, payload }).catch(() => {});
    } catch (e) {}
  };
  const text = (el) => (el && (el.textContent || "").trim()) || "";
  const video = () => document.querySelector("video");

  // ---------- sound levels, so the lamp can follow the real beat ----------
  // YouTube Music plays through a same-origin media stream, so its sound can be measured here.
  // If that ever turns out not to be true the sound would go silent, so the tap checks itself and backs out.
  let ctx = null, analyser = null, bins = null, tapped = null, silentSince = 0;
  const NO_TAP = "lamp.noTap";
  function tap(v) {
    try { if (localStorage.getItem(NO_TAP) === "1") return; } catch (e) {}
    if (!v || tapped === v) return;
    try {
      ctx = ctx || new (window.AudioContext || window.webkitAudioContext)();
      const src = ctx.createMediaElementSource(v);
      analyser = ctx.createAnalyser(); analyser.fftSize = 1024; analyser.smoothingTimeConstant = 0.72;
      src.connect(analyser); analyser.connect(ctx.destination);
      bins = new Uint8Array(analyser.frequencyBinCount);
      tapped = v; silentSince = 0;
    } catch (e) { tapped = v; analyser = null; }
  }
  setInterval(() => {
    const v = video();
    if (v && tapped !== v && !v.paused) tap(v);
    if (ctx && ctx.state === "suspended" && v && !v.paused) ctx.resume().catch(() => {});
    if (!analyser || !v || v.paused || v.muted || v.volume === 0) { silentSince = 0; return; }
    analyser.getByteFrequencyData(bins);
    let sum = 0; for (let i = 0; i < 192; i++) sum += bins[i];
    // six seconds of pure silence while a song is playing: the tap has muted the sound, so undo it for good
    if (sum === 0) { if (!silentSince) silentSince = Date.now(); else if (Date.now() - silentSince > 6000) { try { localStorage.setItem(NO_TAP, "1"); } catch (e) {} location.reload(); } }
    else silentSince = 0;
    emit("ytm-levels", Array.from(bins.subarray(0, 192)));
  }, 50);

  // ---------- what is playing, and what comes next ----------
  let artKey = "", artData = "";
  async function loadArt(url, key) {
    try {
      const r = await fetch(url, { mode: "cors" });
      const b = await r.blob();
      if (b.size > 3000000) return;
      const fr = new FileReader();
      fr.onload = () => { if (artKey === key) artData = String(fr.result || ""); };
      fr.readAsDataURL(b);
    } catch (e) {}
  }
  function queueNow() {
    const out = [];
    try {
      const items = [...document.querySelectorAll("ytmusic-player-queue ytmusic-player-queue-item")];
      let at = items.findIndex((el) => el.hasAttribute("selected"));
      if (at < 0) at = items.findIndex((el) => /playing|paused|loading/.test(el.getAttribute("play-button-state") || ""));
      for (let i = at + 1; i < items.length && out.length < 12; i++) {
        const title = text(items[i].querySelector(".song-title")), artist = text(items[i].querySelector(".byline"));
        if (title) out.push({ title: title.slice(0, 120), artist: artist.slice(0, 120) });
      }
    } catch (e) {}
    return out;
  }
  setInterval(() => {
    const v = video(), md = navigator.mediaSession && navigator.mediaSession.metadata;
    let title = (md && md.title) || text(document.querySelector("ytmusic-player-bar .title"));
    let artist = (md && md.artist) || text(document.querySelector("ytmusic-player-bar .byline")).split("\u2022")[0].trim();
    if (!title) { emit("ytm-state", { ready: true, signedIn: !document.querySelector('a[href*="ServiceLogin"]') }); return; }
    const key = title + "|" + artist;
    let art = "";
    try { const a = (md && md.artwork) || []; if (a.length) art = a[a.length - 1].src || ""; } catch (e) {}
    if (!art) { const img = document.querySelector("ytmusic-player-bar img.image, #song-image img"); art = (img && img.src) || ""; }
    if (key !== artKey) { artKey = key; artData = ""; if (/^https:/.test(art)) loadArt(art, key); }
    emit("ytm-state", {
      ready: true, title: String(title).slice(0, 160), artist: String(artist).slice(0, 160),
      pos: v ? v.currentTime || 0 : 0, dur: v && isFinite(v.duration) ? v.duration : 0, playing: !!(v && !v.paused),
      art: artData, artUrl: /^https:/.test(art) ? art : "", next: queueNow(), levels: !!analyser,
    });
  }, 700);

  // ---------- lamp's buttons ----------
  function click(sel) { const el = document.querySelector(sel); if (el) { el.click(); return true; } return false; }
  function onCmd(c) {
    const v = video(); if (!c) return;
    if (c.cmd === "play") { if (v) v.play().catch(() => click("#play-pause-button")); else click("#play-pause-button"); }
    else if (c.cmd === "pause") { if (v) v.pause(); }
    else if (c.cmd === "next") click("ytmusic-player-bar .next-button");
    else if (c.cmd === "prev") click("ytmusic-player-bar .previous-button");
    else if (c.cmd === "seek" && v && isFinite(+c.value)) v.currentTime = Math.max(0, +c.value);
    else if (c.cmd === "volume" && v && isFinite(+c.value)) v.volume = Math.max(0, Math.min(1, +c.value));
  }
  window.__lampCmd = onCmd; // lamp's app calls this directly; the event listener below is a second route
  let wired = false;
  const wire = setInterval(() => {
    const t = T(); if (wired || !t || !t.event) return;
    wired = true; clearInterval(wire);
    t.event.listen("ytm-cmd", (e) => onCmd(e && e.payload)).catch(() => { wired = false; });
  }, 300);
})();
