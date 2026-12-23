// The film is stored the way phones did it: blocks of 16 that point at where they were a picture ago, and what's left over
// as a few rough waves. That is where the look comes from, so it's really done, not painted on.
@group(1) @binding(0) var now: texture_2d<f32>;     // the phone's picture, or the waves on their way
@group(1) @binding(1) var old: texture_2d<f32>;     // the last picture as it was stored
@group(1) @binding(2) var moves: texture_2d<f32>;   // for each block: where from, and how much changed
fn at(t: texture_2d<f32>, p: vec2<i32>) -> vec3<f32> { return textureLoad(t, clamp(p, vec2<i32>(0), vec2<i32>(d.phone.xy) - 1), 0).rgb; }
fn guess(p: vec2<i32>) -> vec3<f32> { if (d.look.w > 0.5) { return vec3<f32>(0.5, 0.0, 0.0); } let m = textureLoad(moves, p / 16, 0); if (m.z > 0.085 || m.w > 0.5) { return vec3<f32>(0.5, 0.0, 0.0); } return textureSampleLevel(old, smp, (vec2<f32>(p) + 0.5 + m.xy) / d.phone.xy, 0.0).rgb; }
fn wave(k: i32, x: i32) -> f32 { return cos(PI * (f32(x) + 0.5) * f32(k) / 8.0) * select(0.5, 0.35355339, k == 0); }

/// Which of a few places in the last picture looks most like this block.
@fragment
fn find(i: FullOut) -> @location(0) vec4<f32> {
    let b = vec2<i32>(i.uv * d.phone.xy / 16.0) * 16; let s = d.cam.xyz - d.pan.xyz; let k = d.phone.y / (2.0 * d.cam.w); let pan = vec2<f32>(s.x * cos(d.cam.y), -s.y) * k; var best = vec4<f32>(0.0, 0.0, 1e9, 0.0); let mid = (vec2<f32>(b) + 8.0 - d.phone.xy * 0.5); let twist = vec2<f32>(-mid.y, mid.x) * s.z;
    var fresh = 0.0;
    for (var c = 0; c < 9; c++) {
        var m = round((pan + twist) * 2.0) * 0.5; if (c == 1) { m = vec2<f32>(0.0); } else if (c == 2) { m = round(d.was.xy * 2.0) * 0.5; } else if (c > 2) { m += vec2<f32>(f32((c - 3) % 3) - 1.0, f32((c - 3) / 3) * 2.0 - 1.0) * 1.5; }
        let lo = vec2<f32>(b) + m; let hi = lo + 16.0; let gone = max(max(-lo.x, hi.x - d.phone.x), max(-lo.y, hi.y - d.phone.y));
        // nothing to point at outside the last picture
        if (gone > 0.6) { if (c == 0) { fresh = 1.0; } continue; }
        var e = 0.0; for (var y = 1; y < 16; y += 3) { for (var x = 1; x < 16; x += 3) { let p = b + vec2<i32>(x, y); e += abs(at(now, p).x - textureSampleLevel(old, smp, (vec2<f32>(p) + 0.5 + m) / d.phone.xy, 0.0).x); } }
        e = e / 25.0 + select(0.0, 0.004, c > 0); if (e < best.z) { best = vec4<f32>(m, e, 0.0); }
    }
    return vec4<f32>(best.xyz, fresh);
}
@fragment
fn across(i: FullOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i.uv * d.phone.xy); let x0 = p.x / 8 * 8; let k = p.x % 8; let xc = p.x / 16 * 16; let kc = (p.x % 16) / 2; var o = vec3<f32>(0.0);
    for (var x = 0; x < 8; x++) { let a = vec2<i32>(x0 + x, p.y); let b = vec2<i32>(xc + x * 2, p.y); o += vec3<f32>((at(now, a).x - guess(a).x) * wave(k, x), (at(now, b).yz - guess(b).yz) * wave(kc, x)); }
    return vec4<f32>(o, 1.0);
}
fn rough(v: f32, step_: f32) -> f32 { return sign(v) * floor(abs(v) / step_ + 0.30) * step_; }
@fragment
fn down(i: FullOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i.uv * d.phone.xy); let y0 = p.y / 8 * 8; let k = p.y % 8; let yc = p.y / 16 * 16; let kc = (p.y % 16) / 2; var o = vec3<f32>(0.0);
    for (var y = 0; y < 8; y++) { o += vec3<f32>(at(now, vec2<i32>(p.x, y0 + y)).x * wave(k, y), at(now, vec2<i32>(p.x, yc + y * 2)).yz * wave(kc, y)); }
    // high waves cost more, busy blocks get less
    let f = f32(p.x % 8 + k); let fc = f32((p.x % 16) / 2 + kc); let busy = textureLoad(moves, p / 16, 0).z; let q = d.look.z * (0.60 + 0.70 * smoothstep(0.02, 0.12, busy)) * (1.0 - 0.45 * textureLoad(moves, p / 16, 0).w); let skip = select(1.0, 0.0, d.look.w < 0.5 && busy < 0.0125 && textureLoad(moves, p / 16, 0).w < 0.5);
    return vec4<f32>(rough(o.x, q * (0.55 + 0.21 * f)), rough(o.y, q * (0.62 + 0.25 * fc)), rough(o.z, q * (0.62 + 0.25 * fc)), 1.0) * skip;
}
@fragment
fn up(i: FullOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i.uv * d.phone.xy); let y0 = p.y / 8 * 8; let y = p.y % 8; let yc = p.y / 16 * 16; let c = (p.y % 16) / 2; var o = vec3<f32>(0.0);
    for (var k = 0; k < 8; k++) { o += vec3<f32>(at(now, vec2<i32>(p.x, y0 + k)).x * wave(k, y), at(now, vec2<i32>(p.x, yc + k * 2)).yz * wave(k, c)); } return vec4<f32>(o, 1.0);
}
@fragment
fn back(i: FullOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i.uv * d.phone.xy); let x0 = p.x / 8 * 8; let x = p.x % 8; let xc = p.x / 16 * 16; let c = (p.x % 16) / 2; var o = guess(p);
    for (var k = 0; k < 8; k++) { o += vec3<f32>(at(now, vec2<i32>(x0 + k, p.y)).x * wave(k, x), at(now, vec2<i32>(xc + k * 2, p.y)).yz * wave(k, c)); } return vec4<f32>(clamp(o.x, 0.0, 1.0), clamp(o.yz, vec2<f32>(-0.5), vec2<f32>(0.5)), 1.0);
}
