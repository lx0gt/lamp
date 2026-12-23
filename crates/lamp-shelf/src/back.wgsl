// Behind immersive mode: the song's cover filling the wall, and its light running round the edge of the screen.
struct U {
    res: vec4<f32>,     // width, height, logical pixels per picture pixel, time
    now: vec4<f32>,     // picture now, picture before, crossfade, brightness of the picture
    mood: vec4<f32>,    // energy, pulse, edge light 0..1, drift
    c0: vec4<f32>,
    c1: vec4<f32>,
    frame: vec4<f32>,   // the light runs round this box: x, y, w, h (logical)
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d_array<f32>;
@group(0) @binding(2) var smp: sampler;

fn lin(c: vec3<f32>) -> vec3<f32> { return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2)); }

/// The cover, filling the screen, a little out of focus and never quite still.
fn wall(uv: vec2<f32>, layer: i32) -> vec3<f32> {
    let aspect = u.res.x / u.res.y;
    let t = u.mood.w;
    let zoom = 0.90 - 0.05 * sin(t * 0.21);
    var p = (uv - 0.5) * vec2<f32>(1.0, 1.0 / aspect) * zoom + vec2<f32>(0.5 + 0.022 * sin(t * 0.17), 0.44 + 0.028 * cos(t * 0.13));
    var s = vec3<f32>(0.0);
    for (var k = 0; k < 10; k++) {
        let r = sqrt((f32(k) + 0.5) / 10.0) * 0.0062;
        let a = f32(k) * 2.3999632;
        s += lin(textureSampleLevel(tex, smp, p + vec2<f32>(cos(a), sin(a)) * r, layer, 1.6).rgb);
    }
    return s / 10.0;
}

/// Slow swells along the edge. Only wide, smooth waves: nothing in it can flicker.
fn swell(s: f32, t: f32) -> f32 {
    return 0.5 + 0.22 * sin(s * 12.566 + t * 0.55) + 0.16 * sin(s * 25.133 - t * 0.38 + 1.7) + 0.12 * sin(s * 43.98 + t * 0.71 + 4.1);
}

@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    let layer = i32(u.now.x + 0.5);
    var c = wall(i.uv, layer);
    if (u.now.z < 1.0) { c = mix(wall(i.uv, i32(u.now.y + 0.5)), c, u.now.z); }
    // dim enough to read on, darker toward the bottom where the controls are
    let v = (i.uv - 0.5) * vec2<f32>(1.25, 1.0);
    c *= u.now.w * mix(1.0, 0.42, smoothstep(0.12, 0.75, length(v))) * mix(1.0, 0.45, smoothstep(0.55, 1.0, i.uv.y));

    let on = u.mood.z;
    if (on > 0.001) {
        let px = i.uv * u.res.xy * u.res.z - u.frame.xy;
        let half = u.frame.zw * 0.5;
        let q = px - half;
        let d = -sd_rect(q, half, 16.0);                         // how far inside the edge, in logical pixels
        if (d > -1.0) {
            // once round the edge, 0..1, from the top left
            let e = abs(q) - half;
            var s: f32;
            let per = 2.0 * (u.frame.z + u.frame.w);
            // measured along the inset edge, so it meets itself at the corners at any depth
            let inset = max(-max(e.x, e.y), 0.0);
            let m = (px - inset) / max(u.frame.zw - 2.0 * inset, vec2<f32>(1.0)) * u.frame.zw;
            if (e.x > e.y) { s = select(per - m.y, u.frame.z + m.y, q.x > 0.0); }
            else { s = select(m.x, u.frame.z * 2.0 + u.frame.w - m.x, q.y > 0.0); }
            s = s / per;
            let t = u.mood.w;
            let w = swell(s, t);
            let push = 0.55 + 0.45 * u.mood.x + 0.28 * u.mood.y;
            let tint = mix(u.c0.rgb, u.c1.rgb, 0.5 + 0.5 * sin(s * 6.2832 + t * 0.16));
            let reach = (7.0 + 20.0 * w) * push;
            let deep = max(d, 0.0);
            var glow = tint * (1.25 * exp(-deep / reach) + 0.13 * exp(-deep / (reach * 3.6)));
            glow += mix(tint, vec3<f32>(1.0), 0.72) * 1.5 * exp(-deep * deep / (2.5 + 16.0 * w * w)) * (0.20 + 1.1 * w * w) * push;
            // sparks lift off it and fade on their way in
            for (var row = 0; row < 2; row++) {
                let cell = 46.0 + 19.0 * f32(row);
                let along = s * per / cell;
                for (var k = -1; k <= 1; k++) {
                    let id = floor(along) + f32(k);
                    let h1 = hash2(vec2<f32>(id, 3.0 + f32(row)));
                    let life = fract(h1 * 7.3 + t * (0.035 + 0.05 * hash2(vec2<f32>(id, 9.0))));
                    let pos = vec2<f32>((id + 0.2 + 0.6 * hash2(vec2<f32>(id, 5.0))) * cell + 7.0 * sin(t * 0.4 + h1 * 6.0), 5.0 + life * (46.0 + 40.0 * h1));
                    let o = vec2<f32>(s * per, deep) - pos;
                    let size = 0.9 + 1.0 * hash2(vec2<f32>(id, 11.0));
                    let bright = sin(life * 3.14159) * (0.35 + 0.65 * u.mood.x) * step(0.35, h1);
                    glow += mix(tint, vec3<f32>(1.0), 0.6) * bright * (1.6 * exp(-dot(o, o) / (size * size)) + 0.20 * exp(-dot(o, o) / (size * size * 16.0)));
                }
            }
            c += glow * on * smoothstep(-1.0, 0.5, d);
        }
    }
    // a soft shoulder instead of clipping, and grain finer than one step of brightness against banding
    let o = pow(1.0 - exp(-c * 1.35), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(o + (hash2(i.uv * u.res.xy) - 0.5) / 255.0, 1.0);
}
