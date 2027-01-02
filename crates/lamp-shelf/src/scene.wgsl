// lamp shelf: one shader for every surface in the room. Materials are procedural so the store looks
// real without shipping texture files: navy boards with worn edges, varnished wood, floorboards and a rug, card
// sleeves with wear, vinyl.

struct Globals {
    view_proj: mat4x4<f32>,
    light_vp: mat4x4<f32>,
    eye: vec4<f32>,
    key_dir: vec4<f32>,   // toward the light
    key_col: vec4<f32>,
    fill_dir: vec4<f32>,
    fill_col: vec4<f32>,
    misc: vec4<f32>,      // time, beat, shelf depth, camera x
    lamp_pos: vec4<f32>,  // spots: how far apart, where one of them is; how bright
    lamp_col: vec4<f32>,
    sign_pos: vec4<f32>,  // the bulb of the lamp on the shelf; how high the shelf is
    sign_col: vec4<f32>,  // its colour; how bright
    marble: vec4<f32>,    // the marble's middle on the wall; how far until the wall starts over
    lens: vec4<f32>,      // how far away is sharp, how fast it blurs (pixels); picture size
    puff: vec4<f32>,      // where a record was just moved, and how long ago
    right: vec4<f32>,     // from the middle of the picture to its right edge, its top edge, and straight ahead, a metre off
    up: vec4<f32>,
    ahead: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_cmp: sampler_comparison;
@group(0) @binding(3) var art: texture_2d_array<f32>;
@group(0) @binding(4) var spines: texture_2d_array<f32>;
@group(0) @binding(5) var lin: sampler;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) face: f32,
    // instance
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    @location(8) scale_mat: vec4<f32>, // xyz scale, w material
    @location(9) params: vec4<f32>,    // art layer, spine layer, grain axis / spin, wear seed
    @location(10) color: vec4<f32>,    // spine / card colour
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) local: vec3<f32>,     // object space, metres
    @location(4) @interpolate(flat) face: u32,
    @location(5) @interpolate(flat) mat: u32,
    @location(6) @interpolate(flat) params: vec4<f32>,
    @location(7) @interpolate(flat) color: vec4<f32>,
    @location(8) unit: vec3<f32>,      // object space before scale (-1..1)
    @location(9) @interpolate(flat) axis_w: vec3<f32>,   // disc spin axis, world
    @location(10) @interpolate(flat) center_w: vec3<f32>, // object origin, world
    @location(11) @interpolate(flat) ex: vec3<f32>,       // object x axis, world
    @location(12) @interpolate(flat) half: vec3<f32>,
};

@vertex
fn vs(v: VIn) -> VOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    let local = v.pos * v.scale_mat.xyz;
    let world = m * vec4<f32>(local, 1.0);
    var o: VOut;
    o.clip = g.view_proj * world;
    o.world = world.xyz;
    o.nrm = normalize((m * vec4<f32>(v.nrm / max(v.scale_mat.xyz, vec3<f32>(1e-5)) * min(v.scale_mat.x, min(v.scale_mat.y, v.scale_mat.z)), 0.0)).xyz);
    o.uv = v.uv;
    o.local = local;
    o.face = u32(v.face + 0.5);
    o.mat = u32(v.scale_mat.w + 0.5);
    o.params = v.params;
    o.color = v.color;
    o.unit = v.pos;
    o.axis_w = normalize((m * vec4<f32>(0.0, 1.0, 0.0, 0.0)).xyz);
    o.center_w = m[3].xyz;
    o.ex = normalize((m * vec4<f32>(1.0, 0.0, 0.0, 0.0)).xyz);
    o.half = v.scale_mat.xyz;
    return o;
}

// shadow pass: depth only
@vertex
fn vs_shadow(v: VIn) -> @builtin(position) vec4<f32> {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    return g.light_vp * (m * vec4<f32>(v.pos * v.scale_mat.xyz, 1.0));
}

// ---------- noise ----------
fn h3(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.3183099 + vec3<f32>(0.71, 0.113, 0.419));
    q = q * 17.0;
    return fract(q.x * q.y * q.z * (q.x + q.y + q.z));
}
fn vnoise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(mix(h3(i), h3(i + vec3<f32>(1.0, 0.0, 0.0)), u.x), mix(h3(i + vec3<f32>(0.0, 1.0, 0.0)), h3(i + vec3<f32>(1.0, 1.0, 0.0)), u.x), u.y),
        mix(mix(h3(i + vec3<f32>(0.0, 0.0, 1.0)), h3(i + vec3<f32>(1.0, 0.0, 1.0)), u.x), mix(h3(i + vec3<f32>(0.0, 1.0, 1.0)), h3(i + vec3<f32>(1.0, 1.0, 1.0)), u.x), u.y),
        u.z);
}
fn fbm(p: vec3<f32>) -> f32 {
    var a = 0.5;
    var s = 0.0;
    var q = p;
    for (var i = 0; i < 4; i++) {
        s += a * vnoise(q);
        q = q * 2.03 + vec3<f32>(1.7, 9.2, 3.1);
        a *= 0.5;
    }
    return s;
}

// ---------- materials ----------
struct Surf {
    albedo: vec3<f32>,
    rough: f32,
    metal: f32,
    n: vec3<f32>,
    aniso: f32,          // vinyl grooves
    emissive: vec3<f32>,
};

