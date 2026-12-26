// An orchestra, for music that was written for one. You sit in the stalls. The strings bow with the middle of the sound,
// the cellos with its bass, the kettle drums wait for the big moments; the pipes of the organ behind them are the bands of
// the song. It starts by the light of the music stands and ends in gold. The sheet (tools/crowd/more.py): conductor, two
// violins, cello, trumpet, two from the choir, kettle drums.
const LENS: f32 = 1.46;
const LOOK: f32 = 0.085;     // you look up a little
const STAGE_: f32 = -0.42;   // the stage's floor, from your eyes
const GOLD: vec3<f32> = vec3<f32>(1.0, 0.77, 0.47);

struct Seat { at: vec3<f32>, row: f32, frame: f32, flip: bool, size: f32, stand: bool };
/// Who sits where, the ones at the back first.
fn seat(i: i32, w: Now) -> Seat {
    let f = f32(i); var s = Seat(vec3<f32>(0.0), 0.0, 0.0, false, 1.0, false);
    if (i < 18) { // the choir, two rows
        let r = i / 9; let k = f32(i % 9) - 4.0; s.at = vec3<f32>(k * 0.86 + 0.43 * f32(r) - 0.2, STAGE_ + 1.95 - 0.42 * f32(r), 15.4 - 0.75 * f32(r)); s.row = select(5.0, 6.0, k < 0.0); s.frame = step_(4.0, hash2(vec2<f32>(f, 1.0)) * 0.10); s.flip = hash2(vec2<f32>(f, 2.0)) > 0.5; s.size = 0.98 + 0.08 * hash2(vec2<f32>(f, 5.0)); return s;
    }
    if (i == 18) { s.at = vec3<f32>(-4.35, STAGE_ + 0.62, 13.3); s.row = 7.0; s.frame = select(0.5, step_(1.0, 0.0), w.e > 0.52); return s; }
    if (i < 23) { let k = f - 19.0; s.at = vec3<f32>(1.75 + 0.92 * k, STAGE_ + 0.50, 13.2 - 0.12 * k); s.row = 4.0; s.frame = step_(2.0, 0.07 * k); s.flip = true; s.stand = true; return s; }
    // the strings come round in two arcs: violins on the left, cellos on the right
    if (i < 28) { let k = f - 23.0; s.at = vec3<f32>(-5.0 + 0.92 * k, STAGE_ + 0.18, 11.9 + 0.10 * k); s.row = 1.0 + f32(i % 2); s.frame = fract(u.run.z * 0.42 + 0.02 * k) * 8.0; s.stand = true; return s; }
    if (i < 31) { let k = f - 28.0; s.at = vec3<f32>(2.55 + 1.15 * k, STAGE_ + 0.12, 11.7 - 0.20 * k); s.row = 3.0; s.frame = fract(u.run.y * 0.30 + 0.03 * k) * 8.0; s.stand = true; return s; }
    if (i < 35) { let k = f - 31.0; s.at = vec3<f32>(-4.55 + 1.02 * k, STAGE_, 10.4 + 0.16 * k); s.row = 2.0 - f32(i % 2); s.frame = fract(u.run.z * 0.42 + 0.5 + 0.02 * k) * 8.0; s.stand = true; return s; }
    if (i < 37) { let k = f - 35.0; s.at = vec3<f32>(1.95 + 1.35 * k, STAGE_, 10.3); s.row = 3.0; s.frame = fract(u.run.y * 0.30 + 0.5 + 0.04 * k) * 8.0; s.stand = true; return s; }
    s.at = vec3<f32>(0.0, STAGE_ + 0.24, 9.2); s.row = 0.0; s.frame = step_(select(4.0, 8.0, w.e < 0.35), 0.0); s.size = 1.03; return s;
}
/// Curtains, from the side in: `x` along them.
fn velvet(x: f32, y: f32) -> vec3<f32> {
    let f = x * 5.2 + 0.5 * sin(x * 2.1) + 0.10 * sin(y * 0.8 + x * 3.0); let fold = 0.5 + 0.5 * cos(f * TAU * 0.5); let sheen = pow(fold, 5.0);
    return vec3<f32>(0.125, 0.016, 0.020) * (0.22 + 0.62 * fold) * (0.8 + 0.35 * noise(vec2<f32>(x * 9.0, y * 1.2))) + vec3<f32>(0.15, 0.052, 0.040) * sheen * 0.30;
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let w = now(); let t = u.res.w; let grand = exp(-w.since * 0.22) * w.loud; let hit = exp(-w.since * 1.4) * step(w.since, 6.0) * w.loud;
    // drawn in slowly, held on the build, and wide open when it comes
    let slow = vec2<f32>(noise(vec2<f32>(t * 0.10, 2.0)), noise(vec2<f32>(t * 0.09, 8.0))) - 0.5; var p = p0 * (1.0 - 0.075 * w.build + 0.05 * hit - 0.03 * sin(t * 0.05)) + slow * 0.030; p.y += LOOK;
    let tint = gel(floor(w.n / 64.0) * 0.33 + 0.1); let warm = GOLD * (0.42 + 0.50 * w.e * w.e + 0.28 * grand) * w.on * (1.0 - 0.75 * w.dark);
    // ---- behind them: a wooden wall, and the organ
    let z = 17.0; let q = p * z / LENS; var c = vec3<f32>(0.135, 0.090, 0.060) * (0.35 + 0.5 * fbm(q * vec2<f32>(5.0, 0.35)) + 0.35 * smoothstep(0.06, 0.12, abs(fract(q.x / 0.62) - 0.5)));
    let up = exp(-max(q.y - 1.2, 0.0) * 0.40); c *= warm * (0.35 + 0.75 * up) + tint * (0.04 + 0.42 * w.e) * exp(-abs(abs(q.x) - 5.6) * 0.7) * up * w.on;
    let ox = q.x / 0.40; let pipe = floor(ox); let px_ = (fract(ox) - 0.5) * 2.0; let far = abs(pipe + 0.5); if (far < 12.5) {
        let tower = 0.5 + 0.5 * cos(far * 0.92); let tall = 3.5 + 2.1 * tower - 0.06 * far; let foot = 1.95 - 0.35 * tower; let r = abs(px_) / 0.90; let v = band(clamp(far / 12.5, 0.0, 1.0) * 0.92) * w.on; let y = (q.y - foot) / (tall - foot + 0.35);
        if (r < 1.0 && y > 0.0 && y < 1.0) {
            let round_ = sqrt(1.0 - r * r); let shine = pow(max(cos((px_ + 0.42) * 2.6), 0.0), 7.0) + 0.45 * pow(max(cos((px_ - 0.62) * 3.2), 0.0), 9.0);
            c = vec3<f32>(0.34, 0.26, 0.16) * (warm * (0.10 + 0.28 * round_ + 0.9 * shine) + tint * 0.05 * round_); let lip = abs(y - 0.13 - 0.05 * tower); c *= 1.0 - 0.85 * smoothstep(0.020, 0.008, lip) * step(r, 0.62);
            // as far up as its band is loud, it glows
            let lit = smoothstep(v + 0.03, v - 0.05, y); c += mix(GOLD, tint, 0.35) * lit * (0.04 + 0.85 * v * v) * round_ * (0.35 + 0.65 * w.e) * (1.0 - 0.8 * w.dark);
        }
    }
    // the steps the choir stands on
    for (var k = 0; k < 2; k++) { let zk = 15.0 - 0.75 * f32(k); let y = p.y * zk / LENS - (STAGE_ + 1.95 - 0.42 * f32(k)); let x = p.x * zk / LENS; if (y < 0.0 && y > -1.9 && abs(x) < 4.6) { c = vec3<f32>(0.070, 0.046, 0.031) * (warm * 0.6 + 0.02) * (0.6 + 0.6 * noise(vec2<f32>(x * 3.0, y * 18.0))) + warm * 0.10 * smoothstep(0.035, 0.0, -y); } }
    // the boards
    if (p.y < STAGE_ * LENS / 17.0) { let zf = STAGE_ * LENS / p.y; if (zf < 17.0 && zf > 8.0) { let g = vec2<f32>(p.x * zf / LENS, zf); let plank = hash2(vec2<f32>(floor(g.x / 0.16), floor(g.y / 2.6 + hash2(vec2<f32>(floor(g.x / 0.16), 3.0)) * 4.0))); c = vec3<f32>(0.21, 0.135, 0.082) * (0.55 + 0.6 * plank) * (warm * 0.85 + 0.012) + warm * 0.10 * pow(noise(vec2<f32>(g.x * 0.8, g.y * 0.35 + 2.0)), 2.0); } }
    // ---- everybody
    let fan = 0.55 + 0.45 * w.loud;
    for (var i = 0; i < 38; i++) {
        let s = seat(i, w); let me = p * s.at.z / LENS - s.at.xy; if (abs(me.x) > 0.95 || me.y > 2.3 || me.y < -0.35) { continue; }
        let lod = max(log2(164.0 * s.at.z / (LENS * u.res.y * s.size)), 0.0); let mq = vec2<f32>(select(me.x, -me.x, s.flip), me.y) / s.size;
        // chairs and shoes throw a shadow on the boards
        if (i > 17) { let d = vec2<f32>(me.x / 0.42, (me.y + 0.02) / 0.07); c *= 1.0 - 0.55 * exp(-dot(d, d)); }
        let sway = 0.012 * sin(u.run.z * 1.7 + f32(i) * 0.7) * me.y; let m = whole(0, s.row, s.frame, mq - vec2<f32>(sway, 0.0), lod);
        let choir = i < 18; let spot = select(1.0, 0.0, choir) * (0.25 + 0.75 * w.loud) + select(0.0, 1.0, choir) * smoothstep(0.42, 0.80, w.e + 0.4 * grand) * 0.85; let lead = select(0.0, 1.0, i == 37);
        // from high behind them, and from the balconies on both sides; the sheet in front of each glows
        let sheet_ = select(0.0, 1.0, s.stand) * vec3<f32>(1.0, 0.80, 0.52) * 0.55 * exp(-dot(me - vec2<f32>(0.0, 1.05), me - vec2<f32>(0.0, 1.05)) * 5.0) * w.on;
        let l = m.r * (warm * 2.4 + tint * 0.8 * w.e * w.on) * (0.35 + 0.65 * max(spot, lead)) + (m.g + 0.85 * m.b) * (warm * 1.05 * max(spot, lead * 0.6) + sheet_ + GOLD * 0.02) + m.b * tint * 0.25 * w.e * w.on;
        c = c * (1.0 - m.a) + l;
        if (s.stand) {
            // a stand with its little lamp
            let g = me - vec2<f32>(select(0.30, -0.30, s.at.x < 0.0), 0.0); let desk = sd_rect(g - vec2<f32>(0.0, 0.98), vec2<f32>(0.20, 0.13), 0.01); if (desk < 0.0) { c = mix(c, vec3<f32>(0.010) + warm * 0.02, 0.92); } if (abs(g.x) < 0.012 && g.y < 0.86 && g.y > 0.0) { c *= 0.25; }
            let lp = g - vec2<f32>(0.0, 1.135); c += vec3<f32>(1.0, 0.76, 0.44) * w.on * (0.9 * smoothstep(0.010, 0.0, abs(lp.y)) * step(abs(lp.x), 0.08) + 0.10 * glow(length(lp), 0.10));
        }
    }
    // the podium he stands on
    { let g = p * 9.15 / LENS - vec2<f32>(0.0, STAGE_ + 0.12); let b = sd_rect(g, vec2<f32>(0.62, 0.12), 0.01); if (b < 0.0) { c = vec3<f32>(0.11, 0.065, 0.040) * (warm * 0.7 + 0.02) + warm * 0.12 * smoothstep(0.02, 0.0, abs(g.y - 0.11)); } }
    // light coming down through the dust
    var beams = 0.0; for (var k = 0; k < 6; k++) { let f = f32(k); let top = vec2<f32>(-0.75 + 0.30 * f, 0.85); let aim_ = vec2<f32>(-0.62 + 0.25 * f + 0.05 * sin(t * 0.13 + f * 2.0), -0.02); let ax = normalize(aim_ - top); let d = p - top; let along = dot(d, ax); let off = abs(d.x * ax.y - d.y * ax.x); beams += exp(-pow(off / (0.012 + 0.070 * along), 2.0)) * smoothstep(1.1, 0.1, along) * (0.6 + 0.4 * sin(f * 3.0 + t * 0.2)); }
    let dust = haze(vec2<f32>(p.x * 1.6 + 2.0, p.y * 1.9 - t * 0.02)); c += (GOLD * 0.75 + tint * 0.25) * beams * (0.010 + 0.085 * w.e * w.e + 0.16 * hit) * (0.45 + 0.9 * dust) * w.on * (1.0 - 0.8 * w.dark);
    // gold leaf comes down when everything has let go
    let since_ = w.since; if (since_ < 14.0 && w.loud > 0.1) {
        for (var k = 0; k < 3; k++) { let f = f32(k); let sc = 5.5 + 3.0 * f; let g = vec2<f32>(p.x + 0.03 * sin(t * 0.9 + p.y * 6.0 + f), p.y + since_ * (0.085 - 0.018 * f) - 0.95) * sc; let id = floor(g); let h = hash2(id + 31.0 * f); if (h > 0.34 || (id.y + 0.5) / sc > 0.75) { continue; }
            let o = fract(g) - 0.5 - 0.6 * (vec2<f32>(hash2(id + 4.0), hash2(id + 9.0)) - 0.5); let turn_ = t * (1.5 + 3.0 * h) + h * 60.0; let r = rot(turn_ * 0.4) * o; let e_ = length(r / vec2<f32>(0.075, 0.045 * abs(cos(turn_)) + 0.006)); let a = smoothstep(1.2, 0.8, e_); c = mix(c, GOLD * (0.25 + 1.6 * pow(abs(sin(turn_)), 6.0)) * (warm + 0.06), a * smoothstep(14.0, 8.0, since_) * smoothstep(0.0, 1.0, since_)); }
    }
    // ---- the frame of the stage: curtains drawn back, plaster and gold leaf
    let zq = p * 8.4 / LENS; let edge = 4.55 + 0.55 * pow(clamp((2.2 - zq.y) / 3.0, 0.0, 1.0), 2.0) + 0.05 * sin(zq.y * 1.7 + t * 0.3); let ax_ = abs(zq.x);
    if (ax_ > edge) { c = velvet(ax_ - edge, zq.y) * (warm * 1.4 + vec3<f32>(0.035, 0.026, 0.024)) + GOLD * 0.35 * smoothstep(0.05, 0.0, ax_ - edge) * step(0.4, fract(zq.y * 14.0)) * (warm + 0.03); }
    let head = 3.12 - 0.34 * abs(sin(zq.x * 0.95)) ; if (zq.y > head) { let d = zq.y - head; c = velvet(zq.x * 1.4 + 0.3, zq.y * 2.0) * (warm * 1.3 + 0.03) + GOLD * 0.5 * smoothstep(0.09, 0.0, d) * step(0.35, fract(zq.x * 11.0)) * (warm + 0.03); }
    let fq = p * 8.0 / LENS; let wall = max(abs(fq.x) - 6.0, fq.y - 4.05); if (wall > 0.0) { let rib = 0.5 + 0.5 * cos(wall * 26.0); let orn = smoothstep(0.35, 0.6, noise(fq * 7.0) * 0.6 + 0.4 * abs(sin(fq.x * 9.0) * sin(fq.y * 9.0))); c = vec3<f32>(0.42, 0.30, 0.15) * (0.18 + 0.5 * rib * step(wall, 0.32) + 0.45 * orn) * (warm * 0.32 + 0.010); }
    // ---- the backs of heads in front of you
    for (var i = 5; i >= 0; i--) {
        let fi = f32(i); let zi = 1.75 + 0.85 * fi; let g = p * zi / LENS; let gap = 0.62; let y = g.y + 0.30 + 0.045 * fi + 0.03 * f32(i == 0); let x = g.x / gap + 0.5 * f32(i % 2) + 0.23; let id = floor(x); let h = hash2(vec2<f32>(id, fi + 40.0)); let ox_ = (fract(x) - 0.5 - 0.14 * (h - 0.5)) * gap; let blur = 0.010 + 0.045 * smoothstep(4.5, 1.5, zi);
        // the seat, and whoever sits in it
        let seat_ = sd_rect(vec2<f32>((fract(x) - 0.5) * gap, y + 0.52), vec2<f32>(0.285, 0.24), 0.08); let long = step(0.5, h); let hd = length(vec2<f32>(ox_ / 0.092, (y - 0.02 - 0.05 * h) / 0.122)) - 1.0; let hair = length(vec2<f32>(ox_ / 0.125, (y + 0.10) / 0.19)) - 1.0; let sh = length(vec2<f32>(ox_ / 0.235, (y + 0.34) / 0.18)) - 1.0;
        let d = min(min(hd, sh) * 0.10, select(9.0, hair * 0.11, long > 0.5)); let here = step(0.10, hash2(vec2<f32>(id, fi + 71.0))); let a = max(smoothstep(blur, -blur, d) * here, smoothstep(blur, -blur, seat_)); let e2 = (d + 0.35 * blur) / (0.007 + 0.42 * blur); let rim_ = here * exp(-e2 * e2) * smoothstep(0.03, 0.12, y - 0.05 * h) * (0.012 / (0.012 + 0.35 * blur));
        c = mix(c, vec3<f32>(0.004) + vec3<f32>(0.10, 0.012, 0.012) * (warm * 0.18 + 0.004) * step(d, 9.0) * smoothstep(0.0, -0.05, seat_) * step(0.0, d) + warm * rim_ * 0.50, a);
    }
    c *= 1.0 + 0.05 * w.kick * w.loud; let v = length(p0 * vec2<f32>(0.55, 0.90)); c *= 1.10 - 0.80 * v * v; return max(c, vec3<f32>(0.0)) * (1.0 - 0.45 * w.dark) * 1.25;
}
