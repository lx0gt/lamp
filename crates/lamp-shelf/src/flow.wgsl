// Covers floating in the lamp's light.
struct Cover {
    pos: vec4<f32>,    // centre x, y, z; size
    look: vec4<f32>,   // yaw, opacity, brightness, picture
    kind: vec4<f32>,   // 0 cover, 1 vinyl, 2 polaroid, 3 CD case, 4 cassette, 5 television; spin; roll; corner
};
struct U {
    res: vec4<f32>,    // width, height, units per pixel, covers
    accent: vec4<f32>, // colour, beat
    extra: vec4<f32>,  // reflection, ring opacity, playing, time
    more: vec4<f32>,   // how far through the song; 1 when the names are written on the pictures
    c: array<Cover, 12>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d_array<f32>;
@group(0) @binding(2) var smp: sampler;

const EYE: f32 = 4.2;

fn over(dst: vec4<f32>, c: vec3<f32>, a: f32) -> vec4<f32> {
    return vec4<f32>(c * a + dst.rgb * (1.0 - a), a + dst.a * (1.0 - a));   // premultiplied
}

fn on(d: f32, aa: f32) -> f32 { return smoothstep(aa, -aa, d); }

/// A cassette, `l` from its middle. The cover is its label.
fn tape(l: vec2<f32>, aa: f32, layer: i32, spin: f32, yaw: f32) -> vec3<f32> {
    let grain = hash2(floor(l * 340.0)) - 0.5;
    var col = vec3<f32>(0.052, 0.050, 0.054) + 0.010 * grain;
    // the shell's edge, and the thicker part the heads reach into
    let body = sd_rect(l, vec2<f32>(0.5, 0.318), 0.03);
    col += vec3<f32>(0.16) * smoothstep(0.012, 0.0, abs(body + 0.008)) * (0.35 + 0.65 * smoothstep(-0.3, 0.32, l.y));
    let slope = abs(l.x) - 0.365 + (l.y + 0.318) * 0.22;
    let thick = max(slope, l.y + 0.205);
    col += vec3<f32>(0.022) * on(thick, aa) + vec3<f32>(0.13) * smoothstep(0.006, 0.0, abs(thick)) * step(l.y, -0.19);
    // holes in it
    let ax = abs(l.x);
    var hole = length(vec2<f32>(ax - 0.215, l.y + 0.268)) - 0.017;
    hole = min(hole, sd_rect(vec2<f32>(ax - 0.095, l.y + 0.272), vec2<f32>(0.014, 0.014), 0.003));
    col = mix(col, vec3<f32>(0.004), on(hole, aa));
    // screws
    for (var i = 0; i < 5; i++) {
        var c = vec2<f32>(0.462 * f32(select(-1, 1, i % 2 == 0)), 0.280 * f32(select(-1, 1, i < 2)));
        if (i == 4) { c = vec2<f32>(0.0, -0.243); }
        let q = l - c; let r = length(q) - 0.013;
        let slot = min(abs(q.x + q.y * 0.3), abs(q.y - q.x * 0.3)) - 0.0022;
        col = mix(col, vec3<f32>(0.30, 0.29, 0.28) * (0.75 + 12.0 * q.y), on(r, aa));
        col = mix(col, vec3<f32>(0.02), on(max(slot, r + 0.003), aa));
    }
    // the label: the cover, printed on paper
    let lq = l - vec2<f32>(0.0, 0.050);
    let lab = sd_rect(lq, vec2<f32>(0.440, 0.222), 0.018);
    let uv = vec2<f32>(lq.x, -lq.y) / 0.88 + vec2<f32>(0.5, 0.42);
    var pic = textureSampleLevel(tex, smp, uv, layer, clamp(log2(aa * 800.0), 0.0, 4.0)).rgb;
    pic = pic * 0.90 + 0.025 + 0.025 * grain;
    // a strip along the top to write on
    let strip = sd_rect(lq - vec2<f32>(0.0, 0.180), vec2<f32>(0.440, 0.042), 0.0);
    let paper = vec3<f32>(0.90, 0.875, 0.82) + 0.03 * grain - 0.16 * smoothstep(0.0022, 0.0006, abs(lq.y - 0.160)) * step(ax, 0.40);
    // its name, by hand, from the lower end of the picture, which the label doesn't show
    let say = vec2<f32>(lq.x / 0.88 + 0.5, 0.90625 + 0.09375 * clamp((0.222 - lq.y) / 0.0825, 0.02, 0.98));
    let pen = 1.0 - textureSampleLevel(tex, smp, say, layer, clamp(log2(aa * 800.0), 0.0, 2.0)).rgb;
    pic = mix(pic, mix(paper, vec3<f32>(0.075, 0.085, 0.20), clamp(pen.g, 0.0, 1.0) * step(0.5, u.more.y)), on(strip, aa));
    col = mix(col, pic, on(lab, aa));
    col *= 1.0 - 0.35 * smoothstep(0.006, 0.0, abs(lab - 0.002));
    // the two wheels, and the window between them
    let mid = l - vec2<f32>(0.0, 0.010);
    let frame = sd_rect(mid, vec2<f32>(0.290, 0.082), 0.082);
    col = mix(col, vec3<f32>(0.040, 0.038, 0.042) + 0.008 * grain, on(frame, aa));
    col += vec3<f32>(0.14) * smoothstep(0.005, 0.0, abs(frame + 0.003)) * smoothstep(0.09, -0.09, mid.y);
    let win = sd_rect(mid, vec2<f32>(0.112, 0.050), 0.010);
    if (win < aa) {
        // the tape itself, wound on one side, then on the other
        let p = u.more.x; let full = 0.0400; let none = 0.0042;
        let r1 = sqrt(mix(full, none, p)); let r2 = sqrt(mix(none, full, p));
        let a = length(mid - vec2<f32>(-0.195, 0.0)); let b = length(mid - vec2<f32>(0.195, 0.0));
        let wound = min(a - r1, b - r2);
        var inside = vec3<f32>(0.150, 0.140, 0.135);
        let turns = 0.5 + 0.5 * sin(min(a, b) * 900.0);
        inside = mix(inside, vec3<f32>(0.075, 0.042, 0.028) * (0.8 + 0.5 * turns), on(wound, aa));
        inside *= 1.0 - 0.6 * exp(-max(wound, 0.0) * 60.0) * step(0.0, wound);
        inside += vec3<f32>(0.10) * on(abs(mid.x + mid.y * 0.6 + yaw * 0.3) - 0.018, 0.02);
        for (var i = -2; i <= 2; i++) { inside = mix(inside, vec3<f32>(0.85), on(sd_rect(mid - vec2<f32>(f32(i) * 0.036, -0.041), vec2<f32>(0.0010, 0.0055), 0.0), aa) * 0.7); }
        col = mix(col, inside, on(win, aa));
        col *= 1.0 - 0.5 * smoothstep(0.004, 0.0, abs(win));
    }
    let hx = vec2<f32>(ax - 0.195, mid.y); let hr = length(hx);
    let p2 = u.more.x; let quick = select(mix(0.75, 1.9, p2), mix(1.9, 0.75, p2), l.x > 0.0);
    let ang = atan2(mid.y, mid.x - 0.195 * sign(l.x)) + spin * quick;
    var hub = vec3<f32>(0.86, 0.84, 0.80) * (0.72 + 2.6 * mid.y + 0.2);
    let tooth = max(abs(fract(ang / 1.0472) - 0.5) * 1.0472 * hr - 0.0065, 0.034 - hr);
    let bore = min(max(hr - 0.041, -tooth), 1.0);
    hub = mix(hub, vec3<f32>(0.006), on(bore, aa));
    col = mix(col, vec3<f32>(0.01), on(hr - 0.062, aa));
    col = mix(col, hub, on(hr - 0.056, aa));
    return col;
}

/// A little television, `l` from its middle, with the cover on.
fn tv(l: vec2<f32>, aa: f32, layer: i32, yaw: f32, here: f32) -> vec3<f32> {
    let grain = hash2(floor(l * 300.0)) - 0.5;
    let t = u.extra.w; let beat = u.accent.w * here;
    var col = mix(vec3<f32>(0.060, 0.060, 0.064), vec3<f32>(0.105, 0.105, 0.110), smoothstep(-0.55, 0.5, l.y)) + 0.012 * grain;
    let body = sd_rect(l, vec2<f32>(0.56, 0.52), 0.05);
    col += vec3<f32>(0.22) * smoothstep(0.012, 0.0, abs(body + 0.007)) * smoothstep(-0.4, 0.5, l.y);
    // what's round the tube slopes in
    let sq = l - vec2<f32>(0.0, 0.055);
    let rim = sd_rect(sq, vec2<f32>(0.500, 0.428), 0.05);
    let glass = sd_rect(sq, vec2<f32>(0.462 - 0.10 * sq.y * sq.y, 0.392 - 0.08 * sq.x * sq.x), 0.045);
    // it lights its own frame
    let near = textureSampleLevel(tex, smp, clamp(vec2<f32>(sq.x, -sq.y) / 0.86 + vec2<f32>(0.5), vec2<f32>(0.04), vec2<f32>(0.96)), layer, 5.0).rgb;
    let lip = on(rim, aa);
    let side = clamp((abs(sq.x) / 0.50 - abs(sq.y) / 0.428) * 9.0, -1.0, 1.0);
    let shade = select(0.050, 0.020, sq.y > 0.0) * (0.5 - 0.5 * side) + 0.030 * (0.5 + 0.5 * side);
    col = mix(col, vec3<f32>(shade) + near * 0.16 * exp(-max(glass, 0.0) * 42.0), lip);
    if (glass < aa) {
        // the tube bulges
        var c = sq / vec2<f32>(0.450, 0.380);
        c *= 1.0 + 0.045 * dot(c, c);
        let line = floor((c.y * 0.5 + 0.5) * 150.0);
        // it isn't tuned in until it's its turn, and a beat pulls at it
        let away = 1.0 - here;
        let torn = (hash2(vec2<f32>(line, floor(t * 24.0))) - 0.5) * (0.10 * away * away + 0.012 * beat) + 0.05 * beat * exp(-pow((fract(t * 0.37) * 2.6 - 1.3 - c.y) * 9.0, 2.0));
        let q = vec2<f32>(c.x + torn, -c.y);
        let uv = q * vec2<f32>(0.5, 0.44) + vec2<f32>(0.5);
        let lod = clamp(log2(aa * 800.0), 0.6, 4.0);
        let sp = 0.0022 + 0.010 * beat + 0.006 * away;
        var pic = vec3<f32>(textureSampleLevel(tex, smp, uv + vec2<f32>(sp, 0.0), layer, lod).r, textureSampleLevel(tex, smp, uv, layer, lod).g, textureSampleLevel(tex, smp, uv - vec2<f32>(sp, 0.0), layer, lod).b);
        pic = pow(pic, vec3<f32>(1.12)) * 1.18 + near * 0.10;
        // lines, and a slow bar of light rolling down
        let sharp = smoothstep(0.0024, 0.0011, aa);
        pic *= 1.0 - 0.34 * sharp * (0.5 + 0.5 * cos((c.y * 0.5 + 0.5) * 150.0 * 6.28318));
        let stripe = fract((sq.x * 420.0) / 3.0) * 3.0;
        pic *= mix(vec3<f32>(1.0), vec3<f32>(select(0.78, 1.14, stripe < 1.0), select(0.78, 1.14, stripe >= 1.0 && stripe < 2.0), select(0.78, 1.14, stripe >= 2.0)), sharp * 0.75);
        pic *= 1.0 + 0.06 * exp(-pow((fract(t * 0.09) * 3.0 - 1.5 + c.y) * 3.0, 2.0));
        pic += vec3<f32>(hash2(vec2<f32>(floor(sq.x * 260.0), line) + floor(t * 30.0)) - 0.4) * (0.05 + 0.55 * away * away);
        pic *= 1.0 - 0.42 * smoothstep(0.55, 1.5, length(c));
        pic *= smoothstep(1.03, 0.99, max(abs(c.x), abs(c.y)));
        // the room on the glass
        let w = vec2<f32>(sq.x + yaw * 0.5 + 0.20, sq.y - 0.21); let pane = sd_rect(vec2<f32>(w.x + w.y * 0.16, w.y), vec2<f32>(0.115, 0.080), 0.02);
        pic += vec3<f32>(0.060, 0.062, 0.070) * smoothstep(0.03, -0.03, pane) + vec3<f32>(0.035) * smoothstep(-0.2, 0.42, sq.y);
        col = mix(col, max(pic, vec3<f32>(0.012)), on(glass, aa));
    }
    // knobs, a slot of buttons, and a lamp that says it's on
    let bq = l - vec2<f32>(0.0, -0.450);
    for (var i = 0; i < 4; i++) {
        let q = bq - vec2<f32>(0.255 + f32(i) * 0.068, 0.0); let r = length(q);
        col = mix(col, vec3<f32>(0.018), on(r - 0.026, aa));
        col = mix(col, vec3<f32>(0.115) + vec3<f32>(2.2) * q.y, on(r - 0.022, aa));
        let turn = 0.6 + f32(i) * 1.7; let dir = vec2<f32>(sin(turn), cos(turn));
        col = mix(col, vec3<f32>(0.62), on(max(abs(q.x * dir.y - q.y * dir.x) - 0.0022, max(r - 0.019, 0.007 - dot(q, dir))), aa));
    }
    let keys = sd_rect(vec2<f32>(fract((bq.x + 0.30) / 0.052) * 0.052 - 0.026, bq.y), vec2<f32>(0.020, 0.0095), 0.003);
    if (bq.x > -0.300 && bq.x < 0.012) { col = mix(col, vec3<f32>(0.13) + vec3<f32>(3.0) * bq.y, on(keys, aa)); }
    let led = length(bq - vec2<f32>(-0.405, 0.0));
    col = mix(col, vec3<f32>(1.0, 0.16, 0.08), on(led - 0.0085, aa)); col += vec3<f32>(0.9, 0.10, 0.04) * exp(-led * 55.0) * 0.5;
    return col;
}

fn lump(p: vec2<f32>) -> f32 {
    let i = floor(p); let f = p - i; let w = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), w.x), mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), w.x), w.y);
}
/// The room a CD's case mirrors, along `r`: a tall window in the evening with a bar across it, a lamp on the other side,
/// a pale ceiling. `soft`: how blurred.
fn mirrored(r: vec3<f32>, soft: f32) -> vec3<f32> {
    var p = r.xy / max(r.z, 0.2);
    // (a room with a few of each, so there's always something to mirror)
    p.x = p.x - 0.265; p.x = p.x - 0.80 * round(p.x / 0.80);
    let w = p - vec2<f32>(0.0, 0.118);
    let leaf = vec2<f32>(abs(w.x + 0.03 * w.y) - 0.072, w.y);
    let pane = on(sd_rect(vec2<f32>(leaf.x, abs(leaf.y + 0.02) - 0.088), vec2<f32>(0.064, 0.080), 0.004), soft);
    let sky = mix(vec3<f32>(0.62, 0.70, 0.88), vec3<f32>(1.0, 0.95, 0.90), smoothstep(-0.16, 0.16, w.y));
    let bulb = length((vec2<f32>(abs(p.x), p.y) - vec2<f32>(0.37, 0.05)) * vec2<f32>(1.0, 0.8));
    return sky * pane * (0.72 + 1.4 * w.y) + vec3<f32>(1.0, 0.72, 0.42) * (0.85 * exp(-bulb * bulb * 160.0) + 0.16 * exp(-bulb * bulb * 14.0)) + vec3<f32>(0.10, 0.10, 0.115) * smoothstep(-0.25, 0.75, p.y);
}
/// A CD in its case, `l` from the middle of the booklet: clear plastic over paper, mirroring the room twice (its front
/// and its back), never quite flat, with the hair-thin scratches a case gets from being used.
fn jewel(l: vec2<f32>, pic: vec3<f32>, aa: f32, d: f32, rd: vec3<f32>, nrm: vec3<f32>, right: vec3<f32>, yaw: f32) -> vec3<f32> {
    let di = sd_rect(l, vec2<f32>(0.5), 0.004);
    let ribs = 0.5 + 0.5 * sin(l.y * 210.0);
    var tray = vec3<f32>(0.022, 0.021, 0.023) + vec3<f32>(0.045) * ribs * smoothstep(-0.548, -0.556, l.x) * smoothstep(-0.612, -0.604, l.x);
    tray += vec3<f32>(0.10) * smoothstep(0.003, 0.0, abs(l.x + 0.535)) + vec3<f32>(0.05) * smoothstep(0.003, 0.0, abs(l.x + 0.508));
    // the booklet lies a little under the plastic: the lid's edge shades it
    let under = pic * (0.93 - 0.30 * exp(-max(-di, 0.0) * 60.0) - 0.10 * smoothstep(0.38, 0.5, l.y));
    var col = mix(tray, under, on(di, aa));
    let tab = sd_rect(vec2<f32>(l.x - 0.485, abs(l.y) - 0.27), vec2<f32>(0.018, 0.045), 0.016);
    col = mix(col, col * 0.82 + vec3<f32>(0.035), on(tab, aa));
    col += vec3<f32>(0.20) * smoothstep(0.0035, 0.0, abs(tab)) * smoothstep(0.02, -0.02, l.y - sign(l.y) * 0.27 - 0.02);

    let up = vec3<f32>(0.0, 1.0, 0.0);
    let eye = normalize(rd);
    // pressed plastic bows a little, and ripples
    let wave = vec2<f32>(lump(l * 3.1 + 4.0) - 0.5, lump(l * 2.7 + 19.0) - 0.5) * 0.030 + vec2<f32>(lump(l * 11.0) - 0.5, lump(l * 9.0 + 7.0) - 0.5) * 0.0045;
    let bow = l * vec2<f32>(0.050, 0.060);
    let flatn = normalize(nrm + right * (bow.x + wave.x) + up * (bow.y + wave.y + u.more.z * 0.05));
    let face = clamp(-dot(eye, flatn), 0.0, 1.0);
    let fres = 0.055 + 0.945 * pow(1.0 - face, 5.0);
    let front = mirrored(reflect(eye, flatn), 0.006);
    // the back of the lid, a bit deeper: the same room again, shifted and dimmer
    let backn = normalize(flatn + right * 0.012 + up * (0.008 + (lump(l * 5.0 + 30.0) - 0.5) * 0.02));
    let back = mirrored(reflect(eye, backn), 0.016);
    var light = front * fres * 2.9 + back * fres * 1.25;
    // scratches: only where the light nearly is, each one a piece of a circle around it
    let near = max(front.b, 0.55 * mirrored(reflect(eye, flatn), 0.10).b);
    for (var i = 0; i < 3; i++) {
        let turn = 0.5 + 1.9 * f32(i); let q = vec2<f32>(l.x * cos(turn) + l.y * sin(turn), l.y * cos(turn) - l.x * sin(turn));
        let lane = floor(q.y * 46.0 + 3.0 * lump(vec2<f32>(q.x * 2.0, f32(i))));
        let r1 = hash2(vec2<f32>(lane, f32(i) + 3.0)); let r2 = hash2(vec2<f32>(lane, f32(i) + 9.0));
        let off = abs(fract(q.y * 46.0 + 3.0 * lump(vec2<f32>(q.x * 2.0, f32(i)))) - 0.5) / 46.0;
        let long = smoothstep(0.03 + 0.5 * (r2 - 0.80), 0.0, abs(q.x - (r1 - 0.5) * 0.9));
        light += vec3<f32>(0.060) * step(0.80, r2) * long * smoothstep(0.0009 + aa, 0.0, off) * near;
    }
    // where the plastic is under strain its light breaks into colours
    let strain = exp(-length(vec2<f32>(l.x - 0.47, abs(l.y) - 0.27)) * 15.0) + 0.6 * exp(-abs(l.x + 0.52) * 30.0);
    light += (0.5 + 0.5 * cos(vec3<f32>(0.0, 2.1, 4.2) + strain * 15.0)) * strain * 0.05 * (0.3 + near);
    // its edges: polished, so each takes light from one side and passes it on to the other
    let lip = smoothstep(0.016, 0.004, abs(d + 0.010)); let rim = smoothstep(0.0045, 0.0, abs(d + 0.0035));
    let c = vec2<f32>(l.x + 0.062, l.y) / vec2<f32>(0.575, 0.515);
    let side = select(vec2<f32>(sign(c.x), 0.0), vec2<f32>(0.0, sign(c.y)), abs(c.y) > abs(c.x));
    let lit = clamp(dot(side, normalize(vec2<f32>(-0.5 - yaw, 0.85))), 0.0, 1.0);
    col = mix(col, col * 0.55 + vec3<f32>(0.02), lip * 0.7);
    light += vec3<f32>(0.95, 0.97, 1.0) * (rim * (0.10 + 0.62 * lit) + lip * 0.07 * lit);
    return col * (1.0 - fres) + light;
}

