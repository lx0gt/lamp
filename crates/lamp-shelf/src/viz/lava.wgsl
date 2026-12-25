// A lava lamp on a table at night, and the cover in a frame on the wall, with no other light than the lamp's own.
// Warm wax rises, cools and sinks; the bass swells it, and a drop sends all of it up at once.
const TABLE: f32 = -1.06;
const LX: f32 = 0.50;
fn smin(a: f32, b: f32, k: f32) -> f32 { let h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * h * k / 6.0; }
/// How wide the bottle is at a height, and the metal under and over it.
fn bottle(y: f32) -> f32 { let t = clamp((y + 0.56) / 1.34, 0.0, 1.0); return mix(0.205, 0.128, smoothstep(0.30, 1.0, t)) + 0.105 * sin(3.14159 * pow(t, 0.62)) * (1.0 - 0.35 * t); }
fn metal(y: f32) -> f32 {
    if (y > 0.70) { return mix(0.142, 0.082, clamp((y - 0.76) / 0.26, 0.0, 1.0)); }
    let t = clamp((y - TABLE) / 0.52, 0.0, 1.0);
    return mix(0.315, 0.150, smoothstep(0.0, 0.62, t)) + 0.085 * smoothstep(0.60, 1.0, t);
}
fn lathe(p: vec3<f32>, r: f32, lo: f32, hi: f32) -> f32 { return max((length(p.xz) - r) * 0.90, max(lo - p.y, p.y - hi)); }
/// The wax. Every blob has its own pace; the ones on their way up are longer, the ones on top flatten.
fn wax(p: vec3<f32>) -> f32 {
    let on = u.beat.w; let t = u.run.x * 0.075 + u.res.w * 0.018; let up = u.show.z;
    // what's still melting down below, and what sticks to the top
    var d = length(p * vec3<f32>(1.0, 1.55, 1.0) - vec3<f32>(0.0, -0.80, 0.0)) - (0.235 + 0.030 * u.now.x * on);
    d = smin(d, length(p * vec3<f32>(1.0, 1.5, 1.0) - vec3<f32>(0.0, 1.06, 0.0)) - 0.10, 0.10);
    for (var i = 0; i < 7; i++) {
        let k = f32(i); let ph = fract(t * (0.62 + 0.13 * fract(k * 0.618)) + k * 0.1429 + 0.05 * sin(k * 5.0));
        // up in the first half, down in the second, lingering at both ends
        let h = 0.5 - 0.5 * cos(ph * TAU); let y = mix(-0.50, 0.62, clamp(mix(h, 1.0 - 0.13 * k * 0.5, up * 0.75), 0.0, 1.0));
        let go = sin(ph * TAU); let b = band(0.04 + 0.13 * k) * on;
        let r = (0.074 + 0.036 * fract(k * 0.377 + 0.2)) * (1.0 + 0.34 * b + 0.16 * u.beat.x * on);
        let w = max(bottle(y) - r - 0.035, 0.0) * 0.72; let a = k * 2.4 + t * 1.3;
        let q = p - vec3<f32>(cos(a) * w, y, sin(a) * w);
        d = smin(d, length(q * vec3<f32>(1.0, 1.0 - 0.26 * abs(go), 1.0)) - r, 0.13);
    }
    return d * 0.80;
}
fn wax_n(q: vec3<f32>) -> vec3<f32> {
    let e = vec2<f32>(0.004, -0.004);
    return normalize(e.xyy * wax(q + e.xyy) + e.yyx * wax(q + e.yyx) + e.yxy * wax(q + e.yxy) + e.xxx * wax(q + e.xxx));
}
fn hot(y: f32) -> vec3<f32> { return pal(0.08 + 0.20 * y + u.run.x * 0.006); }
fn cool() -> vec3<f32> { return pal(0.58 + u.run.x * 0.006); }
/// How bright the bulb is.
fn bulb() -> f32 { return 0.80 + 0.30 * u.now.w * u.beat.w + 0.55 * u.beat.x * u.beat.w + 0.9 * u.show.z; }

