// What every pass of the drift film knows. x runs along the road, y away from the phone, z up; the phone is at (0, 0, eye).
struct D {
    cam: vec4<f32>,      // round, up, tilt, tan of half the height
    pan: vec4<f32>,      // the same three, a picture ago; aspect
    phone: vec4<f32>,    // width and height of the phone's picture, time, pictures so far
    look: vec4<f32>,     // focus blur, exposure, how rough the coding is, 1 for a whole new picture
    car: vec4<f32>,      // x, y, round, up
    sit: vec4<f32>,      // roll, pitch, steering, brake lights
    roll: vec4<f32>,     // front wheels, rear wheels, how fast each turns
    mood: vec4<f32>,     // hazard lights, how wild, beat, eye height
    was: vec4<f32>,      // the car on the picture before (across, up), 1 while it's going over
    tune: vec4<f32>,     // set by hand: the truck's contrast and brightness; 0 by day, 1 at night
};
@group(0) @binding(0) var<uniform> d: D;
@group(0) @binding(1) var smp: sampler;             // clamps
@group(0) @binding(2) var rep: sampler;             // goes round
@group(0) @binding(3) var far_: texture_2d<f32>;
@group(0) @binding(4) var ground: texture_2d_array<f32>;
@group(0) @binding(5) var marks: texture_2d<f32>;
@group(0) @binding(6) var coat: texture_2d_array<f32>;
@group(0) @binding(7) var dark_: texture_2d<f32>;     // the same place at night (made by tools/crowd/dusk.py)
const PI: f32 = 3.14159265;
const TAU: f32 = 6.2831853;
const SUN: vec3<f32> = vec3<f32>(0.55, -0.46, 0.697);
const SUNLIGHT: vec3<f32> = vec3<f32>(3.05, 2.72, 2.22);
fn sky(z: f32) -> vec3<f32> { return mix(mix(vec3<f32>(0.92, 0.86, 0.78), vec3<f32>(0.60, 0.68, 0.80), smoothstep(0.0, 0.7, z)), mix(vec3<f32>(0.022, 0.018, 0.016), vec3<f32>(0.004, 0.005, 0.009), smoothstep(0.0, 0.3, z)), d.tune.z); }
// At night there's only what lamps give: the cars parked on this side of the road, those over there, and the truck's own.
const LAMP: vec3<f32> = vec3<f32>(1.0, 0.95, 0.84);
/// Where most of the light comes from: the sun, or the cars behind whoever films.
fn from_() -> vec3<f32> { return normalize(mix(SUN, vec3<f32>(0.34, -0.90, 0.27), d.tune.z)); }
/// How much of that gets there: they don't stand everywhere.
fn near_(g: vec2<f32>) -> f32 { return (0.22 + 2.1 * noise(vec2<f32>(g.x * 0.075 + 3.0, 0.5)) * noise(vec2<f32>(g.x * 0.19, 2.5))) * exp(-max(g.y - 30.0, 0.0) / 60.0); }
fn key_(g: vec2<f32>) -> vec3<f32> { return mix(SUNLIGHT, LAMP * 0.95 * near_(g), d.tune.z); }
/// The truck's headlamps, and the red behind it.
fn beams(p: vec3<f32>) -> vec3<f32> {
    let nose = vec2<f32>(cos(d.car.z), sin(d.car.z)); let a = p - vec3<f32>(d.car.xy + nose * 2.2, 0.85 + d.car.w); let r = length(a) + 0.01; let ahead = dot(a.xy, nose) / max(length(a.xy), 0.01);
    // dipped: little of it goes up
    let lit = smoothstep(0.78, 0.985, ahead) * mix(0.14, 1.0, smoothstep(0.05, -0.015, a.z / r)) * 60.0 / (r * r + 26.0);
    let b = p - vec3<f32>(d.car.xy - nose * 2.65, 0.95 + d.car.w); let q = length(b) + 0.01; let red = smoothstep(-0.2, 0.7, -dot(b.xy, nose) / q) * (0.10 + 0.75 * d.sit.w) / (q * q + 0.7); let amber = d.mood.x * 0.35 / (min(q * q, r * r) + 0.8);
    return (LAMP * lit + vec3<f32>(1.0, 0.05, 0.02) * red + vec3<f32>(1.0, 0.36, 0.04) * amber) * d.tune.z;
}
/// The picture of the night: what's nearly white in it is far brighter than that.
fn night_(c: vec3<f32>) -> vec3<f32> { let l = pow(c, vec3<f32>(2.2)); let m = max(l.r, max(l.g, max(l.b, 1e-5))); let k = max(m, select(m, 0.80 - 3.2 * log(1.0 - (min(m, 0.99) - 0.80) / 0.20), m > 0.80)); return l * k / m * (1.0 + 0.45 * d.mood.z * d.mood.y); }
struct Eye { right: vec3<f32>, up: vec3<f32>, ahead: vec3<f32> };
fn eye(a: vec3<f32>) -> Eye {
    let ahead = vec3<f32>(sin(a.x) * cos(a.y), cos(a.x) * cos(a.y), sin(a.y)); let r0 = vec3<f32>(cos(a.x), -sin(a.x), 0.0); let u0 = cross(r0, ahead);
    return Eye(r0 * cos(a.z) + u0 * sin(a.z), u0 * cos(a.z) - r0 * sin(a.z), ahead);
}
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p); let f = fract(p); let w = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), w.x), mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), w.x), w.y);
}
fn fbm(p0: vec2<f32>) -> f32 { var p = p0; var a = 0.5; var s = 0.0; for (var i = 0; i < 4; i++) { s += a * noise(p); p = p * 2.03 + vec2<f32>(7.1, 3.3); a *= 0.5; } return s; }
fn sq(c: vec3<f32>) -> vec3<f32> { return pow(c, vec3<f32>(2.2)); }

/// Where something is on the picture the sun has of the truck: across, up, and how close to it.
fn to_sun(p: vec3<f32>) -> vec3<f32> { let q = p - vec3<f32>(d.car.xy, 0.9); let f = from_(); let r = normalize(vec3<f32>(-f.y, f.x, 0.0)); return vec3<f32>(dot(q, r), dot(q, cross(f, r)), dot(q, f)); }
const REACH: f32 = 3.5;
/// 1 where the sun gets past the truck.
fn sunny(t: texture_2d<f32>, p: vec3<f32>, bias: f32, wide: f32) -> f32 {
    let s = to_sun(p); if (max(abs(s.x), abs(s.y)) > REACH - 0.1) { return 1.0; } let at = vec2<f32>(s.x, -s.y) / REACH * 512.0 + 512.0; var lit = 0.0;
    for (var k = 0; k < 12; k++) { let a = f32(k) * 2.39996; let o = vec2<f32>(cos(a), sin(a)) * sqrt((f32(k) + 0.5) / 12.0) * wide; let m = textureLoad(t, vec2<i32>(at + o), 0); lit += select(1.0, 0.0, m.a > 0.5 && m.r > s.z + bias) / 12.0; }
    return lit;
}
