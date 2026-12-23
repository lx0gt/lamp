// Runs inside the YouTube Music window, before the page's own scripts.
// It reports what is playing to the lamp window and carries out lamp's button presses.
// It tells lamp the song, the queue and the sound levels, and asks YouTube Music (as you, inside this window) for
// your search results, liked songs and playlists. Your sign-in never leaves this window and is never sent to lamp.
(() => {
  if (window.top !== window) return;
  if (location.hostname !== "music.youtube.com") return;
  if (window.__lampBridge) return;
  window.__lampBridge = true;

  // YouTube Music asks "Leave site?" when a song is playing and the page is about to change. Inside lamp that
  // question only gets in the way of picking the next song, so it is never asked. This runs before the page's own
  // scripts, so it is first in line.
  window.addEventListener("beforeunload", (e) => { e.stopImmediatePropagation(); }, true);

  // If lamp ever opens a second YouTube Music page, the older one goes quiet for good.
  let retired = false; const born = Date.now() + Math.random();
  try {
    const bc = new BroadcastChannel("lamp-ytm");
    bc.onmessage = (e) => {
      const d = e.data || {};
      if (d.hello && d.hello !== born) {
        if (d.at > bornAt) { retired = true; try { document.querySelectorAll("video, audio").forEach((m) => m.pause()); } catch (x) {} }
        else bc.postMessage({ hello: born, at: bornAt });
      }
    };
    var bornAt = Date.now(); bc.postMessage({ hello: born, at: bornAt });
  } catch (e) {}
  const T = () => window.__TAURI__ || null;
  const emit = (name, payload) => {
    if (retired) return;
    try {
      const t = T();
      if (t && t.event) { t.event.emit(name, payload).catch(() => {}); return; }
      const i = window.__TAURI_INTERNALS__;
      if (i && i.invoke) i.invoke("plugin:event|emit", { event: name, payload }).catch(() => {});
    } catch (e) {}
  };
  const text = (el) => (el && (el.textContent || "").trim()) || "";
  // the player that is really making the sound: if the page ever holds more than one, the one that is playing wins,
  // so lamp never reads the clock of a finished song while the next one plays
  const video = () => {
    const all = document.querySelectorAll("video");
    if (all.length < 2) return all[0] || null;
    for (const m of all) if (!m.paused && !m.ended && m.readyState >= 2) return m;
    return document.querySelector("#movie_player video") || all[0];
  };

  // ---------- sound levels, so the lamp can follow the real beat ----------
  // YouTube Music plays through a same-origin media stream, so its sound can be measured here.
  // If that ever turns out not to be true the sound would go silent, so the tap checks itself and backs out.
  const WANT = "lamp.wantPlay"; // set just before this page reloads to start a song, so it can make sure the song really starts
  let ctx = null, analyser = null, bins = null, tapped = null, silentSince = 0, fx = null, taps = 0, mixNow = [0, 0, 0, 0];
  const lim = (x, a, b) => Math.max(a, Math.min(b, isFinite(+x) ? +x : 0));
  function setMix(m) {
    mixNow = [lim(m[0], -14, 18), lim(m[1], -12, 12), lim(m[2], -12, 12), lim(m[3], -1, 1)];
    if (!fx || !ctx) return; const t = ctx.currentTime;
    try { fx.lo.gain.setTargetAtTime(mixNow[0], t, 0.04); fx.mid.gain.setTargetAtTime(mixNow[1], t, 0.04); fx.hi.gain.setTargetAtTime(mixNow[2], t, 0.04); if (fx.pan) fx.pan.pan.setTargetAtTime(mixNow[3], t, 0.04); } catch (e) {}
  }
  const NO_TAP = "lamp.noTap2";
  let lastErr = "", noTap = false, spAt = 0; const keep = [];
  const note = (where, e) => { lastErr = (where + ": " + String((e && (e.name || e.message)) || e)).slice(0, 120); };
  // after trouble with the sound path, songs play the plain way for ten minutes, then the lights get another try
  try { noTap = Date.now() - (+localStorage.getItem(NO_TAP) || 0) < 600000; } catch (e) {}
  function tap(v) {
    if (noTap || !v || tapped === v) return;
    // Once a song's sound is routed through here it cannot be un-routed, so only do it when the sound engine is
    // really running. Until then the song simply plays the normal way.
    try { ctx = ctx || new (window.AudioContext || window.webkitAudioContext)(); } catch (e) { note("ctx", e); return; }
    if (ctx.state !== "running") { ctx.resume().catch(() => {}); return; }
    let src = null;
    try { src = ctx.createMediaElementSource(v); } catch (e) { note("tap", e); tapped = v; return; }
    try {
      analyser = ctx.createAnalyser(); analyser.fftSize = 1024; analyser.smoothingTimeConstant = 0.55;
      // lamp's mixer: bass, voice and treble, then left/right
      const lo = ctx.createBiquadFilter(); lo.type = "lowshelf"; lo.frequency.value = 130;
      const mid = ctx.createBiquadFilter(); mid.type = "peaking"; mid.frequency.value = 2200; mid.Q.value = 0.9;
      const hi = ctx.createBiquadFilter(); hi.type = "highshelf"; hi.frequency.value = 7500;
      const pan = ctx.createStereoPanner ? ctx.createStereoPanner() : null;
      // The sound arrives already turned down by the volume setting. It is turned back up before it is measured and
      // down again after, so the lights follow the music the same at any volume, and what you hear is unchanged.
      const pre = ctx.createGain(), post = ctx.createGain();
      const level = () => { const g = Math.max(0.02, Math.min(1, v.volume || 0)); pre.gain.value = 1 / g; post.gain.value = g; };
      level(); v.addEventListener("volumechange", level);
      src.connect(pre); pre.connect(lo); lo.connect(mid); mid.connect(hi);
      if (pan) { hi.connect(pan); pan.connect(analyser); } else hi.connect(analyser);
      analyser.connect(post); post.connect(ctx.destination);
      fx = { lo, mid, hi, pan }; taps++; setMix(mixNow);
      bins = new Uint8Array(analyser.frequencyBinCount);
      tapped = v; silentSince = 0;
      // The window is hidden, and a hidden page's timers only tick about once a second, far too slow for a beat.
      // This node is driven by the sound itself, so the levels keep flowing at full speed.
      try {
        const sp = ctx.createScriptProcessor(512, 1, 1), hush = ctx.createGain(); hush.gain.value = 0;
        analyser.connect(sp); sp.connect(hush); hush.connect(ctx.destination);
        // A second, unsmoothed meter just for the kick: the moment the low end jumps, lamp is told "beat", with how
        // long the sound takes to reach the speakers, so the light lands with the bass you hear and not before it.
        const kick = ctx.createAnalyser(); kick.fftSize = 512; kick.smoothingTimeConstant = 0; analyser.connect(kick);
        const kb = new Uint8Array(kick.frequencyBinCount); let prevE = 0, avgE = 0, beatAt = 0;
        sp.onaudioprocess = () => {
          const now = Date.now(); if (!analyser || !bins) return;
          kick.getByteFrequencyData(kb);
          const e = (kb[0] + kb[1] * 1.2 + kb[2]) / 3.2, rise = e - prevE; prevE = e; avgE += (e - avgE) * 0.06;
          const beat = rise > 14 && e > 96 && e > avgE * 1.1 && now - beatAt > 170;
          if (beat) beatAt = now;
          if (!beat && now - spAt < 30) return;
          spAt = now; analyser.getByteFrequencyData(bins);
          const lat = Math.round(((ctx.outputLatency || 0) + (ctx.baseLatency || 0)) * 1000);
          emit("ytm-levels", { l: Array.from(bins.subarray(0, 192)), b: beat ? 1 : 0, lat });
        };
        keep.push(sp, hush, kick);
      } catch (e) { note("levels", e); }
    } catch (e) {
      // whatever went wrong, never leave the song silent: send its sound straight to the speakers
      note("chain", e); tapped = v; analyser = null; fx = null;
      try { src.disconnect(); src.connect(ctx.destination); } catch (e2) {}
    }
  }
  setInterval(() => {
    const v = video();
    if (v && tapped !== v && !v.paused) tap(v);
    if (ctx && ctx.state === "suspended" && v && !v.paused) ctx.resume().catch(() => {});
    if (!analyser || !v || v.paused || v.muted || v.volume === 0) { silentSince = 0; return; }
    analyser.getByteFrequencyData(bins);
    let sum = 0; for (let i = 0; i < 192; i++) sum += bins[i];
    // six seconds of pure silence while a song is playing: the tap has muted the sound, so undo it for good
    if (sum === 0) { if (!silentSince) silentSince = Date.now(); else if (Date.now() - silentSince > 6000) { plainAgain("silent"); } }
    else silentSince = 0;
    if (Date.now() - spAt > 300) emit("ytm-levels", Array.from(bins.subarray(0, 192)));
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
  const cfg = (k) => { try { const y = window.ytcfg; return y && y.get ? y.get(k) : y && y.data_ ? y.data_[k] : undefined; } catch (e) { return undefined; } };
  function signedIn() {
    const v = cfg("LOGGED_IN"); if (typeof v === "boolean") return v;
    if (document.querySelector('a[href*="ServiceLogin"], a.sign-in-link')) return false;
    return null; // not known yet
  }
  const runs = (x) => (x && x.runs ? x.runs.map((r) => r.text).join("") : (x && x.simpleText) || "");
  const big = (u) => (typeof u === "string" ? u.replace(/=w\d+-h\d+[^?&]*$/, "=w300-h300-l90-rj") : "");
  function thumbOf(t) {
    try { const a = t && (t.musicThumbnailRenderer ? t.musicThumbnailRenderer.thumbnail.thumbnails : t.thumbnails); return a && a.length ? big(a[a.length - 1].url) : ""; } catch (e) { return ""; }
  }
  // volume goes through YouTube Music's own player, so it sticks from song to song
  const player = () => { const p = document.getElementById("movie_player"); return p && typeof p.setVolume === "function" ? p : null; };
  function volumeNow() {
    const p = player(), v = video();
    try { if (p && typeof p.getVolume === "function") { const n = +p.getVolume(); if (isFinite(n)) return Math.round(n); } } catch (e) {}
    return v ? Math.round(v.volume * 100) : null;
  }
  function setVolume(x) {
    const n = Math.round(x * 100), p = player(), v = video();
    try { const sl = document.querySelector("ytmusic-player-bar #volume-slider"); if (sl && "value" in sl) { sl.value = n; sl.dispatchEvent(new Event("change", { bubbles: true })); } } catch (e) { note("slider", e); }
    try { if (p) { p.setVolume(n); if (n > 0 && typeof p.unMute === "function") p.unMute(); } else if (v) v.volume = x; } catch (e) { note("volume", e); if (v) v.volume = x; }
  }
  function likedNow() {
    const el = document.querySelector("ytmusic-player-bar ytmusic-like-button-renderer"); if (!el) return null;
    const st = el.getAttribute("like-status") || (el.data && el.data.likeStatus) || ""; return st ? st === "LIKE" : null;
  }
  function repeatNow() { const el = document.querySelector("ytmusic-player-bar"); return (el && (el.getAttribute("repeat-mode") || el.getAttribute("repeat-mode_"))) || ""; }
  function queueEls() { return [...document.querySelectorAll("ytmusic-player-queue ytmusic-player-queue-item")].filter((el) => !el.closest("#counterpart-renderer")); }
  let qFrom = 0;
  function queueNow() {
    const out = { list: [], sel: -1 };
    try {
      const items = queueEls();
      let at = items.findIndex((el) => el.hasAttribute("selected"));
      if (at < 0) at = items.findIndex((el) => /playing|paused|loading/.test(el.getAttribute("play-button-state") || ""));
      if (at < 0) return out;
      // a steady window, so lamp's covers slide along instead of being rebuilt on every song
      const from = at < 30 ? 0 : Math.floor((at - 10) / 20) * 20, to = Math.min(items.length, from + 50);
      for (let i = from; i < to; i++) {
        const el = items[i], d = el.data || {};
        const title = text(el.querySelector(".song-title")) || runs(d.title), artist = text(el.querySelector(".byline")) || runs(d.shortBylineText);
        let thumb = thumbOf(d.thumbnail);
        if (!thumb) { const img = el.querySelector("img"); thumb = big((img && img.src) || ""); }
        out.list.push({ title: (title || "song").slice(0, 120), artist: artist.slice(0, 120), thumb: /^https:/.test(thumb) ? thumb : "", id: typeof d.videoId === "string" ? d.videoId : "" });
      }
      out.sel = at - from; qFrom = from;
    } catch (e) {}
    return out;
  }
  let wantTried = 0, blocked = false, lastPush = 0, badSince = 0, stallSince = 0, lastCT = -1;
  function currentId() { try { const p = player(), d = p && p.getVideoData && p.getVideoData(); return (d && d.video_id) || new URLSearchParams(location.search).get("v") || ""; } catch (e) { return ""; } }
  // the sound path broke (for example the PC's sound device changed when a game closed): start the same song again,
  // played the plain way, so there is sound whatever happened
  function plainAgain(why) {
    note("sound", why);
    try { localStorage.setItem(NO_TAP, String(Date.now())); sessionStorage.setItem(WANT, String(Date.now())); } catch (e) {}
    const id = currentId();
    if (/^[\w-]{6,20}$/.test(id)) playId(id, new URLSearchParams(location.search).get("list") || ""); else location.reload();
  }
  function soundWatch(v) {
    if (!ctx || !tapped || !v || tapped !== v || v.paused) { badSince = 0; stallSince = 0; lastCT = -1; return; }
    const now = Date.now();
    if (ctx.state !== "running") { if (!badSince) badSince = now; ctx.resume().catch(() => {}); if (now - badSince > 5000) { plainAgain("engine " + ctx.state); return; } } else badSince = 0;
    if (v.readyState >= 3 && !v.seeking && Math.abs(v.currentTime - lastCT) < 0.01) { if (!stallSince) stallSince = now; else if (now - stallSince > 9000) { plainAgain("stuck"); return; } } else stallSince = 0;
    lastCT = v.currentTime;
  }
  // A hidden page's timers slow right down, to once a minute after a while without sound. The song's own events are
  // not timers, so they keep lamp up to date the moment anything changes.
  function hook(v) {
    if (!v || v.__lamp) return; v.__lamp = true;
    ["play", "pause", "playing", "seeked", "ended", "loadedmetadata", "volumechange", "waiting", "stalled"].forEach((n) => v.addEventListener(n, () => pushState()));
    v.addEventListener("timeupdate", () => { if (Date.now() - lastPush > 600) pushState(); });
    v.addEventListener("ended", () => endWatch(v));
  }
  function diag(v) {
    return { ctx: ctx ? ctx.state : "none", taps, noTap, paused: v ? v.paused : null, muted: v ? v.muted : null, vol: v ? Math.round(v.volume * 100) : null,
      pvol: volumeNow(), rs: v ? v.readyState : null, err: lastErr, path: (location.pathname + location.search).slice(0, 60), vis: document.visibilityState, blocked };
  }
  function startWatch(v) {
    // after lamp asked for a song: if the page loaded but the song sits paused, press play; if the browser refuses, tell lamp
    let want = 0; try { want = +sessionStorage.getItem(WANT) || 0; } catch (e) {}
    if (!want) return;
    if (Date.now() - want > 45000 || (v && !v.paused && v.currentTime > 0.3)) { try { sessionStorage.removeItem(WANT); } catch (e) {} blocked = false; wantTried = 0; return; }
    if (!v || !v.paused || v.readyState < 2 || Date.now() - want < 2500 || Date.now() - wantTried < 2500) return;
    wantTried = Date.now();
    v.play().then(() => { blocked = false; }).catch((e) => { note("start", e); if (e && e.name === "NotAllowedError") blocked = true; else click("#play-pause-button"); });
  }
  // Only the song on screen may make sound. Anything else still playing (a player the page swapped out, the song
  // from before) is stopped, so you never hear one song while lamp shows another.
  function onlyOne(v) {
    try {
      document.querySelectorAll("video, audio").forEach((m) => { if (m !== v && !m.paused) { m.pause(); note("stopped", "extra player"); } });
      if (tapped && tapped !== v && !tapped.isConnected && !tapped.paused) { tapped.pause(); note("stopped", "old player"); }
    } catch (e) {}
  }
  function pushState() {
    if (retired) return;
    lastPush = Date.now();
    const v = video(), md = navigator.mediaSession && navigator.mediaSession.metadata;
    onlyOne(v);
    hook(v);
    try { startWatch(v); soundWatch(v); } catch (e) { note("watch", e); }
    let title = (md && md.title) || text(document.querySelector("ytmusic-player-bar .title"));
    let artist = (md && md.artist) || text(document.querySelector("ytmusic-player-bar .byline")).split("\u2022")[0].trim();
    if (!title) { emit("ytm-state", { ready: true, signedIn: signedIn(), diag: diag(v) }); return; }
    const key = title + "|" + artist;
    let art = "";
    try { const a = (md && md.artwork) || []; if (a.length) art = a[a.length - 1].src || ""; } catch (e) {}
    if (!art) { const img = document.querySelector("ytmusic-player-bar img.image, #song-image img"); art = (img && img.src) || ""; }
    const q = queueNow();
    hear(currentId());
    if (key !== artKey) { artKey = key; artData = ""; if (/^https:/.test(art)) loadArt(art, key); }
    emit("ytm-state", {
      ready: true, title: String(title).slice(0, 160), artist: String(artist).slice(0, 160),
      pos: v ? v.currentTime || 0 : 0, dur: v && isFinite(v.duration) ? v.duration : 0, playing: !!(v && !v.paused),
      art: artData, artUrl: /^https:/.test(art) ? big(art) : "", queue: q.list, sel: q.sel, levels: !!analyser, signedIn: signedIn(), liked: likedNow(), repeat: repeatNow(), tapped: taps, diag: diag(v), artistId: artistNow(), vid: currentId(), mv: videoNow(),
    });
  }
  setInterval(() => { if (Date.now() - lastPush > 600) pushState(); }, 700);
  // The next song can arrive on a brand-new player that nothing is listening to yet, and this hidden page's timers
  // run as slowly as once a minute. So listen at the top of the page, where every player's events pass through:
  // the moment any song starts, ends or changes, lamp hears about it, with a few follow-ups while the title catches up.
  let nudgeT = [];
  const nudge = () => { nudgeT.forEach(clearTimeout); nudgeT = [0, 250, 900, 2200, 4500].map((ms) => setTimeout(() => { try { pushState(); } catch (e) {} }, ms)); };
  ["play", "playing", "pause", "ended", "loadedmetadata", "durationchange", "emptied", "seeked"].forEach((n) => document.addEventListener(n, (e) => {
    const t = e.target; if (!t || (t.tagName !== "VIDEO" && t.tagName !== "AUDIO")) return;
    if (n === "playing" || n === "pause" || n === "seeked") { try { pushState(); } catch (x) {} } else nudge();
  }, true));
  document.addEventListener("timeupdate", (e) => { const t = e.target; if (t && t.tagName === "VIDEO" && Date.now() - lastPush > 600) { try { pushState(); } catch (x) {} } }, true);
  ["yt-navigate-finish", "yt-page-data-updated"].forEach((n) => document.addEventListener(n, nudge));
  // the player also says so itself when it moves to another song
  let apiHooked = null;
  setInterval(() => { try { const p = player(); if (p && p !== apiHooked && p.addEventListener) { apiHooked = p; p.addEventListener("onStateChange", nudge); p.addEventListener("onVideoDataChange", nudge); } } catch (e) {} }, 3000);

  // ---------- your library: search, liked songs, playlists ----------
  // Asked the same way the YouTube Music page asks its own server, from inside this signed-in window.
  async function authHeader() {
    const m = /(?:^|;\s*)(?:SAPISID|__Secure-3PAPISID)=([^;]+)/.exec(document.cookie); if (!m) return "";
    const ts = Math.floor(Date.now() / 1000);
    const h = await crypto.subtle.digest("SHA-1", new TextEncoder().encode(ts + " " + m[1] + " " + location.origin));
    return "SAPISIDHASH " + ts + "_" + [...new Uint8Array(h)].map((b) => b.toString(16).padStart(2, "0")).join("");
  }
  async function api(endpoint, body) {
    const context = cfg("INNERTUBE_CONTEXT"); if (!context) throw new Error("YouTube Music is still loading");
    const headers = { "Content-Type": "application/json", "X-Origin": location.origin, "X-Goog-AuthUser": String(cfg("SESSION_INDEX") || 0) };
    const a = await authHeader(); if (a) headers.Authorization = a;
    const vd = cfg("VISITOR_DATA"); if (vd) headers["X-Goog-Visitor-Id"] = vd;
    const r = await fetch("/youtubei/v1/" + endpoint + (endpoint.includes("?") ? "&" : "?") + "prettyPrint=false", { method: "POST", credentials: "include", headers, body: JSON.stringify(Object.assign({ context }, body)) });
    if (!r.ok) throw new Error("YouTube Music answered " + r.status);
    return r.json();
  }
  function collect(node, out, depth) {
    if (!node || typeof node !== "object" || out.length >= 150 || depth > 40) return;
    if (Array.isArray(node)) { for (const n of node) collect(n, out, depth + 1); return; }
    // the big "top result" card at the head of a search is very often the exact song that was asked for
    const card = node.musicCardShelfRenderer;
    if (card) {
      try {
        const tr = (card.title && card.title.runs) || [], nav = (tr[0] && tr[0].navigationEndpoint) || card.onTap || {};
        const w = nav.watchEndpoint || (card.onTap && card.onTap.watchEndpoint) || null, b = nav.browseEndpoint || (card.onTap && card.onTap.browseEndpoint) || null;
        const title = runs(card.title), id = (w && w.videoId) || "", browse = (b && b.browseId) || "";
        if (title && (id || browse)) out.push({ title: title.slice(0, 140), sub: runs(card.subtitle).slice(0, 140), thumb: thumbOf(card.thumbnail), id, browse: id ? "" : browse, list: (w && w.playlistId) || "", card: true });
      } catch (e) {}
      collect(card.contents, out, depth + 1);
      return;
    }
    const r = node.musicResponsiveListItemRenderer;
    if (r) {
      try {
        const cols = r.flexColumns || [], col = (i) => cols[i] && cols[i].musicResponsiveListItemFlexColumnRenderer && cols[i].musicResponsiveListItemFlexColumnRenderer.text;
        const c0 = col(0);
        let id = (r.playlistItemData && r.playlistItemData.videoId) || "", inList = "";
        if (c0 && c0.runs) for (const run of c0.runs) { const w = run.navigationEndpoint && run.navigationEndpoint.watchEndpoint; if (w && w.videoId) { if (!id) id = w.videoId; if (w.playlistId) inList = w.playlistId; break; } }
        const nav = r.navigationEndpoint || {}, browse = (nav.browseEndpoint && nav.browseEndpoint.browseId) || "";
        const title = runs(c0);
        if (title && (id || browse)) out.push({ title: title.slice(0, 140), sub: runs(col(1)).slice(0, 140), thumb: thumbOf(r.thumbnail), id, browse: id ? "" : browse, list: inList });
      } catch (e) {}
      return;
    }
    const t = node.musicTwoRowItemRenderer;
    if (t) {
      try {
        const nav = t.navigationEndpoint || {}, w = nav.watchEndpoint || {}, browse = (nav.browseEndpoint && nav.browseEndpoint.browseId) || "";
        const title = runs(t.title);
        if (title && (w.videoId || browse)) out.push({ title: title.slice(0, 140), sub: runs(t.subtitle).slice(0, 140), thumb: thumbOf(t.thumbnailRenderer), id: w.videoId || "", browse: w.videoId ? "" : browse, list: w.playlistId || "" });
      } catch (e) {}
      return;
    }
    for (const k in node) collect(node[k], out, depth + 1);
  }
  // the mood buttons from YouTube Music's home page: Podcasts, Energize, Workout, Relax and the rest
  function chips(node, out, depth) {
    if (!node || typeof node !== "object" || out.length >= 24 || depth > 40) return;
    if (Array.isArray(node)) { for (const n of node) chips(n, out, depth + 1); return; }
    const c = node.chipCloudChipRenderer;
    if (c) {
      try {
        const b = c.navigationEndpoint && c.navigationEndpoint.browseEndpoint, title = runs(c.text);
        if (b && b.browseId && title && !out.some((x) => x.title === title)) out.push({ title: title.slice(0, 40), browse: b.browseId, params: typeof b.params === "string" ? b.params : "" });
      } catch (e) {}
      return;
    }
    if (node.musicResponsiveListItemRenderer || node.musicTwoRowItemRenderer) return;
    for (const k in node) chips(node[k], out, depth + 1);
  }
  // the home page as YouTube Music lays it out: rows of things to play, each with its own heading
  function shelves(node, out, depth) {
    if (!node || typeof node !== "object" || out.length >= 14 || depth > 40) return;
    if (Array.isArray(node)) { for (const n of node) shelves(n, out, depth + 1); return; }
    const c = node.musicCarouselShelfRenderer || node.musicShelfRenderer || node.musicImmersiveCarouselShelfRenderer;
    if (c) {
      try {
        const h = c.header && (c.header.musicCarouselShelfBasicHeaderRenderer || c.header.musicImmersiveCarouselShelfBasicHeaderRenderer);
        const title = runs(h ? h.title : c.title), items = [];
        collect(c.contents, items, 0);
        if (items.length) out.push({ title: (title || "").slice(0, 80), sub: h ? runs(h.strapline).slice(0, 80) : "", items: items.slice(0, 24), kind: node.musicShelfRenderer ? "list" : "row" });
      } catch (e) {}
      return;
    }
    for (const k in node) shelves(node[k], out, depth + 1);
  }
  async function home(req, params) {
    try {
      const body = { browseId: "FEmusic_home" }; if (params) body.params = params;
      const res = await api("browse", body), cs = [], sh = [];
      chips(res, cs, 0); shelves(res, sh, 0);
      emit("ytm-home", { req, chips: cs, shelves: sh });
      // home goes on below what first arrives: fetch the rest of its rows and add them underneath
      try {
        let r = res, seen = sh.length;
        for (let page = 0; page < 6 && seen < 40; page++) {
          const tok = moreToken(r, 0); if (!tok || tok.length < 10 || tok.length > 4000) break;
          r = await more("browse", tok);
          const extra = []; shelves(r, extra, 0); if (!extra.length) break;
          seen += extra.length; emit("ytm-home", { req, shelves: extra, append: true });
        }
      } catch (e) {}
    } catch (e) { emit("ytm-home", { req, chips: [], shelves: [], error: String((e && e.message) || e).slice(0, 140) }); }
  }
  // an artist's page: picture, a few words about them, shuffle and mix, top songs, albums and the rest
  function watchOf(btn) { try { const w = btn.buttonRenderer.navigationEndpoint; const e = w.watchEndpoint || w.watchPlaylistEndpoint || {}; return { id: e.videoId || "", list: e.playlistId || "" }; } catch (e) { return { id: "", list: "" }; } }
  function findKey(node, key, depth) {
    if (!node || typeof node !== "object" || depth > 12) return null;
    if (node[key]) return node[key];
    if (Array.isArray(node)) { for (const n of node) { const r = findKey(n, key, depth + 1); if (r) return r; } return null; }
    for (const k in node) { const r = findKey(node[k], key, depth + 1); if (r) return r; }
    return null;
  }
  async function artist(req, id) {
    try {
      const res = await api("browse", { browseId: id }), sh = [];
      const h = findKey(res.header, "musicImmersiveHeaderRenderer", 0) || findKey(res.header, "musicVisualHeaderRenderer", 0) || findKey(res.header, "musicHeaderRenderer", 0) || {};
      shelves(res, sh, 0);
      emit("ytm-page", { req, kind: "artist", name: runs(h.title).slice(0, 120), sub: runs(h.monthlyListenerCount || h.subtitle).slice(0, 120), about: runs(h.description).slice(0, 900),
        image: thumbOf(h.thumbnail || h.foregroundThumbnail).replace(/=w\d+-h\d+[^?&]*$/, "=w1200-h600-p-l90-rj"), shuffle: watchOf(h.playButton), radio: watchOf(h.startRadioButton), shelves: sh });
    } catch (e) { emit("ytm-page", { req, kind: "artist", shelves: [], error: String((e && e.message) || e).slice(0, 140) }); }
  }
  // songs that go with a song: the mix YouTube Music would play after it
  function panel(node, out, depth) {
    if (!node || typeof node !== "object" || out.length >= 40 || depth > 40) return;
    if (Array.isArray(node)) { for (const n of node) panel(n, out, depth + 1); return; }
    const r = node.playlistPanelVideoRenderer;
    if (r) { try { if (r.videoId) out.push({ title: runs(r.title).slice(0, 140), sub: runs(r.longBylineText || r.shortBylineText).slice(0, 140), thumb: thumbOf(r.thumbnail), id: r.videoId, browse: "", list: "" }); } catch (e) {} return; }
    for (const k in node) panel(node[k], out, depth + 1);
  }
  async function related(req, id) {
    try {
      const res = await api("next", { videoId: id, playlistId: "RDAMVM" + id, isAudioOnly: true, enablePersistentPlaylistPanel: true }), out = [];
      panel(res, out, 0);
      const rest = out.filter((x) => x.id !== id);
      emit("ytm-page", { req, kind: "related", list: "RDAMVM" + id, shelves: rest.length ? [{ title: "", sub: "", items: rest, kind: "list" }] : [] });
    } catch (e) { emit("ytm-page", { req, kind: "related", shelves: [], error: String((e && e.message) || e).slice(0, 140) }); }
  }
  // does this song have a music video? If it is one, that's it; if it's the album version, YouTube Music often
  // keeps the video version right beside it in the queue.
  function videoNow() {
    try {
      const ok = (x) => /^[\w-]{6,20}$/.test(x || ""), now = currentId();
      if (!ok(now)) return "";
      // only ever answer for the song that is playing right now: anything left over from the last song is ignored
      const p = player(), r = p && p.getPlayerResponse && p.getPlayerResponse(), vd = (r && r.videoDetails) || {}, t = String(vd.musicVideoType || "");
      if (vd.videoId === now && t && !/ATV/.test(t)) return now;
      for (const wrap of document.querySelectorAll("ytmusic-player-queue ytmusic-playlist-panel-video-wrapper-renderer")) {
        const d = wrap.data; if (!d) continue;
        const a = d.primaryRenderer && d.primaryRenderer.playlistPanelVideoRenderer;
        const c = d.counterpart && d.counterpart[0] && d.counterpart[0].counterpartRenderer && d.counterpart[0].counterpartRenderer.playlistPanelVideoRenderer;
        if (!a || !c) continue;
        if (a.videoId === now) return ok(c.videoId) ? c.videoId : "";
        if (c.videoId === now) return vd.videoId === now && /ATV/.test(t) && ok(a.videoId) ? a.videoId : "";
      }
      return "";
    } catch (e) { return ""; }
  }
  function artistNow() {
    try { for (const a of document.querySelectorAll("ytmusic-player-bar .byline a")) { const m = /channel\/([\w-]{10,40})/.exec(a.getAttribute("href") || ""); if (m) return m[1]; } } catch (e) {}
    return "";
  }
  async function moods(req) {
    try { const out = []; chips(await api("browse", { browseId: "FEmusic_home" }), out, 0); emit("ytm-chips", { req, chips: out }); }
    catch (e) { emit("ytm-chips", { req, chips: [], error: String((e && e.message) || e).slice(0, 120) }); }
  }
  function moreToken(node, depth) {
    if (!node || typeof node !== "object" || depth > 40) return "";
    if (node.nextContinuationData && node.nextContinuationData.continuation) return node.nextContinuationData.continuation;
    if (node.continuationCommand && node.continuationCommand.token) return node.continuationCommand.token;
    if (node.musicResponsiveListItemRenderer || node.musicTwoRowItemRenderer) return "";
    if (Array.isArray(node)) { for (let i = node.length - 1; i >= 0; i--) { const t = moreToken(node[i], depth + 1); if (t) return t; } return ""; }
    for (const k in node) { const t = moreToken(node[k], depth + 1); if (t) return t; }
    return "";
  }
  let listReq = 0;
  // the next page of anything: asked the way the site asks now, and the older way if that comes back empty
  async function more(endpoint, tok) {
    let res = null;
    try { res = await api(endpoint, { continuation: tok }); } catch (e) { res = null; }
    const any = (r) => { const o = []; try { collect(r, o, 0); if (!o.length) shelves(r, o, 0); } catch (e) {} return o.length > 0; };
    if (!res || !any(res)) res = await api(endpoint + "?ctoken=" + encodeURIComponent(tok) + "&continuation=" + encodeURIComponent(tok) + "&type=next", { continuation: tok });
    return res;
  }
  async function listFor(req, endpoint, body, list) {
    listReq = req;
    try {
      let res = await api(endpoint, body), out = []; collect(res, out, 0);
      emit("ytm-list", { req, items: out, list: list || "" });
      // a long playlist comes in pages: fetch a few more and add them to the end
      let total = out.length;
      try {
        // every page of it, however long: all your liked songs, the whole playlist, all your albums
        for (let page = 0; page < 40 && out.length && total < 3000 && listReq === req; page++) {
          const tok = moreToken(res, 0); if (!tok || tok.length < 10 || tok.length > 4000) break;
          res = await more(endpoint, tok);
          out = []; collect(res, out, 0); if (!out.length) break;
          total += out.length; emit("ytm-list", { req, items: out, list: list || "", append: true });
        }
      } catch (e) {} // the first page is already showing: a failed later page just ends the list there
    } catch (e) { if (listReq === req) emit("ytm-list", { req, error: String((e && e.message) || e).slice(0, 160) }); }
  }
  // search: the real songs come first (the studio version by the artist), then everything else YouTube Music found,
  // so a live upload or a slowed-down copy never sits above the song itself
  // ---------- putting the song that was asked for first ----------
  // Every word typed counts: in the song's name most, in the artist or album next. A live take, a slowed or sped-up
  // edit, a cover, a remix or a karaoke track drops down unless that word was typed. Ties keep YouTube Music's order.
  const VARIANT = ["live", "slowed", "reverb", "reverbed", "sped", "nightcore", "remix", "cover", "karaoke", "instrumental", "acoustic", "8d", "mashup", "tribute", "lofi", "bass", "boosted", "edit", "version", "demo", "concert", "session"];
  function words(t) { return String(t || "").toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/['\u2019`]/g, "").split(/[^a-z0-9\u00c0-\uffff]+/).filter(Boolean); }
  function rank(q, items) {
    const qw = words(q); if (!qw.length) return items.slice();
    const qs = new Set(qw);
    return items.map((x, i) => {
      const tw = words(x.title), sw = words(String(x.sub || "").replace(/^(song|video)\s*\u2022/i, "")), ts = new Set(tw), ss = new Set(sw);
      let sc = 0, hit = 0;
      for (const w of qs) {
        if (ts.has(w)) { sc += 3; hit++; } else if (ss.has(w)) { sc += 2.5; hit++; }
        else if (w.length > 2 && (tw.some((t) => t.startsWith(w)) || sw.some((t) => t.startsWith(w)))) { sc += 1.5; hit += .5; }
      }
      if (hit >= qs.size) sc += 5;
      let pen = 0; for (const v of VARIANT) if (ts.has(v) && !qs.has(v)) pen += 5;
      sc -= Math.min(pen, 10);
      sc -= tw.filter((t) => !qs.has(t)).length * .25;   // the plain title beats the same title with extras tacked on
      if (/^video\b/i.test(x.sub || "")) sc -= 1;        // a song before its video, all else equal
      sc -= i * .12;
      return { x, sc, i };
    }).sort((a, b) => b.sc - a.sc || a.i - b.i).map((o) => o.x);
  }
  async function search(req, q) {
    listReq = req;
    try {
      const [all, songs] = await Promise.all([
        api("search", { query: q }),
        api("search", { query: q, params: "EgWKAQIIAWoMEA4QChADEAQQCRAF" }).catch(() => null),
      ]);
      const rest = [], top = [], seen = {};
      collect(all, rest, 0);
      if (songs) { try { collect(songs, top, 0); } catch (e) {} }
      const isSong = (x) => /^song\b/i.test((x && x.sub) || "");
      // every song either answer holds, each once, then ordered by how well it fits what was typed
      const pool = [];
      const put = (x) => { if (x && x.id && !seen[x.id]) { seen[x.id] = 1; pool.push(x); } };
      rest.filter((x) => x && x.id && (x.card || isSong(x))).forEach((x) => put(/^(song|video)\b/i.test(x.sub || "") ? x : Object.assign({}, x, { sub: "Song \u2022 " + (x.sub || "") })));
      top.filter((x) => x && x.id).slice(0, 20).forEach((x) => put(Object.assign({}, x, { sub: isSong(x) ? x.sub : "Song \u2022 " + (x.sub || "") })));
      const songsOut = rank(q, pool);
      const others = rest.filter((x) => x && !(x.id && seen[x.id]));
      // typed an artist or an album? its card stays on top, with the songs right under it
      const lead = others.filter((x) => x.card), tail = others.filter((x) => !x.card);
      const out = lead.concat(songsOut.slice(0, 12), tail, songsOut.slice(12)).map((x) => ({ title: x.title, sub: x.sub, thumb: x.thumb, id: x.id, browse: x.browse, list: x.list }));
      if (listReq === req) emit("ytm-list", { req, items: out, list: "" });
    } catch (e) { if (listReq === req) emit("ytm-list", { req, error: String((e && e.message) || e).slice(0, 160) }); }
  }
  function playId(id, list) {
    if (!/^[\w-]{6,20}$/.test(id)) return;
    try { sessionStorage.setItem(WANT, String(Date.now())); } catch (e) {}
    try { window.onbeforeunload = null; } catch (e) {}
    // a song started on its own gets its own endless mix of songs with the same feel, instead of a short or empty queue
    const pl = /^[\w-]{2,80}$/.test(list || "") ? list : "RDAMVM" + id;
    location.assign("https://music.youtube.com/watch?v=" + id + "&list=" + pl);
  }
  // ---------- never run out: when the queue has nothing after this song, carry on with songs of the same feel ----------
  const SEEN = "lampHeard";
  function heard() { try { const a = JSON.parse(sessionStorage.getItem(SEEN) || "[]"); return Array.isArray(a) ? a.filter((x) => typeof x === "string").slice(-300) : []; } catch (e) { return []; } }
  let heardLast = "";
  function hear(id) {
    if (!id || id === heardLast || !/^[\w-]{6,20}$/.test(id)) return; heardLast = id;
    try { const a = heard().filter((x) => x !== id); a.push(id); sessionStorage.setItem(SEEN, JSON.stringify(a.slice(-300))); } catch (e) {}
  }
  function atEnd() {
    const items = queueEls(); if (!items.length) return false;
    const at = items.findIndex((el) => el.hasAttribute("selected"));
    return at >= 0 && at === items.length - 1;
  }
  let carryAt = 0;
  async function carryOn() {
    if (Date.now() - carryAt < 8000) return; carryAt = Date.now();
    const id = currentId(); if (!/^[\w-]{6,20}$/.test(id)) return;
    try {
      const res = await api("next", { videoId: id, playlistId: "RDAMVM" + id, isAudioOnly: true, enablePersistentPlaylistPanel: true }), out = [];
      panel(res, out, 0);
      const past = new Set(heard()), rest = out.filter((x) => x.id !== id && /^[\w-]{6,20}$/.test(x.id));
      const pick = rest.find((x) => !past.has(x.id)) || rest[0];
      if (pick) { note("queue", "carried on"); playId(pick.id, "RDAMVM" + id); }
    } catch (e) { note("carry on", e); carryAt = 0; }
  }
  function nextSong() {
    jumpGen++;
    const rp = repeatNow();
    if (atEnd() && !/ALL|ONE/.test(rp)) { carryOn(); return; }
    click("ytmusic-player-bar .next-button");
  }
  // a song that ended by itself with nothing after it: the same
  function endWatch(v) {
    setTimeout(() => { try { if (v && v.isConnected && v.ended && atEnd() && !/ALL|ONE/.test(repeatNow())) carryOn(); } catch (e) {} }, 3000);
  }
  let jumpGen = 0;
  function jump(i, id) {
    const gen = ++jumpGen;
    const items = queueEls();
    // go by the song itself when lamp named one: the place it counted can be a moment out of date
    let el = items[qFrom + i];
    if (id && !(el && (el.data || {}).videoId === id)) {
      let best = -1; const near = qFrom + i;
      items.forEach((x, k) => { if ((x.data || {}).videoId === id && (best < 0 || Math.abs(k - near) < Math.abs(best - near))) best = k; });
      if (best >= 0) el = items[best];
    }
    if (!el) { if (id) playId(id, new URLSearchParams(location.search).get("list") || ""); return; }
    const b = el.querySelector("ytmusic-play-button-renderer") || el.querySelector(".thumbnail-overlay, .left-items");
    if (b) b.click(); else el.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    // if the page ignored the click, start that song directly
    const want = text(el.querySelector(".song-title")) || runs((el.data || {}).title);
    setTimeout(() => {
      const md = navigator.mediaSession && navigator.mediaSession.metadata, now = (md && md.title) || "";
      // only if this is still the last thing lamp asked for: after several quick skips the earlier ones are out of date,
      // and acting on them would reload the page onto the wrong song and rebuild the whole queue
      if (gen !== jumpGen) return;
      if (id && want && now && now !== want && !el.hasAttribute("selected")) playId(id, new URLSearchParams(location.search).get("list") || "");
    }, 3500);
  }

  // ---------- lamp's buttons ----------
  function click(sel) { const el = document.querySelector(sel); if (el) { el.click(); return true; } return false; }
  function onCmd(c) {
    const v = video(); if (!c) return;
    const txt = typeof c.text === "string" ? c.text : "";
    if (c.cmd === "play") { if (v) v.play().catch((e) => { note("play", e); if (e && e.name === "NotAllowedError") blocked = true; click("#play-pause-button"); }); else click("#play-pause-button"); }
    else if (c.cmd === "reload") { try { sessionStorage.removeItem(WANT); } catch (e) {} location.assign("https://music.youtube.com/"); }
    else if (c.cmd === "retap") { try { localStorage.removeItem(NO_TAP); } catch (e) {} noTap = false; }
    else if (c.cmd === "ping") { /* the state that follows every command is the answer */ }
    else if (c.cmd === "pause") { if (v) v.pause(); }
    else if (c.cmd === "next") nextSong();
    else if (c.cmd === "prev") { jumpGen++; click("ytmusic-player-bar .previous-button"); }
    else if (c.cmd === "seek" && v && isFinite(+c.value)) v.currentTime = Math.max(0, +c.value);
    else if (c.cmd === "volume" && isFinite(+c.value)) setVolume(Math.max(0, Math.min(1, +c.value)));
    else if (c.cmd === "jump" && Number.isInteger(c.value)) jump(c.value, txt);
    else if (c.cmd === "mix") setMix(txt.split(",").map(Number));
    else if (c.cmd === "like") click("ytmusic-player-bar ytmusic-like-button-renderer #button-shape-like button") || click("ytmusic-player-bar ytmusic-like-button-renderer .like");
    else if (c.cmd === "shuffle") click("ytmusic-player-bar .shuffle");
    else if (c.cmd === "repeat") click("ytmusic-player-bar .repeat");
    else if (c.cmd === "playId") { const p = txt.split("|"); playId(p[0], p[1] || ""); }
    else if (c.cmd === "search" && txt) search(c.value, txt.slice(0, 120));
    else if (c.cmd === "browse" && /^[\w-]{2,80}$/.test(txt)) listFor(c.value, "browse", { browseId: txt }, /^VL/.test(txt) ? txt.slice(2) : "");
    else if (c.cmd === "browseP") { const p = txt.split("|"); if (/^[\w-]{2,80}$/.test(p[0]) && /^[\w%.~=-]{1,600}$/.test(p[1] || "")) listFor(c.value, "browse", { browseId: p[0], params: p[1] }, ""); }
    else if (c.cmd === "moods") moods(c.value);
    else if (c.cmd === "artist" && /^[\w-]{10,40}$/.test(txt)) artist(c.value, txt);
    else if (c.cmd === "related" && /^[\w-]{6,20}$/.test(txt)) related(c.value, txt);
    else if (c.cmd === "home") home(c.value, /^[\w%.~=-]{1,600}$/.test(txt) ? txt : "");
    else if (c.cmd === "signin") { if (signedIn() === false) { const a = document.querySelector('a[href*="ServiceLogin"], a.sign-in-link'); if (a) a.click(); else location.assign("https://accounts.google.com/ServiceLogin?service=youtube&continue=" + encodeURIComponent("https://music.youtube.com/")); } }
  }
  const onCmd0 = onCmd;
  onCmd = function (c) { if (retired) return; try { onCmd0(c); } catch (e) { note("cmd", e); } try { pushState(); } catch (e) {} };
  window.__lampCmd = onCmd; // lamp's app calls this directly; the event listener below is a second route
  let wired = false;
  const wire = setInterval(() => {
    const t = T(); if (wired || !t || !t.event) return;
    wired = true; clearInterval(wire);
    t.event.listen("ytm-cmd", (e) => onCmd(e && e.payload)).catch(() => { wired = false; });
  }, 300);
})();
