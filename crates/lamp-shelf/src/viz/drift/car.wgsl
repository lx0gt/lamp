// The truck: a body and four wheels. Its coat is three pictures: colours; how open, how rough and how metal it is; and which
// way every little shape faces. The sun, its shadow, the sky, the dunes and the road all show in it.
@group(1) @binding(0) var sunmap: texture_2d<f32>;
struct Car { @builtin(position) at: vec4<f32>, @location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) w: vec3<f32>, @location(3) wp: vec3<f32>, @location(4) k: vec4<f32>, @location(5) uv: vec2<f32> };
fn turn2(p: vec2<f32>, a: f32) -> vec2<f32> { let c = cos(a); let s = sin(a); return vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c); }
/// From the car on its springs to the road: pitch, roll, then up, round and there.
fn sprung(p0: vec3<f32>, move_: f32) -> vec3<f32> {
    var p = p0; let hub = vec3<f32>(0.0, 0.0, 0.62); p -= hub * move_; let xz = turn2(vec2<f32>(p.x, p.z), d.sit.y); p = vec3<f32>(xz.x, p.y, xz.y); let yz = turn2(vec2<f32>(p.y, p.z), d.sit.x); p = vec3<f32>(p.x, yz.x, yz.y); return p + (hub + vec3<f32>(0.0, 0.0, d.car.w)) * move_;
}
fn placed(p: vec3<f32>, move_: f32) -> vec3<f32> { let q = turn2(p.xy, d.car.z); return vec3<f32>(q + d.car.xy * move_, p.z); }
/// Which way something on the body (0) or a wheel (1..4) faces, in the world.
fn turned(n0: vec3<f32>, i: u32) -> vec3<f32> {
    var n = n0; let over = d.was.z > 0.5; if (i == 0u) { return placed(sprung(n, 0.0), 0.0); }
    let w = i - 1u; let front = w < 2u; n.y *= select(-1.0, 1.0, w % 2u == 0u); let q = turn2(n.xz, -select(d.roll.y, d.roll.x, front)); n = vec3<f32>(q.x, n.y, q.y); if (front) { n = vec3<f32>(turn2(n.xy, d.sit.z), n.z); } if (over) { n = sprung(n, 0.0); } return placed(n, 0.0);
}
fn there(p0: vec3<f32>, i: u32) -> vec3<f32> {
    var p = p0; if (i == 0u) { return placed(sprung(p, 1.0), 1.0); }
    // the wheel's face looks outwards on both sides
    let w = i - 1u; let front = w < 2u; let s = select(-1.0, 1.0, w % 2u == 0u); p.y *= s; let q = turn2(p.xz, -select(d.roll.y, d.roll.x, front)); p = vec3<f32>(q.x, p.y, q.y); if (front) { p = vec3<f32>(turn2(p.xy, d.sit.z), p.z); }
    p += vec3<f32>(select(-1.537, 1.537, front), 0.80 * s, 0.392); if (d.was.z > 0.5) { p = sprung(p, 1.0); } // over it goes, and the wheels with it
    return placed(p, 1.0);
}
@vertex
fn vs(@location(0) p0: vec4<f32>, @location(1) n0: vec4<f32>, @location(2) uv: vec2<f32>, @builtin(instance_index) i: u32) -> Car {
    var o: Car; o.p = p0.xyz * 32767.0 / 8000.0; o.n = n0.xyz; o.w = turned(o.n, i); o.wp = there(o.p, i); o.k = vec4<f32>(round(p0.w * 32767.0), n0.w, select(d.roll.w, d.roll.z, i < 3u), f32(i)); o.uv = uv;
    let e = eye(d.cam.xyz); let q = o.wp - vec3<f32>(0.0, 0.0, d.mood.w); let z = dot(q, e.ahead); o.at = vec4<f32>(dot(q, e.right) / d.cam.w / d.pan.w, dot(q, e.up) / d.cam.w, z * 1.0005 - 0.30, z);
    return o;
}
struct Lit { @builtin(position) at: vec4<f32>, @location(0) near: f32 };
@vertex
fn vs_sun(@location(0) p0: vec4<f32>, @builtin(instance_index) i: u32) -> Lit { let s = to_sun(there(p0.xyz * 32767.0 / 8000.0, i)); return Lit(vec4<f32>(s.xy / REACH, 0.5 - s.z / 12.0, 1.0), s.z); }
@fragment
fn fs_sun(i: Lit) -> @location(0) vec4<f32> { return vec4<f32>(i.near, 0.0, 0.0, 1.0); }