/// What the lamp's light does somewhere in the room: from a few points up the bottle.
fn lit(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let y = -0.42 + 0.34 * f32(i); let d = vec3<f32>(LX, y, 0.0) - p; let r2 = dot(d, d);
        c += mix(cool(), hot(y), 0.62) * max(dot(n, d) / sqrt(r2), 0.0) / (r2 + 0.10) * (1.15 - 0.22 * f32(i));
    }
    return c * 0.30 * bulb();
}
/// The wall, with its panels and the frame.
fn wall(q: vec2<f32>) -> vec3<f32> {
    let at = vec3<f32>(q, 1.25); let g = fract(q.x / 0.46) * 0.46; let edge = min(g, 0.46 - g); let plank = floor(q.x / 0.46);
    let grain = noise(vec2<f32>(q.x * 46.0 + plank * 9.0, q.y * 1.7 + plank * 5.0)) * 0.55 + noise(vec2<f32>(q.x * 130.0, q.y * 5.0)) * 0.45;
    var a = vec3<f32>(0.20, 0.125, 0.082) * (0.55 + 0.75 * grain) * (0.86 + 0.28 * hash2(vec2<f32>(plank, 3.0)));
    a *= smoothstep(0.0, 0.012, edge) * 0.85 + 0.15;
    var c = a * lit(at, vec3<f32>(0.0, 0.0, -1.0));
    // the frame, hung a little off the wall
    let f = q - vec2<f32>(-0.70, 0.33); let m = max(abs(f.x), abs(f.y));
    let sh = f - vec2<f32>(-0.045, -0.012); c *= 1.0 - 0.62 * smoothstep(0.07, -0.02, max(abs(sh.x), abs(sh.y)) - 0.50);
    if (m < 0.505) {
        let l = lit(vec3<f32>(q, 1.20), vec3<f32>(0.0, 0.0, -1.0));
        if (m < 0.425) {
            c = cover(vec2<f32>(f.x, -f.y) / 0.85 + 0.5, 0.0) * l * 0.95 + cover(vec2<f32>(f.x, -f.y) / 0.85 + 0.5, 1.0) * 0.016;
            c *= 0.62 + 0.38 * smoothstep(0.425, 0.405, m);
            // the lamp, seen in the picture's glass
            let r = vec2<f32>((f.x - 0.31) * 7.0, (f.y + 0.02) * 1.55); c += hot(f.y) * 0.05 * exp(-dot(r, r) * 1.6) * bulb();
        } else if (m < 0.470) { c = vec3<f32>(0.80, 0.76, 0.69) * l * (0.80 + 0.12 * noise(f * 160.0)); }
        else { let side = select(0.55, 1.35, f.x > abs(f.y) || f.y < -abs(f.x)); c = vec3<f32>(0.040, 0.033, 0.030) * l * side + l * 0.05 * smoothstep(0.012, 0.0, abs(m - 0.488)); }
    }
    return c;
}
/// The lamp itself along a ray, light and how much of what's behind is hidden.
fn lamp(ro0: vec3<f32>, rd: vec3<f32>, fine: bool) -> vec4<f32> {
    let ro = ro0 - vec3<f32>(LX, 0.0, 0.0);
    // only near its axis is there anything to look for
    let a = dot(rd.xz, rd.xz); let b = dot(ro.xz, rd.xz); let c0 = dot(ro.xz, ro.xz) - 0.125; let h = b * b - a * c0;
    if (h < 0.0) { return vec4<f32>(0.0); }
    var t = (-b - sqrt(h)) / a; let far = (-b + sqrt(h)) / a; var kind = 0;
    for (var i = 0; i < 44; i++) {
        let q = ro + rd * t;
        let g = lathe(q, bottle(q.y), -0.58, 0.80); let m = min(lathe(q, metal(q.y), TABLE, -0.53), lathe(q, metal(q.y), 0.75, 1.02));
        let d = min(g, m);
        if (d < 0.0016) { kind = select(1, 2, m < g); break; }
        t += d; if (t > far) { break; }
    }
    if (kind == 0) { return vec4<f32>(0.0); }
    let q = ro + rd * t; let out = normalize(vec3<f32>(q.x, 0.0, q.z)); let e = 0.004;
    if (kind == 2) {
        // brushed metal: streaks of the room, and the glow of the glass where they meet
        let s = (metal(q.y + e) - metal(q.y - e)) / (2.0 * e); let top = q.y > 1.012; let n = select(normalize(out - vec3<f32>(0.0, s, 0.0)), vec3<f32>(0.0, 1.0, 0.0), top);
        let r = reflect(rd, n); let sweep = pow(max(1.0 - abs(r.x * 0.9 + 0.35), 0.0), 3.0) * 0.55 + pow(max(1.0 - abs(r.x - 0.62) * 1.6, 0.0), 6.0) * 1.0;
        var c = vec3<f32>(0.60, 0.57, 0.55) * (0.020 + 0.075 * sweep) * (0.88 + 0.20 * noise(vec2<f32>(q.y * 420.0, 1.0)));
        let near = select(exp(-(-0.53 - q.y) * 9.0), exp(-(q.y - 0.75) * 11.0), q.y > 0.0);
        c += hot(q.y) * bulb() * 0.55 * near * (0.25 + 0.75 * max(n.y * select(1.0, -1.0, q.y > 0.0), 0.0) + 0.25 * sweep);
        // the slots it breathes through
        if (q.y < -0.60 && q.y > -0.66) { let k = fract(atan2(q.x, q.z) * 4.0); c = mix(c, hot(-0.6) * bulb() * 1.2, smoothstep(0.42, 0.36, abs(k - 0.5)) * 0.75); }
        return vec4<f32>(c, 1.0);
    }
    let s = (bottle(q.y + e) - bottle(q.y - e)) / (2.0 * e); let n = normalize(out - vec3<f32>(0.0, s, 0.0));
    let into = normalize(refract(rd, n, 1.0 / 1.30)); var i = 0.004; var hit = false; var near = 1.0;
    let steps = select(16, 46, fine); var thick = 0.0;
    for (var k = 0; k < steps; k++) {
        let w = q + into * i; if (length(w.xz) > bottle(w.y) + 0.004) { break; }
        let d = wax(w); near = min(near, d);
        if (d < 0.0018) { hit = true; break; }
        i += max(d, select(0.02, 0.006, fine)); thick = i;
    }
    let w = q + into * i; let warm = smoothstep(0.85, -0.62, w.y);
    // the water glows with the bulb under it, more where there's more of it
    let water = mix(cool(), hot(w.y), 0.25) * (0.10 + 0.62 * warm * warm) * (1.0 - exp(-min(i, 0.6) * 3.6)) * bulb();
    var c = water;
    if (hit) {
        let m = wax_n(w); let low = 0.5 - 0.5 * m.y; let rim = pow(1.0 - max(dot(-into, m), 0.0), 2.2);
        // light goes a little way into wax: its underside burns, its edges let it through
        let core = hot(w.y) * (0.26 + 1.55 * warm * low + 0.45 * warm + 0.62 * rim);
        c = mix(core * bulb() * 1.28, water * 1.5, 1.0 - exp(-i * 0.9)) + vec3<f32>(1.0, 0.96, 0.9) * pow(max(dot(reflect(into, m), normalize(vec3<f32>(-0.5, 0.6, -0.6))), 0.0), 26.0) * 0.16;
    } else { c += hot(w.y) * 0.16 * exp(-near * 26.0) * bulb(); }
    // the glass over it
    let fr = 0.03 + 0.97 * pow(1.0 - max(dot(-rd, n), 0.0), 4.5); let r = reflect(rd, n);
    let win = smoothstep(0.10, 0.04, abs(r.x + 0.55)) * smoothstep(0.75, 0.55, abs(r.y - 0.1));
    c = c * (1.0 - fr * 0.75) + mix(cool(), vec3<f32>(1.0), 0.5) * (0.055 * win + 0.10 * fr);
    return vec4<f32>(c, 1.0);
}
fn draw(uv: vec2<f32>, p: vec2<f32>) -> vec3<f32> {
    let e = u.rave.x * u.beat.w; let t = u.res.w;
    // a little closer when the song is big
    let ro = vec3<f32>(0.10 * sin(t * 0.11), 0.05 + 0.03 * sin(t * 0.083), -4.1 + 0.55 * e);
    let to = vec3<f32>(mix(0.02, 0.16, e) - ro.x * 0.5, -0.015, 0.0); let f = normalize(to - ro); let s = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), f)); let v = cross(f, s);
    let rd = normalize(f * 1.72 + s * p.x + v * p.y);
    let l = lamp(ro, rd, true);
    var c = vec3<f32>(0.0);
    let ty = (TABLE - ro.y) / min(rd.y, -1e-4); let tz = (1.25 - ro.z) / rd.z;
    if (l.a < 0.5) {
        if (rd.y < 0.0 && ty < tz) {
            // the table: dark, polished, with the lamp standing on its own reflection
            let q = ro + rd * ty; let g = noise(vec2<f32>(q.x * 2.4, q.z * 38.0)) * 0.6 + noise(vec2<f32>(q.x * 7.0, q.z * 120.0)) * 0.4;
            let n = normalize(vec3<f32>((noise(q.xz * 30.0) - 0.5) * 0.030, 1.0, (g - 0.5) * 0.05)); let r = reflect(rd, n);
            let m = lamp(q + vec3<f32>(0.0, 0.002, 0.0), r, false); let k = 0.10 + 0.70 * pow(1.0 - max(-rd.y, 0.0), 5.0);
            let far = q + r * ((1.25 - q.z) / max(r.z, 0.05));
            c = vec3<f32>(0.115, 0.066, 0.042) * (0.5 + 0.8 * g) * lit(q, vec3<f32>(0.0, 1.0, 0.0)) * 0.9 + mix(wall(far.xy) * 0.8, m.rgb, m.a) * k;
            // it stands there: dark right under it
            c *= 1.0 - 0.75 * smoothstep(0.40, 0.29, length(q.xz - vec2<f32>(LX, 0.0)));
        } else { c = wall((ro + rd * tz).xy); }
    } else { c = l.rgb; }
    // the air round it is lit as well
    let ax = p - vec2<f32>(dot(vec3<f32>(LX, 0.0, 0.0) - ro, s), 0.0) * 1.72 / dot(vec3<f32>(LX, 0.0, 0.0) - ro, f);
    c += mix(cool(), hot(0.0), 0.6) * 0.085 * exp(-length(vec2<f32>(ax.x * 1.5, max(abs(ax.y + 0.02) - 0.22, 0.0))) * 5.5) * bulb();
    return c;
}
