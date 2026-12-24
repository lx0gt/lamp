// The truck: a body and four wheels. Its coat is two pictures: colours, and how rough and how metal it is.
struct Car { @builtin(position) at: vec4<f32>, @location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) w: vec3<f32>, @location(3) wp: vec3<f32>, @location(4) k: vec4<f32>, @location(5) uv: vec2<f32> };
fn turn2(p: vec2<f32>, a: f32) -> vec2<f32> { let c = cos(a); let s = sin(a); return vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c); }
/// From the car on its springs to the road: pitch, roll, then up, round and there.
fn sprung(p0: vec3<f32>, move_: f32) -> vec3<f32> {
    var p = p0; let hub = vec3<f32>(0.0, 0.0, 0.62); p -= hub * move_; let xz = turn2(vec2<f32>(p.x, p.z), d.sit.y); p = vec3<f32>(xz.x, p.y, xz.y); let yz = turn2(vec2<f32>(p.y, p.z), d.sit.x); p = vec3<f32>(p.x, yz.x, yz.y); return p + (hub + vec3<f32>(0.0, 0.0, d.car.w)) * move_;
}
fn placed(p: vec3<f32>, move_: f32) -> vec3<f32> { let q = turn2(p.xy, d.car.z); return vec3<f32>(q + d.car.xy * move_, p.z); }
@vertex
fn vs(@location(0) p0: vec4<f32>, @location(1) n0: vec4<f32>, @location(2) uv: vec2<f32>, @builtin(instance_index) i: u32) -> Car {
    var o: Car; var p = p0.xyz * 32767.0 / 8000.0; var n = n0.xyz; let kind = round(p0.w * 32767.0); var spin = 0.0;
    if (i == 0u) { o.p = p; o.n = n; p = sprung(p, 1.0); n = sprung(n, 0.0); }
    else {
        let w = i - 1u; let front = w < 2u; let left = w % 2u == 0u; o.p = p; o.n = n; let a = select(d.roll.y, d.roll.x, front); spin = select(d.roll.w, d.roll.z, front);
        // the wheel's face looks outwards on both sides
        let s = select(-1.0, 1.0, left); p.y *= s; n.y *= s; o.p.z = p.z; let r = turn2(p.xz, -a); let rn = turn2(n.xz, -a); p = vec3<f32>(r.x, p.y, r.y); n = vec3<f32>(rn.x, n.y, rn.y);
        if (front) { p = vec3<f32>(turn2(p.xy, d.sit.z), p.z); n = vec3<f32>(turn2(n.xy, d.sit.z), n.z); }
        p += vec3<f32>(select(-1.537, 1.537, front), 0.80 * s, 0.392);
    }
    o.w = placed(n, 0.0); o.wp = placed(p, 1.0); o.k = vec4<f32>(kind, n0.w, spin, f32(i)); o.uv = uv;
    let e = eye(d.cam.xyz); let q = o.wp - vec3<f32>(0.0, 0.0, d.mood.w); let z = dot(q, e.ahead); o.at = vec4<f32>(dot(q, e.right) / d.cam.w / d.pan.w, dot(q, e.up) / d.cam.w, z * 1.0005 - 0.30, z);
    return o;
}
fn around(r: vec3<f32>) -> vec3<f32> {
    // what shines in it: a white sky, dunes, sand
    let dune = 0.035 + 0.03 * sin(atan2(r.y, r.x) * 5.0); let s = sky(max(r.z, 0.0)) * 1.05 + SUNLIGHT * 9.0 * pow(max(dot(r, SUN), 0.0), 220.0) + SUNLIGHT * 0.09 * pow(max(dot(r, SUN), 0.0), 6.0);
    return mix(mix(vec3<f32>(0.44, 0.31, 0.19), vec3<f32>(0.30, 0.25, 0.20), smoothstep(-0.1, -0.5, r.z)), s, smoothstep(dune - 0.02, dune + 0.02, r.z));
}
@fragment
fn fs(i: Car) -> @location(0) vec4<f32> {
    var w = normalize(i.w); let v = normalize(i.wp - vec3<f32>(0.0, 0.0, d.mood.w)); if (dot(w, v) > 0.0) { w = w - v * dot(w, v) * 1.02; w = normalize(w); }
    let n = normalize(i.n); let p = i.p; let kind = i.k.x; var ao = clamp(i.k.y, 0.0, 1.0); let t = textureSample(coat, smp, i.uv, 0).rgb; let how = textureSample(coat, smp, i.uv, 1).rgb;
    var c = sq(t); var rough = how.g; var metal = how.b; var glow = vec3<f32>(0.0); let lum = dot(t, vec3<f32>(0.3, 0.6, 0.1)); ao = 0.12 + 0.88 * smoothstep(0.0, 0.62, ao);
    if (kind < 0.5) {
        // windows are the only blueish thing up there
        let glass = smoothstep(0.02, 0.06, t.b - t.r) * smoothstep(1.12, 1.20, p.z) * smoothstep(0.62, 0.50, lum);
        // a day in the desert: dust low down, behind the wheels and on what lies flat
        let dust = clamp((0.70 * smoothstep(1.05, 0.40, p.z) + 0.07 + 0.10 * n.z + 0.22 * smoothstep(-1.9, -2.3, p.x)) * (0.45 + 1.0 * fbm(vec2<f32>(p.x * 2.1 + p.y, p.z * 4.0 + p.y * 1.7))), 0.0, 0.66) * (1.0 - 0.55 * glass);
        c = mix(c * 0.92, vec3<f32>(0.43, 0.325, 0.215), dust); rough = mix(mix(rough, 0.22, smoothstep(0.7, 0.85, lum)), 0.95, dust); metal *= 1.0 - dust;
        c = mix(c, vec3<f32>(0.020, 0.024, 0.025), glass); rough = mix(rough, 0.03, glass); metal *= 1.0 - glass;
        let red = max(t.r - max(t.g, t.b) * 1.5, 0.0); let lamp = smoothstep(0.10, 0.24, red) * step(0.70, p.z); let amber = lamp * smoothstep(0.34, 0.46, t.g / max(t.r, 0.01)) * step(1.5, p.x); let tail = lamp * step(p.x, -2.3);
        glow = vec3<f32>(3.2, 0.13, 0.04) * tail * (0.05 + d.sit.w) + vec3<f32>(4.4, 1.2, 0.08) * amber * d.mood.x + vec3<f32>(3.6, 0.75, 0.05) * tail * smoothstep(1.02, 1.05, p.z) * d.mood.x;
    } else if (kind < 1.5) { c = vec3<f32>(0.012); rough = 1.0; metal = 0.0; ao = 0.3; }
    else {
        // rubber, dusty; and steel that smears into rings when it turns
        let r = length(p.xz); let smear = clamp(i.k.z * 0.035, 0.0, 1.0); let steel = smoothstep(0.255, 0.240, r) * step(0.0, n.y + 0.4); let ring = mix(vec3<f32>(0.24, 0.235, 0.225), vec3<f32>(0.055), smoothstep(0.012, 0.0, abs(r - 0.195) - 0.022)) * (0.75 + 0.25 * smoothstep(0.02, 0.10, r));
        c = mix(vec3<f32>(0.030, 0.028, 0.026) + vec3<f32>(0.20, 0.145, 0.095) * (0.32 + 0.4 * smoothstep(0.36, 0.40, r)), mix(c * 0.85, ring, smear), steel); rough = mix(0.95, 0.50, steel); metal = 0.35 * steel; ao = (0.30 + 0.70 * smoothstep(0.80, 0.36, i.wp.z)) * mix(1.0, 0.75, steel);
    }
    let sun = max(dot(w, SUN), 0.0); let up = w.z * 0.5 + 0.5; let open = smoothstep(0.10, 0.75, ao);
    var o = c * (1.0 - metal) * (SUNLIGHT * sun * open / PI * 2.0 + (sky(0.7) * 0.74 * up + vec3<f32>(0.50, 0.38, 0.25) * 0.55 * (1.0 - up)) * ao);
    let r = reflect(v, w); let gloss = (1.0 - rough) * (1.0 - rough); let f0 = mix(vec3<f32>(0.045), c, metal); let f = f0 + (1.0 - f0) * pow(1.0 - max(dot(-v, w), 0.0), 5.0) * gloss;
    o += mix(sky(0.5) * 0.45 + vec3<f32>(0.10), around(r), gloss) * f * mix(0.35, 1.0, gloss) * ao; o = mix(o, vec3<f32>(0.66, 0.55, 0.43), 0.06); return vec4<f32>(o + glow, 1.0);
}
