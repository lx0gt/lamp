// The car: a body and four wheels, wearing pictures of itself from the side, the front, behind and above.
struct Car { @builtin(position) at: vec4<f32>, @location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) w: vec3<f32>, @location(3) wp: vec3<f32>, @location(4) k: vec4<f32> };
fn turn2(p: vec2<f32>, a: f32) -> vec2<f32> { let c = cos(a); let s = sin(a); return vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c); }
/// From the car on its springs to the road: pitch, roll, then up, round and there.
fn sprung(p0: vec3<f32>, move_: f32) -> vec3<f32> {
    var p = p0; let hub = vec3<f32>(0.0, 0.0, 0.385); p -= vec3<f32>(0.0, 0.0, 0.42) * move_; let xz = turn2(vec2<f32>(p.x, p.z), d.sit.y); p = vec3<f32>(xz.x, p.y, xz.y); let yz = turn2(vec2<f32>(p.y, p.z), d.sit.x); p = vec3<f32>(p.x, yz.x, yz.y); return p + (hub + vec3<f32>(0.0, 0.0, d.car.w)) * move_;
}
fn placed(p: vec3<f32>, move_: f32) -> vec3<f32> { let q = turn2(p.xy, d.car.z); return vec3<f32>(q + d.car.xy * move_, p.z); }
@vertex
fn vs(@location(0) p0: vec4<f32>, @location(1) n0: vec4<f32>, @builtin(instance_index) i: u32) -> Car {
    var o: Car; var p = p0.xyz * 32767.0 / 8000.0; var n = n0.xyz; let kind = round(p0.w * 32767.0); var spin = 0.0;
    if (i == 0u) { o.p = p; o.n = n; p = sprung(p, 1.0); n = sprung(n, 0.0); }
    else {
        let w = i - 1u; let front = w < 2u; let left = w % 2u == 0u; o.p = p; o.n = n; let a = select(d.roll.y, d.roll.x, front); spin = select(d.roll.w, d.roll.z, front);
        // the wheel's face looks outwards on both sides
        let s = select(-1.0, 1.0, left); p.y *= s; n.y *= s; o.p.z = p.z; let r = turn2(p.xz, -a); let rn = turn2(n.xz, -a); p = vec3<f32>(r.x, p.y, r.y); n = vec3<f32>(rn.x, n.y, rn.y);
        if (front) { p = vec3<f32>(turn2(p.xy, d.sit.z), p.z); n = vec3<f32>(turn2(n.xy, d.sit.z), n.z); }
        p += vec3<f32>(select(-1.352, 1.352, front), 0.745 * s, 0.327);
    }
    o.w = placed(n, 0.0); o.wp = placed(p, 1.0); o.k = vec4<f32>(kind, n0.w, spin, f32(i));
    let e = eye(d.cam.xyz); let q = o.wp - vec3<f32>(0.0, 0.0, d.mood.w); let z = dot(q, e.ahead); o.at = vec4<f32>(dot(q, e.right) / d.cam.w / d.pan.w, dot(q, e.up) / d.cam.w, z * 1.0005 - 0.30, z);
    return o;
}
fn wear(uv: vec2<f32>, l: i32) -> vec3<f32> { return textureSample(coat, smp, uv, l).rgb; }
fn around(r: vec3<f32>) -> vec3<f32> {
    // what shines in it: a white sky, dunes, sand
    let dune = 0.035 + 0.03 * sin(atan2(r.y, r.x) * 5.0); let s = sky(max(r.z, 0.0)) * 1.05 + SUNLIGHT * 9.0 * pow(max(dot(r, SUN), 0.0), 220.0) + SUNLIGHT * 0.09 * pow(max(dot(r, SUN), 0.0), 6.0);
    return mix(mix(vec3<f32>(0.44, 0.31, 0.19), vec3<f32>(0.30, 0.25, 0.20), smoothstep(-0.1, -0.5, r.z)), s, smoothstep(dune - 0.02, dune + 0.02, r.z));
}
@fragment
fn fs(i: Car) -> @location(0) vec4<f32> {
    var w = normalize(i.w); let v = normalize(i.wp - vec3<f32>(0.0, 0.0, d.mood.w)); if (dot(w, v) > 0.0) { w = w - v * dot(w, v) * 1.02; w = normalize(w); }
    let n = normalize(i.n); let p = i.p; let kind = i.k.x; var ao = clamp(i.k.y, 0.0, 1.0); var c = vec3<f32>(0.02); var gloss = 0.0; var glow = vec3<f32>(0.0); let x = 2.21 - p.x;
    let side = wear(vec2<f32>((x + 0.125) / 4.8, 1.0 - p.z / 1.6), 0); let front = wear(vec2<f32>((p.y + 1.0) * 0.5, 1.0 - p.z / 1.6), 1); let back = wear(vec2<f32>((1.0 - p.y) * 0.5, 1.0 - p.z / 1.6), 2); let top = wear(vec2<f32>((x + 0.125) / 4.8, (p.y + 1.0) * 0.5), 3);
    if (kind < 0.5) {
        let a = abs(n); let ks = smoothstep(0.42, 0.60, a.y); let kt = smoothstep(0.48, 0.62, n.z + 0.25 * smoothstep(0.9, 1.1, p.z)) * (1.0 - ks); var t = mix(select(back, front, n.x > 0.0), top, kt); t = mix(t, side, ks);
        let lum = dot(t, vec3<f32>(0.3, 0.6, 0.1)); let red = max(t.r - max(t.g, t.b) * 1.25, 0.0); c = sq(t) * 0.92; let glass = smoothstep(0.66, 0.46, lum) * smoothstep(0.90, 0.97, p.z) * (1.0 - smoothstep(0.05, 0.12, red));
        // a day in the desert: dust low down and on what lies flat
        let dust = clamp(0.62 * smoothstep(0.75, 0.22, p.z) + 0.10 + 0.16 * n.z, 0.0, 1.0) * (0.55 + 0.9 * fbm(vec2<f32>(p.x * 2.3 + p.y, p.z * 5.0 + p.y * 1.7))) * (1.0 - 0.6 * glass); c = mix(c, vec3<f32>(0.42, 0.31, 0.20), clamp(dust, 0.0, 0.62));
        c = mix(c, vec3<f32>(0.022, 0.026, 0.026) + c * 0.22, glass); gloss = mix(0.55, 1.0, glass) * (1.0 - 0.6 * dust); if (lum < 0.35 && glass < 0.5) { gloss *= 0.3; }
        let lamp = smoothstep(0.07, 0.20, red) * step(0.45, p.z); let amber = lamp * smoothstep(0.30, 0.45, t.g / max(t.r, 0.01)); glow = vec3<f32>(3.4, 0.16, 0.05) * (lamp - amber) * d.sit.w * step(n.x, 0.3) + vec3<f32>(5.0, 1.35, 0.08) * amber * d.mood.x;
        // the corners at the front blink too
        glow += vec3<f32>(3.0, 0.85, 0.06) * d.mood.x * 0.55 * smoothstep(1.90, 1.94, p.x) * smoothstep(2.12, 2.08, p.x) * smoothstep(0.66, 0.70, abs(p.y)) * smoothstep(0.62, 0.64, p.z) * smoothstep(0.735, 0.715, p.z);
    } else if (kind < 1.5) { c = vec3<f32>(0.030); gloss = 0.35; }
    else {
        // a wheel: rubber, and a cover that smears into rings when it turns
        let r = length(p.xz); if (kind > 2.5 || r > 0.232) { c = vec3<f32>(0.030, 0.029, 0.028) + vec3<f32>(0.16, 0.12, 0.08) * 0.4 * smoothstep(0.25, 0.33, r); gloss = 0.05; }
        else {
            var s = vec3<f32>(0.0); let smear = clamp(i.k.z * 0.020, 0.0, 1.2); for (var k = 0.0; k < 6.0; k += 1.0) { let q = turn2(p.xz, (k / 6.0 - 0.5) * smear * 1.26); s += wear(vec2<f32>((0.858 - q.x + 0.125) / 4.8, 1.0 - (0.327 + q.y) / 1.6), 0) / 6.0; }
            c = sq(s) * 0.80; gloss = 0.35; if (n.y < 0.0) { c = vec3<f32>(0.02); }
        }
        ao *= 0.35 + 0.65 * smoothstep(0.62, 0.30, i.wp.z) ;
    }
    let sun = max(dot(w, SUN), 0.0); let up = w.z * 0.5 + 0.5; let base = mix(1.0, smoothstep(0.05, 0.55, i.wp.z), 0.55);
    var o = c * (SUNLIGHT * sun * ao / PI * 2.1 + (sky(0.7) * 0.80 * up + vec3<f32>(0.50, 0.36, 0.22) * 0.62 * (1.0 - up)) * ao * base);
    let r = reflect(v, w); let f = 0.045 + 0.955 * pow(1.0 - max(dot(-v, w), 0.0), 5.0); o += around(r) * f * gloss * ao; return vec4<f32>(o + glow, 1.0);
}