/// What shines in it from this way: the sky, the people and dunes behind (and much the same in front), the road or the sand.
fn around(p: vec3<f32>, r: vec3<f32>, rough: f32) -> vec3<f32> {
    let el = asin(clamp(r.z, -1.0, 1.0)) * 180.0 / PI; let az = atan2(r.x, abs(r.y) + 0.001) * 180.0 / PI; let u = 1.0 - abs(1.0 - abs(az * 75.0 / 7936.0 + 0.5)); let v = (8.4467 - max(el, -2.4) * 0.55) * 75.0 / 896.0;
    let N = d.tune.z; let there = vec2<f32>(u, clamp(v, 0.01, 0.99)); let seen = mix(sq(textureSampleLevel(far_, smp, there, 2.5 + rough * 6.0).rgb) * 1.15, night_(textureSampleLevel(dark_, smp, there, 1.5 + rough * 6.0).rgb), N); let above = mix(seen, sky(r.z) * 1.10, smoothstep(6.0, 16.0, el));
    let hit = p.xy + r.xy * min(p.z / max(-r.z, 0.02), 30.0); let road = smoothstep(9.8, 9.2, abs(hit.y - 43.0)); var below = mix(vec3<f32>(0.44, 0.335, 0.22), vec3<f32>(0.135, 0.125, 0.11), road); below *= mix(0.45, 1.0, smoothstep(0.2, 1.6, distance(hit, p.xy))) * mix(1.0, 0.03 + 0.30 * near_(hit), N);
    let soft = 1.2 + rough * 40.0; return mix(below, above, smoothstep(-2.6 - soft, -2.6 + soft, el));
}
/// The sun in a surface this rough.
fn glint(n: vec3<f32>, v: vec3<f32>, rough: f32) -> f32 {
    let sun = from_(); let h = normalize(sun - v); let a = max(rough * rough, 0.0025); let nh = max(dot(n, h), 0.0); let nl = max(dot(n, sun), 0.0); let nv = max(dot(n, -v), 0.05); let t = nh * nh * (a * a - 1.0) + 1.0; let k = a * 0.5 + 0.01;
    return a * a / (PI * t * t) * nl / (4.0 * (nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
}
@fragment
fn fs(i: Car) -> @location(0) vec4<f32> {
    let v = normalize(i.wp - vec3<f32>(0.0, 0.0, d.mood.w)); let who = u32(i.k.w + 0.5); let kind = i.k.x; let n = normalize(i.n); let p = i.p; let t = textureSample(coat, smp, i.uv, 0).rgb; let how = textureSample(coat, smp, i.uv, 1).rgb; let fine = textureSample(coat, smp, i.uv, 2).rgb * 2.0 - 1.0;
    // small shapes, where the picture of them can be trusted
    var w = normalize(i.w); if (kind != 1.0 && dot(fine, n) > 0.25) { w = normalize(mix(w, turned(normalize(fine), who), 0.85)); } if (dot(w, v) > 0.0) { w = normalize(w - v * dot(w, v) * 1.02); }
    let lum = dot(t, vec3<f32>(0.3, 0.6, 0.1)); var c = sq(t); var rough = how.g; var metal = how.b; var open = how.r; var glow = vec3<f32>(0.0);
    // a clear layer on top: how much of it, and how smooth
    var coat_ = 0.0; var smooth_ = 0.10; var f0 = 0.04;
    if (kind < 0.5) {
        // windows are the only blueish thing up there
        let glass = smoothstep(0.02, 0.06, t.b - t.r) * smoothstep(1.12, 1.20, p.z) * smoothstep(0.62, 0.50, lum); let paint = smoothstep(0.62, 0.80, lum) * (1.0 - glass); let red = max(t.r - max(t.g, t.b) * 1.5, 0.0); let lamp = smoothstep(0.10, 0.24, red) * step(0.70, p.z); let lens = max(lamp, step(2.05, p.x) * smoothstep(0.80, 0.84, p.z) * smoothstep(1.16, 1.12, p.z) * smoothstep(0.50, 0.54, abs(p.y)) * (1.0 - paint));
        // a day in the desert: dust low down, behind the wheels, in corners and on what lies flat
        let wind = fbm(vec2<f32>(p.x * 2.1 + p.y, p.z * 4.0 + p.y * 1.7)); let dust = clamp((0.62 * smoothstep(1.02, 0.40, p.z) + 0.05 + 0.10 * max(n.z, 0.0) + 0.20 * smoothstep(-1.9, -2.3, p.x)) * (0.40 + 1.0 * wind) + 0.16 * smoothstep(0.75, 0.25, open) * smoothstep(1.3, 0.7, p.z), 0.0, 0.62) * 0.55 * (1.0 - 0.60 * glass) * (1.0 - 0.45 * lens);
        c = mix(c, vec3<f32>(0.76, 0.755, 0.74), paint * 0.9); rough = mix(rough, 0.55, paint); metal *= 1.0 - paint; coat_ = paint; smooth_ = 0.09;
        // black plastic has gone a bit grey in the sun
        let plastic = (1.0 - paint) * (1.0 - glass) * (1.0 - lens) * (1.0 - smoothstep(0.3, 0.6, metal)); c = mix(c, c * 0.75 + 0.008, plastic); rough = mix(rough, 0.58, plastic);
        c = mix(c, vec3<f32>(0.012, 0.015, 0.016) + c * 0.10, glass); rough = mix(rough, 0.9, glass); metal *= 1.0 - glass; coat_ = max(coat_, max(glass, lens * 0.9)); smooth_ = mix(smooth_, 0.035, max(glass, lens)); f0 = mix(f0, 0.055, glass); metal = mix(metal, 0.0, lens);
        c = mix(c, vec3<f32>(0.43, 0.325, 0.215), dust); rough = mix(rough, 1.0, dust); coat_ *= 1.0 - dust * 1.1; smooth_ += dust * 0.35;
        let amber = lamp * smoothstep(0.34, 0.46, t.g / max(t.r, 0.01)) * step(1.5, p.x); let tail = lamp * step(p.x, -2.3); let N_ = d.tune.z; glow = vec3<f32>(3.2, 0.13, 0.04) * tail * (0.05 + 0.40 * N_ + d.sit.w) + LAMP * N_ * 7.0 * (lens - lamp * lens) * step(2.05, p.x) * (0.15 + max(dot(w, -v), 0.0)) + vec3<f32>(4.4, 1.2, 0.08) * amber * d.mood.x + vec3<f32>(3.6, 0.75, 0.05) * tail * smoothstep(1.02, 1.05, p.z) * d.mood.x;
    } else if (kind < 1.5) { c = vec3<f32>(0.012); rough = 1.0; metal = 0.0; open = 0.12; }
    else {
        // rubber, dusty on its shoulders; and steel that smears into rings when it turns
        let r = length(p.xz); let smear = clamp(i.k.z * 0.035, 0.0, 1.0); let steel = smoothstep(0.255, 0.240, r) * step(0.0, n.y + 0.4); let ring = mix(vec3<f32>(0.33, 0.325, 0.315), vec3<f32>(0.055), smoothstep(0.012, 0.0, abs(r - 0.195) - 0.022)) * (0.75 + 0.25 * smoothstep(0.02, 0.10, r));
        c = mix(vec3<f32>(0.022, 0.021, 0.020) + vec3<f32>(0.20, 0.145, 0.095) * (0.16 + 0.34 * smoothstep(0.35, 0.40, r) + 0.10 * smoothstep(0.30, 0.27, r)), mix(c, ring, smear * 0.8), steel); rough = mix(0.88, 0.42, steel); metal = 0.75 * steel; open = mix(open, max(open, 0.6), smear * steel);
        // the arch over it takes most of the sky away
        open *= mix(1.0, 0.45, smoothstep(0.38, 0.72, i.wp.z)) * select(1.0, 0.35, n.y < -0.5);
    }
    // near the ground less light comes from below too
    let ao = clamp(pow(open, 0.80), 0.0, 1.0) * mix(0.55, 1.0, smoothstep(0.05, 0.70, i.wp.z)); let sun = sunny(sunmap, i.wp + w * 0.03, 0.035, 2.2); let N = d.tune.z; let direct = key_(d.car.xy) * 1.45 * sun; let nl = max(dot(w, from_()), 0.0);
    let up = w.z * 0.5 + 0.5; let lamps = 0.018 + 0.10 * near_(d.car.xy); let from_sky = mix(sky(0.7) * 0.86, vec3<f32>(0.78, 0.66, 0.52) * 0.72 * mix(1.0, lamps, N), smoothstep(0.55, 0.0, abs(w.z)) * 0.5) + LAMP * N * 0.22 * max(w.y, 0.0); let bounce = mix(1.0, lamps, N) * mix(vec3<f32>(0.46, 0.36, 0.25), vec3<f32>(0.19, 0.17, 0.15), smoothstep(9.8, 9.2, abs(d.car.y - 43.0))) * 1.05;
    var o = c * (1.0 - metal) * (direct * nl / PI + mix(bounce, from_sky, smoothstep(0.1, 0.9, up)) * ao);
    // light that bounces around in corners takes the colour of what's there
    let r = reflect(v, w); let see = max(dot(-v, w), 0.0); let hidden = clamp(pow(see + ao, 1.0 + 6.0 * (1.0 - rough)) - 1.0 + ao, 0.0, 1.0);
    let base = mix(vec3<f32>(0.04), c, metal); let f = base + (max(vec3<f32>(1.0 - rough), base) - base) * pow(1.0 - see, 5.0); o += f * (around(i.wp, r, rough) * hidden * mix(1.0, 0.6, rough) + direct * glint(w, v, rough));
    let g = turned(n, who); let wc = normalize(mix(w, select(g, w, dot(g, v) > 0.0), 0.35)); let rc = reflect(v, wc); let fc = (f0 + (1.0 - f0) * pow(1.0 - max(dot(-v, wc), 0.0), 5.0)) * coat_; o = o * (1.0 - fc) + fc * around(i.wp, rc, smooth_) * mix(hidden, 1.0, 0.25) + coat_ * direct * glint(wc, v, smooth_ + 0.05) * (f0 + 0.02);
    // the same sun and the same phone as the cars behind it: white paint nearly burns out, glass and rubber are nearly black
    let was = max(dot(o, vec3<f32>(0.3, 0.59, 0.11)), 1e-4); let now = 0.34 * pow(was / 0.34, d.tune.x) * d.tune.y; o *= mix(min(now / was, 2.4), 1.0, N);
    o = mix(o, vec3<f32>(0.66, 0.55, 0.43), 0.012 * (1.0 - N)); return vec4<f32>(min(o, vec3<f32>(14.0)) + glow, 1.0);
}
