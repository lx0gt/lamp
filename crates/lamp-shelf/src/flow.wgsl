// Covers floating in the lamp's light: cover flow, stack, vinyl, polaroid, solo.
struct Cover {
    pos: vec4<f32>,    // centre x, y, z; size
    look: vec4<f32>,   // yaw, opacity, brightness, picture
    kind: vec4<f32>,   // 0 cover, 1 vinyl, 2 polaroid; spin; roll; corner
};
struct U {
    res: vec4<f32>,    // width, height, units per pixel, covers
    accent: vec4<f32>, // colour, beat
    extra: vec4<f32>,  // reflection, ring opacity, playing, time
    c: array<Cover, 12>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d_array<f32>;
@group(0) @binding(2) var smp: sampler;

const EYE: f32 = 4.2;

fn over(dst: vec4<f32>, c: vec3<f32>, a: f32) -> vec4<f32> {
    return vec4<f32>(c * a + dst.rgb * (1.0 - a), a + dst.a * (1.0 - a));   // premultiplied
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
            if (kind == 3) {
                let di = sd_rect(lr, vec2<f32>(0.5), 0.004);
                let ribs = 0.5 + 0.5 * sin(lr.y * 210.0);
                var tray = vec3<f32>(0.035, 0.034, 0.036) + vec3<f32>(0.05) * ribs * smoothstep(-0.548, -0.556, lr.x) * smoothstep(-0.612, -0.604, lr.x);
                tray += vec3<f32>(0.20) * smoothstep(0.004, 0.0, abs(lr.x + 0.535)) + vec3<f32>(0.12) * smoothstep(0.003, 0.0, abs(lr.x + 0.508));
                col = mix(tray, col, smoothstep(aa, -aa, di));
                // the two little tabs that hold the booklet, and light caught in the plastic's edges
                let tab = min(sd_rect(vec2<f32>(lr.x - 0.485, abs(lr.y) - 0.27), vec2<f32>(0.018, 0.045), 0.016), 1.0);
                col = mix(col, col * 0.75 + vec3<f32>(0.14), smoothstep(aa, -aa, tab));
                col += vec3<f32>(0.30) * smoothstep(0.006, 0.0, abs(d + 0.007));
                let g2 = lr.x - lr.y * 0.45 + sin(yaw) * 1.1 - 0.12;
                col += vec3<f32>(0.075) * smoothstep(0.0, 0.012, g2) * smoothstep(0.20, 0.185, g2) + vec3<f32>(0.045) * smoothstep(0.24, 0.252, g2) * smoothstep(0.30, 0.29, g2);
            }
            // a sheet of light slides over glossy card as it turns
            let g = lr.x * 0.8 + lr.y * 0.6 - sin(yaw) * 1.3 - 0.35;
            col += vec3<f32>(0.10) * exp(-g * g * 9.0) * (1.0 - 0.6 * step(0.5, f32(kind)));
            // lit rim
            col += vec3<f32>(0.16) * smoothstep(0.010, 0.0, abs(d + 0.005)) * smoothstep(-0.1, 0.5, lr.y);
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
