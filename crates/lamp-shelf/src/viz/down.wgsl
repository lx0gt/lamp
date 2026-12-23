// Half the size of the one before; the first keeps only what's bright enough to spill.
struct F { k: vec4<f32> };
@group(0) @binding(0) var<uniform> f: F;
@group(0) @binding(1) var a: texture_2d<f32>;
@group(0) @binding(2) var b: texture_2d<f32>;
@group(0) @binding(3) var s: sampler;
@group(0) @binding(4) var g: texture_2d<f32>;
fn bright(c: vec3<f32>, first: f32) -> vec3<f32> {
    return mix(c, min(max(c - vec3<f32>(0.65), vec3<f32>(0.0)), vec3<f32>(14.0)), first);
}
@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(a));
    let first = step(f.k.z - 0.5, size.y);
    let t = 1.0 / size;
    var c = bright(textureSampleLevel(a, s, i.uv, 0.0).rgb, first) * 4.0;
    for (var k = 0; k < 4; k++) {
        let q = vec2<f32>(f32(k % 2) * 2.0 - 1.0, f32(k / 2) * 2.0 - 1.0);
        c += bright(textureSampleLevel(a, s, i.uv + q * t, 0.0).rgb, first) * 2.0;
        c += bright(textureSampleLevel(a, s, i.uv + select(vec2<f32>(q.x, 0.0), vec2<f32>(0.0, q.x), k > 1) * 2.0 * t, 0.0).rgb, first);
    }
    return vec4<f32>(c / 16.0, 1.0);
}
