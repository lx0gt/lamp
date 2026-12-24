// The song's own record on a deck, close up: the needle in the groove, the grooves cut by the sound. The light catches
// it the way it does real vinyl, in two bright wedges that stand still while everything under them turns.
const PIV: vec3<f32> = vec3<f32>(1.22, 0.16, 0.62);
fn grain(r: f32) -> f32 { return noise(vec2<f32>(r * 900.0, 0.5)) * 0.6 + noise(vec2<f32>(r * 260.0, 7.5)) * 0.4; }
fn cap(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32) -> f32 { let d = b - a; let k = clamp(dot(p - a, d) / dot(d, d), 0.0, 1.0); return length(p - a - d * k) - r; }
fn tip() -> vec3<f32> { let r = 0.86 - 0.10 * fract(u.res.w * 0.004); return vec3<f32>(r * 0.80, 0.030 + 0.0025 * wav(0.3) * u.beat.w, r * 0.60 - 0.62 + 0.10); }
fn arm(p: vec3<f32>) -> vec2<f32> {
    let n = tip(); let el = vec3<f32>(n.x + 0.19, 0.115, n.z + 0.13);
    let tube = min(cap(p, PIV, el, 0.0165), cap(p, el, n + vec3<f32>(0.022, 0.045, 0.02), 0.0155));
    let base = max(length(p.xz - PIV.xz) - 0.085, abs(p.y - 0.075) - 0.075) - 0.008;
    let back = cap(p, PIV + (PIV - el) * 0.10, PIV + (PIV - el) * 0.24, 0.050);
    // the head, a small block over the needle
    let d = normalize((n - el).xz); let v = p - n - vec3<f32>(0.0, 0.034, 0.0); let l = vec3<f32>(dot(v.xz, d), v.y, dot(v.xz, vec2<f32>(-d.y, d.x)));
    let b = abs(l) - vec3<f32>(0.058, 0.014, 0.026); let shell = length(max(b, vec3<f32>(0.0))) + min(max(b.x, max(b.y, b.z)), 0.0) - 0.006;
    let pin = cap(p, n, n + vec3<f32>(0.004, 0.030, 0.003), 0.0032);
    let m = min(min(tube, back), base);
    let h = min(shell, pin);
    return vec2<f32>(min(m, h), select(0.0, 1.0, h < m));
}
fn room(d: vec3<f32>) -> vec3<f32> {
    // a window, a lamp, and the song's colours in the corners
    var c = pal(0.1) * 0.10 * (0.5 + 0.5 * d.x) + pal(0.6) * 0.10 * (0.5 - 0.5 * d.x);
    c += vec3<f32>(1.0, 0.80, 0.58) * 2.4 * smoothstep(0.86, 0.97, dot(d, normalize(vec3<f32>(-0.55, 0.75, 0.55))));
    c += pal(0.35) * 1.6 * smoothstep(0.80, 0.96, dot(d, normalize(vec3<f32>(0.75, 0.55, 0.60)))) * (0.6 + 0.8 * u.beat.x);
    return c;
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let t = u.res.w; let e = u.rave.x * u.beat.w; let beat = u.beat.x * u.beat.w;
    // the camera leans in and drifts, and comes closer when it's quiet
    let w = t * 0.05; let close = 0.20 * sin(t * 0.043);
    let ro = vec3<f32>(0.62 * sin(w), 0.80 - 0.18 * close + 0.05 * sin(t * 0.09), -1.55 + 0.25 * close + 0.12 * cos(w));
    let look = vec3<f32>(0.22 + 0.10 * sin(w * 1.3), 0.0, -0.10);
    let f = normalize(look - ro); let rt = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), f)); let up = cross(f, rt);
    let rd = normalize(f * 1.18 + rt * p0.x + up * p0.y);
    let k = -ro.y / min(rd.y, -1e-3); let h = ro + rd * k;
    let hit = rd.y < -0.01;
    let r = length(h.xz); let a = atan2(h.z, h.x); let spin = u.run.x * 1.25;
    var c = vec3<f32>(0.0);
    if (hit) {
        // the deck
        let v = vec3<f32>(0.0, 1.0, 0.0); let rf = reflect(rd, v);
        let brushed = 0.75 + 0.25 * noise(vec2<f32>(h.x * 3.0, h.z * 260.0));
        c = vec3<f32>(0.020, 0.018, 0.017) * brushed + room(rf) * 0.035 * brushed;
        c *= 1.0 - 0.75 * exp(-max(r - 1.03, 0.0) * 9.0);
        c += pal(0.1 + a / TAU) * exp(-max(r - 1.03, 0.0) * 6.5) * (0.03 + 0.55 * beat * (0.3 + e)) * smoothstep(1.0, 1.05, r);
        // the platter's dotted edge
        if (r > 1.0 && r < 1.045) { let dots = smoothstep(0.35, 0.15, abs(fract((a + spin) * 28.0) - 0.5)); c = vec3<f32>(0.10) * (0.4 + dots) + room(rf) * 0.05; }
        if (r < 1.0) {
            let tang = vec3<f32>(-sin(a), 0.0, cos(a)); let g = grain(r); let ply = smoothstep(0.35, 0.36, r) * smoothstep(0.975, 0.965, r);
            // light on grooves only shows where the groove faces between the light and you
            let l1 = normalize(vec3<f32>(-0.75, 0.95, 0.85)); let l2 = normalize(vec3<f32>(0.95, 0.70, 0.90));
            let h1 = normalize(l1 - rd); let h2 = normalize(l2 - rd); let warp = 0.018 * sin(a + spin) + 0.008 * sin(2.0 * a + 2.0 * spin + 1.0);
            let s1 = pow(max(1.0 - pow(abs(dot(h1, tang) + warp), 2.0), 0.0), 520.0); let s2 = pow(max(1.0 - pow(abs(dot(h2, tang) + warp), 2.0), 0.0), 380.0);
            c = vec3<f32>(0.0065) + room(rf) * 0.020;
            c += (vec3<f32>(1.0, 0.86, 0.70) * s1 * 0.62 + mix(pal(0.35), vec3<f32>(1.0), 0.35) * s2 * 0.50) * (0.25 + 0.95 * g) * ply;
            // a faint rainbow either side of the shine
            c += pal(r * 1.6 + 0.2) * (pow(s1, 0.18) - pow(s1, 0.5)) * 0.035 * ply * g;
            // the gaps between songs
            let gap = min(min(abs(r - 0.81), abs(r - 0.655)), abs(r - 0.50)); c *= 1.0 - 0.75 * smoothstep(0.006, 0.002, gap);
            // what's playing glows out of the grooves behind the needle and fades as it goes round
            let na = atan2(tip().z, tip().x); let gone = fract((na - a) / TAU); let b0 = band(clamp(1.0 - (r - 0.36) / 0.60, 0.0, 1.0));
            let line = 0.5 + 0.5 * sin(r * 620.0 + ring_wav(a / TAU + spin / TAU) * 9.0 * b0);
            c += pal(0.15 + r * 0.9 + t * 0.02) * line * b0 * b0 * exp(-gone * 2.3) * (0.55 + 1.6 * beat) * (0.35 + 0.9 * e) * ply;
            if (r < 0.34) {
                let q = rot(spin) * h.xz / 0.68;
                let paper = 0.94 + 0.10 * noise(q * 420.0);
                c = cover(vec2<f32>(q.x, -q.y) + 0.5, 0.0) * 0.80 * paper + room(rf) * 0.02;
                c *= 1.0 - 0.55 * smoothstep(0.006, 0.0, abs(r - 0.335)) - 0.25 * smoothstep(0.004, 0.0, abs(r - 0.11));
                if (r < 0.030) { let m = clamp(r / 0.022, 0.0, 1.0); c = select(vec3<f32>(0.01), room(reflect(rd, normalize(vec3<f32>(cos(a) * m, 1.1 - m, sin(a) * m)))) * 0.7 + 0.05, r < 0.022); }
            }
        }
        // the arm's shadow
        let sd = arm(h + vec3<f32>(-0.045, 0.035, 0.055)).x; c *= 0.38 + 0.62 * smoothstep(-0.01, 0.055, sd);
    }
    var s = 0.4; var ok = false; let most = select(5.0, k, hit);
    for (var i = 0; i < 44; i++) { let d = arm(ro + rd * s).x; if (d < 0.0008) { ok = true; break; } s += d * 0.95; if (s > most) { break; } }
    if (ok) {
        let p = ro + rd * s; let o = vec2<f32>(0.0012, 0.0); let m = arm(p);
        let n = normalize(vec3<f32>(arm(p + o.xyy).x - m.x, arm(p + o.yxy).x - m.x, arm(p + o.yyx).x - m.x));
        let rf = reflect(rd, n); let fr = 0.35 + 0.65 * pow(1.0 - max(dot(-rd, n), 0.0), 4.0);
        var metal = room(rf) * fr + vec3<f32>(0.16, 0.155, 0.15) * (0.25 + 0.75 * max(rf.y, 0.0));
        // the record in its underside
        metal = mix(metal, vec3<f32>(0.012) + pal(0.2) * 0.10 * beat, smoothstep(0.1, -0.5, rf.y) * 0.85);
        c = mix(metal, vec3<f32>(0.018) + room(rf) * 0.16, m.y);
    }
    // the far side goes soft and dark
    let deep = select(6.0, k, hit);
    c = mix(c, pal(0.1) * 0.012, smoothstep(2.2, 4.4, deep));
    // dust in the light
    let d = p0 * 9.0 + vec2<f32>(t * 0.10, t * 0.06); let id = floor(d); let at = fract(d) - 0.5 - 0.35 * vec2<f32>(sin(hash2(id) * 40.0 + t * 0.4), cos(hash2(id + 3.0) * 40.0 + t * 0.3));
    c += vec3<f32>(1.0, 0.85, 0.65) * step(0.72, hash2(id + 9.0)) * exp(-dot(at, at) * 900.0) * 0.10;
    return c;
}
