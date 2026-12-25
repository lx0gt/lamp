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
    tune: vec4<f32>,     // set by hand: the truck's contrast and brightness
};
@group(0) @binding(0) var<uniform> d: D;
@group(0) @binding(1) var smp: sampler;             // clamps
@group(0) @binding(2) var rep: sampler;             // goes round
@group(0) @binding(3) var far_: texture_2d<f32>;
@group(0) @binding(4) var ground: texture_2d_array<f32>;
@group(0) @binding(5) var marks: texture_2d<f32>;
@group(0) @binding(6) var coat: texture_2d_array<f32>;
const PI: f32 = 3.14159265;
const TAU: f32 = 6.2831853;
const SUN: vec3<f32> = vec3<f32>(0.55, -0.46, 0.697);
const SUNLIGHT: vec3<f32> = vec3<f32>(3.05, 2.72, 2.22);
fn sky(z: f32) -> vec3<f32> { return mix(vec3<f32>(0.92, 0.86, 0.78), vec3<f32>(0.60, 0.68, 0.80), smoothstep(0.0, 0.7, z)); }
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
fn to_sun(p: vec3<f32>) -> vec3<f32> { let q = p - vec3<f32>(d.car.xy, 0.9); let r = normalize(vec3<f32>(-SUN.y, SUN.x, 0.0)); return vec3<f32>(dot(q, r), dot(q, cross(SUN, r)), dot(q, SUN)); }
const REACH: f32 = 3.5;
/// 1 where the sun gets past the truck.
fn sunny(t: texture_2d<f32>, p: vec3<f32>, bias: f32, wide: f32) -> f32 {
    let s = to_sun(p); if (max(abs(s.x), abs(s.y)) > REACH - 0.1) { return 1.0; } let at = vec2<f32>(s.x, -s.y) / REACH * 512.0 + 512.0; var lit = 0.0;
    for (var k = 0; k < 12; k++) { let a = f32(k) * 2.39996; let o = vec2<f32>(cos(a), sin(a)) * sqrt((f32(k) + 0.5) / 12.0) * wide; let m = textureLoad(t, vec2<i32>(at + o), 0); lit += select(1.0, 0.0, m.a > 0.5 && m.r > s.z + bias) / 12.0; }
    return lit;
}