/// Varnished wood, the grain along the board.
fn varnish(p: vec3<f32>) -> vec4<f32> {
    let q = p + vec3<f32>(fbm(p * 2.1) * 0.016, fbm(p.yzx * 2.3) * 0.016, 0.0);
    let streak = fbm(vec3<f32>(q.x * 60.0, q.y * 60.0, q.z * 1.6));
    let broad = fbm(vec3<f32>(q.x * 11.0, q.y * 11.0, q.z * 0.7) + 4.0);
    let fine = vnoise(vec3<f32>(q.x * 520.0, q.y * 520.0, q.z * 12.0));
    return vec4<f32>(mix(vec3<f32>(0.115, 0.048, 0.018), vec3<f32>(0.34, 0.165, 0.066), clamp(streak * 0.8 + broad * 0.5 - 0.1, 0.0, 1.0)) * (0.90 + 0.14 * fine), 0.30 + 0.10 * fine);
}
/// Boards: painted navy by hand and worn at their edges, or (params.y) left as wood.
fn board(i: VOut) -> Surf {
    let axis = i.params.z;
    let p_in = i.local + i.center_w;
    var p = p_in;                                   // grain runs along the board's long axis
    if (axis < 0.5) { p = p_in.yzx; } else if (axis < 1.5) { p = p_in.zxy; }
    let wood = varnish(p);
    var s: Surf;
    s.albedo = wood.rgb * vec3<f32>(0.80, 0.76, 0.74);
    s.rough = wood.a;
    if (i.params.y < 0.5) {
        let brush = fbm(vec3<f32>(p.x * 150.0, p.y * 150.0, p.z * 2.6));
        let old = fbm(p_in * 6.0 + 2.0);
        // how far from the nearest edge of this face
        var d = i.half - abs(i.local);
        let f = i.face / 2u;
        if (f == 0u) { d.x = 1.0; } else if (f == 1u) { d.y = 1.0; } else { d.z = 1.0; }
        let edge = min(d.x, min(d.y, d.z));
        let worn = smoothstep(0.0062, 0.0012, edge + 0.0075 * fbm(p_in * 41.0)) * smoothstep(0.30, 0.62, old + 0.12);
        let paint = mix(vec3<f32>(0.0088, 0.0185, 0.0430), vec3<f32>(0.0150, 0.0300, 0.0640), clamp(old * 0.8 + brush * 0.4 - 0.1, 0.0, 1.0)) * (0.86 + 0.28 * brush);
        s.albedo = mix(paint, wood.rgb * 1.15, worn * 0.85);
        s.rough = mix(0.40 + 0.16 * brush, 0.62, worn);
    }
    s.metal = 0.0;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = vec3<f32>(0.0);
    return s;
}

/// How bright it is outside, and what stands out there, too blurred to tell.
fn outside(uv: vec2<f32>) -> vec3<f32> {
    let k = g.key_col.rgb;
    let day = smoothstep(2.4, 5.0, k.g);
    let sky = smoothstep(0.75, 0.30, uv.y + 0.10 * sin(uv.x * 7.0) + 0.06 * sin(uv.x * 17.0 + 1.0));
    let sun = mix(vec3<f32>(0.30, 0.25, 0.16), vec3<f32>(0.80, 0.86, 0.92), sky) * (k * 0.35 + dot(k, vec3<f32>(0.33)) * 0.65) * 0.62;
    // street lights, far away
    var dark = mix(vec3<f32>(0.020, 0.022, 0.040), vec3<f32>(0.030, 0.045, 0.110), sky);
    for (var j = 0; j < 6; j++) {
        let c = vec2<f32>(h3(vec3<f32>(f32(j), 1.0, 7.0)), 0.35 + 0.5 * h3(vec3<f32>(f32(j), 5.0, 2.0)));
        dark += mix(vec3<f32>(1.3, 0.62, 0.22), vec3<f32>(1.1, 0.95, 0.75), h3(vec3<f32>(f32(j), 9.0, 4.0))) * smoothstep(0.085, 0.060, length((uv - c) * vec2<f32>(0.75, 1.0)));
    }
    return mix(dark, sun, day);
}
fn pane(i: VOut) -> Surf {
    var s: Surf;
    s.albedo = vec3<f32>(0.0);
    s.rough = 0.9;
    s.metal = 0.0;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = outside(i.uv);
    return s;
}
/// A slat of the blinds: the light behind it catches its top and shines a little through.
fn slat(i: VOut, n: vec3<f32>) -> Surf {
    var s: Surf;
    let p = (i.local + i.center_w).yzx;
    let wood = varnish(p);
    s.albedo = wood.rgb * 1.25;
    s.rough = wood.a;
    s.metal = 0.0;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = s.albedo * outside(vec2<f32>(0.5, 0.2)) * (1.1 * max(dot(n, vec3<f32>(0.0, 0.75, -0.66)), 0.0) + 0.10);
    return s;
}

/// From the middle of something that comes back every so often along the wall.
fn from_mid(x: f32, mid: f32) -> f32 {
    let d = x - mid;
    return d - g.marble.z * round(d / g.marble.z);
}
/// How close the marble is to this bit of wall: 1 behind it, fading out round it.
fn near_marble(p: vec2<f32>) -> f32 {
    let q = vec2<f32>(from_mid(p.x, g.marble.x) / 1.20, (p.y - g.marble.y) / 0.80);
    if (abs(q.x) > 0.48 || abs(q.y) > 0.48) { return 0.0; }
    return textureSampleLevel(art, lin, vec2<f32>((q.x + 0.5) * 0.375, 0.75 + (0.5 - q.y) * 0.25), 243, 0.0).r;
}

/// Navy paint on old plaster.
fn wall(p: vec3<f32>) -> Surf {
    var s: Surf;
    let old = fbm(p * 2.3 + 3.0);
    let peel = fbm(vec3<f32>(p.xy * 260.0, 1.0));
    let trowel = fbm(vec3<f32>(p.x * 9.0, p.y * 14.0, 5.0));
    s.albedo = mix(vec3<f32>(0.0100, 0.0215, 0.0480), vec3<f32>(0.0165, 0.0330, 0.0690), clamp(old * 1.3 - 0.2, 0.0, 1.0)) * (0.90 + 0.18 * peel);
    s.rough = 0.52 + 0.18 * trowel;
    s.metal = 0.0;
    let e = 0.012;
    s.n = vec3<f32>(trowel - fbm(vec3<f32>((p.x + e) * 9.0, p.y * 14.0, 5.0)), trowel - fbm(vec3<f32>(p.x * 9.0, (p.y + e) * 14.0, 5.0)), 0.0) * 0.45 + vec3<f32>(peel - 0.5, fbm(vec3<f32>(p.xy * 260.0, 9.0)) - 0.5, 0.0) * 0.10;
    s.aniso = 0.0;
    s.albedo *= 1.0 - 0.60 * near_marble(p.xy + vec2<f32>(0.014, 0.012));
    s.emissive = vec3<f32>(0.0);
    return s;
}

