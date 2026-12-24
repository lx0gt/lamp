struct U { size: vec4<f32>, glow: vec4<f32> };   // width, height, the sheet's side, picture pixels per sheet pixel; the glow's colour
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;

struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) q: vec2<f32>,
    @location(1) @interpolate(flat) uv: vec4<f32>,
    @location(2) @interpolate(flat) lit: vec4<f32>,
    @location(3) @interpolate(flat) look: vec4<f32>,
};
@vertex
fn vs(@builtin(vertex_index) i: u32, @location(0) at: vec4<f32>, @location(1) uv: vec4<f32>, @location(2) lit: vec4<f32>, @location(3) look: vec4<f32>) -> V {
    var c = array<vec2<f32>, 6>(vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0));
    var o: V;
    let q = c[i]; let p = (at.xy + q * at.zw) / u.size.xy * 2.0 - 1.0;
    o.pos = vec4<f32>(p.x, -p.y, 0.0, 1.0);
    o.q = q; o.uv = uv; o.lit = lit; o.look = look;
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
    let c = ink(i.q, i.uv, i.look.x) * safe;
    if (i.look.z > 0.5) { return vec4<f32>(vec3<f32>(0.0), c * i.lit.x); }
    let s = i.lit.w;
    var done = 0.0;
    if (s > 0.0) { done = clamp((i.lit.z - i.q.x) / s + 0.5, 0.0, 1.0); } else { done = clamp((i.q.x - i.lit.z) / -s + 0.5, 0.0, 1.0); }
    done = done * done * (3.0 - 2.0 * done);
    let a = c * mix(i.lit.x, i.lit.y, done);
    var col = vec3<f32>(1.0) * a; var al = a;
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
