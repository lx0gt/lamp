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
    try { const y = window.ytcfg, l = y && y.get && y.get("LOGGED_IN"); if (typeof l === "boolean") { const i = l && document.querySelector("ytmusic-settings-button img, #avatar-btn img"); return { signedIn: l, photo: (i && /^https:/.test(i.src) && i.src) || undefined, gl: y.get("GL") || y.get("INNERTUBE_CONTEXT_GL") || undefined }; } } catch (e) {}
    return {};
  };

  const id = () => new URLSearchParams(location.search).get("v");
  // only a page lamp opened on a song plays by itself: YouTube Music's front page brings back what was on last time
  let wantPlaying = !!id(), endedSent = false, volume = null;
  // The song lamp asked for. YouTube Music has a queue of its own and sometimes moves on before a song's very end;
  // that counts as the end, and what it moved to must not play. A change right at the start is only YouTube Music
  // swapping in another version of the same song, and so is one after pressing its Song/Video switch.
  let mine = id(), real = null, at = 0, switched = 0;
  const onNow = () => { try { const p = player(), d = p && p.getVideoData && p.getVideoData(); if (d && d.video_id) return d.video_id; } catch (e) {} return id(); };
  function over() {
    if (endedSent || going) return;
    endedSent = true; wantPlaying = false;
    send({ ev: "ended", id: mine });
  }
  // The next song without loading the whole page again: the way YouTube Music itself goes from song to song when you
  // click one, which takes a fraction of the time. If it doesn't come up, the page is loaded after all; and if that
  // happens twice in a row, this isn't tried again for a day.
  let going = null, came = null, went = 0;
  const SLOW = "lamp.wholePages", reload = (x) => location.assign("https://music.youtube.com/watch?v=" + encodeURIComponent(x));
  const fails = () => { try { const [n, t] = (localStorage.getItem(SLOW) || "0 0").split(" ").map(Number); return Date.now() - t < 86400000 ? n : 0; } catch (e) { return 0; } };
  const failed = (n) => { try { n ? localStorage.setItem(SLOW, n + " " + Date.now()) : localStorage.removeItem(SLOW); } catch (e) {} };
  const WAYS = [(a, x) => a.handleNavigationEndpoint({ watchEndpoint: { videoId: x } }), (a, x) => a.navigate("watch?v=" + x)];
  const refused = () => { try { const s = player().getPlayerResponse().playabilityStatus.status; return !!s && s !== "OK"; } catch (e) { return false; } };
  function step(x, way) { try { const a = document.querySelector("ytmusic-app"); if (a) WAYS[way](a, x); } catch (e) { return String(e && e.message || e); } return ""; }
  function go(x) {
    // the same one again
    { const v = video(); if (onNow() === x && v && v.readyState >= 2 && !adNow() && !refused()) { mine = x; endedSent = false; wantPlaying = true; follow = null; window.__lampQuiet = false; at = 0; v.currentTime = 0; v.play().catch(() => click("#play-pause-button")); send({ ev: "page", id: x, took: 0, way: 0 }); tell(); return; } }
    // a page that has been open for a whole evening gets a fresh start now and then
    if (++went > 40 || fails() > 1 || !player() || !document.querySelector("ytmusic-app") || adNow() || onNow() === x) { reload(x); return; }
    const g = going = { id: x, at: Date.now(), way: 0, why: "", old: video() && video().currentSrc };
    mine = x; real = null; came = null; at = 0; endedSent = false; wantPlaying = true; switched = 0; follow = null; window.__lampQuiet = false;
    { const v = video(); if (v) v.pause(); }
    g.why = step(x, 0);
    if (g.why) { g.way = 1; g.why += " / " + step(x, 1); }
    const look = setInterval(() => {
      if (going !== g) { clearInterval(look); return; }
      const v = video(), t = Date.now() - g.at;
      // a new stream, or the same one carrying on with the next song and playing
      if (onNow() === x && v && v.readyState >= 2 && !adNow() && (v.currentSrc !== g.old || (t > 300 && !v.paused))) {
        clearInterval(look); going = null; failed(0); came = { id: x, at: Date.now() };
        send({ ev: "page", id: x, took: t, way: g.way });
        if (!wantPlaying) v.pause(); else if (v.paused) v.play().catch(() => click("#play-pause-button"));
        if (volume !== null) applyVolume(volume);
        tell();
      } else if (adNow() && (onNow() === x || t > 400)) { clearInterval(look); going = null; failed(0); send({ ev: "page", id: x, took: t, way: g.way }); }
      // YouTube says no to this one: the whole page says why, and that's no reason to stop going this way
      else if (onNow() === x && t > 2000 && refused()) { clearInterval(look); reload(x); }
      else if (onNow() !== x && g.way === 0 && t > 900) { g.way = 1; g.why += " / " + step(x, 1); }
      else if (t > (onNow() === x ? 8000 : 2600)) { clearInterval(look); failed(fails() + 1); send({ ev: "slow", why: (onNow() === x ? "it didn't start" : "it stayed where it was") + " " + g.why }); reload(x); }
      else if (onNow() !== x && v && !v.paused) v.pause();
    }, 40);
  }
  function ranAhead(v) {
    const n = onNow();
    if (!n || !mine || going || window.__lampQuiet) return false;
    // YouTube Music was on its way to a song of its own and got there after lamp's
    if (came && n !== came.id && Date.now() - came.at < 4000 && !switched) { const x = came.id; came = null; v.pause(); reload(x); return true; }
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
    if (going && onNow() !== going.id) { v.pause(); return; }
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
  // After any trouble with it, songs play the plain way for ten minutes. (From the original lamp.)
  const NO_TAP = "lamp.noTap"; let noTap = false;
  try { noTap = Date.now() - (+localStorage.getItem(NO_TAP) || 0) < 600000; } catch (e) {}
  const sound = lampSound(send, () => { try { localStorage.setItem(NO_TAP, String(Date.now())); } catch (e) {} noTap = true; const v = video(), t = v ? Math.floor(v.currentTime) : 0, i = id(); if (i) location.assign("https://music.youtube.com/watch?v=" + encodeURIComponent(i) + "&t=" + t + "s"); });
  const ahead = lampAhead(send), smooth = lampSmooth(), picture = lampPicture(send);
  const frames = lampFrames(send, () => picture.box());
  setInterval(() => {
    const v = video(); if (v && !v.paused && !noTap && !window.__lampQuiet) sound.tap(v);
    sound.watch(v);
  }, 400);

  // A music video beside a song that plays somewhere else: silent, and always where the song is.
  // follow: { pos, playing, at, rate } — where the picture should be, and when lamp said so.
  let follow = null, jumped = 0;
  // the page had to start over to show it: stay silent from the first moment
  { const q = new URLSearchParams(location.search); if (q.has("lampclip")) { window.__lampQuiet = true; follow = { pos: +q.get("lampclip") || 0, playing: true, at: Date.now() }; document.addEventListener("DOMContentLoaded", () => videoMode(true)); } }
  function keepUp(v) {
    v.muted = true;
    const f = follow, rate = f.rate || 1, want = f.pos + (f.playing ? (Date.now() - f.at) / 1000 * rate : 0);
    if (!f.playing || want < 0 || (isFinite(v.duration) && want > v.duration - 0.3)) { if (!v.paused) v.pause(); if (f.playing) return; }
    else if (v.paused && v.readyState >= 2) v.play().catch(() => {});
    const off = v.currentTime - want;
    if (Math.abs(off) > (f.playing ? 0.9 : 0.25)) {
      if (Date.now() - jumped > 1500) { jumped = Date.now(); v.playbackRate = rate; v.currentTime = Math.max(0, want + (f.playing ? 0.15 : 0)); }
    } else if (f.playing) v.playbackRate = Math.abs(off) < 0.05 ? rate : rate * (1 - Math.max(-0.12, Math.min(0.12, off * 0.5)));
  }

  const tell = () => {
    const v = video();
    if (going) return; // nothing to say about either song yet
    if (!v) { send({ ev: "time", id: id(), pos: 0, dur: 0, playing: false, ready: false, ...account() }); return; }
    const ad = adNow(); // an advert has a video of its own: it says nothing about lamp's song
    smooth.watch(!ad && !v.paused && (follow ? follow.rate || 1 : sound.speed()) < 0.97 && document.documentElement.classList.contains("lamp-video") ? v : null);
    if (document.documentElement.classList.contains("lamp-video")) clearWay(true);
    if (!ad) picture.watch(document.documentElement.classList.contains("lamp-video"), player(), v, onNow());
    if (!ad && ranAhead(v)) { if (!v.paused) v.pause(); return; }
    // ads: skip when YouTube allows, and keep them silent either way
    if (ad) { v.muted = true; click(".ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button"); }
    else if (v.muted && volume !== 0 && !follow) v.muted = false;
    // "Video paused. Continue watching?"
    click("ytmusic-you-there-renderer button, yt-confirm-dialog-renderer #confirm-button");
    if (follow) return void (ad || keepUp(v), send({ ev: "time", id: mine, pos: v.currentTime || 0, dur: isFinite(v.duration) ? v.duration : 0, playing: !v.paused, ready: v.readyState >= 2, ad }));
    if (!ad) { sound.pace(v); ahead(v, mine); }
    if (wantPlaying && v.paused && !v.ended && v.readyState >= 2) v.play().catch(() => click("#play-pause-button"));
    send({ ev: "time", id: mine, pos: v.currentTime || 0, dur: isFinite(v.duration) ? v.duration : 0, playing: !v.paused, ready: v.readyState >= 2, ad,
           ...account(), av: avState() });
  };
  setInterval(tell, 500);

  // While there's only the picture the mouse's side buttons are lamp's, not the page's own history.
  for (const k of ["mousedown", "mouseup", "auxclick"]) window.addEventListener(k, (e) => {
    if (e.button !== 3 && e.button !== 4 || !document.documentElement.classList.contains("lamp-video")) return;
    e.preventDefault(); e.stopImmediatePropagation();
    if (k === "mousedown") send({ ev: "thumb", on: e.button === 4 });
  }, true);

  // Video page: show only the picture, full size, no YouTube Music chrome.
  const VIDEO_CSS = `
    html.lamp-video, html.lamp-video body { background:#000 !important; overflow:hidden !important; }
    html.lamp-video ytmusic-nav-bar, html.lamp-video ytmusic-player-bar, html.lamp-video #side-panel,
    html.lamp-video tp-yt-app-drawer, html.lamp-video #mini-guide, html.lamp-video #guide-wrapper,
    html.lamp-video .ytp-chrome-top, html.lamp-video .ytp-chrome-bottom, html.lamp-video .ytp-gradient-top,
    html.lamp-video .ytp-gradient-bottom, html.lamp-video ytmusic-player .song-media-controls { display:none !important; }
    html.lamp-video ytmusic-player-page { position:fixed !important; inset:0 !important; padding:0 !important; margin:0 !important; z-index:2147483646 !important; background:#000 !important; }
    html.lamp-video ytmusic-player { position:fixed !important; inset:0 !important; width:100vw !important; height:100vh !important; max-width:none !important; max-height:none !important; margin:0 !important; z-index:2147483647 !important; }
    html.lamp-video body *:not(#movie_player):not(#movie_player *):not(#lamp-grow):not(#lamp-grow *) { visibility:hidden !important; }
    html.lamp-video #movie_player, html.lamp-video #lamp-grow { visibility:visible !important; }
    html.lamp-video #movie_player { position:fixed !important; inset:0 !important; }
    html.lamp-video #movie_player, html.lamp-video .html5-video-container { width:100vw !important; height:100vh !important; }
    html.lamp-video #movie_player video { width:100vw !important; height:100vh !important; left:0 !important; top:0 !important; object-fit:contain !important; }
    html.lamp-video canvas.lamp-smooth { position:absolute; left:0; top:0; width:100vw; height:100vh; object-fit:contain; pointer-events:none; }
    #lamp-grow { display:none; position:fixed; right:12px; top:12px; width:38px; height:38px; padding:9px; box-sizing:border-box; border:0; border-radius:50%; background:rgba(0,0,0,.62); color:#fff; cursor:pointer; opacity:0; transition:opacity .16s; z-index:2147483647; }
    html.lamp-video:not(.lamp-whole) #lamp-grow { display:block; } html.lamp-video:hover #lamp-grow { opacity:.85; } #lamp-grow:hover { opacity:1 !important; background:rgba(0,0,0,.85); }
    html.lamp-video #song-image, html.lamp-video #thumbnail { display:none !important; }`;
  // Whatever page YouTube Music is on, its front page too with the player folded away: everything round the picture that
  // moves it, hides it or fades it is put right, and put back afterwards.
  let cleared = [];
  function clearWay(on) {
    if (!on) { for (const [e, k, was, how] of cleared) was ? e.style.setProperty(k, was, how) : e.style.removeProperty(k); cleared = []; return; }
    const p = player(); if (!p) return;
    const set = (e, k, x) => { cleared.push([e, k, e.style.getPropertyValue(k), e.style.getPropertyPriority(k)]); e.style.setProperty(k, x, "important"); };
    for (let e = p.parentElement; e && e !== document.documentElement; e = e.parentElement) {
      const s = getComputedStyle(e);
      if (s.display === "none") set(e, "display", "block");
      for (const k of ["transform", "translate", "scale", "filter", "backdrop-filter", "perspective", "clip-path", "contain"]) { const x = s.getPropertyValue(k); if (x && x !== "none") set(e, k, "none"); }
      if (s.opacity !== "1") set(e, "opacity", "1");
      if (s.willChange !== "auto") set(e, "will-change", "auto");
      if (s.contentVisibility && s.contentVisibility !== "visible") set(e, "content-visibility", "visible");
    }
  }
  function videoMode(on) {
    let st = document.getElementById("lamp-video-css");
    if (!st) { st = document.createElement("style"); st.id = "lamp-video-css"; st.textContent = VIDEO_CSS; (document.head || document.documentElement).appendChild(st); }
    if (on && !document.getElementById("lamp-grow") && document.body) {
      const b = document.createElement("button"), n = "http://www.w3.org/2000/svg", g = document.createElementNS(n, "svg"), p = document.createElementNS(n, "path");
      b.id = "lamp-grow"; b.title = "Full screen"; g.setAttribute("viewBox", "0 0 24 24"); p.setAttribute("d", "M14 4.5h5.5V10M19 5l-6 6M10 19.500H4.500V14M5 19l6-6");
      for (const [k, x] of [["fill", "none"], ["stroke", "currentColor"], ["stroke-width", "2"], ["stroke-linecap", "round"], ["stroke-linejoin", "round"]]) p.setAttribute(k, x);
      g.appendChild(p); b.appendChild(g); b.addEventListener("click", (e) => { e.preventDefault(); e.stopPropagation(); send({ ev: "grow" }); }); document.body.appendChild(b);
    }
    document.documentElement.classList.toggle("lamp-video", !!on);
    clearWay(!!on);
    window.dispatchEvent(new Event("resize")); // the player re-fits itself
  }
  // the picture's own look (lamp frames it; the page can only colour it)
  const FILMS = {
    noir: "grayscale(1) contrast(1.25) brightness(.92)", tint: "grayscale(1) sepia(1) hue-rotate(VARdeg) saturate(2.2) brightness(.9)",
    film: "sepia(.28) contrast(1.12) saturate(.86) brightness(.96)", vhs: "saturate(1.5) contrast(1.08) blur(.6px) hue-rotate(-6deg)",
    digicam: "contrast(1.22) saturate(1.28) brightness(1.07) hue-rotate(-4deg)", dream: "saturate(1.22) brightness(1.06) contrast(.94)" };
  // what lies over it
  const OVER = {
    vhs: "background:repeating-linear-gradient(0deg,rgba(0,0,0,.20) 0 1px,transparent 1px 3px)",
    film: "background:radial-gradient(120% 100% at 50% 50%,transparent 50%,rgba(0,0,0,.60))",
    dream: "backdrop-filter:blur(18px) brightness(1.28) saturate(1.35); opacity:.46",
    digicam: "box-shadow:inset 0 0 12vw rgba(6,14,34,.62)" };
  // the day, burnt into the corner by a camera nobody ever set up
  const day = () => { const d = new Date(); return `'${String(d.getFullYear()).slice(2)} ${d.getMonth() + 1} ${d.getDate()}`; };
  // `whole`: it fills its window, cropped if it has to be; `zoom`: closer than that
  function film(look, whole, zoom, small) {
    picture.set(whole, zoom, small);
    document.documentElement.classList.toggle("lamp-whole", !!whole);
    const [name, hue] = look.split(":"), f = FILMS[name];
    let st = document.getElementById("lamp-film"); if (!st) { st = document.createElement("style"); st.id = "lamp-film"; (document.head || document.documentElement).appendChild(st); }
    st.textContent = f ? `html.lamp-video #movie_player video, html.lamp-video canvas.lamp-smooth { filter: ${f.replace("VAR", String(+hue || 0))} !important; }` +
      (OVER[name] ? `html.lamp-video #movie_player::after { content:""; position:absolute; inset:0; z-index:50; pointer-events:none; ${OVER[name]}; }` : "") +
      (name === "digicam" ? `html.lamp-video #movie_player::before { content:"${day()}"; position:absolute; right:5.5%; bottom:6%; z-index:51; pointer-events:none; font:600 max(13px,2.5vw)/1 "DSEG7 Classic",Consolas,"Courier New",monospace; letter-spacing:.09em; color:#ffb04a; text-shadow:0 0 .35em #ff6a00,0 0 .1em #ff8a1e; opacity:.92; }` : "") : "";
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
      const whole = () => location.assign("https://music.youtube.com/watch?v=" + encodeURIComponent(c.id) + "&lampclip=" + Math.max(0, follow.pos + (follow.playing ? (Date.now() - follow.at) / 1000 : 0)).toFixed(2));
      if (mine !== c.id || onNow() !== c.id) {
        mine = c.id;
        const p = player();
        if (p && p.loadVideoById) { if (p.mute) p.mute(); p.loadVideoById(c.id, Math.max(0, follow.pos)); }
        else whole();
        // it never came up: the video's own page, then
        setTimeout(() => { const v = video(); if (follow && mine === c.id && !adNow() && id() !== c.id && (onNow() !== c.id || !v || v.readyState < 2)) whole(); }, 6000);
      }
      videoMode(true);
    }
    else if (c.cmd === "follow") follow = { pos: +c.value || 0, playing: !!c.playing, at: Date.now(), rate: +c.rate || 1 };
    else if (c.cmd === "go") go(c.id);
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
    else if (c.cmd === "eq") sound.eq(c);
    else if (c.cmd === "warp") { sound.warp(c); if (!follow && !adNow()) sound.pace(v); }
    else if (c.cmd === "space") sound.space(c);
    else if (c.cmd === "look") sound.look(!!c.value);
    else if (c.cmd === "last") { if (!follow && !adNow() && !window.__lampQuiet) sound.last(+c.value || 0.45); }
    else if (c.cmd === "film") film(String(c.look || ""), c.whole, +c.zoom || 1, c.small);
    else if (c.cmd === "frames" || c.cmd === "sharp") frames.ask(+c.value || 0, c.cmd === "sharp");
    else if (c.cmd === "av") { switched = Date.now(); setAv(!!c.value); }
  };
  // A song that never starts: say what the page says, so lamp can tell you instead of "loading" forever.
  setTimeout(() => {
    const v = video();
    if (!id() || going || (v && v.readyState >= 2)) return;
    const seen = (s) => [...document.querySelectorAll(s)].filter((e) => e.offsetParent !== null || e.getClientRects().length).map((e) => (e.innerText || "").trim()).filter(Boolean).join(" ");
    let st = ""; try { const p = player(), r = p && p.getPlayerResponse && p.getPlayerResponse(); st = r && r.playabilityStatus ? r.playabilityStatus.status + ": " + (r.playabilityStatus.reason || "") : ""; } catch (e) {}
    const says = seen(".ytp-error-content, ytmusic-player-error-message-renderer, yt-playability-error-supported-renderers, tp-yt-paper-toast");
    send({ ev: "stuck", id: id(), status: st, says: says.slice(0, 300), more: [document.title, v ? "ready " + v.readyState + " net " + v.networkState + (v.error ? " error " + v.error.code + " " + v.error.message : "") + (v.paused ? " paused" : "") : "no video", document.visibilityState].join(" | ") });
  }, 14000);

  send({ ev: "page", id: id() });
})();