/// Linen with the light on behind it, in fine pleats, and a scribble on its front. Round inside it's brighter.
fn linen(i: VOut, inside: bool) -> Surf {
    var s: Surf;
    let turn = atan2(i.local.z, i.local.x);
    let high = clamp((i.local.y - 0.212) / 0.206, 0.0, 1.0);
    let fold = turn * 76.0 / 6.2831853;
    let pleat = abs(fract(fold) - 0.5) * 2.0;
    let weave = vnoise(vec3<f32>(turn * 190.0, i.local.y * 260.0, 1.0)) * 0.6 + vnoise(vec3<f32>(turn * 60.0, i.local.y * 1300.0, 4.0)) * 0.4;
    // lamp's own scribble, sewn on in dark thread: on the side that faces the room
    let uv = vec2<f32>(0.5 + i.local.x / 0.430, 0.045 + (1.0 - high) * 0.50);
    var ink = 0.0;
    if (i.local.z > 0.0 && !inside) { ink = textureSampleLevel(art, lin, uv, i32(i.params.x + 0.5), 0.0).r; }
    let hem = max(smoothstep(0.050, 0.040, high), smoothstep(0.960, 0.968, high));
    s.albedo = mix(vec3<f32>(0.74, 0.62, 0.44), vec3<f32>(0.36, 0.22, 0.11), hem) * (0.86 + 0.2 * weave);
    s.albedo = mix(s.albedo, vec3<f32>(0.022, 0.014, 0.010), ink * 0.94);
    s.rough = 0.92;
    s.metal = 0.0;
    s.aniso = 0.0;
    s.n = vec3<f32>(-sin(turn), 0.0, cos(turn)) * sign(fract(fold) - 0.5) * 0.24 * (1.0 - hem);
    // closest to the bulb it's brightest; two layers of cloth in a fold let less through
    let near = (i.local.y - 0.300) / 0.085;
    let through = (0.17 + 0.80 * exp(-near * near)) * mix(0.66, 1.0, smoothstep(0.0, 0.55, pleat)) * (0.80 + 0.34 * weave) * (1.0 - 0.72 * hem);
    s.emissive = g.sign_col.rgb * g.sign_col.w * through * mix(1.0, 0.07, ink) * select(0.92, 2.6, inside);
    return s;
}

/// A leaf: a light rib, paler where it's young, and splashes of cream on some.
fn leaf(i: VOut) -> Surf {
    var s: Surf;
    let x = abs(i.uv.x - 0.5) * 2.0;
    let rib = smoothstep(0.075, 0.02, x);
    let vein = smoothstep(0.16, 0.05, abs(fract(i.uv.y * 6.0 - x * 1.5) - 0.5)) * 0.5;
    let splash = smoothstep(0.56, 0.66, vnoise(vec3<f32>(i.uv.x * 6.0, i.uv.y * 2.6, i.color.x * 40.0)));
    s.albedo = mix(vec3<f32>(0.012, 0.052, 0.014), vec3<f32>(0.066, 0.150, 0.024), i.color.x);
    s.albedo = mix(s.albedo, vec3<f32>(0.24, 0.29, 0.090), max(max(rib * 0.40, vein * 0.14), splash * 0.42));
    s.rough = 0.40;
    s.metal = 0.0;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = vec3<f32>(0.0);
    return s;
}

/// Something printed: a poster on the wall, a sticker on a board. Whatever isn't paper isn't there.
fn print(i: VOut) -> Surf {
    var s: Surf;
    let uv = i.params.yz + i.uv * i.color.xy;
    let t = textureSampleGrad(art, lin, uv, i32(i.params.x + 0.5), dpdx(uv), dpdy(uv));
    let paper = i.color.z;
    if (t.a < 0.5 || (paper < 0.5 && i.face != 4u)) { discard; }
    let fold = 1.0 - 0.10 * paper * (smoothstep(0.006, 0.0, abs(i.uv.y - 0.5)) + smoothstep(0.008, 0.0, abs(i.uv.x - 0.5)));
    s.albedo = srgb_to_lin(t.rgb / max(t.a, 0.5)) * 0.90 * fold * (0.95 + 0.08 * vnoise(i.local * 800.0));
    s.rough = mix(0.36, 0.72, paper);
    s.metal = 0.0;
    s.n = vec3<f32>(fbm(i.local * 14.0) - fbm(i.local * 14.0 + vec3<f32>(0.1, 0.0, 0.0)), fbm(i.local * 14.0) - fbm(i.local * 14.0 + vec3<f32>(0.0, 0.1, 0.0)), 0.0) * paper * 0.5;
    s.aniso = 0.0;
    s.emissive = vec3<f32>(0.0);
    return s;
}

/// White marble, polished.
fn marble(p: vec3<f32>) -> Surf {
    var s: Surf;
    let w = p + (vec3<f32>(fbm(p * 5.0), fbm(p * 5.0 + 7.0), fbm(p * 5.0 + 13.0)) - 0.5) * 0.34;
    let a = abs(sin(dot(w, vec3<f32>(9.0, 13.0, 6.0)) + fbm(w * 9.0) * 3.0));
    let b = abs(sin(dot(w, vec3<f32>(-21.0, 17.0, 11.0)) + fbm(w * 17.0) * 4.0));
    let big = pow(max(1.0 - a, 0.0), 9.0) * smoothstep(0.30, 0.62, fbm(p * 7.0 + 21.0));
    let small = pow(max(1.0 - b, 0.0), 16.0) * smoothstep(0.35, 0.7, fbm(p * 11.0 + 5.0));
    let cloud = fbm(p * 8.0 + 2.0);
    s.albedo = mix(vec3<f32>(0.86, 0.855, 0.84), vec3<f32>(0.70, 0.71, 0.72), smoothstep(0.42, 0.75, cloud) * 0.55);
    s.albedo = mix(s.albedo, vec3<f32>(0.30, 0.31, 0.33), clamp(big * 1.0 + small * 0.55, 0.0, 0.85));
    s.rough = 0.16 + 0.06 * cloud;
    s.metal = 0.0;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = vec3<f32>(0.0);
    return s;
}

/// Divider card: plain board, and a tab with the section's name on the side that faces you.
fn card_tab(i: VOut) -> Surf {
    var s: Surf;
    let fibre = vnoise(vec3<f32>(i.local.xy * 700.0, 1.0));
    s.albedo = vec3<f32>(0.62, 0.50, 0.33) * (0.90 + 0.14 * fibre);
    if (i.face == 4u && i.params.y >= 0.0) {
        s.albedo = srgb_to_lin(textureSample(spines, lin, i.uv, i32(i.params.y + 0.5)).rgb) * (0.94 + 0.1 * fibre);
    }
    s.rough = 0.85;
    s.metal = 0.0;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = vec3<f32>(0.0);
    return s;
}

