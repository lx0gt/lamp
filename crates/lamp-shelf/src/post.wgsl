// lamp shelf: blur (for the room behind a held record, and bloom) and the final look.
// Looks: 0 = clean, 1 = VHS camcorder, 2 = early digicam (CCD, ~2004).

struct Post {
    res: vec4<f32>,     // width, height, 1/width, 1/height
    misc: vec4<f32>,    // time, open amount, look, strength
    blur: vec4<f32>,    // blur direction x, y (in texels of the source), unused, unused
};

@group(0) @binding(0) var<uniform> p: Post;
@group(0) @binding(1) var scene_tex: texture_2d<f32>;
@group(0) @binding(2) var blur_tex: texture_2d<f32>;
@group(0) @binding(3) var fg_tex: texture_2d<f32>;
@group(0) @binding(4) var smp: sampler;
@group(0) @binding(5) var wide_tex: texture_2d<f32>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> VOut {
    var o: VOut;
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return o;
}

// 9-tap gaussian along one direction (linear-sampled, so it covers ~17 texels)
@fragment
fn fs_blur(i: VOut) -> @location(0) vec4<f32> {
    let d = p.blur.xy;
    let w = array<f32, 5>(0.2270270, 0.1945946, 0.1216216, 0.0540540, 0.0162162);
    let o = array<f32, 5>(0.0, 1.3846153, 3.2307692, 5.0769230, 6.5);
    var c = textureSampleLevel(scene_tex, smp, i.uv, 0.0) * w[0];
    for (var k = 1; k < 5; k++) {
        c += textureSampleLevel(scene_tex, smp, i.uv + d * o[k], 0.0) * w[k];
        c += textureSampleLevel(scene_tex, smp, i.uv - d * o[k], 0.0) * w[k];
    }
    return c;
}

/// The lens: every point out of focus spreads into a disc, those in front over what's behind them but not the other way
/// round. blur: what distance is sharp, how fast it goes, how big at most (pixels).
fn spread(away: f32) -> f32 {
    return min(abs(away - p.blur.x) / away * p.blur.y, p.blur.z);
}
@fragment
fn fs_lens(i: VOut) -> @location(0) vec4<f32> {
    let mid = textureSampleLevel(scene_tex, smp, i.uv, 0.0);
    let own = spread(max(mid.a, 0.05));
    var c = mid.rgb;
    var n = 1.0;
    const N = 54;
    for (var k = 1; k <= N; k++) {
        let r = sqrt(f32(k) / f32(N)) * p.blur.z;
        let a = f32(k) * 2.3999632;
        let s = textureSampleLevel(scene_tex, smp, i.uv + vec2<f32>(cos(a), sin(a)) * r * p.res.zw, 0.0);
        var size = spread(max(s.a, 0.05));
        if (s.a > mid.a + 0.02) { size = min(size, own * 1.6); }
        let m = smoothstep(r - 0.7, r + 0.7, size);
        c += mix(c / n, min(s.rgb, vec3<f32>(6.0)), m);
        n += 1.0;
    }
    return vec4<f32>(c / n, mid.a);
}

