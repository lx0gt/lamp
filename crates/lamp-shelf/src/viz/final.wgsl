struct F { k: vec4<f32> };   // fade from the old one, width, height, 0
@group(0) @binding(0) var<uniform> f: F;
@group(0) @binding(1) var a: texture_2d<f32>;
@group(0) @binding(2) var b: texture_2d<f32>;
@group(0) @binding(3) var s: sampler;
@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    var c = textureSampleLevel(a, s, i.uv, 0.0).rgb;
    // light spills round bright things
    let px = 1.0 / f.k.yz;
    var h = vec3<f32>(0.0);
    for (var k = 0; k < 16; k++) {
        let r = sqrt((f32(k) + 0.5) / 16.0) * f.k.z * 0.035;
        let t = f32(k) * 2.3999632;
        h += max(textureSampleLevel(a, s, i.uv + vec2<f32>(cos(t), sin(t)) * r * px, 0.0).rgb - vec3<f32>(0.65), vec3<f32>(0.0));
    }
    c += h / 16.0 * 0.8;
    if (f.k.x < 1.0) { c = mix(textureSampleLevel(b, s, i.uv, 0.0).rgb, c, smoothstep(0.0, 1.0, f.k.x)); }
    let v = i.uv - 0.5;
    c *= 1.0 - 0.55 * dot(v, v);
    // film-like shoulder that keeps the colour in bright parts
    let m = max(max(c.r, c.g), max(c.b, 1e-4));
    let q = 1.0 - exp(-m * 1.25);
    var o = mix(c / m * q, vec3<f32>(q), 0.35 * smoothstep(1.2, 6.0, m));
    o = pow(max(o, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(o + (hash2(i.uv * f.k.yz) - 0.5) / 255.0, 1.0);
}
