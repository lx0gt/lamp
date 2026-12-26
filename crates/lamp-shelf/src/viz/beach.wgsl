// Latin, reggae, afrobeats, everything that belongs outside: a beach while the sun goes down. It sinks a little with every
// bar; the sea takes the bass, a fire keeps the beat, and they dance barefoot between you and the water. People come from
// the sheets of the techno and the disco night; the light behind them does the rest.
const LENS: f32 = 1.0;
const EYE: f32 = 1.62;
const SHORE: f32 = 13.0;
const HORIZON: f32 = 0.035;

fn dusk(w: Now) -> f32 { return clamp(w.n / 460.0, 0.0, 1.0); }
/// The sky at `q`, the horizon being 0.
fn sky(q: vec2<f32>, w: Now, tint: vec3<f32>) -> vec3<f32> {
    let d = dusk(w); let y = max(q.y, 0.0); let sun_y = 0.105 - 0.150 * d; let t = u.res.w;
    let top = mix(vec3<f32>(0.115, 0.085, 0.26), vec3<f32>(0.012, 0.014, 0.060), d); let mid = mix(vec3<f32>(0.95, 0.30, 0.20), vec3<f32>(0.26, 0.075, 0.23), d); let low_ = mix(vec3<f32>(1.35, 0.66, 0.20), vec3<f32>(0.72, 0.26, 0.17), d);
    var c = mix(low_, mid, smoothstep(0.0, 0.16, y)); c = mix(c, top, smoothstep(0.08, 0.52, y)); c = mix(c, c * (0.35 + tint * 1.3), 0.35);
    // clouds in long bands, on fire underneath
    let a = fbm(vec2<f32>(q.x * 1.3 + t * 0.006, y * 5.5)); let cl = smoothstep(0.46, 0.74, fbm(vec2<f32>(q.x * 2.2 - t * 0.010 + a, y * 9.0 + a * 1.2))) * smoothstep(0.02, 0.10, y) * smoothstep(0.58, 0.25, y); let under = smoothstep(0.0, 0.10, fbm(vec2<f32>(q.x * 2.2 - t * 0.010 + a, (y + 0.018) * 9.0 + a * 1.2)) - fbm(vec2<f32>(q.x * 2.2 - t * 0.010 + a, y * 9.0 + a * 1.2)) + 0.05);
    c = mix(c, mix(top * 1.5 + mid * 0.22, low_ * 1.15, under * smoothstep(0.42, 0.05, y)), cl * 0.75);
    c += vec3<f32>(0.9, 0.92, 1.0) * step(0.9972, hash2(floor(q * 260.0))) * smoothstep(0.20, 0.45, y) * smoothstep(0.35, 0.9, d) * (0.4 + 0.6 * noise(q * 90.0 + t * 1.5));
    // the sun: it swells with the kick, and the bands of the song stand round it
    let s = q - vec2<f32>(0.0, sun_y); let r = length(s); let R = 0.092 + 0.010 * w.kick * w.loud; let ang = abs(atan2(s.x, s.y)) / PI; let ray = band(ang * 0.9) * w.on; let gold_ = mix(vec3<f32>(1.0, 0.70, 0.28), vec3<f32>(1.0, 0.33, 0.13), d);
    c += gold_ * (0.030 * glow(r, 0.55) + 0.09 * glow(max(r - R, 0.0), 0.10)) * (1.0 + 0.6 * w.kick * w.loud); c += gold_ * 0.55 * w.loud * smoothstep(R + 0.020 + 0.16 * ray * ray, R + 0.012, r) * smoothstep(R + 0.004, R + 0.014, r) * smoothstep(0.30, 0.45, abs(fract(ang * 30.0) - 0.5)) * step(0.0, q.y);
    c = mix(c, gold_ * (2.1 + 0.8 * w.kick) * (0.85 + 0.35 * smoothstep(-R, R, s.y)), smoothstep(R + 0.0025, R - 0.0025, r)); return c;
}
fn spark(q: vec2<f32>, age: f32, seed: f32, c: vec3<f32>) -> vec3<f32> {
    if (age < 0.0 || age > 2.8) { return vec3<f32>(0.0); } let wide = 0.24 * (1.0 - exp(-age * 2.3)); let v = q + vec2<f32>(0.0, 0.028 * age * age); let r = length(v); if (r > wide * 1.2 + 0.03) { return vec3<f32>(0.0); } var o = vec3<f32>(0.0); let a = atan2(v.y, v.x) / TAU;
    for (var k = 0; k < 2; k++) { let n = select(30.0, 17.0, k == 1); let id = floor(a * n + 0.5); let h = hash2(vec2<f32>(id + seed, f32(k) + 2.0)); let th = (id + 0.5 * (h - 0.5)) / n * TAU; let dir = vec2<f32>(cos(th), sin(th)); let far = wide * select(0.80 + 0.26 * h, 0.44 + 0.2 * h, k == 1); let along = dot(v, dir); let off = abs(v.x * dir.y - v.y * dir.x); o += c * (exp(-off * 800.0) * smoothstep(far * 0.4, far, along) * step(along, far) * 0.9 + 1.5 * glow(length(v - dir * far), 0.0024)) * (0.5 + 0.5 * noise(vec2<f32>(u.res.w * 20.0, id))); }
    return o * exp(-age * 1.0) * 1.6;
}
/// A palm against the light: `q` in metres from its foot, leaning by `lean`. How much of it is there.
fn palm(q: vec2<f32>, tall: f32, lean: f32, seed: f32, w: Now) -> f32 {
    let k = clamp(q.y / tall, 0.0, 1.0); let mid = lean * k * k; var a = smoothstep(0.02, 0.0, abs(q.x - mid) - mix(0.17, 0.085, k) * (1.0 + 0.10 * sin(q.y * 16.0))) * step(q.y, tall) * step(-2.5, q.y);
    let h = q - vec2<f32>(lean, tall); if (abs(h.x) > 3.4 || h.y > 1.7 || h.y < -2.8) { return a; }
    for (var i = 0; i < 11; i++) {
        let f = f32(i); let s = select(-1.0, 1.0, i % 2 == 0); let g = hash2(vec2<f32>(f, seed)); let len = 2.1 + 0.9 * g; let rise = 1.25 - 0.27 * floor(f * 0.5) + 0.2 * g; let sway = 0.10 * sin(u.res.w * 0.9 + f * 1.3 + seed) + 0.07 * w.kick * w.loud; let x = h.x * s / len; if (x < 0.0 || x > 1.0) { continue; }
        let y = rise * x * 1.55 - (rise * 0.75 + 1.65 + 0.4 * g) * x * x + sway * x * x; let slope = rise * 1.55 - 2.0 * (rise * 0.75 + 1.65 + 0.4 * g) * x; let d = (h.y - y) / sqrt(1.0 + slope * slope / (len * len));
        // leaflets hang off the rib, long in the middle
        let leaf = 0.50 * sin(PI * pow(x, 0.75)) * (0.55 + 0.45 * noise(vec2<f32>(x * 46.0, f + seed))); let slit = step(0.30 + 0.35 * x, fract(x * 34.0 + d * 2.2 + 0.3 * g)); a = max(a, max(smoothstep(0.022, 0.006, abs(d)), smoothstep(0.02, -0.01, abs(d + leaf * 0.42) - leaf * 0.50) * slit));
    }
    return a;
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let w = now(); let t = u.res.w; let tint = gel(floor(w.n / 32.0) * 0.37 + 0.08); let d = dusk(w); let hit = exp(-w.since * 1.2) * step(w.since, 6.0) * w.loud;
    let hand = vec2<f32>(noise(vec2<f32>(t * 0.35, 1.0)), noise(vec2<f32>(t * 0.32, 7.0))) - 0.5; var p = rot(0.018 * hand.x + 0.010 * sin(w.b * PI * 0.25) * w.loud) * p0 * (1.0 - 0.06 * w.build + 0.04 * hit - 0.012 * w.kick * w.loud) + hand * 0.030; p.y += 0.018;
    let q = vec2<f32>(p.x, p.y - HORIZON); var c = vec3<f32>(0.0); let gold_ = mix(vec3<f32>(1.0, 0.62, 0.28), vec3<f32>(0.95, 0.34, 0.18), d); let air = mix(vec3<f32>(0.42, 0.24, 0.30), vec3<f32>(0.10, 0.075, 0.17), d);
    let bright = (0.55 + 0.45 * w.on) * (1.0 - 0.45 * w.dark);
    let shore = (HORIZON - EYE * LENS / SHORE) + 0.006 * sin(p.x * 5.0 + 1.0) + 0.010 * sin(t * 0.45) + 0.004 * sin(p.x * 13.0 - t * 0.6);
    if (q.y > 0.0) {
        c = sky(q, w, tint);
        // an island, a sail
        let isle = 0.030 * smoothstep(0.52, 0.10, abs(p.x - 0.62)) * (0.55 + 0.6 * noise(vec2<f32>(p.x * 14.0, 2.0))); c = mix(c, air * 0.45 + gold_ * 0.05, smoothstep(0.002, -0.001, q.y - isle)); let sl = p - vec2<f32>(-0.46 + 0.02 * sin(t * 0.03), HORIZON); if (sl.y < 0.045 && sl.y > 0.0) { c = mix(c, vec3<f32>(0.05, 0.025, 0.04), smoothstep(0.0015, 0.0, max(abs(sl.x) - (0.045 - sl.y) * 0.32, 0.004 - sl.y))); }
        // when it drops there are rockets over the sea
        if (w.since < 9.0 && w.loud > 0.2) { for (var k = 0; k < 6; k++) { let f = f32(k); let h = hash2(vec2<f32>(f, 3.0)); c += spark(q - vec2<f32>(-0.62 + 0.25 * f, 0.26 + 0.13 * h), w.since - 0.12 - 0.62 * f * 0.7, f * 7.0, mix(gel(0.2 + f * 0.31), vec3<f32>(1.0, 0.85, 0.6), 0.35)); } }
    } else if (p.y > shore) {
        // ---- the sea: the sky lying in it, broken by swell that takes the bass
        let z = EYE * LENS / max(HORIZON - p.y, 0.002); let far = clamp((z - SHORE) / 90.0, 0.0, 1.0); let amp = (0.5 + 1.3 * u.now.x * 0.5 * w.loud) ; let s1 = noise(vec2<f32>(p.x * z * 0.22, z * 0.55 - t * 0.9)) - 0.5; let s2 = noise(vec2<f32>(p.x * z * 0.9, z * 2.2 - t * 1.6)) - 0.5;
        let lift_ = -q.y * (1.0 + 2.2 * s1 * amp) + 0.05 * s2 * amp * (1.0 - far); c = sky(vec2<f32>(p.x + 0.03 * s1 * amp, max(lift_, 0.004)), w, tint) * mix(vec3<f32>(0.34, 0.38, 0.44), vec3<f32>(0.72, 0.70, 0.72), far) * (0.75 + 0.6 * s1 * amp);
        // the road of light under the sun
        let road = exp(-pow(p.x / (0.050 + 0.30 * -q.y), 2.0)); let glint = smoothstep(0.62, 0.90, noise(vec2<f32>(p.x * z * 2.6, z * 3.6 - t * 2.4)) + 0.25 * w.kick * w.loud); c += gold_ * road * glint * (1.5 - 0.7 * d) * (0.9 + 0.8 * w.kick * w.loud) + gold_ * road * 0.10;
        c += gel(0.5) * hit * 0.10 * glint;
        // it breaks on the sand
        let br = p.y - shore; c = mix(c, vec3<f32>(0.95, 0.80, 0.72) * (0.55 + 0.35 * air), smoothstep(0.011, 0.0, br) * (0.55 + 0.45 * noise(vec2<f32>(p.x * 60.0, t * 0.8))) + smoothstep(0.003, 0.0, abs(br - 0.016 - 0.004 * sin(p.x * 9.0 + t))) * 0.5);
    } else {
        // ---- sand
        let z = EYE * LENS / (HORIZON - p.y); let g = vec2<f32>(p.x * z, z); let steps_ = smoothstep(0.35, 0.65, fbm(g * vec2<f32>(3.2, 2.2))); let grain = noise(g * 70.0); let wet = smoothstep(SHORE - 2.4, SHORE - 0.2, z);
        c = vec3<f32>(0.46, 0.32, 0.225) * (0.62 + 0.38 * steps_) * (0.9 + 0.2 * grain); let low_ = smoothstep(0.25, 0.75, fbm(g * vec2<f32>(3.2, 2.2) + vec2<f32>(0.0, 0.20))) - steps_ * 0.7;
        c *= air * 1.15 + gold_ * (0.34 + 0.55 * max(low_, 0.0)) * (1.0 - 0.45 * d) * exp(-abs(p.x) * 0.5) + tint * 0.10 * w.loud * w.kick; c = mix(c, sky(vec2<f32>(p.x, (HORIZON - p.y) * 1.1), w, tint) * 0.55, wet * 0.75);
    }
    // the fire they made
    let fire = vec3<f32>(-2.55, 0.0, 7.0); let blaze = (0.75 + 0.35 * noise(vec2<f32>(t * 7.0, 3.0)) + 0.55 * w.kick * w.loud) * w.on * (0.45 + 0.75 * d); { let z = EYE * LENS / max(HORIZON - p.y, 0.002); if (p.y < shore) { let g = vec2<f32>(p.x * z, z) - fire.xz; c += vec3<f32>(0.62, 0.36, 0.20) * vec3<f32>(1.0, 0.45, 0.14) * blaze * 1.1 * exp(-dot(g, g) * 0.35); } }
    // bulbs on a wire between the palms, further back
    c = mix(c, vec3<f32>(0.016, 0.010, 0.020), palm(vec2<f32>(p.x, p.y - HORIZON) * 8.6 / LENS + vec2<f32>(-5.15, EYE), 5.6, -1.25, 5.0, w)); 
    // ---- everybody, those by the water first
    for (var i = 6; i >= 0; i--) {
        let fi = f32(i); let zi = 4.3 + 0.95 * fi; let x = p.x * zi / LENS; let y = (p.y - HORIZON) * zi / LENS + EYE; if (y > 2.6 || y < -0.35) { continue; } let gap = 1.02 + 0.05 * fi; let lod = max(log2(164.0 * zi / (LENS * u.res.y)), 0.0); let id0 = floor(x / gap + 30.0 + 0.4 * fi);
        for (var j = 0; j < 2; j++) {
            let id = id0 + f32(j); let h = hash2(vec2<f32>(id, other_(fi + 3.0))); let h2 = hash2(vec2<f32>(id, other_(fi + 33.0))); let cx = (id - 30.0 - 0.4 * fi + (h - 0.5) * 0.55) * gap; if (h2 < 0.22 || abs(cx - fire.x) < 0.75 && abs(zi - fire.z) < 1.1 || abs(cx) < 0.30 && i < 2) { continue; }
            // moves that suit sand: hands up, hips, a drink, curls
            let pick = floor(h * 6.99); var layer = 0; var row = 2.0; var long = 2.0; if (pick == 1.0) { row = 6.0; } else if (pick == 2.0) { row = select(2.0, 3.0, h2 > 0.6); long = 1.0; } else if (pick == 3.0) { row = 4.0; } else if (pick == 4.0) { layer = 1; row = 5.0; } else if (pick == 5.0) { layer = 1; row = 6.0; long = 4.0; } else if (pick == 6.0) { row = 5.0; }
            let flip = select(1.0, -1.0, h2 > 0.6); let slow_ = select(1.0, 2.0, w.e < 0.30); let a = fract(w.b + h * 0.12); let hop = (0.05 + 0.10 * hit * w.stomp) * w.loud * 4.0 * a * (1.0 - a); let me = vec2<f32>((x - cx - 0.05 * sin(w.b * PI * 0.5 + h * 6.0)) * flip, y - hop) / (0.95 + 0.10 * h2);
            // long shadows, toward you
            let sh = vec2<f32>((x - cx) / 0.36, (y + 0.05) / 0.13); c *= 1.0 - 0.42 * exp(-dot(sh, sh)); let m = whole(layer, row, step_(long * slow_, h), me, lod); if (m.a < 0.01) { continue; }
            let to = vec2<f32>(cx, zi) - fire.xz; let rim_ = smoothstep(0.35, 0.02, abs(p.x)) * 0.8; let near_ = exp(-dot(to, to) * 0.16) * blaze; let left_ = select(m.g, m.b, flip < 0.0); let right_ = select(m.b, m.g, flip < 0.0);
            let l = m.r * gold_ * (2.6 + rim_ - 1.0 * d) * (0.8 + 0.5 * w.kick * w.loud) + (left_ + right_) * (air * 0.62 + tint * 0.10 * w.loud * w.kick + spark_light(w) * 0.5) + select(right_, left_, cx > fire.x) * vec3<f32>(1.0, 0.45, 0.14) * near_ * 1.6; c = c * (1.0 - m.a) + l;
        }
        if (i == 3) { // the fire itself, at its own depth
            let f = (vec2<f32>(p.x, p.y - HORIZON) * fire.z / LENS + vec2<f32>(-fire.x, EYE)) / 1.35; let log_ = min(sd_rect(rot(0.25) * (f - vec2<f32>(0.0, 0.07)), vec2<f32>(0.34, 0.045), 0.03), sd_rect(rot(-0.30) * (f - vec2<f32>(0.02, 0.08)), vec2<f32>(0.32, 0.045), 0.03)); c = mix(c, vec3<f32>(0.05, 0.018, 0.010) + vec3<f32>(0.9, 0.22, 0.04) * 0.5 * noise(f * 22.0 + t * 0.6), smoothstep(0.012, -0.008, log_));
            let n1 = fbm(vec2<f32>(f.x * 4.5, f.y * 2.6 - t * 2.3)); let tall = 0.62 + 0.42 * w.kick * w.loud + 0.22 * w.loud; let fy = clamp(f.y / tall, 0.0, 1.3); let body = smoothstep(0.0, 0.30, 0.27 * (1.0 - fy) * (0.6 + 0.9 * n1) - abs(f.x + (n1 - 0.5) * 0.30 * fy) + 0.10 * n1) * step(0.0, f.y + 0.02) * smoothstep(1.25, 0.6, fy + 0.4 * (0.5 - n1)); c += (vec3<f32>(1.0, 0.36, 0.06) * body * 2.3 + vec3<f32>(1.0, 0.80, 0.40) * body * body * 2.4) * (0.4 + 0.6 * w.on) + vec3<f32>(1.0, 0.42, 0.12) * blaze * (0.045 * glow(length(f - vec2<f32>(0.0, 0.4)), 0.8));
            for (var k = 0; k < 7; k++) { let g = f32(k); let life = fract(t * (0.30 + 0.05 * g) + g * 0.37); let e = f - vec2<f32>(0.35 * sin(g * 5.0 + life * 5.0) * (0.3 + life), 0.35 + 2.3 * life); c += vec3<f32>(1.0, 0.5, 0.15) * smoothstep(0.020, 0.004, length(e)) * (1.0 - life) * 1.6 * w.on; } }
    }
    // somebody's beach ball
    if (u.pit[2].w > 0.5) { let b = u.pit[2].xyz; let R = 0.21; let k = (vec2<f32>(p.x, p.y - HORIZON) * b.z / LENS - vec2<f32>(b.x, b.y - EYE)) / R; let r = length(k); let bl = 0.03 + 0.10 * smoothstep(4.5, 2.5, b.z); if (r < 1.0 + bl) { let n = vec3<f32>(k, sqrt(max(1.0 - r * r, 0.0))); let a = rot(u.pit[3].x) * n.yz; let b2 = rot(0.4 * u.pit[3].x) * vec2<f32>(n.x, a.x); let seg = floor((atan2(b2.x, a.y) / TAU + 0.5) * 6.0); let col_ = select(select(vec3<f32>(0.85, 0.80, 0.74), mix(tint, vec3<f32>(1.0, 0.2, 0.15), 0.5), rest(seg, 2.0) > 0.5), vec3<f32>(0.85, 0.80, 0.74), abs(b2.y) > 0.90); c = mix(c, col_ * (air * 0.85 * (0.7 + 0.5 * n.y) + gold_ * 1.3 * pow(1.0 - n.z, 2.0) + vec3<f32>(0.02)) + gold_ * 0.25 * pow(max(dot(n, normalize(vec3<f32>(0.0, 0.5, 0.35))), 0.0), 16.0), smoothstep(1.0 + bl, 1.0 - bl, r)); } }
    // ---- close by: a palm over you, the wire with its bulbs, and a few arms
    for (var i = 2; i >= 0; i--) {
        let fi = f32(i); let zi = 1.9 + 0.66 * fi; let x = p.x * zi / LENS; let y = (p.y - HORIZON) * zi / LENS + EYE; if (y > 2.4 || y < -0.16) { continue; } let gap = 0.64; let lod = max(log2(226.0 * zi / (LENS * u.res.y)) + 1.8 * smoothstep(3.2, 1.8, zi), 0.0); let id0 = round(x / gap + 0.31 * fi);
        for (var j = 0; j < 3; j++) { let id = id0 + select(0.0, select(-1.0, 1.0, j == 1), j > 0); let h = hash2(vec2<f32>(id, other_(fi + 5.0))); let h2 = hash2(vec2<f32>(id, other_(fi + 27.0))); let cx = (id - 0.31 * fi + (h - 0.5) * 0.22) * gap; if (abs(cx) < 0.85 + 0.35 * fi || h < 0.25) { continue; } let m = upper(1, floor(h2 * 3.99), step_(2.0, h * 0.3), vec2<f32>((x - cx) * select(1.0, -1.0, h2 > 0.5), y + 0.12 - 0.03 * w.kick * w.loud), lod); if (m.a < 0.01) { continue; } c = c * (1.0 - m.a) + pow(m.r, 1.15) * gold_ * (1.7 - 0.7 * d) + (m.g + m.b) * (air * 0.22 + spark_light(w) * 0.25); }
    }
    let pl = palm(vec2<f32>(p.x, p.y - HORIZON) * 4.6 / LENS + vec2<f32>(3.30, EYE + 0.3), 4.15, 1.05, 2.0, w); c = mix(c, vec3<f32>(0.014, 0.008, 0.016) + gold_ * 0.015, pl);
    for (var k = 0; k < 2; k++) { let f = f32(k); let a = vec2<f32>(-0.62, 0.62 - 0.06 * f); let b = vec2<f32>(0.62 + 0.3 * f, 0.50); let s = clamp((p.x - a.x) / (b.x - a.x), 0.0, 1.0); let y = mix(a.y, b.y, s) - 0.17 * 4.0 * s * (1.0 - s) * (1.0 + 0.05 * sin(t * 0.6 + f)); if (s > 0.0 && s < 1.0) { c = mix(c, vec3<f32>(0.02), 0.6 * smoothstep(0.0016, 0.0, abs(p.y - y))); let n = 13.0; let i = floor(s * n); let si = (i + 0.5) / n; let bp = vec2<f32>(mix(a.x, b.x, si), mix(a.y, b.y, si) - 0.17 * 4.0 * si * (1.0 - si) * (1.0 + 0.05 * sin(t * 0.6 + f)) - 0.010); let on = w.on * (0.55 + 0.6 * exp(-fract(w.b * 0.5 + i * 0.13 + f * 0.5) * 2.0) * (0.4 + w.loud)) * (0.45 + 0.75 * d); let l = length(p - bp); c += mix(vec3<f32>(1.0, 0.72, 0.38), gel(i * 0.21), 0.45) * on * (1.6 * smoothstep(0.0075, 0.0035, l) + 0.10 * glow(l, 0.022)); } }
    c *= bright; let v = length(p0 * vec2<f32>(0.52, 0.88)); c *= 1.06 - 0.65 * v * v; return max(c, vec3<f32>(0.0)) * 0.92;
}
/// What the rockets throw on everybody.
fn spark_light(w: Now) -> vec3<f32> { return gel(0.2 + floor(w.since / 0.43) * 0.31) * exp(-fract(w.since / 0.43) * 2.0) * step(w.since, 3.5) * w.loud * 0.8; }
