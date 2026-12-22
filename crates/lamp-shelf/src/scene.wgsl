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
    misc: vec4<f32>,      // time, shelf front z, shelf depth, unused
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
};

@vertex
fn vs(v: VIn) -> VOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    let local = v.pos * v.scale_mat.xyz;
    let world = m * vec4<f32>(local, 1.0);
    var o: VOut;
    o.clip = g.view_proj * world;
    o.world = world.xyz;
    o.nrm = normalize((m * vec4<f32>(v.nrm, 0.0)).xyz);
    o.uv = v.uv;
    o.local = local;
    o.face = u32(v.face + 0.5);
    o.mat = u32(v.scale_mat.w + 0.5);
    o.params = v.params;
    o.color = v.color;
    o.unit = v.pos;
    o.axis_w = normalize((m * vec4<f32>(0.0, 1.0, 0.0, 0.0)).xyz);
    o.center_w = m[3].xyz;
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
    let light_c = vec3<f32>(0.205, 0.112, 0.062);
    let dark_c = vec3<f32>(0.070, 0.036, 0.021);
    var s: Surf;
    s.albedo = mix(dark_c, light_c, clamp(streak * 0.85 + broad * 0.55 - 0.15, 0.0, 1.0)) * (1.0 - pore);
    s.rough = 0.42 + 0.12 * fine;
    s.metal = 0.0;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = vec3<f32>(0.0);
    return s;
}

fn plaster(p: vec3<f32>) -> Surf {
    var s: Surf;
    let n = fbm(p * 7.0) * 0.6 + fbm(p * 41.0) * 0.4;
    s.albedo = vec3<f32>(0.52, 0.475, 0.42) * (0.90 + 0.16 * n);
    s.rough = 0.93;
    s.metal = 0.0;
    s.n = vec3<f32>((vnoise(p * 90.0) - 0.5) * 0.06, 0.0, (vnoise(p.yzx * 90.0) - 0.5) * 0.06);
    s.aniso = 0.0;
    s.emissive = vec3<f32>(0.0);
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
    s.albedo = mix(vec3<f32>(0.115, 0.066, 0.036), vec3<f32>(0.30, 0.185, 0.105), clamp(0.05 + 0.75 * grain + 0.35 * tint, 0.0, 1.0)) * mix(0.25, 1.0, seam) * (1.0 - 0.16 * pores);
    s.rough = mix(0.8, 0.32 + 0.1 * grain, seam);
    s.metal = 0.0;
    s.n = vec3<f32>(0.0);
    s.aniso = 0.0;
    s.emissive = vec3<f32>(0.0);
    return s;
}

fn srgb_to_lin(c: vec3<f32>) -> vec3<f32> {
    return pow(c, vec3<f32>(2.2));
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
        let a = srgb_to_lin(textureSampleLevel(art, lin, uv, layer, clamp(log2(max(length(dpdx_uv), length(dpdy_uv)) * 512.0), 0.0, 6.0)).rgb);
        s.albedo = mix(a, vec3<f32>(0.8, 0.78, 0.74), edge * 0.35 + ring) * (0.96 + 0.08 * paper);
        s.rough = 0.48 + 0.15 * paper; // laminated card
    } else if (i.face == 1u) {
        // back cover: the art, dimmed and soft, with lines of a track list
        let a = srgb_to_lin(textureSampleLevel(art, lin, uv, layer, 5.0).rgb) * 0.45;
        let line = step(0.55, fract(uv.y * 34.0)) * step(0.18, uv.x) * step(uv.x, 0.18 + 0.5 * h3(vec3<f32>(floor(uv.y * 34.0), seed, 1.0)) + 0.1) * step(0.25, uv.y) * step(uv.y, 0.8);
        s.albedo = mix(a, vec3<f32>(0.75), line * 0.45) + edge * 0.08;
        s.rough = 0.62;
    } else if (i.face == 4u) {
        // spine, facing out of the shelf: printed title
        let sp = textureSampleLevel(spines, lin, vec2<f32>(uv.y, 1.0 - uv.x), i32(i.params.y + 0.5), clamp(log2(max(length(vec2<f32>(dpdx_uv.y * 1024.0, dpdx_uv.x * 64.0)), length(vec2<f32>(dpdy_uv.y * 1024.0, dpdy_uv.x * 64.0)))) - 0.6, 0.0, 6.0)).rgb;
        s.albedo = srgb_to_lin(sp) * (0.92 + 0.12 * paper);
        s.rough = 0.55;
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
    let texel = 1.0 / 2048.0;
    var sum = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            sum += textureSampleCompareLevel(shadow_map, shadow_cmp, uv + vec2<f32>(f32(x), f32(y)) * texel * 1.5, ndc.z - 0.0015);
        }
    }
    return sum / 25.0;
}

fn ggx(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rough: f32, f0: vec3<f32>) -> vec3<f32> {
    let h = normalize(v + l);
    let a = rough * rough;
    let a2 = a * a;
    let nh = max(dot(n, h), 0.0);
    let nv = max(dot(n, v), 0.001);
    let nl = max(dot(n, l), 0.0);
    let d = a2 / (3.14159 * pow(nh * nh * (a2 - 1.0) + 1.0, 2.0));
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    let gv = nv / (nv * (1.0 - k) + k);
    let gl = nl / (nl * (1.0 - k) + k);
    let f = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - max(dot(h, v), 0.0), 5.0);
    return d * gv * gl * f / max(4.0 * nv * nl, 0.001);
}

