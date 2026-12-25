// A field at the end of a summer day, off an old tape. Somebody far away flies a kite with the cover on it. Every beat runs
// through the grass towards you, the light comes up with the song, and at the drop there's too much of it.
const GOLD: vec3<f32> = vec3<f32>(1.0, 0.815, 0.392);
const SUN: vec3<f32> = vec3<f32>(1.0, 0.539, 0.045);
const GREEN: vec3<f32> = vec3<f32>(0.205, 0.460, 0.045);
const BLUE: vec3<f32> = vec3<f32>(0.200, 0.485, 0.740);
const PINK: vec3<f32> = vec3<f32>(0.776, 0.171, 0.144);
const FAR: f32 = -0.060;   // where the ground ends
const ROWS: i32 = 15;
fn sun_at() -> vec2<f32> { return vec2<f32>(0.37, 0.030 + 0.020 * u.road.x); }
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 { let d = b - a; let k = clamp(dot(p - a, d) / max(dot(d, d), 1e-9), 0.0, 1.0); return length(p - a - d * k); }
/// What the light does to everything: how much there is of it.
fn day() -> f32 { return 0.80 + 0.75 * u.road.x; }

fn heaven(p: vec2<f32>) -> vec3<f32> {
    let t = u.run.x; let s = sun_at(); let v = p - s; let d = length(v);
    let up = p.y - FAR;
    var c = mix(GOLD * 1.05, mix(GOLD, BLUE, 0.80) * 0.80, smoothstep(0.02, 0.34, up + 0.05 * p.x * 0.0 - 0.10 * exp(-d * 2.4)));
    c = mix(c, BLUE * 0.62, smoothstep(0.24, 0.62, up) * 0.85);
    // clouds, lit from behind
    let q = vec2<f32>(p.x * 1.25 - t * 0.010, up * 3.3 + p.x * 0.15) + 3.0;
    let n = fbm(q + 0.35 * fbm(q * 2.1 + t * 0.012)); let m = fbm(q + vec2<f32>(0.045, 0.10));
    let puff = smoothstep(0.50, 0.74, n) * smoothstep(0.03, 0.20, up);
    let edge = clamp((n - m) * 5.0 + 0.5, 0.0, 1.0);
    c = mix(c, mix(GOLD * 0.80 + PINK * 0.20, vec3<f32>(1.25, 1.12, 0.86), edge) * (0.85 + 0.7 * exp(-d * 2.6)), puff * 0.78);
    // the sun, like a child would draw it, only too bright to look at
    let a = atan2(v.y, v.x); let r = 0.058 + 0.018 * u.road.x + 0.006 * u.beat.x * u.beat.w;
    let ray = 0.5 + 0.5 * cos(a * 14.0 + t * 0.10); let ray2 = 0.5 + 0.5 * cos(a * 9.0 - t * 0.07 + 1.0);
    c += vec3<f32>(1.0, 0.62, 0.08) * exp(-max(d - r, 0.0) * 11.0) * (0.95 + 0.75 * ray * ray2) * (1.0 + 1.0 * u.road.x);
    c += vec3<f32>(1.0, 0.78, 0.26) * exp(-max(d - r, 0.0) * 42.0) * 1.5;
    c += GOLD * exp(-d * 2.7) * (0.30 + 0.45 * u.road.x);
    c = mix(c, vec3<f32>(5.6, 5.1, 3.1), smoothstep(r + 0.004, r - 0.016, d));
    return c;
}
fn hills(p: vec2<f32>, c0: vec3<f32>) -> vec3<f32> {
    var c = c0; let s = sun_at(); let px = 1.4 / u.res.y;
    let lit = exp(-abs(p.x - s.x) * 2.0);
    let h1 = FAR + 0.036 + 0.026 * sin(p.x * 2.3 + 0.6) + 0.050 * noise(vec2<f32>(p.x * 2.1 + 4.0, 1.0)) + 0.010 * noise(vec2<f32>(p.x * 7.0, 2.0));
    c = mix(c, mix(GOLD * 0.62, BLUE * 0.60, 0.38) * (0.85 + 0.75 * lit), smoothstep(h1 + px, h1 - px, p.y) * 0.72);
    // trees along the far edge of the field
    let k = floor(p.x * 34.0); var top = 0.0;
    for (var i = -1; i <= 1; i++) { let g = k + f32(i); let x = (g + 0.5 + 0.6 * (hash2(vec2<f32>(g, 3.0)) - 0.5)) / 34.0; let r = 0.013 + 0.013 * hash2(vec2<f32>(g, 5.0)); let on = step(0.35, noise(vec2<f32>(g * 0.11, 9.0)));
        top = max(top, on * (sqrt(max(r * r - (p.x - x) * (p.x - x), 0.0)) * 1.5 + 0.004 * noise(p * 140.0))); }
    let h2 = FAR + 0.008 + top;
    c = mix(c, mix(GREEN * 0.42 + GOLD * 0.10, GOLD * 0.75, 0.30 + 0.45 * lit), smoothstep(h2 + px, h2 - px, p.y) * 0.90);
    // one house
    let q = (p - vec2<f32>(-0.135, FAR + 0.008)) / 0.030; let roof = 0.62 + 0.42 * (1.0 - abs(q.x) / 0.78);
    let wall = step(abs(q.x), 0.60) * step(q.y, 0.66); let top2 = step(abs(q.x), 0.78) * step(q.y, roof) * step(0.60, q.y); let pipe = step(abs(q.x - 0.34), 0.07) * step(q.y, 1.12);
    let house = max(max(wall, top2), pipe) * step(-0.3, q.y);
    var hc = mix(vec3<f32>(0.62, 0.50, 0.36), vec3<f32>(0.30, 0.13, 0.08), max(top2, pipe)); 
    let pane = step(abs(abs(q.x) - 0.28), 0.10) * step(abs(q.y - 0.34), 0.12); hc = mix(hc, vec3<f32>(1.5, 0.95, 0.35), pane);
    return mix(c, hc * 0.85 + GOLD * 0.12, house);
}
/// Somebody standing there, feet at 0, one tall. `up`: one arm is in the air.
fn melt(a: f32, b: f32, k: f32) -> f32 { let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0); return mix(b, a, h) - k * h * (1.0 - h); }
fn person(q: vec2<f32>, up: f32) -> f32 {
    // hair, a neck, a big shirt, bare legs
    var d = length((q - vec2<f32>(0.0, 0.905)) * vec2<f32>(1.12, 0.90)) - 0.074;
    d = melt(d, seg(q, vec2<f32>(0.0, 0.76), vec2<f32>(0.0, 0.86)) - 0.030, 0.025);
    let k = clamp((q.y - 0.40) / 0.36, 0.0, 1.0);
    let shirt = max(abs(q.x) - mix(0.118, 0.098, k), max(q.y - 0.775 + 0.30 * abs(q.x), 0.385 - q.y)) ;
    d = melt(d, shirt, 0.035);
    d = melt(d, seg(q, vec2<f32>(-0.095, 0.715), vec2<f32>(-0.138, 0.50)) - 0.036, 0.030);
    d = min(d, seg(q, vec2<f32>(-0.138, 0.50), vec2<f32>(-0.142, 0.375)) - 0.021);
    let down = min(melt(9.0, seg(q, vec2<f32>(0.095, 0.715), vec2<f32>(0.138, 0.50)) - 0.036, 0.01), seg(q, vec2<f32>(0.138, 0.50), vec2<f32>(0.142, 0.375)) - 0.021);
    let raised = min(seg(q, vec2<f32>(0.085, 0.715), vec2<f32>(0.200, 0.850)) - 0.034, seg(q, vec2<f32>(0.200, 0.850), vec2<f32>(0.27, 1.00)) - 0.022);
    d = melt(d, mix(down, raised, up), 0.030);
    d = min(d, seg(q, vec2<f32>(-0.058, 0.0), vec2<f32>(-0.052, 0.40)) - mix(0.027, 0.044, clamp(q.y / 0.4, 0.0, 1.0)));
    return min(d, seg(q, vec2<f32>(0.060, 0.0), vec2<f32>(0.050, 0.40)) - mix(0.027, 0.044, clamp(q.y / 0.4, 0.0, 1.0)));
}
/// Seen from far off, against the light: how much of it, and where the light catches it.
fn somebody(p: vec2<f32>) -> vec2<f32> {
    let hand = vec2<f32>(-0.418 + 0.05 * u.road.w, -0.052 + 0.028 * u.road.w); let h = 0.104 * (1.0 + 0.55 * u.road.w);
    let q = (p - hand) / h + vec2<f32>(0.27, 1.00);
    if (abs(q.x) > 0.8 || q.y > 1.3 || q.y < -0.2) { return vec2<f32>(0.0); }
    // nothing to hold any more
    let d = person(q, select(0.0, 1.0, u.hops[63].y <= 0.0)); let e = 1.3 / u.res.y / h;
    return vec2<f32>(smoothstep(e, -e, d), smoothstep(-0.05, 0.0, d) * smoothstep(-0.02, 0.10, q.x));
}
/// Head on: petals with the sun behind them. rgb and how much of it there is.
fn flower(q: vec2<f32>, id: f32, soft: f32) -> vec4<f32> {
    let l = length(q); if (l > 1.25) { return vec4<f32>(0.0); }
    let a = atan2(q.y, q.x) + id; let n = 9.0;
    let r1 = 0.66 + 0.36 * pow(abs(cos(a * n)), 0.55); let r2 = 0.60 + 0.34 * pow(abs(sin(a * n + 0.3)), 0.6);
    let e = max(soft, 0.02); let back = smoothstep(r1 + e, r1 - e, l); let front = smoothstep(r2 + e, r2 - e, l);
    let vein = 0.85 + 0.15 * cos(a * n * 6.0);
    var c = mix(vec3<f32>(0.80, 0.34, 0.010), vec3<f32>(1.10, 0.72, 0.050), smoothstep(0.36, 0.80, l)) * vein;
    c = mix(c * 0.66, c * 1.15, front) * (1.0 + 0.22 * q.y);
    let eye = smoothstep(0.43 + e, 0.43 - e, l);
    let seeds = 0.65 + 0.55 * noise(vec2<f32>(a * 9.0 + l * 30.0, l * 26.0));
    c = mix(c, mix(vec3<f32>(0.050, 0.022, 0.010), vec3<f32>(0.24, 0.11, 0.028), smoothstep(0.16, 0.42, l)) * seeds, eye);
    return vec4<f32>(c, max(back, front));
}
fn meadow(p: vec2<f32>, c0: vec3<f32>) -> vec3<f32> {
    let t = u.hops[63].z; let on = u.beat.w; let s = sun_at(); let px = 1.0 / u.res.y;
    var sum = vec3<f32>(0.0); var left = 1.0;
    let ph = fract(u.rave.y); let lit = 0.34 + 1.05 * exp(-abs(p.x - s.x) * 1.9) * (0.75 + 0.55 * u.road.x);
    for (var i = 0; i < ROWS; i++) {
        let k = f32(i); let z = pow(1.205, k); let base = FAR - 0.66 / z; let tall = 0.40 / z;
        if (i == 10 && u.gait.w > 0.0) {
            let m = somebody(p); let a = m.x * u.gait.w;
            sum += left * a * (vec3<f32>(0.115, 0.058, 0.032) + GOLD * (0.85 * m.y + 0.10) * day()); left *= 1.0 - a;
        }
        if (p.y > base + tall * 2.1 || left < 0.015) { continue; }
        let hz = 1.0 - exp(-(z - 1.0) * 0.105);
        // the beat, on its way from the horizon to you
        let gust = u.road.z * on * exp(-pow((k / f32(ROWS) - 1.0 + ph * 1.12) * 5.5, 2.0));
        let soft = select(1.1 * px, 0.0042 / z, i < 4) + 0.6 * px;
        let slow = noise(vec2<f32>(p.x * 1.7 * z * 0.35 - t * 0.55, k * 0.7 + t * 0.10)) - 0.38;
        let wind = -(0.10 + 0.34 * slow + 0.20 * u.road.x * slow + 0.42 * gust + 0.10 * sin(t * 1.9 + p.x * 5.0 + k));
        let y = (p.y - base) / tall;
        // a sunflower now and then
        if (i > 2 && i < 11 || i == 1) {
            let w = select(2.3, 1.25, i == 1) * z; let x0 = (p.x - wind * tall * 0.55 * clamp(y, 0.0, 1.9)) * w + k * 7.31; let cell = floor(x0);
            for (var j = 0; j <= 0; j++) {
                let id = hash2(vec2<f32>(cell, k + 20.0));
                if (id > 0.40) { continue; }
                let cx = cell + 0.32 + 0.36 * hash2(vec2<f32>(cell, k + 40.0));
                // nobody stands in front of somebody
                if (i < 10 && abs((cx - k * 7.31) / w + 0.418 - 0.02 * u.road.w) < 0.075) { continue; } let high = 1.18 + 0.42 * hash2(vec2<f32>(cell, k + 60.0));
                let dx = (x0 - cx) / w; let nod = 0.012 / z * u.beat.x * on;
                let r = 0.066 / z * (0.70 + 1.3 * id);
                let look = 1.05 + 0.55 * hash2(vec2<f32>(cell, k + 80.0)); let f = flower(rot((id - 0.22) * 2.2) * vec2<f32>(dx, (p.y - base - tall * high + nod) * look) / r, id * 40.0, soft / r * 1.4);
                let stalk = smoothstep(0.0032 / z + soft, 0.0032 / z - soft, abs(dx)) * step(p.y, base + tall * high);
                var a = max(f.a, stalk * (1.0 - f.a)); var c = select(GREEN * 0.55 + GOLD * 0.10 * lit, f.rgb * (0.55 + 0.75 * lit), f.a > 0.02) * day();
                c = mix(c, GOLD * 1.0 * day(), hz * 0.55); a = clamp(a, 0.0, 1.0);
                sum += left * a * c; left *= 1.0 - a;
            }
        }
        if (y > 1.25) { continue; }
        let yy = clamp(y, 0.0, 1.0); let d = 33.0 * z; let x = p.x - wind * tall * max(y, 0.0) * max(y, 0.0) * 1.5;
        let q = x * d + k * 13.7; let cell = floor(q);
        // the thick of it, then blade by blade
        var a = smoothstep(0.52, 0.20, y + 0.16 * noise(vec2<f32>(q * 0.55, k))); var c = vec3<f32>(0.0); var tip = yy * 0.75;
        c = mix(GREEN * 0.10 + vec3<f32>(0.020, 0.014, 0.004), GREEN * 0.62, yy) ;
        var seen = 0.0;
        for (var j = -1; j <= 1; j++) {
            let g = cell + f32(j); let h = hash2(vec2<f32>(g, k)); let h2 = hash2(vec2<f32>(g + 0.5, k + 9.0));
            let high = (0.52 + 0.68 * h) * (1.0 - 0.42 * wind * wind); let v = y / high; if (v > 1.0 || v < 0.0) { continue; }
            let cx = g + 0.2 + 0.6 * h2 + (h - 0.5) * 1.5 * v * v;
            let half = 0.185 * pow(1.0 - v, 0.75); var m = smoothstep(half + soft * d, max(half - soft * d, 0.0), abs(q - cx)) * smoothstep(1.0, 0.90, v);
            // some carry seeds
            let ear = length(vec2<f32>((v - 0.84) / 0.145, (q - cx) / 0.30)); let fluff = step(0.72, h2) * smoothstep(1.0, 0.45, ear); m = max(m, fluff);
            if (m > seen) { seen = m; let green = mix(GREEN, vec3<f32>(0.46, 0.44, 0.080), h2 * 0.75);
                c = mix(green * 0.16, green * 0.95, v); c = mix(c, mix(GOLD, PINK, 0.12) * 0.72, fluff * 0.75); tip = v; }
        }
        a = max(a, seen);
        // the light comes through from behind, most of all at the tips
        c = c * (0.62 + 0.55 * lit) + GOLD * tip * tip * lit * (0.34 + 0.34 * noise(vec2<f32>(q * 0.8, k + 3.0))) + (GOLD * 0.55 + vec3<f32>(0.25)) * gust * tip * 0.55;
        c = mix(c * day(), GOLD * (0.72 + 0.5 * lit) * day(), hz * 0.72);
        sum += left * a * c; left *= 1.0 - a;
    }
    if (left > 0.01) {
        // what's behind the last row
        let g = smoothstep(FAR + 0.006, FAR - 0.002, p.y);
        let l = mix(GREEN * 0.55 + GOLD * 0.35, GOLD, 0.45 + 0.3 * noise(vec2<f32>(p.x * 14.0, p.y * 260.0))) * (0.62 + 0.6 * lit) * day();
        sum += left * mix(c0, l, g);
    }
    return sum;
}
fn kite(p: vec2<f32>, c0: vec3<f32>) -> vec3<f32> {
    var c = c0; let k = u.gait.xy; let far_ = u.hops[63].x; let px = 1.0 / u.res.y;
    // the string shines where the sun gets at it
    var d = 9.0; for (var i = 0; i < 25; i++) { d = min(d, seg(p, u.hops[i].xy, u.hops[i + 1].xy)); }
    c = mix(c, mix(vec3<f32>(1.35, 1.15, 0.80) * day(), vec3<f32>(0.34, 0.20, 0.10), smoothstep(-0.02, 0.05, p.y)), smoothstep(1.5 * px, 0.2 * px, d) * 0.62);
    if (length(p - k) < 0.40) {
        var e = 9.0; var bow = 9.0; for (var i = 0; i < 13; i++) { let a = u.hops[32 + i].xy; e = min(e, seg(p, a, u.hops[33 + i].xy)); if (i % 3 == 2) { let v = p - a; bow = min(bow, max(abs(v.x) - 0.0085 * far_, abs(v.y) - 0.0035 * far_ - abs(v.x) * 0.45)); } }
        c = mix(c, vec3<f32>(0.62, 0.40, 0.22), smoothstep(1.4 * px + 0.0008, 0.0004, e));
        c = mix(c, (u.c1.rgb * 0.7 + PINK * 0.5) * 1.3, smoothstep(px, -px, bow));
        let q = rot(u.gait.z) * (p - k) / (0.066 * far_); let y = select(-q.y / 1.0, q.y / 0.62, q.y > 0.0);
        let o = abs(q.x) / 0.70 + y - 1.0; let w = 1.6 * px / (0.066 * far_);
        let on = smoothstep(w, -w, o);
        // paper with light behind it: the cover, and the sticks that hold it
        var face = cover(vec2<f32>(q.x * 0.62, -(q.y + 0.18) * 0.58) + 0.5, 1.2); face = face * 1.35 + 0.10 * GOLD;
        face *= 0.86 + 0.20 * smoothstep(-0.03, 0.03, q.x) + 0.10 * q.y;
        let stick = min(abs(q.x), abs(q.y)); face = mix(face, face * 0.45, smoothstep(0.030, 0.012, stick) * 0.8);
        face = mix(face, vec3<f32>(1.5, 1.25, 0.85), smoothstep(-0.07, -0.02, o) * 0.55);
        c = mix(c, face * day(), on);
    }
    return c;
}
fn dust(p: vec2<f32>) -> vec3<f32> {
    // seeds and pollen in the air, out of focus, brightest against the sun
    var s = 0.0; let t = u.hops[63].z;
    for (var i = 0; i < 3; i++) {
        let k = f32(i); let d = 5.0 + 4.0 * k; let q = vec2<f32>(p.x + t * (0.020 + 0.012 * k) + 0.02 * sin(t * 0.6 + k), p.y - t * 0.008 * (1.0 + k) - 0.010 * u.beat.x * u.beat.w) * d + k * 17.0;
        let id = floor(q); let h = hash2(id); if (h < 0.42) { continue; }
        let at = 0.5 + 0.34 * (vec2<f32>(hash2(id + 3.0), hash2(id + 5.0)) * 2.0 - 1.0) + 0.06 * vec2<f32>(sin(t * 1.3 + h * 40.0), cos(t * 1.1 + h * 60.0));
        let r = (0.030 + 0.045 * hash2(id + 7.0)) * (1.0 - 0.18 * k); let l = length(fract(q) - at);
        s += smoothstep(r, r * 0.72, l) * (0.35 + 0.65 * smoothstep(0.3 * r, r, l)) * (0.4 + 0.6 * sin(t * (0.8 + h * 2.0) + h * 90.0));
    }
    let near = exp(-length(p - sun_at()) * 2.2);
    return GOLD * max(s, 0.0) * (0.10 + 0.75 * near) * (0.45 + 0.55 * min(u.now.z, 1.8)) * (0.6 + 0.6 * u.road.x);
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    // an old tape in an old set: lines that don't quite line up, and now and then one that slips
    let frame = floor(u.res.w * 24.0); let line = floor(uv.y * 240.0);
    let slip = smoothstep(0.985, 1.0, noise(vec2<f32>(u.res.w * 0.35, 4.0))) * smoothstep(0.05, 0.0, abs(uv.y - fract(u.res.w * 0.31)));
    var p = p0; p.x += (hash2(vec2<f32>(line, frame)) - 0.5) * (0.0011 + 0.020 * slip) + 0.0008 * sin(uv.y * 40.0 + u.res.w * 3.0);
    p += 0.0045 * vec2<f32>(sin(u.res.w * 0.37) + 0.5 * sin(u.res.w * 0.83), cos(u.res.w * 0.29) + 0.4 * sin(u.res.w * 0.71));
    p.y -= 0.004;
    var c: vec3<f32>;
    if (p.y > FAR - 0.01) { c = hills(p, heaven(p) * day()); } else { c = GOLD; }
    if (p.y < 0.19) { c = meadow(p, c); }
    c = kite(p, c);
    c += dust(p);
    // light gets in at the side of the lens
    let s = sun_at(); let to = normalize(s - vec2<f32>(0.0, 0.0)); 
    for (var i = 1; i < 4; i++) { let k = f32(i); let g = p + s * (0.35 * k); c += mix(SUN, PINK, k * 0.25) * smoothstep(0.050 * k, 0.030 * k, length(g)) * 0.030 * day(); }
    c += SUN * exp(-(uv.x) * 7.0) * 0.10 * (0.5 + 0.5 * sin(u.res.w * 0.21)) * day();
    // too much of it
    let b = u.road.y; c = c * (1.0 + 2.2 * b) + vec3<f32>(1.0, 0.86, 0.56) * (0.10 * u.road.x + 2.6 * b * b + 0.5 * b);
    // for a moment, right where you can't look
    if (u.hops[63].w > 0.0) { let d = person((p - vec2<f32>(-0.08, -0.42)) / 0.70, 0.0); c *= 1.0 - 0.34 * u.hops[63].w * smoothstep(0.030, -0.040, d); }
    // colours run a little to the right and hang about, the way a tube does
    let was = before(uv - vec2<f32>(0.0030, 0.0)); let g = dot(c, vec3<f32>(0.30, 0.60, 0.10)); let wg = dot(was, vec3<f32>(0.30, 0.60, 0.10));
    c = max(vec3<f32>(0.0), g + mix(c - g, was - wg, 0.42)); c = mix(c, was, 0.16);
    let grain = hash2(floor(uv * u.res.xy / 2.0) + fract(frame * 0.137) * 91.0) - 0.5; let grain2 = hash2(vec2<f32>(floor(uv.x * u.res.x / 7.0), line) + fract(frame * 0.371) * 57.0) - 0.5;
    c *= 1.0 + 0.20 * grain + 0.09 * grain2; c *= 1.0 - 0.045 * (0.5 + 0.5 * cos(uv.y * 240.0 * TAU)) + 0.3 * slip;
    let y = dot(c, vec3<f32>(0.3, 0.6, 0.1)); c = max(mix(vec3<f32>(y), c, 1.16), vec3<f32>(0.0));
    return c * 0.92 + vec3<f32>(0.020, 0.013, 0.007);
}
