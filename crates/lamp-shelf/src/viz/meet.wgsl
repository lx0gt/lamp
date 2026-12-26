// Phonk: the top of a car park at night. People stand in a ring round one car, phones out; it idles, it burns its tyres
// while the song builds, and then it goes round and round (donut.rs). The car is drawn from forty sides
// (tools/crowd/muscle.py round), its paint in the song's colour. Everything is seen through somebody's phone.
const LENS: f32 = 0.98;
const EYE: f32 = 1.72;

fn ground_y(z: f32) -> f32 { return -EYE * LENS / z; }
/// The car with its nose at angle `a`, `q` in metres from the ground under its middle. `gloss`: what it reflects,
/// already lit; `paint`: how the paint is.
struct Car { gloss: vec3<f32>, paint: vec3<f32>, a: f32 };
fn view(n: f32, q: vec2<f32>, lod: f32) -> Car {
    let uv = vec2<f32>(q.x / 5.6 + 0.5, 0.5 - (q.y - 0.55) / 2.8); if (uv.x < 0.004 || uv.x > 0.996 || uv.y < 0.008 || uv.y > 0.992) { return Car(vec3<f32>(0.0), vec3<f32>(0.0), 0.0); }
    let k = rest(floor(n), 40.0); let cell = vec2<f32>(rest(k, 4.0), floor((k + 0.5) / 4.0)); let at = (cell + uv) * vec2<f32>(0.25, 0.0909091);
    let g = textureSampleLevel(mob, smp, at, 1, lod); let b = textureSampleLevel(mob, smp, at, 2, lod); return Car(g.rgb * g.rgb, b.rgb * b.rgb, g.a);
}
fn car(a: f32, q: vec2<f32>, lod: f32) -> Car {
    let n = a / TAU * 40.0; let f = smoothstep(0.2, 0.8, fract(n)); let x = view(floor(n), q, lod); let y = view(floor(n) + 1.0, q, lod); return Car(mix(x.gloss, y.gloss, f), mix(x.paint, y.paint, f), mix(x.a, y.a, f));
}
/// Towers across the water, windows lit here and there. `q`: across and up, in metres, far away.
fn city(q: vec2<f32>, tint: vec3<f32>, w: Now) -> vec3<f32> {
    var c = mix(vec3<f32>(0.10, 0.030, 0.13), vec3<f32>(0.010, 0.006, 0.030), clamp(q.y / 26.0, 0.0, 1.0)) * 0.8 + tint * 0.035 * exp(-max(q.y, 0.0) * 0.10); c += vec3<f32>(0.7, 0.7, 1.0) * step(0.9975, hash2(floor(q * 5.0))) * 0.3 * smoothstep(6.0, 20.0, q.y);
    for (var k = 0; k < 3; k++) {
        let f = f32(k); let sc = 1.0 + 0.45 * (2.0 - f); let x = q.x * sc + 37.0 * f; let wide = 5.2 + 1.5 * f; let id = floor(x / wide); let h = hash2(vec2<f32>(id, 9.0 + f)); let tall = (4.0 + 17.0 * h * h + 2.0 * f32(h > 0.8)) ; let ox = (fract(x / wide) - 0.5) * wide; let half_ = wide * (0.30 + 0.18 * hash2(vec2<f32>(id, 4.0))); let y = q.y * sc;
        if (abs(ox) < half_ && y < tall && y > -2.0) {
            var b = mix(vec3<f32>(0.030, 0.012, 0.045), vec3<f32>(0.010, 0.006, 0.018), f * 0.5); let g = vec2<f32>(ox / 0.42, y / 0.55); let i = floor(g); let o = abs(fract(g) - 0.5); let on = step(0.70, hash2(i + id * 7.0 + f * 3.0)); let hue = hash2(i.yx + id);
            b += mix(vec3<f32>(1.0, 0.70, 0.36), select(vec3<f32>(0.55, 0.75, 1.0), tint, hue > 0.8), step(0.6, hue)) * on * step(o.x, 0.30) * step(o.y, 0.26) * (0.12 + 0.25 * hue) * (0.7 + 0.5 * w.kick * step(0.9, hue));
            if (h > 0.72 && abs(abs(ox) - half_ + 0.10) < 0.07) { b += tint * (0.30 + 0.9 * band(clamp(y / tall, 0.0, 1.0)) * w.loud) * w.on; }
            if (h > 0.72) { b += vec3<f32>(1.0, 0.1, 0.08) * step(tall - 0.25, y) * step(abs(ox), 0.12) * step(0.5, fract(u.res.w * 0.6 + h)) * 2.0; }
            c = mix(b, vec3<f32>(0.075, 0.020, 0.10) + tint * 0.02, 0.30 * (2.0 - f) * 0.5);
        }
    }
    return c;
}
/// A pair of lamps `v` away from the middle of the screen's point: bright when they look at you.
fn lamps(d: vec2<f32>, r: f32, hot: f32) -> vec3<f32> { let l = length(d); return vec3<f32>(1.0, 0.95, 0.86) * hot * (2.6 * smoothstep(r, r * 0.4, l) + 0.40 * glow(l, r * 1.7) + 0.030 * glow(l, r * 12.0) + 0.16 * exp(-abs(d.y) / (r * 0.35)) * exp(-abs(d.x) / (r * 9.0))); }
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let w = now(); let t = u.res.w; let tint = gel(floor(w.n / 32.0) * 0.37 + 0.08); let tint2 = gel(floor(w.n / 32.0) * 0.37 + 0.50);
    let D = u.pit[0]; let H = u.pit[1]; let burn = H.z; let wild = clamp(abs(D.w) / 2.6, 0.0, 1.0); let hit = exp(-w.since * 1.8) * step(w.since, 5.0) * w.loud;
    // a phone held up: it follows the car, jumps on every kick, and is thrown about when it drops
    let hand = vec2<f32>(noise(vec2<f32>(t * 1.1, 1.0)), noise(vec2<f32>(t * 1.0, 7.0))) - 0.5; let j = (vec2<f32>(hash2(vec2<f32>(floor(t * 30.0), 3.0)), hash2(vec2<f32>(floor(t * 30.0), 9.0))) - 0.5) * (0.004 * w.kick * w.loud + 0.030 * hit);
    var p = rot(0.05 * hand.x + 0.025 * sin(w.b * PI * 0.25) * wild) * p0 * (1.0 - 0.14 * w.build - 0.040 * w.kick * w.loud + 0.07 * hit) + hand * 0.045 + j; p.x += D.x * LENS / D.y * 0.45; p.y -= 0.010 + 0.03 * w.build;
    let sky = p.y > ground_y(26.0) + 0.0; var c = vec3<f32>(0.0); let street = vec3<f32>(1.0, 0.62, 0.32) * 0.55 * w.on * (1.0 - 0.7 * w.dark); let head_on = (0.75 + 0.35 * w.kick) * w.on * (1.0 - 0.75 * w.dark);
    if (sky) { c = city(vec2<f32>(p.x, p.y + 0.055) * 60.0 / LENS * vec2<f32>(1.0, 1.0), tint, w) * (0.75 + 0.25 * w.on); }
    // ---- the ground: asphalt, wet in places, bays painted on it, black rings from the nights before
    let zg = EYE * LENS / max(-p.y, 1e-4); let g = vec2<f32>(p.x * zg / LENS, zg);
    if (!sky) {
        let rough = fbm(g * 3.1); let wet = smoothstep(0.48, 0.66, fbm(g * 0.42 + 3.0)); c = vec3<f32>(0.060, 0.056, 0.062) * (0.55 + 0.7 * rough) * (0.8 + 0.35 * noise(g * 26.0)) * (1.0 - 0.35 * wet);
        let bay = abs(fract(g.x / 2.7 + 0.5) - 0.5) * 2.7; let line_ = smoothstep(0.075, 0.045, bay) * step(10.6, g.y) * step(g.y, 15.5); c = mix(c, vec3<f32>(0.42, 0.40, 0.36), line_ * (0.35 + 0.4 * rough));
        var rub = 0.0; for (var k = 0; k < 5; k++) { let f = f32(k); let m = vec2<f32>(1.3 * sin(f * 2.4), 7.6 + 0.8 * cos(f * 3.7)); let r = length(g - m); let R = 2.55 + 0.28 * sin(f * 5.0); rub = max(rub, (smoothstep(0.13, 0.05, abs(r - R)) + smoothstep(0.13, 0.05, abs(r - R - 1.45)) * 0.7) * (0.5 + 0.5 * noise(vec2<f32>(atan2(g.y - m.y, g.x - m.x) * 3.0, f)))); } c *= 1.0 - 0.75 * clamp(rub, 0.0, 1.0);
        var l = street * (0.10 + 0.55 * exp(-pow((g.x + 7.5) / 5.0, 2.0) - pow((g.y - 11.0) / 6.0, 2.0)) + 0.55 * exp(-pow((g.x - 8.0) / 5.0, 2.0) - pow((g.y - 9.0) / 6.0, 2.0)));
        // its lamps sweep across, the light under it breathes with the bass
        let d = g - D.xy; let fwd = dot(d, H.xy); let off = dot(d, vec2<f32>(-H.y, H.x)); l += vec3<f32>(1.0, 0.93, 0.80) * head_on * 1.6 * smoothstep(2.0, 3.6, fwd) * exp(-(fwd - 2.0) * 0.22) * exp(-pow(off / (0.55 + 0.30 * fwd), 2.0));
        l += vec3<f32>(1.0, 0.05, 0.03) * 0.8 * smoothstep(-2.0, -2.8, fwd) * exp((fwd + 2.0) * 1.1) * exp(-off * off * 0.8) * w.on;
        let under = exp(-pow(fwd / 2.35, 4.0) - pow(off / 1.12, 4.0)); let spill = exp(-pow(fwd / 3.0, 2.0) - pow(off / 1.75, 2.0)); let neon_ = tint * (0.55 + 1.5 * w.kick * w.loud) * w.on * (1.0 - 0.5 * w.dark);
        c *= l * 2.2 + vec3<f32>(0.035, 0.022, 0.050); c += neon_ * (spill - 0.75 * under) * (0.14 + 0.18 * wet) * step(0.0, spill - 0.75 * under); c *= 1.0 - 0.55 * under;
        // what's behind lies in the puddles upside down
        c += city(vec2<f32>(p.x, 2.0 * ground_y(26.0) - p.y + 0.055) * 60.0 / LENS + vec2<f32>(0.6 * (rough - 0.5), 0.0), tint, w) * wet * 0.30 * smoothstep(5.0, 13.0, zg);
    }
    // ---- a lamp post on either side
    for (var k = 0; k < 2; k++) { let s = select(-1.0, 1.0, k == 1); let zi = select(13.5, 15.0, k == 1); let q = p * zi / LENS + vec2<f32>(-s * select(8.4, 7.6, k == 1), EYE); let post = min(sd_rect(q - vec2<f32>(0.0, 2.6), vec2<f32>(0.055, 2.6), 0.0), sd_rect(q - vec2<f32>(-s * 0.45, 5.2), vec2<f32>(0.5, 0.05), 0.02)); c = mix(c, vec3<f32>(0.012), smoothstep(0.02, -0.01, post)); let d = q - vec2<f32>(-s * 0.85, 5.10); let r = length(d); c += street * (2.2 * smoothstep(0.17, 0.06, length(d / vec2<f32>(1.8, 0.7))) + 0.30 * glow(r, 0.24) + 0.05 * glow(r, 1.8)) + street * 0.045 * exp(-pow(d.x / (0.12 - 0.42 * min(d.y, 0.0)), 2.0)) * step(d.y, 0.0) * exp(d.y * 0.25); }
    // ---- the others' cars behind the ring, lamps on, each with its own light under it
    for (var k = 0; k < 5; k++) {
        let f = f32(k); let zi = 14.6; let x = -8.2 + 4.05 * f + 0.4 * sin(f * 4.0); let q = p * zi / LENS + vec2<f32>(-x, EYE); if (abs(q.x) > 3.0 || q.y > 2.0 || q.y < -0.6) { continue; }
        let lod = max(log2(91.0 * zi / (LENS * u.res.y)), 0.0); let a = view(27.0 + floor(6.0 * hash2(vec2<f32>(f, 3.0))), q, lod); let own = gel(0.13 + 0.29 * f); c += own * 0.22 * w.on * exp(-pow(q.x / 1.5, 4.0)) * exp(-abs(q.y - 0.02) * 9.0) * (0.6 + 0.8 * w.kick * w.loud);
        c = c * (1.0 - a.a) + a.gloss.r * street * 1.4 + (a.gloss.g + a.gloss.b) * (street * 0.35 + tint * 0.10) + own * 0.20 * (a.paint.r * street * 1.6 + (a.paint.g + a.paint.b) * 0.12);
        let blink = select(1.0, step(0.5, fract(w.b + f * 0.25)), w.loud > 0.6 && hash2(vec2<f32>(f, 8.0)) > 0.55); for (var i = 0; i < 2; i++) { c += lamps(q - vec2<f32>(select(-0.62, 0.62, i == 1), 0.62), 0.085, 0.50 * w.on * blink * (1.0 - 0.6 * w.dark)); }
    }
    // ---- the far side of the ring: they face you, the car's lamps run over them
    let sweep = p.x; for (var i = 1; i >= 0; i--) {
        let fi = f32(i); let zi = 12.0 + 0.75 * fi; let x = p.x * zi / LENS; let y = p.y * zi / LENS + EYE; if (y > 2.4 || y < 0.0 || abs(x) > 9.5) { continue; } let gap = 0.66; let lod = max(log2(164.0 * zi / (LENS * u.res.y)), 0.0); let id0 = floor(x / gap + 20.0);
        let ray = normalize(vec2<f32>(x, zi) - D.xy); let seen = pow(max(dot(ray, H.xy), 0.0), 7.0) * head_on;
        for (var j = 0; j < 2; j++) { let id = id0 + f32(j); let h = hash2(vec2<f32>(id, other_(fi + 12.0))); let h2 = hash2(vec2<f32>(id, other_(fi + 41.0))); let cx = (id - 20.0 + (h - 0.5) * 0.5) * gap; if (h2 < 0.10) { continue; } let who = select(select(3.0, 7.0, h > 0.42), select(1.0, 5.0, h2 > 0.6), h > 0.72); let flip = select(1.0, -1.0, h2 > 0.5); let hop = 0.10 * w.stomp * w.loud * hit * abs(sin((w.b + h) * PI));
            let m = whole(3, who, step_(select(2.0, 1.0, w.loud > 0.5), h), vec2<f32>((x - cx) * flip, y - hop) / (0.97 + 0.08 * h2), lod); if (m.a < 0.01) { continue; }
            var l = m.r * (street * 0.9 + tint * 0.5 * w.loud * w.on + vec3<f32>(0.8, 0.85, 1.0) * 0.25 * w.on) + (m.g + m.b) * (vec3<f32>(1.0, 0.94, 0.84) * seen * 1.7 + street * 0.13 + tint * 0.10 * w.kick * w.loud); c = c * (1.0 - m.a) + l;
            if (who == 7.0) { let lp = vec2<f32>((x - cx) * flip, y - hop - 1.66); c = mix(c, vec3<f32>(0.010), smoothstep(0.012, -0.004, sd_rect(lp, vec2<f32>(0.075, 0.036), 0.008))); let fl = lp - vec2<f32>(0.055, 0.016); c += vec3<f32>(0.95, 0.97, 1.0) * w.on * 0.9 * (smoothstep(0.020, 0.006, length(fl)) * 1.6 + 0.16 * glow(length(fl), 0.05)); } }
    }
    // ---- smoke behind the car, the car, smoke in front of it
    var back_ = 0.0; var front_ = 0.0; let many = i32(u.pit[2].x); let n1 = fbm(p * 5.0 + vec2<f32>(-t * 0.25, -t * 0.35)); let n2 = fbm(p * 12.0 + vec2<f32>(n1 * 2.0 - t * 0.30, n1 * 1.5 - t * 0.55));
    var lit_s = 0.0; for (var k = 0; k < many; k++) {
        let f = u.pit[3 + k]; let age = f.z; let zi = max(f.y, 2.2); let size = 0.38 + 0.80 * pow(age, 0.75); let m = p * zi / LENS - vec2<f32>(f.x, 0.34 + 0.50 * age - EYE + 0.02); let r = length(m * vec2<f32>(0.85, 1.05)) / size; if (r > 1.6) { continue; }
        let d = f.w * exp(-r * r * 2.2) * pow(1.0 - age / u.pit[2].y, 1.4) * smoothstep(0.0, 0.12, age) * (0.25 + 1.5 * n1 * (0.45 + n2)); let v = normalize(f.xy - D.xy + vec2<f32>(1e-4)); lit_s += d * (pow(max(dot(v, H.xy), 0.0), 3.0) * head_on * 1.2 + max(-dot(v, H.xy), 0.0) * 0.12);
        if (f.y > D.y) { back_ += d; } else { front_ += d; }
    }
    let smoke_ = street * 0.36 + mix(vec3<f32>(dot(tint, vec3<f32>(0.4))), tint, 0.55) * (0.20 + 0.26 * w.kick) * w.on * w.loud + tint2 * 0.05 + vec3<f32>(0.13, 0.12, 0.14) + vec3<f32>(1.0, 0.94, 0.84) * lit_s * 0.30; c = mix(c, smoke_ * (0.55 + 0.75 * n2), 1.0 - exp(-back_ * 1.15));
    { let zi = D.y; let q = p * zi / LENS + vec2<f32>(-D.x, EYE - 0.03 * burn * noise(vec2<f32>(t * 24.0, 1.0)) * 0.5); let lod = max(log2(91.0 * zi / (LENS * u.res.y)), 0.0);
      if (abs(q.x) < 3.0 && q.y < 2.2 && q.y > -0.9) {
        // three moments of its turn, or it would look like it's standing still
        let step_a = D.w * 0.012; var g_ = vec3<f32>(0.0); var b_ = vec3<f32>(0.0); var a_ = 0.0; let lean = 0.045 * clamp(D.w / 2.5, -1.0, 1.0) * smoothstep(0.4, 1.3, q.y); for (var k = 0; k < 3; k++) { let m = car(D.z + step_a * (f32(k) - 1.0) + TAU, vec2<f32>(q.x + lean, q.y), lod); g_ += m.gloss / 3.0; b_ += m.paint / 3.0; a_ += m.a / 3.0; }
        let top = street * 1.5 + tint * 0.35 * w.loud * w.on + vec3<f32>(0.05); let l1 = street * 0.55 + tint * 0.40 * w.on; let l2 = street * 0.35 + tint2 * 0.45 * w.on; let paint = mix(pal(0.30), tint, 0.5) * 0.22; let rise = tint * 0.35 * (0.4 + w.kick) * smoothstep(0.55, 0.12, q.y) * w.on;
        c = c * (1.0 - a_) + (g_.r * top + g_.g * l1 + g_.b * l2) * 1.25 + paint * (b_.r * top + b_.g * l1 + b_.b * l2) * 1.7 + rise * a_ * 0.35;
      }
      // its lamps, front and back, where they are right now
      let side = vec2<f32>(-H.y, H.x); for (var i = 0; i < 2; i++) { let s = select(-0.60, 0.60, i == 1); let f3 = D.xy + H.xy * 2.24 + side * s; let r3 = D.xy - H.xy * 2.30 + side * s; let toward = -dot(H.xy, normalize(f3)); 
          if (toward > -0.1) { c += lamps((p - vec2<f32>(f3.x, 0.63 - EYE) * LENS / f3.y) * f3.y / LENS, 0.075, head_on * (0.10 + 2.6 * pow(max(toward, 0.0), 10.0))); } else { let d = (p - vec2<f32>(r3.x, 0.68 - EYE) * LENS / r3.y) * r3.y / LENS; c += vec3<f32>(1.0, 0.06, 0.03) * w.on * (1.4 * smoothstep(0.13, 0.05, length(d * vec2<f32>(0.6, 1.8))) + 0.35 * glow(length(d), 0.13)) * smoothstep(0.1, 0.5, -toward); } }
      // it spits fire when it drops
      let fl = exp(-H.w * 3.2) * step(H.w, 1.5) * (0.6 + 0.4 * step(0.4, fract(t * 11.0))); if (fl > 0.02) { let e3 = D.xy - H.xy * 2.55; let d = (p - vec2<f32>(e3.x, 0.30 - EYE) * LENS / e3.y) * e3.y / LENS; let r = length(d * vec2<f32>(1.0, 1.4)); c += (vec3<f32>(0.35, 0.55, 1.0) * glow(r, 0.09) + vec3<f32>(1.0, 0.50, 0.12) * (0.9 * glow(r, 0.20) + 0.12 * glow(r, 0.9)) * (0.6 + 0.8 * n2)) * fl * 1.5; } }
    c = mix(c, smoke_ * (0.60 + 0.80 * n2), 1.0 - exp(-front_ * 0.62));
    // ---- the ones next to you, arms up, their screens lit
    for (var i = 3; i >= 0; i--) {
        let fi = f32(i); let zi = 1.75 + 0.62 * fi; let x = p.x * zi / LENS; let y = p.y * zi / LENS + EYE; if (y > 2.4 || y < 0.0) { continue; } let gap = 0.62; let lod = max(log2(226.0 * zi / (LENS * u.res.y)) + 2.0 * smoothstep(3.4, 1.7, zi), 0.0); let id0 = round(x / gap + 0.31 * fi);
        for (var j = 0; j < 3; j++) { let id = id0 + select(0.0, select(-1.0, 1.0, j == 1), j > 0); let h = hash2(vec2<f32>(id, other_(fi + 5.0))); let h2 = hash2(vec2<f32>(id, other_(fi + 27.0))); let cx = (id - 0.31 * fi + (h - 0.5) * 0.22) * gap; if (abs(cx) < 0.92 + 0.46 * fi || h < 0.12) { continue; }
            // (from the waist up they stand a little lower than life, so the car shows between them)
            let who = floor(h2 * 5.99); let m = upper(0, who, step_(1.0, h * 0.2), vec2<f32>((x - cx) * select(1.0, -1.0, h2 > 0.5), y + 0.16 + 0.05 * w.kick * w.loud), lod); if (m.a < 0.01) { continue; }
            let toward = pow(max(dot(normalize(vec2<f32>(cx, zi) - D.xy), H.xy), 0.0), 9.0) * head_on; let l = pow(m.r, 1.2) * (street * 0.55 + tint * (0.35 + 0.6 * w.kick) * w.loud * w.on + vec3<f32>(1.0, 0.94, 0.84) * toward * 1.5 + smoke_ * 0.35 * burn) + (m.g + m.b) * (street * 0.10 + tint2 * 0.05); c = c * (1.0 - m.a) + l; }
    }
    // smoke drifts into the lens after a while
    c = mix(c, smoke_ * (0.5 + 0.8 * n1), 0.30 * smoothstep(1.2, 5.0, front_ + back_) * wild);
    // ---- the picture: contrast up, colours a hair apart on the kick, the last moment still showing
    let split = 0.0015 + 0.0060 * w.kick * w.loud + 0.016 * hit; let o1 = before(uv + vec2<f32>(split, 0.0)); let o2 = before(uv - vec2<f32>(split, 0.0)); c = vec3<f32>(mix(c.r, max(c.r, o1.r * 0.94), 0.30 * w.loud + 0.08), c.g, mix(c.b, max(c.b, o2.b * 0.94), 0.30 * w.loud + 0.08));
    let grey = dot(c, vec3<f32>(0.30, 0.55, 0.15)); c = mix(c, mix(vec3<f32>(0.42, 0.10, 0.62), tint, 0.4) * grey * 1.7, 0.22); c += tint * w.flash * w.flash * 0.20;
    let v = length(p0 * vec2<f32>(0.58, 0.92)); c *= 1.12 - 0.95 * v * v; let grain = hash2(uv * u.res.xy + fract(t) * 71.0) - 0.5; c += grain * 0.016 * (0.5 + grey); return max(c, vec3<f32>(0.0)) * (1.0 - 0.5 * w.dark) * 1.30;
}