/// Long floorboards, polished by many feet, and a rug on them.
fn boards_floor(p: vec3<f32>) -> Surf {
    let pw = 0.142;
    let row = floor(p.z / pw);
    let len = 1.25;
    let off = h3(vec3<f32>(row, 1.0, 3.0)) * len;
    let col = floor((p.x + off) / len);
    let local = vec2<f32>(fract((p.x + off) / len), fract(p.z / pw));
    let seam = min(smoothstep(0.0, 0.012, local.y) * smoothstep(1.0, 0.988, local.y),
                   smoothstep(0.0, 0.0025, local.x) * smoothstep(1.0, 0.9975, local.x));
    let tint = h3(vec3<f32>(row, col, 7.0));
    let grain = fbm(vec3<f32>(p.x * 2.6 + col * 7.0, p.z * 85.0 + row * 13.0, col * 5.0 + row));
    let pores = smoothstep(0.66, 0.85, vnoise(vec3<f32>(p.x * 16.0, p.z * 480.0, row)));
    var s: Surf;
    s.albedo = mix(vec3<f32>(0.120, 0.046, 0.016), vec3<f32>(0.36, 0.165, 0.062), clamp(0.05 + 0.75 * grain + 0.35 * tint, 0.0, 1.0)) * mix(0.25, 1.0, seam) * (1.0 - 0.16 * pores);
    s.rough = mix(0.8, 0.24 + 0.1 * grain, seam);
    s.metal = 0.0;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = vec3<f32>(0.0);
    let q = vec2<f32>(from_mid(p.x, g.marble.x - 0.9), p.z - 1.02);
    let half = vec2<f32>(1.32, 0.82);
    if (abs(q.x) < half.x + 0.05 && abs(q.y) < half.y) { s = rug(q, half, s); }
    return s;
}

/// A dark red rug: knotted, with guls in rows and three borders round them.
fn rug(q: vec2<f32>, half: vec2<f32>, under: Surf) -> Surf {
    var s = under;
    let weave = 0.80 + 0.30 * vnoise(vec3<f32>(q.x * 420.0, q.y * 420.0, 2.0)) * (0.7 + 0.6 * abs(fract(q.y * 230.0) - 0.5));
    if (abs(q.x) > half.x) {
        // the fringe
        let strand = smoothstep(0.35, 0.15, abs(fract(q.y * 95.0 + 0.3 * sin(q.x * 60.0)) - 0.5));
        s.albedo = mix(under.albedo * 0.7, vec3<f32>(0.42, 0.34, 0.22) * weave, strand);
        s.rough = 0.9;
        return s;
    }
    let red = vec3<f32>(0.120, 0.0105, 0.0115);
    let navy = vec3<f32>(0.0100, 0.0130, 0.0330);
    let bone = vec3<f32>(0.40, 0.29, 0.165);
    let d = min(half.x - abs(q.x), half.y - abs(q.y));   // from the edge
    // the field: rows of eight-sided flowers, every other row between the ones before
    let cell = vec2<f32>(0.235, 0.190);
    var c = q / cell;
    let row = floor(c.y + 0.5);
    c.x += 0.5 * (row - 2.0 * floor(row * 0.5));
    let f = abs(fract(c + 0.5) - 0.5);
    let oct = max(max(f.x, f.y), (f.x + f.y) * 0.72);
    var ink = mix(red, navy, step(oct, 0.36));
    ink = mix(ink, bone * 0.8, step(abs(oct - 0.36), 0.018));
    ink = mix(ink, red * 1.6, step(oct, 0.24));
    ink = mix(ink, bone, step(oct, 0.12) * step(0.045, oct));
    ink = mix(ink, navy, step(oct, 0.045) + step(max(f.x, f.y), 0.30) * step(abs(f.x - f.y), 0.012));
    // small diamonds in the gaps
    let gap = abs(f.x - 0.5) + abs(f.y - 0.5);
    ink = mix(ink, bone * 0.7, step(gap, 0.13) * step(0.07, gap));
    // the borders
    if (d < 0.215) {
        let along = select(q.y, q.x, half.y - abs(q.y) < half.x - abs(q.x));
        let z = abs(fract(along / 0.090) - 0.5);
        ink = navy;
        let leaf = abs((d - 0.125) / 0.055) + z * 2.4;
        ink = mix(ink, red * 1.7, step(leaf, 1.0));
        ink = mix(ink, bone, step(leaf, 0.45));
        let line = min(abs(d - 0.200), abs(d - 0.048));
        ink = mix(ink, bone * 0.9, step(line, 0.007));
        if (d < 0.040) { ink = mix(red * 0.8, bone * 0.6, step(abs(fract(along / 0.036) - 0.5), 0.17) * step(abs(d - 0.022), 0.008)); }
    }
    s.albedo = ink * weave * (0.78 + 0.45 * fbm(vec3<f32>(q * 3.0, 8.0)));
    s.rough = 0.95;
    return s;
}

fn srgb_to_lin(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn sleeve(i: VOut, dpdx_uv: vec2<f32>, dpdy_uv: vec2<f32>) -> Surf {
    var s: Surf;
    s.metal = 0.0;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = vec3<f32>(0.0);
    let bare = i.params.x < -0.5;                  // its cover hasn't come yet: plain card
    let layer = i32(max(i.params.x, 0.0) + 0.5);
    let card = i.color.rgb;
    let seed = i.params.w;
    let uv = i.uv;
    // ring wear and edge wear on the cover: years on a shelf
    let c = uv - vec2<f32>(0.5);
    let ring = smoothstep(0.012, 0.0, abs(length(c) - 0.43)) * 0.07 * seed;
    let edge = 1.0 - smoothstep(0.0, 0.025, min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)));
    let paper = fbm(vec3<f32>(uv * 240.0, seed * 10.0));
    if (i.face == 0u) {
        // front cover
        let a = select(srgb_to_lin(textureSampleGrad(art, lin, uv, layer, dpdx_uv, dpdy_uv).rgb), card * (0.8 + 0.4 * uv.y), bare);
        s.albedo = mix(a, vec3<f32>(0.8, 0.78, 0.74), edge * (0.02 + 0.16 * smoothstep(0.45, 0.75, vnoise(vec3<f32>(uv * 26.0, seed * 30.0)))) * (0.4 + seed) + ring) * (0.96 + 0.08 * paper);
        s.rough = 0.48 + 0.15 * paper; // laminated card
    } else if (i.face == 1u) {
        // back cover: the art, dimmed and soft, with lines of a track list
        let a = select(srgb_to_lin(textureSampleLevel(art, lin, uv, layer, 5.0).rgb), card, bare) * 0.6;
        let line = step(0.55, fract(uv.y * 34.0)) * step(0.18, uv.x) * step(uv.x, 0.18 + 0.5 * h3(vec3<f32>(floor(uv.y * 34.0), seed, 1.0)) + 0.1) * step(0.25, uv.y) * step(uv.y, 0.8);
        s.albedo = mix(a, vec3<f32>(0.75), line * 0.45) + edge * 0.08;
        s.rough = 0.62;
    } else {
        // cut card edges
        s.albedo = card * 0.5 + vec3<f32>(0.20, 0.18, 0.15) * (0.7 + 0.5 * paper);
        s.rough = 0.85;
    }
    return s;
}

