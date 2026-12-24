// The dial: the cover under glass in a turned metal ring that shows the time, the volume round its left side, and
// what's next fanned out on its right.
struct U {
    res: vec4<f32>,     // width, height, units per pixel, time
    ring: vec4<f32>,    // progress 0..1, volume 0..1, beat, hovered strip (-9: none)
    c: vec4<f32>,       // colour, playing
    fan: vec4<f32>,     // how far the fan has turned (strips), strips there are, angle between two, the strip that stands out
    roll: vec4<f32>,    // a new song: 1 just now .. 0 it's there, from which side
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d_array<f32>;
@group(0) @binding(2) var smp: sampler;
const TAU: f32 = 6.2831853;
const CX: f32 = -0.42;
const R: f32 = 0.62;

/// A cover rolling past behind the glass like a coin, `d` away from the middle.
fn coin(p: vec2<f32>, d: f32, inner: f32, layer: i32) -> vec4<f32> {
    let q = p - vec2<f32>(d, 0.0); let l = length(q); let a = d / inner; let c = cos(a); let s = sin(a);
    let t = vec2<f32>(c * q.x - s * q.y, s * q.x + c * q.y);
    let art = textureSampleLevel(tex, smp, vec2<f32>(t.x, -t.y) / inner * 0.5 + vec2<f32>(0.5), layer, 0.8).rgb;
    return vec4<f32>(art * mix(0.35, 1.0, smoothstep(0.0, 0.06, inner - l)), smoothstep(0.004, -0.004, l - inner));
}
fn over(dst: vec4<f32>, c: vec3<f32>, a: f32) -> vec4<f32> { return vec4<f32>(c * a + dst.rgb * (1.0 - a), a + dst.a * (1.0 - a)); }
fn seg(p: vec2<f32>, a: vec2<f32>) -> f32 { return length(p - a); }

@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    let p = vec2<f32>((i.uv.x - 0.5) * u.res.x, (0.5 - i.uv.y) * u.res.y) * u.res.z - vec2<f32>(CX, 0.0);
    let aa = u.res.z * 1.1;
    let r = length(p);
    var o = vec4<f32>(0.0);
    // its shadow, and light spilling from under it
    o = over(o, u.c.rgb, (0.16 + 0.12 * u.ring.z) * u.c.w * exp(-max(r - R, 0.0) * 7.0) * smoothstep(0.23, 0.0, r - R));
    o = over(o, vec3<f32>(0.0), 0.5 * exp(-max(length(p + vec2<f32>(0.0, 0.05)) - R, 0.0) * 12.0) * step(R, r));

    // what's next, like cards on a wheel
    let ang = atan2(p.y, p.x);
    for (var k = 0; k < i32(u.fan.y); k++) {
        let at = (f32(k) - u.fan.x);
        if (abs(at) > 3.6) { continue; }
        let a = -at * u.fan.z;
        let l = vec2<f32>(p.x * cos(a) + p.y * sin(a), -p.x * sin(a) + p.y * cos(a));
        let here = exp(-pow(f32(k) - u.fan.w, 2.0) * 1.6);    // the very next song is a little bigger
        let big = 0.92 + 0.22 * here + 0.08 * step(abs(f32(k) - u.ring.w), 0.1);
        let x = l.x - (R + 0.13);
        let uv = vec2<f32>(x / (0.92 * big), 0.5 - l.y / (0.135 * big));
        if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) { continue; }
        let t = textureSampleLevel(tex, smp, vec2<f32>(uv.x, (f32(k) + clamp(uv.y, 0.01, 0.99)) / 7.0), 2, 0.4);
        let fade = smoothstep(3.6, 1.9, abs(at)) * (0.66 + 0.38 * max(here, step(abs(f32(k) - u.ring.w), 0.1)));
        o = over(o, vec3<f32>(0.0), 0.30 * smoothstep(0.0, 0.6, t.a) * fade);
        o = over(o, t.rgb, t.a * fade);
    }

    // volume: an arc round the left, from the bottom up
    let va = abs(atan2(p.y, -p.x));
    let vr = abs(r - (R + 0.085));
    let span = 0.88;
    let frac = (atan2(p.y, -p.x) + span) / (2.0 * span);
    if (va < span + 0.1) {
        let line = smoothstep(aa, -aa, vr - 0.0075) * smoothstep(0.0, 0.012, span - va);
        o = over(o, vec3<f32>(1.0), 0.22 * line);
        o = over(o, u.c.rgb, line * step(frac, u.ring.y));
        let ka = -span + 2.0 * span * u.ring.y;
        let knob = seg(p, vec2<f32>(-cos(ka), sin(ka)) * (R + 0.085));
        o = over(o, vec3<f32>(1.0), smoothstep(aa, -aa, knob - 0.019));
    }

    // the ring: brushed metal, lit from above
    let m = smoothstep(aa, -aa, r - R);
    if (m > 0.0) {
        let lathe = 0.5 + 0.5 * sin(r * 900.0);
        let sheen = pow(abs(cos((ang - 1.15) * 1.0)), 6.0) + 0.6 * pow(abs(cos(ang + 0.7)), 14.0);
        var col = vec3<f32>(0.40, 0.385, 0.37) * (0.75 + 0.45 * p.y / R) + vec3<f32>(0.42) * sheen * (0.8 + 0.2 * lathe);
        col = mix(col, vec3<f32>(0.95), smoothstep(0.012, 0.0, abs(r - R + 0.004)) * 0.5);
        o = over(o, col, m);
        let inner = R - 0.055;
        let g = smoothstep(aa, -aa, r - inner);
        if (g > 0.0) {
            let uv = vec2<f32>(p.x, -p.y) / inner * 0.5 + vec2<f32>(0.5);
            var art = textureSampleLevel(tex, smp, uv, 0, 0.6).rgb;
            if (u.roll.x > 0.001) {
                let next = coin(p, 2.03 * inner * u.roll.x * u.roll.y, inner, 0); let old = coin(p, 2.03 * inner * (u.roll.x - 1.0) * u.roll.y, inner, 1);
                art = vec3<f32>(0.03) + u.c.rgb * 0.04; art = mix(art, old.rgb, old.a); art = mix(art, next.rgb, next.a);
            }
            // darker at the foot, for the words
            art *= mix(0.20, 1.0, smoothstep(-0.62, 0.02, p.y / inner)) * 0.96;
            art *= mix(0.45, 1.0, smoothstep(0.0, 0.05, inner - r));
            // time runs round the inside of the glass
            let turn = fract((1.5707963 - ang) / TAU + 1.0);
            let tr = abs(r - (inner - 0.045));
            let line = smoothstep(aa, -aa, tr - 0.0065);
            art = mix(art, vec3<f32>(1.0), 0.28 * line);
            art = mix(art, u.c.rgb, line * step(turn, u.ring.x));
            let ka = 1.5707963 - u.ring.x * TAU;
            art = mix(art, vec3<f32>(1.0), smoothstep(aa, -aa, seg(p, vec2<f32>(cos(ka), sin(ka)) * (inner - 0.045)) - 0.0175));
            // a window reflected in the glass
            let w = p.x * 0.55 + p.y - 0.46;
            art += vec3<f32>(0.055) * smoothstep(0.0, 0.01, w) * smoothstep(0.24, 0.22, w);
            o = over(o, art, g);
        }
    }
    if (o.a < 0.003) { return vec4<f32>(0.0); }
    let side = smoothstep(0.0, 0.02, min(min(i.uv.x, 1.0 - i.uv.x), min(i.uv.y, 1.0 - i.uv.y)));
    return vec4<f32>(o.rgb / o.a, o.a * side);
}
