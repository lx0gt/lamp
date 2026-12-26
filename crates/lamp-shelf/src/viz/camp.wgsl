// Folk, country and whoever sings alone with a guitar: a clearing in the woods at night. The northern lights over it are the
// bands of the song, the fire keeps the beat, sparks and fireflies go with its highs, and when it drops a star falls and
// the whole sky lets go. The ones round the fire are the guests of the jazz club, out for the night.
const LENS: f32 = 1.02;
const EYE: f32 = 1.42;
const HORIZON: f32 = -0.060;
const FIRE_: vec3<f32> = vec3<f32>(1.0, 0.46, 0.14);

/// The lights in the sky: curtains that hang from the bands. `q`: from the horizon up.
fn aurora(q: vec2<f32>, w: Now, tint: vec3<f32>, tint2: vec3<f32>) -> vec3<f32> {
    var c = vec3<f32>(0.0); let t = u.res.w; let more = (0.35 + 0.65 * w.e + 0.9 * exp(-w.since * 0.35) * w.loud) * w.on * (1.0 - 0.7 * w.dark);
    for (var k = 0; k < 3; k++) {
        let f = f32(k); let x = q.x * (0.85 + 0.22 * f) + 0.10 * sin(t * 0.07 + f * 2.0); let bend = 0.13 * sin(x * 2.3 + t * 0.11 + f * 1.9) + 0.07 * sin(x * 5.1 - t * 0.09 + f) + 0.030 * noise(vec2<f32>(x * 9.0 + t * 0.12, f)); let foot = 0.12 + 0.085 * f + bend;
        let b = band(clamp(0.5 + x * 0.52 + 0.10 * f, 0.0, 1.0)); let high = 0.09 + 0.42 * b * b + 0.10 * f; let y = q.y - foot; if (y < -0.05) { continue; }
        // threads in it, standing upright
        let thread = 0.45 + 0.55 * noise(vec2<f32>(x * 42.0 + bend * 60.0 + t * 0.25, y * 1.6 + f * 7.0)) + 0.35 * noise(vec2<f32>(x * 110.0 + t * 0.5, f)); let shape_ = smoothstep(-0.035, 0.012, y) * exp(-max(y, 0.0) / high * 2.1);
        let hue_ = mix(mix(vec3<f32>(0.12, 1.0, 0.52), tint, 0.45), mix(vec3<f32>(0.55, 0.16, 1.0), tint2, 0.45), smoothstep(0.0, 0.8, y / high)); c += hue_ * shape_ * thread * (0.10 + 0.75 * b) * more * (0.75 - 0.16 * f) * (1.0 + 0.35 * w.kick * w.loud);
    }
    return c;
}
/// A row of firs: how much of one is there, `x` along the row and `y` up from its foot, in metres.
fn firs(x: f32, y: f32, seed: f32, gap: f32, tall0: f32, clear_: vec2<f32>) -> f32 {
    var a = 0.0; let id0 = floor(x / gap); for (var j = -1; j < 2; j++) { let id = id0 + f32(j); let h = hash2(vec2<f32>(id, seed)); let h2 = hash2(vec2<f32>(id, seed + 7.0)); let cx = (id + 0.5 + (h - 0.5) * 0.7) * gap; let open_ = smoothstep(clear_.x, clear_.y, abs(cx)); let tall = tall0 * (0.62 + 0.55 * h2) * open_; if (open_ < 0.25 || y > tall || y < -0.12) { continue; } let up = clamp(y / tall, 0.0, 1.0); let tier = fract(up * (9.0 + 3.0 * h)); let wide = tall * 0.21 * (1.0 - up) * (0.62 + 0.55 * tier) * (0.85 + 0.3 * noise(vec2<f32>(y * 14.0, id + seed))); let d = abs(x - cx - 0.02 * sin(u.res.w * 0.6 + id) * up * tall * 0.2); a = max(a, smoothstep(wide, wide * 0.86, d) * smoothstep(0.04, 0.10, up + 0.05)); a = max(a, smoothstep(0.10 * tall0 * 0.06 + 0.02, 0.02, d) * step(up, 0.2)); }
    return a;
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let w = now(); let t = u.res.w; let tint = gel(floor(w.n / 64.0) * 0.33 + 0.1); let tint2 = gel(floor(w.n / 64.0) * 0.33 + 0.55); let slow = vec2<f32>(noise(vec2<f32>(t * 0.10, 2.0)), noise(vec2<f32>(t * 0.09, 8.0))) - 0.5; let p = p0 * (1.0 - 0.05 * w.build - 0.03 * sin(t * 0.04)) + slow * 0.030; let hit = exp(-w.since * 0.9) * step(w.since, 6.0) * w.loud;
    let q = vec2<f32>(p.x, p.y - HORIZON); let blaze = (0.72 + 0.30 * noise(vec2<f32>(t * 6.5, 3.0)) + 0.55 * w.kick * (0.35 + 0.65 * w.loud) + 0.5 * hit) * w.on; let fz = 5.2; let glow_ = FIRE_ * blaze;
    // ---- the sky
    var c = mix(vec3<f32>(0.030, 0.050, 0.090), vec3<f32>(0.004, 0.006, 0.020), smoothstep(0.0, 0.50, q.y)); let lights = aurora(q, w, tint, tint2);
    if (q.y > 0.0) {
        let r = rot(0.5 + t * 0.0015); let sp = r * (q + vec2<f32>(0.3, 0.2)); for (var k = 0; k < 2; k++) { let g = sp * (70.0 + 70.0 * f32(k)); let i = floor(g); let h = hash2(i + 9.0 * f32(k)); if (h > 0.86) { let o = fract(g) - 0.5 - (vec2<f32>(hash2(i + 3.0), hash2(i + 5.0)) - 0.5) * 0.7; let tw = 0.55 + 0.45 * sin(t * (1.0 + 4.0 * h) + h * 70.0) + 0.5 * u.now.z * 0.3; c += mix(vec3<f32>(1.0, 0.86, 0.70), vec3<f32>(0.70, 0.82, 1.0), hash2(i + 11.0)) * smoothstep(0.16, 0.02, length(o)) * (h - 0.86) * 7.0 * tw * smoothstep(0.02, 0.16, q.y); } }
        // the milky way, a cloud of what's too small to see
        let mw = sp.x * 0.75 + sp.y * 0.65 - 0.36; c += vec3<f32>(0.14, 0.13, 0.20) * exp(-mw * mw * 22.0) * smoothstep(0.30, 0.85, fbm(sp * 5.0) * 0.6 + fbm(sp * 13.0) * 0.5) * 0.65; c += lights;
        // a star falls when it drops, and now and then by itself
        for (var k = 0; k < 3; k++) { let f = f32(k); let age = select(fract(t / (17.0 + 6.0 * f)) * (17.0 + 6.0 * f), w.since - 0.35 * f, w.since < 3.5 && w.loud > 0.2); if (age < 0.0 || age > 1.3) { continue; } let from_ = vec2<f32>(-0.55 + 0.55 * f + 0.2 * sin(f * 9.0), 0.47 - 0.05 * f); let dir = normalize(vec2<f32>(1.0, -0.42 - 0.12 * f)); let at = from_ + dir * age * 0.75; let v = q - at; let along = dot(v, dir); let off = abs(v.x * dir.y - v.y * dir.x); c += vec3<f32>(0.85, 0.92, 1.0) * (exp(-off * 700.0) * smoothstep(-0.26, 0.0, along) * step(along, 0.0) * 1.3 + 1.5 * glow(length(v), 0.0035)) * smoothstep(1.3, 0.7, age); }
        // hills far off
        let hill = 0.050 + 0.045 * noise(vec2<f32>(q.x * 2.4 + 3.0, 1.0)) + 0.012 * noise(vec2<f32>(q.x * 11.0, 4.0)); c = mix(c, vec3<f32>(0.010, 0.016, 0.028) + lights * 0.10, smoothstep(0.003, -0.002, q.y - hill));
    }
    // ---- a lake that has the sky in it, then the clearing
    let shore = -0.050 + 0.010 * noise(vec2<f32>(q.x * 7.0, 9.0)); if (q.y <= 0.0 && q.y > shore) { let rip = vec2<f32>(0.012 * (noise(vec2<f32>(q.x * 30.0, q.y * 260.0 - t * 0.9)) - 0.5), 0.0); let m = vec2<f32>(q.x + rip.x * 3.0, -q.y * 5.5 + rip.x * 2.0); c = vec3<f32>(0.006, 0.010, 0.022) + aurora(m, w, tint, tint2) * 0.55 * (0.7 + 0.6 * noise(vec2<f32>(q.x * 40.0, q.y * 400.0 - t))); c += glow_ * 0.10 * exp(-abs(q.x) * 5.0) * smoothstep(-0.05, -0.02, q.y) * noise(vec2<f32>(q.x * 60.0, q.y * 300.0 - t * 2.0)); }
    let zg = EYE * LENS / max(-q.y, 1e-3); if (q.y <= shore) { let g = vec2<f32>(q.x * zg / LENS, zg); let d = g - vec2<f32>(0.0, fz); let r = length(d); let grass = 0.55 + 0.7 * noise(g * vec2<f32>(26.0, 9.0)) + 0.4 * fbm(g * 1.6); let dirt = smoothstep(2.0, 0.9, r + 0.5 * fbm(g * 2.0)); c = mix(vec3<f32>(0.050, 0.075, 0.040), vec3<f32>(0.115, 0.082, 0.058), dirt) * grass * (glow_ * 2.2 / (0.55 + r * r * 0.75) + tint * 0.030 * w.on + vec3<f32>(0.10, 0.50, 0.30) * 0.05 * (0.4 + w.e) + vec3<f32>(0.020, 0.028, 0.045)); c *= 1.0 - 0.75 * exp(-r * r * 14.0); }
    // ---- the woods, three rows, the near ones catch some of the fire
    for (var k = 0; k < 3; k++) { let f = f32(k); let zt = 34.0 - 11.0 * f; let x = p.x * zt / LENS; let y = q.y * zt / LENS + EYE; let a = firs(x + 0.6 * f, y, 3.0 + f * 5.0, 2.7 - 0.3 * f, 8.5 + 0.8 * f, vec2<f32>(3.2 + 0.4 * f, 8.0 + 0.3 * f)); c = mix(c, vec3<f32>(0.006, 0.011, 0.014) * (1.5 - 0.4 * f) + lights * 0.012 + glow_ * 0.010 * f * exp(-abs(x) * 0.10) * exp(-max(y, 0.0) * 0.35), a); }
    // a tent with a light in it
    { let b = p * 7.6 / LENS + vec2<f32>(-3.55, EYE - HORIZON * 7.6 / LENS); let k = 1.0 - b.y / 1.55; let side = abs(b.x + 0.10 * (1.0 - k)) - 1.18 * k; let d = max(side * 0.8, -b.y); if (d < 0.03 && b.y < 1.6) { let seam = smoothstep(0.025, 0.010, abs(b.x + 0.05 - 0.10 * b.y)) + smoothstep(0.03, 0.0, abs(side)); let in_ = exp(-dot(b - vec2<f32>(0.1, 0.35), b - vec2<f32>(0.1, 0.35)) * 1.9); let cloth = mix(vec3<f32>(0.50, 0.24, 0.10), tint * 0.5, 0.45); c = mix(c, cloth * (in_ * (0.75 + 0.25 * w.kick) * w.on * 0.85 + 0.030) * (1.0 - 0.55 * clamp(seam, 0.0, 1.0)) * (0.85 + 0.2 * noise(b * vec2<f32>(4.0, 9.0))) + glow_ * 0.05 * smoothstep(0.4, -1.0, b.x), smoothstep(0.02, -0.02, d)); } }
    // ---- those on the other side of the fire, the fire, those on this side
    for (var i = 0; i < 6; i++) {
        let f = f32(i); if (i == 2) { // the fire
            let b = q * fz / LENS + vec2<f32>(0.0, EYE); if (abs(b.x) < 1.6 && b.y < 3.4 && b.y > -0.3) {
                for (var k = 0; k < 9; k++) { let a = f32(k) / 9.0 * TAU; let s = b - vec2<f32>(0.46 * cos(a), 0.02 + 0.10 * sin(a)); let d = length(s / vec2<f32>(0.095, 0.070)) - 1.0; c = mix(c, vec3<f32>(0.075, 0.068, 0.064) * (0.25 + glow_ * 0.9 * (0.35 + 0.5 * step(sin(a), 0.0) * 0.4 + 0.4 * smoothstep(-0.03, 0.05, s.y))), smoothstep(0.08, -0.08, d) * select(1.0, 1.0, sin(a) < 0.0)); }
                let logs = min(min(sd_rect(rot(0.42) * (b - vec2<f32>(0.0, 0.13)), vec2<f32>(0.40, 0.050), 0.03), sd_rect(rot(-0.48) * (b - vec2<f32>(0.03, 0.14)), vec2<f32>(0.38, 0.050), 0.03)), sd_rect(rot(0.05) * (b - vec2<f32>(0.0, 0.08)), vec2<f32>(0.33, 0.045), 0.03)); let ember = noise(b * vec2<f32>(26.0, 34.0) + vec2<f32>(0.0, t * 0.4)); c = mix(c, vec3<f32>(0.035, 0.020, 0.014) + FIRE_ * pow(ember, 3.0) * 1.5 * blaze, smoothstep(0.012, -0.010, logs));
                let n1 = fbm(vec2<f32>(b.x * 3.6, b.y * 2.1 - t * 2.1)); let n2 = noise(vec2<f32>(b.x * 9.0 + n1 * 3.0, b.y * 5.0 - t * 4.4)); let tall = 0.95 + 0.45 * w.kick * (0.4 + 0.6 * w.loud) + 0.9 * hit; let fy = clamp((b.y - 0.06) / tall, 0.0, 1.4); let body = smoothstep(0.0, 0.34, 0.36 * (1.0 - fy) * (0.55 + 0.95 * n1) - abs(b.x + (n1 - 0.5) * 0.42 * fy) * (1.0 + 0.4 * fy) + 0.13 * n2 * (1.0 - 0.5 * fy)) * smoothstep(-0.02, 0.10, b.y) * smoothstep(1.3, 0.55, fy + 0.45 * (0.5 - n1)) * (0.35 + 0.65 * w.on);
                c = c * (1.0 - 0.6 * body) + vec3<f32>(1.0, 0.30, 0.05) * body * 1.6 + vec3<f32>(1.0, 0.68, 0.26) * body * body * 1.7 + vec3<f32>(1.0, 0.9, 0.7) * pow(body, 5.0) * 0.7; }
            let l = length((b - vec2<f32>(0.0, 0.55)) * vec2<f32>(1.0, 0.8)); c += glow_ * (0.055 * glow(l, 0.75) + 0.020 * exp(-l * 0.55));
            for (var k = 0; k < 16; k++) { let g = f32(k); let life = fract(t * (0.16 + 0.05 * hash2(vec2<f32>(g, 1.0))) + g * 0.37); let s = b - vec2<f32>((0.18 + 0.75 * life) * sin(g * 5.1 + life * 4.0 + 0.6 * sin(t * 0.7)), 0.55 + 3.4 * life); c += FIRE_ * smoothstep(0.022, 0.004, length(s)) * (1.0 - life) * (1.0 + u.now.z) * w.on; }
            continue;
        }
        // (two beyond it with their faces to it are only shapes in its light; four have their backs to you)
        let back_ = i > 2; let zi = select(6.6, 3.55 - 0.28 * abs(f - 4.0), back_); let x = select(select(-1.25, 1.20, i == 1), select(select(-1.62, 1.55, i == 4), -2.75, i == 5), back_); var b = p * zi / LENS + vec2<f32>(-x, EYE - HORIZON * zi / LENS + 0.02); let lod = max(log2(164.0 * zi / (LENS * u.res.y)), 0.0) + 0.4; let sway = 0.016 * sin(w.b * PI * 0.5 + f * 1.3) * smoothstep(0.5, 1.3, b.y); b.x += sway; let m = whole(0, select(4.0, 5.0, i % 2 == 1), step_(16.0, f * 0.31), vec2<f32>(select(b.x, -b.x, i == 4 || i == 1), b.y), lod); if (m.a < 0.01) { continue; }
        let to = clamp(-x * 0.55, -1.0, 1.0); let flip = i == 4 || i == 1; let left_ = select(m.g, m.b, flip); let right_ = select(m.b, m.g, flip); let near_ = 1.0 / (0.6 + 0.22 * x * x); var l = vec3<f32>(0.0); if (back_) { l = m.r * glow_ * 2.6 * near_ + (left_ * max(-to, 0.0) + right_ * max(to, 0.0)) * glow_ * 1.1 * near_ + (m.g + m.b) * (lights_soft(w, tint) * 0.12 + vec3<f32>(0.010, 0.013, 0.020)); } else { l = (m.g + m.b) * glow_ * 0.95 * near_ + m.r * lights_soft(w, tint) * 0.35; }
        c = c * (1.0 - m.a) + l;
    }
    // fireflies: each has its own beat to light up on
    for (var k = 0; k < 14; k++) { let g = f32(k); let at = vec2<f32>(sin(g * 7.3 + t * 0.11) * 0.92 + 0.05 * sin(t * 0.5 + g), -0.16 + 0.20 * hash2(vec2<f32>(g, 3.0)) + 0.03 * sin(t * 0.37 + g * 2.0)); let on = exp(-fract((w.b + g * 1.7) * 0.25) * 4.0 * 0.9) * w.on; let d = length(p - at); c += vec3<f32>(0.75, 1.0, 0.30) * on * (0.9 * smoothstep(0.0042, 0.0012, d) + 0.10 * glow(d, 0.012)); }
    let v = length(p0 * vec2<f32>(0.50, 0.86)); c *= 1.08 - 0.72 * v * v; return max(c, vec3<f32>(0.0)) * (1.0 - 0.35 * w.dark) * 1.25;
}
fn lights_soft(w: Now, tint: vec3<f32>) -> vec3<f32> { return mix(vec3<f32>(0.12, 0.8, 0.5), tint, 0.45) * (0.3 + 0.7 * w.e) * w.on; }
