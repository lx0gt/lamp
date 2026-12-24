// A wet window at night, the city out of focus behind it: every drop is a little lens with the street upside down in it.
// Lamps out there pulse with the bands, cars go by, and the harder the song goes the harder it rains. (After lx0's lamp.)
fn lamp(p: vec2<f32>, at: vec2<f32>, r: f32, sharp: f32) -> f32 {
    let d = length(p - at);
    let disc = smoothstep(r, r * mix(0.55, 0.86, sharp), d);
    return disc * (0.70 + 0.45 * smoothstep(r * 0.55, r * 0.95, d) * sharp);
}
fn street(p: vec2<f32>, sharp: f32) -> vec3<f32> {
    let t = u.run.x; let e = u.rave.x * u.beat.w;
    var c = cover(vec2<f32>(p.x, -p.y) * vec2<f32>(0.42, 0.50) + vec2<f32>(0.5 + 0.03 * sin(t * 0.05), 0.46), mix(5.6, 3.0, sharp)) * (0.035 + 0.20 * smoothstep(-0.35, 0.55, p.y));
    for (var i = 0; i < 26; i++) {
        let k = f32(i); let h = hash2(vec2<f32>(k, 3.7)); let g = hash2(vec2<f32>(k, 9.1)); let j = hash2(vec2<f32>(k, 1.3));
        let deep = 0.35 + 0.65 * j;
        // the camera never quite stands still
        let at = vec2<f32>((h - 0.5) * 2.1 + 0.012 * sin(t * 0.21) / deep, -0.02 + (g - 0.62) * 0.70 * deep);
        let b = band(0.06 + 0.88 * fract(k * 0.381)); let r = (0.012 + 0.060 * deep * deep) * (0.94 + 0.10 * u.beat.x);
        let tint = mix(pal(k * 0.29), vec3<f32>(1.0, 0.72, 0.42), step(0.72, j) * 0.8);
        c += tint * lamp(p, at, r * mix(1.25, 0.8, sharp), sharp) * (0.16 + 1.9 * b * b) * mix(0.62, 1.0, sharp);
        c += tint * exp(-length(p - at) / r * 0.9) * 0.10 * b;
    }
    // cars: white coming, red going, their light lying on the road
    for (var i = 0; i < 4; i++) {
        let k = f32(i); let way = select(-1.0, 1.0, i % 2 == 0);
        let x = (fract(u.res.w * (0.030 + 0.011 * k) + hash2(vec2<f32>(k, 5.0))) * 3.0 - 1.5) * way; let y = -0.29 - 0.028 * k;
        let tint = select(vec3<f32>(1.3, 0.10, 0.07), vec3<f32>(1.25, 1.15, 0.95), i % 2 == 0);
        let r = 0.021 + 0.004 * k;
        c += tint * (lamp(p, vec2<f32>(x - 0.030, y), r, sharp) + lamp(p, vec2<f32>(x + 0.030, y), r, sharp)) * 0.95;
        c += tint * 0.16 * exp(-abs(p.x - x) * 22.0) * smoothstep(y, y - 0.05, p.y) * exp((p.y - y) * 9.0);
    }
    // lightning somewhere behind the houses, when it drops
    let bolt = u.show.z * u.show.z * u.show.z * 0.55 + 0.10 * u.beat.x * e;
    return c + mix(pal(0.3), vec3<f32>(0.75, 0.82, 1.0), 0.6) * bolt * (0.25 + 0.9 * smoothstep(-0.2, 0.5, p.y + 0.2 * noise(p * 3.0 + floor(u.beat.y))));
}
/// Drops that run: how thick the water is here, and how clean they've wiped the glass.
fn run(p: vec2<f32>, t: f32, s: f32, seed: f32, much: f32) -> vec2<f32> {
    let g0 = vec2<f32>(p.x * s * 3.0, p.y * s); let col = floor(g0.x); let c = hash2(vec2<f32>(col, seed));
    let g = vec2<f32>(g0.x, g0.y + t * (0.08 + 0.10 * c) + c * 17.0); let id = floor(g); let f = fract(g) - 0.5;
    let h = hash2(id + seed); let k = hash2(id * 1.7 + seed + 4.0);
    if (h > much) { return vec2<f32>(0.0); }
    // it sticks, then slips
    let w = fract(t * (0.16 + 0.12 * k) + k * 9.0); let y = 0.43 - 0.86 * clamp(w - 0.11 * sin(w * TAU * 2.0) * smoothstep(0.0, 0.1, w), 0.0, 1.0);
    let path = (h / much - 0.5) * 0.46 + 0.10 * sin(f.y * 7.0 + k * 20.0) * (0.4 + k); 
    let dx = (f.x - path) / 3.0; let dy = f.y - y;
    let r = 0.036 + 0.026 * k;
    let d = length(vec2<f32>(dx, dy * select(1.0, 0.72, dy > 0.0)));
    var m = sqrt(max(1.0 - d * d / (r * r), 0.0));
    let up = clamp(dy / max(0.5 - y, 1e-3), 0.0, 1.0);
    let trail = smoothstep(r * 0.80 * (1.0 - 0.6 * up), r * 0.35 * (1.0 - 0.6 * up), abs(dx)) * step(0.0, dy) * (1.0 - up * up);
    // what it leaves behind breaks up into beads
    let bead = vec2<f32>(dx, (fract(f.y * 11.0 + k * 3.0) - 0.5) / 11.0); let br = 0.013 * (0.5 + 0.8 * hash2(vec2<f32>(floor(f.y * 11.0 + k * 3.0), h)));
    m = max(m, 0.75 * sqrt(max(1.0 - dot(bead, bead) / (br * br), 0.0)) * step(r, dy) * (1.0 - up));
    return vec2<f32>(m * r * 12.0, trail);
}
fn still(p: vec2<f32>, t: f32, s: f32, seed: f32, much: f32) -> f32 {
    let g = p * s; let id = floor(g); let h = hash2(id + seed); let k = hash2(id * 2.3 + seed);
    if (h > much) { return 0.0; }
    let at = vec2<f32>(hash2(id + 11.0 + seed), hash2(id + 23.0 + seed)) * 0.5 - 0.25;
    let age = fract(t * 0.045 * (0.5 + k) + k * 7.0); let r = (0.10 + 0.20 * k) * smoothstep(0.0, 0.18, age) * smoothstep(1.0, 0.86, age);
    let d = fract(g) - 0.5 - at;
    return sqrt(max(1.0 - dot(d, d) / max(r * r, 1e-5), 0.0)) * r * 1.9;
}
fn water(p: vec2<f32>, t: f32, hard: f32) -> vec2<f32> {
    let a = run(p, t, 3.0, 1.0, 0.32 + 0.45 * hard); let b = run(p * 1.02 + 3.1, t * 1.18, 5.2, 7.0, 0.30 + 0.55 * hard);
    let s = max(still(p, t, 17.0, 2.0, 0.34), 0.7 * still(p + 0.37, t, 41.0, 5.0, 0.30)) * (1.0 - max(a.y, b.y));
    return vec2<f32>(max(max(a.x, b.x * 0.75), s), max(a.y, b.y * 0.9));
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let e = clamp(u.rave.x * u.beat.w, 0.0, 1.0); let t = u.run.x * 0.9 + u.res.w * 0.35;
    // the bass is felt in the glass
    let p = p0 + vec2<f32>(0.0, 0.0022 * u.beat.x * u.beat.w * sin(p0.x * 60.0 + u.res.w * 90.0));
    let w = water(p, t, e); let q = 0.0022;
    let n = vec2<f32>(w.x - water(p + vec2<f32>(q, 0.0), t, e).x, w.x - water(p + vec2<f32>(0.0, q), t, e).x) / q * 0.060;
    let wet = smoothstep(0.03, 0.10, w.x);
    // breath on the glass, except where a drop has just been
    let clean = clamp(w.y * 0.85, 0.0, 1.0);
    var c = mix(street(p, 0.0) * 0.80 + pal(0.55) * 0.010 + 0.006, street(p + vec2<f32>(0.012 * clean, 0.0), 0.8) * 1.45, clean);
    if (wet > 0.0) {
        let m = clamp(n, vec2<f32>(-1.4), vec2<f32>(1.4));
        let inside = street(p * 0.35 + m * 0.62 + vec2<f32>(0.0, -0.06), 1.0) * (2.1 - 0.75 * dot(m, m) * 0.5) + pal(0.2) * 0.02;
        let shine = pow(clamp(dot(normalize(vec3<f32>(m * 1.3, 0.75)), normalize(vec3<f32>(-0.45, 0.70, 0.55))), 0.0, 1.0), 26.0);
        c = mix(c, inside, wet) + vec3<f32>(1.0, 0.97, 0.92) * shine * wet * 0.75;
        // dark where the drop meets the glass, bright at its foot
        c *= 1.0 - 0.45 * wet * smoothstep(0.55, 1.25, length(m)) * smoothstep(-0.4, 0.8, m.y);
    }
    return c;
}
