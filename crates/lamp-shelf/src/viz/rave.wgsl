// A show, seen from inside the crowd. Everything stands in a real space, in metres: x across, y up from UP under your
// eyes, z toward the stage. The people are pictures of modelled, dressed and animated
// humans, lit from three sides (see tools/crowd); here those lights get the show's colours and strengths.
// u.rave: how hard the song goes, where in the beat, the lights' clock, the flash
// u.show: blackout, beats counted, the drop, the crowd's clock
// u.cam: the camera's exposure, seconds since the drop, the lamps' slow warm afterglow
// u.road: how much the bass moves everyone, a drop on its way (0..1), how big the last one was, the lows
@group(0) @binding(6) var folk: texture_2d_array<f32>;
const F: f32 = 0.98;          // the lens
const EYE: f32 = 1.70;         // how high over the floor you see from: between their heads, not over them
const UP: f32 = 2.08 - EYE;   // the stage was laid out from 2.08 m
const ROWS: i32 = 13;
const STAGE: f32 = 17.0;

fn row_z(i: i32) -> f32 { let k = f32(i); return 0.98 + k * 0.50 + k * k * 0.075; }
/// Someone: rgb is how they catch light from the stage, from the left and from the right. Between two of their
/// pictures both are slid along the way the body went, so nobody turns see-through halfway.
fn figure(layer: i32, row: f32, frame: f32, uv: vec2<f32>, lod: f32) -> vec4<f32> {
    let f0 = floor(frame) % 8.0;
    let k = fract(frame);
    let n = (layer * 8 + i32(row)) * 8 + i32(f0);
    let both = u.hops[n / 2]; let hop = select(both.xy, both.zw, n % 2 == 1);
    let e = 0.006 + 0.0022 * exp2(lod);
    let qa = clamp(uv - hop * k, vec2<f32>(e), vec2<f32>(1.0 - e)); let qb = clamp(uv + hop * (1.0 - k), vec2<f32>(e), vec2<f32>(1.0 - e));
    let a = textureSampleLevel(folk, smp, vec2<f32>((f0 + qa.x) / 8.0, (row + qa.y) / 8.0), layer, lod);
    let b = textureSampleLevel(folk, smp, vec2<f32>(((f0 + 1.0) % 8.0 + qb.x) / 8.0, (row + qb.y) / 8.0), layer, lod);
    let c = mix(a, b, smoothstep(0.32, 0.68, k));
    return vec4<f32>(c.rgb * c.rgb, c.a);
}
/// The same, out of focus: whoever is close enough to touch.
fn blurred(layer: i32, row: f32, frame: f32, uv: vec2<f32>, r: f32, lod: f32) -> vec4<f32> {
    var c = vec4<f32>(0.0);
    for (var i = 0; i < 7; i++) { let w = f32(i) * 2.4 + 0.5; c += figure(layer, row, frame, uv + vec2<f32>(cos(w), sin(w) * 0.73) * r * sqrt((f32(i) + 0.3) / 7.0), lod); }
    return c / 7.0;
}
struct Beam { o: vec3<f32>, d: vec3<f32>, c: vec3<f32>, w: f32, i: f32 };
fn aim(yaw: f32, pitch: f32) -> vec3<f32> { return vec3<f32>(sin(yaw) * cos(pitch), sin(pitch), -cos(yaw) * cos(pitch)); }
/// The moving heads: 8 up on the front truss, 6 on the stage floor.
fn head(i: i32) -> Beam {
    let e = u.rave.x; let t = u.rave.z; let n = floor(u.show.y + 0.5);
    let hard = smoothstep(0.38, 0.72, e);
    let bar = floor(n / 4.0); let look = floor(n / 16.0);
    var b: Beam;
    let up = i < 8;
    let k = select((f32(i) - 8.0) / 5.0, f32(i) / 7.0, up); let s = k * 2.0 - 1.0;
    b.o = select(vec3<f32>(s * 6.4, -0.55 + UP, STAGE + 0.5), vec3<f32>(s * 7.6, 6.9 + UP - 0.25 * s * s, STAGE - 1.5), up);
    let fi = f32(i);
    let style = hash2(vec2<f32>(look, 2.0));
    // slow: each drifts by itself. Hard: all of them together, in shapes that change with the bar
    let ya = 0.60 * sin(t * 0.42 + fi * 1.7) + 0.25 * sin(t * 0.23 + fi * 0.6) - s * 0.25;
    let pa = select(0.62 + 0.22 * sin(t * 0.33 + fi * 2.1), -0.50 + 0.26 * sin(t * 0.37 + fi * 1.3), up);
    var yb = s * (0.75 * sin(t * 0.95 + bar)) + 0.35 * sin(t * 0.6);
    var pb = select(0.55 + 0.35 * sin(t * 1.05 + abs(s) * 2.0), -0.38 + 0.34 * sin(t * 1.05 + abs(s) * (1.0 + 3.0 * style)), up);
    if (style > 0.62) { yb = 0.9 * sin(t * 0.9 + fi * 0.75); }
    b.d = aim(mix(ya, yb, hard), mix(pa, pb, hard));
    let duo = select(0.0, 0.42, (i + i32(bar)) % 2 == 0);
    b.c = pal(look * 0.31 + duo + 0.04 * s);
    b.c = b.c / max(max(b.c.r, b.c.g), max(b.c.b, 0.05));
    // hard: they take turns on the beat; the floor ones only join in when it's going off
    let turn = mix(1.0, 0.10 + 1.25 * step(0.5, fract((fi + n) * 0.5)), smoothstep(0.55, 0.8, e));
    b.i = (0.42 + 1.15 * e) * turn * (1.0 - 0.96 * u.show.x) * select(smoothstep(0.45, 0.65, e), 1.0, up) * (0.25 + 0.75 * u.beat.w) * (0.80 + 0.45 * u.beat.x);
    b.w = mix(0.115, 0.034, hard);
    return b;
}
/// Smoke in the air at a point: thick and thin, always on the move.
fn smoke(q: vec3<f32>) -> f32 {
    let t = u.show.w;
    let a = fbm(vec2<f32>(q.x * 0.42 + q.z * 0.31 - t * 0.085, q.y * 0.52 - q.z * 0.17 - t * 0.05));
    let b = noise(vec2<f32>(q.x * 1.9 - q.z * 0.8 - t * 0.21, q.y * 2.2 + q.z * 0.6 + t * 0.10));
    return clamp(0.22 + 1.45 * a * a * 1.7 + 0.35 * (b - 0.5) * a, 0.05, 1.8);
}
/// Light a straight beam sends to the eye along `rd`: x how much, y how far away.
fn see(rd: vec3<f32>, o: vec3<f32>, d: vec3<f32>, w0: f32, spread: f32) -> vec2<f32> {
    // where the line of sight and the beam pass closest
    let b = dot(rd, d); let den = max(1.0 - b * b, 1e-4);
    let r = -o;
    let s = max((dot(r, d) - b * dot(r, rd)) / den, 0.0);        // along the beam
    let z = max(dot(o + d * s, rd), 0.05);                         // along the sight
    let gap = length(o + d * s - rd * z);
    let w = w0 + s * spread;
    let core = exp(-gap * gap / (w * w)) + 0.10 * exp(-gap * gap / (w * w * 9.0));
    return vec2<f32>(core * min(w / sqrt(den), w * 14.0) / (w * w) * 0.030 * exp(-s * 0.045) * smoothstep(0.0, 0.25, s) * smoothstep(0.2, 1.6, z) * smoothstep(0.02, 0.30, den), z);
}
fn px(q: vec3<f32>) -> vec2<f32> { return q.xy / max(q.z, 0.1) * F; }
/// Bright lamps seen through a lens: a hot core, a halo, a thin sideways streak.
fn lamp_(p: vec2<f32>, at: vec2<f32>, size: f32) -> f32 {
    let q = p - at; let r = length(q);
    return smoothstep(size, size * 0.55, r) * 6.0 + 0.10 * glow(r, size * 2.2) + 0.55 * glow(r, size * 0.9) + 0.16 * exp(-abs(q.y) / (size * 0.22)) * exp(-abs(q.x) / (size * 16.0));
}
fn box_(p: vec2<f32>, c: vec2<f32>, h: vec2<f32>) -> f32 { return sd_rect(p - c, h, 0.0); }

