// lamp's audio bridge for the hidden YouTube Music page. lamp draws every pixel itself; this page only makes sound.
// It reports the clock and state, and carries out play / pause / seek / volume. Runs before the page's scripts.
(() => {
  if (window.top !== window || location.hostname !== "music.youtube.com" || window.__lampAudio) return;
  window.__lampAudio = true;
  // "Leave site?" would block every song change
  window.addEventListener("beforeunload", (e) => e.stopImmediatePropagation(), true);

  const send = (o) => { try { window.ipc.postMessage(JSON.stringify(o)); } catch (e) {} };
  // the element really making sound: if the page holds more than one, the playing one wins
  const video = () => {
    const all = document.querySelectorAll("video");
    for (const m of all) if (!m.paused && !m.ended && m.readyState >= 2) return m;
    return document.querySelector("#movie_player video") || all[0] || null;
  };
  const player = () => document.getElementById("movie_player");
  const click = (sel) => { const b = document.querySelector(sel); if (b) b.click(); };

  // YouTube Music's own word on whether someone is signed in; undefined until the page knows
  const account = () => {
    try { const y = window.ytcfg, l = y && y.get && y.get("LOGGED_IN"); if (typeof l === "boolean") { const i = l && document.querySelector("ytmusic-settings-button img, #avatar-btn img"); return { signedIn: l, photo: (i && /^https:/.test(i.src) && i.src) || undefined }; } } catch (e) {}
    return {};
  };

  let wantPlaying = true, endedSent = false, volume = null;
  const id = () => new URLSearchParams(location.search).get("v");
  // The song lamp asked for. YouTube Music has a queue of its own and sometimes moves on before a song's very end;
  // that counts as the end, and what it moved to must not play. A change right at the start is only YouTube Music
  // swapping in another version of the same song, and so is one after pressing its Song/Video switch.
  let mine = id(), real = null, at = 0, switched = 0;
  const onNow = () => { try { const p = player(), d = p && p.getVideoData && p.getVideoData(); if (d && d.video_id) return d.video_id; } catch (e) {} return id(); };
  function over() {
    if (endedSent) return;
    endedSent = true; wantPlaying = false;
    send({ ev: "ended", id: mine });
  }
  function ranAhead(v) {
    const n = onNow();
    if (!n || !mine || window.__lampQuiet) return false;
    if (real === null) { real = n; return false; }
    if (n === real) { if (!endedSent) at = v.currentTime || 0; return endedSent; }
    if (!endedSent && (at < 15 || Date.now() - switched < 10000)) { real = n; at = 0; return false; }
    over();
    return true;
  }

  // YouTube Music would move on to its own next song; lamp owns the queue, so stop at the end and say so.
  const adNow = () => !!document.querySelector(".ad-showing, .ad-interrupting");
  document.addEventListener("ended", (e) => {
    if (e.target instanceof HTMLMediaElement && !adNow()) over();
  }, true);
  document.addEventListener("playing", (e) => {
    const v = e.target;
    if (!(v instanceof HTMLMediaElement)) return;
    if (!adNow() && ranAhead(v)) { v.pause(); return; }
    if (follow) { v.muted = true; return; }
    if (volume !== null) applyVolume(volume);
    if (!wantPlaying) v.pause();
  }, true);

  function applyVolume(x) {
    volume = x;
    const p = player(), v = video();
    try { if (p && p.setVolume) { p.setVolume(Math.round(x * 100)); if (x > 0 && p.unMute) p.unMute(); return; } } catch (e) {}
    if (v) v.volume = x;
  }

  // ---- the music's own levels, so lamp's light follows the real beat ----
  // The song is measured on its way to the speakers. If that ever goes wrong the sound would vanish, so the tap
  // watches itself, and after any trouble songs play the plain way for ten minutes. (From the original lamp.)
  const NO_TAP = "lamp.noTap"; let ctx = null, an = null, bins = null, tapped = null, silent = 0, noTap = false, sent = 0;
  try { noTap = Date.now() - (+localStorage.getItem(NO_TAP) || 0) < 600000; } catch (e) {}
  const giveUp = () => { try { localStorage.setItem(NO_TAP, String(Date.now())); } catch (e) {} noTap = true; const v = video(), t = v ? Math.floor(v.currentTime) : 0, i = id(); if (i) location.assign("https://music.youtube.com/watch?v=" + encodeURIComponent(i) + "&t=" + t + "s"); };
  function tap(v) {
    if (noTap || !v || tapped === v || window.__lampQuiet) return;
    try { ctx = ctx || new AudioContext(); } catch (e) { noTap = true; return; }
    if (ctx.state !== "running") { ctx.resume().catch(() => {}); return; }
    let src; try { src = ctx.createMediaElementSource(v); } catch (e) { tapped = v; return; }
    tapped = v; silent = 0;
    try {
      an = ctx.createAnalyser(); an.fftSize = 1024; an.smoothingTimeConstant = 0.5;
      // turned back up before measuring and down again after, so the light is the same at any volume
      const pre = ctx.createGain(), post = ctx.createGain();
      const level = () => { const g = Math.max(0.02, Math.min(1, v.volume || 0)); pre.gain.value = 1 / g; post.gain.value = g; };
      level(); v.addEventListener("volumechange", level);
      src.connect(pre); pre.connect(an); an.connect(post); post.connect(ctx.destination);
      bins = new Uint8Array(an.frequencyBinCount);
      // a hidden page's timers crawl; this node is driven by the sound itself, so the levels keep full speed
      const sp = ctx.createScriptProcessor(512, 1, 1), hush = ctx.createGain(); hush.gain.value = 0;
      const kick = ctx.createAnalyser(); kick.fftSize = 512; kick.smoothingTimeConstant = 0;
      an.connect(sp); sp.connect(hush); hush.connect(ctx.destination); an.connect(kick);
      const kb = new Uint8Array(kick.frequencyBinCount); let prev = 0, avg = 0, beatAt = 0;
      sp.onaudioprocess = () => {
        const now = Date.now(); kick.getByteFrequencyData(kb);
        const e = (kb[0] + kb[1] * 1.2 + kb[2]) / 3.2, rise = e - prev; prev = e; avg += (e - avg) * 0.06;
        const beat = rise > 14 && e > 96 && e > avg * 1.1 && now - beatAt > 170; if (beat) beatAt = now;
        if (!beat && now - sent < 40) return; sent = now;
        an.getByteFrequencyData(bins);
        let sum = 0; for (let i = 1; i < 160; i++) sum += bins[i];
        const s = []; for (let i = 0; i < 24; i++) s.push(bins[1 + Math.floor(Math.pow(i / 24, 1.7) * 190)]);
        send({ ev: "levels", e: Math.min(1, sum / 159 / 255 * 2.4), b: beat, s });
      };
      window.__lampKeep = [sp, hush, kick];
    } catch (e) { an = null; try { src.disconnect(); src.connect(ctx.destination); } catch (x) {} }
  }
  setInterval(() => {
    const v = video(); if (v && !v.paused) tap(v);
    if (ctx && ctx.state === "suspended" && v && !v.paused) ctx.resume().catch(() => {});
    if (!an || !v || v.paused || v.muted || v.volume === 0) { silent = 0; return; }
    an.getByteFrequencyData(bins); let n = 0; for (let i = 0; i < 192; i++) n += bins[i];
    if (n) silent = 0; else if (!silent) silent = Date.now(); else if (Date.now() - silent > 6000) giveUp();
  }, 400);

  // A music video beside a song that plays somewhere else: silent, and always where the song is.
  // follow: { pos, playing, at, rate } — where the picture should be, and when lamp said so.
  let follow = null, jumped = 0;
  // the page had to start over to show it: stay silent from the first moment
  { const q = new URLSearchParams(location.search); if (q.has("lampclip")) { window.__lampQuiet = true; follow = { pos: +q.get("lampclip") || 0, playing: true, at: Date.now() }; document.addEventListener("DOMContentLoaded", () => videoMode(true)); } }
  function keepUp(v) {
    v.muted = true;
    const f = follow, want = f.pos + (f.playing ? (Date.now() - f.at) / 1000 : 0);
    if (!f.playing || want < 0 || (isFinite(v.duration) && want > v.duration - 0.3)) { if (!v.paused) v.pause(); if (f.playing) return; }
    else if (v.paused && v.readyState >= 2) v.play().catch(() => {});
    const off = v.currentTime - want;
    if (Math.abs(off) > (f.playing ? 0.9 : 0.25)) {
      if (Date.now() - jumped > 1500) { jumped = Date.now(); v.playbackRate = 1; v.currentTime = Math.max(0, want + (f.playing ? 0.15 : 0)); }
    } else if (f.playing) v.playbackRate = Math.abs(off) < 0.05 ? 1 : 1 - Math.max(-0.12, Math.min(0.12, off * 0.5));
  }

  setInterval(() => {
    const v = video();
    if (!v) { send({ ev: "time", id: id(), pos: 0, dur: 0, playing: false, ready: false, ...account() }); return; }
    const ad = adNow(); // an advert has a video of its own: it says nothing about lamp's song
    if (!ad && ranAhead(v)) { if (!v.paused) v.pause(); return; }
    // ads: skip when YouTube allows, and keep them silent either way
    if (ad) { v.muted = true; click(".ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button"); }
    else if (v.muted && volume !== 0 && !follow) v.muted = false;
    // "Video paused. Continue watching?"
    click("ytmusic-you-there-renderer button, yt-confirm-dialog-renderer #confirm-button");
    if (follow) return void (ad || keepUp(v), send({ ev: "time", id: mine, pos: v.currentTime || 0, dur: isFinite(v.duration) ? v.duration : 0, playing: !v.paused, ready: v.readyState >= 2, ad }));
    if (wantPlaying && v.paused && !v.ended && v.readyState >= 2) v.play().catch(() => click("#play-pause-button"));
    send({ ev: "time", id: mine, pos: v.currentTime || 0, dur: isFinite(v.duration) ? v.duration : 0, playing: !v.paused, ready: v.readyState >= 2, ad,
           ...account(), av: avState() });
  }, 500);

  // Video page: show only the picture, full size, no YouTube Music chrome.
  const VIDEO_CSS = `
    html.lamp-video, html.lamp-video body { background:#000 !important; overflow:hidden !important; }
    html.lamp-video ytmusic-nav-bar, html.lamp-video ytmusic-player-bar, html.lamp-video #side-panel,
    html.lamp-video tp-yt-app-drawer, html.lamp-video #mini-guide, html.lamp-video #guide-wrapper,
    html.lamp-video .ytp-chrome-top, html.lamp-video .ytp-chrome-bottom, html.lamp-video .ytp-gradient-top,
    html.lamp-video .ytp-gradient-bottom, html.lamp-video ytmusic-player .song-media-controls { display:none !important; }
    html.lamp-video ytmusic-player-page { position:fixed !important; inset:0 !important; padding:0 !important; margin:0 !important; z-index:2147483646 !important; background:#000 !important; }
    html.lamp-video ytmusic-player { position:fixed !important; inset:0 !important; width:100vw !important; height:100vh !important; max-width:none !important; max-height:none !important; margin:0 !important; z-index:2147483647 !important; }
    html.lamp-video #movie_player, html.lamp-video .html5-video-container { width:100vw !important; height:100vh !important; }
    html.lamp-video #movie_player video { width:100vw !important; height:100vh !important; left:0 !important; top:0 !important; object-fit:contain !important; }
    html.lamp-video #song-image, html.lamp-video #thumbnail { display:none !important; }`;
  function videoMode(on) {
    let st = document.getElementById("lamp-video-css");
    if (!st) { st = document.createElement("style"); st.id = "lamp-video-css"; st.textContent = VIDEO_CSS; (document.head || document.documentElement).appendChild(st); }
    document.documentElement.classList.toggle("lamp-video", !!on);
    window.dispatchEvent(new Event("resize")); // the player re-fits itself
  }
  // YouTube Music's own Song / Video switch, when a song has a music video
  function avSwitch() { return document.querySelector("ytmusic-av-toggle"); }
  function setAv(video) {
    const t = avSwitch();
    if (!t) return;
    const b = t.querySelector(video ? ".video-button, [aria-label='Video']" : ".song-button, [aria-label='Song']");
    if (b) b.click();
  }
  function avState() {
    const t = avSwitch();
    if (!t || t.hidden || t.hasAttribute("hidden") || t.offsetParent === null) return "none";
    const page = document.querySelector("ytmusic-player-page");
    const mode = (page && (page.getAttribute("video-mode") ?? null));
    if (mode !== null) return mode === "" || mode === "true" ? "video" : "song";
    const vb = t.querySelector(".video-button");
    return vb && (vb.classList.contains("selected") || vb.getAttribute("aria-pressed") === "true") ? "video" : "song";
  }

  window.__lamp = (c) => {
    const v = video();
    if (c.cmd === "clip") {
      window.__lampQuiet = true; wantPlaying = true; endedSent = false;
      follow = { pos: +c.value || 0, playing: true, at: Date.now() }; jumped = 0;
      if (mine !== c.id || onNow() !== c.id) {
        mine = c.id;
        const p = player();
        if (p && p.loadVideoById) { if (p.mute) p.mute(); p.loadVideoById(c.id, Math.max(0, follow.pos)); if (p.setPlaybackQualityRange) try { p.setPlaybackQualityRange("hd1080", "hd1080"); } catch (e) {} }
        else location.assign("https://music.youtube.com/watch?v=" + encodeURIComponent(c.id) + "&lampclip=" + follow.pos.toFixed(2));
      }
      videoMode(true);
    }
    else if (c.cmd === "follow") follow = { pos: +c.value || 0, playing: !!c.playing, at: Date.now() };
    else if (c.cmd === "unfollow") { follow = null; wantPlaying = false; if (v) { v.playbackRate = 1; v.pause(); } videoMode(false); }
    else if (c.cmd === "snippet") {
      follow = null; if (v) v.playbackRate = 1;
      mine = c.id; endedSent = false;
      window.__lampQuiet = true; // previews are never measured
      // straight into YouTube Music's own player: far quicker than loading a new page
      wantPlaying = true;
      const p = player();
      if (p && p.loadVideoById) p.loadVideoById(c.id, +c.value || 0);
      else location.assign("https://music.youtube.com/watch?v=" + encodeURIComponent(c.id) + "&t=" + Math.floor(+c.value || 0) + "s");
      applyVolume(volume === null ? 0 : volume);
    }
    else if (c.cmd === "play") { if (endedSent && mine && real && onNow() !== real) { location.assign("https://music.youtube.com/watch?v=" + encodeURIComponent(mine)); return; } if (endedSent && v) v.currentTime = 0; endedSent = false; wantPlaying = true; if (v) v.play().catch(() => click("#play-pause-button")); }
    else if (c.cmd === "pause") { wantPlaying = false; if (v) v.pause(); }
    else if (c.cmd === "seek" && v) v.currentTime = Math.max(0, +c.value || 0);
    else if (c.cmd === "volume") applyVolume(Math.max(0, Math.min(1, +c.value)));
    else if (c.cmd === "video") videoMode(!!c.value);
    else if (c.cmd === "av") { switched = Date.now(); setAv(!!c.value); }
  };
  // A song that never starts: say what the page says, so lamp can tell you instead of "loading" forever.
  setTimeout(() => {
    const v = video();
    if (!id() || (v && v.readyState >= 2)) return;
    const seen = (s) => [...document.querySelectorAll(s)].filter((e) => e.offsetParent !== null || e.getClientRects().length).map((e) => (e.innerText || "").trim()).filter(Boolean).join(" ");
    let st = ""; try { const p = player(), r = p && p.getPlayerResponse && p.getPlayerResponse(); st = r && r.playabilityStatus ? r.playabilityStatus.status + ": " + (r.playabilityStatus.reason || "") : ""; } catch (e) {}
    const says = seen(".ytp-error-content, ytmusic-player-error-message-renderer, yt-playability-error-supported-renderers, tp-yt-paper-toast");
    send({ ev: "stuck", id: id(), status: st, says: says.slice(0, 300), more: [document.title, v ? "ready " + v.readyState + " net " + v.networkState + (v.error ? " error " + v.error.code + " " + v.error.message : "") + (v.paused ? " paused" : "") : "no video", document.visibilityState].join(" | ") });
  }, 14000);

  send({ ev: "page", id: id() });
})();