/// Ambient occlusion worked out from the shelf itself: corners and the depths of each cube go dark, the wall
/// darkens around the shelf, and the floor has a contact shadow in front of it.
const UW: f32 = 1.464;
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
        return mix(mix(0.42, 1.0, smoothstep(0.0, 0.42, dist)), 0.16, inside);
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
    var ao = mix(1.0, 0.22, smoothstep(0.0, 0.8, d));
    if (mat == 2u) {
        ao *= mix(mix(0.45, 1.0, smoothstep(0.0, 0.08, dx)), 1.0, max(abs(n.x), smoothstep(0.02, 0.0, d)));
        ao *= mix(mix(0.45, 1.0, smoothstep(0.0, 0.08, dy)), 1.0, max(abs(n.y), smoothstep(0.02, 0.0, d)));
    } else {
        ao *= mix(0.62, 1.0, smoothstep(0.0, 0.10, cy));
        ao *= mix(0.75, 1.0, smoothstep(0.335, 0.25, cy));
    }
    return ao;
}

struct FOut {
    @location(0) color: vec4<f32>,
};

@fragment
fn fs(i: VOut) -> FOut {
    var s: Surf;
    let mat = i.mat;
    let ddx = dpdx(i.uv);
    let ddy = dpdy(i.uv);
    if (mat == 0u) { s = plaster(i.world); }
    else if (mat == 1u) { s = oak_floor(i.world); }
    else if (mat == 2u) { s = walnut(i.local, i.params.z); }
    else if (mat == 3u) { s = sleeve(i, ddx, ddy); }
    else if (mat == 5u) { s = satin(i); }
    else { s = vinyl(i); }

    var n = normalize(i.nrm + s.n);
    let v = normalize(g.eye.xyz - i.world);
    if (dot(n, v) < 0.0 && mat == 4u) { n = -n; }
    let f0 = mix(vec3<f32>(0.04), s.albedo, s.metal);
    let diff = s.albedo * (1.0 - s.metal) / 3.14159;

    let lk = normalize(g.key_dir.xyz);
    let lf = normalize(g.fill_dir.xyz);
    let sh = shadow(i.world, n);
    var col = vec3<f32>(0.0);
    let held = i.world.z > 0.35 && mat >= 3u;
    let ao = shelf_ao(i.world, normalize(i.nrm), mat, held);
    // the lamp makes a pool of light around the shelf; the room falls away into shade
    let px = (i.world.x - g.misc.w) / 1.25;
    let py = (i.world.y - 0.62) / 0.85;
    let pool = select(mix(0.16, 1.0, exp(-(px * px + py * py))), 0.46, held);
    let nlk = max(dot(n, lk), 0.0);
    let nlf = max(dot(n, lf), 0.0);
    var spec_k = ggx(n, v, lk, max(s.rough, 0.08), f0);
    var spec_f = ggx(n, v, lf, max(s.rough, 0.08), f0);
    if (s.aniso > 0.0) {
        // vinyl: the grooves run in circles, so the highlight is a bright streak across the record
        let tw = normalize(cross(i.axis_w, i.world - i.center_w) + vec3<f32>(1e-5, 0.0, 0.0));
        let hk = normalize(v + lk);
        let hf = normalize(v + lf);
        let pk = normalize(hk - n * dot(n, hk) + vec3<f32>(1e-5));
        let pf = normalize(hf - n * dot(n, hf) + vec3<f32>(1e-5));
        let ak = pow(max(0.0, 1.0 - pow(dot(tw, pk), 2.0)), 70.0);
        let af = pow(max(0.0, 1.0 - pow(dot(tw, pf), 2.0)), 45.0);
        let r = length(i.unit.xz);
        let micro = 0.75 + 0.25 * sin(r * 900.0);
        spec_k = spec_k * 0.05 + vec3<f32>(ak) * s.aniso * 0.13 * micro;
        spec_f = spec_f * 0.05 + vec3<f32>(af) * s.aniso * 0.10 * micro;
    }
    col += (diff + spec_k) * g.key_col.rgb * nlk * sh * pool;
    col += (diff + spec_f) * g.fill_col.rgb * nlf * ao;
    // sky / room bounce
    let hemi = mix(vec3<f32>(0.11, 0.085, 0.07), vec3<f32>(0.16, 0.17, 0.19), n.y * 0.5 + 0.5);
    col += s.albedo * hemi * ao * mix(0.6, 1.0, pool);
    // soft environment reflection so glossy things never look flat
    let r = reflect(-v, n);
    let env = mix(vec3<f32>(0.05, 0.04, 0.035), vec3<f32>(0.32, 0.30, 0.28), smoothstep(-0.2, 0.8, r.y));
    let fres = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - max(dot(n, v), 0.0), 5.0);
    col += env * fres * (1.0 - s.rough) * 0.6 * ao;
    col += s.emissive;
    var o: FOut;
    o.color = vec4<f32>(col, 1.0);
    return o;
}
