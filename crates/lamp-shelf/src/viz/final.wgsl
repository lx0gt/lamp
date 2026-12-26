struct F { k: vec4<f32>, a: vec4<f32>, a2: vec4<f32>, b: vec4<f32>, b2: vec4<f32>, t: vec4<f32> };
// k: fade from the old one, width, height, a build-up (0..1) or the drop after it (0..-1); then two panes of glass: left, top, width, height, and corners, how much
@group(0) @binding(0) var<uniform> f: F;
@group(0) @binding(1) var a: texture_2d<f32>;
@group(0) @binding(2) var b: texture_2d<f32>;
@group(0) @binding(3) var s: sampler;
@group(0) @binding(4) var glow: texture_2d<f32>;
fn look(uv0: vec2<f32>) -> vec3<f32> {
    // it leans in while the song builds up, and lets go of it when it drops
    let in_ = max(f.k.w, 0.0); let hit = max(-f.k.w, 0.0); let m0 = uv0 - 0.5; let uv = 0.5 + m0 * (1.0 - 0.085 * in_ - 0.050 * hit);
    var c = textureSampleLevel(a, s, uv, 0.0).rgb;
    if (hit > 0.01) { let o = m0 * 0.030 * hit; c = vec3<f32>(textureSampleLevel(a, s, uv - o, 0.0).r, c.g, textureSampleLevel(a, s, uv + o, 0.0).b) * (1.0 + 0.35 * hit); }
    c *= 1.0 - in_ * (0.18 + 1.1 * dot(m0, m0));
    // light spills round bright things
    c += textureSampleLevel(glow, s, uv, 0.0).rgb * 0.8 * f.t.w;
    if (f.k.x < 1.0) { c = mix(textureSampleLevel(b, s, uv, 0.0).rgb, c, smoothstep(0.0, 1.0, f.k.x)); }
    let v = uv - 0.5;
    c *= 1.0 - 0.55 * dot(v, v);
    // film-like shoulder that keeps the colour in bright parts
    let m = max(max(c.r, c.g), max(c.b, 1e-4));
    let q = 1.0 - exp(-m * 1.25);
    let o = mix(c / m * q, vec3<f32>(q), 0.35 * smoothstep(1.2, 6.0, m));
    let g = pow(max(o, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    if (all(f.t.xyz == vec3<f32>(1.0))) { return g; }
    // set by hand: how bright, how far apart light and dark are, how colourful
    let l = dot(g, vec3<f32>(0.3, 0.59, 0.11));
    return clamp((mix(vec3<f32>(l), g, f.t.z) * f.t.x - 0.42) * f.t.y + 0.42, vec3<f32>(0.0), vec3<f32>(1.0));
}
/// How far outside a pane this is, in pixels, and which way is out.
fn edge(p: vec2<f32>, r: vec4<f32>, c: f32) -> vec3<f32> {
    let h = r.zw * 0.5; let v = p - r.xy - h; let q = abs(v) - h + c;
    let o = max(q, vec2<f32>(0.0)); let l = length(o);
    let n = select(select(vec2<f32>(0.0, sign(v.y)), vec2<f32>(sign(v.x), 0.0), q.x > q.y), sign(v) * o / max(l, 1e-3), l > 0.0);
    return vec3<f32>(l + min(max(q.x, q.y), 0.0) - c, n);
}
/// Thick clear glass with a round edge: what's behind bends at the rim, splits a little into colours, and goes soft.
fn pane(c: vec3<f32>, p: vec2<f32>, r: vec4<f32>, k: vec2<f32>) -> vec3<f32> {
    if (k.y < 0.004) { return c; }
    let u1 = f.k.z / 1000.0; let d = edge(p, r, k.x);
    if (d.x > 0.0) {
        // its shadow on the picture
        let s0 = edge(p - vec2<f32>(0.0, 10.0 * u1), r, k.x).x;
        return c * (1.0 - 0.42 * k.y * exp(-max(s0, 0.0) / (22.0 * u1)));
    }
    let rim = clamp(1.0 + d.x / (24.0 * u1), 0.0, 1.0); let bend = rim * rim * rim;
    var g = vec3<f32>(0.0);
    for (var i = 0; i < 9; i++) {
        let w = f32(i) * 2.4; let o = vec2<f32>(cos(w), sin(w)) * sqrt(f32(i) / 9.0) * 7.0 * u1;
        let at = p + o; let n = d.yz * bend * u1;
        g += vec3<f32>(look((at - n * 58.0) / f.k.yz).r, look((at - n * 66.0) / f.k.yz).g, look((at - n * 74.0) / f.k.yz).b);
    }
    g /= 9.0;
    // dark enough to read on, whatever is behind
    g = g * mix(0.62, 0.95, rim * rim) * (1.0 - 0.30 * dot(g, vec3<f32>(0.3, 0.6, 0.1))) + 0.030;
    let lit = abs(dot(d.yz, normalize(vec2<f32>(-0.5, -0.86))));
    let line = smoothstep(-2.2 * u1, -0.6 * u1, d.x);
    g += (0.05 + 0.50 * lit * lit) * line + 0.10 * bend * lit;
    return mix(c, g, k.y * smoothstep(0.0, -1.2, d.x));
}
@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    let p = i.uv * f.k.yz;
    var o = look(i.uv);
    o = pane(o, p, f.a, f.a2.xy);
    o = pane(o, p, f.b, f.b2.xy);
    return vec4<f32>(o + (hash2(i.uv * f.k.yz) - 0.5) / 255.0, 1.0);
}