/// Painted metal and plastic: colour from the instance, roughness in params.x, metalness in params.y.
fn satin(i: VOut) -> Surf {
    var s: Surf;
    s.albedo = i.color.rgb * (0.94 + 0.1 * vnoise(i.local * 900.0));
    s.rough = i.params.x;
    s.metal = i.params.y;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = vec3<f32>(0.0);
    return s;
}

fn vinyl(i: VOut) -> Surf {
    var s: Surf;
    s.metal = 0.0;
    s.n = vec3<f32>(0.0);
    s.emissive = vec3<f32>(0.0);
    s.aniso = 0.0;
    // cylinder: y is the axis, caps are faces 2/3, the rim is face 4
    let q = i.unit.xz;
    let r = length(q);
    if (i.face >= 4u) {
        s.albedo = vec3<f32>(0.012);
        s.rough = 0.35;
        return s;
    }
    if (r < 0.048) {
        s.albedo = vec3<f32>(0.004);
        s.rough = 0.9;
        return s;
    }
    if (r < 0.335) {
        // centre label: the art, round
        // the two sides of a disc face opposite ways, so one of them needs its label flipped to read right
        let side = select(1.0, -1.0, i.face == 3u);
        let luv = vec2<f32>(q.x, q.y * side) / 0.335 * 0.5 + vec2<f32>(0.5);
        s.albedo = select(srgb_to_lin(textureSampleLevel(art, lin, luv, i32(max(i.params.x, 0.0) + 0.5), 0.0).rgb), i.color.rgb, i.params.x < -0.5) * 0.92;
        s.rough = 0.6;
        // a thin printed ring at the label edge
        s.albedo = mix(s.albedo, vec3<f32>(0.9, 0.88, 0.82), smoothstep(0.004, 0.0, abs(r - 0.315)) * 0.7);
        return s;
    }
    // grooves: glossy black with fine circular ridges that catch the light along an arc
    let band = step(0.97, fract(r * 9.0 + 0.3)) * step(r, 0.95); // gaps between tracks
    s.albedo = vec3<f32>(0.010);
    s.rough = mix(0.22, 0.45, band) + 0.04 * sin(r * 1400.0);
    s.aniso = mix(1.0, 0.3, band) * smoothstep(0.34, 0.38, r) * smoothstep(0.995, 0.97, r);
    return s;
}

// ---------- lighting ----------
fn shadow(world: vec3<f32>, n: vec3<f32>) -> f32 {
    let p = g.light_vp * vec4<f32>(world + n * 0.004, 1.0);
    let ndc = p.xyz / p.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) { return 1.0; }
    // a big soft window: the shadow blurs, more so the noisier the angle we start from
    let texel = 1.0 / 2048.0;
    let a = h3(vec3<f32>(world.xy * 911.0, world.z * 577.0)) * 6.2831853;
    var sum = 0.0;
    for (var k = 0; k < 14; k++) {
        let r = sqrt((f32(k) + 0.5) / 14.0) * 9.0;
        let th = a + f32(k) * 2.3999632;
        sum += textureSampleCompareLevel(shadow_map, shadow_cmp, uv + vec2<f32>(cos(th), sin(th)) * r * texel, ndc.z - 0.0022);
    }
    return sum / 14.0;
}

fn ggx(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rough: f32, f0: vec3<f32>) -> vec3<f32> {
    let h = normalize(v + l);
    let a = rough * rough;
    let a2 = a * a;
    let nh = max(dot(n, h), 0.0);
    let nv = max(dot(n, v), 0.001);
    let nl = max(dot(n, l), 0.0);
    let q = nh * nh * (a2 - 1.0) + 1.0;
    let d = a2 / max(3.14159 * q * q, 1e-7);
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    let gv = nv / (nv * (1.0 - k) + k);
    let gl = nl / (nl * (1.0 - k) + k);
    let f = f0 + (vec3<f32>(1.0) - f0) * pow(saturate(1.0 - dot(h, v)), 5.0);
    return d * gv * gl * f / max(4.0 * nv * nl, 0.001);
}

/// Ambient occlusion worked out from what the thing is: a sleeve gets darker down between its neighbours, a board
/// inside a bin likewise, the wall behind the bins and the floor in front of them.
fn store_ao(i: VOut, held: bool) -> f32 {
    if (held) { return 1.0; }
    if (i.mat == 0u) { return mix(0.35, 1.0, smoothstep(0.95, 1.30, i.world.y)); }
    if (i.mat == 1u) { return mix(0.25, 1.0, smoothstep(0.0, 0.5, i.world.z)); }
    if (i.mat == 2u) { return 1.0 - 0.72 * i.params.x; }
    if (i.mat == 3u) {
        let top = i.unit.y * 0.5 + 0.5;
        let front = mix(0.55, 1.0, smoothstep(0.0, 0.32, top));                 // the foot of the cover you see
        let between = mix(0.16, 1.0, smoothstep(0.70, 1.0, top));                // the strip above the one before it
        return mix(front, between, clamp(i.params.z, 0.0, 1.0));
    }
    if (i.mat == 10u) { return mix(0.25, 1.0, smoothstep(0.2, 0.9, i.unit.y * 0.5 + 0.5 + step(0.0, i.params.y))); }
    return 1.0;
}

/// Two rows of spots up at the ceiling, out of the picture: one row on the wall, one on the bins.
fn from_spots(w: vec3<f32>, n: vec3<f32>, v: vec3<f32>, s: Surf, f0: vec3<f32>, ao: f32) -> vec3<f32> {
    let p = g.lamp_pos.x;
    let k = round((w.x - g.lamp_pos.y) / p);
    var sum = vec3<f32>(0.0);
    for (var r = 0; r < 2; r++) {
        let wall = r == 0;
        for (var c = -1; c <= 1; c++) {
            let x = (k + f32(c)) * p + g.lamp_pos.y + select(p * 0.5, 0.0, wall);
            let at = vec3<f32>(x, select(2.95, 2.44, wall), select(0.95, -0.66, wall));
            let aim = normalize(select(vec3<f32>(0.0, -2.0, -1.30), vec3<f32>(0.0, -0.80, -0.86), wall));
            let to = at - w;
            let d2 = dot(to, to);
            let l = to / sqrt(d2);
            let cone = smoothstep(select(0.70, 0.80, wall), select(0.97, 0.985, wall), -dot(l, aim));
            let e = g.lamp_col.rgb * g.lamp_pos.w * (cone * select(4.6, 2.9, wall) + 0.05) / (d2 + 0.12);
            sum += (s.albedo * (1.0 - s.metal) / 3.14159 + ggx(n, v, l, max(s.rough, 0.20), f0)) * e * max(dot(n, l), 0.0);
        }
    }
    return sum * mix(ao, 1.0, 0.20);
}

