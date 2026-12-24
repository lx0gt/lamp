// A skeleton who can dance. Every bone is worked out where it crosses the pixel, so they stay round and sharp at any
// size. His old pictures drift outward behind him in the song's colours, more of them the bigger the song gets.
// u.hops: 0 hips, 1 their right, 2 their up; 3-5 the chest; 6-8 the head; then left and right in turn: 9 shoulder,
// 11 elbow, 13 wrist, 15 fingertips, 17 hip, 19 knee, 21 ankle, 23 toes; 25 neck, 26 waist; 30 beat, into it, energy.
var<private> hz: f32 = -9.0;
var<private> hn: vec3<f32> = vec3<f32>(0.0);
var<private> hm: f32 = 0.0;   // 1: a hole, 2: a tooth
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
fn head(p: vec2<f32>) {
    let c = J(6); let sc = 1.16 * u.hops[6].w;
    let o = (p - c.xy) / sc;
    near = min(near, (length(o - J(8).xy * 0.012) - 0.095) * sc);
    if (dot(o, o) > 0.026) { return; }
    let x = J(7); let y = J(8); let zc = cross(x, y);
    let ro = vec3<f32>(dot(vec3<f32>(o, 0.16), x), dot(vec3<f32>(o, 0.16), y), dot(vec3<f32>(o, 0.16), zc));
    let rd = vec3<f32>(-x.z, -y.z, -zc.z);
    let jaw = 0.05 + 0.34 * smoothstep(0.35, 0.75, band(0.52)) * u.hops[30].y;
    var t = 0.0;
    for (var i = 0; i < 40; i++) {
        let d = skull(ro + rd * t, jaw).x;
        if (d < 0.0004) { break; }
        t += d * 0.85;
        if (t > 0.34) { return; }
    }
    let q = ro + rd * t; let e = vec2<f32>(0.0012, 0.0);
    let f = skull(q, jaw);
    let n = normalize(vec3<f32>(skull(q + e.xyy, jaw).x - f.x, skull(q + e.yxy, jaw).x - f.x, skull(q + e.yyx, jaw).x - f.x));
    var m = 0.0;
    if (f.y < 0.0022) { m = 1.0; }
    else if (q.z > 0.040 && abs(q.x) < 0.030 && q.y < -0.054 && q.y > -0.112) {
        // teeth: lines between them, and the gap
        let a = atan2(q.x, q.z - 0.020); m = 2.0 + smoothstep(0.32, 0.5, abs(fract(a * 6.5) - 0.5));
    }
    put(c.z + (0.16 - t) * sc, normalize(x * n.x + y * n.y + zc * n.z), m);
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
        head(q); chest(q); pelvis(q); limbs(q);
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
            if (hm > 1.5) { b *= mix(1.15, 0.28, hm - 2.0); }
            else if (hm > 0.5) { b = b * 0.03 + pal(0.33 + t * 0.03) * (0.02 + (0.25 + 1.6 * wild) * beat * u.hops[30].y); }
            // his edge against what's behind, without steps
            c = mix(c * 0.3, b, smoothstep(0.0, 0.35, n.z + select(0.0, 1.0, hm > 0.5)));
        } else {
            c *= smoothstep(-px, px * 9.0, near) * 0.35 + 0.65;
        }
    }
    return c;
}
