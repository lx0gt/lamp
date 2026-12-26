// What an old phone makes of it: a small sensor that clips, sharpens far too much and can't hold its focus. Out comes Y, U, V.
@group(1) @binding(0) var world: texture_2d<f32>;
@group(1) @binding(1) var none1: texture_2d<f32>;
@group(1) @binding(2) var none2: texture_2d<f32>;
fn see(uv0: vec2<f32>) -> vec3<f32> {
    // it reads its picture line by line: a fast swing leans everything
    let swing = (d.cam.xy - d.pan.xy); var uv = uv0; uv.x += (uv.y - 0.5) * swing.x / (2.0 * d.cam.w * d.pan.w) * 0.85; uv.y += (uv.y - 0.5) * swing.y / (2.0 * d.cam.w) * 0.85;
    // hot air between here and there
    let h = vec2<f32>(uv.x * d.pan.w, uv.y) * vec2<f32>(9.0, 26.0) + vec2<f32>(d.phone.z * 0.7, d.phone.z * 2.6); uv += (vec2<f32>(noise(h), noise(h + 40.0)) - 0.5) * vec2<f32>(2.4, 3.0) / d.phone.xy + (vec2<f32>(noise(h * 2.7), noise(h * 2.7 + 17.0)) - 0.5) * vec2<f32>(1.6, 1.6) / d.phone.xy; return textureSampleLevel(world, smp, uv, 0.0).rgb;
}
fn tone(c0: vec3<f32>) -> vec3<f32> {
    // (at night it turns everything up, and the black goes grey)
    var c = c0 * d.look.y * mix(vec3<f32>(1.03, 1.0, 0.95), vec3<f32>(1.55, 1.60, 1.62), d.tune.z) + mix(vec3<f32>(0.022, 0.021, 0.021), vec3<f32>(0.022, 0.021, 0.021), d.tune.z); let l = dot(c, vec3<f32>(0.3, 0.59, 0.11)); c = max(mix(vec3<f32>(l), c, 1.02), vec3<f32>(0.0));
    // little room between dark and burnt out
    c = c / (1.0 + 0.10 * c); c = pow(min(c, vec3<f32>(1.0)), vec3<f32>(0.4545)); return mix(c, c * c * (3.0 - 2.0 * c), 0.42 - 0.27 * d.tune.z);
}
fn yuv(c: vec3<f32>) -> vec3<f32> { let y = dot(c, vec3<f32>(0.299, 0.587, 0.114)); return vec3<f32>(y, (c.b - y) * 0.564, (c.r - y) * 0.713); }
@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    let px = 1.0 / d.phone.xy; let blur = 0.55 + d.look.x * 2.6; var c = vec3<f32>(0.0); var wide = vec3<f32>(0.0);
    for (var k = 0; k < 8; k++) { let a = TAU * (f32(k) + 0.5) / 8.0; let o = vec2<f32>(cos(a), sin(a)); c += see(i.uv + o * px * blur * 0.62) / 8.0; wide += see(i.uv + o * px * (1.45 + blur)) / 8.0; }
    var y = yuv(tone(c)); let w = yuv(tone(wide)); y.x += (y.x - w.x) * 0.78 * (1.0 - 0.6 * clamp(d.look.x, 0.0, 1.0));
    // colour comes from fewer, noisier dots
    let cell = floor(i.uv * d.phone.xy * 0.5); let t = fract(d.phone.z * 7.13) * 91.0; let dim = (1.0 - smoothstep(0.1, 0.7, y.x)) * (1.0 + 0.3 * d.tune.z); y.x += (hash2(i.uv * d.phone.xy + t) - 0.5) * (0.028 + 0.05 * dim); y = vec3<f32>(y.x, mix(y.yz, w.yz, 0.55) * 0.92 + (vec2<f32>(hash2(cell + t * 1.3), hash2(cell + t * 1.7 + 40.0)) - 0.5) * (0.020 + 0.045 * dim) * (1.0 - 0.7 * d.tune.z));
    let v = i.uv - 0.5; y.x *= 1.0 - 0.34 * dot(v, v); return vec4<f32>(clamp(y.x, 0.0, 1.0), y.y, y.z, 1.0);
}
