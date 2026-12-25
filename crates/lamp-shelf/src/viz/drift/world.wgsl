// The place: a picture of people, cars and dunes all the way along, and the road in front of it.
@group(1) @binding(0) var car: texture_2d<f32>;
@group(1) @binding(1) var behind: texture_2d<f32>;
@group(1) @binding(2) var before_: texture_2d<f32>;
@group(1) @binding(3) var sunmap: texture_2d<f32>;
// the picture: this many dots a degree, how far up it starts, and its size
const DEG: f32 = 75.0;
const TOP: f32 = 8.4467;
const SIZE: vec2<f32> = vec2<f32>(7936.0, 896.0);
const MID: f32 = 43.0;
const HALF: f32 = 9.5;
/// 1 inside the truck's shadow on the road, and how dark it is right under it.
fn shade(g: vec2<f32>) -> vec2<f32> {
    let c = cos(d.car.z); let s = sin(d.car.z); let q0 = g - d.car.xy; if (dot(q0, q0) > 40.0) { return vec2<f32>(0.0); }
    // the edge gets softer the higher up what makes it is
    let dark = 1.0 - sunny(sunmap, vec3<f32>(g, 0.0), 0.05, 5.0);
    let q = vec2<f32>(q0.x * c + q0.y * s, -q0.x * s + q0.y * c); let e = max(abs(q) - vec2<f32>(2.25, 0.70), vec2<f32>(0.0)); var close = 0.92 * exp(-dot(e, e) * 5.0);
    // and right under each tyre
    let t = (abs(q) - vec2<f32>(1.537, 0.80)) / vec2<f32>(0.30, 0.20); close = max(close, 1.12 * exp(-dot(t, t) * 0.9)); if (d.was.z > 0.5) { close = 0.85 * exp(-dot(e, e) * 2.0) * smoothstep(1.4, 0.0, d.car.w); } return vec2<f32>(dark, min(close, 1.12));
}
fn backdrop(dir: vec3<f32>, lod: f32) -> vec3<f32> {
    // they stand in a line along the road: the further along it, the further away, so the smaller they are, and the closer
    // their feet are to the horizon. Turned to the phone, all of them.
    let side = length(dir.xy) / max(dir.y, 0.05); let along = asinh(dir.x / max(dir.y, 0.05)) * 180.0 / PI; let el = atan(dir.z / max(length(dir.xy), 0.01) * side) * 180.0 / PI;
    var u = along * DEG / SIZE.x + 0.5; let v = (TOP - el) * DEG / SIZE.y;
    // past its ends it comes back the other way
    u = 1.0 - abs(1.0 - abs(u));
    return sq(textureSampleLevel(far_, smp, vec2<f32>(u, clamp(v, 0.002, 0.998)), lod + log2(side)).rgb) * 1.04;
}
/// A picture of the ground, seen from very low: wide dots across, long ones away from the phone.
fn tile(g: vec2<f32>, ahead: vec2<f32>, wide: f32, long: f32, metres: f32, layer: i32) -> vec3<f32> {
    let per = 512.0 / metres; let lod = clamp(log2(max(max(wide, long / 6.0) * per, 1.0)), 0.0, 9.0); var c = vec3<f32>(0.0);
    for (var k = 0; k < 6; k++) { c += textureSampleLevel(ground, rep, (g + ahead * long * ((f32(k) + 0.5) / 6.0 - 0.5)) / metres, layer, lod).rgb / 6.0; }
    return sq(c);
}
fn floor_(g: vec2<f32>, dist: f32, wide: f32, long: f32) -> vec4<f32> {
    let ahead = g / max(dist, 0.01); let y = g.y - MID; let edge = abs(y) + (noise(g * vec2<f32>(0.7, 1.3)) - 0.5) * 0.9 + (noise(g * 2.6) - 0.5) * 0.35; let on = smoothstep(HALF + 0.25, HALF - 0.25, edge);
    var a = tile(g, ahead, wide, long, 4.0, 0) * 0.46; let big = fbm(g * vec2<f32>(0.09, 0.32)); a *= 0.78 + 0.50 * big;
    // worn paler where wheels go, and sand has blown over it
    a *= 1.0 + 0.16 * smoothstep(0.5, 1.0, cos((y - 1.6) * PI / 1.58)); a = mix(a, vec3<f32>(0.42, 0.315, 0.21), 0.60 * smoothstep(0.50, 0.80, fbm(g * vec2<f32>(0.16, 0.8) + 9.0)) * (0.35 + 0.65 * smoothstep(5.0, 9.2, abs(y))) + 0.09);
    let w = 0.075 + long * 0.25; let paint = 0.15 / max(0.15, w * 2.0); let line = smoothstep(w + 0.03, w - 0.03, abs(abs(y) - 9.0)) * paint; let dash = smoothstep(w + 0.03, w - 0.03, abs(abs(y) - 3.05)) * step(fract(g.x / 12.0), 0.34) * paint; let worn = 0.35 + 0.65 * smoothstep(0.30, 0.62, fbm(g * vec2<f32>(0.8, 3.1)));
    a = mix(a, vec3<f32>(0.62, 0.42, 0.09), line * worn); a = mix(a, vec3<f32>(0.66), dash * worn);
    let m = textureSampleLevel(marks, smp, vec2<f32>((g.x + 170.0) / 340.0, (g.y - 8.0) / 52.0), 0.0).r; a *= 1.0 - 0.78 * m;
    var sand = tile(g, ahead, wide, long, 6.0, 1); sand = mix(vec3<f32>(dot(sand, vec3<f32>(0.33))), sand, 0.62) * vec3<f32>(1.12, 0.98, 0.84) * (0.74 + 0.46 * fbm(g * 0.31)); sand *= mix(1.0, 0.80, m); return vec4<f32>(mix(sand, a, on), on);
}
fn place(dir: vec3<f32>, lod: f32, dot_: f32) -> vec3<f32> {
    let hazy = vec3<f32>(0.66, 0.55, 0.43); let t = d.mood.w / max(-dir.z, 1e-4); let g = dir.xy * t; let r = length(g);
    if (dir.z > -0.004 || g.y > 62.6) { return backdrop(dir, lod); }
    let wide = r * dot_; let long = wide / max(-dir.z, 0.01); let f = floor_(g, r, wide, long); let s = shade(g); var c = f.rgb * (1.0 - 0.70 * s.x) * (1.0 - 0.82 * s.y); c = mix(c, hazy, 1.0 - exp(-r * 0.0017));
    // people's feet are in the picture
    let away = max(smoothstep(60.4, 61.6, g.y + (noise(g * 1.3) - 0.5) * 0.8), smoothstep(170.0, 240.0, r)); if (away > 0.0) { c = mix(c, backdrop(dir, lod), away); } return c;
}
@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    let q = vec2<f32>((i.uv.x * 2.0 - 1.0) * d.pan.w, 1.0 - i.uv.y * 2.0) * d.cam.w; let dot_ = 2.0 * d.cam.w / d.phone.y; let lod = log2(max(dot_ * 180.0 / PI * DEG * 0.8, 1.0));
    // the shutter is open while the hand moves
    var c = vec3<f32>(0.0); let steps = 7.0; for (var k = 0.0; k < steps; k += 1.0) { let a = mix(d.cam.xyz, d.pan.xyz, k / steps * 0.45); let e = eye(a); c += place(normalize(e.ahead + e.right * q.x + e.up * q.y), lod, dot_) / steps; }
    let b = textureSampleLevel(behind, smp, i.uv, 0.0); c = c * (1.0 - b.a) + b.rgb; let k = textureSampleLevel(car, smp, i.uv, 0.0); c = c * (1.0 - k.a) + k.rgb; let f = textureSampleLevel(before_, smp, i.uv, 0.0); c = c * (1.0 - f.a) + f.rgb;
    return vec4<f32>(c, 1.0);
}