/// The sun comes in low from the right, through a window with its blinds half open: two tall panes of thin stripes,
/// then wall until the next one. `soft`: how much the stripes have run together.
fn sunlit(w: vec3<f32>, l: vec3<f32>, soft: f32) -> f32 {
    let m = length(l.xz);
    let across = vec3<f32>(l.z, 0.0, -l.x) / m;
    let up = vec3<f32>(-l.x * l.y, l.x * l.x + l.z * l.z, -l.y * l.z) / m;
    let d = w - vec3<f32>(g.marble.w, SUN_Y, -0.30);
    var q = vec2<f32>(dot(d, across), dot(d, up));
    // the same every lap of the wall
    let k = round(q.x / (g.marble.z * across.x));
    q -= k * g.marble.z * vec2<f32>(across.x, up.x);
    let sill = smoothstep(SUN_W + 0.02, SUN_W - 0.02, abs(q.x)) * smoothstep(SUN_H + 0.03, SUN_H - 0.03, abs(q.y)) * smoothstep(0.018, 0.050, abs(q.x));
    if (sill <= 0.0) { return 0.0; }
    let s = abs(fract(q.y / 0.062) - 0.5) * 2.0;             // 0 in the middle of a gap, 1 behind a slat
    return sill * mix(smoothstep(0.80, 0.30, s), 0.55, soft);
}
const SUN_Y: f32 = 1.76;
const SUN_W: f32 = 0.52;
const SUN_H: f32 = 0.60;

/// The lamp on the shelf: out of the top and the bottom of its shade in full, through the linen a little.
fn from_lamp(w: vec3<f32>, n: vec3<f32>, v: vec3<f32>, s: Surf, f0: vec3<f32>, ao: f32) -> vec3<f32> {
    let to = vec3<f32>(-from_mid(w.x, g.sign_pos.x), g.sign_pos.yz - w.yz);
    let d2 = dot(to, to);
    if (d2 > 6.0) { return vec3<f32>(0.0); }
    let side = length(to.xz);
    // (the shade sits a little crooked, and so does what comes out of it)
    let up = -to.y + to.x * 0.10;
    let open = select(smoothstep(2.35, 1.35, side / max(-up, 1e-3)), smoothstep(1.35, 0.72, side / max(up, 1e-3)), up > 0.0);
    // the shelf is in the way of what's under it
    var clear = 1.0;
    let drop = g.sign_pos.y - g.sign_pos.w;
    if (to.y > drop) {
        let hit = -to.xz * (drop / to.y);
        clear = max(smoothstep(0.36, 0.44, abs(hit.x - 0.055)), smoothstep(0.070, 0.100, hit.y));
    }
    let l = to / sqrt(d2);
    let e = g.sign_col.rgb * g.sign_col.w * (open * 2.7 + 0.30) * clear / (d2 + 0.075);
    return (s.albedo * (1.0 - s.metal) / 3.14159 + ggx(n, v, l, max(s.rough, 0.2), f0)) * e * max(dot(n, l) * 0.85 + 0.15, 0.0) * ao;
}

/// One broken pixel would be smeared into a black square by the lens blur, so none may leave here.
fn clean(c: vec3<f32>) -> vec3<f32> {
    let ok = c.r >= 0.0 && c.g >= 0.0 && c.b >= 0.0 && c.r + c.g + c.b < 1000.0;
    return select(vec3<f32>(0.0), c, ok);
}

fn surface(i: VOut) -> vec3<f32> {
    var s: Surf;
    let mat = i.mat;
    let ddx = dpdx(i.uv);
    let ddy = dpdy(i.uv);
    if (mat == 0u) { s = wall(i.world); }
    else if (mat == 1u) { s = boards_floor(i.world); }
    else if (mat == 2u) { s = board(i); }
    else if (mat == 3u) { s = sleeve(i, ddx, ddy); }
    else if (mat == 5u) { s = satin(i); }
    else if (mat == 7u) { s = pane(i); }
    else if (mat == 10u) { s = card_tab(i); }
    else if (mat == 11u) { s = print(i); }
    else if (mat == 15u) { s = linen(i, dot(i.nrm, g.eye.xyz - i.world) < 0.0); }
    else if (mat == 16u) { s = leaf(i); }
    else if (mat == 13u) { s = slat(i, normalize(i.nrm)); }
    else if (mat == 14u) { s = satin(i); s.emissive = g.lamp_col.rgb * 9.0; }
    else if (mat == 12u) { s = marble(i.local + vec3<f32>(i.center_w.x, 0.0, 0.0)); }
    else { s = vinyl(i); }

    var base = normalize(i.nrm);
    let bevel = i.params.w;
    if ((mat == 2u || mat == 5u) && bevel > 0.0) {
        // real edges are never sharp: round the normal over the last couple of millimetres so they catch the light
        let q = max(abs(i.local) - (i.half - vec3<f32>(bevel)), vec3<f32>(0.0)) * sign(i.local);
        let ez = cross(i.ex, i.axis_w);
        base = normalize(i.ex * q.x + i.axis_w * q.y + ez * q.z + base * bevel * 0.05);
    }
    var n = normalize(base + s.n);
    let v = normalize(g.eye.xyz - i.world);
    if (dot(n, v) < 0.0 && (mat == 4u || mat >= 15u)) { n = -n; }
    let f0 = mix(vec3<f32>(0.04), s.albedo, s.metal);
    let diff = s.albedo * (1.0 - s.metal) / 3.14159;

    let lk = normalize(g.key_dir.xyz);
    let lf = normalize(g.fill_dir.xyz);
    let held = i.world.z > 0.30 && mat >= 3u;
    let sh = select(shadow(i.world, base), 1.0, held);
    var col = vec3<f32>(0.0);
    let ao = store_ao(i, held);
    // the room falls away into the dark beyond the shelf
    let px = (i.world.x - g.misc.w) / 2.4;
    let py = (i.world.y - 1.0) / 1.0;
    let pool = select(mix(0.62, 1.0, exp(-(px * px + py * py))), 1.0, held);
    // sun where the panes let it in, the sky's light everywhere else
    let sun = select(mix(0.022, 1.0, sunlit(i.world, lk, 0.0) * sh), 0.34, held);
    let nlk = max(dot(n, lk), 0.0);
    let nlf = max(dot(n, lf), 0.0);
    var spec_k = ggx(n, v, lk, max(s.rough, 0.10), f0);
    var spec_f = ggx(n, v, lf, max(s.rough, 0.10), f0);
    if (s.aniso > 0.0) {
        // vinyl: the grooves run in circles, so the highlight is a bright streak across the record
        let tw = normalize(cross(i.axis_w, i.world - i.center_w) + vec3<f32>(1e-5, 0.0, 0.0));
        let hk = normalize(v + lk);
        let hf = normalize(v + lf);
        let pk = normalize(hk - n * dot(n, hk) + vec3<f32>(1e-5));
        let pf = normalize(hf - n * dot(n, hf) + vec3<f32>(1e-5));
        let ak = pow(saturate(1.0 - dot(tw, pk) * dot(tw, pk)), 70.0);
        let af = pow(saturate(1.0 - dot(tw, pf) * dot(tw, pf)), 45.0);
        let r = length(i.unit.xz);
        let micro = 0.75 + 0.25 * sin(r * 900.0);
        spec_k = spec_k * 0.05 + vec3<f32>(ak) * s.aniso * 0.24 * micro;
        spec_f = spec_f * 0.05 + mix(vec3<f32>(af), g.sign_col.rgb * af * 2.0, 0.6) * s.aniso * 0.34 * micro;
    }
    let key = select(1.0, 0.92, held);
    col += (diff + spec_k) * g.key_col.rgb * nlk * sun * mix(ao, 1.0, 0.45) * pool * key;
    col += (diff + spec_f) * g.fill_col.rgb * nlf * ao;
    if (!held) {
        col += from_spots(i.world, n, v, s, f0, ao);
        col += from_lamp(i.world, n, v, s, f0, ao);
    } else {
        // in your hand, a spot's light comes over your shoulder
        col += (diff * 1.10) * g.lamp_col.rgb * g.lamp_pos.w * max(dot(n, normalize(vec3<f32>(-0.75, 0.5, 0.5))), 0.0);
    }
    // bounce: warm off the wood, and stone lets a little of its light through
    let hemi = mix(vec3<f32>(0.120, 0.074, 0.044), vec3<f32>(0.140, 0.124, 0.104), n.y * 0.5 + 0.5) * (0.80 + 0.07 * min(g.key_col.r, 8.0)) * select(1.0, 1.5, mat == 12u);
    col += s.albedo * (1.0 - s.metal * 0.7) * hemi * ao * mix(0.55, 1.0, pool);
    // soft environment reflection so glossy things never look flat
    let r = reflect(-v, n);
    let env = mix(vec3<f32>(0.040, 0.032, 0.026), vec3<f32>(0.24, 0.20, 0.16), smoothstep(-0.3, 0.8, r.y));
    let fres = f0 + (max(vec3<f32>(1.0 - s.rough), f0) - f0) * pow(saturate(1.0 - dot(n, v)), 5.0);
    col += env * fres * (1.0 - s.rough * 0.7) * mix(ao, 1.0, 0.25);
    return clean(col + s.emissive);
}

