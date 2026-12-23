// The queue as a sheet of glass, turned toward the middle of the room, with the song now lifted off it.
struct U {
    res: vec4<f32>,     // width, height, units per pixel, opacity
    turn: vec4<f32>,    // yaw, pitch, slide (rows), lift
    glass: vec4<f32>,   // colour, beat
    row: vec4<f32>,     // row height, first row's middle (both in sheet units), hovered row (-1: none), half width
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d_array<f32>;
@group(0) @binding(2) var smp: sampler;
const EYE: f32 = 3.4;

fn over(dst: vec4<f32>, c: vec3<f32>, a: f32) -> vec4<f32> { return vec4<f32>(c * a + dst.rgb * (1.0 - a), a + dst.a * (1.0 - a)); }
/// Where the line of sight meets a sheet `z` in front of the turned one, in that sheet's own units.
fn meet(q: vec2<f32>, z: f32) -> vec2<f32> {
    let a = u.turn.x; let b = u.turn.y;
    let ex = vec3<f32>(cos(a), 0.0, -sin(a));
    let ey = vec3<f32>(sin(b) * sin(a), cos(b), sin(b) * cos(a));
    let n = cross(ex, ey);
    let ro = vec3<f32>(0.0, 0.0, EYE);
    let rd = vec3<f32>(q, -EYE);
    let t = (z - dot(ro, n)) / dot(rd, n);
    let p = ro + rd * t;
    return vec2<f32>(dot(p, ex), dot(p, ey));
}

@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    let q = vec2<f32>((i.uv.x - 0.5) * u.res.x, (0.5 - i.uv.y) * u.res.y) * u.res.z;
    var o = vec4<f32>(0.0);
    let hw = u.row.w;
    let rh = u.row.x;
    // the list
    {
        let p = meet(q, 0.0);
        // rows move up as songs go by; the heading stays
        let top = u.row.y + rh * 0.5;
        let slide = select(u.turn.z * rh, 0.0, p.y > top);
        let uv = vec2<f32>(p.x / hw * 0.5 + 0.5, 0.5 - (p.y - slide) * 0.5);
        // how fast the picture runs past is worked out before any branch: Windows insists
        let flat_uv = vec2<f32>(p.x / hw * 0.5 + 0.5, 0.5 - p.y * 0.5);
        let gx = dpdx(flat_uv);
        let gy = dpdy(flat_uv);
        if (abs(p.x) < hw && uv.y > 0.0 && uv.y < 1.0) {
            let t = textureSampleGrad(tex, smp, uv, 0, gx, gy);
            let fade = smoothstep(-0.98, -0.45, p.y) * smoothstep(hw, hw * 0.94, abs(p.x));
            if (u.row.z >= 0.0) {
                let y = u.row.y - (u.row.z) * rh;
                let d = sd_rect(p - vec2<f32>(0.0, y), vec2<f32>(hw * 0.97, rh * 0.47), 0.03);
                o = over(o, vec3<f32>(1.0), 0.10 * smoothstep(0.004, -0.004, d));
            }
            // a soft dark behind the words, so any cover can be behind them
            o = over(o, vec3<f32>(0.0), 0.34 * smoothstep(0.03, 0.5, t.a) * fade);
            o = over(o, t.rgb, t.a * fade);
        }
    }
    // the song now: a thick pane in front of it
    let lift = u.turn.w;
    let half = vec2<f32>(hw * 1.04, rh * 0.60);
    let mid = vec2<f32>(0.0, u.row.y);
    let s0 = sd_rect(meet(q, lift * 0.2) - mid + vec2<f32>(0.0, 0.03), half, 0.05);
    o = over(o, vec3<f32>(0.0), 0.5 * exp(-max(s0, 0.0) * 16.0) * lift);
    for (var k = 0; k < 5; k++) {
        // its edge, seen from the side
        let z = 0.10 * lift * (f32(k) + 1.0) / 6.0;
        let d = sd_rect(meet(q, z) - mid, half, 0.05);
        o = over(o, mix(u.glass.rgb, vec3<f32>(1.0), 0.25) * 0.75, 0.85 * smoothstep(0.004, -0.004, d) * lift);
    }
    let p = meet(q, 0.10 * lift) - mid;
    let d = sd_rect(p, half, 0.05);
    let in_ = smoothstep(0.004, -0.004, d);
    let up = p.y / half.y;
    let uv = vec2<f32>(p.x / half.x * 0.5 + 0.5, (0.5 - up * 0.5) * 0.111);
    let gx = dpdx(uv);
    let gy = dpdy(uv);
    if (in_ > 0.0) {
        let face = mix(u.glass.rgb * 0.30 + vec3<f32>(0.05), u.glass.rgb * 0.55 + vec3<f32>(0.10), 0.5 + 0.5 * up + 0.25 * p.x / half.x);
        o = over(o, face, 0.93 * in_);
        let t = textureSampleGrad(tex, smp, uv, 1, gx, gy);
        o = over(o, t.rgb, t.a * in_);
        let rim = smoothstep(0.012, 0.0, abs(d + 0.006));
        o = over(o, mix(u.glass.rgb, vec3<f32>(1.0), 0.6), rim * in_ * (0.35 + 0.5 * smoothstep(-0.6, 1.0, up) + 0.2 * u.glass.w));
    }
    if (o.a < 0.003) { return vec4<f32>(0.0); }
    return vec4<f32>(o.rgb / o.a, o.a * u.res.w);
}
