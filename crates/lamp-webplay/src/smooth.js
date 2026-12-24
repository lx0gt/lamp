// A slowed video has too few pictures a second. This makes the ones in between: it works out how everything moved from
// one picture to the next (small, coarse to fine, on the graphics card) and slides both along that way.
const lampSmooth = () => {
  const LEVELS = 5, W = 320;
  const HEAD = `#version 300 es
precision highp float; precision highp sampler2D; in vec2 uv; out vec4 o;`;
  const VERT = `#version 300 es
out vec2 uv; void main() { vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2); uv = p; gl_Position = vec4(p * 2. - 1., 0., 1.); }`;
  const SHADERS = {
    // the picture, small and grey
    small: `uniform sampler2D a; uniform vec2 px; void main() { float s = 0.; for (int i = -1; i <= 1; i++) for (int j = -1; j <= 1; j++) s += dot(texture(a, uv + vec2(i, j) * px / 3.).rgb, vec3(.3, .55, .15)); o = vec4(s / 9.); }`,
    // half that
    half_: `uniform sampler2D a; uniform vec2 px; void main() { vec2 d = px * .25; o = .25 * (texture(a, uv + d) + texture(a, uv - d) + texture(a, uv + vec2(d.x, -d.y)) + texture(a, uv + vec2(-d.x, d.y))); }`,
    // brightness and which way it slopes
    slope: `uniform sampler2D a; uniform vec2 px; float g(vec2 d) { return texture(a, uv + d * px).r; }
      void main() { o = vec4(g(vec2(0)), (g(vec2(1, 0)) - g(vec2(-1, 0))) * .375 + (g(vec2(1, 1)) - g(vec2(-1, 1)) + g(vec2(1, -1)) - g(vec2(-1, -1))) * .0625, (g(vec2(0, 1)) - g(vec2(0, -1))) * .375 + (g(vec2(1, 1)) - g(vec2(1, -1)) + g(vec2(-1, 1)) - g(vec2(-1, -1))) * .0625, 1.); }`,
    // one step closer to how far things went, seen from halfway between the two
    move: `uniform sampler2D a, b, f; uniform vec2 px; void main() { vec2 v = texture(f, uv).xy; float xx = 0., xy = 0., yy = 0., xt = 0., yt = 0.;
      for (int i = -3; i <= 3; i++) for (int j = -3; j <= 3; j++) { vec2 q = uv + vec2(i, j) * px; vec3 s = texture(a, q - v * .5).xyz, t = texture(b, q + v * .5).xyz; vec2 g = (s.yz + t.yz) * .5; float d = t.x - s.x, w = exp(-float(i * i + j * j) * .16) / (1. + 60. * d * d);
        xx += w * g.x * g.x; xy += w * g.x * g.y; yy += w * g.y * g.y; xt += w * g.x * d; yt += w * g.y * d; }
      float l = 2e-4; xx += l; yy += l; float k = xx * yy - xy * xy; vec2 d = -vec2(yy * xt - xy * yt, xx * yt - xy * xt) / k; o = vec4(v + clamp(d, -2., 2.) * px, 0., 1.); }`,
    // the odd one out goes along with its neighbours
    calm: `uniform sampler2D f; uniform vec2 px; void main() { vec2 c = texture(f, uv).xy, m = vec2(0.); for (int i = -1; i <= 1; i++) for (int j = -1; j <= 1; j++) m += texture(f, uv + vec2(i, j) * px).xy; m /= 9.; vec2 s = vec2(0.); float n = 0.;
      for (int i = -2; i <= 2; i++) for (int j = -2; j <= 2; j++) { vec2 v = texture(f, uv + vec2(i, j) * px).xy; vec2 d = (v - m) / px; float w = 1. / (1. + dot(d, d)); s += v * w; n += w; } o = vec4(s / n, 0., 1.); }`,
    // how much is left unexplained over the whole picture: a cut to something else
    cut: `uniform sampler2D a, b, f; void main() { float s = 0.; for (int i = 0; i < 16; i++) for (int j = 0; j < 9; j++) { vec2 q = (vec2(i, j) + .5) / vec2(16., 9.); vec2 v = texture(f, q).xy; s += abs(texture(a, q - v * .5).x - texture(b, q + v * .5).x); } o = vec4(s / 144.); }`,
    show: `uniform sampler2D a, b, f, c; uniform float t; void main() { vec2 q = vec2(uv.x, 1. - uv.y); float gone = smoothstep(.07, .12, texture(c, vec2(.5)).r); vec2 v = texture(f, q).xy * (1. - gone);
      vec3 x = texture(a, q - v * t).rgb, y = texture(b, q + v * (1. - t)).rgb; float d = dot(abs(x - y), vec3(.34)); float k = mix(t, smoothstep(.35, .65, t), smoothstep(.06, .22, d)); o = vec4(mix(x, y, mix(k, step(.5, t), gone)), 1.); }`,
  };
  let gl = null, cv = null, v = null, P = null, pics = [], n = 0, flow = [], cut = null, size = [0, 0], raf = 0, asked = 0, gap = 40, came = 0, bad = false, at = [0, 0];
  const make = (w, h, half) => { const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t); for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE); for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, gl.LINEAR);
    if (half) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, w, h, 0, gl.RGBA, gl.HALF_FLOAT, null); else gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, w, h);
    const f = half ? gl.createFramebuffer() : null; if (f) { gl.bindFramebuffer(gl.FRAMEBUFFER, f); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0); } return { t, f, w, h }; };
  function build(w, h) {
    if (!gl) {
      cv = document.createElement("canvas"); cv.className = "lamp-smooth";
      gl = cv.getContext("webgl2", { alpha: false, antialias: false, depth: false, desynchronized: true, powerPreference: "high-performance" });
      if (!gl || !gl.getExtension("EXT_color_buffer_float") && !gl.getExtension("EXT_color_buffer_half_float")) throw new Error("no graphics for it");
      cv.addEventListener("webglcontextlost", () => { bad = true; stop(); });
      const part = (k, s) => { const x = gl.createShader(k); gl.shaderSource(x, s); gl.compileShader(x); if (!gl.getShaderParameter(x, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(x)); return x; };
      const vs = part(gl.VERTEX_SHADER, VERT); P = {};
      for (const k in SHADERS) { const p = gl.createProgram(); gl.attachShader(p, vs); gl.attachShader(p, part(gl.FRAGMENT_SHADER, HEAD + SHADERS[k])); gl.linkProgram(p); P[k] = { p, at: {} }; for (const u of ["a", "b", "f", "c", "px", "t"]) P[k].at[u] = gl.getUniformLocation(p, u); }
      gl.bindVertexArray(gl.createVertexArray());
    }
    if (size[0] === w && size[1] === h) return;
    size = [w, h]; cv.width = w; cv.height = h; n = 0;
    for (const p of pics) { gl.deleteTexture(p.full.t); for (const s of p.small.concat(p.slope)) { gl.deleteTexture(s.t); gl.deleteFramebuffer(s.f); } }
    for (const s of flow.flat()) { gl.deleteTexture(s.t); gl.deleteFramebuffer(s.f); }
    const dims = Array.from({ length: LEVELS }, (_, i) => [Math.max(8, W >> i), Math.max(6, Math.round(W * h / w) >> i)]);
    pics = [0, 1].map(() => ({ full: make(w, h), small: dims.map((d) => make(d[0], d[1], true)), slope: dims.map((d) => make(d[0], d[1], true)), at: 0 }));
    flow = dims.map((d) => [make(d[0], d[1], true), make(d[0], d[1], true)]);
    cut = make(1, 1, true);
  }
  function run(k, to, px, inputs, t) {
    const s = P[k]; gl.useProgram(s.p); let i = 0;
    for (const u in inputs) { gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, inputs[u].t); gl.uniform1i(s.at[u], i++); }
    if (px) gl.uniform2f(s.at.px, 1 / px.w, 1 / px.h); if (t !== undefined) gl.uniform1f(s.at.t, t);
    gl.bindFramebuffer(gl.FRAMEBUFFER, to ? to.f : null); gl.viewport(0, 0, to ? to.w : cv.width, to ? to.h : cv.height); gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
  // another picture of the video: keep it, and see what moved since the one before
  function take(src, time) {
    const p = pics[n % 2]; gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, p.full.t); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, src); p.at = time; n++;
    run("small", p.small[0], p.small[0], { a: p.full }); for (let l = 1; l < LEVELS; l++) run("half_", p.small[l], p.small[l], { a: p.small[l - 1] });
    for (let l = 0; l < LEVELS; l++) run("slope", p.slope[l], p.slope[l], { a: p.small[l] });
    if (n < 2) return;
    const a = pics[n % 2], b = p; let f = null;
    for (let l = LEVELS - 1; l >= 0; l--) {
      let [x, y] = flow[l];
      if (!f) { gl.bindFramebuffer(gl.FRAMEBUFFER, y.f); gl.clearColor(0, 0, 0, 1); gl.clear(gl.COLOR_BUFFER_BIT); f = y; }
      for (let i = 0; i < (l > 2 ? 4 : 3); i++) { run("move", x, x, { a: a.slope[l], b: b.slope[l], f }); f = x; [x, y] = [y, x]; }
      run("calm", x, x, { f }); f = x;
    }
    p.flow = f; run("cut", cut, null, { a: a.slope[2], b: b.slope[2], f });
  }
  const draw = (t) => { const a = pics[n % 2], b = pics[(n + 1) % 2]; run("show", null, null, { a: a.full, b: b.full, f: b.flow, c: cut }, t); };

  function next() { if (v && v.requestVideoFrameCallback) asked = v.requestVideoFrameCallback(frame); }
  function frame(now, m) {
    if (!v) return;
    try {
      const k = Math.min(1, 1920 / (m.width || v.videoWidth)), w = Math.round((m.width || v.videoWidth) * k), h = Math.round((m.height || v.videoHeight) * k);
      build(w, h);
      const d = m.mediaTime - at[1]; at = [at[1], m.mediaTime];
      if (d <= 0 || d > 0.2) n = 0; // it jumped
      else gap += (d * 1000 / v.playbackRate - gap) * (Math.abs(d * 1000 / v.playbackRate - gap) > 15 ? 1 : 0.3);
      take(v, m.mediaTime); came = performance.now();
      if (n >= 2 && cv.previousSibling !== v) v.after(cv);
      next();
    } catch (e) { bad = true; stop(); }
  }
  function tick() {
    raf = requestAnimationFrame(tick);
    if (n >= 2 && cv.isConnected) draw(Math.max(0, Math.min(1, (performance.now() - came) / gap)));
  }
  function stop() {
    if (v && asked && v.cancelVideoFrameCallback) v.cancelVideoFrameCallback(asked);
    cancelAnimationFrame(raf); raf = 0; asked = 0; v = null; n = 0; if (cv) cv.remove();
  }
  // call it now and then: the video that shows, or null when it's as fast as it was made
  function watch(el) {
    if (bad || el === v) return;
    if (v) stop();
    if (!el || !el.requestVideoFrameCallback) return;
    v = el; at = [0, 0]; next(); raf = requestAnimationFrame(tick);
  }
  return { watch, tools: { build, take, draw, canvas: () => cv, gl: () => gl } };
};
