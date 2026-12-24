// The pocket player: a real little object. The case is ray-marched, so it can tilt, spin and flip; the screen, wheel
// markings and engraving are pictures drawn by lamp and laid onto its faces.

struct U {
    res: vec4<f32>,      // width, height, pixels per unit, time
    body: vec4<f32>,     // half size x, y, z; corner radius
    face: vec4<f32>,     // edge rounding, screen radius, screen on (0..1), light energy
    screen: vec4<f32>,   // centre x, y; half w, h
    wheel: vec4<f32>,    // centre x, y; radius, hub radius
    r0: vec4<f32>, r1: vec4<f32>, r2: vec4<f32>,   // rows: world from device
    metal: vec4<f32>,    // colour, roughness
    accent: vec4<f32>,   // colour, hub glow
    press: vec4<f32>,    // wheel press direction x, y, amount; hub press
    tone: vec4<f32>,     // wheel colour, unused
    turn: vec4<f32>,     // the screen changing: where the new one comes from, how far along, 0 still / 1 pushes / 2 melts
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d_array<f32>;
@group(0) @binding(2) var smp: sampler;

/// What the screen shows here, while one thing makes way for the next.
fn screen_at(p: vec2<f32>, uv: vec2<f32>, now: vec3<f32>) -> vec3<f32> {
    if (u.turn.w < 0.5) { return now; }
    let size = 2.0 * u.screen.zw;                       // in units
    let q = vec2<f32>(p.x - u.screen.x, u.screen.y - p.y) / size + 0.5;   // 0..1 across the screen, down is down
    let k = u.turn.z; let a = q - u.turn.xy * (1.0 - k); let b = q + u.turn.xy * k;
    let to = size / (2.0 * u.body.xy);
    let wa = uv + (a - q) * to; let wb = uv + (b - q) * to;
    let fresh = textureSampleLevel(tex, smp, wa, 0, 0.0).rgb; let old = textureSampleLevel(tex, smp, wb, 2, 0.0).rgb;
    let has_new = all(a >= vec2<f32>(0.0)) && all(a <= vec2<f32>(1.0));
    let has_old = all(b >= vec2<f32>(0.0)) && all(b <= vec2<f32>(1.0));
    if (u.turn.w < 1.5) { return select(old * (1.0 - 0.6 * k), fresh, has_new); }
    return mix(select(fresh, old, has_old), select(old, fresh, has_new), smoothstep(0.0, 0.9, k));
}

const EYE: f32 = 13.0;

fn body_sd(p: vec3<f32>) -> f32 {
    let e = u.face.x;
    let d2 = sd_rect(p.xy, u.body.xy - vec2<f32>(e), max(u.body.w - e, 0.02));
    let w = vec2<f32>(d2, abs(p.z) - u.body.z + e);
    return min(max(w.x, w.y), 0.0) + length(max(w, vec2<f32>(0.0))) - e;
}

fn softbox(d: vec3<f32>, c: vec3<f32>, half: vec2<f32>, soft: f32) -> f32 {
    let z = normalize(c);
    let x = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), z));
    let y = cross(z, x);
    let t = dot(d, z);
    if (t <= 0.02) { return 0.0; }
    let q = abs(vec2<f32>(dot(d, x), dot(d, y)) / t) - half;
    return smoothstep(soft, -soft, q.x) * smoothstep(soft, -soft, q.y);
}

/// The photo studio the player sits in: dark room, a big soft light above, a tall strip at the side, the song's colour below.
fn env(d: vec3<f32>, rough: f32) -> vec3<f32> {
    let s = 0.05 + rough * 0.9;
    var c = mix(vec3<f32>(0.035, 0.034, 0.045), vec3<f32>(0.34, 0.35, 0.40), smoothstep(-0.7, 1.0, d.y));
    c += vec3<f32>(3.0, 2.85, 2.65) * softbox(d, vec3<f32>(-0.55, 0.95, 0.75), vec2<f32>(0.75, 0.30), s);
    c += vec3<f32>(1.5, 1.65, 1.95) * softbox(d, vec3<f32>(1.0, 0.12, 0.34), vec2<f32>(0.13, 1.1), s);
    c += vec3<f32>(0.55, 0.52, 0.5) * softbox(d, vec3<f32>(-1.0, -0.1, 0.1), vec2<f32>(0.2, 0.8), s);
    c += u.accent.rgb * (0.35 + 0.5 * u.face.w) * smoothstep(0.1, -0.9, d.y);
    return c;
}

