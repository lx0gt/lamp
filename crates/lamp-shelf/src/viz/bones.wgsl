// A skeleton who can dance. Every bone is worked out where it crosses the pixel, so they stay round and sharp at any
// size. His old pictures drift outward behind him in the song's colours, more of them the bigger the song gets.
// u.hops: 0 hips, 1 their right, 2 their up; 3-5 the chest; 6-8 the head; then left and right in turn: 9 shoulder,
// 11 elbow, 13 wrist, 15 fingertips, 17 hip, 19 knee, 21 ankle, 23 toes; 25 neck, 26 waist; 30 beat, into it, energy.
var<private> hz: f32 = -9.0;
var<private> hn: vec3<f32> = vec3<f32>(0.0);
var<private> hm: f32 = 0.0;   // 1: a hole, 2: a tooth, 10: something he wears, in `hc` (w: how much it shines)
var<private> hc: vec4<f32> = vec4<f32>(0.0);
var<private> near: f32 = 9.0; // how close the nearest bone passes

fn put(z: f32, n: vec3<f32>, m: f32) { if (z > hz) { hz = z; hn = n; hm = m; } }
/// A bone from a to b: thin in the middle, thick at its ends.
fn bone(p: vec2<f32>, a: vec3<f32>, b: vec3<f32>, r: f32, knob: f32) {
    let d = b.xy - a.xy; let l2 = max(dot(d, d), 1e-5);
    let t = clamp(dot(p - a.xy, d) / l2, 0.0, 1.0);
    let l = length(b - a);
    let e0 = t * l / (r * 2.2); let e1 = (1.0 - t) * l / (r * 2.2);
    let rr = r * (1.0 + knob * (exp(-e0 * e0) + exp(-e1 * e1)));
    let o = p - a.xy - d * t; let q = length(o);
    near = min(near, q - rr);
    if (q < rr) {
        let h = sqrt(max(rr * rr - q * q, 0.0));
        put(mix(a.z, b.z, t) + h, vec3<f32>(o, h) / rr, 0.0);
    }
}
fn J(k: i32) -> vec3<f32> { return u.hops[k].xyz; }
fn smin(a: f32, b: f32, k: f32) -> f32 { let h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * k * 0.25; }
fn el(p: vec3<f32>, r: vec3<f32>) -> f32 { let k = length(p / r); return (k - 1.0) * min(r.x, min(r.y, r.z)); }

