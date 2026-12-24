// Liquid glass: a big drop with smaller ones circling it, each pushed out by its own band, running together and coming
// apart. The cover hangs behind it, and is seen through both of its faces, bent and split into colours.
fn smin(a: f32, b: f32, k: f32) -> f32 { let h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * h * k / 6.0; }
fn body(p: vec3<f32>) -> f32 {
    let t = u.run.x * 0.55; let on = u.beat.w; let e = u.rave.x * on;
    var d = length(p) - (0.47 + 0.055 * u.now.x * on + 0.045 * u.beat.x * on);
    for (var i = 0; i < 6; i++) {
        let k = f32(i); let b = band(0.06 + 0.17 * k) * on; let s = select(-1.0, 1.0, i % 2 == 0);
        let a = t * (0.62 + 0.09 * k) * s + k * 2.4; let w = t * (0.41 - 0.05 * k) + k * 1.7;
        let far = 0.34 + 0.34 * b + 0.10 * u.beat.x * on + 0.30 * u.show.z * fract(k * 0.618);
        let at = vec3<f32>(cos(a) * cos(w), sin(w) * 0.92, sin(a) * cos(w)) * far;
        d = smin(d, length(p - at) - (0.15 + 0.11 * b), 0.30);
    }
    // a shiver on its skin
    d += sin(p.x * 13.0 + t * 5.0) * sin(p.y * 12.0 - t * 4.0) * sin(p.z * 14.0 + t * 3.0) * (0.0015 + 0.008 * u.now.z * e);
    return d * 0.82;
}
fn skin(q: vec3<f32>) -> vec3<f32> {
    let e = vec2<f32>(0.0035, -0.0035);
    return normalize(e.xyy * body(q + e.xyy) + e.yyx * body(q + e.yyx) + e.yxy * body(q + e.yxy) + e.xxx * body(q + e.xxx));
}
/// The room round it: dark, with a long lamp above and two in the song's colours.
fn room(d: vec3<f32>) -> vec3<f32> {
    let t = u.run.x;
    var c = cover(d.xy * vec2<f32>(0.40, -0.40) + 0.5, 4.6) * 0.22;
    let top = smoothstep(0.62, 0.72, d.y) * smoothstep(0.62, 0.40, abs(d.x + 0.15)) * smoothstep(0.55, 0.30, abs(d.z + 0.25));
    c += vec3<f32>(1.0, 0.97, 0.92) * 3.4 * top;
    c += pal(0.05 + t * 0.02) * 2.6 * smoothstep(0.72, 0.97, dot(d, normalize(vec3<f32>(0.95, 0.10, -0.25)))) * (0.6 + 0.9 * u.beat.x);
    c += pal(0.55 + t * 0.02) * 1.9 * smoothstep(0.70, 0.97, dot(d, normalize(vec3<f32>(-0.90, -0.35, -0.20))));
    return c;
}
/// The cover on the wall behind: what a ray leaving here that way runs into.
fn wall(o: vec3<f32>, d: vec3<f32>) -> vec3<f32> {
    if (d.z < 0.02) { return room(d); }
    let h = clamp(o.xy + d.xy * (1.75 - o.z) / max(d.z, 0.02), vec2<f32>(-9.0), vec2<f32>(9.0));
    let m = cover(vec2<f32>(h.x, -h.y) * 0.40 + 0.5, 1.3) * (0.72 + 0.35 * u.beat.x * u.beat.w);
    return mix(m, room(d), smoothstep(1.2, 3.2, length(h)));
}
/// Out of the glass, or bounced back into it.
fn leave(d: vec3<f32>, n: vec3<f32>, k: f32) -> vec3<f32> {
    let o = refract(d, n, k);
    return select(o, reflect(d, n), dot(o, o) < 0.01);
}
fn draw(uv: vec2<f32>, p: vec2<f32>) -> vec3<f32> {
    let sway = 0.10 * sin(u.res.w * 0.17); let ro = vec3<f32>(sway, 0.03, -2.95);
    let rd = normalize(vec3<f32>(p.x - sway * 0.5, p.y, 1.45));
    var bg = cover(vec2<f32>(p.x, -p.y) * 0.56 + 0.5, 3.9) * 0.15 * (1.0 - 0.9 * dot(p, p));
    bg += pal(u.run.x * 0.03) * 0.20 * exp(-max(length(p) - 0.26, 0.0) * 5.0) * (0.35 + 1.0 * u.beat.x);
    // its shadow, soft on the wall
    bg *= 1.0 - 0.45 * exp(-dot(p - vec2<f32>(0.03, -0.07), p - vec2<f32>(0.03, -0.07)) * 7.0);
    var t = 1.3; var ok = false; var near = 9.0;
    for (var i = 0; i < 60; i++) {
        let d = body(ro + rd * t);
        near = min(near, d);
        if (d < 0.0012) { ok = true; break; }
        t += d;
        if (t > 4.2) { break; }
    }
    // a thin bright rim, so the edge never looks cut out
    if (!ok) { return bg + mix(pal(u.run.x * 0.02 + p.y * 0.3), vec3<f32>(1.0), 0.35) * (0.34 * exp(-near * 300.0) + 0.06 * exp(-near * 22.0)) * (0.5 + 0.6 * u.beat.x); }
    let q = ro + rd * t; let n = skin(q);
    let fr = 0.035 + 0.965 * pow(1.0 - max(dot(-rd, n), 0.0), 5.0);
    // in through this face, across, and out through the other
    let into = refract(rd, n, 1.0 / 1.34); var s = 0.03; 
    for (var i = 0; i < 20; i++) { let d = -body(q + into * s); if (d < 0.002 && i > 0) { break; } s += max(d, 0.012); if (s > 2.2) { break; } }
    let o = q + into * s; let m = -skin(o);
    let thru = vec3<f32>(wall(o, leave(into, m, 1.29)).r, wall(o, leave(into, m, 1.335)).g, wall(o, leave(into, m, 1.38)).b);
    // thicker glass keeps a little of the song's colour
    let tint = mix(vec3<f32>(1.0), 0.35 + 1.1 * pal(0.2 + 0.12 * n.y + u.run.x * 0.02), clamp(s * 0.42, 0.0, 0.7));
    var c = thru * tint * 1.05;
    c = mix(c, room(reflect(rd, n)) * 1.15, fr);
    c += room(reflect(rd, n)) * 0.05;
    // a film of colours where it's seen edge on
    c += (0.5 + 0.5 * cos(TAU * (vec3<f32>(0.0, 0.33, 0.67) + fr * 1.3 + n.y * 0.5 + u.run.x * 0.03))) * fr * (1.0 - fr) * 0.55;
    return c;
}