@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    let q = vec2<f32>((i.uv.x - 0.5) * u.res.x, (0.5 - i.uv.y) * u.res.y) * u.res.z;
    let ro = vec3<f32>(0.0, 0.0, EYE);
    let rd = vec3<f32>(q, -EYE);
    let px = u.res.z * 1.1;
    var o = vec4<f32>(0.0);
    let n = i32(u.res.w);
    for (var k = 0; k < n; k++) {
        let c = u.c[k];
        let yaw = c.look.x;
        let nrm = vec3<f32>(sin(yaw), 0.0, cos(yaw));
        let den = dot(rd, nrm);
        if (abs(den) < 1e-4) { continue; }
        let t = dot(c.pos.xyz - ro, nrm) / den;
        if (t <= 0.0) { continue; }
        let p = ro + rd * t - c.pos.xyz;
        let right = vec3<f32>(cos(yaw), 0.0, -sin(yaw));
        var l = vec2<f32>(dot(p, right), p.y) / c.pos.w;          // cover is -0.5..0.5
        let cr = cos(c.kind.z); let sr = sin(c.kind.z);
        let lr = vec2<f32>(l.x * cr + l.y * sr, -l.x * sr + l.y * cr);
        let aa = px * t / c.pos.w / max(abs(den) / EYE, 0.25);
        let kind = i32(c.kind.x + 0.5);
        let alpha = c.look.y;
        let layer = i32(c.look.w + 0.5);

        if (kind == 1) {
            let r = length(l);
            // its shadow, then the disc
            o = over(o, vec3<f32>(0.0), 0.45 * alpha * exp(-max(length(l + vec2<f32>(0.0, 0.03)) - 0.5, 0.0) * 14.0) * step(0.5, r + 0.0));
            let m = smoothstep(aa, -aa, r - 0.5) * alpha;
            if (m > 0.0) {
                let a = atan2(l.y, l.x);
                let groove = 0.5 + 0.5 * sin(r * 520.0);
                let streak = pow(abs(cos(a - 0.9)), 26.0) + 0.55 * pow(abs(cos(a + 0.55)), 40.0);
                var col = vec3<f32>(0.018, 0.018, 0.022) + vec3<f32>(0.42, 0.43, 0.48) * streak * (0.55 + 0.45 * groove) * smoothstep(0.17, 0.24, r) * smoothstep(0.5, 0.47, r);
                col += u.accent.rgb * 0.10 * streak;
                col *= 1.0 - 0.5 * smoothstep(0.006, 0.0, abs(fract(r * 11.0) - 0.5) / 11.0) * smoothstep(0.2, 0.22, r);
                let s = c.kind.y;
                let lab = vec2<f32>(l.x * cos(s) + l.y * sin(s), -l.x * sin(s) + l.y * cos(s));
                let art = textureSampleLevel(tex, smp, vec2<f32>(lab.x, -lab.y) / 0.34 + vec2<f32>(0.5), layer, 1.0).rgb;
                col = mix(col, art * 0.95, smoothstep(aa, -aa, r - 0.17));
                col = mix(col, vec3<f32>(0.03), smoothstep(aa, -aa, r - 0.016));
                o = over(o, col * c.look.z, m);
            }
            continue;
        }

        var half = vec2<f32>(0.5);
        var mid = vec2<f32>(0.0);
        if (kind == 2) { half = vec2<f32>(0.545, 0.62); mid = vec2<f32>(0.0, -0.075); }
        // a CD case is wider than its booklet: the black tray shows down the left side, through clear plastic
        if (kind == 3) { half = vec2<f32>(0.575, 0.515); mid = vec2<f32>(-0.062, 0.0); }
        if (kind == 4) { half = vec2<f32>(0.5, 0.318); }
        if (kind == 5) { half = vec2<f32>(0.56, 0.52); }
        let d = sd_rect(lr - mid, half, c.kind.w);
        // shadow on whatever is behind
        let ds = sd_rect(lr - mid + vec2<f32>(0.0, 0.05), half - vec2<f32>(0.02), c.kind.w + 0.03);
        o = over(o, vec3<f32>(0.0), 0.55 * alpha * exp(-max(ds, 0.0) * 11.0) * smoothstep(0.0, aa, d));
        let m = smoothstep(aa, -aa, d) * alpha;
        if (m > 0.0) {
            let uv = vec2<f32>(lr.x, -lr.y) + vec2<f32>(0.5);
            var col = textureSampleLevel(tex, smp, uv, layer, clamp(log2(aa * 700.0), 0.0, 4.0)).rgb;
            if (kind == 2) {
                let di = sd_rect(lr, vec2<f32>(0.5), 0.008);
                let paper = vec3<f32>(0.945, 0.925, 0.886) * (0.97 + 0.03 * hash2(floor(lr * 420.0)));
                col = mix(paper, col, smoothstep(aa, -aa, di));
            }
            if (kind == 3) { col = jewel(lr, col, aa, d, rd, nrm, right, yaw); }
            if (kind == 4) { col = tape(lr, aa, layer, c.kind.y, yaw); }
            if (kind == 5) { col = tv(lr, aa, layer, yaw, clamp(c.look.z * 2.0 - 1.0, 0.0, 1.0)); }
            // a sheet of light slides over glossy card as it turns
            let g = lr.x * 0.8 + lr.y * 0.6 - sin(yaw) * 1.3 - 0.35;
            if (kind != 3) {
                col += vec3<f32>(0.10) * exp(-g * g * 9.0) * (1.0 - 0.6 * step(0.5, f32(kind)));
                // lit rim
                col += vec3<f32>(0.16) * smoothstep(0.010, 0.0, abs(d + 0.005)) * smoothstep(-0.1, 0.5, lr.y);
            }
            o = over(o, col * c.look.z, m);
        }
        // reflection in the floor
        if (u.extra.x > 0.0 && lr.y < -0.5) {
            let v = -1.03 - lr.y;
            let dr = sd_rect(vec2<f32>(lr.x, v), vec2<f32>(0.5), c.kind.w);
            let fade = u.extra.x * exp((lr.y + 0.5) * 5.5) * alpha * smoothstep(aa, -aa, dr);
            if (fade > 0.002) {
                let rc = textureSampleLevel(tex, smp, vec2<f32>(lr.x, -v) + vec2<f32>(0.5), layer, 2.5).rgb;
                o = over(o, rc * c.look.z, fade);
            }
        }
        // the frame around the current cover, pulsing with the beat
        if (k == n - 1 && u.extra.y > 0.0) {
            let grow = 0.045 + 0.05 * u.accent.w;
            let e = abs(sd_rect(lr, vec2<f32>(0.5 + grow), 0.09)) - 0.0035;
            let ring = smoothstep(aa, -aa, e) + 0.35 * exp(-max(e, 0.0) * 42.0);
            o = over(o, u.accent.rgb, clamp(ring * u.extra.y * (0.35 + 0.65 * u.accent.w), 0.0, 1.0) * step(0.0, d));
        }
    }
    if (o.a < 0.003) { return vec4<f32>(0.0); }
    // melt away toward the sides of the picture, so nothing is cut off by its frame
    let side = smoothstep(0.0, 0.045, min(i.uv.x, 1.0 - i.uv.x)) * smoothstep(0.0, 0.05, min(i.uv.y, 1.0 - i.uv.y));
    return vec4<f32>(o.rgb / o.a, o.a * side);
}
