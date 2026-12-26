// What the nights share that aren't in front of a stage: the people on their sheet (tools/crowd), and the beat they move to.
// Everything is in metres from your eyes, x across, y up, z away; something at z is at p * z / LENS on the screen.
@group(0) @binding(9) var mob: texture_2d_array<f32>;

/// How it is right now: how big the music is, the kick, seconds since the drop, how far a build-up is, how slow and
/// tender, the lights on, a blackout.
struct Now { e: f32, loud: f32, kick: f32, since: f32, build: f32, tender: f32, on: f32, dark: f32, n: f32, b: f32, flash: f32, stomp: f32 };
/// Other people for every song (see `folk_` in rave.wgsl).
fn other_(k: f32) -> f32 { return floor(fract(u.c0.w * 7.13) * 9.999) * 211.0 + k; }
fn now() -> Now {
    let e = u.rave.x;
    return Now(e, smoothstep(0.35, 0.65, e), u.beat.x * u.beat.w, u.cam.y, u.road.y, u.more.y, 0.25 + 0.75 * u.beat.w, u.show.x, floor(u.show.y + 0.5), u.show.y + u.rave.y, u.rave.w, u.road.x);
}
/// Beats as a turn through somebody's eight pictures: `long` beats to one round.
fn step_(long: f32, late: f32) -> f32 { return fract((u.show.y + u.rave.y) / long + late) * 8.0; }
fn one(layer: i32, row: f32, f0: f32, uv: vec2<f32>, lod: f32) -> vec4<f32> { return textureSampleLevel(mob, smp, vec2<f32>((f0 + uv.x) / 8.0, (row + uv.y) / 8.0), layer, lod); }
fn in_cell(uv: vec2<f32>, lod: f32) -> bool { return uv.x > 0.0 && uv.x < 1.0 && uv.y > 0.0 && uv.y < 1.0; }
/// Somebody seen whole, `q` in metres from between his feet. Colour: light from behind, from the left, from the right.
fn whole(layer: i32, row: f32, frame: f32, q: vec2<f32>, lod: f32) -> vec4<f32> {
    let uv = vec2<f32>(q.x / 1.559 + 0.5, 1.0 - (q.y + 0.02) / 2.145); if (!in_cell(uv, lod)) { return vec4<f32>(0.0); }
    let f0 = floor(frame) % 8.0; let e = vec2<f32>(0.004 + 0.0022 * exp2(lod)); let w = clamp(uv, e, 1.0 - e); let c = mix(one(layer, row, f0, w, lod), one(layer, row, (f0 + 1.0) % 8.0, w, lod), smoothstep(0.25, 0.75, fract(frame)));
    return vec4<f32>(c.rgb * c.rgb, c.a);
}
/// Somebody from behind, from the waist up, the way a crowd is drawn: `q` in metres, 0 on the floor. Below the picture
/// they have legs in the dark: nobody floats when there's no crowd in front.
fn upper(layer: i32, row: f32, frame: f32, q0: vec2<f32>, lod: f32) -> vec4<f32> {
    let down = max(0.83 - q0.y, 0.0); let q = vec2<f32>(q0.x * (1.0 + 0.35 * down), max(q0.y, 0.83)); let uv = vec2<f32>(q.x / 1.13 + 0.5, 1.0 - (q.y - 0.80) / 1.554); if (!in_cell(uv, lod) || down > 0.86) { return vec4<f32>(0.0); }
    let f0 = floor(frame) % 8.0; let e = vec2<f32>(0.004 + 0.0022 * exp2(lod)); let w = clamp(uv, e, 1.0 - e); let c = mix(one(layer, row, f0, w, lod), one(layer, row, (f0 + 1.0) % 8.0, w, lod), smoothstep(0.25, 0.75, fract(frame)));
    if (down <= 0.0) { return vec4<f32>(c.rgb * c.rgb, c.a); }
    let t = down / 0.86; let legs = smoothstep(0.012, 0.0, abs(abs(q0.x) - mix(0.070, 0.115, t)) - mix(0.105, 0.058, t)) * smoothstep(0.84, 0.83, down); let foot = (vec2<f32>(abs(q0.x), down) - vec2<f32>(0.130, 0.805)) / vec2<f32>(0.078, 0.048); let k = smoothstep(0.0, 0.16, down); return vec4<f32>(c.rgb * c.rgb * exp(-down * 3.5), 1.0) * mix(c.a, max(legs, smoothstep(1.06, 0.94, length(foot))), k);
}
/// The song's colour without its grey, as a light has it.
fn gel(x: f32) -> vec3<f32> { let c = pal(x); let g = min(c.r, min(c.g, c.b)); let d = c - g * 0.8; return d / max(max(d.r, d.g), max(d.b, 0.06)); }
/// Smoke that drifts; about 0..1.
fn haze(q: vec2<f32>) -> f32 { let a = fbm(q * 0.9 + vec2<f32>(u.gait.x * 0.7, -u.gait.x * 0.2)); return smoothstep(0.25, 0.80, fbm(q * 1.7 + a * 1.6 - vec2<f32>(u.gait.x, 0.0))); }
