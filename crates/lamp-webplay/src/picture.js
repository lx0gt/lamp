// The picture of a music video: as sharp as the screen can show, and without black bars that are part of the video.
const lampPicture = (send) => {
  const TALL = { highres: 4320, hd2880: 2880, hd2160: 2160, hd1440: 1440, hd1080: 1080, hd720: 720, large: 480, medium: 360, small: 240, tiny: 144 };
  let on = false, whole = false, zoom = 1, small = false;

  // ---- sharp ----
  // Left alone, YouTube goes by how big its player was when the video started, and lamp's was out of sight and small.
  let of = "", most = Infinity, asked = "", at = 0, dry = 0, said = "";
  function sharp(p, v, id) {
    if (!p || !p.getAvailableQualityLevels || !p.setPlaybackQualityRange) return;
    if (!on) { if (asked) { asked = ""; try { p.setPlaybackQualityRange("auto", "auto"); } catch (e) {} } return; }
    if (id !== of) { of = id; most = Infinity; asked = ""; dry = 0; }
    let has = [], now = "";
    try { has = p.getAvailableQualityLevels().filter((q) => TALL[q]).sort((a, b) => TALL[a] - TALL[b]); now = p.getPlaybackQuality ? p.getPlaybackQuality() : ""; } catch (e) {}
    if (!has.length) return;
    // it keeps running dry: the line can't carry this much, so one size smaller for this video
    dry = !v.paused && v.readyState < 3 && !v.seeking ? dry + 1 : Math.max(0, dry - 0.1);
    if (dry > 7 && TALL[asked] > 480) { most = TALL[asked] - 1; dry = 0; asked = ""; }
    const need = small ? 240 : Math.max(1080, innerHeight * (window.devicePixelRatio || 1)), can = has.filter((q) => TALL[q] <= most);
    const pick = can.find((q) => TALL[q] >= need * 0.95) || can[can.length - 1] || has[0];
    if (pick !== asked || (now && now !== pick && TALL[now] && Date.now() - at > 8000)) {
      asked = pick; at = Date.now();
      try { p.setPlaybackQualityRange(pick, pick); if (p.setPlaybackQuality) p.setPlaybackQuality(pick); } catch (e) {}
    }
    const s = id + " " + v.videoHeight + " " + pick;
    if (v.videoHeight && s !== said) { said = s; send({ ev: "sharp", id, tall: v.videoHeight, want: TALL[pick], best: TALL[has[has.length - 1]] }); }
  }

  // ---- no bars ----
  // Look at the picture small, now and then: rows (or columns) at both edges that stay black while the rest is lit are
  // bars. Anything that ever lights up there, a subtitle say, isn't one. Kept by video, so it's right at once next time.
  const KEEP = "lamp.bars", FULL = [0, 0, 1, 1];
  const kept = () => { try { return JSON.parse(localStorage.getItem(KEEP) || "{}"); } catch (e) { return {}; } };
  let cv = null, ctx = null, seen = { id: null }, box = FULL, blind = false;
  function edges(d, w, h) {
    const row = new Uint16Array(h), col = new Uint16Array(w); let sum = 0;
    for (let y = 0, i = 0; y < h; y++) for (let x = 0; x < w; x++, i += 4) { const l = d[i] * 0.3 + d[i + 1] * 0.59 + d[i + 2] * 0.11; sum += l; if (l > 26) { row[y]++; col[x]++; } }
    return { row, col, mean: sum / (w * h) };
  }
  // how much of one side is bar, 0 if there's none on both sides alike
  function pair(most, across) {
    const n = most.length, lit = (i) => most[i] > across * 0.02; let a = 0, b = 0;
    while (a < n && !lit(a)) a++;
    while (b < n && !lit(n - 1 - b)) b++;
    if (a < n * 0.018 || b < n * 0.018 || Math.abs(a - b) > Math.max(2, n * 0.02) || a + b > n * 0.62) return [0, 1];
    // a real picture starts at once over most of its width; a lamp in a dark room doesn't
    const wide = (i, k) => Math.max(most[i], most[i + k], most[i + 2 * k]) > across * 0.45;
    if (!wide(a, 1) || !wide(n - 1 - b, -1)) return [0, 1];
    return [(a + 0.6) / n, 1 - (b + 0.6) / n];
  }
  function bars(v, id) {
    if (blind || !v.videoWidth) return;
    if (seen.id !== id) { const k = kept()[id]; seen = { id, n: 0, at: 0, row: null, col: null }; box = k && k.length === 4 ? k : FULL; fit(v); }
    const now = performance.now();
    if (v.paused || v.seeking || now - seen.at < (seen.n < 24 ? 420 : 5000)) return;
    seen.at = now;
    const w = 160, h = Math.max(60, Math.min(284, Math.round(160 * v.videoHeight / v.videoWidth)));
    try {
      if (!cv) { cv = document.createElement("canvas"); ctx = cv.getContext("2d", { willReadFrequently: true }); }
      if (cv.width !== w || cv.height !== h) { cv.width = w; cv.height = h; seen.row = null; seen.n = 0; }
      ctx.drawImage(v, 0, 0, w, h);
      const e = edges(ctx.getImageData(0, 0, w, h).data, w, h);
      if (e.mean < 14) return; // a dark moment says nothing
      if (!seen.row) { seen.row = e.row; seen.col = e.col; } else { for (let i = 0; i < h; i++) seen.row[i] = Math.max(seen.row[i], e.row[i]); for (let i = 0; i < w; i++) seen.col[i] = Math.max(seen.col[i], e.col[i]); }
      if (++seen.n < 8) return;
      const [t, b] = pair(seen.row, w), [l, r] = pair(seen.col, h), nb = [l, t, r, b];
      if (nb.some((x, i) => Math.abs(x - box[i]) > 0.004)) {
        box = nb; fit(v, true);
        const k = kept(), all = Object.keys(k); delete k[id]; if (all.length > 300) delete k[all[0]];
        if (nb.some((x, i) => x !== FULL[i])) k[id] = nb.map((x) => +x.toFixed(4));
        localStorage.setItem(KEEP, JSON.stringify(k));
      }
    } catch (e) { blind = true; }
  }

  // ---- and put where it belongs ----
  function place(vw, vh, W, H, b, whole, zoom) {
    const s0 = Math.min(W / vw, H / vh), s = (whole ? Math.max : Math.min)(W / (vw * (b[2] - b[0])), H / (vh * (b[3] - b[1]))) * zoom;
    return [-((b[0] + b[2]) / 2 - 0.5) * vw * s, -((b[1] + b[3]) / 2 - 0.5) * vh * s, s / s0];
  }
  let was = "", soft = 0, shape = "";
  function fit(v, gently) {
    if (!v || !v.videoWidth || !innerWidth) return;
    // lamp makes its frame the shape of the picture
    if (on) { const a = v.videoWidth * (box[2] - box[0]) / (v.videoHeight * (box[3] - box[1])), t = seen.id + " " + a.toFixed(2); if (t !== shape) { shape = t; send({ ev: "shape", id: seen.id, a: +a.toFixed(3) }); } }
    const [x, y, k] = place(v.videoWidth, v.videoHeight, innerWidth, innerHeight, box, whole, zoom);
    if (gently) soft = Date.now() + 700;
    const css = Math.abs(k - 1) < 0.002 && Math.abs(x) + Math.abs(y) < 0.5 ? "" :
      `html.lamp-video #movie_player video, html.lamp-video canvas.lamp-smooth { transform: translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) scale(${k.toFixed(4)}) !important; transform-origin: 50% 50% !important;${Date.now() < soft ? " transition: transform .6s cubic-bezier(.3,0,.1,1) !important;" : ""} }`;
    if (css === was) return;
    was = css;
    let st = document.getElementById("lamp-fit"); if (!st) { st = document.createElement("style"); st.id = "lamp-fit"; (document.head || document.documentElement).appendChild(st); }
    st.textContent = css;
  }
  addEventListener("resize", () => { const v = document.querySelector("#movie_player video"); if (on) fit(v); });

  return {
    // twice a second, with the player and the video that shows
    watch(show, p, v, id) { on = show; if (!v) return; sharp(p, v, id); if (!on) shape = ""; else { bars(v, id); fit(v); } },
    set(w, z, s) { whole = !!w; small = !!s; const g = z !== zoom; zoom = Math.max(1, Math.min(2, z || 1)); fit(document.querySelector("#movie_player video"), g); },
    box: () => box,
    tools: { edges, pair, place, box: () => box },
  };
};