/// How much of the logo is up right now: on every drop, on the last two beats of a phrase, and now and then by itself.
/// Quiet songs get it slowly and rarely.
fn branded() -> f32 {
    let n = floor(u.show.y + 0.5); let b = u.show.y + u.rave.y;
    let hard = smoothstep(0.45, 0.6, u.rave.x);
    let hit = max(step(14.0, n % 16.0), step(0.91, hash2(vec2<f32>(floor(n / 2.0), 5.0))));
    let slow = smoothstep(24.0, 25.5, b % 32.0) * smoothstep(30.0, 28.5, b % 32.0);
    // and it stays up while the music is stopped
    return max(max(mix(slow, hit, step(0.5, hard)), step(u.cam.y, 1.9)), 1.0 - u.beat.w);
}
/// What's on the big screen, `q` with 1 at its top: loops cut to the bars, torn by the beat, and the logo.
fn screen(q: vec2<f32>) -> vec3<f32> {
    let n = floor(u.show.y + 0.5); let ph = u.rave.y; let e = u.rave.x; let hard = smoothstep(0.45, 0.75, e);
    let t = u.run.x * (0.5 + 0.4 * hard); let kick = u.beat.x * hard; let k = push(hard);
    let on = branded(); var c = vec3<f32>(0.0);
    let strip = floor(q.y * 7.0 + 11.0 * hash2(vec2<f32>(n, 1.0))); let torn = step(0.72, hash2(vec2<f32>(strip, n)));
    var g = q; g.x += torn * (hash2(vec2<f32>(strip, n + 9.0)) - 0.5) * 0.7 * kick;
    if (on < 0.99) {
        let len = select(16.0, 4.0, hard > 0.5); let cut = floor(n / len); let look = floor(hash2(vec2<f32>(cut, 4.0)) * 5.0);
        // sometimes side by side with itself, sometimes four of it
        if (hard > 0.5 && look > 3.5) { g.x = abs(g.x) - 1.0667; }
        if (hard > 0.5 && look == 1.0) { g = (fract(g * vec2<f32>(0.46875, 1.0) * 0.5 + 0.5 + 0.5) - 0.5) * vec2<f32>(4.267, 2.0); g = vec2<f32>(abs(g.x) - 1.0667, abs(g.y) - 0.5) * 2.0 * vec2<f32>(sign(g.x + 0.0001), sign(g.y + 0.0001)); }
        c = loop_(g, i32((cut * 4.0) % 9.0), t, k, step(0.5, hash2(vec2<f32>(cut, 8.0))));
    }
    if (on > 0.0) {
        let own = pal(0.1 * n + 0.3); let at = vec2<f32>(g.x, q.y) - vec2<f32>(0.0, 0.05); let flat_ = floor(n / 2.0) % 2.0 > 0.5 && hard > 0.5;
        let d = logo(at / 1.34);
        // it sends its own outline outward
        let ring = smoothstep(0.32, 0.5, abs(fract(d * 3.2 + u.rave.z * 0.6) - 0.5)) * exp(d * 1.6) * step(d, 0.0);
        var l = own * ring * 0.8;
        if (flat_) { l = mix(l, vec3<f32>(1.25), smoothstep(-0.008, 0.008, d)); } else { let m = chrome(vec2<f32>(mix(q.x, g.x, 0.25), at.y) * 0.92, u.rave.z * 0.8 + u.res.w * 0.25, kick); l = mix(l * 0.8, m.rgb, m.a); }
        c = mix(c, l, on);
    }
    c = min(c, vec3<f32>(3.0));
    return c * (1.25 + 0.75 * e + 0.4 * kick) * mix(1.35, 1.0, on);
}

fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let e = u.rave.x; let n = floor(u.show.y + 0.5); let flash = u.rave.w; let warm = u.cam.z; let clock = u.show.w;
    let ph = u.rave.y;
    // a hand holding a phone up: never still, and it takes the jumps too
    let stomp = u.road.x; let build = u.road.y; let since = u.cam.y;
    // the drop hits like something heavy landed: hard at first, gone in two seconds. After that every kick is felt a little
    let hit = exp(-since * 1.9) * step(since, 4.0) * (0.5 + 0.5 * u.road.z) * u.beat.w;
    let thump = exp(-ph * 6.0) * stomp * u.beat.w;
    let quake = vec2<f32>(noise(vec2<f32>(u.res.w * 21.0, 1.0)) - 0.5, noise(vec2<f32>(u.res.w * 24.0, 5.0)) - 0.5) * (0.085 * hit + 0.010 * thump) + vec2<f32>(0.0, sin(ph * 34.0) * 0.0085 * thump);
    let bump = 4.0 * ph * (1.0 - ph) - 0.6;
    let hand = vec2<f32>(noise(vec2<f32>(clock * 0.45, 3.0)) - 0.5, noise(vec2<f32>(clock * 0.40, 9.0)) - 0.5) * (0.035 + 0.030 * e) + vec2<f32>(noise(vec2<f32>(clock * 2.3, 13.0)) - 0.5, bump * 0.55) * 0.032 * stomp + quake;
    let p = rot((noise(vec2<f32>(clock * 0.3, 21.0)) - 0.5) * 0.05 + (noise(vec2<f32>(u.res.w * 13.0, 9.0)) - 0.5) * 0.07 * hit) * p0 * (1.0 - 0.10 * hit - 0.016 * thump + 0.045 * build) + hand + vec2<f32>(0.0, 0.110);
    let eye = EYE + (bump - 0.07) * 0.095 * stomp;      // you jump too, once it's worth it
    let rd = normalize(vec3<f32>(p, F));
    let zoom = F * u.res.y;

    // how strongly the big lights at the back of the stage are on: white for the strobes, warm for the blinders
    let boom = 1.0 + 1.5 * hit; let hot = flash * flash * boom;
    let tint = pal(floor(n / 16.0) * 0.31 + 0.30);
    let strobe = mix(vec3<f32>(0.66, 0.84, 1.05), tint / max(max(tint.r, tint.g), max(tint.b, 0.05)), 0.62) * hot;
    let tung = vec3<f32>(1.0, 0.62, 0.30) * warm + vec3<f32>(1.0, 0.74, 0.46) * hot * 0.25;
    let key = strobe * 2.2 + tung * 1.5;
    // what the light does in the haze: the show's colours, not the lamps' white
    let veil = mix(key, tint / max(max(tint.r, tint.g), max(tint.b, 0.05)) * dot(key, vec3<f32>(0.33)), 0.75);
    let wash = pal(floor(n / 16.0) * 0.31 + 0.10); let wash2 = pal(floor(n / 16.0) * 0.31 + 0.52);
    // while it builds the room gets darker, and brighter than ever when it lands
    let room = (0.05 + 0.30 * e) * (1.0 - 0.94 * u.show.x) * (0.3 + 0.7 * u.beat.w) * (1.0 - 0.45 * build + 0.9 * hit + 0.35 * thump);
    let wall_on = (0.25 + 0.65 * e) * (1.0 - 0.40 * u.show.x * (1.0 - branded())) * (0.5 + 0.5 * u.beat.w);

    // ------------------------------------------------ the crowd, nearest first
    var col = vec3<f32>(0.0); var through = 1.0; var first = 30.0; var close = 1.0; // close: past whoever is right in front, out of focus
    var phones = array<vec3<f32>, 3>(vec3<f32>(0.531, 0.722, 0.0), vec3<f32>(0.559, 0.742, 0.085), vec3<f32>(0.500, 0.702, 0.085));
    for (var i = 0; i < ROWS; i++) {
        if (through < 0.02) { break; }
        let z = row_z(i);
        let w = p * z / F;                        // where this row is cut by the line of sight
        let y = w.y + eye;                        // height over the floor
        if (y > 2.75 || y < 0.0) { continue; }    // over their hands, or under the floor
        let gap = 0.49 + 0.04 * f32(i % 2);
        let x = w.x / gap + 13.0 * f32(i) + 0.37 * f32(i % 3);
        let texel = 226.0 * z / zoom;             // picture pixels to a screen pixel
        // the lens is focused on the stage: whoever is right in front of you is soft
        let soft = smoothstep(3.4, 1.4, z);
        let lod = clamp(log2(max(texel, 1.0)) + soft * 2.6, 0.0, 5.0);
        let air = exp(-z * 0.052);
        let id0 = round(x);
        for (var j = 0; j < 3; j++) {
            // always the same ones in front, or two neighbours would be cut where they meet
            var by = vec3<f32>(-1.0, 1.0, 0.0); if (fract(id0 * 0.5) < 0.25) { by = vec3<f32>(0.0, -1.0, 1.0); } let id = id0 + by[j];
            let h = hash2(vec2<f32>(id, f32(i) + 1.0)); let h2 = hash2(vec2<f32>(id, f32(i) + 31.0)); let h3 = hash2(vec2<f32>(id, f32(i) + 57.0));
            // leave yourself some view: whoever is right next to you stands to a side
            if (i == 0 && (abs(id - 0.2) < 1.2 || h < 0.12)) { continue; }
            if (i == 1 && h < 0.22) { continue; }
            let tall = 0.94 + 0.12 * h3 - 0.05 * f32(i == 0);
            var lx = (x - id) * gap - (h2 - 0.5) * 0.24;
            // who has given in to it yet
            // the bass does it: a few at first, everyone on the drop. Without it they sway and wait
            let go = smoothstep(0.0, 0.20, stomp - 0.14 - 0.62 * h);
            let b = fract(ph + (h2 - 0.5) * 0.13 + 1.0);
            let a = clamp((b - 0.22) / 0.68, 0.0, 1.0);
            let hop = (0.20 * 4.0 * a * (1.0 - a)) * (0.35 + 0.80 * stomp + 0.35 * hit) * (0.7 + 0.5 * h3) * go;
            let dip = 0.115 * exp(-pow((fract(b + 0.4) - 0.5) / 0.115, 2.0)) * go;
            let flip = select(1.0, -1.0, h3 > 0.5);
            let q = vec2<f32>(lx * flip / (1.13 * tall) + 0.5, 1.0 - ((y - hop) / tall - 0.80 + dip * 0.6) / 1.554);
            if (q.x < 0.0 || q.x > 1.0 || q.y < 0.0) { continue; }
            let below = q.y > 0.985;
            let who = floor(h * 97.0) % 8.0; let whoc = floor(h2 * 89.0) % 6.0;
            var m = vec4<f32>(0.0);
            let calm = fract((u.show.y + ph) * 0.25 + h3) * 8.0;
            if (i < 2) {
                let r = select(0.012, 0.021, i == 0);
                if (go > 0.01) { m += blurred(0, who, b * 8.0, q, r, lod) * go; }
                if (go < 0.99) { m += blurred(1, whoc, calm, q, r, lod) * (1.0 - go); }
            } else {
                if (go > 0.01) { m += figure(0, who, b * 8.0, q, lod) * go; }
                if (go < 0.99) { m += figure(1, whoc, calm, q, lod) * (1.0 - go); }
            }
            if (below) { m = vec4<f32>(0.0, 0.0, 0.0, m.a * smoothstep(0.24, 0.17, abs(lx))); }
            m *= smoothstep(0.0, select(0.05, 0.10, i < 2), min(q.x, 1.0 - q.x));
            if (m.a < 0.004) { continue; }
            // where the light comes from for this one: the stage is a wide source, so the sides get some of it
            let sx = (id - x) * gap + w.x;
            let near = 1.0 / (1.0 + 0.006 * (STAGE - z) * (STAGE - z));
            let side = clamp(sx * 0.16, -1.0, 1.0);
            // whoever stands to one side of the stage catches it on that shoulder
            let edge = clamp(1.05 - clamp(sx * 0.32, -1.0, 1.0) * lx * 5.5 + (h - 0.5) * 0.5, 0.22, 1.6);
            var l = pow(m.r, 1.35) * edge * (key * 4.2 * near + screen_glow(wall_on) * 1.5 + wash * room * 0.5);
            l += m.g * (wash * room * (1.2 - side * 0.5) + key * 0.35 * near) * 1.25 + m.b * (wash2 * room * (1.2 + side * 0.5) + key * 0.35 * near) * 1.25;
            // down between the bodies there's hardly any light
            let deep = smoothstep(0.92, 1.42, y - hop); l *= deep;
            // a beam sweeping across them
            for (var k = 0; k < 8; k += 2) {
                let bm = head(k);
                if (bm.d.y < -0.12) { let hit = bm.o + bm.d * ((-0.45 + UP - bm.o.y) / bm.d.y); let r = 0.55 + bm.w * 9.0; let dd = vec2<f32>(sx - hit.x, z - hit.z); l += bm.c * bm.i * deep * (m.g + m.b + m.r * 0.5) * 2.6 * exp(-dot(dd, dd) / (r * r)); }
            }
            // the phone they're filming with shows what it sees
            var ph_i = -1; var frame_ok = false;
            if (go > 0.5 && who == 7.0) { ph_i = 0; } else if (go <= 0.5 && whoc == 1.0) { ph_i = 1; } else if (go <= 0.5 && whoc == 2.0) { ph_i = 2; }
            if (ph_i >= 0) {
                let f0 = phones[ph_i]; let c0 = vec2<f32>(f0.x + f0.z * sin(TAU * fract((u.show.y + ph) * 0.25 + h3)), f0.y); let d = (q - vec2<f32>(c0.x, 1.0 - c0.y)) * vec2<f32>(1.13, 1.554);
                let mush = 0.004 + 0.040 * soft; let inside = smoothstep(mush, -mush, sd_rect(d, vec2<f32>(0.069, 0.032) - 0.35 * mush * soft, 0.006 + 0.02 * soft)) * (1.0 - 0.25 * soft);
                let at = vec2<f32>(0.5, 0.40) + vec2<f32>(d.x * flip, d.y) / vec2<f32>(0.14, 0.066) * vec2<f32>(0.62, 0.55); var view = vec3<f32>(0.0);
                if (inside > 0.0) { for (var s4 = 0; s4 < 9; s4++) { view += before(at + (vec2<f32>(f32(s4 % 3), f32(s4 / 3)) - 1.0) * vec2<f32>(0.010, 0.016)); } }
                view = min(view / 9.0, vec3<f32>(2.0));
                if (soft > 0.05) { var all_ = vec3<f32>(0.0); for (var s5 = 0; s5 < 12; s5++) { all_ += before(vec2<f32>(0.32 + 0.12 * f32(s5 % 4), 0.26 + 0.10 * f32(s5 / 4))); } view = mix(view, min(all_ / 12.0, vec3<f32>(1.6)), smoothstep(0.0, 0.5, soft)); }
                l = mix(l, view * 1.3 + vec3<f32>(0.035, 0.040, 0.05), inside);
            }
            // the haze between you and them glows a little
            l = l * air + (veil * 0.13 + (wash + wash2) * room * 0.075) * (1.0 - air) * (0.45 + 0.9 * smoke(vec3<f32>(w.x, w.y, z))) * m.a * (0.10 + 0.90 * smoothstep(0.75, 1.65, y));
            col += through * l; if (i < 2) { close *= 1.0 - m.a; } else { first = select(first, z, first > 29.0 && m.a > 0.4); }
            through *= 1.0 - m.a;
        }
    }

    // past the last row they are one dark mass
    let mass = smoothstep(-0.018, -0.045, p.y + 0.010 * (noise(vec2<f32>(p.x * 60.0, 1.0)) - 0.5));
    col += through * mass * (key * 0.012 + (wash + wash2) * room * 0.008); first = select(first, 5.0, first > 29.0 && mass > 0.5); through *= 1.0 - mass;

    // ------------------------------------------------ the stage behind them
    var bg = vec3<f32>(0.0);
    let zs = 24.0; let s = p * zs / F - vec2<f32>(0.0, UP);                 // on the back wall
    // big screen, and two at the sides
    let main_ = box_(s, vec2<f32>(0.0, 4.75), vec2<f32>(8.4, 3.94));
    let blast = mix(vec3<f32>(1.0), key * 1.6, clamp(hot * 0.8, 0.0, 1.0));
    if (main_ < 0.0) { bg = (screen((s - vec2<f32>(0.0, 4.75)) / 3.94) * wall_on + strobe * 0.10) ; bg *= 1.0 - 0.35 * step(0.97, max(fract(s.x / 0.5), fract(s.y / 0.5))) * 0.5; }
    let sidem = s.x - sign(s.x) * 11.2; let sidesc = sd_rect(vec2<f32>(sidem, s.y - 5.6), vec2<f32>(2.0, 2.3), 0.0);
    if (sidesc < 0.0) {
        // the song's own cover on both sides, unless the logo is up
        bg = cover(vec2<f32>(sidem / 4.7 + 0.5, 0.5 - (s.y - 5.6) / 4.7), 0.4) * (0.8 + 1.0 * e);
        let on = branded() * step(0.45, e);
        if (on > 0.0) { bg = mix(bg, vec3<f32>(1.6) * smoothstep(-0.02, 0.02, logo(vec2<f32>(sidem, s.y - 5.6) / 1.7)), on); }
        bg *= wall_on;
    }
    // its light in the smoke
    let sm = smoke(rd * 15.0);
    bg += screen_glow(wall_on) * (0.16 * exp(-max(main_, 0.0) * 0.30) * smoothstep(-0.2, 0.3, main_) + 0.03 * exp(-max(main_, 0.0) * 0.08)) * (0.4 + sm);

    // trusses: black steel against the light, its edges catching it
    for (var tr = 0; tr < 2; tr++) {
        let z = select(STAGE - 1.5, 21.5, tr == 1); let q = p * z / F - vec2<f32>(0.0, UP + select(7.35, 9.15, tr == 1));
        let r = 0.26;
        if (abs(q.y) < r + 0.06) {
            let rail = smoothstep(0.045, 0.028, abs(abs(q.y) - r));
            let f = fract(q.x / 0.62) - 0.5; let zig = abs(abs(f) * 2.0 - 0.5 - q.y / (r * 2.0));
            let web = smoothstep(0.10, 0.06, zig) * step(abs(q.y), r);
            bg = mix(bg, (wash * 0.05 + key * 0.06) * room + vec3<f32>(0.0015), max(rail, web) * 0.95);
        }
    }
    let leg = p * (STAGE - 1.5) / F - vec2<f32>(0.0, UP); let lg = abs(abs(leg.x) - 9.0);
    if (lg < 0.30 && leg.y < 7.4) { let zig = abs(abs(fract(leg.y / 0.62) - 0.5) * 2.0 - 0.5 - (abs(leg.x) - 9.0) / 0.5); bg = mix(bg, vec3<f32>(0.0015) + wash2 * room * 0.02, max(smoothstep(0.05, 0.03, abs(lg - 0.25)), smoothstep(0.10, 0.06, zig) * step(lg, 0.25)) * 0.95); }

    // speaker stacks, the DJ and the desk
    let st = p * 19.0 / F - vec2<f32>(0.0, UP);
    let stack = sd_rect(vec2<f32>(abs(st.x) - 7.7, st.y - 0.45), vec2<f32>(0.95, 1.65), 0.05);
    if (stack < 0.0) { let c = fract(vec2<f32>((abs(st.x) - 7.7) / 0.95 + 0.5, st.y / 0.62)) - 0.5; bg = vec3<f32>(0.002) + (wash * room * 0.05 + key * 0.02) * smoothstep(0.42, 0.36, length(c)) * (0.4 + 0.6 * smoothstep(0.2, 0.35, length(c))); }
    let dj = vec2<f32>((st.x - 0.05) / 1.35 + 0.5, 1.0 - (st.y + 0.32) / 1.86);
    if (dj.x > 0.0 && dj.x < 1.0 && dj.y > 0.0 && dj.y < 1.0) {
        let m = figure(select(1, 0, e > 0.5), select(0.0, 2.0, e > 0.5), select(fract((u.show.y + ph) * 0.25), ph, e > 0.5) * 8.0, dj, max(log2(226.0 * 19.0 / zoom), 0.0));
        bg = bg * (1.0 - m.a) + m.r * (screen_glow(wall_on) * 1.6 + key) + m.g * wash * room + m.b * wash2 * room;
    }
    let desk = box_(st, vec2<f32>(0.0, 0.10), vec2<f32>(1.75, 0.52));
    if (desk < 0.0) { let k = abs(st.x) / 1.75; bg = pal(0.3 + 0.2 * k + floor(n / 8.0) * 0.3) * smoothstep(0.10, 0.0, abs(abs(st.y - 0.10) - band(k) * 0.40) - 0.03) * (0.08 + 0.8 * e) * wall_on + vec3<f32>(0.002); }
    if (st.y < -0.42) { bg = vec3<f32>(0.0015) + (wash * 0.012 + key * 0.012) * room * exp((st.y + 0.42) * 3.0); }

    // CO2: up from the front of the stage when it drops, white and boiling
    let age = u.cam.y;
    if (age < 3.4) {
        let q = p * (STAGE - 0.6) / F + vec2<f32>(0.0, 0.7 - UP);
        let top = 7.5 * (1.0 - exp(-age * 3.2)); let out_ = smoothstep(3.4, 1.5, age);
        for (var k = 0; k < 4; k++) {
            let ox = (f32(k) - 1.5) * 4.7; let wide = 0.16 + max(q.y, 0.0) * (0.10 + 0.05 * age);
            let turb = fbm(vec2<f32>((q.x - ox) * 1.7 + f32(k) * 7.0, q.y * 0.9 - age * 5.0));
            let d = abs(q.x - ox + (turb - 0.47) * wide * 1.4) / wide;
            let puff = smoothstep(1.05, 0.25, d) * smoothstep(top, top * 0.55, q.y + turb * 1.2) * step(0.0, q.y) * out_ * (0.35 + 0.9 * turb);
            bg = mix(bg, (vec3<f32>(0.06) + key * 0.9 + mix(wash, wash2, f32(k % 2)) * (room * 1.6 + 0.25)) * (0.45 + 0.9 * turb), clamp(puff, 0.0, 0.92));
        }
    }

    // ------------------------------------------------ light in the air
    var air = vec3<f32>(0.0);
    var sees = through;
    for (var i = 0; i < 14; i++) {
        let b = head(i);
        if (b.i < 0.004) { continue; }
        let v = see(rd, b.o, b.d, 0.06, b.w);
        if (v.x > 0.0006) {
            let q = rd * v.y;
            // a beam that comes out over the crowd passes in front of the people behind it
            let front = select(through, close, v.y < first);
            air += b.c * b.i * v.x * (0.25 + 1.15 * smoke(q)) * front * 2.1;
        }
        // the lamp itself, blinding when it looks straight at you
        let at = px(b.o); let face = max(dot(b.d, -normalize(b.o)), 0.0);
        let stare = pow(face, 60.0) * 5.0 + pow(face, 6.0) * 0.5 + 0.10;
        bg += mix(b.c, vec3<f32>(1.0), 0.45) * lamp_(p, at, 0.0062) * b.i * stare * 0.9;
        air += mix(b.c, vec3<f32>(1.0), 0.3) * pow(face, 90.0) * b.i * 0.35 * glow(length(p - at), 0.10) * mix(1.0, through, 0.6);
    }

    // lasers: fans, and now and then a whole sheet of light just over your head, with the smoke rolling through it
    let las = smoothstep(0.56, 0.82, e) * (1.0 - 0.9 * u.show.x);
    if (las > 0.01) {
        let lc = pal(floor(n / 8.0) * 0.27 + 0.66); let lcol = lc / max(max(lc.r, lc.g), max(lc.b, 0.05));
        let part = floor(n / 8.0) % 2.0;
        let lt = u.rave.z;
        if (part < 0.5) {
            for (var sd = -1.0; sd <= 1.0; sd += 2.0) {
                let o = vec3<f32>(sd * 5.4, 1.1 + UP, STAGE + 1.0);
                let sp = 0.055 + 0.050 * (0.5 + 0.5 * sin(lt * 0.8)); let y0 = -sd * 0.28 + 0.35 * sin(lt * 0.55 + sd); let pt = 0.16 + 0.17 * sin(lt * 0.9 + sd * 1.3);
                for (var k = 0; k < 9; k++) {
                    let f = f32(k) - 4.0;
                    let v = see(rd, o, aim(y0 + f * sp, pt + 0.02 * f * sin(lt * 0.7)), 0.016, 0.0010);
                    air += lcol * min(v.x * 0.055, 2.2) * (0.35 + 1.2 * smoke(rd * v.y)) * las * select(through, close, v.y < first);
                }
                bg += lcol * lamp_(p, px(o), 0.0035) * las * 0.5;
            }
        } else {
            let o = vec3<f32>(0.0, 2.1 + UP, STAGE + 1.0);
            let tilt = -0.045 + 0.050 * sin(lt * 0.7); let nor = normalize(vec3<f32>(0.10 * sin(lt * 0.4), 1.0, tilt));
            let d = dot(o, nor) / dot(rd, nor);
            if (d > 0.4 && d < 40.0) {
                let q = rd * d; let r = q - o; let ang = atan2(r.x, -r.z);
                let sheet = smoothstep(0.95, 0.80, abs(ang)) * step(r.z, 0.0) / (0.6 + 0.10 * length(r));
                let roll = fbm(vec2<f32>(q.x * 0.8 - clock * 0.35, q.z * 0.8 + clock * 0.22)) ; let fine = fbm(vec2<f32>(q.x * 2.6 + clock * 0.3, q.z * 2.6));
                let graze = min(0.10 / max(abs(dot(rd, nor)), 0.02), 2.6);
                air += lcol * sheet * graze * (0.10 + 2.6 * roll * roll * fine * 1.6) * las * 1.5 * select(through, close, d < first);
            }
            bg += lcol * lamp_(p, px(o), 0.0045) * las * 0.9;
        }
    }

    // ------------------------------------------------ the blast: banks of blinders and strobes behind the DJ
    let src = px(vec3<f32>(0.0, 3.2 + UP, 22.0));
    var big = 0.0;
    for (var k = 0; k < 5; k++) {
        for (var r = 0; r < 2; r++) {
            let at = px(vec3<f32>((f32(k) - 2.0) * 3.5, 0.55 + UP + f32(r) * 8.0, 21.0));
            let q = p - at;
            // each bank is eight round lamps
            let g = q / 0.0165; let cell = abs(g.x) < 2.0 && abs(g.y) < 1.0;
            if (cell) { bg += (tung * 5.0 + strobe * 7.0) * smoothstep(0.46, 0.30, length(fract(g) - 0.5)); }
            big += glow(length(q * vec2<f32>(0.75, 1.0)), 0.030) + 0.30 * exp(-abs(q.y) * 190.0) * exp(-abs(q.x) * 7.0);
        }
    }
    bg += (strobe * 1.4 + tung * 0.30) * big;
    // shafts, cut by whoever stands in the way (the crowd as it was a moment ago)
    if (hot + warm > 0.004) {
        let to = src - p; var open_ = 0.0;
        let jit = hash2(uv * u.res.xy + fract(u.res.w) * 61.0);
        for (var i = 0; i < 20; i++) {
            let k = (f32(i) + jit) / 20.0; let q = p + to * k - (p - p0);
            open_ += textureSampleLevel(last, smp, vec2<f32>(q.x / u.res.z + 0.5, 0.5 - q.y), 0.0).a * (1.2 - 0.4 * k);
        }
        open_ /= 20.0;
        let r = length(to * vec2<f32>(0.72, 1.0));
        let fog = (0.34 * exp(-r * 3.4) + 0.075 * exp(-r * 1.2)) * (0.45 + 0.75 * sm);
        air += (strobe * 2.2 + tung * 0.30) * fog * open_ * open_ * 1.7 * mix(0.55, 1.0, through);
    }
    bg += (wash * exp(-abs(p.x + 0.4) * 2.0) + wash2 * exp(-abs(p.x - 0.4) * 2.0)) * room * 0.055 * (0.3 + sm) * exp(-max(p.y - 0.1, 0.0) * 2.2) * smoothstep(-0.16, 0.02, p.y);

    // confetti after the drop, tumbling through the light
    if (age < 11.0 && u.cam.y > 0.25) {
        let some = smoothstep(11.0, 6.0, age);
        for (var l = 0; l < 3; l++) {
            let z = 4.0 + f32(l) * 3.4; let w = p * z / F; let sc = 2.1;
            let g = vec2<f32>(w.x + 0.25 * sin(clock * 1.3 + w.y * 1.5 + f32(l)), w.y + age * 0.95 - 3.0 * exp(-age * 1.4)) * sc; let id = floor(g);
            let h = hash2(id + f32(l) * 17.0);
            if (h > 0.50 * some + 0.0) { continue; }
            let c = fract(g) - 0.5 - 0.6 * (vec2<f32>(hash2(id + 3.0), hash2(id + 8.0)) - 0.5);
            let spin = u.res.w * (3.0 + 5.0 * h) + h * 50.0; let q = rot(spin * 0.4) * c / sc;
            let bit = smoothstep(0.004, 0.0, sd_rect(q, vec2<f32>(0.022, 0.012 * abs(cos(spin)) + 0.0015), 0.0));
            let up_ = smoothstep(4.6, 3.2, w.y);
            col += select(through, close, z < first) * bit * up_ * (pal(h * 9.0) * (room * 1.5 + 0.12) + key * 1.6) * (0.25 + 1.3 * pow(abs(sin(spin)), 6.0));
        }
    }

    // haze that hangs over everyone's heads and rolls slowly through the light; the bass pushes it
    let drift1 = fbm(vec2<f32>(p.x * 1.5 - clock * 0.16, p.y * 2.4 + clock * 0.05)); let drift2 = fbm(vec2<f32>(p.x * 3.4 + clock * 0.24 + drift1 * 1.6, p.y * 4.6 - clock * 0.09));
    let bank = smoothstep(0.42, 0.02, abs(p.y - 0.03)) * (0.25 + 1.5 * drift1 * drift1 + 0.7 * drift1 * drift2) + 0.30 * drift1 * drift2;
    let side_ = 0.5 + 0.5 * p.x / max(u.res.z * 0.5, 0.1);
    air += (mix(wash, wash2, side_) * (room * 0.62 + 0.012) + veil * 0.07) * bank * (0.40 + 0.60 * through) * (1.0 + 0.5 * thump);
    // dust: close and out of focus, further off just specks, only there where light is
    for (var l = 0; l < 4; l++) {
        let fl = f32(l); let sc = 3.2 + 3.4 * fl; let q0 = p * sc + vec2<f32>(clock * (0.10 + 0.05 * fl) + 0.5 * sin(clock * 0.31 + fl * 2.0), -clock * (0.045 + 0.02 * fl) - 0.16 * hit * fl); let id = floor(q0 + vec2<f32>(fl * 7.0, 0.0)); let h = hash2(id + fl * 31.0); if (h < 0.42) { continue; }
        let at = vec2<f32>(hash2(id + 5.0), hash2(id + 11.0)) * 0.7 + 0.15; let d = length(fract(q0) - at); let r = select(0.030 + 0.020 * h, 0.075 * h, l == 0); let edge = select(0.45, 0.10, l == 0);
        let spark = smoothstep(r, r * (1.0 - edge), d) * select(1.0, 0.16, l == 0) * (0.35 + 0.65 * sin(clock * (1.0 + 2.0 * h) + h * 40.0) * sin(clock * 0.7 + h * 17.0));
        air += max(spark, 0.0) * (mix(wash, wash2, step(0.7, h)) * (room * 1.1 + 0.02) + veil * 0.35 + vec3<f32>(0.006)) * (0.4 + 1.4 * drift1);
    }
    var c = col + through * bg + air;
    // on the drop itself the light fills everything for a moment
    c += (tint * 0.30 + strobe * 0.22) * hit * flash * (0.55 + 0.45 * drift1);
    // and all of it more colourful than a camera would dare
    c = max(mix(vec3<f32>(dot(c, vec3<f32>(0.30, 0.55, 0.15))), c, 1.34 + 0.16 * hit), vec3<f32>(0.0));
    c *= u.cam.x;
    // a small sensor in the dark: noise that lives in the shadows
    let g = hash2(uv * u.res.xy + vec2<f32>(fract(u.res.w * 7.13) * 91.0, fract(u.res.w * 3.7) * 57.0)) + hash2(uv * u.res.xy * 0.5 + fract(u.res.w * 5.3) * 77.0) - 1.0;
    c += (g * 0.0026 + 0.0004) * (vec3<f32>(1.0, 0.95, 1.15)) * (0.6 + 1.0 / (1.0 + dot(c, vec3<f32>(8.0))));
    alpha = through;
    return max(c, vec3<f32>(0.0));
}
fn screen_glow(on: f32) -> vec3<f32> { return (textureSampleLevel(cov, smp, vec2<f32>(0.5), 5.0).rgb * 0.6 + pal(0.1 + 0.05 * floor(u.show.y + 0.5)) * 0.5) * on; }