/// The room: colour, and how far away it is (for the lens).
@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    return vec4<f32>(surface(i), 1.0 / i.clip.w);
}

/// Whatever is in your hand: colour and coverage.
@fragment
fn fs_held(i: VOut) -> @location(0) vec4<f32> {
    return vec4<f32>(surface(i), 1.0);
}

// ---------- dust ----------
// Motes in the air between you and the wall. Each is a flake (or now and then a bit of lint) that tumbles, drifts with
// the air and lights up where the sun comes through the panes; the lens makes discs of those too near or too far.
@group(1) @binding(0) var room: texture_2d<f32>;

const AIR: u32 = 5200u;

struct Mote {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,                         // from its middle, pixels
    @location(1) @interpolate(flat) light: vec3<f32>,
    @location(2) @interpolate(flat) shape: vec4<f32>,   // radius of its blur, half length, bend, turn
    @location(3) @interpolate(flat) away: f32,
};

/// Slow air: the same for neighbours, different across the room.
fn air(p: vec3<f32>, t: f32) -> vec3<f32> {
    return vec3<f32>(
        sin(p.y * 2.3 + t * 0.23) + 0.6 * sin(p.z * 3.1 - t * 0.17 + 1.3) + 0.3 * sin(p.x * 5.0 + p.y * 4.0 + t * 0.41),
        0.8 * sin(p.x * 1.9 - t * 0.19 + 2.1) + 0.5 * sin(p.z * 2.7 + t * 0.26) + 0.3 * sin(p.x * 6.0 - p.z * 4.0 + t * 0.37),
        sin(p.x * 2.1 + t * 0.21 + 4.0) + 0.6 * sin(p.y * 2.9 - t * 0.24)) * 0.052;
}

