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

  let wantPlaying = true, endedSent = false, lastId = null, volume = null;
  const id = () => new URLSearchParams(location.search).get("v");

  // YouTube Music would move on to its own next song; lamp owns the queue, so stop at the end and say so.
  document.addEventListener("ended", (e) => {
    if (e.target instanceof HTMLMediaElement && !endedSent) { endedSent = true; send({ ev: "ended", id: id() }); }
  }, true);
  document.addEventListener("playing", (e) => {
    const v = e.target;
    if (!(v instanceof HTMLMediaElement)) return;
    if (id() !== lastId) { lastId = id(); endedSent = false; }
    if (volume !== null) applyVolume(volume);
    if (!wantPlaying) v.pause();
  }, true);

  function applyVolume(x) {
    volume = x;
    const p = player(), v = video();
    try { if (p && p.setVolume) { p.setVolume(Math.round(x * 100)); if (x > 0 && p.unMute) p.unMute(); return; } } catch (e) {}
    if (v) v.volume = x;
  }

  setInterval(() => {
    const v = video();
    if (!v) { send({ ev: "time", id: id(), pos: 0, dur: 0, playing: false, ready: false }); return; }
    // ads: skip when YouTube allows, and keep them silent either way
    const ad = !!document.querySelector(".ad-showing, .ad-interrupting");
    if (ad) { v.muted = true; click(".ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button"); }
    else if (v.muted && volume !== 0) v.muted = false;
    // "Video paused. Continue watching?"
    click("ytmusic-you-there-renderer button, yt-confirm-dialog-renderer #confirm-button");
    if (wantPlaying && v.paused && !v.ended && v.readyState >= 2) v.play().catch(() => click("#play-pause-button"));
    send({ ev: "time", id: id(), pos: v.currentTime || 0, dur: isFinite(v.duration) ? v.duration : 0, playing: !v.paused, ready: v.readyState >= 2, ad,
           signedIn: !!document.querySelector("ytmusic-settings-button img, #avatar-btn") });
  }, 500);

  window.__lamp = (c) => {
    const v = video();
    if (c.cmd === "play") { wantPlaying = true; if (v) v.play().catch(() => click("#play-pause-button")); }
    else if (c.cmd === "pause") { wantPlaying = false; if (v) v.pause(); }
    else if (c.cmd === "seek" && v) v.currentTime = Math.max(0, +c.value || 0);
    else if (c.cmd === "volume") applyVolume(Math.max(0, Math.min(1, +c.value)));
  };
  send({ ev: "page", id: id() });
})();
