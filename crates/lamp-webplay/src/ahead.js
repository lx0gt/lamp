// The page fetches a song well before it's heard. This listens to what has arrived, so the visuals know what's coming:
// ten times a second how loud each part of the sound is, on the same scale as sound.js. Nothing of the song is kept.
const lampAhead = (send) => {
  const N = 4096, RATE = 48000, STEP = 0.1, shelves = new Map(), kinds = new WeakMap();
  const edge = (k) => 34 * Math.pow(15000 / 34, k / 32);
  const bands = Array.from({ length: 32 }, (_, k) => { const hz = RATE / N, a = Math.max(1, Math.floor(edge(k) / hz)); return [a, Math.max(a + 1, Math.ceil(edge(k + 1) / hz))]; });
  const win = Float32Array.from({ length: N }, (_, i) => 0.42 - 0.5 * Math.cos((2 * Math.PI * i) / N) + 0.08 * Math.cos((4 * Math.PI * i) / N)); // what the browser's own analyser uses
  const cs = Float32Array.from({ length: N / 2 }, (_, i) => Math.cos((2 * Math.PI * i) / N)), sn = Float32Array.from({ length: N / 2 }, (_, i) => Math.sin((2 * Math.PI * i) / N));
  const re = new Float32Array(N), im = new Float32Array(N), rev = new Uint16Array(N);
  for (let i = 0; i < N; i++) { let r = 0; for (let b = 0; b < 12; b++) r |= ((i >> b) & 1) << (11 - b); rev[i] = r; }
  function hear(pcm, end, out) {
    for (let i = 0; i < N; i++) { const k = end - N + i; re[rev[i]] = k >= 0 && k < pcm.length ? pcm[k] * win[i] : 0; im[i] = 0; }
    for (let s = 1; s < N; s <<= 1) for (let j = 0, w = N / 2 / s; j < s; j++) { const c = cs[j * w], d = -sn[j * w]; for (let i = j; i < N; i += s << 1) { const x = re[i + s] * c - im[i + s] * d, y = re[i + s] * d + im[i + s] * c; re[i + s] = re[i] - x; im[i + s] = im[i] - y; re[i] += x; im[i] += y; } }
    for (let k = 0; k < 32; k++) { let m = 0; for (let i = bands[k][0]; i < bands[k][1]; i++) m = Math.max(m, re[i] * re[i] + im[i] * im[i]); out[k] = Math.max(out[k], Math.max(0, Math.min(255, Math.round(((10 * Math.log10(m / N / N + 1e-20) + 100) / 70) * 255)))); }
  }
  // and up close, a hundred times a second: how strong the kick, the middle and the hiss are (the same filters as lamp-core's fine.rs)
  function poles(hz, q, high) {
    const w = 2 * Math.PI * hz / RATE, a = Math.sin(w) / 2 / q, c = Math.cos(w), k = high ? 1 + c : 1 - c, n = 1 + a;
    return [k / 2 / n, (high ? -k : k) / n, k / 2 / n, -2 * c / n, (1 - a) / n, 0, 0];
  }
  function close(pcm, skip) {
    const G = RATE / 100, n = Math.floor((pcm.length - skip) / G), out = new Array(Math.max(0, n) * 3), lead = Math.min(4800, pcm.length);
    [[poles(110, 0.541, false), poles(110, 1.307, false)], [poles(300, 0.707, true), poles(2500, 0.707, false)], [poles(5000, 0.707, true)]].forEach((fs, b) => {
      const run = (x) => { for (let j = 0; j < fs.length; j++) { const f = fs[j], y = f[0] * x + f[5]; f[5] = f[1] * x - f[3] * y + f[6]; f[6] = f[2] * x - f[4] * y; x = y; } return x; };
      for (let i = lead - 1; i > 0; i--) run(pcm[i]); // so it doesn't start with a jolt
      for (let i = 0; i < skip; i++) run(pcm[i]);
      for (let c = 0; c < n; c++) { let s = 0; for (let i = skip + c * G, e = i + G; i < e; i++) { const y = run(pcm[i]); s += y * y; } out[c * 3 + b] = Math.max(0, Math.min(250, Math.round((10 * Math.log10(s / G + 1e-12) + 80) / 0.4))); }
    });
    return out;
  }
  // where the next piece of the song starts, and when it's played: WebM's clusters, or MP4's fragments
  const u32 = (b, i) => ((b[i] << 24) | (b[i + 1] << 16) | (b[i + 2] << 8) | b[i + 3]) >>> 0;
  function piece(b, from, mp4) {
    for (let i = from; i + 16 < b.length; i++) {
      if (mp4 ? b[i + 4] === 0x6d && b[i + 5] === 0x6f && b[i + 6] === 0x6f && b[i + 7] === 0x66 : b[i] === 0x1f && b[i + 1] === 0x43 && b[i + 2] === 0xb6 && b[i + 3] === 0x75) return i;
    }
    return -1;
  }
  const find = (b, name, to) => { const n = [...name].map((c) => c.charCodeAt(0)); for (let i = 4; i < to - 4; i++) if (b[i] === n[0] && b[i + 1] === n[1] && b[i + 2] === n[2] && b[i + 3] === n[3]) return i; return -1; };
  function starts(b, i, k) {
    if (k.mp4) {
      const t = find(b.subarray(i, i + 4096), "tfdt", Math.min(4096, b.length - i)); if (t < 0) return -1;
      const p = i + t + 4; return (b[p] ? u32(b, p + 4) * 4294967296 + u32(b, p + 8) : u32(b, p + 4)) / k.scale;
    }
    let p = i + 4; p += Math.clz32(b[p]) - 23; // past its size
    for (let n = 0; n < 6 && p + 10 < b.length; n++) { // its time is one of the first things in it
      const len = b[p + 1] & 0x7f; if (b[p] === 0xe7) { let t = 0; for (let j = 0; j < len; j++) t = t * 256 + b[p + 2 + j]; return t / 1000; }
      p += 2 + len;
    }
    return -1;
  }
  const join = (a, b) => { const o = new Uint8Array(a.length + b.length); o.set(a); o.set(b, a.length); return o; };
  let busy = Promise.resolve();
  function listen(shelf, k, from, to, at) {
    const data = join(k.head, k.rest.subarray(from, to)).buffer;
    busy = busy.then(async () => {
      try {
        const got = await new OfflineAudioContext(1, 1, RATE).decodeAudioData(data), n = got.numberOfChannels, l = got.getChannelData(0), r = n > 1 ? got.getChannelData(1) : null;
        const pcm = new Float32Array(l.length); for (let i = 0; i < pcm.length; i++) pcm[i] = r ? (l[i] + r[i]) * 0.5 : l[i];
        const first = Math.ceil(at / STEP), s = [], cells = Math.floor((at + pcm.length / RATE) / STEP) - first;
        for (let c = 0; c < cells; c++) {
          const out = new Array(32).fill(0), t = (first + c) * STEP - at;
          hear(pcm, Math.round((t + STEP * 0.6) * RATE), out); hear(pcm, Math.round((t + STEP * 1.1) * RATE), out);
          s.push(...out); if (c % 25 === 24) await new Promise((r) => setTimeout(r, 0)); // never in the page's way
        }
        const from = Math.ceil(at * 100 - 1e-6) / 100, f = close(pcm, Math.round((from - at) * RATE));
        if (s.length) shelf.ready.push({ at: first * STEP, s, n: from, f });
      } catch (e) { shelf.bad = (shelf.bad || 0) + 1; }
    });
  }
  function feed(buf, k, data) {
    const shelf = shelves.get(k.source); if (!shelf || shelf.bad > 2) return;
    let b = data instanceof ArrayBuffer ? new Uint8Array(data) : new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
    const fresh = k.mp4 ? b.length > 8 && b[4] === 0x66 && b[5] === 0x74 && b[6] === 0x79 && b[7] === 0x70 : b[0] === 0x1a && b[1] === 0x45 && b[2] === 0xdf && b[3] === 0xa3;
    if (fresh) { k.head = null; k.rest = new Uint8Array(0); } // the start of a file: what comes needs it to be read
    k.rest = join(k.rest, b);
    if (!k.head) {
      const i = piece(k.rest, 0, k.mp4); if (i < 0) { if (k.rest.length > 1e6) k.rest = new Uint8Array(0); return; }
      k.head = k.rest.slice(0, i); k.rest = k.rest.slice(i);
      if (k.mp4) { const m = find(k.head, "mdhd", k.head.length); k.scale = m < 0 ? 44100 : u32(k.head, m + 4 + (k.head[m + 4] ? 20 : 12)) || 44100; }
    }
    // whole pieces only, a few seconds at a time
    let from = piece(k.rest, 0, k.mp4), done = -1; if (from < 0) { if (k.rest.length > 4e6) k.rest = new Uint8Array(0); return; }
    for (;;) {
      let to = piece(k.rest, from + 8, k.mp4), last = false;
      if (to < 0) { to = whole(k, from); last = true; }
      if (to < 0) break;
      const t = starts(k.rest, from, k); if (t >= 0 && buf.timestampOffset < 0.5) listen(shelf, k, from, to, t);
      done = to; if (last) break; from = to;
    }
    if (done > 0) k.rest = k.rest.slice(done);
  }
  // the end of a piece that says how long it is, if all of it is here
  function whole(k, i) {
    const b = k.rest;
    if (k.mp4) { const a = i + u32(b, i); if (a + 8 > b.length) return -1; const e = a + u32(b, a); return e <= b.length ? e : -1; }
    const n = Math.clz32(b[i + 4]) - 23; let len = b[i + 4] & (0xff >> n), open = len === (0xff >> n); if (i + 4 + n > b.length) return -1;
    for (let j = 1; j < n; j++) { len = len * 256 + b[i + 4 + j]; open = open && b[i + 4 + j] === 0xff; }
    const e = i + 4 + n + len; return !open && e <= b.length ? e : -1;
  }
  try {
    const add = MediaSource.prototype.addSourceBuffer, put = SourceBuffer.prototype.appendBuffer, url = URL.createObjectURL;
    URL.createObjectURL = function (o) { const u = url.apply(this, arguments); if (o instanceof MediaSource) { if (shelves.size > 6) shelves.delete(shelves.keys().next().value); shelves.set(o, { url: u, ready: [] }); } return u; };
    MediaSource.prototype.addSourceBuffer = function (type) { const b = add.apply(this, arguments); if (/^audio\//.test(type)) kinds.set(b, { source: this, mp4: /mp4/.test(type), head: null, rest: new Uint8Array(0), scale: 44100 }); return b; };
    SourceBuffer.prototype.appendBuffer = function (data) { const k = kinds.get(this); if (k) try { feed(this, k, data); } catch (e) {} return put.apply(this, arguments); };
  } catch (e) {}
  // hand over what's known of the song in this element
  return (v, id) => { for (const s of shelves.values()) if (s.url === v.currentSrc || s.url === v.src) while (s.ready.length) send({ ev: "ahead", id, ...s.ready.shift() }); };
};
