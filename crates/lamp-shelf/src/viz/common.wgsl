struct V {
    res: vec4<f32>,      // width, height, aspect, time
    now: vec4<f32>,      // bass, mid, high (1 is normal for this song), level 0..1
    beat: vec4<f32>,     // pulse 0..1, beats so far (glides), seconds since the last picture, playing 0..1
    run: vec4<f32>,      // clocks that run faster with: everything, bass, mid, high
    rave: vec4<f32>, show: vec4<f32>, cam: vec4<f32>,   // for scenes that follow the song's highs and lows (see rave.wgsl)
    road: vec4<f32>, gait: vec4<f32>, more: vec4<f32>,
    tune: vec4<f32>,     // set by hand: smoke, lights; how many only jump on every other beat
    hops: array<vec4<f32>, 64>,
    c0: vec4<f32>, c1: vec4<f32>, c2: vec4<f32>,
    spec: array<vec4<f32>, 8>,
    wave: array<vec4<f32>, 32>,
    odds: array<vec4<f32>, 32>, // like hops, for the third sheet of people
    pit: array<vec4<f32>, 34>,  // a rock show's pit, see pit.rs
    say: vec4<f32>,      // words on the big screen: how much, for how long already, the how manieth
    cue: vec4<f32>,      // seconds since they sang of fire, money, lights, jumping
};
@group(0) @binding(0) var<uniform> u: V;
@group(0) @binding(1) var last: texture_2d<f32>;    // the picture before this one
@group(0) @binding(2) var cov: texture_2d<f32>;     // the song's cover
@group(0) @binding(3) var past: texture_2d<f32>;    // the bands over the last seconds: across deep..high, down newest..oldest
@group(0) @binding(4) var smp: sampler;             // clamps
@group(0) @binding(5) var rep: sampler;             // mirrors

/// Kept beside the picture for the next one to read; most scenes don't need it.
var<private> alpha: f32 = 1.0;
const PI: f32 = 3.14159265;
const TAU: f32 = 6.2831853;

/// What's left of a whole number, divided by another. Windows works `%` out with rounding errors: 7.0 % 6.0 isn't quite 1.0 there.
fn rest(a: f32, n: f32) -> f32 { return round(a - n * floor((a + 0.5) / n)); }
fn band(x: f32) -> f32 {
    let k = clamp(x, 0.0, 1.0) * 31.0;
    let i = i32(floor(k)); let j = min(i + 1, 31);
    return mix(u.spec[i / 4][i % 4], u.spec[j / 4][j % 4], smoothstep(0.0, 1.0, k - f32(i)));
}
fn wav(x: f32) -> f32 {
    let k = clamp(x, 0.0, 1.0) * 127.0;
    let i = i32(floor(k)); let j = min(i + 1, 127);
    return mix(u.wave[i / 4][i % 4], u.wave[j / 4][j % 4], k - f32(i));
}
/// The wave as a loop, so its ends meet.
fn ring_wav(x: f32) -> f32 { let t = fract(x); return mix(wav(0.5 + t * 0.5), wav(t * 0.5), t); }
fn rot(a: f32) -> mat2x2<f32> { let c = cos(a); let s = sin(a); return mat2x2<f32>(c, s, -s, c); }
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p); let f = fract(p); let w = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), w.x), mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), w.x), w.y);
}
fn fbm(p0: vec2<f32>) -> f32 {
    var p = p0; var a = 0.5; var s = 0.0;
    for (var i = 0; i < 4; i++) { s += a * noise(p); p = rot(0.6) * p * 2.03 + vec2<f32>(7.1, 3.3); a *= 0.5; }
    return s;
}
/// The song's three colours, going round.
fn pal(x: f32) -> vec3<f32> {
    let t = fract(x) * 3.0;
    if (t < 1.0) { return mix(u.c0.rgb, u.c1.rgb, smoothstep(0.0, 1.0, t)); }
    if (t < 2.0) { return mix(u.c1.rgb, u.c2.rgb, smoothstep(0.0, 1.0, t - 1.0)); }
    return mix(u.c2.rgb, u.c0.rgb, smoothstep(0.0, 1.0, t - 2.0));
}
fn before(uv: vec2<f32>) -> vec3<f32> { return textureSampleLevel(last, rep, uv, 0.0).rgb; }
fn cover(uv: vec2<f32>, blur: f32) -> vec3<f32> { return pow(textureSampleLevel(cov, rep, uv, blur).rgb, vec3<f32>(2.2)); }
/// Fades by the same amount whatever the frame rate.
fn keep(per_second: f32) -> f32 { return pow(per_second, u.beat.z); }
fn glow(d: f32, r: f32) -> f32 { return r * r / (d * d + r * r); }

@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    // p: middle is 0, up is up, the height is -0.5..0.5
    let p = vec2<f32>((i.uv.x - 0.5) * u.res.z, 0.5 - i.uv.y);
    let c = draw(i.uv, p);
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(24.0)), alpha);
}
