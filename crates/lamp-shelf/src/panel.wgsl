// What's coming, on a sheet of glass turned toward the middle of the room.
struct U {
    res: vec4<f32>,     // width, height, units per pixel, opacity
    turn: vec4<f32>,    // yaw, pitch, slide (rows)
    glass: vec4<f32>,   // colour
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
    if (o.a < 0.003) { return vec4<f32>(0.0); }
    return vec4<f32>(o.rgb / o.a, o.a * u.res.w);
}