fn skull(q0: vec3<f32>, jaw: f32) -> vec2<f32> {
    let q = vec3<f32>(abs(q0.x), q0.y, q0.z);
    var d = el(q - vec3<f32>(0.0, 0.040, -0.012), vec3<f32>(0.076, 0.082, 0.096));
    d = smin(d, el(q - vec3<f32>(0.0, -0.022, 0.034), vec3<f32>(0.050, 0.056, 0.052)), 0.030);
    d = smin(d, el(q - vec3<f32>(0.043, -0.016, 0.046), vec3<f32>(0.021, 0.013, 0.024)), 0.018);   // cheeks
    d = smin(d, el(q - vec3<f32>(0.024, 0.033, 0.072), vec3<f32>(0.026, 0.010, 0.014)), 0.016);    // brow
    d = smin(d, el(q - vec3<f32>(0.0, -0.056, 0.050), vec3<f32>(0.031, 0.017, 0.030)), 0.014);     // upper teeth
    // the jaw hangs from below the ears
    let c = cos(jaw); let s = sin(jaw); let k = q - vec3<f32>(0.0, -0.030, -0.005);
    let g = vec3<f32>(k.x, k.y * c + k.z * s, k.z * c - k.y * s);
    var j = el(g - vec3<f32>(0.0, -0.062, 0.050), vec3<f32>(0.036, 0.020, 0.030));
    let a = g - vec3<f32>(0.046, 0.0, 0.0); let ab = vec3<f32>(-0.016, -0.060, 0.040); let t = clamp(dot(a, ab) / dot(ab, ab), 0.0, 1.0);
    j = smin(j, length(a - ab * t) - 0.0105, 0.016);
    d = min(d, j);
    // eyes and nose
    let eye = el(q - vec3<f32>(0.029, 0.008, 0.086), vec3<f32>(0.0195, 0.0180, 0.034));
    let nose = el(vec3<f32>(q.x - 0.0055, q.y + 0.022, q.z - 0.088), vec3<f32>(0.0072, 0.0135, 0.024));
    let hole = min(eye, nose);
    d = -smin(-d, hole, 0.006);
    return vec2<f32>(d, hole);
}
// ---------------- what he wears goes by the song: u.c1.w says which
fn wears() -> i32 { return i32(u.c1.w + 0.5); }
/// The glasses come down onto his nose when it drops, and stay for a while.
fn shades() -> f32 { if (wears() == 14) { return 0.0; } let s = u.cam.y; return 0.30 * (1.0 - smoothstep(0.02, 0.34, s)) + 0.30 * smoothstep(26.0, 26.6, s); }
fn put_on(p: vec2<f32>, a: vec3<f32>, r: vec3<f32>, c: vec4<f32>) {
    let o = (p - a.xy) / r.xy; let k = dot(o, o); near = min(near, (sqrt(k) - 1.0) * min(r.x, r.y)); if (k < 1.0) { let h = sqrt(1.0 - k); let z = a.z + h * r.z; if (z > hz) { hc = c; } put(z, normalize(vec3<f32>(o / r.xy, h / r.z)), 10.0); }
}
/// The nearer of the two, with what it's made of.
fn nearest(a: vec2<f32>, d: f32, m: f32) -> vec2<f32> { if (d < a.x) { return vec2<f32>(d, m); } return a; }
fn stick(q: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r0: f32, r1: f32) -> f32 { let d = b - a; let t = clamp(dot(q - a, d) / dot(d, d), 0.0, 1.0); return length(q - a - d * t) - mix(r0, r1, t); }
/// A hat: how wide its brim is, how much that curls up at the sides, how wide and high it is and how much narrower at the top.
fn hat(q0: vec3<f32>, brim: f32, curl: f32, wide: f32, high: f32, thin: f32, dent: f32) -> vec2<f32> {
    let q = q0 - vec3<f32>(0.0, 0.082, -0.010); let z = q.z * 0.86; let l = length(vec2<f32>(q.x, z)); let top = high - dent * exp(-q.x * q.x * 1600.0) - dent * 1.2 * smoothstep(0.02, 0.10, z);
    var r = vec2<f32>(max(l - wide * (1.0 - thin * clamp(q.y / high, 0.0, 1.0)), max(q.y - top, -q.y - 0.006)) * 0.75, select(1.0, 2.0, q.y < 0.024));
    if (brim > 0.0) { let up = curl * (q.x * q.x) / (brim * brim) - 0.010 * z / brim; r = nearest(r, max(l - brim, abs(q.y - up) - 0.0035) * 0.6, 1.0); }
    return r;
}
/// As `el`, and right for flat ones too.
fn egg(p: vec3<f32>, r: vec3<f32>) -> f32 { let k = length(p / r); return k * (k - 1.0) / max(length(p / (r * r)), 1e-4); }
fn worn(q: vec3<f32>) -> vec2<f32> {
    let w = wears(); let x = vec3<f32>(abs(q.x), q.y, q.z); var r = vec2<f32>(1.0, 0.0);
    if (w == 1) {
        // a ghutra: over the head, and down at the sides and behind; the agal on it
        let a = atan2(q.x, q.z + 0.016); let fold = 0.0030 * sin(a * 17.0 + q.y * 22.0) * smoothstep(0.06, -0.06, q.y); var top = egg(q - vec3<f32>(0.0, 0.036, -0.016), vec3<f32>(0.086, 0.094, 0.107)); top = max(top, -max(q.y - 0.066 - 6.0 * q.x * q.x, 0.030 - q.z));
        let l = length(vec2<f32>(q.x, (q.z + 0.016) * 0.84)); let sway = 0.010 * sin(u.show.y * 1.5708 + 0.5) * smoothstep(0.0, -0.15, q.y); var side = max(abs(l - 0.0875 - 0.30 * max(0.03 - q.y, 0.0) - fold - sway) - 0.0045, max(q.z - 0.045 + 0.10 * max(-q.y, 0.0), max(q.y - 0.050, -0.185 - q.y))) * 0.62;
        r = nearest(vec2<f32>(min(top, side), 1.0), 1.0, 0.0); let k = (length(vec2<f32>(q.x / 0.0815, (q.z + 0.016) / 0.1020)) - 1.0) * 0.088; for (var i = 0; i < 2; i++) { r = nearest(r, length(vec2<f32>(k, q.y - 0.083 - 0.0125 * f32(i) - 0.06 * (q.z + 0.016))) - 0.0076, 2.0); }
    } else if (w == 2) {
        // a cap, the wrong way round
        r = vec2<f32>(max(egg(q - vec3<f32>(0.0, 0.052, -0.013), vec3<f32>(0.0835, 0.086, 0.103)), 0.052 - q.y - 0.10 * (q.z + 0.013)), select(1.0, 2.0, q.y < 0.064 - 0.10 * (q.z + 0.013))); r = nearest(r, egg(q - vec3<f32>(0.0, 0.058, -0.122), vec3<f32>(0.062, 0.007, 0.056)) * 0.7, 1.0); r = nearest(r, length(q - vec3<f32>(0.0, 0.139, -0.013)) - 0.008, 2.0);
    } else if (w == 3 || w == 8) {
        // headphones, lit
        let c = vec3<f32>(x.x, x.y - 0.034, x.z + 0.008); r = vec2<f32>(max(length(vec2<f32>(length(c.xy * vec2<f32>(1.03, 0.96)) - 0.0935, c.z)) - 0.0085, -c.y), 1.0); r = nearest(r, egg(x - vec3<f32>(0.090, 0.010, -0.006), vec3<f32>(0.019, 0.036, 0.033)), 1.0); r = nearest(r, length(vec2<f32>(length(x.yz - vec2<f32>(0.010, -0.006)) - 0.023, x.x - 0.1065)) - 0.0042, 3.0);
    } else if (w == 4) {
        // a mohawk
        r = vec2<f32>(1.0, 3.0); for (var i = 0; i < 8; i++) { let a = 1.02 - 0.37 * f32(i); let d = vec3<f32>(0.0, cos(a), sin(a)); r = nearest(r, stick(vec3<f32>(q.x * 0.8, q.y, q.z), vec3<f32>(0.0, 0.040, -0.012) + d * vec3<f32>(0.0, 0.074, 0.086), vec3<f32>(0.0, 0.040, -0.012) + d * vec3<f32>(0.0, 0.172, 0.176) * (1.0 + 0.05 * u.beat.x), 0.0190, 0.0020) * 0.9, 3.0); }
    } else if (w == 5) {
        let n = noise(vec2<f32>(q.x * 60.0 + q.z * 37.0, q.y * 60.0 - q.z * 41.0)); r = vec2<f32>(max(length((q - vec3<f32>(0.0, 0.062, -0.030)) * vec3<f32>(0.96, 1.0, 1.0)) - 0.146 - 0.010 * n, -max(max(abs(q.x) - 0.066, q.y - 0.076), 0.012 - q.z)) * 0.7, 1.0);
    } else if (w == 6) { r = hat(q, 0.135, 0.016, 0.0830, 0.130, -0.06, 0.0); }
    else if (w == 7) { r = hat(q, 0.142, 0.020, 0.0850, 0.082, 0.16, 0.020); }
    else if (w == 9) { r = hat(q, 0.185, 0.080, 0.0850, 0.098, 0.20, 0.026); }
    else if (w == 10) { r = hat(q, 0.190, -0.020, 0.0850, 0.062, 0.14, 0.0); }
    else if (w == 11) { r = hat(q, 0.0, 0.0, 0.0780, 0.088, 0.17, 0.0); r.y = 1.0; let s = vec3<f32>(0.0, 0.170, -0.010); r = nearest(r, stick(q, s, vec3<f32>(-0.066, 0.166, 0.010), 0.0022, 0.0022), 2.0); r = nearest(r, stick(q, vec3<f32>(-0.070, 0.164, 0.012), vec3<f32>(-0.078 + 0.012 * sin(u.show.y * 3.1416), 0.112, 0.016), 0.0030, 0.0075), 2.0); }
    else if (w == 12) { r = vec2<f32>(max(egg(q - vec3<f32>(0.0, 0.092, 0.004), vec3<f32>(0.098, 0.040, 0.120)), 0.062 - q.y), 1.0); r = nearest(r, egg(q - vec3<f32>(0.0, 0.074, 0.112), vec3<f32>(0.058, 0.007, 0.032)) * 0.7, 1.0); }
    else if (w == 13) { let y = q.y - 0.100; r = vec2<f32>(max(length(vec2<f32>(q.x, q.z + 0.012)) - 0.062 * (1.0 - y / 0.165), -y) * 0.8, 1.0 + 2.0 * step(0.5, fract(y * 26.0 + atan2(q.x, q.z + 0.012) / TAU))); r = nearest(r, length(q - vec3<f32>(0.0, 0.268, -0.012)) - 0.017 - 0.004 * noise(q.xy * 300.0), 2.0); }
    let up = shades();
    if (up < 0.28) {
        let g = x - vec3<f32>(0.0, up + 0.006, 0.0); var d = egg(g - vec3<f32>(0.0315, 0.0060, 0.0985), vec3<f32>(0.0290, 0.0250, 0.0070)); if (w != 14) { d = max(d, g.y - 0.0205); }
        r = nearest(r, d, 4.0); r = nearest(r, min(stick(g, vec3<f32>(0.0, 0.0165, 0.1010), vec3<f32>(0.020, 0.0165, 0.1000), 0.0028, 0.0028), stick(g, vec3<f32>(0.055, 0.0165, 0.0960), vec3<f32>(0.0800, 0.0150, 0.004), 0.0026, 0.0026)), 5.0);
    }
    return r;
}
/// Colour and shine of each of its parts.
fn cloth(part: f32, q: vec3<f32>) -> vec4<f32> {
    let w = wears(); let own = pal(0.12 + u.res.w * 0.02); let lit = own / max(max(own.r, own.g), max(own.b, 0.05));
    if (part > 4.5) { return vec4<f32>(0.03, 0.03, 0.035, 0.9); } if (part > 3.5) { return select(vec4<f32>(0.012, 0.012, 0.016, 1.0), vec4<f32>(mix(lit, vec3<f32>(1.0), 0.15) * 0.7, 1.0), w == 14); }
    if (part > 2.5) { return vec4<f32>(lit, select(-1.0, 0.25, w == 13)); }
    let second = part > 1.5;
    switch w {
        case 1: { return select(vec4<f32>(0.90, 0.89, 0.86, 0.0), vec4<f32>(0.014, 0.013, 0.013, 0.25), second); }
        case 2: { return select(vec4<f32>(0.035, 0.035, 0.042, 0.10), vec4<f32>(lit * 0.55, 0.10), second); }
        case 5: { return vec4<f32>(0.055, 0.030, 0.018, 0.0); }
        case 6: { return select(vec4<f32>(0.020, 0.020, 0.024, 0.45), vec4<f32>(0.42, 0.03, 0.05, 0.4), second); }
        case 7: { return select(vec4<f32>(0.10, 0.085, 0.080, 0.05), vec4<f32>(0.015, 0.014, 0.014, 0.3), second); }
        case 9: { return select(vec4<f32>(0.34, 0.19, 0.085, 0.10), vec4<f32>(0.09, 0.040, 0.018, 0.4), second); }
        case 10: { return select(vec4<f32>(vec3<f32>(0.80, 0.62, 0.34) * (0.72 + 0.28 * step(0.4, fract(length(q.xz) * 130.0))), 0.0), vec4<f32>(lit * 0.7, 0.1), second); }
        case 11: { return select(vec4<f32>(0.46, 0.030, 0.040, 0.05), vec4<f32>(0.02, 0.02, 0.02, 0.2), second); }
        case 12: { return vec4<f32>(vec3<f32>(0.16, 0.15, 0.14) * (0.7 + 0.3 * step(0.5, fract((q.x + q.z) * 45.0)) + 0.2 * step(0.5, fract((q.x - q.z) * 45.0))), 0.0); }
        case 13: { return select(vec4<f32>(0.86, 0.84, 0.80, 0.2), vec4<f32>(0.95, 0.93, 0.90, 0.0), second); }
        default: { return vec4<f32>(0.030, 0.030, 0.036, 0.6); }
    }
}
/// Round his neck: gold, or a bow tie.
fn neck(p: vec2<f32>) {
    let w = wears(); let c = J(3); let x = J(4); let y = J(5); let z = cross(x, y); let k = u.hops[3].w; let o = p - c.xy; if (dot(o, o) > 0.085) { return; }
    if (w == 2) { for (var i = 0; i < 27; i++) { let a = (f32(i) / 26.0 * 2.0 - 1.0); let h = a * 1.72; let b = c + (x * 0.088 * sin(h) + y * (0.150 - 0.125 * cos(h * 0.92)) + z * (0.060 + 0.066 * cos(h))) * k; put_on(p, b, vec3<f32>(0.0088), vec4<f32>(1.0, 0.64, 0.18, 1.0)); }
        let sw = 0.02 * sin(u.show.y * 3.1416); let m = c + (x * sw + y * -0.002 + z * 0.140) * k; put_on(p, m, vec3<f32>(0.026, 0.026, 0.008), vec4<f32>(1.0, 0.66, 0.20, 1.0)); put_on(p, m + z * 0.004, vec3<f32>(0.017, 0.017, 0.008), vec4<f32>(0.75, 0.9, 1.0, 1.0)); }
    if (w == 6 || w == 11) { let m = c + (y * 0.150 + z * 0.085) * k; let col = select(vec4<f32>(0.02, 0.02, 0.024, 0.6), vec4<f32>(0.5, 0.03, 0.05, 0.4), w == 6); for (var s = -1.0; s < 2.0; s += 2.0) { for (var i = 1; i < 6; i++) { let f = f32(i); put_on(p, m + x * s * 0.0088 * f, vec3<f32>(0.0088, 0.0062 + 0.0033 * f, 0.010), col); } } put_on(p, m + z * 0.004, vec3<f32>(0.010, 0.0105, 0.011), col); }
}
fn head(p: vec2<f32>) {
    let c = J(6); let sc = 1.16 * u.hops[6].w;
    let o = (p - c.xy) / sc;
    near = min(near, (length(o - J(8).xy * 0.012) - 0.095) * sc);
    // (only as far as what he has on)
    let w = wears(); let up_ = shades() < 0.28; let far_ = select(select(0.026, 0.075, w > 0 || up_), 0.105, w == 9 || w == 10 || w == 13 || w == 1); if (dot(o, o) > far_) { return; }
    let deep_ = select(0.16, 0.24, w > 0); let end_ = deep_ + 0.18 + select(0.0, 0.06, w > 0);
    let x = J(7); let y = J(8); let zc = cross(x, y);
    let ro = vec3<f32>(dot(vec3<f32>(o, deep_), x), dot(vec3<f32>(o, deep_), y), dot(vec3<f32>(o, deep_), zc));
    let rd = vec3<f32>(-x.z, -y.z, -zc.z);
    let jaw = 0.05 + 0.34 * smoothstep(0.35, 0.75, band(0.52)) * u.hops[30].y;
    var t = 0.0; var gap = 1.0; var on = vec2<f32>(1.0, 0.0); let has = w > 0 || up_; var least = 1.0;
    for (var i = 0; i < 48; i++) {
        let at = ro + rd * t; var d = skull(at, jaw).x; on = vec2<f32>(1.0, 0.0); if (has) { on = worn(at); if (on.x < d) { least = min(least, on.x); d = on.x; } else { on.y = 0.0; } }
        gap = d; if (d < 0.0004) { break; }
        t += d * 0.85;
        if (t > end_) { near = min(near, mix(least * sc, near, smoothstep(0.45, 1.0, dot(o, o) / far_))); return; }
    }
    if (gap > 0.003) { return; }
    let q = ro + rd * t; let e = vec2<f32>(0.0012, 0.0);
    if (on.y > 0.5) {
        let g = on.x; let n = normalize(vec3<f32>(worn(q + e.xyy).x - g, worn(q + e.yxy).x - g, worn(q + e.yyx).x - g) + vec3<f32>(1e-6)); let z = c.z + (deep_ - t) * sc; if (z > hz) { hc = cloth(on.y, q); } near = min(near, -0.01); put(z, normalize(x * n.x + y * n.y + zc * n.z), 10.0); return;
    }
    let f = skull(q, jaw);
    let n = normalize(vec3<f32>(skull(q + e.xyy, jaw).x - f.x, skull(q + e.yxy, jaw).x - f.x, skull(q + e.yyx, jaw).x - f.x));
    var m = 0.0;
    if (f.y < 0.0022) { m = 1.0; }
    else if (q.z > 0.040 && abs(q.x) < 0.030 && q.y < -0.054 && q.y > -0.112) {
        // teeth: lines between them, and the gap
        let a = atan2(q.x, q.z - 0.020); m = 2.0 + smoothstep(0.32, 0.5, abs(fract(a * 6.5) - 0.5));
    }
    put(c.z + (deep_ - t) * sc, normalize(x * n.x + y * n.y + zc * n.z), m);
}
fn chest(p: vec2<f32>) {
    let c = J(3); let x = J(4); let y = J(5); let z = cross(x, y); let k = u.hops[3].w;
    let o = p - c.xy;
    if (dot(o, o) > 0.085) { return; }
    let breath = 1.0 + 0.03 * u.beat.x;
    for (var i = 0; i < 9; i++) {
        let f = f32(i) / 8.0;
        let wide = (0.072 + 0.076 * sin(min(f * 1.35 + 0.28, 1.75))) * breath * k; let deep = wide * 0.74;
        let mid = c + y * (0.150 - 0.300 * f) * k;
        // the lower ones don't reach the breastbone
        let reach = select(0.92, 0.92 - 0.16 * f32(i - 6), i > 6);
        for (var s = -1.0; s < 2.0; s += 2.0) {
            var a = mid - z * deep; 
            for (var j = 1; j < 7; j++) {
                let h = f32(j) / 6.0 * PI * reach;
                let b = mid + x * (s * wide * sin(h)) - z * (deep * cos(h)) - y * (0.052 * (0.5 - 0.5 * cos(h)) - 0.016 * sin(h)) * k;
                bone(p, a, b, 0.0062, 0.0);
                a = b;
            }
        }
    }
    let front = z * 0.098 * k;
    bone(p, c + y * 0.118 * k + front * 0.92, c - y * 0.060 * k + front * 1.10, 0.0125, 0.25);
    for (var s = -1.0; s < 2.0; s += 2.0) {
        let sh = J(select(9, 10, s > 0.0));
        bone(p, c + y * 0.128 * k + front * 0.9 + x * s * 0.018, sh + y * 0.018, 0.0085, 0.45);
        // shoulder blade
        bone(p, sh - y * 0.01 - z * 0.03, c + x * s * 0.07 - y * 0.055 - z * 0.105, 0.0165, 0.1);
        bone(p, sh - z * 0.035, c + x * s * 0.062 + y * 0.06 - z * 0.105, 0.0125, 0.1);
    }
}
fn spine(p: vec2<f32>, a: vec3<f32>, b: vec3<f32>, n: i32, r: f32) {
    let dir = normalize(b - a); let side = normalize(cross(dir, vec3<f32>(0.0, 0.0, 1.0)) + vec3<f32>(1e-4, 0.0, 0.0));
    for (var i = 0; i < n; i++) {
        let f = (f32(i) + 0.5) / f32(n); let m = mix(a, b, f);
        bone(p, m - dir * r * 0.30, m + dir * r * 0.30, r, 0.0);
        bone(p, m - side * r * 1.75, m + side * r * 1.75, r * 0.34, 0.2);
    }
}
fn pelvis(p: vec2<f32>) {
    let c = J(0); let x = J(1); let y = J(2); let z = cross(x, y); let k = u.hops[0].w;
    let o = p - c.xy; if (dot(o, o) > 0.045) { return; }
    for (var s = -1.0; s < 2.0; s += 2.0) {
        // the wing, as a fan of short ridges, then the ring below
        var a = c + (x * s * 0.030 + y * 0.070 - z * 0.050) * k;
        for (var j = 1; j < 7; j++) {
            let h = f32(j) / 6.0;
            let b = c + (x * s * (0.030 + 0.112 * sin(h * 1.75)) + y * (0.070 + 0.046 * sin(h * 2.6) - 0.052 * h) + z * (-0.050 + 0.115 * h)) * k;
            bone(p, a, b, 0.0125, 0.0);
            bone(p, b, c + (x * s * (0.045 + 0.045 * h) - y * 0.015 + z * (-0.035 + 0.045 * h)) * k, 0.0135, 0.0);
            a = b;
        }
        let hip = c + (x * s * 0.092 - y * 0.030 + z * 0.012) * k;
        bone(p, hip, c + (x * s * 0.018 - y * 0.062 + z * 0.055) * k, 0.0135, 0.3);
        bone(p, hip, c + (x * s * 0.052 - y * 0.125 - z * 0.012) * k, 0.0140, 0.2);
        bone(p, c + (x * s * 0.052 - y * 0.125 - z * 0.012) * k, c + (x * s * 0.018 - y * 0.068 + z * 0.052) * k, 0.0100, 0.1);
    }
    bone(p, c + (y * 0.075 - z * 0.05) * k, c + (-y * 0.055 - z * 0.065) * k, 0.0240, -0.2);
}
fn limbs(p: vec2<f32>) {
    for (var s = 0; s < 2; s++) {
        let side = f32(s) * 2.0 - 1.0;
        let sh = J(9 + s); let el = J(11 + s); let wr = J(13 + s); let tip = J(15 + s);
        bone(p, sh, el, 0.0140, 0.85);
        let along = normalize(wr - el); let across = normalize(cross(along, vec3<f32>(0.12, 0.2, 1.0)));
        bone(p, el - across * 0.010, wr - across * 0.013, 0.0085, 0.55);
        bone(p, el + across * 0.011, wr + across * 0.012, 0.0075, 0.50);
        if (distance(p, wr.xy) < 0.24) {
            bone(p, wr - across * 0.012, wr + across * 0.012 + along * 0.014, 0.0110, 0.0);
            let len = distance(tip, wr); let open = 0.55 + 0.45 * u.beat.x;
            for (var f = 0; f < 5; f++) {
                let k = f32(f) - 2.0; let thumb = f == 0;
                let dir = normalize(along + across * k * select(0.16, 0.34, thumb) * (0.7 + open * 0.6) * side);
                let a = wr + along * 0.020 + across * k * 0.0075 * side;
                let m = a + dir * len * select(0.46, 0.34, thumb);
                let l = select(1.0 - 0.10 * abs(k - 0.4), 0.72, thumb);
                let curl = normalize(dir + vec3<f32>(0.0, -0.10, 0.22) * (1.2 - open));
                bone(p, a, m, 0.0048, 0.45);
                bone(p, m, m + curl * len * 0.30 * l, 0.0043, 0.45);
                bone(p, m + curl * len * 0.30 * l, m + normalize(curl + vec3<f32>(0.0, -0.2, 0.1)) * len * 0.52 * l, 0.0037, 0.35);
            }
        }
        let hip = J(17 + s); let kn = J(19 + s); let an = J(21 + s); let toe = J(23 + s);
        bone(p, hip + vec3<f32>(side * 0.022, -0.012, 0.0), kn, 0.0170, 0.85);
        bone(p, hip, hip + vec3<f32>(side * 0.022, -0.012, 0.0), 0.0150, 0.3);
        bone(p, kn + vec3<f32>(0.0, 0.004, 0.030), kn + vec3<f32>(0.0, -0.004, 0.030), 0.0165, 0.0);
        let down = normalize(an - kn); let out = normalize(cross(down, vec3<f32>(0.0, 0.0, 1.0)) * -side + vec3<f32>(1e-4, 0.0, 0.0));
        bone(p, kn - down * -0.012, an, 0.0130, 0.85);
        bone(p, kn + out * 0.021 + down * 0.03, an + out * 0.017, 0.0066, 0.7);
        if (distance(p, an.xy) < 0.26) {
            let f = normalize(toe - an); let w = normalize(cross(f, vec3<f32>(0.0, 1.0, 0.1)) + vec3<f32>(1e-4, 0.0, 0.0));
            bone(p, an, an - f * 0.045 - vec3<f32>(0.0, 0.040, 0.0), 0.0165, 0.1);
            for (var i = 0; i < 5; i++) {
                let k = (f32(i) - 2.0); let t = mix(an, toe, 0.62) + w * k * 0.0125;
                bone(p, an + f * 0.02 - vec3<f32>(0.0, 0.012, 0.0) + w * k * 0.006, t, 0.0056, 0.45);
                bone(p, t, t + f * 0.055 * (1.0 - 0.08 * abs(k + side)) + w * k * 0.002, 0.0050, 0.40);
            }
        }
    }
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let t = u.res.w; let e = u.hops[30].z * u.beat.w; let beat = u.beat.x * u.beat.w; let f60 = u.beat.z * 60.0;
    let wild = smoothstep(0.50, 0.85, e); let S = 0.435;
    let q = p0 / S + vec2<f32>(0.0, 1.045);
    let floor_y = 0.035;
    // the room: smoke lit from behind him
    let sm = fbm(p0 * 2.3 + vec2<f32>(t * 0.03, -t * 0.05)); let sm2 = fbm(p0 * 5.0 - vec2<f32>(t * 0.05, t * 0.02));
    let r = length((p0 - vec2<f32>(0.0, 0.06)) * vec2<f32>(0.80, 1.0));
    let thick = smoothstep(0.30, 0.72, sm) * (0.35 + 1.3 * sm2);
    var c = pal(0.10 + 0.25 * sm + t * 0.012) * exp(-r * r * 9.0) * (0.02 + 0.30 * thick) * (0.35 + 0.75 * e + (0.25 + 0.9 * e) * beat) * 0.62;
    c += pal(0.62 + t * 0.012) * exp(-r * 3.0) * thick * 0.05;
    // one lamp above him
    let cone = p0.x / (0.10 + 0.34 * (0.62 - p0.y)); let lamp = exp(-cone * cone * 2.6) * smoothstep(-0.62, 0.55, p0.y);
    c += mix(vec3<f32>(1.0, 0.86, 0.66), pal(0.15), 0.35 + 0.5 * wild) * lamp * (0.4 + 0.9 * sm2) * (0.045 + 0.05 * beat) * (1.0 - 0.6 * wild);
    if (q.y < floor_y) {
        // a wet floor: the picture before, upside down
        let dy = floor_y - q.y; let rip = (noise(vec2<f32>(q.x * 9.0, dy * 60.0 - t * 0.6)) - 0.5) * 0.010 * (1.0 + dy * 6.0);
        let m = vec2<f32>(p0.x + rip, ((floor_y + dy * 1.15) - 1.045) * S);
        c = c * 0.35 + before(vec2<f32>(m.x / u.res.z + 0.5, 0.5 - m.y)) * 0.42 * exp(-dy * 2.4);
    }
    // everything he was, moving off outward and changing colour
    if (wild > 0.003) {
        let ctr = vec2<f32>(0.0, 0.02); let v = p0 - ctr;
        let swirl = (vec2<f32>(fbm(p0 * 2.0 + vec2<f32>(t * 0.2, 0.0)), fbm(p0 * 2.0 + vec2<f32>(5.0, -t * 0.17))) - 0.47) * 0.013;
        let o = ctr + rot(0.0032 * sin(t * 0.31) * f60) * v * (1.0 - (0.0080 + 0.0130 * beat) * f60) + swirl * f60;
        let old = before(vec2<f32>(o.x / u.res.z + 0.5, 0.5 - o.y));
        let g = dot(old, vec3<f32>(0.3, 0.5, 0.2)); let tint = pal(length(v) * 0.9 - t * 0.10);
        c = max(c, mix(old, tint / max(dot(tint, vec3<f32>(0.3, 0.5, 0.2)), 0.05) * g, 0.16 * f60) * keep(mix(0.05, 0.62, wild)) * smoothstep(0.0, 0.25, wild));
    }
    if (abs(q.x) < 1.25 && q.y > -0.10) {
        head(q); chest(q); pelvis(q); limbs(q); neck(q);
        spine(q, J(0) + J(2) * 0.07 - cross(J(1), J(2)) * 0.045, J(3) - J(5) * 0.10 - cross(J(4), J(5)) * 0.085, 6, 0.0165);
        spine(q, J(3) - J(5) * 0.10 - cross(J(4), J(5)) * 0.095, J(25) - cross(J(4), J(5)) * 0.03, 8, 0.0125);
        spine(q, J(25) - cross(J(4), J(5)) * 0.03, J(6) - J(8) * 0.055 - cross(J(7), J(8)) * 0.02, 5, 0.0110);
        let px = 1.2 / (u.res.y * S);
        // light bleeding round him, in time
        let own = pal(0.20 + t * 0.02);
        c += own * (exp(-max(near, 0.0) * 34.0) * (0.05 + 0.20 * beat * e) + exp(-max(near, 0.0) * 9.0) * 0.05 * e);
        if (hz > -8.0) {
            let n = hn; let grain = 0.86 + 0.28 * noise(q * 150.0) * noise(q * 41.0);
            let key = max(dot(n, normalize(vec3<f32>(-0.45, 0.72, 0.55))), 0.0);
            let back = pow(1.0 - clamp(n.z, 0.0, 1.0), 2.2);
            let deep = smoothstep(-0.16, 0.10, hz);
            var b = vec3<f32>(0.80, 0.71, 0.56) * grain * (0.04 + 1.35 * key * key + 0.12 * key) * mix(0.18, 1.0, deep);
            b += pal(0.05 + t * 0.02) * back * smoothstep(-0.5, 0.6, n.x) * (0.55 + 0.9 * beat) * mix(0.4, 1.0, deep) * 1.3;
            b += pal(0.55 + t * 0.02) * back * smoothstep(-0.5, 0.6, -n.x) * (0.55 + 0.9 * beat) * mix(0.5, 1.0, deep);
            // when it's loud he lights up from inside
            b = mix(b, b * 0.75 + pal(q.y * 0.30 - t * 0.12) * (0.25 + 0.75 * n.z) * (0.45 + 1.7 * beat), wild * 0.72);
            if (hm > 9.0) {
                // cloth, felt, gold or black glass
                let shine = max(hc.w, 0.0); let h = max(dot(n, normalize(vec3<f32>(-0.25, 0.40, 0.95))), 0.0); let sky = smoothstep(0.25, 0.55, n.y + 0.25 * n.x) * smoothstep(0.95, 0.6, n.y);
                b = hc.rgb * (0.05 + 0.95 * key + 0.10 * n.y) * mix(0.35, 1.0, deep) + hc.rgb * (pal(0.05 + t * 0.02) * smoothstep(-0.5, 0.6, n.x) + pal(0.55 + t * 0.02) * smoothstep(-0.5, 0.6, -n.x)) * back * (0.8 + 1.0 * beat);
                b += shine * (vec3<f32>(1.0, 0.96, 0.9) * (0.9 * pow(h, 90.0) + 0.16 * pow(h, 12.0)) + pal(0.4 + 0.3 * n.x + t * 0.05) * sky * (0.10 + 0.55 * wild)) * mix(vec3<f32>(1.0), hc.rgb, 0.6 * step(0.5, max(hc.r, hc.b)));
                if (hc.w < 0.0) { b = hc.rgb * (0.25 + 0.5 * n.z) * (0.35 + 0.5 * e + 1.6 * beat); }
            }
            else if (hm > 1.5) { b *= mix(1.15, 0.28, hm - 2.0); }
            else if (hm > 0.5) { b = b * 0.03 + pal(0.33 + t * 0.03) * (0.02 + (0.25 + 1.6 * wild) * beat * u.hops[30].y); }
            // his edge against what's behind, without steps
            c = mix(c * 0.3, b, smoothstep(0.0, 0.35, n.z + select(0.0, 1.0, hm > 0.5 && hm < 9.0)));
        } else {
            c *= smoothstep(-px, px * 9.0, near) * 0.35 + 0.65;
        }
    }
    return c;
}
