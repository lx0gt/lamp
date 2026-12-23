// This size of glow with all the wider ones under it.
@group(0) @binding(1) var a: texture_2d<f32>;
@group(0) @binding(3) var s: sampler;
@group(0) @binding(4) var g: texture_2d<f32>;
@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(g));
    var c = vec3<f32>(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            c += textureSampleLevel(g, s, i.uv + vec2<f32>(f32(x), f32(y)) * t, 0.0).rgb * f32((2 - abs(x)) * (2 - abs(y)));
        }
    }
    return vec4<f32>(mix(textureSampleLevel(a, s, i.uv, 0.0).rgb, c / 16.0, 0.58), 1.0);
}