fn h(p2: vec2<f32>) -> f32 {
    return fract(sin(dot(p2, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

fn aces(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51; let b = 0.03; let c = 2.43; let d = 0.59; let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

/// Tone-mapped, as the eye (or a tape) sees it: looks are mixed in this space.
fn disp(x: vec3<f32>) -> vec3<f32> {
    return pow(aces(x), vec3<f32>(1.0 / 2.2));
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

fn to_yiq(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(c, vec3<f32>(0.299, 0.587, 0.114)), dot(c, vec3<f32>(0.596, -0.274, -0.322)), dot(c, vec3<f32>(0.211, -0.523, 0.312)));
}
fn from_yiq(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(c.x + 0.956 * c.y + 0.621 * c.z, c.x - 0.272 * c.y - 0.647 * c.z, c.x - 1.106 * c.y + 1.703 * c.z);
}

/// Everything in linear HDR: the room through a real lens (soft where it's out of focus, and all of it when a record
/// is held up), light blooming off the lamp and the sign, and the held record on top.
fn hdr_at(uv: vec2<f32>) -> vec3<f32> {
    let open = p.misc.y;
    let sharp = textureSampleLevel(scene_tex, smp, uv, 0.0);
    let soft = textureSampleLevel(blur_tex, smp, uv, 0.0);
    let wide = textureSampleLevel(wide_tex, smp, uv, 0.0).rgb;
    var c = mix(sharp.rgb, soft.rgb, smoothstep(0.0, 0.5, open));
    c = mix(c, wide, 0.45 * smoothstep(0.3, 1.0, open));
    c *= mix(1.0, 0.50, smoothstep(0.0, 1.0, open));
    c += (max(soft.rgb - vec3<f32>(0.9), vec3<f32>(0.0)) * 0.30 + wide * 0.075) * mix(1.0, 0.5, open);
    let fg = textureSampleLevel(fg_tex, smp, uv, 0.0);
    return c * (1.0 - fg.a) + fg.rgb;
}

fn barrel(uv: vec2<f32>, k: f32) -> vec2<f32> {
    let aspect = p.res.x / p.res.y;
    var c = (uv - 0.5) * vec2<f32>(aspect, 1.0);
    let r2 = dot(c, c);
    c = c * (1.0 + k * r2) / (1.0 + k * 0.215 * (aspect * aspect + 1.0));
    return c / vec2<f32>(aspect, 1.0) + 0.5;
}

@fragment
fn fs_post(i: VOut) -> @location(0) vec4<f32> {
    let t = p.misc.x;
    let look = i32(p.misc.z + 0.5);
    let k = p.misc.w; // strength 0..1
    let px = p.res.zw;
    var uv = i.uv;
    var col: vec3<f32>;

    if (look == 1) {
        // ---- VHS camcorder ----
        uv = barrel(uv, 0.16 * k);
        // tape wobble: slow wave + a little per-line jitter
        let line = floor(uv.y * p.res.y);
        uv.x += (sin(uv.y * 9.0 + t * 1.7) * 0.0009 + (h(vec2<f32>(line, floor(t * 30.0))) - 0.5) * 0.0006) * k;
        // head-switching band at the bottom of the frame
        let band = smoothstep(0.965, 0.985, uv.y);
        uv.x += band * (0.012 + 0.01 * sin(t * 40.0 + uv.y * 300.0)) * k;
        // chromatic aberration, wider toward the edges
        let ca = (uv - 0.5) * 0.006 * k + vec2<f32>(0.0012 * k, 0.0);
        let rgb = vec3<f32>(hdr_at(uv + ca).r, hdr_at(uv).g, hdr_at(uv - ca).b);
        var y = to_yiq(disp(rgb * 1.05));
        // colour bleeds sideways: tape keeps much less colour detail than brightness
        var chroma = vec2<f32>(0.0);
        for (var s = -4; s <= 4; s++) {
            chroma += to_yiq(disp(hdr_at(uv + vec2<f32>(f32(s) * 1.5 * px.x + 2.0 * px.x, 0.0)))).yz;
        }
        y = vec3<f32>(y.x, chroma / 9.0 * 0.82);
        // sharpening halo on brightness (camcorders over-sharpened)
        let yl = luma(disp(hdr_at(uv - vec2<f32>(2.0 * px.x, 0.0))));
        let yr = luma(disp(hdr_at(uv + vec2<f32>(2.0 * px.x, 0.0))));
        y.x += (y.x - (yl + yr) * 0.5) * 0.42 * k;
        col = from_yiq(y);
        // lifted blacks, a slight warm-green cast
        col = col * vec3<f32>(0.99, 0.98, 0.94) * 0.94 + vec3<f32>(0.040, 0.034, 0.052);
        // scanlines and tape noise
        let sl = 0.5 + 0.5 * sin(i.uv.y * p.res.y * 3.14159);
        col *= mix(1.0, 0.90 + 0.10 * sl, k);
        let n = h(i.uv * p.res.xy + vec2<f32>(t * 91.0, t * 37.0));
        col += (n - 0.5) * 0.075 * k;
        // rare white dropouts streaking across a line
        let dl = floor(i.uv.y * p.res.y * 0.5);
        let ds = vec2<f32>(dl * 0.37, floor(t * 24.0));
        let dx = i.uv.x - h(ds + 3.1);
        let drop = step(0.9994, h(ds)) * step(0.0, dx) * smoothstep(0.02 + 0.10 * h(ds + 7.7), 0.0, dx);
        col = mix(col, vec3<f32>(0.9), drop * k);
        col = mix(col, col * 0.6 + vec3<f32>(n * 0.25), band * k);
    } else if (look == 2) {
        // ---- early digicam ----
        uv = barrel(uv, 0.09 * k);
        let ca = (uv - 0.5) * 0.0028 * k;
        var lin = vec3<f32>(hdr_at(uv + ca).r, hdr_at(uv).g, hdr_at(uv - ca).b);
        // bloomy, blown highlights from a small sensor
        let glow = textureSampleLevel(blur_tex, smp, uv, 0.0).rgb;
        let open = p.misc.y;
        let over = max(luma(glow) - 0.42, 0.0) / max(luma(glow), 0.001);
        let clear = 1.0 - textureSampleLevel(fg_tex, smp, uv, 0.0).a; // no glow through a held record
        lin += glow * over * 1.1 * k * clear * mix(1.0, 0.3, open);
        lin *= 1.18; // auto-exposure ran bright
        col = disp(lin);
        // cool auto white balance, punchy saturation, crunchy contrast
        col *= mix(vec3<f32>(1.0), vec3<f32>(0.93, 1.0, 1.09), k);
        let l = luma(col);
        col = mix(vec3<f32>(l), col, 1.0 + 0.22 * k);
        col = mix(col, smoothstep(vec3<f32>(0.0), vec3<f32>(1.0), col), 0.45 * k);
        // jpeg: colour smeared inside 8×8 blocks
        let blk = (floor(i.uv * p.res.xy / 8.0) + 0.5) * 8.0 * px;
        let bc = disp(hdr_at(barrel(blk, 0.09 * k)) * 1.18) * vec3<f32>(0.93, 1.0, 1.09);
        let yq = to_yiq(col);
        col = from_yiq(vec3<f32>(yq.x, mix(yq.yz, to_yiq(bc).yz, 0.35 * k)));
        // sensor noise, coloured
        let n = vec3<f32>(h(i.uv * p.res.xy + t), h(i.uv * p.res.xy + t + 1.3), h(i.uv * p.res.xy + t + 2.7)) - 0.5;
        col += n * 0.055 * k;
    } else {
        col = disp(hdr_at(uv));
        col += (h(i.uv * p.res.xy + t) - 0.5) * 0.014;
    }

    // vignette (lens fall-off), stronger on the cheap lenses
    let vstr = select(select(0.30, 0.5, look == 2), 0.40, look == 1);
    let d = distance(i.uv, vec2<f32>(0.5));
    col *= 1.0 - vstr * smoothstep(0.35, 0.85, d);
    // outside the bent picture: black, like the edge of a lens
    if (uv.x < -0.03 || uv.x > 1.03 || uv.y < -0.01 || uv.y > 1.01) {
        col = vec3<f32>(0.0);
    }
    return vec4<f32>(pow(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2)), 1.0);
}