@vertex
fn vs_dust(@builtin(vertex_index) vi: u32, @builtin(instance_index) k: u32) -> Mote {
    var o: Mote;
    let id = f32(k);
    let a = vec3<f32>(h3(vec3<f32>(id, 1.7, 9.1)), h3(vec3<f32>(id, 5.3, 2.9)), h3(vec3<f32>(id, 8.9, 4.7)));
    let b = vec3<f32>(h3(vec3<f32>(id, 3.1, 6.3)), h3(vec3<f32>(id, 7.7, 1.1)), h3(vec3<f32>(id, 2.3, 7.9)));
    let t = g.misc.x;
    var p: vec3<f32>;
    var live = 1.0;
    if (k < AIR) {
        // they sink a little, or hang, or are carried up; the room is as long as you walk
        let size = vec3<f32>(5.2, 1.9, 2.9);
        let go = vec3<f32>((b.x - 0.5) * 0.016 + 0.006, (b.y - 0.58) * 0.018, (b.z - 0.5) * 0.012);
        p = a * size + go * t;
        p.x = g.misc.w - size.x * 0.5 + fract((p.x - g.misc.w) / size.x) * size.x;
        p.y = 0.55 + fract(p.y / size.y) * size.y;
        p.z = -1.48 + fract(p.z / size.z) * size.z;
        // in and out at the ends of the box, never all at once
        let edge = min(fract((a.x * size.x + go.x * t - g.misc.w) / size.x), 1.0 - fract((a.x * size.x + go.x * t - g.misc.w) / size.x));
        live = smoothstep(0.0, 0.04, edge) * smoothstep(0.55, 0.75, p.y) * smoothstep(2.45, 2.25, p.y) * smoothstep(1.42, 1.25, p.z);
    } else {
        // shaken off a record: thrown up, stopped by the air at once, then it hangs there
        let age = g.puff.w;
        let dir = vec3<f32>(a.x - 0.5, 0.15 + a.y * 0.9, a.z * 0.9 - 0.2);
        p = g.puff.xyz + vec3<f32>((b.x - 0.5) * 0.30, 0.0, (b.y - 0.5) * 0.03) + dir * 0.17 * (1.0 - exp(-age * (1.6 + 2.0 * b.z))) - vec3<f32>(0.0, 0.010 * age * b.x, 0.0);
        live = smoothstep(0.0, 0.10, age) * smoothstep(5.5, 1.2, age) * 1.3;
    }
    p += air(p, t);
    // the air round a flake is never quite still
    p += vec3<f32>(sin(t * (0.9 + b.x) + id), cos(t * (0.8 + b.y) + id * 1.7), sin(t * (0.7 + b.z) + id * 2.3)) * 0.0028;

    let c = g.view_proj * vec4<f32>(p, 1.0);
    let far = c.w;                                       // straight ahead, as the lens measures it
    let to_px = 1.29 * g.lens.w / max(far, 0.05);                   // pixels in a metre there
    // most are fine, a few are big
    let r = (0.13 + 0.62 * pow(a.y * 0.5 + b.z * 0.5, 3.6)) * 0.001;
    let lint = h3(vec3<f32>(id, 4.4, 4.4)) > 0.945;
    let len = select(0.0, (0.0009 + 0.0022 * b.y) * to_px, lint);
    let blur = min(abs(far - g.lens.x) / far * g.lens.y, 0.030 * g.lens.w);
    let sharp = max(r * to_px, 0.74 * g.lens.w / 1000.0);
    let rad = sqrt(sharp * sharp + blur * blur);

    // sun through the panes, a little of the spots, hardly anything in the shade
    let lk = normalize(g.key_dir.xyz);
    let sun = g.key_col.rgb * sunlit(p, lk, 0.25);
    let kx = round((p.x - g.lamp_pos.y) / g.lamp_pos.x) * g.lamp_pos.x + g.lamp_pos.y;
    let spot_at = vec3<f32>(kx, 2.44, -0.66) - p;
    let cone = smoothstep(0.80, 0.985, dot(normalize(spot_at), normalize(vec3<f32>(0.0, 0.80, 0.86)))) / (dot(spot_at, spot_at) + 0.15);
    let near_lamp = vec3<f32>(-from_mid(p.x, g.sign_pos.x), g.sign_pos.yz - p.yz);
    let light = sun * 1.0 + g.lamp_col.rgb * g.lamp_pos.w * (cone * 0.9 + 0.16) + g.sign_col.rgb * g.sign_col.w * 0.16 / (dot(near_lamp, near_lamp) + 0.05);
    // a flake flashes when its flat side comes round
    let turn = t * (0.5 + 1.9 * b.x) + a.z * 40.0;
    let flash = 0.42 + 2.4 * pow(abs(sin(turn)), 14.0) + 0.35 * abs(sin(turn * 0.37 + a.x * 9.0));
    // the same light, spread over the disc it's blurred into
    let solid = r * to_px;
    let area = (solid * solid * 3.14 + solid * 0.5 * len) / (3.14 * rad * rad + 2.0 * rad * len);
    o.light = light * vec3<f32>(1.0, 0.95, 0.86) * flash * live * area * mix(7.0, 34.0, b.z * b.z * b.z);
    o.light = o.light / (1.0 + max(o.light.r, o.light.g) * 0.55);
    let bend = (a.x - 0.5) * 1.3;
    let spin = a.y * 6.28 + t * (b.y - 0.5) * 0.5;
    o.shape = vec4<f32>(rad, len, bend, spin);
    o.away = far;
    var corners = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0));
    o.at = corners[vi] * (rad + len + 1.5);
    // too dim to see: nothing to draw
    let there = c.w > 0.12 && max(o.light.r, o.light.g) > 0.0015 && live > 0.001;
    o.clip = select(vec4<f32>(2.0, 2.0, 2.0, 1.0), vec4<f32>(c.xy + o.at * vec2<f32>(2.0 / g.lens.z, 2.0 / g.lens.w) * c.w, 0.0, c.w), there);
    return o;
}

struct Haze { @builtin(position) pos: vec4<f32>, @location(0) at: vec2<f32> };
@vertex
fn vs_haze(@builtin(vertex_index) i: u32) -> Haze {
    var o: Haze;
    o.at = vec2<f32>(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1));
    o.pos = vec4<f32>(o.at, 0.0, 1.0);
    return o;
}
/// What's too fine to see one by one: the sun's beams stand in the air, thicker in some places than in others.
@fragment
fn fs_haze(i: Haze) -> @location(0) vec4<f32> {
    let ray = g.ahead.xyz + g.right.xyz * i.at.x + g.up.xyz * i.at.y;
    let far = textureLoad(room, vec2<i32>(i.pos.xy), 0).a;
    let lk = normalize(g.key_dir.xyz);
    let start = fract(52.9829189 * fract(dot(i.pos.xy, vec2<f32>(0.06711056, 0.00583715))));
    var sum = 0.0;
    const N = 34;
    let step = far / f32(N);
    for (var k = 0; k < N; k++) {
        let p = g.eye.xyz + ray * (f32(k) + start) * step;
        // far away the stripes are too thin to tell apart
        let lit = sunlit(p, lk, 0.40 + 0.5 * smoothstep(2.6, 5.5, (f32(k) + start) * step));
        if (lit > 0.0) {
            let q = p * 2.6 + vec3<f32>(g.misc.x * 0.045, -g.misc.x * 0.016, g.misc.x * 0.03);
            sum += lit * (0.35 + 1.3 * smoothstep(0.25, 0.8, vnoise(q)));
        }
    }
    return vec4<f32>(g.key_col.rgb * sum * step * 0.0062, 0.0);
}

@fragment
fn fs_dust(i: Mote) -> @location(0) vec4<f32> {
    // behind something: gone, softly for what's out of focus
    let wall = textureLoad(room, vec2<i32>(i.clip.xy), 0).a;
    let open = smoothstep(-0.02, 0.05, wall - i.away);
    let rad = i.shape.x;
    var d = length(i.at);
    if (i.shape.y > 0.0) {
        // lint: a short bent thread
        let c = cos(i.shape.w);
        let s = sin(i.shape.w);
        var q = vec2<f32>(c * i.at.x + s * i.at.y, -s * i.at.x + c * i.at.y);
        q.y += i.shape.z * (q.x * q.x / max(i.shape.y, 0.5) - i.shape.y * 0.4);
        d = length(vec2<f32>(max(abs(q.x) - i.shape.y, 0.0), q.y));
    }
    let soft = 0.65 + rad * 0.10;
    let disc = 1.0 - smoothstep(rad - soft, rad + soft, d);
    // a real lens: the rim of the disc a little brighter than its middle
    let rim = mix(1.0, 0.80 + 0.42 * smoothstep(0.35, 0.95, d / rad), smoothstep(3.0, 8.0, rad));
    return vec4<f32>(i.light * disc * rim * open, 0.0);
}
