// width, height, the sheet's side, picture pixels per sheet pixel; the glow's colour; seconds, how big the music is, a letter's size
struct U { size: vec4<f32>, glow: vec4<f32>, more: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;

struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) q: vec2<f32>,
    @location(1) @interpolate(flat) uv: vec4<f32>,
    @location(2) @interpolate(flat) lit: vec4<f32>,
    @location(3) @interpolate(flat) look: vec4<f32>,
    @location(4) @interpolate(flat) own: vec4<f32>,
};
@vertex
fn vs(@builtin(vertex_index) i: u32, @location(0) at: vec4<f32>, @location(1) uv: vec4<f32>, @location(2) lit: vec4<f32>, @location(3) look: vec4<f32>, @location(4) own: vec4<f32>) -> V {
    var c = array<vec2<f32>, 6>(vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0));
    var o: V;
    let q = c[i]; let p = (at.xy + q * at.zw) / u.size.xy * 2.0 - 1.0;
    o.pos = vec4<f32>(p.x, -p.y, 0.0, 1.0);
    o.q = q; o.uv = uv; o.lit = lit; o.look = look; o.own = own;
    return o;
}
/// How much of the letter is here, seen through `r` sheet pixels of blur.
fn ink(q: vec2<f32>, uv: vec4<f32>, r: f32) -> f32 {
    let c = uv.xy + q * uv.zw;
    let own = max(log2(1.0 / max(u.size.w, 0.01)), 0.0);
    if (r < 0.35) { return textureSampleLevel(tex, smp, c, max(own - 0.35, 0.0)).r; }
    let lod = clamp(log2(max(r * 0.55, 1.0)), own, 3.0);
    var s = 0.0; var w = 0.0;
    for (var i = 0; i < 19; i++) {
        let f = sqrt((f32(i) + 0.5) / 19.0); let a = f32(i) * 2.39996;
        let g = exp(-f * f * 2.0);
        // never over the edge of its own place on the sheet
        let p = clamp(c + vec2<f32>(cos(a), sin(a)) * f * r * 1.7 / u.size.z, uv.xy + 3.0 / u.size.z, uv.xy + uv.zw - 3.0 / u.size.z);
        s += textureSampleLevel(tex, smp, p, lod).r * g; w += g;
    }
    return s / w;
}
fn grain(p: vec2<f32>) -> f32 {
    let i = floor(p); let f = fract(p); let k = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), k.x), mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), k.x), k.y);
}
/// Polished metal under an open sky: bright above, a dark horizon, bright again just below it.
fn metal(v: f32) -> vec3<f32> {
    let up = mix(vec3<f32>(0.46, 0.53, 0.68), vec3<f32>(0.97, 0.98, 1.0), smoothstep(0.50, 1.02, v));
    let down = mix(vec3<f32>(0.40, 0.40, 0.46), vec3<f32>(1.0, 0.985, 0.96), smoothstep(-0.10, 0.44, v));
    return mix(down, up, smoothstep(0.475, 0.50, v)) * (1.0 - 0.80 * exp(-pow((v - 0.472) * 26.0, 2.0)));
}
@fragment
fn fs(i: V) -> @location(0) vec4<f32> {
    if (i.look.z > 1.5) {
        // a dot
        let d = length(i.q * 2.0 - 1.0) * i.look.x; let e = fwidth(d);
        let a = smoothstep(1.0 + e, 1.0 - e, d) * i.lit.x; let g = exp(-max(d - 0.6, 0.0) * 2.2) * i.look.y * 0.5 * smoothstep(i.look.x, i.look.x * 0.6, d);
        return vec4<f32>(vec3<f32>(a) + u.glow.rgb * g, a + g * (1.0 - a));
    }
    // the ends melt into nothing, so a blurred letter never shows its box
    let hem = i.q * (1.0 - i.q) * i.uv.zw * u.size.z; let safe = smoothstep(0.5, 5.0, min(hem.x, hem.y));
    let kind = i32(i.look.w + 0.5); let t = u.more.x;
    // from the top of the letter's place, in sheet pixels
    let at = i.q * i.uv.zw * u.size.z;
    var q = i.q; var split = 0.0;
    if (kind == 6) {
        // the picture tears for a moment, now and then, and more when it's loud
        let bit = floor(t * 14.0); let line = floor((i.pos.y + bit * 7.0) / max(u.more.z * 0.11, 2.0));
        let burst = step(0.86 - 0.34 * u.more.y, hash2(vec2<f32>(floor(t * 2.3), 3.0))) * smoothstep(0.5, 0.95, i.lit.y);
        q.x += (hash2(vec2<f32>(line, bit)) - 0.5) * 0.30 * burst * step(0.62, hash2(vec2<f32>(line, bit + 5.0)));
        split = (0.022 + 0.05 * burst) * smoothstep(0.42, 0.95, i.lit.y);
    }
    var c = ink(q, i.uv, i.look.x) * safe;
    if (kind == 4) { let g = grain(at * 0.42 + i.own.w) * 0.6 + grain(at * 0.13 + i.own.w * 3.0) * 0.4; c = pow(c, 0.62) * mix(1.0, smoothstep(0.12, 0.50, g), 0.45 * smoothstep(6.0, 0.0, i.look.x)); }
    if (kind == 5 && i.look.x < 5.0) {
        // paint from a can: soft at the edge, with specks round it
        let near = ink(i.q, i.uv, 4.5) * safe; let far = ink(i.q, i.uv, 15.0) * safe;
        let speck = smoothstep(0.80, 0.90, grain(at * 0.50 + i.own.w * 5.0)) * smoothstep(0.02, 0.35, far) * smoothstep(0.50, 0.75, grain(at * 0.035 + i.own.w * 2.0));
        c = max(c * (0.90 + 0.10 * grain(at * 0.09)), max(smoothstep(0.16, 0.80, near) * 0.86, speck * 0.62));
    }
    if (i.look.z > 0.5) { return vec4<f32>(vec3<f32>(0.0), c * i.lit.x); }
    let s = i.lit.w;
    var done = 0.0;
    if (s > 0.0) { done = clamp((i.lit.z - i.q.x) / s + 0.5, 0.0, 1.0); } else { done = clamp((i.q.x - i.lit.z) / -s + 0.5, 0.0, 1.0); }
    done = done * done * (3.0 - 2.0 * done);
    let a = c * mix(i.lit.x, i.lit.y, done);
    var col = vec3<f32>(1.0) * a; var al = a;
    let sharp = smoothstep(3.0, 0.5, i.look.x);
    if (kind == 1) {
        // 0 where the letters stand, 1 at the top of a tall one
        let v = (i.own.x - at.y) / 60.0;
        let d = 1.7 / u.size.z;
        let slope = ink(i.q + vec2<f32>(d, d) / i.uv.zw, i.uv, 1.1) - ink(i.q - vec2<f32>(d, d) / i.uv.zw, i.uv, 1.1);
        var m = metal(v) * mix(vec3<f32>(1.0), u.glow.rgb * 1.25, 0.20) + slope * 0.85;
        // a glint goes over the whole line every few seconds
        let g = (i.pos.x + i.pos.y * 0.5) / u.size.x - fract(t * 0.14) * 3.4 + 0.7;
        m += vec3<f32>(0.75) * exp(-g * g * 700.0) + vec3<f32>(0.22) * exp(-pow(g + 0.06, 2.0) * 2500.0);
        col = mix(vec3<f32>(1.0), clamp(m, vec3<f32>(0.0), vec3<f32>(1.0)), sharp) * a;
    }
    if (kind == 2) {
        // it catches after a stutter
        let s = i.own.z; let on = done * select(1.0, step(0.45, hash2(vec2<f32>(floor(s * 28.0), i.own.w))), s < 0.30) * (1.0 - 0.30 * step(0.985, hash2(vec2<f32>(floor(t * 9.0), floor(i.own.w)))));
        let near = ink(i.q, i.uv, 4.0) * safe; let wide = ink(i.q, i.uv, 13.0) * safe;
        let lamp = i.lit.y * on * sharp; let hue = clamp(u.glow.rgb * 1.35 - 0.18, vec3<f32>(0.0), vec3<f32>(1.0));
        let core = mix(hue, vec3<f32>(1.0), 0.72);
        let g = (near * 0.62 + wide * 1.05) * lamp * (0.85 + 0.25 * u.more.y);
        let tube = c * mix(i.lit.x, i.lit.y, on);
        col = mix(vec3<f32>(0.80, 0.82, 0.86), core, on) * tube + hue * g * (1.0 - tube);
        al = tube + g * (1.0 - tube);
        return vec4<f32>(col, al);
    }
    if (kind == 6 && split > 0.001) {
        let l = ink(q - vec2<f32>(split, 0.0), i.uv, i.look.x) * safe; let r = ink(q + vec2<f32>(split, 0.0), i.uv, i.look.x) * safe;
        let w = mix(i.lit.x, i.lit.y, done);
        col = vec3<f32>(l, c, r) * w; al = max(max(l, c), r) * w;
    }
    if (i.look.y > 0.01) {
        let near = ink(i.q, i.uv, 5.0) * safe; let wide = ink(i.q, i.uv, 13.0) * safe;
        let g = (near * 0.45 + wide * 0.75) * i.look.y * done;
        // light, not paint: it adds to what's there
        col += mix(u.glow.rgb, vec3<f32>(1.0), 0.45) * g * (1.0 - a);
        al = a + g * (1.0 - a);
    }
    return vec4<f32>(col, al);
}
@fragment
fn fs_end(i: FullOut) -> @location(0) vec4<f32> {
    let c = textureSampleLevel(tex, smp, i.uv, 0.0);
    return vec4<f32>(clamp(c.rgb / max(c.a, 1e-4), vec3<f32>(0.0), vec3<f32>(1.0)), clamp(c.a, 0.0, 1.0));
}
