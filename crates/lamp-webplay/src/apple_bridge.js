// Runs inside Apple's own music.apple.com, before the page's scripts. It uses the page's player as it is:
// whoever signs in there is signed in here, and lamp needs no key of its own.
// Rust → page: window.__lamp({cmd, id?, req?, value?})   page → Rust: window.ipc.postMessage(JSON)
(() => {
  if (window.top !== window || location.hostname !== "music.apple.com" || window.__lamp) return;
  const send = (o) => { try { window.ipc.postMessage(JSON.stringify(o)); } catch (e) {} };
  let music = null;

  // lamp draws everything itself, so the page doesn't have to. Only Apple's sign-in is ever seen.
  const css = document.createElement("style");
  css.textContent = `html,body{background:#17141d!important;overflow:hidden!important}body *{visibility:hidden!important;animation:none!important}iframe[src*="/includes/commerce/"]{visibility:visible!important}`;
  const dress = () => document.documentElement && document.documentElement.appendChild(css);
  if (!dress()) document.addEventListener("readystatechange", dress, { once: true });

  // Apple's sign-in is a panel of its own over the page
  const panel = () => [...document.querySelectorAll('iframe[src*="/includes/commerce/"]')].find((f) => { const r = f.getBoundingClientRect(); return r.width > 60 && r.height > 60; });

  function art(a, size) {
    const u = a && a.artwork && a.artwork.url;
    return u ? u.replace("{w}", size).replace("{h}", size).replace("{f}", "jpg").replace("{c}", "bb") : null;
  }
  const idOf = (item) => { const p = (item && item.attributes && item.attributes.playParams) || {}; return p.catalogId || p.id || (item && item.id) || null; };
  function track(item) {
    const a = item.attributes || {};
    return {
      id: idOf(item),
      title: a.name || "",
      artists: a.artistName ? [a.artistName] : [],
      album: a.albumName || null,
      durationMs: a.durationInMillis || null,
      artwork: art(a, 300),
    };
  }
  const api = async (path, query) => (await music.api.music(path, query || {})).data;
  async function allPages(path, max) {
    let out = [], offset = 0;
    while (out.length < max) {
      let d;
      try { d = await api(path, { limit: 100, offset }); } catch (e) { if (out.length) break; throw e; }
      const items = d.data || [];
      out = out.concat(items);
      if (!items.length || !d.next) break;
      offset += items.length;
    }
    return out;
  }
  const songs = async (term) => {
    const d = await api("/v1/catalog/{{storefrontId}}/search", { term, types: "songs", limit: 25 });
    return ((d.results.songs || {}).data || []).map(track);
  };
  const handlers = {
    search: (c) => songs(c.value),
    // more by the same artist
    mix: async (c) => (await songs(c.value)).filter((t) => t.id !== c.id),
    liked: async () => (await allPages("/v1/me/library/songs", 500)).map(track),
    playlists: async () => (await allPages("/v1/me/library/playlists", 300)).map((p) => ({ id: p.id, name: (p.attributes || {}).name || "", artwork: art(p.attributes, 300) })),
    // an empty playlist answers "not found"
    playlistTracks: async (c) => (await allPages(`/v1/me/library/playlists/${encodeURIComponent(c.id)}/tracks`, 500).catch((e) => { if (/404|not.?found/i.test(String(e && (e.message || e.name || e)))) return []; throw e; })).map(track),
    signOut: async () => { await music.unauthorize(); return true; },
  };

  // The page's own "Sign In" button keeps everything in the panel; authorize() is the way if it ever goes missing.
  let signing = 0, seen = 0;
  const kept = { get: () => { try { return sessionStorage.getItem("lamp-sign-in"); } catch (e) { return null; } }, set: (v) => { try { v ? sessionStorage.setItem("lamp-sign-in", v) : sessionStorage.removeItem("lamp-sign-in"); } catch (e) {} } };
  async function signIn() {
    if (music.isAuthorized || signing) return;
    if (panel()) { kept.set("1"); location.reload(); return; } // that panel is an advert: start clean
    signing = Date.now(); seen = 0;
    for (let i = 0; i < 4; i++) {
      const b = document.querySelector('[data-testid="sign-in-button"], button.signin');
      if (b) b.click();
      for (let k = 0; k < 14; k++) { await new Promise((r) => setTimeout(r, 250)); if (panel() || music.isAuthorized || !signing) return; }
    }
    await music.authorize();
  }
  // closed without signing in
  function watchSignIn(asking) {
    if (!signing) return;
    if (music.isAuthorized) { signing = 0; return; }
    if (asking) { seen = Date.now(); return; }
    if (seen && Date.now() - seen > 6000) { signing = 0; send({ ev: "refused", error: "Apple's sign-in was closed before it finished." }); }
  }

  let want = null, ended = false, volume = null;
  window.__lamp = async (c) => {
    const answer = (o) => { if (c.req) send({ ev: "result", req: c.req, ...o }); };
    if (c.cmd === "volume") volume = Math.max(0, Math.min(1, +c.value || 0));
    if (!music && c.cmd === "signIn") return kept.set("1"); // as soon as it has started
    if (!music) return answer({ ok: false, error: "Apple Music is still starting" });
    try {
      switch (c.cmd) {
        case "play":
          want = c.id; ended = false;
          try { music.autoplayEnabled = false; music.repeatMode = 0; music.shuffleMode = 0; } catch (e) {}
          await music.setQueue({ song: c.id, startPlaying: true });
          if (volume !== null) music.volume = volume;
          return;
        case "pause": return void music.pause();
        case "resume": return void (await music.play());
        case "seek": return void (await music.seekToTime(Math.max(0, +c.value || 0)));
        case "volume": music.volume = volume; return;
        case "signIn": return void (await signIn());
        case "leave": if (signing && !music.isAuthorized) { signing = 0; location.reload(); } return;
      }
      const h = handlers[c.cmd];
      if (!h) throw new Error("unknown command " + c.cmd);
      answer({ ok: true, data: await h(c) });
    } catch (e) {
      const error = String((e && (e.message || e.errorCode || e.name)) || e);
      if (c.req) answer({ ok: false, error });
      else if (c.cmd === "play" && c.id === want) send({ ev: "trouble", id: c.id, error });
      else if (c.cmd === "signIn") { signing = 0; send({ ev: "refused", error }); }
    }
  };

  function found() {
    let lastState = null;
    music.addEventListener("playbackStateDidChange", (e) => {
      const s = e && e.state !== undefined ? e.state : music.playbackState;
      // MusicKit.PlaybackStates: ended 5, completed 10
      if ((s === 5 || s === 10) && want && !ended && s !== lastState) { ended = true; send({ ev: "ended", id: want }); }
      lastState = s;
    });
    if (volume !== null) music.volume = volume;
    setInterval(() => {
      const asking = !!signing && !!panel();
      watchSignIn(asking);
      const it = music.nowPlayingItem, full = ((it && it.attributes && it.attributes.durationInMillis) || 0) / 1000, dur = music.currentPlaybackDuration || 0;
      send({
        ev: "time", id: want, pos: music.currentPlaybackTime || 0, dur, playing: !!music.isPlaying, authorized: !!music.isAuthorized, asking,
        // without a subscription Apple only gives a taste of each song
        preview: !!(music.isPlaying && idOf(it) === want && dur > 0 && full > dur + 15),
      });
    }, 500);
    if (kept.get() && !music.isAuthorized) { kept.set(null); window.__lamp({ cmd: "signIn" }); return; }
    kept.set(null);
    send({ ev: "ready", authorized: !!music.isAuthorized });
  }
  const began = Date.now();
  const look = setInterval(() => {
    try { music = window.MusicKit && window.MusicKit.getInstance(); } catch (e) { music = null; }
    if (music && music.api) { clearInterval(look); found(); }
    else if (Date.now() - began > 40000) { clearInterval(look); send({ ev: "failed", error: "Apple Music's page didn't start. Check your internet, then try again." }); }
  }, 200);
})();
