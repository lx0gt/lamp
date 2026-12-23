struct F { k: vec4<f32> };   // fade from the old one, width, height, 0
@group(0) @binding(0) var<uniform> f: F;
@group(0) @binding(1) var a: texture_2d<f32>;
@group(0) @binding(2) var b: texture_2d<f32>;
@group(0) @binding(3) var s: sampler;
@group(0) @binding(4) var glow: texture_2d<f32>;
@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    var c = textureSampleLevel(a, s, i.uv, 0.0).rgb;
    // light spills round bright things
    c += textureSampleLevel(glow, s, i.uv, 0.0).rgb * 0.8;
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
