// Runs inside Apple's own music.apple.com, before the page's scripts. It uses the page's player as it is:
// whoever signs in there is signed in here, and lamp needs no key of its own.
// Rust → page: window.__lamp({cmd, id?, req?, value?})   page → Rust: window.ipc.postMessage(JSON)
(() => {
  if (window.top !== window || location.hostname !== "music.apple.com" || window.__lamp) return;
  const send = (o) => { try { window.ipc.postMessage(JSON.stringify(o)); } catch (e) {} };
  let music = null;

  // Apple's songs are locked, and on Windows two kinds of lock fit them. With Microsoft's, which the page takes when the
  // browser is called Edge, the sound goes to the speakers by a way of its own and nothing on the page can hear or change
  // it. With Google's it comes through the page, like in Chrome. So the page gets Google's, unless this PC can't do that.
  const LOCK = "lamp.lock", stored = (k, v) => { try { if (v === undefined) return localStorage.getItem(k); localStorage.setItem(k, v); } catch (e) {} return null; };
  const KEYS = [{ initDataTypes: ["cenc", "keyids"], audioCapabilities: [{ contentType: 'audio/mp4; codecs="mp4a.40.2"' }] }];
  const ask = navigator.requestMediaKeySystemAccess ? navigator.requestMediaKeySystemAccess.bind(navigator) : () => Promise.reject(new Error("no locks here"));
  let google = / Edg\//.test(navigator.userAgent) && stored(LOCK) !== "any";
  if (google) {
    const name = navigator.userAgent.replace(/ Edg\/\S+/, ""), put = (o, k, get) => { try { Object.defineProperty(o, k, { get, configurable: true }); } catch (e) {} };
    put(Navigator.prototype, "userAgent", () => name); put(Navigator.prototype, "appVersion", () => name.replace(/^Mozilla\//, ""));
    if (window.NavigatorUAData) { const was = Object.getOwnPropertyDescriptor(NavigatorUAData.prototype, "brands"); if (was) put(NavigatorUAData.prototype, "brands", function () { return was.get.call(this).filter((b) => !/edge/i.test(b.brand)); }); }
    navigator.requestMediaKeySystemAccess = (k, c) => (/playready/i.test(k) ? Promise.reject(new DOMException("Unsupported keySystem or supportedConfigurations.", "NotSupportedError")) : ask(k, c));
    ask("com.widevine.alpha", KEYS).catch(() => giveUp("not on this PC"));
  }
  // songs didn't start that way: back to how the page would do it by itself. Once one has played, it's not the lock's fault
  function giveUp(why) {
    if (!google || stored(LOCK) === "google") return false;
    google = false; stored(LOCK, "any");
    send({ ev: "heard", way: "microsoft's lock", why }); send({ ev: "deaf", restarting: true });
    setTimeout(() => location.reload(), 150);
    return true;
  }

  // Lamp only listens when the equalizer or the visuals want it, and a PC where that made silence is remembered.
  const DEAF = "lamp.deaf2";
  let deaf = false; try { deaf = Date.now() - (+localStorage.getItem(DEAF) || 0) < 30 * 86400000; } catch (e) {}
  const sound = lampSound(send, () => { try { localStorage.setItem(DEAF, String(Date.now())); } catch (e) {} send({ ev: "deaf", restarting: true }); setTimeout(() => location.reload(), 150); }, 3500);
  let told = false;
  setInterval(() => {
    const v = [...document.querySelectorAll("audio,video")].find((m) => !m.paused && m.readyState >= 3);
    sound.pace(v);
    // a preview comes straight from another address, and a page never hears those
    if (deaf || !v || /^https?:/.test(v.currentSrc || "")) return;
    if (sound.wanted()) sound.tap(v);
    sound.watch(v);
    if (!told && sound.hears()) { told = true; send({ ev: "heard", way: google ? "google's lock" : "microsoft's lock", why: "" }); }
  }, 400);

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
      artwork: art(a, 1000),
    };
  }
  const api = async (path, query) => (await music.api.music(path, query || {})).data;
  async function allPages(path, max, query) {
    let out = [], offset = 0;
    while (out.length < max) {
      let d;
      try { d = await api(path, { limit: 100, offset, ...query }); } catch (e) { if (out.length) break; throw e; }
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
  const card = (x) => { const a = x.attributes || {}; return { id: x.id, name: a.name || "", artist: a.artistName || "", artwork: art(a, 600), year: a.releaseDate ? parseInt(a.releaseDate, 10) || null : null, single: !!a.isSingle }; };
  const same = (a, b) => String(a || "").toLowerCase().replace(/ - (single|ep)$/, "").trim() === String(b || "").toLowerCase().replace(/ - (single|ep)$/, "").trim();
  async function findId(type, name, artist) {
    const d = await api("/v1/catalog/{{storefrontId}}/search", { term: artist ? `${name} ${artist}` : name, types: type, limit: 10 });
    const all = ((d.results[type] || {}).data) || [], by = (x) => !artist || (x.attributes.artistName || "").toLowerCase().includes(artist.toLowerCase());
    const hit = all.find((x) => same(x.attributes.name, name) && by(x)) || all.find((x) => x.attributes.name.toLowerCase().startsWith(name.toLowerCase()) && by(x));
    if (!hit) throw new Error("not on Apple Music");
    return hit.id;
  }
  // Apple's player counts whole seconds; the sound it plays knows better
  const exact = () => {
    const t = music.currentPlaybackTime || 0, m = music.isPlaying && [...document.querySelectorAll("audio,video")].find((m) => !m.paused && m.readyState >= 2 && Math.abs(m.currentTime - t) < 1.6);
    return m ? m.currentTime : t;
  };
  // "Favourite Songs" is a playlist to Apple, with a tag on it
  const playlists = () => allPages("/v1/me/library/playlists", 300, { "extend[library-playlists]": "tags" }).catch(() => allPages("/v1/me/library/playlists", 300));
  const starred = (p) => { const a = p.attributes || {}; return !!(a.tags && a.tags.includes("favorited")) || (!a.canEdit && /^(favou?rite songs|الأغاني المفضلة|الأغاني المفضّلة)$/i.test(a.name || "")); };
  const handlers = {
    artist: async (c) => {
      const id = await findId("artists", c.value);
      const d = (await api(`/v1/catalog/{{storefrontId}}/artists/${id}`, { views: "top-songs,full-albums,singles" })).data[0], v = d.views || {};
      const of = (k) => ((v[k] || {}).data) || [];
      return { name: d.attributes.name, artwork: art(d.attributes, 600), tracks: of("top-songs").map(track), albums: of("full-albums").concat(of("singles")).map(card) };
    },
    album: async (c) => {
      const id = await findId("albums", c.value.name, c.value.artist);
      const d = (await api(`/v1/catalog/{{storefrontId}}/albums/${id}`)).data[0];
      return { ...card(d), tracks: (((d.relationships || {}).tracks || {}).data || []).filter((t) => t.type !== "music-videos").map(track) };
    },
    search: (c) => songs(c.value),
    // the words of a song, timed one by one where Apple has that; only for people with a subscription
    lyrics: async (c) => {
      for (const kind of ["syllable-lyrics", "lyrics"]) {
        try { const d = (await api(`/v1/catalog/{{storefrontId}}/songs/${encodeURIComponent(c.id)}/${kind}`)).data; const t = d && d[0] && d[0].attributes && d[0].attributes.ttml; if (t) return t; } catch (e) {}
      }
      return "";
    },
    // more by the same artist
    mix: async (c) => (await songs(c.value)).filter((t) => t.id !== c.id),
    // the songs with a star, the newest first, as in Apple's own app; without that playlist, everything in the library
    liked: async () => {
      const list = (await playlists()).find(starred), dated = (x) => ({ ...track(x), added: Date.parse((x.attributes || {}).dateAdded || "") || null });
      const ask = async (path, max) => {
        for (const q of [{ sort: "-dateAdded", "extend[library-songs]": "dateAdded" }, { "extend[library-songs]": "dateAdded" }, {}]) { try { return await allPages(path, max, q); } catch (e) { if (!Object.keys(q).length) throw e; } }
      };
      let out = [];
      if (list) out = (await ask(`/v1/me/library/playlists/${encodeURIComponent(list.id)}/tracks`, 5000).catch(() => [])).map(dated);
      if (!out.length) out = (await ask("/v1/me/library/songs", 2000)).map(dated);
      return out.length && out.every((t) => t.added) ? out.sort((a, b) => b.added - a.added) : out;
    },
    playlists: async () => (await playlists()).filter((p) => !starred(p)).map((p) => ({ id: p.id, name: (p.attributes || {}).name || "", artwork: art(p.attributes, 600) })),
    // Apple's own Home: rows it puts together for whoever is signed in
    picks: async () => {
      const d = (await api("/v1/me/recommendations", { limit: 30 })).data || [], say = (x) => (x && (x.stringForDisplay || x)) || "";
      return d.map((r) => {
        const a = r.attributes || {}, items = (((r.relationships || {}).contents || {}).data) || [];
        return { title: String(say(a.title)), over: String(say(a.reason)), items: items.filter((x) => /^(library-)?(albums|playlists)$/.test(x.type || "") && x.attributes).map((x) => ({ ...card(x), list: /playlists$/.test(x.type), by: x.attributes.curatorName || x.attributes.artistName || "" })) };
      }).filter((r) => r.title && r.items.length);
    },
    // an empty playlist answers "not found"; Apple's own playlists start with "pl."
    playlistTracks: async (c) => (await allPages(`/v1/${/^pl\./.test(c.id) ? "catalog/{{storefrontId}}" : "me/library"}/playlists/${encodeURIComponent(c.id)}/tracks`, 500).catch((e) => { if (/404|not.?found/i.test(String(e && (e.message || e.name || e)))) return []; throw e; })).map(track),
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

  // Who you are comes in after the sign-in itself: until then the page takes you for someone in the US without a
  // subscription, and Apple hands out previews or refuses the song. So nothing plays or loads before this is done.
  const mark = (k, v) => { try { if (v === undefined) return sessionStorage.getItem(k); sessionStorage.setItem(k, v); } catch (e) {} return null; };
  const systems = async () => {
    const got = [];
    for (const [n, k] of [["widevine", "com.widevine.alpha"], ["playready", "com.microsoft.playready"], ["fairplay", "com.apple.fps"]]) {
      try { await ask(k, [{ initDataTypes: ["cenc", "skd"], audioCapabilities: [{ contentType: 'audio/mp4; codecs="mp4a.40.2"' }] }]); got.push(n); } catch (e) {}
    }
    return got;
  };
  let settled = false, settling = false, active = null;
  async function settle() {
    if (settled || settling) return;
    settling = true;
    let me = null, why = "";
    for (let i = 0; i < 4 && !me; i++) {
      try { me = await music.me(); } catch (e) { why = String((e && (e.message || e.name)) || e); await new Promise((r) => setTimeout(r, 1200)); }
    }
    const sub = (me && me.subscription) || {}, store = String(sub.storefront || "").toLowerCase(), here = (location.pathname.split("/")[1] || "").toLowerCase();
    active = me ? !!sub.active : null;
    const drm = await systems();
    send({ ev: "note", text: `account: ${me ? (sub.active ? "subscribed" : "no active subscription") : "didn't load (" + why + ")"}, store ${store || "?"}, page ${here || "?"}, unlocks with ${drm.join(" ") || "nothing"}, player ${music.browserSupportsVideoDrm ? "can" : "can't"} play full songs` });
    // the page belongs to another country, missed your account, or looked for the unlocking part before it was there: once more
    const move = /^[a-z]{2}$/.test(store) && store !== here, again = !me || (drm.length > 0 && music.browserSupportsVideoDrm === false);
    if ((move && mark("lamp-store") !== store) || (again && !mark("lamp-again"))) {
      if (move) mark("lamp-store", store);
      if (again) mark("lamp-again", "1");
      location.replace(`https://music.apple.com/${/^[a-z]{2}$/.test(store) ? store : here || "us"}/new`);
      return; // still settling, on purpose
    }
    if (store && music.storefrontId !== store) { try { music.storefrontId = store; } catch (e) {} }
    settling = false;
    settled = true;
  }

  let want = null, first = null, ended = false, volume = null;
  // `first`: the page's own id for lamp's song, known once Apple has really loaded it. Until then everything the player
  // says is still about the song before. `next`: what lamp plays after this, lined up so it starts at once.
  let next = null, turn = 0, busy = Promise.resolve();
  function moved(it) {
    if (!want || ended || first === null || !it || it.id === first) return false;
    const now = idOf(it);
    if (next && (now === next || it.id === next)) {
      const was = want;
      want = next; first = it.id; next = null;
      send({ ev: "ended", id: was, next: want });
      return true;
    }
    ended = true; next = null;
    music.pause();
    send({ ev: "ended", id: want });
    return true;
  }
  function finished() {
    if (!want || ended || first === null) return;
    const was = want, t = turn;
    const over = () => { if (was === want && t === turn && !ended) { ended = true; next = null; send({ ev: "ended", id: was }); } };
    // with a song lined up, Apple says "ended" on its way to it
    if (next) setTimeout(over, 2500); else over();
  }
  window.__lamp = async (c) => {
    const answer = (o) => { if (c.req) send({ ev: "result", req: c.req, ...o }); };
    if (c.cmd === "eq") { if (deaf && c.on) send({ ev: "deaf" }); return void sound.eq(c); }
    if (c.cmd === "warp") { sound.warp(c); return void sound.pace([...document.querySelectorAll("audio,video")].find((m) => !m.paused)); }
    if (c.cmd === "space") return void sound.space(c);
    if (c.cmd === "look") return void sound.look(!!c.value);
    if (c.cmd === "last") return void sound.last(+c.value || 0.45);
    if (c.cmd === "volume") volume = Math.max(0, Math.min(1, +c.value || 0));
    if (!music && c.cmd === "signIn") return kept.set("1"); // as soon as it has started
    if (!music) return answer({ ok: false, error: "Apple Music is still starting" });
    try {
      switch (c.cmd) {
        case "play":
          if (c.id === want && !ended && first !== null && music.isPlaying && (music.currentPlaybackTime || 0) < 4) return; // it went there by itself
          {
            const t = ++turn, ready = next === c.id && first !== null;
            want = c.id; first = null; ended = false; next = null;
            try { music.autoplayEnabled = false; music.repeatMode = 0; music.shuffleMode = 0; } catch (e) {}
            let there = false;
            // two songs asked for at once leave Apple's player with neither: one at a time, and only the latest
            const before = busy; let free; busy = new Promise((r) => { free = r; });
            await before;
            try {
            if (t !== turn) return;
            if (ready) { try { await music.skipToNextItem(); there = idOf(music.nowPlayingItem) === c.id; } catch (e) {} }
            if (t !== turn) return;
            for (let go = 0; go < 2 && !there && t === turn; go++) {
              await music.setQueue({ song: c.id, startPlaying: true });
              for (let i = 0; i < 40 && !music.nowPlayingItem && t === turn; i++) {
                await new Promise((r) => setTimeout(r, 50));
                if (i === 8 && !music.nowPlayingItem) music.play().catch(() => {}); // it has the song but didn't start
              }
              there = !!music.nowPlayingItem;
            }
            } finally { free(); }
            if (t !== turn) return;
            first = music.nowPlayingItem ? music.nowPlayingItem.id : null;
          }
          if (volume !== null) music.volume = volume;
          return;
        // the song after this one (or none: stop at the end)
        case "ahead":
          if (!c.id || first === null || ended) { next = null; music.continuous = false; return; }
          if (next === c.id) return;
          music.continuous = true;
          { const t = turn; try { await music.playNext({ song: c.id }, true); if (t === turn) next = c.id; } catch (e) { next = null; music.continuous = false; } }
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
      else if (c.cmd === "play" && c.id === want) { if (!/restrict|unavail|not.?found|network|authori/i.test(error) && giveUp(error)) return; send({ ev: "trouble", id: c.id, error }); }
      else if (c.cmd === "signIn") { signing = 0; send({ ev: "refused", error }); }
    }
  };

  async function found() {
    let lastState = null;
    music.addEventListener("playbackStateDidChange", (e) => {
      const s = e && e.state !== undefined ? e.state : music.playbackState;
      // MusicKit.PlaybackStates: ended 5, completed 10
      if ((s === 5 || s === 10) && s !== lastState) finished();
      lastState = s;
    });
    music.addEventListener("nowPlayingItemDidChange", () => moved(music.nowPlayingItem));
    if (volume !== null) music.volume = volume;
    setInterval(() => {
      const asking = !!signing && !!panel();
      watchSignIn(asking);
      if (music.isAuthorized) settle(); else if (!settling) settled = false;
      const it = music.nowPlayingItem, dur = music.currentPlaybackDuration || 0;
      // Apple's player moving on by itself is the end of lamp's song
      if (music.isPlaying) moved(it);
      const mine = first !== null && !!it && it.id === first;
      if (google && mine && music.isPlaying && active) {
        if (it.playbackType === 1) { if (giveUp("only a preview")) return; }
        else if ((music.currentPlaybackTime || 0) > 4 && stored(LOCK) !== "google") stored(LOCK, "google");
      }
      send({
        ev: "time", id: want, pos: mine ? exact() : 0, dur: mine ? dur : 0, playing: mine && !!music.isPlaying, authorized: !!music.isAuthorized && settled, asking,
        // what the player itself says it got: 1 is a preview, 2 and 3 are the whole song
        preview: !!(mine && music.isPlaying && it.playbackType === 1), active,
      });
    }, 500);
    if (kept.get() && !music.isAuthorized) { kept.set(null); window.__lamp({ cmd: "signIn" }); return; }
    kept.set(null);
    systems().then((d) => send({ ev: "note", text: `page: unlocks with ${d.join(" ") || "nothing"}, player ${music.browserSupportsVideoDrm ? "can" : "can't"} play full songs` }));
    if (music.isAuthorized) await settle();
    if (settling) return; // going to the right page first
    send({ ev: "ready", authorized: !!music.isAuthorized && settled });
  }
  const began = Date.now();
  const look = setInterval(() => {
    try { music = window.MusicKit && window.MusicKit.getInstance(); } catch (e) { music = null; }
    if (music && music.api) { clearInterval(look); found(); }
    else if (Date.now() - began > 40000) { clearInterval(look); send({ ev: "failed", error: "Apple Music's page didn't start. Check your internet, then try again." }); }
  }, 200);
})();
