// Hardbass: a yard between grey blocks of flats, tracksuits, masks, and somebody's old camcorder. It's cut on the beat and
// everything moves in few pictures and very fast. The people are on one sheet (tools/crowd/nights.py): knees up, squatting,
// fists, kicks from down low, chopping hands.
@group(0) @binding(9) var mob: texture_2d_array<f32>;
const NECK: array<f32, 5> = array<f32, 5>(1.33, 0.86, 1.34, 0.98, 1.33);

fn box2(q: vec2<f32>, h: vec2<f32>) -> f32 { return sd_rect(q, h, 0.0); }
/// Beats, but only `many` pictures to each.
fn choppy(many: f32) -> f32 { return floor((u.show.y + u.rave.y) * many + 0.01) / many; }
/// Somebody of the crew: `q` in metres from between his feet. No picture runs into the next.
fn gop(row: i32, frame: f32, q: vec2<f32>, lod: f32) -> vec4<f32> {
    let uv = vec2<f32>(q.x / 1.559 + 0.5, 1.0 - (q.y + 0.02) / 2.145); if (uv.x < 0.01 || uv.x > 0.99 || uv.y < 0.0 || uv.y > 0.995) { return vec4<f32>(0.0); }
    let c = textureSampleLevel(mob, smp, vec2<f32>((floor(frame) % 8.0 + uv.x) / 8.0, (f32(row) + uv.y) / 8.0), 0, lod); return vec4<f32>(c.rgb * c.rgb, c.a);
}
fn suit(k: i32) -> vec3<f32> {
    let i = k % 5; if (i == 1) { return vec3<f32>(0.24, 0.42, 1.10); } if (i == 2) { return vec3<f32>(1.20, 0.22, 0.20); } if (i == 4) { return vec3<f32>(0.22, 0.95, 0.52); } return vec3<f32>(1.0);
}
/// Blocks of flats, one behind the other. `q` in metres, 0 on the ground.
fn flats(q0: vec2<f32>, far: f32) -> vec3<f32> {
    let t = u.res.w; var c = mix(vec3<f32>(0.46, 0.49, 0.54), vec3<f32>(0.62, 0.64, 0.66), clamp(q0.y / 26.0, 0.0, 1.0)) * (0.92 + 0.14 * fbm(q0 * 0.10 + vec2<f32>(t * 0.02, 0.0)));
    for (var k = 0; k < 2; k++) {
        let f = f32(k); let sc = mix(1.6, 1.0, f); var q = q0 * sc + vec2<f32>(9.0 * (1.0 - f) + 2.0, 0.0); let tall = select(27.0, 15.0, k == 1); let b = floor((q.x + 20.0) / 40.0); q.x = q.x - b * 40.0; if (q.y > tall + 0.5 || abs(q.x) > 18.6 || q.y < 0.0) { continue; }
        // panels, their seams filled with tar; windows, some with a light on, balconies somebody closed in by himself
        let g = vec2<f32>(q.x / 3.1, q.y / 2.8); let id = floor(g); let o = (fract(g) - 0.5) * vec2<f32>(3.1, 2.8); let h = hash2(id + f * 40.0 + b * 9.0); let grime = 0.75 + 0.4 * fbm(q * vec2<f32>(0.9, 0.25)); var w = mix(vec3<f32>(0.44, 0.43, 0.41), vec3<f32>(0.40, 0.42, 0.45), h) * grime;
        w = mix(w, vec3<f32>(0.10), 0.7 * smoothstep(0.05, 0.02, min(1.55 - abs(o.x), 1.4 - abs(o.y))));
        let bal = fract(id.x * 0.25) < 0.2; let win = box2(o - vec2<f32>(0.0, 0.10), vec2<f32>(select(0.72, 1.15, bal), 0.66));
        if (win < 0.0) { let lit = step(0.80, h); w = mix(vec3<f32>(0.07, 0.085, 0.10) + vec3<f32>(0.10, 0.11, 0.12) * smoothstep(0.4, -0.6, o.y + 0.4 * o.x), vec3<f32>(0.95, 0.72, 0.36) * (0.6 + 0.4 * hash2(id + 3.0)), lit); w = mix(w, vec3<f32>(0.62), smoothstep(0.05, 0.03, min(abs(o.x - 0.12), -win))); }
        if (bal && o.y < -0.40 && abs(o.x) < 1.35) { w = mix(vec3<f32>(0.30, 0.36, 0.42), vec3<f32>(0.44, 0.34, 0.26), hash2(id + 7.0)) * (0.7 + 0.3 * step(0.4, fract(o.x * 6.0))) * grime; }
        if (q.y > tall) { w = vec3<f32>(0.16); }
        c = mix(w, vec3<f32>(0.56, 0.59, 0.63), mix(0.48, 0.12, f));
    }
    // bare trees, wires
    for (var k = 0; k < 3; k++) { let f = f32(k); let x = q0.x - (-13.0 + 12.5 * f + 2.0 * sin(f * 5.0)); if (abs(x) < 3.5 && q0.y < 8.5 && q0.y > 0.0) { var a = smoothstep(0.03, 0.0, abs(x + 0.10 * sin(q0.y * 0.9)) - 0.13 * (1.0 - q0.y / 9.0)); for (var j = 0; j < 7; j++) { let y0 = 2.0 + 0.85 * f32(j); let s = select(-1.0, 1.0, j % 2 == 0); let u_ = x * s; if (u_ > 0.0) { let len = 2.6 - 0.25 * f32(j); a = max(a, step(u_, len) * smoothstep(0.03, 0.0, abs(q0.y - y0 - u_ * (0.75 + 0.3 * hash2(vec2<f32>(f, f32(j)))) - 0.10 * sin(u_ * 6.0 + f32(j))) - 0.045 * (1.0 - u_ / len))); } } c = mix(c, vec3<f32>(0.085, 0.075, 0.07), a); } }
    c = mix(c, vec3<f32>(0.08), 0.8 * smoothstep(0.035, 0.0, abs(q0.y - 10.4 - 0.010 * q0.x * q0.x)));
    // the frame they beat carpets on, a carpet on it, and a small square car
    let fr = min(max(abs(abs(q0.x + 6.5) - 1.6) - 0.045, q0.y - 2.1), max(abs(q0.y - 2.1) - 0.045, abs(q0.x + 6.5) - 1.6)); if (fr < 0.0) { c = vec3<f32>(0.10, 0.16, 0.24); }
    let cp = q0 - vec2<f32>(-6.5, 1.35); if (abs(cp.x) < 1.15 && abs(cp.y) < 0.75) { let r = max(abs(cp.x) / 1.15, abs(cp.y) / 0.75); let d = abs(fract(cp.x * 2.6) - 0.5) + abs(fract(cp.y * 2.6) - 0.5); c = mix(vec3<f32>(0.42, 0.03, 0.03), vec3<f32>(0.62, 0.50, 0.30), smoothstep(0.03, 0.0, abs(r - 0.82) - 0.03) + step(d, 0.22) * step(r, 0.74)) * (0.8 + 0.3 * noise(cp * 30.0)); }
    let car = q0 - vec2<f32>(6.8, 0.0); let hop = 0.05 * abs(sin(choppy(4.0) * PI)); let cq = car - vec2<f32>(0.0, hop); let bd = min(box2(cq - vec2<f32>(0.0, 0.72), vec2<f32>(2.02, 0.34)), max(abs(cq.x + 0.10) - mix(1.28, 0.86, clamp((cq.y - 1.0) / 0.5, 0.0, 1.0)), abs(cq.y - 1.22) - 0.26));
    if (bd < 0.0) { c = vec3<f32>(0.50, 0.44, 0.30) * (0.7 + 0.4 * smoothstep(0.3, 1.2, cq.y)); let gl = max(abs(cq.x + 0.10) - mix(1.16, 0.78, clamp((cq.y - 1.02) / 0.42, 0.0, 1.0)), abs(cq.y - 1.22) - 0.18); if (gl < 0.0 && abs(cq.x + 0.05) > 0.05) { c = vec3<f32>(0.09, 0.11, 0.13); } if (abs(cq.y - 0.66) < 0.02) { c *= 0.5; } if (length(cq - vec2<f32>(-1.92, 0.80)) < 0.13) { c = vec3<f32>(1.0, 0.94, 0.78); } }
    if (abs(abs(car.x) - 1.28) < 0.32 && length(vec2<f32>(abs(car.x) - 1.28, car.y - 0.31)) < 0.31) { c = mix(vec3<f32>(0.03), vec3<f32>(0.40), step(length(vec2<f32>(abs(car.x) - 1.28, car.y - 0.31)), 0.17)); }
    return c;
}
fn ground(q: vec2<f32>) -> vec3<f32> {
    let s = fbm(q * 0.55); let d = fbm(q * vec2<f32>(1.8, 2.4) + 4.0); let snow = smoothstep(0.40, 0.52, s + 0.2 * (d - 0.5));
    return mix(vec3<f32>(0.20, 0.19, 0.18) * (0.7 + 0.6 * noise(q * 9.0)), vec3<f32>(0.70, 0.74, 0.80) * (0.85 + 0.25 * d), snow);
}
/// One look through the camcorder: which shot, how close.
fn shot(p0: vec2<f32>, cut: f32, look: i32, e: f32, kick: f32) -> vec3<f32> {
    let t = floor(u.res.w * 11.0) / 11.0; let loud = smoothstep(0.35, 0.6, e); let since = u.cam.y;
    // a hand that never holds still, jerking on every kick
    let j = vec2<f32>(hash2(vec2<f32>(t * 11.0, 1.0)), hash2(vec2<f32>(t * 11.0, 2.0))) - 0.5; var p = rot(0.05 * sin(cut * 5.0) + 0.05 * j.x * loud) * p0; p = p * (1.0 - 0.09 * kick * loud) + j * (0.012 + 0.022 * loud) * (0.4 + kick);
    let eye = select(1.35, 0.45, look == 1); let near_ = select(select(5.6, 2.6, look == 1), 4.4, look == 3); let tip = select(0.05, 0.24, look == 1);
    let y = p.y + tip - 0.08; var c = vec3<f32>(0.0); let L = 1.05;
    if (y > 0.0) { let far = 24.0; c = flats(vec2<f32>(p.x * far / L + 7.0 * sin(cut * 3.7), y * far / L + eye * 0.2), far); } else { let z = eye * L / -y; c = mix(ground(vec2<f32>(p.x * z / L + cut * 3.0, z)), vec3<f32>(0.56, 0.59, 0.63), clamp(z / 60.0, 0.0, 0.8)); }
    // who's in it. All on the beat, faster than anybody can
    let b = choppy(4.0); let many = select(select(5, 1, look == 1), 7, look == 3); let quick = mix(0.5, 1.0, loud);
    for (var k = 0; k < many; k++) {
        let f = f32(k); var z = near_ + select(0.55 * f32((k * 2) % 3), 0.35 * f32((k * 3) % 4), look == 3); var x = (f - f32(many - 1) * 0.5) * select(1.18, 0.92, look == 3); var who = (k * 2 + i32(cut)) % 5; if (look == 1) { x = 0.15 * sin(cut * 9.0); }
        if (look == 2) { who = 1; x *= 1.1; } if (look == 0 && k == 2) { who = 3; z -= 0.7; }
        let flip = select(1.0, -1.0, fract((f + cut) * 0.5) > 0.25); let q = vec2<f32>((p.x * z / L - x) * flip, y * z / L + eye); let lod = clamp(log2(164.0 * z / (L * u.res.y)), 0.0, 4.0);
        // a shadow under everybody
        let sh = (p.x * z / L - x) / 0.42; let fy = (y * z / L + eye) / 0.10; if (abs(sh) < 1.6 && abs(fy) < 1.6) { c *= 1.0 - 0.55 * exp(-sh * sh * 1.6 - fy * fy * 1.6); }
        let late = select(0.0, 0.125 * f, look == 3); let m = gop(who, fract(b * quick + late + select(0.0, 0.5, who == 4)) * 8.0, q, lod); if (m.a < 0.02) { continue; }
        // a grey day from above, and the camera's little lamp
        var l = (m.g + m.b) * vec3<f32>(0.80, 0.84, 0.92) * 1.15 + m.r * vec3<f32>(0.55, 0.58, 0.62); l = mix(l, l * suit(k + i32(cut)), smoothstep(0.05, -0.05, q.y - NECK[who]) * smoothstep(0.06, 0.14, q.y)); c = c * (1.0 - m.a) + l * 1.25;
    }
    return c;
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let e = u.rave.x; let loud = smoothstep(0.35, 0.6, e); let n = floor(u.show.y + 0.5); let kick = u.beat.x * u.beat.w; let since = u.cam.y; let build = u.road.y; let t = floor(u.res.w * 11.0) / 11.0;
    // cut every two bars, and every bar when it goes off
    let cut = floor(n / select(8.0, 4.0, loud > 0.5)); let look = select(i32(floor(hash2(vec2<f32>(cut, 3.0)) * 3.999)), 3, since < 3.0); var p = p0;
    // the picture torn sideways where the tape is worn
    let line = floor(uv.y * 240.0); let worn = step(0.985 - 0.05 * loud * kick, hash2(vec2<f32>(line, floor(t * 11.0)))) + step(abs(uv.y - fract(t * 0.13)), 0.012); p.x += worn * (hash2(vec2<f32>(line, t)) - 0.5) * 0.09;
    // a kaleidoscope for a bar now and then: him, and him, and him
    let twin = loud > 0.5 && hash2(vec2<f32>(cut, 8.0)) > 0.66; if (twin) { p.x = abs(p.x) - 0.36; }
    // zoomed in for the build, thrown back on the drop
    p *= 1.0 - 0.30 * build + 0.25 * exp(-since * 3.0) * step(since, 3.0);
    let split = (0.0025 + 0.010 * kick * loud + 0.02 * exp(-since * 2.5) * step(since, 3.0)); var c = shot(p, cut, look, e, kick);
    // cheap colour: smeared to the side, a picture late, too much of it
    let old = before(uv + vec2<f32>(split * 1.6, 0.002)); let grey = dot(c, vec3<f32>(0.30, 0.55, 0.15)); c = mix(c, vec3<f32>(mix(c.r, old.r, 0.42), c.g, mix(c.b, before(uv - vec2<f32>(split, 0.0)).b, 0.42)), 0.75);
    c = mix(vec3<f32>(grey), c, 1.15 + 0.55 * loud); c = pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.25)) * 1.12;
    // trails of whoever moves, thicker when it's loud
    c = mix(c, max(c, old * 0.92), 0.28 + 0.30 * loud * u.beat.w);
    // the song's colours thrown over it, one a bar, and midnite's logo stamped on the drop
    let tint = pal(floor(n / 4.0) * 0.31 + 0.2); let hot = tint / max(max(tint.r, tint.g), max(tint.b, 0.05)); c = mix(c, hot * (0.12 + 1.05 * dot(c, vec3<f32>(0.33))), loud * select(0.10, 0.62, fract(floor(n / 4.0) * 0.5) > 0.25) * u.beat.w);
    let on = max(step(since, 1.6), step(14.0, n % 16.0) * loud) * step(0.5, fract((u.show.y + u.rave.y) * 2.0) + 0.35); if (on > 0.5) { let d = logo((p0 - vec2<f32>(0.0, 0.03)) / (0.30 + 0.05 * kick)); c = mix(c, vec3<f32>(0.02), smoothstep(-0.10, -0.08, d)); c = mix(c, mix(hot, vec3<f32>(1.0), 0.6) * 1.3, smoothstep(-0.01, 0.01, d)); }
    c += vec3<f32>(0.9, 0.95, 1.0) * u.rave.w * u.rave.w * 0.55; c *= 1.0 - 0.55 * u.show.x * loud;
    // lines, noise, soft corners
    c *= 0.90 + 0.14 * sin(uv.y * 240.0 * TAU); let g = hash2(floor(uv * vec2<f32>(420.0, 240.0)) + fract(t * 7.7) * 90.0); c += (g - 0.5) * (0.055 + 0.05 * worn); let v = length(p0 * vec2<f32>(0.62, 0.95)); c *= 1.08 - 0.75 * v * v;
    return max(c, vec3<f32>(0.0)) * (0.45 + 0.55 * u.beat.w) * (0.72 + 0.28 * loud);
}
