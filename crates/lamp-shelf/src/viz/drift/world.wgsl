// The place: a filmed line of people, cars and dunes all the way round, and the road in front of it.
@group(1) @binding(0) var car: texture_2d<f32>;
@group(1) @binding(1) var behind: texture_2d<f32>;
@group(1) @binding(2) var before_: texture_2d<f32>;
const DEG: f32 = 68.3;
/// 1 inside the car's shadow on the road.
fn shade(g: vec2<f32>) -> vec2<f32> {
    let c = cos(d.car.z); let s = sin(d.car.z); let q0 = g - d.car.xy; var dark = 0.0;
    for (var k = 0; k < 7; k++) {
        let h = 0.22 + 0.19 * f32(k); let q1 = q0 + SUN.xy / SUN.z * h; let q = vec2<f32>(q1.x * c + q1.y * s, -q1.x * s + q1.y * c); var half_ = vec2<f32>(2.16, 0.78); var mid = 0.0;
        if (h > 0.80) { half_ = vec2<f32>(mix(1.55, 0.70, (h - 0.80) / 0.62), mix(0.72, 0.50, (h - 0.80) / 0.62)); mid = -0.32; }
        let e = abs(q - vec2<f32>(mid, 0.0)) - half_; let soft = 0.05 + 0.07 * h; dark = max(dark, smoothstep(soft, -soft, e.x) * smoothstep(soft, -soft, e.y));
    }
    let q = vec2<f32>(q0.x * c + q0.y * s, -q0.x * s + q0.y * c); let e = max(abs(q) - vec2<f32>(1.98, 0.66), vec2<f32>(0.0)); var close = exp(-dot(e, e) * 7.0);
    // and right under each tyre
    let t = (abs(q) - vec2<f32>(1.352, 0.745)) / vec2<f32>(0.26, 0.17); close = max(close, 1.12 * exp(-dot(t, t) * 0.9)); return vec2<f32>(dark, min(close, 1.12));
}
fn backdrop(dir: vec3<f32>, lod: f32) -> vec3<f32> {
    let az = atan2(dir.x, dir.y) * 180.0 / PI; let el = asin(clamp(dir.z, -1.0, 1.0)) * 180.0 / PI; var u = (az * DEG + 5632.0) / 11264.0; var v = (695.0 - el * DEG) / 1408.0;
    // past its ends it comes back the other way
    u = 1.0 - abs(1.0 - abs(u));
    // people shift about, and jump when it goes off
    let who = textureSampleLevel(far_, smp, vec2<f32>(u, 0.55), 0.0).a; if (who > 0.08) { let h = clamp((el + 5.0) / 5.0, 0.0, 1.3) * smoothstep(1.2, 0.4, el); let t = d.phone.z; let k = who * 40.0; u += (0.00042 * sin(t * (1.3 + fract(k) * 1.1) + k) + 0.0002 * sin(t * 3.1 + k * 2.0)) * h; v += 0.0105 * d.mood.y * abs(sin(t * (5.2 + fract(k * 1.7) * 1.8) + k)) * h; }
    var c = sq(textureSampleLevel(far_, smp, vec2<f32>(u, clamp(v, 0.004, 0.996)), lod).rgb); if (v < 0.0) { c = mix(c, vec3<f32>(0.56, 0.60, 0.68), smoothstep(0.0, -1.6, v)); }
    return c * 1.02;
}
fn floor_(g: vec2<f32>, dist: f32, lod: f32) -> vec4<f32> {
    let edge = abs(g.y - 10.0) + (noise(g * vec2<f32>(0.9, 1.7)) - 0.5) * 0.55 + (noise(g * 4.3) - 0.5) * 0.2; let on = smoothstep(5.35, 5.05, edge); let ml = clamp(lod + log2(max(dist, 1.0) * 0.16), 0.0, 7.0);
    var a = sq(textureSampleLevel(ground, rep, g / 4.0, 0, ml).rgb) * mix(textureSampleLevel(ground, rep, g.yx / 23.0, 0, 3.0).g, 0.60, 0.4) * 1.62; let big = fbm(g * vec2<f32>(0.23, 0.5)); a *= 0.80 + 0.45 * big;
    // sand has blown over it, and it's been driven on in every way there is
    a = mix(a, vec3<f32>(0.50, 0.375, 0.24), 0.62 * smoothstep(0.52, 0.80, fbm(g * vec2<f32>(0.42, 1.1) + 9.0)) * (0.3 + 0.7 * smoothstep(2.2, 5.0, abs(g.y - 10.0))) + 0.10);
    let yellow = smoothstep(0.085, 0.055, abs(abs(g.y - 10.0) - 4.55)); let dash = smoothstep(0.075, 0.05, abs(g.y - 10.0)) * step(fract(g.x / 9.0), 0.36); let worn = smoothstep(0.30, 0.62, fbm(g * 3.1)) * 0.75; a = mix(a, vec3<f32>(0.62, 0.40, 0.07), yellow * worn); a = mix(a, vec3<f32>(0.62), dash * worn);
    let m = textureSampleLevel(marks, smp, vec2<f32>(g.x / 100.0 + 0.5, (g.y - 3.0) / 14.0), 0.0).r; a *= 1.0 - 0.80 * m;
    let sand = sq(textureSampleLevel(ground, rep, g / 6.0, 1, ml).rgb) * vec3<f32>(0.95, 0.90, 0.80) * (0.72 + 0.5 * fbm(g * 0.31)) * mix(1.0, 0.72, m); return vec4<f32>(mix(sand, a, on), on);
}
fn place(dir: vec3<f32>, lod: f32) -> vec3<f32> {
    let hazy = vec3<f32>(0.70, 0.62, 0.52); var c = vec3<f32>(0.0); let t = d.mood.w / max(-dir.z, 1e-4); let g = dir.xy * t; let r = length(g); let plane = dir.z < -0.004 && (g.y < 15.6 || r < 16.0);
    if (!plane) { return backdrop(dir, lod); }
    let f = floor_(g, r, lod); let s = shade(g); c = f.rgb * (1.0 - 0.60 * s.x) * (1.0 - 0.82 * s.y); c = mix(c, hazy, 1.0 - exp(-r * 0.0042));
    let away = max(smoothstep(15.0, 15.6, g.y + (noise(g * 1.3) - 0.5) * 0.5), smoothstep(60.0, 90.0, r)); if (away > 0.0) { c = mix(c, backdrop(dir, lod), away * smoothstep(9.0, 11.0, r)); } return c;
}
@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    let q = vec2<f32>((i.uv.x * 2.0 - 1.0) * d.pan.w, 1.0 - i.uv.y * 2.0) * d.cam.w; let size = vec2<f32>(textureDimensions(car)); let lod = log2(max(2.0 * d.cam.w / size.y * 180.0 / PI * DEG * 4096.0 / 11264.0, 1.0));
    // the shutter is open while the hand moves
    var c = vec3<f32>(0.0); let steps = 4.0; for (var k = 0.0; k < steps; k += 1.0) { let a = mix(d.cam.xyz, d.pan.xyz, k / steps * 0.45); let e = eye(a); c += place(normalize(e.ahead + e.right * q.x + e.up * q.y), lod) / steps; }
    let b = textureSampleLevel(behind, smp, i.uv, 0.0); c = c * (1.0 - b.a) + b.rgb; let k = textureSampleLevel(car, smp, i.uv, 0.0); c = c * (1.0 - k.a) + k.rgb; let f = textureSampleLevel(before_, smp, i.uv, 0.0); c = c * (1.0 - f.a) + f.rgb;
    return vec4<f32>(c, 1.0);
}
