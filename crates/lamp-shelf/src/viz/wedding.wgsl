// An Arab wedding, for Arabic songs from outside the Gulf: a hall with crystal chandeliers and tall flowers, a line of
// dabke holding hands and stepping together, and gold paper coming down when it drops. They're the ones of "feast"
// (tools/crowd): the leader with his beads, men and women of the line, those who clap round it.
const LENS: f32 = 1.05;
const EYE: f32 = 1.62;
const TALL: f32 = 6.4;
const FAR: f32 = 17.0;

/// A chandelier `q` metres from its middle: rings of drops, candles on them, light in all of it.
fn chandelier(q: vec2<f32>, seed: f32, w: Now, warm: vec3<f32>) -> vec4<f32> {
    if (abs(q.x) > 3.2 || abs(q.y) > 3.2) { return vec4<f32>(0.0); } var c = vec3<f32>(0.0); var a = 0.0; let t = u.res.w; let glow_ = w.on * (0.75 + 0.55 * w.kick * w.loud);
    c += warm * glow_ * (0.10 * glow(length(q * vec2<f32>(0.8, 1.0)), 0.75) + 0.02 * exp(-abs(q.y) * 7.0) * exp(-abs(q.x) * 0.9));
    for (var k = 0; k < 4; k++) { let f = f32(k); let R = 1.05 - 0.27 * f; let y = -0.30 + 0.34 * f; let d = q - vec2<f32>(0.0, y); if (abs(d.x) > R + 0.05 || d.y > 0.16 || d.y < -0.52) { continue; }
        let s = d.x / R; let arc = sqrt(max(1.0 - s * s, 0.0)); let front = -0.11 * R * arc; let th = asin(clamp(s, -1.0, 1.0)) / PI + 0.5; let n = 22.0 - 4.0 * f; let i = floor(th * n); let cell = fract(th * n) - 0.5; let len = (0.24 + 0.10 * sin(i * PI)) * (1.0 - 0.35 * (1.0 - arc)); let hang = d.y - front;
        // strings of crystal, each bead turning its own light
        if (hang < 0.0 && hang > -len) { let bead = fract(hang * 19.0 + 0.5) - 0.5; let r = length(vec2<f32>(cell * 0.75, bead)); let h = hash2(vec2<f32>(i + 40.0 * f, floor(hang * 19.0 + 0.5) + seed)); let tw = pow(noise(vec2<f32>(t * (0.8 + h) + h * 40.0, seed + i)), 4.0); let m = smoothstep(0.42, 0.20, r); c += (warm * (0.20 + 0.30 * h) + mix(warm, vec3<f32>(0.75, 0.88, 1.0), h) * tw * 3.2) * m * glow_; a = max(a, m * 0.5); }
        let rim = smoothstep(0.028, 0.010, abs(hang - 0.012)) * step(abs(d.x), R); c = mix(c, vec3<f32>(0.70, 0.46, 0.17) * (0.5 + 0.9 * glow_), rim * 0.8); a = max(a, rim);
        let fl = vec2<f32>(cell * R * PI / n * max(arc, 0.25), hang - 0.085); if (rest(i, 2.0) < 0.5) { c += vec3<f32>(1.0, 0.80, 0.50) * glow_ * (1.7 * smoothstep(0.030, 0.012, length(fl * vec2<f32>(1.3, 0.75))) + 0.12 * glow(length(fl), 0.055)); }
    }
    let rod = smoothstep(0.022, 0.010, abs(q.x)) * step(0.85, q.y); c += vec3<f32>(0.42, 0.28, 0.11) * rod * glow_; a = max(a, rod); return vec4<f32>(c, a);
}
/// A tall stand of flowers, `q` metres from its foot.
fn flowers(q: vec2<f32>, seed: f32, w: Now, warm: vec3<f32>, tint: vec3<f32>) -> vec4<f32> {
    if (abs(q.x) > 0.95 || q.y > 3.3 || q.y < -0.05) { return vec4<f32>(0.0); } var c = vec3<f32>(0.0); var a = 0.0;
    let wide = 0.035 + 0.16 * exp(-q.y * 7.0) + 0.05 * smoothstep(1.35, 1.75, q.y); if (q.y < 1.75) { a = smoothstep(0.012, 0.0, abs(q.x) - wide); let n = q.x / wide; c = vec3<f32>(0.62, 0.40, 0.14) * (0.18 + 0.9 * exp(-pow((n + 0.35) * 3.0, 2.0)) + 0.4 * exp(-pow((n - 0.7) * 5.0, 2.0))) * warm * a; }
    for (var k = 0; k < 2; k++) { let f = f32(k); let g = (q - vec2<f32>(0.0, 2.28)) * (6.8 + 2.4 * f) + seed + f * 5.0; let id = floor(g); for (var j = 0; j < 4; j++) { let o = id + vec2<f32>(f32(j % 2), f32(j / 2)) - 0.0; let h = hash2(o + 3.0); let at = o + 0.5 + (vec2<f32>(h, hash2(o.yx + 7.0)) - 0.5) * 0.7; let r = length(g - at); let mid = (at - seed - f * 5.0) / (6.8 + 2.4 * f); let e = length(mid / vec2<f32>(0.70, 0.62)); if (e > 1.0 + 0.10 * h) { continue; }
        let R = 0.62 + 0.12 * h; if (r < R) { let v = (g - at) / R; let turn = atan2(v.y, v.x); let petal = 0.72 + 0.28 * sin(turn * 5.0 + r * 9.0 + h * 9.0); let col_ = mix(vec3<f32>(0.92, 0.86, 0.80), mix(vec3<f32>(0.85, 0.42, 0.46), tint, 0.25), step(0.55, h)); let sh = (0.36 + 0.64 * petal * (0.4 + 0.6 * r / R)) * (0.55 + 0.45 * v.y) * (0.45 + 0.55 * smoothstep(-0.7, 0.7, mid.y)); c = col_ * sh * mix(warm, vec3<f32>(1.0, 0.95, 0.98), 0.85) * 0.95; a = 1.0; } } }
    return vec4<f32>(c * w.on * (0.8 + 0.35 * w.kick * w.loud), a);
}
/// Paper drifting down, `depth` metres away.
fn paper(p: vec2<f32>, depth: f32, seed: f32, w: Now, warm: vec3<f32>) -> vec4<f32> {
    let much = 0.62 * w.loud * exp(-w.since * 0.10) * smoothstep(0.0, 0.25, w.since) * step(w.since, 24.0) + 0.10 * step(0.55, w.e); if (much < 0.03) { return vec4<f32>(0.0); }
    let q = p * depth / LENS; let cell = 0.36; let g = vec2<f32>(q.x + 0.10 * sin(q.y * 1.7 + seed), q.y + u.res.w * 0.85 + seed * 3.1) / cell; let id = floor(g); let h = hash2(id + seed); let h2 = hash2(id.yx + seed * 3.0); if (h > much * 0.9) { return vec4<f32>(0.0); }
    let f = (fract(g) - 0.5 - (vec2<f32>(h2, fract(h * 13.0)) - 0.5) * 0.6) * cell; let flip = u.res.w * (2.5 + 3.0 * h2) + h * 40.0; let v = rot(h2 * 6.0 + sin(flip * 0.4)) * f; let thin = max(abs(cos(flip)), 0.10); let m = smoothstep(0.004 + 0.003 * depth * 0.4, 0.0, sd_rect(v, vec2<f32>(0.026, 0.017 * thin), 0.002)); let shine = pow(max(cos(flip), 0.0), 10.0);
    return vec4<f32>((mix(vec3<f32>(0.85, 0.56, 0.17), vec3<f32>(0.90, 0.86, 0.78), step(0.72, h2)) * (0.20 + 0.35 * abs(cos(flip))) + vec3<f32>(1.0, 0.88, 0.60) * shine * 2.2) * warm * w.on * m, m);
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let w = now(); let t = u.res.w; let tint = mix(gel(floor(w.n / 32.0) * 0.37 + 0.08), vec3<f32>(1.0, 0.55, 0.35), 0.25); let warm = vec3<f32>(1.0, 0.82, 0.60) * (1.0 - 0.72 * w.dark * w.build); let hit = exp(-w.since * 1.2) * step(w.since, 6.0) * w.loud;
    let hand = vec2<f32>(noise(vec2<f32>(t * 0.42, 1.0)), noise(vec2<f32>(t * 0.38, 7.0))) - 0.5; var p = rot(0.020 * hand.x + 0.010 * sin(w.b * PI * 0.25) * w.loud) * p0 * (1.0 - 0.07 * w.build + 0.05 * hit - 0.014 * w.kick * w.loud) + hand * 0.034; p.y += 0.060;
    // ---- the hall: walls of panels and arches, lit from the floor up; it goes with the song's colour
    var c = vec3<f32>(0.0); let half_ = 9.5; let z_wall = half_ * LENS / max(abs(p.x), 1e-3); let z_floor = EYE * LENS / max(-p.y, 1e-4); let z_roof = (TALL - EYE) * LENS / max(p.y, 1e-4); let z = min(min(z_wall, FAR), min(select(1e5, z_floor, p.y < 0.0), select(1e5, z_roof, p.y > 0.0)));
    let at = vec3<f32>(p.x * z / LENS, p.y * z / LENS + EYE, z); let up = (0.18 + 0.82 * w.on) * (0.55 + 0.45 * w.loud) ;
    let is_floor = p.y < 0.0 && z_floor <= min(z_wall, FAR) + 1e-4; let is_roof = p.y > 0.0 && z_roof <= min(z_wall, FAR) + 1e-4;
    if (is_floor) {
        // polished stone with a star in the middle, the hall lying in it
        let g = at.xz - vec2<f32>(0.0, 7.4); let r = length(g); let k = PI / 8.0; let an = atan2(g.y, g.x); let sa = abs(rest(an + PI + k, 2.0 * k) - k); let star = r * cos(sa) ; let tile = max(smoothstep(0.985, 0.995, abs(fract(at.x / 1.2) * 2.0 - 1.0)), smoothstep(0.985, 0.995, abs(fract(at.z / 1.2) * 2.0 - 1.0)));
        c = vec3<f32>(0.36, 0.32, 0.29) * (0.80 + 0.32 * fbm(at.xz * 1.6 + 2.0 * fbm(at.xz * 0.7))) * (1.0 - 0.35 * tile); let ring = smoothstep(0.05, 0.02, abs(star - 2.6)) + smoothstep(0.05, 0.02, abs(star - 1.9)) + smoothstep(0.05, 0.02, abs(r - 3.2)); c = mix(c, vec3<f32>(0.55, 0.33, 0.12), clamp(ring, 0.0, 1.0) * 0.8); c = mix(c, vec3<f32>(0.17, 0.10, 0.075), smoothstep(0.02, -0.02, star - 1.2) - smoothstep(0.02, -0.02, star - 0.95) + 0.8 * smoothstep(0.02, -0.02, r - 0.42) + 0.8 * smoothstep(0.03, 0.0, abs(rest(an + PI, 2.0 * k) - k) * r) * step(r, 0.95));
        c *= warm * w.on * (0.20 + 0.75 * exp(-r * r * 0.030)) + tint * 0.25 * w.loud * w.kick * exp(-r * r * 0.05); let m = p * vec2<f32>(1.0, -1.0); for (var i = 0; i < 3; i++) { let f = f32(i); let zc = 6.0 + 4.0 * f; let lp = vec2<f32>(m.x, -p.y) * zc / LENS - vec2<f32>(0.0, 4.75 + EYE - 0.0); c += warm * w.on * 0.16 * exp(-abs(lp.x) * 1.1 - abs(lp.y + 0.6) * 0.55) * (0.75 + 0.5 * w.kick * w.loud); }
        c += tint * up * 0.10 * smoothstep(9.0, FAR, at.z);
    } else if (is_roof) {
        let coffer = max(abs(fract(at.x / 2.4) - 0.5), abs(fract(at.z / 2.4) - 0.5)); c = vec3<f32>(0.30, 0.24, 0.19) * (0.5 + 0.5 * smoothstep(0.42, 0.36, coffer)) * (warm * 0.34 * w.on * (0.8 + 0.5 * w.kick * w.loud) + tint * 0.12 * up) + vec3<f32>(0.6, 0.36, 0.12) * warm * w.on * 0.35 * smoothstep(0.03, 0.0, abs(coffer - 0.40));
    } else {
        let back = z >= FAR - 1e-3; let s = select(at.z, at.x, back); let y = at.y; let n = 2.7; let x = (fract(s / n + 0.5) - 0.5) * n; let arch = length(vec2<f32>(x, max(y - 3.3, 0.0))) ; let inside = smoothstep(0.02, -0.02, arch - 0.92) * step(0.35, y); let trim = smoothstep(0.045, 0.015, abs(arch - 0.98)) * step(0.35, y);
        let panel = smoothstep(0.02, 0.0, abs(max(abs(x) - 0.62, abs(y - 1.9) - 1.35))) * inside; let drape = 0.62 + 0.38 * sin(x * 24.0 + sin(y * 1.3 + s) * 1.2);
        c = mix(vec3<f32>(0.36, 0.30, 0.25), vec3<f32>(0.42, 0.36, 0.33) * drape, inside) ; let wash = tint * up * (1.25 * exp(-y * 0.42) + 0.10) * (0.85 + 0.35 * w.kick * w.loud) * (0.45 + 0.75 * exp(-x * x * 2.2)); c *= wash + warm * w.on * 0.20 * smoothstep(0.5, 5.0, y); c = mix(c, vec3<f32>(0.75, 0.46, 0.16) * (warm * 0.42 * w.on + wash * 0.5), clamp(trim + panel * 0.4, 0.0, 1.0)); c += vec3<f32>(0.7, 0.45, 0.17) * warm * w.on * 0.25 * smoothstep(0.10, 0.04, abs(y - 5.55)); if (!back) { c *= 0.80; }
        // where the two of them would sit: a wall of flowers and light with the song's bands in it
        if (back && abs(at.x) < 3.5 && y < 4.9) { let q = vec2<f32>(at.x, y); let shape_ = max(abs(q.x) - 3.3, q.y - 4.6 - 0.35 * cos(q.x * 0.45)); let b = band(abs(q.x) / 3.3 * 0.8); let light = step(abs(fract(q.x * 3.0) - 0.5), 0.10) * step(q.y, 1.0 + 3.0 * b * w.on + 0.4); var k = vec3<f32>(0.16, 0.10, 0.10) * (0.7 + 0.5 * fbm(q * 5.0)) * (warm * 0.6 * w.on + tint * 0.5 * up); k += (warm * 0.5 + tint * 0.7) * light * up * (0.7 + 0.7 * w.kick * w.loud);
            let g = q * 2.6; let id = floor(g); let h = hash2(id); let r = length(fract(g) - 0.5 - (vec2<f32>(h, hash2(id.yx)) - 0.5) * 0.3); let edge = smoothstep(-0.75, -0.35, shape_ + 0.2 * h); let bloom = smoothstep(0.46, 0.30, r) * edge; k = mix(k, mix(vec3<f32>(0.90, 0.82, 0.76), vec3<f32>(0.85, 0.42, 0.45), step(0.6, h)) * (0.30 + 0.70 * r / 0.46) * (warm * 0.55 * w.on + tint * 0.35 * up), bloom); c = mix(c, k, smoothstep(0.02, -0.02, shape_)); }
    }
    c = mix(c, warm * 0.10 * w.on + tint * 0.05 * up, 0.18);
    // ---- everything that stands or hangs in it, far to near
    for (var k = 1; k >= 0; k--) { let zc = 8.4 + 4.2 * f32(k); for (var s = 0; s < 3; s++) { let x0 = f32(s - 1) * 3.6; if (s == 1 && k == 0) { continue; } let ch = chandelier(p * zc / LENS - vec2<f32>(x0, 4.55 - EYE), f32(k * 3 + s), w, warm); c = c * (1.0 - ch.a * 0.7) + ch.rgb * (0.9 - 0.2 * f32(k)); } }
    // guests at the far end, clapping
    let key = warm * w.on * (0.95 + 0.35 * w.kick * w.loud); let side_ = tint * 0.55 * up;
    for (var i = 1; i >= 0; i--) { let zi = 12.2 + 1.3 * f32(i); let x = p.x * zi / LENS; let y = p.y * zi / LENS + EYE; if (y > 2.4 || y < -0.3 || abs(x) > 8.2) { continue; } let gap = 0.86; let id0 = floor(x / gap + 20.0); let lod = max(log2(164.0 * zi / (LENS * u.res.y)), 0.0);
        for (var j = 0; j < 2; j++) { let id = id0 + f32(j); let h = hash2(vec2<f32>(id, other_(f32(i) + 3.0))); let h2 = hash2(vec2<f32>(id, other_(f32(i) + 23.0))); if (h2 < 0.15) { continue; } let cx = (id - 20.0 + (h - 0.5) * 0.5) * gap; let who = select(3.0, 7.0, h > 0.5); let m = whole(1, who, step_(1.0, h * 0.3), vec2<f32>((x - cx) * select(1.0, -1.0, h2 > 0.55), y) / (0.95 + 0.09 * h2), lod); c = c * (1.0 - m.a) + (m.r * key + (m.g + m.b) * (side_ * 0.45 + warm * 0.36 * w.on) + (m.r + m.g + m.b) * vec3<f32>(0.03, 0.022, 0.018)) * 0.78; } }
    for (var s = 0; s < 2; s++) { for (var k = 1; k >= 0; k--) { let zf = 8.8 + 3.0 * f32(k); let fl = flowers(p * zf / LENS + vec2<f32>(select(4.3, -4.3, s == 1), EYE), f32(s * 2 + k) * 7.0, w, warm, tint); c = c * (1.0 - fl.a) + fl.rgb; } }
    // the line of dabke: shoulder to shoulder on a bow across the floor, the leader at its end with his beads
    { let bow = 1.35; var best = array<vec4<f32>, 2>(vec4<f32>(0.0), vec4<f32>(0.0));
      let n = 9; let gap = 0.70; let drift = 0.35 * sin(floor(w.b / 4.0) * 1.7 + smoothstep(0.0, 1.0, fract(w.b / 4.0)) * 1.7) * w.loud; let two = w.b * 0.5;
      for (var k = 0; k < n; k++) { // from the middle, which is furthest, out to the ends
        let m_ = select((k + 1) / 2, -(k + 1) / 2, k % 2 == 1); let s = f32(m_); let cx = s * gap + drift; let zi = 7.7 - bow * (s * s) / 16.0; let q = vec2<f32>(p.x * zi / LENS - cx, p.y * zi / LENS + EYE); if (abs(q.x) > 0.80 || q.y > 2.5 || q.y < -0.4) { continue; } let lod = max(log2(164.0 * zi / (LENS * u.res.y)), 0.0); let h = hash2(vec2<f32>(s, 5.0));
        let a = fract(two); let hop = (0.05 + 0.05 * hit) * w.loud * (4.0 * fract(two * 2.0) * (1.0 - fract(two * 2.0))); let lead = m_ == 4; let row = select(select(1.0, 2.0, rest(s + 8.0, 2.0) > 0.5), 0.0, lead); let sh = vec2<f32>(q.x / 0.42, (q.y + 0.03) / 0.09); c *= 1.0 - 0.50 * exp(-dot(sh, sh));
        let m = whole(1, row, a * 8.0, vec2<f32>(q.x, q.y - hop * select(1.0, 1.6, lead)) / (0.98 + 0.05 * h), lod); if (m.a < 0.01) { continue; } c = c * (1.0 - m.a) + m.r * key * 1.25 + (m.g + m.b) * (side_ * 0.45 + warm * (0.50 + 0.15 * w.kick * w.loud) * w.on) + (m.r + m.g + m.b) * vec3<f32>(0.040, 0.030, 0.025); } }
    { let b = paper(p, 6.0, 5.0, w, warm); c = c * (1.0 - b.a) + b.rgb; }
    { let ch = chandelier(p * 6.2 / LENS - vec2<f32>(0.0, 4.35 - EYE), 9.0, w, warm); c = c * (1.0 - ch.a * 0.7) + ch.rgb; }
    { let b = paper(p, 3.6, 11.0, w, warm); c = c * (1.0 - b.a) + b.rgb; }
    // ---- the ones between you and them, clapping over their heads
    for (var i = 2; i >= 0; i--) { let fi = f32(i); let zi = 1.95 + 0.62 * fi; let x = p.x * zi / LENS; let y = p.y * zi / LENS + EYE; if (y > 2.4 || y < -0.16) { continue; } let gap = 0.66; let lod = max(log2(226.0 * zi / (LENS * u.res.y)) + 1.8 * smoothstep(3.2, 1.8, zi), 0.0); let id0 = round(x / gap + 0.31 * fi);
        for (var j = 0; j < 3; j++) { let id = id0 + select(0.0, select(-1.0, 1.0, j == 1), j > 0); let h = hash2(vec2<f32>(id, other_(fi + 5.0))); let h2 = hash2(vec2<f32>(id, other_(fi + 27.0))); let cx = (id - 0.31 * fi + (h - 0.5) * 0.22) * gap; if (abs(cx) < 0.80 + 0.36 * fi || h < 0.18) { continue; } let m = upper(0, floor(h2 * 3.99), step_(1.0, h * 0.25), vec2<f32>((x - cx) * select(1.0, -1.0, h2 > 0.5), y + 0.10 - 0.04 * w.kick * w.loud), lod); if (m.a < 0.01) { continue; } c = c * (1.0 - m.a) + pow(m.r, 1.2) * (key * 0.9 + tint * 0.4 * w.kick * w.loud) + (m.g + m.b) * (side_ * 0.35 + warm * 0.07 * w.on); } }
    { let b = paper(p, 1.9, 17.0, w, warm); c = c * (1.0 - b.a) + b.rgb; }
    // dust of light in the air
    c += warm * w.on * 0.030 * (0.6 + 0.8 * fbm(p * 2.4 + vec2<f32>(t * 0.05, 0.0))) * smoothstep(-0.5, 0.5, p.y); let v = length(p0 * vec2<f32>(0.52, 0.86)); c *= 1.06 - 0.62 * v * v; return max(c, vec3<f32>(0.0)) * (1.0 - 0.35 * w.dark) * 1.18;
}
