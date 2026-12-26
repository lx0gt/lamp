// Jazz, blues and slow soul: a small dark club, a grand piano, three people on a low stage and smoke in the light. You sit
// at a table. The sheet (tools/crowd/more.py, piano.py): saxophone, double bass, a singer, the pianist, two of the guests
// from behind, and the piano across the last two rows.
const LENS: f32 = 1.12;
const EYE: f32 = 1.14;
const AMBER: vec3<f32> = vec3<f32>(1.0, 0.66, 0.34);

/// The lamp on a table: its shade glows, the cloth under it is lit. `q` in metres from the middle of the table top.
fn table(c0: vec3<f32>, q: vec2<f32>, size: f32, w: Now, tint: vec3<f32>, blur: f32) -> vec3<f32> {
    var c = c0; let burn = (0.85 + 0.10 * sin(u.res.w * 1.3 + size * 9.0) + 0.18 * w.kick) * w.on * (1.0 - 0.6 * w.dark); let shade = mix(vec3<f32>(1.0, 0.36, 0.12), tint, 0.22);
    // the cloth hangs down in folds
    let r = 0.46; let fall = 0.74; if (abs(q.x) < r + blur && q.y < 0.03 && q.y > -fall) { let k = q.x / r; let edge = smoothstep(r + blur, r - blur, abs(q.x)); let fold = 0.5 + 0.5 * cos(k * 9.0 + 1.4 * sin(k * 3.0)); let side = sqrt(max(1.0 - k * k, 0.0)); c = mix(c, vec3<f32>(0.16, 0.13, 0.11) * (0.25 + 0.75 * fold) * (0.25 + 0.75 * side) * (AMBER * burn * 0.42 * exp(q.y * 3.4) + 0.016), edge * smoothstep(0.03, 0.0, q.y)); }
    let top = length(vec2<f32>(q.x / r, q.y / 0.055)); c = mix(c, vec3<f32>(0.30, 0.25, 0.21) * (AMBER * burn * (0.35 + 1.0 * exp(-abs(q.x) * 6.0)) + 0.02), smoothstep(1.0 + blur * 4.0, 1.0 - blur * 4.0, top));
    // stem, shade, and the glow round it
    if (abs(q.x) < 0.012 && q.y > 0.0 && q.y < 0.20) { c = AMBER * 0.12 * burn; }
    let s = vec2<f32>(q.x, q.y - 0.265); let wide = mix(0.115, 0.070, clamp((s.y + 0.075) / 0.15, 0.0, 1.0)); let d = max(abs(s.x) - wide, abs(s.y) - 0.075); c = mix(c, shade * burn * (0.75 + 0.9 * exp(-dot(s, s) * 240.0)) * (0.8 + 0.2 * cos(s.x * 160.0)), smoothstep(blur + 0.004, -blur, d));
    c += shade * burn * (0.050 * glow(length(s), 0.20) + 0.012 * glow(length(s), 0.8)); return c;
}
fn piano(q: vec2<f32>, lod: f32) -> vec4<f32> {   // from the left end of its keys, on the floor
    let uv = vec2<f32>((q.x + 0.515) / 3.103, 1.0 - (q.y + 0.10) / 2.133); if (uv.x < 0.002 || uv.x > 0.998 || uv.y < 0.004 || uv.y > 0.996) { return vec4<f32>(0.0); }
    let c = textureSampleLevel(mob, smp, vec2<f32>(uv.x * 0.5, 0.75 + uv.y * 0.25), 0, lod); return vec4<f32>(c.rgb * c.rgb, c.a);
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let w = now(); let t = u.res.w; let slow = vec2<f32>(noise(vec2<f32>(t * 0.11, 2.0)), noise(vec2<f32>(t * 0.10, 8.0))) - 0.5; var p = p0 * (1.0 - 0.05 * w.build - 0.035 * sin(t * 0.045)) + slow * 0.040 + vec2<f32>(0.0, 0.035);
    let tint = gel(floor(w.n / 64.0) * 0.33 + 0.1); let big = exp(-w.since * 0.35) * w.loud; let glow_ = (0.42 + 0.62 * w.e + 0.35 * big) * w.on * (1.0 - 0.7 * w.dark);
    // two of them take turns in the light
    let solo = smoothstep(0.35, 0.65, 0.5 + 0.5 * sin((u.show.y + u.rave.y) * PI / 32.0)); let sx = array<f32, 3>(-0.62, 0.42, 1.98);
    // ---- the curtain
    let zc = 7.4; let q = p * zc / LENS + vec2<f32>(0.0, EYE); let fx = q.x * 2.7 + 0.35 * sin(q.x * 1.3) + 0.05 * sin(q.y * 1.1 + q.x * 2.0 + t * 0.15); let fold = 0.5 + 0.5 * cos(fx * TAU * 0.5); let cloth = mix(vec3<f32>(0.190, 0.026, 0.036), tint * 0.15, 0.30);
    var c = cloth * (0.20 + 0.62 * fold) + (cloth * 0.7 + 0.022) * pow(fold, 6.0) * 0.45; var pool = vec3<f32>(0.0);
    for (var k = 0; k < 3; k++) { let on = select(select(0.45, mix(1.15, 0.40, solo), k == 2), mix(0.40, 1.15, solo), k == 1); let d = (q - vec2<f32>(sx[k] * 1.12, 1.35)) / vec2<f32>(0.95, 1.30); pool += mix(AMBER, vec3<f32>(1.0, 0.9, 0.8), 0.3) * on * exp(-dot(d, d) * 1.1); }
    c *= pool * glow_ * 1.9 + tint * (0.25 + 0.75 * fold) * 0.17 * exp(-max(q.y - 0.3, 0.0) * 0.9) * glow_ + cloth * 0.10;
    // midnite's logo over them, a bent glass tube
    let lg = (q - vec2<f32>(-0.15, 3.02)) / 0.40; if (abs(lg.x) < 2.4 && abs(lg.y) < 1.9) { let d = logo(lg); let buzz = 1.0 - 0.5 * step(0.985, noise(vec2<f32>(t * 9.0, 4.0))); c += mix(vec3<f32>(1.0, 0.30, 0.22), tint, 0.35) * w.on * buzz * (0.75 + 0.35 * w.kick) * (1.0 - 0.7 * w.dark) * (2.0 * smoothstep(0.045, 0.0, abs(d - 0.015)) + 0.35 * exp(-abs(d) * 5.0) * smoothstep(2.4, 1.2, abs(lg.x)) * smoothstep(1.9, 0.9, abs(lg.y))); }
    // ---- the stage: a low step, boards with the light lying on them
    let zf = (EYE - 0.24) * LENS / max(-p.y, 1e-4); if (p.y < 0.0 && zf < zc) {
        let g = vec2<f32>(p.x * zf / LENS, zf); if (zf > 5.0) { let plank = hash2(vec2<f32>(floor(g.y / 0.11), 3.0)); var l = vec3<f32>(0.0); for (var k = 0; k < 3; k++) { let on = select(select(0.45, mix(1.15, 0.40, solo), k == 2), mix(0.40, 1.15, solo), k == 1); let d = (g - vec2<f32>(sx[k], 6.1)) / vec2<f32>(0.75, 0.55); l += AMBER * on * exp(-dot(d, d)); } c = vec3<f32>(0.22, 0.12, 0.065) * (0.6 + 0.5 * plank) * (l * glow_ * 1.7 + tint * 0.05 * glow_ + 0.012); }
        else { let y = p.y * 5.0 / LENS + EYE; c = vec3<f32>(0.030, 0.020, 0.016) * (0.5 + glow_) + AMBER * glow_ * 0.35 * smoothstep(0.02, 0.0, abs(y - 0.225)); if (y < 0.03) { let zz = EYE * LENS / -p.y; let g2 = vec2<f32>(p.x * zz / LENS, zz); c = vec3<f32>(0.055, 0.030, 0.026) * (0.35 + 0.5 * noise(g2 * 3.0)) * (glow_ * 0.35 * exp(-(5.0 - zz) * 0.6) + 0.03); } }
    }
    // ---- the piano and who plays it
    { let zi = 6.45; let f = p * zi / LENS + vec2<f32>(3.42, EYE - 0.24); let lod = max(log2(330.0 * zi / (LENS * u.res.y)), 0.0); let key = AMBER * glow_ * 1.5; let l1 = tint * 0.70 * glow_ + AMBER * 0.60 * glow_ + 0.01; let l2 = AMBER * 1.8 * glow_ + 0.01;
      let lp = max(log2(164.0 * zi / (LENS * u.res.y)), 0.0); let m = whole(0, 3.0, step_(4.0, 0.0), f + vec2<f32>(0.25, 0.0), lp); c = c * (1.0 - m.a) + m.r * key * 1.6 + m.g * l1 * 0.9 + m.b * l2 * 0.8;
      let k = piano(f, lod); c = c * (1.0 - k.a) + k.r * key * 1.5 + k.g * l1 * 1.2 + k.b * l2 * 1.2; }
    // ---- bass, voice, saxophone
    for (var k = 0; k < 3; k++) {
        let zi = select(select(6.35, 5.75, k == 1), 5.95, k == 2); let on = select(select(0.55, mix(1.25, 0.45, solo), k == 2), mix(0.45, 1.25, solo), k == 1); let row = select(select(1.0, 2.0, k == 1), 0.0, k == 2); let fr = select(step_(2.0, 0.0), step_(4.0, 0.0), k == 1); let f = p * zi / LENS + vec2<f32>(-sx[k], EYE - 0.24);
        let lod = max(log2(164.0 * zi / (LENS * u.res.y)), 0.0); let m = whole(0, row, fr, f, lod); if (m.a < 0.004) { continue; }
        // the spot comes from above and a little to one side
        let spot = AMBER * mix(vec3<f32>(1.0), vec3<f32>(1.0, 1.2, 1.35), 0.4) * on * glow_ * (0.55 + 0.45 * smoothstep(0.2, 1.5, f.y)); c = c * (1.0 - m.a) + m.r * (spot * 2.2 + tint * 0.6 * glow_) + m.g * (spot * 1.15 + tint * 0.10 * glow_) + m.b * (spot * 0.75 + tint * 0.28 * glow_);
    }
    // ---- smoke, thickest where the light falls through it
    var cone_ = 0.0; for (var k = 0; k < 3; k++) { let on = select(select(0.45, mix(1.15, 0.40, solo), k == 2), mix(0.40, 1.15, solo), k == 1); let top = vec2<f32>(sx[k] * 0.12 + 0.10 * (f32(k) - 1.0), 0.66); let foot = vec2<f32>(sx[k], 0.3 - EYE + 0.5) * LENS / 6.0; let ax = normalize(foot - top); let d = p - top; let along = dot(d, ax); let off = abs(d.x * ax.y - d.y * ax.x); cone_ += on * exp(-pow(off / (0.010 + 0.105 * max(along, 0.0)), 2.0)) * smoothstep(1.0, 0.25, along) * step(0.0, along); }
    let a1 = fbm(p * vec2<f32>(2.4, 3.0) + vec2<f32>(t * 0.030, -t * 0.045)); let curl = fbm(p * vec2<f32>(4.0, 5.2) + vec2<f32>(a1 * 2.6 - t * 0.05, a1 * 1.8 - t * 0.07)); let thick = smoothstep(0.30, 0.75, curl) * (0.6 + 0.8 * a1);
    c += AMBER * cone_ * (0.020 + 0.16 * thick) * glow_ + mix(tint, AMBER, 0.5) * thick * 0.016 * glow_ * (0.6 + 1.6 * big);
    // ---- tables between you and them: lamps, guests with their backs to you
    c = table(c, p * 4.5 / LENS - vec2<f32>(2.62, 0.74 - EYE), 1.0, w, tint, 0.004); c = table(c, p * 4.3 / LENS - vec2<f32>(0.98, 0.74 - EYE), 2.0, w, tint, 0.004); c = table(c, p * 3.3 / LENS - vec2<f32>(-1.30, 0.74 - EYE), 3.0, w, tint, 0.007);
    for (var k = 0; k < 4; k++) {
        let f0 = f32(k); let zi = select(select(3.05, 2.95, k == 3), 3.95, k < 2); let x = select(select(-1.66, -0.90, k == 3), select(2.14, 2.94, k == 1), k < 2); let f = p * zi / LENS + vec2<f32>(-x, EYE); let lod = max(log2(164.0 * zi / (LENS * u.res.y)) + smoothstep(4.0, 2.0, zi) * 0.8, 0.0);
        let m = whole(0, select(4.0, 5.0, k % 2 == 1), step_(8.0, f0 * 0.31), vec2<f32>(select(f.x, -f.x, k == 1), f.y), lod); if (m.a < 0.004) { continue; } let lampy = AMBER * exp(-abs(f.y - 1.05) * 1.6) * 0.16 * w.on; c = c * (1.0 - m.a) + m.r * AMBER * glow_ * 0.95 + (m.g + m.b) * (lampy + tint * 0.02 * glow_);
    }
    // your own table, close and out of focus: a tumbler with ice, a candle
    let zt = (EYE - 0.70) * LENS / max(-p.y, 1e-4); let burn = (0.92 + 0.12 * noise(vec2<f32>(t * 6.0, 1.0))) * w.on * (1.0 - 0.5 * w.dark); let cx = vec2<f32>(-0.34, 1.26); let gx = vec2<f32>(0.33, 1.20);
    if (p.y < -0.2) { let g = vec2<f32>(p.x * zt / LENS, zt); let r = length((g - vec2<f32>(0.0, 0.98)) / vec2<f32>(0.92, 0.70)); let a = smoothstep(1.012, 0.990, r); if (a > 0.0) {
        let d = g - cx; let e_ = g - gx; let grain = fbm(vec2<f32>(g.x * 3.0, g.y * 26.0)); var k = vec3<f32>(0.105, 0.052, 0.031) * (0.55 + 0.8 * grain) * (AMBER * burn * (0.10 + 1.7 * exp(-dot(d, d) * 16.0)) + (AMBER * 0.6 + tint * 0.4) * glow_ * 0.10);
        // polished: the flame, the lamps and the stage lie in it
        k += AMBER * burn * 0.16 * exp(-abs(g.x - cx.x * g.y / cx.y) * 30.0) * smoothstep(1.27, 1.05, g.y) * smoothstep(0.80, 1.15, g.y) + (AMBER * 0.5 + tint * 0.5) * glow_ * 0.050 * exp(-pow((p.x - 0.12) * 2.6, 2.0)) * (0.6 + 0.6 * grain); k *= 1.0 - 0.6 * exp(-dot(e_, e_) * 180.0); k += vec3<f32>(0.95, 0.42, 0.09) * burn * 0.10 * exp(-dot(e_ - vec2<f32>(0.10, -0.02), e_ - vec2<f32>(0.10, -0.02)) * 130.0);
        k += AMBER * (0.05 + 0.16 * glow_) * smoothstep(0.030, 0.0, abs(r - 0.985)); c = mix(c, k, a); } }
    { let g = p * gx.y / LENS - vec2<f32>(gx.x, 0.70 - EYE + 0.055); let gw = 0.045 + 0.05 * (g.y + 0.055) * 0.5; let d = max(abs(g.x) - gw, abs(g.y) - 0.055); let a = smoothstep(0.007, -0.005, d); if (a > 0.0) { let k = g.x / gw; let full = smoothstep(0.005, -0.005, g.y + 0.004 + 0.006 * (1.0 - k * k)); let edge = smoothstep(0.60, 1.0, abs(k)); let ice = smoothstep(0.012, -0.004, sd_rect(rot(0.5) * (g - vec2<f32>(0.010, -0.012)), vec2<f32>(0.017, 0.016), 0.003)); let base = smoothstep(-0.040, -0.052, g.y); let drink = vec3<f32>(0.95, 0.42, 0.09) * (0.08 + 0.40 * (1.0 - k * k) + 0.30 * ice + 0.35 * exp(-pow((k + 0.55) * 4.0, 2.0))) * full * (1.0 - base); c = mix(c, c * 0.72 + (drink * 0.75 + vec3<f32>(1.0, 0.85, 0.65) * (0.22 * edge * (0.4 + 0.6 * step(k, 0.0)) + 0.10 * ice + 0.12 * base + 0.35 * smoothstep(0.004, 0.0, abs(d + 0.002)) * smoothstep(0.048, 0.055, g.y))) * w.on * (0.40 + 0.35 * glow_), a); } }
    { let cd = p * cx.y / LENS - vec2<f32>(cx.x, 0.70 - EYE + 0.075); let fl = vec2<f32>(cd.x + 0.004 * sin(t * 7.0) * cd.y * 20.0, cd.y); let jar = sd_rect(cd + vec2<f32>(0.0, 0.034), vec2<f32>(0.033, 0.040), 0.010); let inside = exp(-dot(cd / vec2<f32>(0.030, 0.038), cd / vec2<f32>(0.030, 0.038))); c = mix(c, vec3<f32>(0.80, 0.24, 0.07) * burn * (0.10 + 0.85 * inside) + vec3<f32>(1.0, 0.7, 0.4) * 0.10 * smoothstep(0.024, 0.032, abs(cd.x)), 0.85 * smoothstep(0.006, -0.005, jar));
      let flame = length(vec2<f32>(fl.x / 0.007, (fl.y - 0.012) / 0.022)); c += vec3<f32>(1.0, 0.62, 0.24) * burn * (1.5 * smoothstep(1.5, 0.3, flame) + 0.075 * glow(length(cd - vec2<f32>(0.0, 0.010)), 0.055)); }
    // its smoke goes straight up, then doesn't know where to go
    { let g = p - vec2<f32>(0.13, -0.40); let up = clamp(g.y / 0.85, 0.0, 1.0); let bend = (fbm(vec2<f32>(g.y * 5.0 - t * 0.32, 2.0)) - 0.47) * 0.42 * up; let d = abs(g.x - bend) - 0.002 - 0.018 * up; c += vec3<f32>(0.75, 0.72, 0.70) * 0.060 * w.on * smoothstep(0.012 + 0.03 * up, 0.0, d) * smoothstep(0.0, 0.03, g.y) * (1.0 - up) * (0.5 + 0.7 * noise(vec2<f32>(g.x * 60.0, g.y * 9.0 - t * 0.6))); }
    let v = length(p0 * vec2<f32>(0.56, 0.92)); c *= 1.10 - 0.90 * v * v; let grain = hash2(uv * u.res.xy + fract(t) * 61.0) - 0.5; c += grain * 0.010 * (0.4 + dot(c, vec3<f32>(0.33))); return max(c, vec3<f32>(0.0)) * 1.25;
}