fn metal(n: vec3<f32>, v: vec3<f32>, base: vec3<f32>, rough: f32, grain: f32, along: vec3<f32>) -> vec3<f32> {
    // brushed: reflections smear across the brush direction
    let across = normalize(cross(n, along) + vec3<f32>(1e-4));
    var c = vec3<f32>(0.0);
    for (var i = -2; i <= 2; i++) {
        let nn = normalize(n + across * (f32(i) * 0.11 * rough * 2.0 + grain * 0.05));
        c += env(reflect(-v, nn), rough);
    }
    c /= 5.0;
    let fres = pow(saturate(1.0 - dot(n, v)), 5.0);
    let diff = 0.30 + 0.55 * max(dot(n, normalize(vec3<f32>(-0.4, 0.75, 0.7))), 0.0);
    return base * (c * 0.62 + vec3<f32>(diff * 0.55)) * (1.0 + grain * 0.10) + c * fres * 0.5;
}

fn shade(p: vec3<f32>, n_in: vec3<f32>, rdw: vec3<f32>, rot: mat3x3<f32>) -> vec3<f32> {
    // p, n in device space; lighting in world space
    var n = n_in;
    let v = -rdw;
    let along = rot * vec3<f32>(1.0, 0.0, 0.0);
    let h = u.body.xy;
    let flat_front = n.z > 0.86;
    let flat_back = n.z < -0.86;
    let g = (hash2(vec2<f32>(floor(p.y * 260.0), floor(p.x * 9.0))) - 0.5) + (hash2(vec2<f32>(floor(p.y * 130.0) + 7.0, 3.0)) - 0.5) * 0.7;

    if (n.z > 0.2) {
        let uv = vec2<f32>(p.x, -p.y) / (2.0 * h) + vec2<f32>(0.5);
        let print_c = textureSampleLevel(tex, smp, uv, 0, 0.0);
        let ds = sd_rect(p.xy - u.screen.xy, u.screen.zw, u.face.y);
        if (ds < 0.0) {
            // glass over a lit display
            let nn = rot * normalize(vec3<f32>(n.xy * 0.4, 1.0));
            let r = reflect(-v, nn);
            let f = 0.035 + 0.6 * pow(saturate(1.0 - dot(nn, v)), 4.0);
            let shown = screen_at(p.xy, uv, print_c.rgb);
            let lit = pow(max(shown, vec3<f32>(0.0)), vec3<f32>(2.2)) * mix(0.06, 1.0, u.face.z);
            let bezel = smoothstep(0.0, -0.012, ds);
            let sheen = env(r, 0.02) * f * 1.4 + env(r, 0.35) * 0.012;
            return mix(vec3<f32>(0.004), lit, bezel) + sheen;
        }
        var groove = 1.0 - 0.7 * smoothstep(0.022, 0.0, ds);
        if (u.wheel.z > 0.0) {
            let q = p.xy - u.wheel.xy;
            let r = length(q);
            let dir = q / max(r, 1e-4);
            let w = u.wheel.z;
            let hb = u.wheel.w;
            groove *= 1.0 - 0.75 * smoothstep(0.022, 0.0, abs(r - w - 0.006));
            if (r < hb) {
                // the lamp: a small domed button, lit from inside
                let k = r / hb;
                let dome = normalize(vec3<f32>(dir * k * k * 0.55 * (1.0 - 0.6 * u.press.w), 1.0));
                let nn = rot * dome;
                let glow = u.accent.w;
                let off = vec3<f32>(0.055, 0.053, 0.06);
                var c = metal(nn, v, mix(off, u.accent.rgb * 0.5, glow * 0.8), 0.25, 0.0, along) * mix(1.0, 0.65, glow);
                c += u.accent.rgb * glow * (0.95 - 0.55 * k * k) * (1.0 + 0.7 * u.face.w);
                c = mix(c, vec3<f32>(1.0, 0.98, 0.94) * (0.35 + 1.3 * glow), print_c.a * 0.95);
                return c * (1.0 - 0.22 * u.press.w) * smoothstep(0.0, 0.02, hb - r + 0.004);
            }
            if (r < w) {
                // the wheel: a shallow dish that rocks under your thumb
                let lip = smoothstep(w - 0.05, w, r) * 0.55 - smoothstep(hb + 0.05, hb, r) * 0.5;
                let dish = -0.10 * (r / w);
                var nw = vec3<f32>(dir * (dish - lip), 1.0);
                nw = vec3<f32>(nw.xy - u.press.xy * u.press.z * 0.16, nw.z);
                let nn = rot * normalize(nw);
                // turned finish: fine rings that spread the light into a cross
                let ring = hash2(vec2<f32>(floor(r * 210.0), 5.0)) - 0.5;
                let tan_dir = rot * vec3<f32>(-dir.y, dir.x, 0.0);
                var c = metal(nn, v, u.tone.rgb, 0.34, ring * 0.8, tan_dir);
                // the lit hub spills onto the wheel around it
                c += u.accent.rgb * u.accent.w * 0.30 * exp(-(r - hb) * 7.0) * (0.6 + 0.8 * u.face.w);
                let shade_in = mix(0.72, 1.0, smoothstep(0.0, 0.05, w - r)) * mix(0.6, 1.0, smoothstep(0.0, 0.035, r - hb));
                c *= shade_in * (1.0 - 0.10 * u.press.z * max(dot(dir, u.press.xy), 0.0));
                let ink = pow(max(print_c.rgb, vec3<f32>(0.0)), vec3<f32>(2.2));
                return mix(c, ink * 1.25, print_c.a);
            }
        }
        // anything printed on the bare case
        var c = metal(rot * n, v, u.metal.rgb, u.metal.w, g, along) * groove;
        if (flat_front) { c = mix(c, pow(max(print_c.rgb, vec3<f32>(0.0)), vec3<f32>(2.2)), print_c.a * 0.85); }
        return c;
    }
    if (n.z < -0.2) {
        // polished steel back, with a few honest scratches and the engraving
        let uv = vec2<f32>(-p.x, -p.y) / (2.0 * h) + vec2<f32>(0.5);
        let eng = textureSampleLevel(tex, smp, uv, 1, 0.0).a;
        let a = p.x * 0.8 + p.y * 0.6;
        let scr = smoothstep(0.985, 1.0, hash2(vec2<f32>(floor(a * 70.0), 1.0))) * smoothstep(0.35, 0.65, fract(p.y * 0.7 + hash2(vec2<f32>(floor(a * 70.0), 2.0))));
        let nn = rot * normalize(n + vec3<f32>(p.x * 0.16 + scr * 0.05, p.y * 0.30 + scr * 0.03, 0.0));
        let steel = vec3<f32>(0.90, 0.905, 0.92);
        let c = steel * env(reflect(-v, nn), 0.12) * 1.15 + vec3<f32>(0.02);
        return mix(c, c * 0.20 + vec3<f32>(0.03), eng);
    }
    // the edge: the same metal, with the seam where the back meets the front
    var c = metal(rot * n, v, u.metal.rgb, u.metal.w, g * 0.4, along);
    c *= 1.0 - 0.6 * smoothstep(0.010, 0.0, abs(p.z + u.body.z * 0.42));
    return c;
}

