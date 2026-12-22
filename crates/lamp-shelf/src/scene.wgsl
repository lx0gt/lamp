// lamp shelf: one shader for every surface in the room. Materials are procedural so the room looks real
// without shipping texture files: walnut-grain shelf, plaster wall, oak floor, card sleeves with wear, vinyl.

struct Globals {
    view_proj: mat4x4<f32>,
    light_vp: mat4x4<f32>,
    eye: vec4<f32>,
    key_dir: vec4<f32>,   // toward the light
    key_col: vec4<f32>,
    fill_dir: vec4<f32>,
    fill_col: vec4<f32>,
    misc: vec4<f32>,      // time, beat, shelf depth, camera x
    lamp_pos: vec4<f32>,  // middle of the shade; how bright
    lamp_col: vec4<f32>,
    sign_pos: vec4<f32>,  // centre on the wall; width
    sign_col: vec4<f32>,  // colour; how bright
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

fn walnut(p_in: vec3<f32>, axis: f32) -> Surf {
    // grain runs along the board's long axis
    var p = p_in;
    if (axis < 0.5) { p = p_in.yzx; } else if (axis < 1.5) { p = p_in.zxy; }
    let q = p + vec3<f32>(fbm(p * 2.1) * 0.012, fbm(p.yzx * 2.3) * 0.012, 0.0);
    let streak = fbm(vec3<f32>(q.x * 95.0, q.y * 95.0, q.z * 2.2));
    let broad = fbm(vec3<f32>(q.x * 17.0, q.y * 17.0, q.z * 0.8) + 4.0);
    let fine = vnoise(vec3<f32>(q.x * 620.0, q.y * 620.0, q.z * 14.0));
    let pore = smoothstep(0.70, 0.90, fine) * 0.22;
    let light_c = vec3<f32>(0.255, 0.128, 0.064);
    let dark_c = vec3<f32>(0.078, 0.036, 0.020);
    var s: Surf;
    s.albedo = mix(dark_c, light_c, clamp(streak * 0.85 + broad * 0.55 - 0.15, 0.0, 1.0)) * (1.0 - pore);
    s.rough = 0.42 + 0.12 * fine;
    s.metal = 0.0;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = vec3<f32>(0.0);
    return s;
}

/// The neon sign: tube, close glow, wide glow.
fn sign_at(p: vec2<f32>) -> vec3<f32> {
    let q = (p - g.sign_pos.xy) / g.sign_pos.w;
    if (abs(q.x) > 0.5 || abs(q.y) > 0.5) { return vec3<f32>(0.0); }
    let e = smoothstep(0.5, 0.40, abs(q.x)) * smoothstep(0.5, 0.40, abs(q.y));
    let t = textureSampleLevel(art, lin, vec2<f32>(q.x + 0.5, 0.5 - q.y), 240, 0.0).rgb;
    return vec3<f32>(t.r, t.g, t.b * e);
}

fn plaster(p: vec3<f32>) -> Surf {
    var s: Surf;
    // hand-trowelled limewash, painted the colour of a late evening
    let n = fbm(p * 5.0) * 0.6 + fbm(p * vec3<f32>(23.0, 31.0, 1.0)) * 0.4;
    s.albedo = mix(vec3<f32>(0.088, 0.070, 0.105), vec3<f32>(0.140, 0.112, 0.160), smoothstep(0.2, 0.8, n));
    s.rough = 0.9;
    s.metal = 0.0;
    let e = 0.004;
    let h0 = fbm(p * 38.0);
    s.n = vec3<f32>(h0 - fbm((p + vec3<f32>(e, 0.0, 0.0)) * 38.0), h0 - fbm((p + vec3<f32>(0.0, e, 0.0)) * 38.0), 0.0) * 0.9;
    s.aniso = 0.0;
    let t = sign_at(p.xy);
    // unlit glass is still there, and throws a small shadow
    let back = sign_at(p.xy + vec2<f32>(-0.006, 0.010));
    s.albedo *= 1.0 - 0.5 * back.g;
    s.albedo = mix(s.albedo, vec3<f32>(0.55, 0.54, 0.56), t.r * 0.8);
    let on = g.sign_col.w;
    let flick = 1.0 - 0.10 * step(0.985, h3(vec3<f32>(floor(g.misc.x * 14.0), 3.0, 1.0)));
    s.emissive = (mix(g.sign_col.rgb, vec3<f32>(1.0), 0.45) * smoothstep(0.35, 0.9, t.r) * 3.6 + g.sign_col.rgb * (t.g * 2.6 + t.b * t.b * 0.42)) * on * flick;
    return s;
}

fn oak_floor(p: vec3<f32>) -> Surf {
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
    s.albedo = mix(vec3<f32>(0.085, 0.045, 0.026), vec3<f32>(0.25, 0.140, 0.078), clamp(0.05 + 0.75 * grain + 0.35 * tint, 0.0, 1.0)) * mix(0.25, 1.0, seam) * (1.0 - 0.16 * pores);
    s.rough = mix(0.8, 0.32 + 0.1 * grain, seam);
    s.metal = 0.0;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = vec3<f32>(0.0);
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
    let layer = i32(i.params.x + 0.5);
    let card = i.color.rgb;
    let seed = i.params.w;
    let uv = i.uv;
    // ring wear and edge wear on the cover: years on a shelf
    let c = uv - vec2<f32>(0.5);
    let ring = smoothstep(0.012, 0.0, abs(length(c) - 0.43)) * 0.12 * seed;
    let edge = 1.0 - smoothstep(0.0, 0.025, min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)));
    let paper = fbm(vec3<f32>(uv * 240.0, seed * 10.0));
    if (i.face == 0u) {
        // front cover
        let a = srgb_to_lin(textureSampleGrad(art, lin, uv, layer, dpdx_uv, dpdy_uv).rgb);
        s.albedo = mix(a, vec3<f32>(0.8, 0.78, 0.74), edge * (0.05 + 0.5 * smoothstep(0.45, 0.75, vnoise(vec3<f32>(uv * 26.0, seed * 30.0)))) * (0.4 + seed) + ring) * (0.96 + 0.08 * paper);
        s.rough = 0.48 + 0.15 * paper; // laminated card
    } else if (i.face == 1u) {
        // back cover: the art, dimmed and soft, with lines of a track list
        let a = srgb_to_lin(textureSampleLevel(art, lin, uv, layer, 5.0).rgb) * 0.45;
        let line = step(0.55, fract(uv.y * 34.0)) * step(0.18, uv.x) * step(uv.x, 0.18 + 0.5 * h3(vec3<f32>(floor(uv.y * 34.0), seed, 1.0)) + 0.1) * step(0.25, uv.y) * step(uv.y, 0.8);
        s.albedo = mix(a, vec3<f32>(0.75), line * 0.45) + edge * 0.08;
        s.rough = 0.62;
    } else if (i.face == 4u) {
        // spine, facing out of the shelf: printed title
        let sp = textureSampleGrad(spines, lin, vec2<f32>(uv.y, 1.0 - uv.x), i32(i.params.y + 0.5), vec2<f32>(dpdx_uv.y, -dpdx_uv.x) * 0.8, vec2<f32>(dpdy_uv.y, -dpdy_uv.x) * 0.8).rgb;
        // folded card is round across the spine, and rubbed pale at its ends
        s.n = i.ex * (uv.x - 0.5) * 1.5;
        let rub = (1.0 - smoothstep(0.0, 0.02 + 0.03 * seed, min(uv.y, 1.0 - uv.y))) * vnoise(vec3<f32>(uv.y * 160.0, uv.x * 4.0, seed * 40.0));
        s.albedo = mix(srgb_to_lin(sp) * (0.92 + 0.12 * paper), vec3<f32>(0.62, 0.58, 0.52), rub * 0.6);
        s.albedo *= mix(0.35, 1.0, smoothstep(0.5, 0.40, abs(uv.x - 0.5)));
        s.rough = 0.42 + 0.1 * paper;
    } else {
        // cut card edges
        s.albedo = card * 0.55 + vec3<f32>(0.05);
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

/// The lampshade: linen lit from inside, with lamp's squiggle painted round it.
fn shade_cloth(i: VOut) -> Surf {
    var s: Surf;
    let y = i.unit.y;                               // -1 bottom .. 1 top
    let a = atan2(i.unit.z, i.unit.x) / 6.2831853;
    let weave = 0.90 + 0.10 * vnoise(vec3<f32>(a * 900.0, y * 95.0, 1.0)) * vnoise(vec3<f32>(a * 120.0, y * 700.0, 5.0)) * 2.0;
    let z = abs(fract(a * 9.0 + 0.25) - 0.5) * 2.0;     // the zigzag from lamp's mark
    let line = 1.0 - smoothstep(0.10, 0.16, abs(y - (z - 0.5) * 0.85));
    let trim = max(smoothstep(0.88, 0.92, abs(y)), 0.0);
    let on = g.lamp_pos.w;
    let hot = 0.55 + 0.75 * exp(-(y + 0.15) * (y + 0.15) * 2.4);
    s.albedo = vec3<f32>(0.62, 0.55, 0.45) * weave * (1.0 - 0.75 * max(line, trim * 0.6));
    s.rough = 0.95;
    s.metal = 0.0;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = mix(g.lamp_col.rgb, vec3<f32>(1.0, 0.72, 0.42), 0.35) * hot * weave * on * 1.75 * (1.0 - 0.72 * max(line, trim * 0.7));
    return s;
}

/// A glazed egg the colour of midnight, with a night sky on it.
fn night_egg(i: VOut) -> Surf {
    var s: Surf;
    let p = i.unit * vec3<f32>(1.0, 1.35, 1.0);
    var c = mix(vec3<f32>(0.022, 0.016, 0.070), vec3<f32>(0.095, 0.035, 0.150), smoothstep(-1.0, 1.1, p.y + fbm(p * 2.2) * 0.8 - 0.3));
    let q = p * 9.0;
    let id = floor(q);
    let f = fract(q) - 0.5 - (vec3<f32>(h3(id), h3(id + 9.0), h3(id + 17.0)) - 0.5) * 0.5;
    let star = step(0.80, h3(id + 4.0)) * smoothstep(0.16, 0.05, length(f));
    let twinkle = 0.55 + 0.45 * sin(g.misc.x * (1.0 + 3.0 * h3(id)) + h3(id + 2.0) * 6.28);
    s.albedo = mix(c, vec3<f32>(0.75, 0.52, 0.20), star);
    s.rough = 0.10;
    s.metal = star * 0.8;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = vec3<f32>(1.0, 0.75, 0.38) * star * twinkle * (0.5 + 1.4 * i.params.x);
    return s;
}

fn cactus(i: VOut) -> Surf {
    var s: Surf;
    let a = atan2(i.unit.z, i.unit.x);
    let rib = sin(a * 11.0);
    s.albedo = mix(vec3<f32>(0.020, 0.062, 0.026), vec3<f32>(0.075, 0.165, 0.060), rib * 0.5 + 0.5);
    let sp = step(0.93, h3(floor(vec3<f32>(a * 14.0, i.unit.y * 16.0, 2.0)))) * smoothstep(0.4, 0.9, rib);
    s.albedo = mix(s.albedo, vec3<f32>(0.7, 0.62, 0.45), sp);
    s.rough = 0.6;
    s.metal = 0.0;
    s.n = normalize(cross(i.axis_w, i.nrm) + vec3<f32>(1.3e-4, 0.7e-4, 1.1e-4)) * cos(a * 11.0) * 0.6;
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
        s.albedo = srgb_to_lin(textureSampleLevel(art, lin, luv, i32(i.params.x + 0.5), 0.0).rgb) * 0.92;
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

/// Ambient occlusion worked out from the shelf itself: corners and the depths of each cube go dark, the wall
/// darkens around the shelf, and the floor has a contact shadow in front of it.
const UW: f32 = 1.815;
const UH: f32 = 0.762;
fn shelf_ao(w: vec3<f32>, n: vec3<f32>, mat: u32, held: bool) -> f32 {
    if (held) { return 1.0; }
    let pitch = UW + 0.06;
    let units = max(g.key_dir.w, 1.0);
    let ui = clamp(floor((w.x + UW * 0.5) / pitch), 0.0, units - 1.0);
    let x = w.x + UW * 0.5 - ui * pitch;
    let ox = max(max(-x, x - UW), 0.0);
    let oy = max(w.y - UH, 0.0);
    if (mat == 0u) {
        let dist = length(vec2<f32>(ox, oy));
        let inside = step(dist, 0.0001);
        return mix(mix(0.50, 1.0, smoothstep(0.0, 0.34, dist)), 0.16, inside);
    }
    if (mat == 1u) {
        let dist = length(vec2<f32>(ox, max(w.z, 0.0)));
        return mix(0.22, 1.0, smoothstep(0.0, 0.24, dist)) * mix(1.0, 0.4, step(w.z, 0.0) * step(ox, 0.0));
    }
    if (w.y > UH - 0.002 || w.z > 0.0 || ox > 0.0) {
        // on top of the shelf: things standing there darken where they meet it
        return mix(0.5, 1.0, smoothstep(0.0, 0.05, abs(w.y - UH) + 0.03));
    }
    let cell = 0.351;
    let cx = fract((x - 0.038) / cell) * cell;
    let cy = fract((w.y - 0.038) / cell) * cell;
    let dx = min(cx, 0.335 - cx);
    let dy = min(cy, 0.335 - cy);
    let d = clamp(-w.z / g.misc.z, 0.0, 1.0);
    var ao = mix(1.0, 0.30, smoothstep(0.0, 0.85, d));
    if (mat == 2u) {
        ao *= mix(mix(0.45, 1.0, smoothstep(0.0, 0.08, dx)), 1.0, max(abs(n.x), smoothstep(0.02, 0.0, d)));
        ao *= mix(mix(0.45, 1.0, smoothstep(0.0, 0.08, dy)), 1.0, max(abs(n.y), smoothstep(0.02, 0.0, d)));
    } else {
        ao *= mix(0.62, 1.0, smoothstep(0.0, 0.10, cy));
        ao *= mix(0.75, 1.0, smoothstep(0.335, 0.25, cy));
    }
    return ao;
}

/// Light from the lamp: straight up and down out of the shade, soft through the cloth.
fn from_lamp(w: vec3<f32>, n: vec3<f32>, v: vec3<f32>, s: Surf, f0: vec3<f32>, ao: f32) -> vec3<f32> {
    let on = g.lamp_pos.w;
    let to = g.lamp_pos.xyz - w;
    let d2 = dot(to, to);
    let l = to / sqrt(d2);
    // the open ends of the shade throw two hard-edged cones; between them light only comes through the linen
    let up = smoothstep(0.62, 0.74, -l.y);
    let down = smoothstep(0.58, 0.72, l.y);
    let beam = 0.34 + 1.9 * up + 1.5 * down;
    // the top board keeps it out of the cubes; a little spills over the front edge
    let under = smoothstep(UH - 0.03, UH + 0.002, w.y);
    let open = mix(0.30 * smoothstep(-0.05, 0.10, w.z) + 0.05, 1.0, under);
    let e = g.lamp_col.rgb * on * beam * open * 0.80 / (d2 + 0.045);
    let nl = max(dot(n, l), 0.0);
    let sp = ggx(n, v, l, max(s.rough, 0.14), f0);
    return (s.albedo * (1.0 - s.metal) / 3.14159 + sp) * e * nl * mix(ao, 1.0, 0.5);
}

/// The sign washes the wall and whatever stands near it.
fn from_sign(w: vec3<f32>, n: vec3<f32>, v: vec3<f32>, s: Surf, f0: vec3<f32>, ao: f32) -> vec3<f32> {
    let to = g.sign_pos.xyz + vec3<f32>(0.0, 0.0, 0.05) - w;
    let d2 = dot(to, to);
    let l = to / sqrt(d2);
    let nl = max(dot(n, l) * 0.75 + 0.25, 0.0);
    let under = mix(0.12, 1.0, smoothstep(UH - 0.02, UH + 0.002, w.y));
    let e = g.sign_col.rgb * g.sign_col.w * under * 0.30 / (d2 + 0.05);
    return (s.albedo * (1.0 - s.metal) / 3.14159 + ggx(n, v, l, max(s.rough, 0.2), f0)) * e * nl * ao;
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
    if (mat == 0u) { s = plaster(i.world); }
    else if (mat == 1u) { s = oak_floor(i.world); }
    else if (mat == 2u) { s = walnut(i.local + i.center_w, i.params.z); }
    else if (mat == 3u) { s = sleeve(i, ddx, ddy); }
    else if (mat == 5u) { s = satin(i); }
    else if (mat == 6u) { s = shade_cloth(i); }
    else if (mat == 7u) { s = night_egg(i); }
    else if (mat == 8u) { s = cactus(i); }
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
    if (dot(n, v) < 0.0 && (mat == 4u || mat == 6u)) { n = -n; }
    let f0 = mix(vec3<f32>(0.04), s.albedo, s.metal);
    let diff = s.albedo * (1.0 - s.metal) / 3.14159;

    let lk = normalize(g.key_dir.xyz);
    let lf = normalize(g.fill_dir.xyz);
    let held = i.world.z > 0.35 && mat >= 3u;
    let sh = select(shadow(i.world, base), 1.0, held);
    var col = vec3<f32>(0.0);
    let ao = shelf_ao(i.world, base, mat, held);
    // the room falls away into the dark beyond the shelf
    let px = (i.world.x - g.misc.w) / 1.7;
    let py = (i.world.y - 0.55) / 1.1;
    let pool = select(mix(0.30, 1.0, exp(-(px * px + py * py))), 1.0, held);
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
    col += (diff + spec_k) * g.key_col.rgb * nlk * sh * pool * key;
    col += (diff + spec_f) * g.fill_col.rgb * nlf * ao;
    if (!held) {
        col += from_lamp(i.world, n, v, s, f0, ao);
        col += from_sign(i.world, n, v, s, f0, ao);
    } else {
        // in your hand, the lamp's light comes over your shoulder
        col += (diff * 0.55) * g.lamp_col.rgb * g.lamp_pos.w * max(dot(n, normalize(vec3<f32>(-0.75, 0.5, 0.5))), 0.0);
    }
    // bounce: warm off the wood, cool off the wall
    let hemi = mix(vec3<f32>(0.105, 0.070, 0.055), vec3<f32>(0.075, 0.078, 0.120), n.y * 0.5 + 0.5) * 1.25;
    col += s.albedo * (1.0 - s.metal * 0.7) * hemi * ao * mix(0.55, 1.0, pool);
    // soft environment reflection so glossy things never look flat
    let r = reflect(-v, n);
    let env = mix(vec3<f32>(0.040, 0.030, 0.035), vec3<f32>(0.24, 0.21, 0.23), smoothstep(-0.3, 0.8, r.y))
        + g.lamp_col.rgb * g.lamp_pos.w * 0.9 * pow(max(dot(r, normalize(g.lamp_pos.xyz - i.world)), 0.0), mix(60.0, 6.0, s.rough)) * step(UH - 0.01, i.world.y);
    let fres = f0 + (max(vec3<f32>(1.0 - s.rough), f0) - f0) * pow(saturate(1.0 - dot(n, v)), 5.0);
    col += env * fres * (1.0 - s.rough * 0.7) * mix(ao, 1.0, 0.25);
    if (mat == 1u) {
        // a waxed floor: the lit shelf stands in it, blurred
        let side = pow(abs(i.world.x - g.misc.w) / 1.05, 2.0);
        let up = exp(-max(i.world.z, 0.0) * 2.6) * exp(-side * side);
        col += vec3<f32>(0.060, 0.030, 0.018) * up * (0.5 + 0.5 * vnoise(vec3<f32>(i.world.x * 9.0, 1.0, i.world.z * 3.0)));
    }
    return clean(col + s.emissive);
}

/// The room: colour, and how far away it is (for the lens).
@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    return vec4<f32>(surface(i), distance(g.eye.xyz, i.world));
}

/// Whatever is in your hand: colour and coverage.
@fragment
fn fs_held(i: VOut) -> @location(0) vec4<f32> {
    return vec4<f32>(surface(i), 1.0);
}