fn shot(px: vec2<f32>) -> vec4<f32> {
    let rot = mat3x3<f32>(vec3<f32>(u.r0.x, u.r1.x, u.r2.x), vec3<f32>(u.r0.y, u.r1.y, u.r2.y), vec3<f32>(u.r0.z, u.r1.z, u.r2.z));
    let q = vec2<f32>(px.x - u.res.x * 0.5, u.res.y * 0.5 - px.y) / u.res.z;
    let ow = vec3<f32>(0.0, 0.0, EYE);
    let dw = normalize(vec3<f32>(q, -EYE));
    let o = ow * rot;   // = transpose(rot) * ow
    let d = dw * rot;
    var t = EYE - 3.2;
    var hit = false;
    for (var i = 0; i < 56; i++) {
        let s = body_sd(o + d * t);
        if (s < 0.0006) { hit = true; break; }
        t += s;
        if (t > EYE + 3.2) { break; }
    }
    if (hit) {
        let p = o + d * t;
        let e = vec2<f32>(1.0, -1.0) * 0.0009;
        let n = normalize(e.xyy * body_sd(p + e.xyy) + e.yyx * body_sd(p + e.yyx) + e.yxy * body_sd(p + e.yxy) + e.xxx * body_sd(p + e.xxx));
        return vec4<f32>(shade(p, n, dw, rot), 1.0);
    }
    // its shadow on the desktop behind
    let wide = vec2<f32>(dot(u.body.xyz, abs(u.r0.xyz)), dot(u.body.xyz, abs(u.r1.xyz)));
    let sd = sd_rect(q - vec2<f32>(0.0, -0.07), wide - vec2<f32>(0.05), 0.2);
    return vec4<f32>(0.0, 0.0, 0.0, 0.42 * exp(-max(sd, 0.0) * max(sd, 0.0) * 62.0));
}

fn film(x: vec3<f32>) -> vec3<f32> {
    let c = clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    let o = array<vec2<f32>, 4>(vec2<f32>(-0.125, -0.375), vec2<f32>(0.375, -0.125), vec2<f32>(0.125, 0.375), vec2<f32>(-0.375, 0.125));
    var c = vec3<f32>(0.0);
    var a = 0.0;
    for (var k = 0; k < 4; k++) {
        let s = shot(i.uv * u.res.xy + o[k]);
        c += film(s.rgb) * s.a;
        a += s.a;
    }
    if (a < 0.002) { return vec4<f32>(0.0); }
    return vec4<f32>(c / a, a * 0.25);
}
