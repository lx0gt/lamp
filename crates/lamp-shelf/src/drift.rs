//! The "drift" visual: a pickup truck going sideways on a wide desert road, filmed from far off with the zoom all the way
//! in. The truck is real (drive.rs), the place and the people are a picture, and then it all goes through a phone: sensor,
//! lens, hand and video coding.
use crate::drive::{self, Car, Keys, ROAD};
use crate::gpu::Gpu;
use crate::tune;
use crate::viz::Show;
use bytemuck::{Pod, Zeroable};
use glam::{vec2, vec3, Vec2, Vec3};
use wgpu::util::DeviceExt;

type Tex = (wgpu::Texture, wgpu::TextureView);
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEEP: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Lines of the phone's picture, and how many pictures a second.
const LINES: u32 = 368;
const RATE: f32 = 30.;
/// He stands on a car.
const EYE: f32 = 2.8;
/// The marks on the road: how finely, and which part of the ground (from x, from y, long, wide).
const MARKS: (u32, u32) = (8192, 1024);
const GROUND: (f32, f32, f32, f32) = (-170., 8., 340., 52.);
const PUFFS: usize = 260;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct D {
    cam: [f32; 4],
    pan: [f32; 4],
    phone: [f32; 4],
    look: [f32; 4],
    car: [f32; 4],
    sit: [f32; 4],
    roll: [f32; 4],
    mood: [f32; 4],
    was: [f32; 4],
    /// set by hand: the truck's contrast and brightness; how much of a night it is
    tune: [f32; 4],
}
#[derive(Clone, Copy)]
struct Puff {
    at: Vec3,
    v: Vec3,
    size: f32,
    thick: f32,
    sand: f32,
    seed: f32,
    age: f32,
    life: f32,
}
struct Sized {
    phone: (u32, u32),
    car_ms: Tex,
    deep: Tex,
    car: Tex,
    dust: [Tex; 2],
    world: Tex,
    yuv: Tex,
    moves: Tex,
    waves: [Tex; 3],
    film: [Tex; 2],
}
struct Pipes {
    sun: wgpu::RenderPipeline,
    car: wgpu::RenderPipeline,
    dust: wgpu::RenderPipeline,
    world: wgpu::RenderPipeline,
    phone: wgpu::RenderPipeline,
    find: wgpu::RenderPipeline,
    across: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    back: wgpu::RenderPipeline,
}
pub struct Drift {
    pipes: Pipes,
    three: wgpu::BindGroupLayout,
    uni: wgpu::Buffer,
    puff_buf: wgpu::Buffer,
    shared: wgpu::BindGroup,
    none: Tex,
    /// the truck as the sun sees it: how close to it, and a depth of its own
    sun: [Tex; 2],
    /// the marks, how they were before anybody drove here, and which rows changed
    marks: (wgpu::Texture, Vec<u8>, Vec<u8>, (u32, u32)),
    fades: u32,
    body: [(wgpu::Buffer, wgpu::Buffer, u32); 2],
    sized: Option<Sized>,
    flip: usize,

    pub car: Car,
    show: drive::Show,
    puffs: Vec<Puff>,
    knobs: tune::Knobs,
    /// how fast time goes
    pace: f32,
    keys: Keys,
    /// since somebody touched the keys
    hands_off: f32,
    owe: f32,
    rng: u32,
    // the hand with the phone
    cam: Vec3,
    cam_v: Vec3,
    /// where the truck was, and when; how fast he thinks it goes and where he holds it; until he thinks again
    seen: std::collections::VecDeque<(f32, Vec2)>,
    guess: (f32, Vec2),
    mind: f32,
    clock: f32,
    zoom: f32,
    zooming: f32,
    aspect: f32,
    focus: f32,
    due: f32,
    time: f32,
    pictures: u32,
    before: (Vec3, f32, Vec2, [f32; 2]),
    beat: f32,
    punch: f32,
    wild: f32,
    flash: f32,
    blink: f32,
    brake: f32,
    /// it went over: for how long, by the clock on the wall
    over: Option<f32>,
    /// how grey the film is, how black, and how long the truck has been back
    grey: f32,
    black: f32,
    since: f32,
    /// the exhaust: how many more bangs, how long until the next, and how long until it may again
    bangs: (u32, f32, f32),
    gas: bool,
    dropped: bool,
    /// 0 by day, 1 at night, and what it's supposed to be
    night: f32,
    pub dark: bool,
}
/// How long the truck lies there before the film goes black.
const OVER: f32 = 8.;

fn mips(g: &Gpu, layers: &[&[u8]], f: wgpu::TextureFormat) -> Option<Tex> {
    let mut all = vec![];
    for l in layers {
        all.push(image::load_from_memory_with_format(l, image::ImageFormat::Jpeg).ok()?.into_rgba8());
    }
    let (w, h) = all[0].dimensions();
    let n = w.min(h).ilog2() + 1;
    let t = g.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("drift"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: layers.len() as u32 },
        mip_level_count: n,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: f,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (i, p) in all.into_iter().enumerate() {
        let (mut px, mut s) = (p.into_raw(), (w, h));
        for mip in 0..n {
            g.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &t, mip_level: mip, origin: wgpu::Origin3d { x: 0, y: 0, z: i as u32 }, aspect: wgpu::TextureAspect::All },
                &px,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(s.0 * 4), rows_per_image: Some(s.1) },
                wgpu::Extent3d { width: s.0, height: s.1, depth_or_array_layers: 1 },
            );
            px = crate::spine::half(&px, s.0, s.1);
            s = ((s.0 / 2).max(1), (s.1 / 2).max(1));
        }
    }
    let v = t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(if layers.len() > 1 { wgpu::TextureViewDimension::D2Array } else { wgpu::TextureViewDimension::D2 }), ..Default::default() });
    Some((t, v))
}

impl Drift {
    pub fn new(g: &Gpu) -> Option<Self> {
        let d = &g.device;
        let far = mips(g, &[include_bytes!("viz/drift/pano.jpg")], wgpu::TextureFormat::Rgba8Unorm)?;
        let late = mips(g, &[include_bytes!("viz/drift/night.jpg")], wgpu::TextureFormat::Rgba8Unorm)?;
        let ground = mips(g, &[include_bytes!("viz/drift/asphalt.jpg"), include_bytes!("viz/drift/sand.jpg")], wgpu::TextureFormat::Rgba8Unorm)?;
        let coat = mips(g, &[include_bytes!("viz/drift/t0.jpg"), include_bytes!("viz/drift/t1.jpg"), include_bytes!("viz/drift/t2.jpg")], wgpu::TextureFormat::Rgba8Unorm)?;
        let marks = tex(d, MARKS, 1, wgpu::TextureFormat::R8Unorm, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        let none = tex(d, (1, 1), 1, HDR, wgpu::TextureUsages::TEXTURE_BINDING);
        let of_sun = |f| tex(d, (1024, 1024), 1, f, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
        let sun = [of_sun(HDR), of_sun(DEEP)];

        let raw: &[u8] = include_bytes!("viz/drift/car.bin");
        let num = |i: usize| u32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap()) as usize;
        let mut at = 16;
        let mut part = |v: usize, i: usize| {
            let mut buf = |n: usize, usage| { at += n; d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("car"), contents: &raw[at - n..at], usage }) };
            (buf(v * 16, wgpu::BufferUsages::VERTEX), buf(i * 4, wgpu::BufferUsages::INDEX), i as u32)
        };
        let body = [part(num(0), num(1)), part(num(2), num(3))];

        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let t_e = |b, dim| wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: dim, multisampled: false }, count: None };
        let s_e = |b| wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None };
        let (d2, da) = (wgpu::TextureViewDimension::D2, wgpu::TextureViewDimension::D2Array);
        let one = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("drift"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: both, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                s_e(1), s_e(2), t_e(3, d2), t_e(4, da), t_e(5, d2), t_e(6, da), t_e(7, d2),
            ],
        });
        let three = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("drift in"), entries: &[t_e(0, d2), t_e(1, d2), t_e(2, d2), t_e(3, d2)] });
        let uni = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("drift"), contents: bytemuck::bytes_of(&D::default()), usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST });
        let puff_buf = d.create_buffer(&wgpu::BufferDescriptor { label: Some("dust"), size: (PUFFS * 32) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let sampler = |m| d.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: m, address_mode_v: m, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let (clamp, rep) = (sampler(wgpu::AddressMode::ClampToEdge), sampler(wgpu::AddressMode::Repeat));
        let tv = wgpu::BindingResource::TextureView;
        let shared = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("drift"),
            layout: &one,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uni.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&clamp) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&rep) },
                wgpu::BindGroupEntry { binding: 3, resource: tv(&far.1) },
                wgpu::BindGroupEntry { binding: 4, resource: tv(&ground.1) },
                wgpu::BindGroupEntry { binding: 5, resource: tv(&marks.1) },
                wgpu::BindGroupEntry { binding: 6, resource: tv(&coat.1) },
                wgpu::BindGroupEntry { binding: 7, resource: tv(&late.1) },
            ],
        });
        let module = |src: &str| d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("drift"), source: wgpu::ShaderSource::Wgsl([include_str!("full.wgsl"), include_str!("viz/drift/shared.wgsl"), src].concat().into()) });
        let full = |src: &wgpu::ShaderModule, fs: &str| pipe(d, src, "vs_full", fs, &[&one, &three], &[], None, 1, false);
        let (c, u, w, p, k) = (module(include_str!("viz/drift/car.wgsl")), module(include_str!("viz/drift/dust.wgsl")), module(include_str!("viz/drift/world.wgsl")), module(include_str!("viz/drift/phone.wgsl")), module(include_str!("viz/drift/codec.wgsl")));
        let car_v = wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Snorm16x4, 1 => Snorm8x4, 2 => Unorm16x2] };
        let puff_v = wgpu::VertexBufferLayout { array_stride: 32, step_mode: wgpu::VertexStepMode::Instance, attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4] };
        let pipes = Pipes {
            sun: pipe(d, &c, "vs_sun", "fs_sun", &[&one], &[car_v.clone()], Some(DEEP), 1, false),
            car: pipe(d, &c, "vs", "fs", &[&one, &three], &[car_v], Some(DEEP), 4, false),
            dust: pipe(d, &u, "vs", "fs", &[&one], &[puff_v], None, 1, true),
            world: full(&w, "fs"),
            phone: full(&p, "fs"),
            find: full(&k, "find"),
            across: full(&k, "across"),
            down: full(&k, "down"),
            up: full(&k, "up"),
            back: full(&k, "back"),
        };
        let mut me = Self {
            pipes, three, uni, puff_buf, shared, none, sun, marks: (marks.0, vec![0; (MARKS.0 * MARKS.1) as usize], vec![], (0, MARKS.1)), fades: 0, body, sized: None, flip: 0,
            car: Car::default(), show: Default::default(), puffs: vec![], knobs: tune::usual(), pace: 1., keys: Keys::default(), hands_off: 99., owe: 0., rng: 0x2545f491,
            cam: vec3(-0.6, -0.04, 0.), cam_v: Vec3::ZERO, seen: Default::default(), guess: (1., Vec2::ZERO), mind: 0., clock: 0., zoom: 0.10, zooming: 0., aspect: 16. / 9., focus: 0., due: 0., time: 0., pictures: 0, before: (Vec3::ZERO, 0.10, Vec2::ZERO, [0.; 2]),
            beat: 0., punch: 0., wild: 0., flash: 0., blink: 0., brake: 0., over: None, grey: 0., black: 0., since: 99., bangs: (0, 0., 0.), gas: false, dropped: false, night: 0., dark: false,
        };
        me.history();
        Some(me)
    }
    fn dice(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / 16777216.
    }
    /// The road has been used like this before: a few old marks, nearly gone.
    fn history(&mut self) {
        for n in 0..14 {
            let (mut p, mut a) = (vec2((self.dice() - 0.5) * 100., ROAD.0 + (self.dice() - 0.5) * 13.), (self.dice() - 0.5) * 1.2 + if n % 2 == 0 { std::f32::consts::PI } else { 0. });
            let (bend, long, dark) = ((self.dice() - 0.5) * 0.20 * if n % 5 == 0 { 2. } else { 1. }, 12. + 34. * self.dice(), 0.10 + 0.16 * self.dice());
            let wide = 0.35 + 1.0 * self.dice();
            for i in 0..(long / 0.1) as usize {
                a += bend * 0.1;
                p += Vec2::from_angle(a) * 0.1;
                let fade = (i as f32 * 0.02).min(1.) * ((long / 0.1 - i as f32) * 0.015).min(1.);
                let side = Vec2::from_angle(a).perp() * wide * drive::TRACK;
                self.mark(p + side, dark * fade, 0.12);
                self.mark(p - side, dark * fade * 0.8, 0.12);
            }
        }
        self.marks.2 = self.marks.1.clone();
    }
    fn mark(&mut self, p: Vec2, dark: f32, r: f32) {
        let (kx, ky) = (MARKS.0 as f32 / GROUND.2, MARKS.1 as f32 / GROUND.3);
        let (cx, cy) = ((p.x - GROUND.0) * kx, (p.y - GROUND.1) * ky);
        let (y0, y1) = ((cy - r * ky).floor().max(0.) as i32, ((cy + r * ky).ceil() as i32).min(MARKS.1 as i32 - 1));
        for y in y0..=y1 {
            for x in (cx - r * kx).floor() as i32..=(cx + r * kx).ceil() as i32 {
                if x < 0 || x >= MARKS.0 as i32 {
                    continue;
                }
                let d = vec2((x as f32 + 0.5 - cx) / kx, (y as f32 + 0.5 - cy) / ky).length() / r;
                let m = &mut self.marks.1[(y * MARKS.0 as i32 + x) as usize];
                let want = (dark * (1.25 - d).clamp(0., 1.) * 255.) as u8;
                *m = (*m).max(want);
            }
        }
        if y1 >= y0 {
            let d = &mut self.marks.3;
            *d = (d.0.min(y0 as u32), d.1.max(y1 as u32 + 1));
        }
    }
    /// New marks wear off: sand blows over them. A strip of the road at a time.
    fn wear_off(&mut self) {
        const STRIPS: u32 = 32;
        let (h, n) = (MARKS.1 / STRIPS, self.fades % STRIPS);
        self.fades += 1;
        let at = (n * h * MARKS.0) as usize..((n + 1) * h * MARKS.0) as usize;
        let (now, old) = (&mut self.marks.1[at.clone()], &self.marks.2[at]);
        let mut any = false;
        for (m, o) in now.iter_mut().zip(old) {
            if *m > *o {
                *m -= (1 + (*m - *o) / 40).min(*m - *o);
                any = true;
            }
        }
        if any {
            let d = &mut self.marks.3;
            *d = (d.0.min(n * h), d.1.max((n + 1) * h));
        }
    }
    pub fn keys(&mut self, k: Keys) {
        self.keys = k;
        if k.any() {
            self.hands_off = 0.;
        }
    }
    /// The first pictures are rough: it takes a few to get sharp, also while nothing moves.
    pub fn settling(&self) -> bool {
        self.pictures < 24
    }
    pub fn driven(&self) -> bool {
        self.hands_off < 6. || self.over.is_some() || self.black > 0.
    }
    /// `on`: how much the song is playing. `landed`: a beat did just now.
    pub fn step(&mut self, dt: f32, sho: &Show, landed: bool, on: f32) {
        self.knobs = sho.knobs;
        let f = |k: f32| 1. - (-dt * k).exp();
        let s = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) };
        self.hands_off += dt;
        // the sun goes down in a few seconds, or comes up
        let want = self.dark as u8 as f32;
        self.night = if self.pictures == 0 { want } else { self.night + (want - self.night).clamp(-dt / 5., dt / 5.) };
        let mine = self.driven();
        let going = if mine { 1. } else { on };
        let want = s(0.30, 0.78, sho.energy * on);
        self.wild += (want - self.wild) * f(if want > self.wild { 5. } else { 1.2 });
        self.flash = sho.flash;
        if landed {
            self.beat = 1.;
        }
        self.beat *= (-dt * 6.5).exp();
        self.punch += (self.beat * (0.25 + 0.75 * self.wild) - self.punch) * f(if self.beat > self.punch { 34. } else { 10. });
        // the hazard lights go with the beat
        self.blink += (if sho.phase < 0.5 { 1. } else { 0. } * self.wild.max(mine as u8 as f32 * 0.5) - self.blink) * f(30.);
        // cut like these films are: quick on the beat, slow until the next. Less of it with somebody at the wheel
        // (it takes its time to get slow, and is quick to go on)
        let p = sho.phase.rem_euclid(1.);
        let ramp = 1. + (0.42 - 0.80 * s(0.22, 0.96, p) * (1. - s(0.96, 1., p))) * self.wild * if mine { 0.08 } else { 1. };
        self.pace += (ramp - self.pace) * f(if ramp > self.pace { 22. } else { 9. });
        self.go_over(dt, sho, mine);
        // on its way over time nearly stops, and it goes on faster once the worst is seen
        let slow = self.over.map(|o| 0.16 + 0.26 * s(2.2, 5.5, o));
        let t = dt * if let Some(k) = slow { k } else { going * self.pace.clamp(0.35, 2.) * if mine { 1.10 } else { 1. } };
        self.time += dt * (0.2 + 0.8 * going);
        if t > 1e-5 {
            if mine {
                let k = if self.over.is_some() { Keys::default() } else { self.keys };
                self.car.drive(k, t);
            } else if self.over.is_some() {
                self.car.drive(Keys::default(), t);
            } else {
                let mut show = std::mem::take(&mut self.show);
                show.drive(&mut self.car, landed, self.wild, t);
                self.show = show;
            }
            self.exhaust(landed, mine, t);
            self.tyres(t);
            self.air(t);
        }
        self.brake += ((mine && self.keys.down) as u8 as f32 - self.brake) * f(20.);
        self.hand(dt);
        self.due -= dt;
    }
    /// The truck went over: the colour goes, and after a while the film goes black and starts again.
    fn go_over(&mut self, dt: f32, sho: &Show, mine: bool) {
        self.since += dt;
        // by itself it only ever does that on a drop, and not on every one
        let drop = sho.since_drop < 0.10 && sho.power > 0.7;
        if drop && !self.dropped && !mine && self.wild > 0.6 && self.since > 75. && self.car.v.length() > 8. && self.car.angle().abs() > 0.40 && self.dice() < 0.5 {
            self.car.flip();
        }
        self.dropped = drop;
        if self.car.tumble.is_some() && self.over.is_none() {
            self.over = Some(0.);
        }
        if let Some(o) = &mut self.over {
            *o += dt;
            let o = *o;
            self.grey += (1. - self.grey) * (1. - (-dt * 12.).exp());
            self.black = s01((o - OVER) / 0.9);
            if o > OVER + 1.25 {
                self.again();
            }
        } else {
            self.grey *= (-dt * 1.6).exp();
            self.black = (self.black - dt / 1.1).max(0.);
        }
    }
    /// A new take: the road swept, the truck where it starts.
    fn again(&mut self) {
        self.car = Car::default();
        self.show = Default::default();
        self.puffs.clear();
        self.marks.1.copy_from_slice(&self.marks.2);
        self.marks.3 = (0, MARKS.1);
        self.seen.clear();
        let at = self.car.at;
        (self.cam, self.cam_v) = (vec3(at.x.atan2(at.y), (0.95 - EYE).atan2(at.length()), 0.), Vec3::ZERO);
        (self.over, self.grey, self.black, self.since, self.pace, self.pictures) = (None, 0., 1., 0., 1., 0);
    }
    /// How black the film is.
    pub fn black(&self) -> f32 {
        self.black
    }
    /// Tuff, tuff: when the foot comes off, now and then with the foot down, and with the beat when it drives by itself.
    /// No fire, but the dust behind it gets out of the way.
    fn exhaust(&mut self, landed: bool, mine: bool, t: f32) {
        let gas = mine && self.keys.up;
        let (left, wait, rest) = &mut self.bangs;
        *wait -= t;
        *rest -= t;
        let fast = self.car.v.length();
        let off = !gas && self.gas && fast > 6.;
        self.gas = gas;
        let want = if self.car.tumble.is_some() { 0 } else if off { 3 } else if mine && gas && *rest < -1.6 && fast > 9. { 2 } else if !mine && landed && *rest < -0.9 && self.wild > 0.35 { 2 } else { 0 };
        if want > 0 && *rest < 0. {
            (*left, *wait, *rest) = (want, 0., 0.75);
        }
        if *left == 0 || *wait > 0. {
            return;
        }
        *left -= 1;
        let more = 0.085 + 0.055 * self.dice();
        self.bangs.1 = more;
        let c = self.car.clone();
        let (h, l) = (c.nose(), c.nose().perp());
        let pipe = c.at - h * 2.45 - l * 0.55;
        let from = vec3(pipe.x, pipe.y, 0.34);
        // what hangs there already is blown aside
        for p in &mut self.puffs {
            let d = p.at - from;
            let away = d.length().max(0.3);
            if away < 4.5 {
                let k = (1. - away / 4.5).powi(2);
                let back = vec3(-h.x, -h.y, 0.10);
                p.v += (d / away * 0.7 + back) * 11. * k;
                p.size += 0.35 * k;
                p.thick *= 1. - 0.35 * k;
            }
        }
        // and what lay on the road goes up in a ring
        for _ in 0..7 {
            let (a, b, e, seed) = (self.dice(), self.dice(), self.dice(), self.dice());
            let side = (a - 0.5) * 1.5;
            let v = -h * (5.0 + 6.5 * b) + l * side * 5.0 + c.v * 0.35;
            self.puff(Puff { at: from + vec3(-h.x, -h.y, -0.5) * 0.3 * e, v: vec3(v.x, v.y, 0.5 + 1.5 * e), size: 0.16 + 0.12 * e, thick: 0.34, sand: 0.55 + 0.35 * b, seed, age: 0., life: 1.1 + 0.8 * a });
        }
        self.punch = self.punch.max(0.35);
        self.car.kick(0.55);
    }
    fn puff(&mut self, p: Puff) {
        if self.puffs.len() >= PUFFS {
            let old = (0..self.puffs.len()).max_by(|&a, &b| (self.puffs[a].age / self.puffs[a].life).total_cmp(&(self.puffs[b].age / self.puffs[b].life))).unwrap();
            self.puffs.swap_remove(old);
        }
        self.puffs.push(p);
    }
    /// Marks on the road, smoke and sand from the tyres.
    fn tyres(&mut self, t: f32) {
        let c = self.car.clone();
        for i in 0..4 {
            let p = c.wheel(i);
            let rub = if i < 2 { (c.angle().sin() * c.v.length() * 0.35).abs() } else { c.rub };
            let dark = s01((rub - 2.2) / 9.) * if i < 2 { 0.10 } else { 0.36 };
            if dark > 0.03 && c.tumble.is_none() {
                let n = ((c.v.length() * t / 0.05).ceil() as i32).clamp(1, 12);
                for k in 0..n {
                    self.mark(p - c.v * t * k as f32 / n as f32, dark, 0.125);
                }
            }
        }
        // it comes down on its side, its roof: sand everywhere, and the one who films ducks
        if let Some(b) = c.tumble.filter(|b| b.hit > 1.2) {
            let hard = s01((b.hit - 1.2) / 6.);
            self.punch = self.punch.max(0.4 + 0.6 * hard);
            self.owe += (30. + 260. * hard) * t;
            while self.owe > 1. {
                self.owe -= 1.;
                let (x, y, e, seed) = (self.dice() - 0.5, self.dice() - 0.5, self.dice(), self.dice());
                let p = c.at + c.nose() * x * 4.6 + c.nose().perp() * y * 2.2;
                let v = c.v * (0.25 + 0.4 * e) + vec2(x, y) * (3. + 6. * hard);
                self.puff(Puff { at: vec3(p.x, p.y, 0.15), v: vec3(v.x, v.y, 0.8 + 2.6 * hard * e), size: 0.30 + 0.35 * e, thick: 0.26 + 0.24 * hard, sand: 0.75, seed, age: 0., life: 2.0 + 2.2 * e });
            }
            return;
        }
        self.owe += c.rub.min(11.) * 4.6 * t;
        while self.owe > 1. {
            self.owe -= 1.;
            let i = 2 + (self.dice() > 0.5) as usize;
            let p = c.wheel(i) - c.v * t * self.dice();
            let on_sand = (p.y - ROAD.0).abs() > ROAD.1 - 0.2;
            let sand = if on_sand { 1. } else { 0.10 + 0.45 * self.dice() };
            let throw = -c.nose() * (1.2 + 2.2 * self.dice()) + c.v * 0.22 + vec2(self.dice() - 0.5, self.dice() - 0.5) * 1.6;
            let (a, b, e, seed) = (self.dice(), self.dice(), self.dice(), self.dice());
            let hard = s01(c.rub / 10.);
            self.puff(Puff { at: vec3(p.x, p.y, 0.12 + 0.1 * a), v: vec3(throw.x, throw.y, 0.35 + 0.7 * b), size: 0.30 + 0.30 * e, thick: (0.14 + 0.28 * hard) * if on_sand { 1.2 } else { 1. }, sand, seed, age: 0., life: 2.8 + 3.4 * a });
        }
    }
    fn air(&mut self, t: f32) {
        for p in &mut self.puffs {
            p.age += t;
            p.v *= (-t * 1.5).exp();
            p.v += vec3(-0.35, 0.10, 0.10) * t;
            p.at += p.v * t;
            p.at.z = p.at.z.max(0.1);
            p.size += t * (1.35 * (-p.age * 0.8).exp() + 0.24);
        }
        self.puffs.retain(|p| p.age < p.life);
    }
    /// Somebody films it, far away with the zoom in: sees it a moment late, guesses where it's going and guesses wrong,
    /// swings past it and comes back.
    fn hand(&mut self, dt: f32) {
        let at = self.car.at;
        let far = at.length().max(6.);
        let spot = vec2(at.x.atan2(at.y), (0.95 + self.car.tumble.map_or(0., |t| t.up * 0.6) - EYE).atan2(far));
        self.seen.push_back((self.clock, spot));
        self.clock += dt;
        const LATE: f32 = 0.25;
        while self.seen.len() > 2 && self.seen[1].0 <= self.clock - LATE {
            self.seen.pop_front();
        }
        let (a, b) = (self.seen[0], self.seen[(self.seen.len() - 1).min(4)]);
        let v = if b.0 > a.0 { (b.1 - a.1) / (b.0 - a.0) } else { Vec2::ZERO };
        let see = a.1;
        // half the picture, across and up
        let half = vec2(self.zoom * self.aspect, self.zoom);
        self.mind -= dt;
        if self.mind < 0. {
            self.mind = 0.35 + 0.75 * self.dice();
            let (a, b, c) = (self.dice(), self.dice() - 0.5, self.dice() - 0.5);
            // a steadier hand when the car goes by itself
            self.guess = if self.driven() { (0.35 + 1.00 * a, vec2(b * 0.52, c * 0.24 + 0.08)) } else { (0.70 + 0.45 * a, vec2(b * 0.34, c * 0.16 + 0.08)) };
        }
        let aim = see + v * LATE * self.guess.0 + self.guess.1 * half;
        let n = (dt * 120.).ceil().max(1.);
        for _ in 0..n as i32 {
            let h = dt / n;
            let (now, going) = (self.cam.truncate(), self.cam_v.truncate());
            let e = aim - now;
            // nearly out of the picture: hurry
            let lost = ((e / half).abs() - 0.55).max(Vec2::ZERO);
            let k = vec2(25., 21.) * (1. + 3.5 * lost);
            let pull = k * e + vec2(5.2, 5.0) * (v * self.guess.0 - going);
            let tilt = -self.cam.z * 14. - self.cam_v.z * 5.;
            self.cam_v += vec3(pull.x, pull.y, tilt) * h;
            self.cam += self.cam_v * h;
        }
        // how big it should be, and the thumb on the button
        let want = (5.3 / far / 0.43 / 2. / self.aspect).clamp(0.044, 0.15);
        let off = (want / self.zoom).ln();
        if off.abs() > 0.24 {
            self.zooming = off.signum();
        } else if off * self.zooming < 0.04 {
            self.zooming = 0.;
        }
        self.zoom *= (self.zooming * dt * 0.70).exp();
        let lost = self.zooming.abs() * 0.22 + s01((self.cam_v.length() / self.zoom - 3.0) / 5.) * 0.45;
        let f = 1. - (-dt * if lost > self.focus { 5. } else { 1.8 }).exp();
        self.focus += (lost - self.focus) * f;
    }
    fn held(&self) -> Vec3 {
        // hands shake: slowly from side to side, and a quick tremble that shows more when zoomed in
        let t = self.time;
        let n = |a: f32, b: f32| (t * a + b).sin() * 0.6 + (t * a * 1.73 + b * 2.1).sin() * 0.3 + (t * a * 2.91 + b * 0.7).sin() * 0.16;
        // all of it as part of the picture: that's what a long zoom does
        let z = self.zoom;
        let hit = self.punch * self.wild * 0.05;
        let z = z * if self.driven() { 1. } else { 0.7 };
        self.cam + vec3(z * (n(1.7, 0.) * 0.055 + n(9.3, 4.) * 0.016 + n(31., 1.) * hit), z * (n(1.3, 2.) * 0.05 + n(8.1, 1.) * 0.017 + n(27., 3.) * hit), n(0.9, 5.) * 0.022 + self.cam_v.x * 0.05)
    }
    /// For the shader that puts it on the screen: road and gait.
    pub fn numbers(&self, drop: f32) -> [[f32; 4]; 2] {
        let k = self.punch * self.wild;
        let t = self.time;
        [
            [1. + 0.16 * k + 0.10 * drop * self.wild, (t * 61.).sin() * 0.012 * k, (t * 53.).cos() * 0.010 * k, (t * 2.3).sin() * 0.030 * k],
            [0.30 * self.flash * self.wild, 0.006 * k, (0.35 + 0.65 * k) * self.wild * (1. - self.grey), self.grey],
        ]
    }
    fn size(&mut self, g: &Gpu, aspect: f32) {
        let pw = ((LINES as f32 * aspect / 16.).round() as u32 * 16).clamp(320, 1280);
        self.aspect = pw as f32 / LINES as f32;
        if self.sized.as_ref().is_some_and(|s| s.phone.0 == pw) {
            return;
        }
        let (p, w) = ((pw, LINES), (pw * 3 / 2, LINES * 3 / 2));
        let r = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let t = r | wgpu::TextureUsages::TEXTURE_BINDING;
        let d = &g.device;
        let x = |s| tex(d, s, 1, HDR, t);
        self.sized = Some(Sized { phone: p, car_ms: tex(d, w, 4, HDR, r), deep: tex(d, w, 4, DEEP, r), car: x(w), dust: [x(p), x(p)], world: x(w), yuv: x(p), moves: x((pw / 16, LINES / 16)), waves: [x(p), x(p), x(p)], film: [x(p), x(p)] });
        self.pictures = 0;
    }
    /// Films the next picture if it's time for one.
    pub fn film(&mut self, g: &Gpu, aspect: f32) {
        self.size(g, aspect);
        if self.due > 0.004 && self.pictures > 0 {
            return;
        }
        self.due = (self.due + 1. / RATE).max(-1. / RATE);
        let cam = self.held();
        let k = self.knobs;
        let zoom = self.zoom / k[tune::ZOOM];
        let (pw, ph) = self.sized.as_ref().unwrap().phone;
        let first = self.pictures == 0;
        let was = if first { (cam, zoom, self.car.at, self.car.rolled) } else { self.before };
        let dt = 1. / RATE;
        let c = &self.car;
        // where the car's middle was in the last picture and is in this one
        let spot = |cam: Vec3, zoom: f32, at: Vec2| { let k = ph as f32 / (2. * zoom); vec2((at.x.atan2(at.y) - cam.x) * k, -((0.9 - EYE).atan2(at.length()) - cam.y) * k) };
        let went = spot(was.0, was.1, was.2) - spot(cam, zoom, c.at);
        let hurry = (cam - was.0).length() / zoom * 9.;
        let fresh = self.pictures % 96 == 0;
        let u = D {
            cam: [cam.x, cam.y, cam.z, zoom],
            pan: [was.0.x, was.0.y, was.0.z, self.aspect],
            phone: [pw as f32, ph as f32, self.time, self.pictures as f32],
            look: [self.focus + 0.12 * (self.time * 0.7).sin().max(0.), 0.98 + 0.05 * (self.time * 0.43).sin(), (0.170 + 0.130 * hurry.min(1.) + if fresh { 0.05 } else { 0. }) * k[tune::ROUGH], fresh as u8 as f32],
            car: [c.at.x, c.at.y, c.yaw, c.tumble.map_or(c.sit[0], |t| t.up)],
            sit: [c.tumble.map_or(c.sit[1], |t| t.roll), c.tumble.map_or(c.sit[2], |t| t.pitch), c.steer, self.brake],
            roll: [c.rolled[0] % std::f32::consts::TAU, c.rolled[1] % std::f32::consts::TAU, ((c.rolled[0] - was.3[0]) / dt).abs(), ((c.rolled[1] - was.3[1]) / dt).abs()],
            mood: [self.blink, self.wild, self.beat, EYE],
            was: [went.x, went.y, c.tumble.is_some() as u8 as f32, 0.],
            tune: [k[tune::CAR], k[tune::PAINT], s01(self.night), 0.],
        };
        g.queue.write_buffer(&self.uni, 0, bytemuck::bytes_of(&u));
        self.wear_off();
        let (y0, y1) = std::mem::replace(&mut self.marks.3, (MARKS.1, 0));
        if y1 > y0 {
            let to = wgpu::TexelCopyTextureInfo { texture: &self.marks.0, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: y0, z: 0 }, aspect: wgpu::TextureAspect::All };
            g.queue.write_texture(to, &self.marks.1[(y0 * MARKS.0) as usize..(y1 * MARKS.0) as usize], wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(MARKS.0), rows_per_image: Some(y1 - y0) }, wgpu::Extent3d { width: MARKS.0, height: y1 - y0, depth_or_array_layers: 1 });
        }
        // far puffs first; those nearer than the car go in front of it
        let ahead = vec2(cam.x.sin(), cam.x.cos());
        let deep = |p: &Puff| p.at.truncate().dot(ahead);
        self.puffs.sort_by(|a, b| deep(b).total_cmp(&deep(a)));
        let split = self.puffs.iter().position(|p| deep(p) < self.car.at.dot(ahead)).unwrap_or(self.puffs.len()) as u32;
        let list: Vec<[f32; 8]> = self.puffs.iter().map(|p| { let l = p.age / p.life; [p.at.x, p.at.y, p.at.z, p.size, p.thick * k[tune::DUST] * (p.age * 9.).min(1.) * (1. - l) * (1. - l * 0.5) / (0.55 + 0.55 * p.size), p.sand, p.seed, p.age] }).collect();
        if !list.is_empty() {
            g.queue.write_buffer(&self.puff_buf, 0, bytemuck::cast_slice(&list));
        }
        let to = 1 - self.flip;
        let z = self.sized.as_ref().unwrap();
        let mut enc = g.device.create_command_encoder(&Default::default());
        let n = &self.none.1;
        let four = |t: [&wgpu::TextureView; 4]| g.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("drift in"), layout: &self.three, entries: &[(0, t[0]), (1, t[1]), (2, t[2]), (3, t[3])].map(|(i, v)| wgpu::BindGroupEntry { binding: i, resource: wgpu::BindingResource::TextureView(v) }) });
        let lit = four([&self.sun[0].1, n, n, n]);
        for from_sun in [true, false] {
            let mut rp = if from_sun { pass(&mut enc, &self.sun[0].1, None, Some(&self.sun[1].1)) } else { pass(&mut enc, &z.car_ms.1, Some(&z.car.1), Some(&z.deep.1)) };
            rp.set_pipeline(if from_sun { &self.pipes.sun } else { &self.pipes.car });
            rp.set_bind_group(0, &self.shared, &[]);
            if !from_sun {
                rp.set_bind_group(1, &lit, &[]);
            }
            for (i, b) in self.body.iter().enumerate() {
                rp.set_vertex_buffer(0, b.0.slice(..));
                rp.set_index_buffer(b.1.slice(..), wgpu::IndexFormat::Uint32);
                rp.draw_indexed(0..b.2, 0, if i == 0 { 0..1 } else { 1..5 });
            }
        }
        for (i, r) in [0..split, split..list.len() as u32].into_iter().enumerate() {
            let mut rp = pass(&mut enc, &z.dust[i].1, None, None);
            rp.set_pipeline(&self.pipes.dust);
            rp.set_bind_group(0, &self.shared, &[]);
            rp.set_vertex_buffer(0, self.puff_buf.slice(..));
            rp.draw(0..4, r);
        }
        let old = &z.film[self.flip].1;
        for (p, a, b, c, out) in [
            (&self.pipes.world, &z.car.1, &z.dust[0].1, &z.dust[1].1, &z.world.1),
            (&self.pipes.phone, &z.world.1, n, n, &z.yuv.1),
            (&self.pipes.find, &z.yuv.1, old, n, &z.moves.1),
            (&self.pipes.across, &z.yuv.1, old, &z.moves.1, &z.waves[0].1),
            (&self.pipes.down, &z.waves[0].1, old, &z.moves.1, &z.waves[1].1),
            (&self.pipes.up, &z.waves[1].1, old, &z.moves.1, &z.waves[2].1),
            (&self.pipes.back, &z.waves[2].1, old, &z.moves.1, &z.film[to].1),
        ] {
            let bg = four([a, b, c, &self.sun[0].1]);
            let mut rp = pass(&mut enc, out, None, None);
            rp.set_pipeline(p);
            rp.set_bind_group(0, &self.shared, &[]);
            rp.set_bind_group(1, &bg, &[]);
            rp.draw(0..3, 0..1);
        }
        g.queue.submit(Some(enc.finish()));
        self.flip = to;
        self.pictures += 1;
        self.before = (cam, zoom, self.car.at, self.car.rolled);
    }
    /// The last picture, as the others get theirs: one layer of many.
    pub fn view(&self) -> Option<wgpu::TextureView> {
        self.sized.as_ref().map(|s| s.film[self.flip].0.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() }))
    }
}
fn s01(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn tex(d: &wgpu::Device, (w, h): (u32, u32), samples: u32, format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> Tex {
    let t = d.create_texture(&wgpu::TextureDescriptor { label: Some("drift"), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: samples, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] });
    let v = t.create_view(&Default::default());
    (t, v)
}
fn pass<'a>(enc: &'a mut wgpu::CommandEncoder, to: &wgpu::TextureView, flat: Option<&wgpu::TextureView>, deep: Option<&wgpu::TextureView>) -> wgpu::RenderPass<'a> {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("drift"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, resolve_target: flat, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: if flat.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store } } })],
        depth_stencil_attachment: deep.map(|v| wgpu::RenderPassDepthStencilAttachment { view: v, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
        timestamp_writes: None,
        occlusion_query_set: None,
    })
}
#[allow(clippy::too_many_arguments)]
fn pipe(d: &wgpu::Device, m: &wgpu::ShaderModule, vs: &str, fs: &str, groups: &[&wgpu::BindGroupLayout], buffers: &[wgpu::VertexBufferLayout], deep: Option<wgpu::TextureFormat>, samples: u32, blend: bool) -> wgpu::RenderPipeline {
    let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("drift"), bind_group_layouts: groups, push_constant_ranges: &[] });
    d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers },
        fragment: Some(wgpu::FragmentState { module: m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: HDR, blend: blend.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }),
        primitive: wgpu::PrimitiveState { topology: if blend { wgpu::PrimitiveTopology::TriangleStrip } else { wgpu::PrimitiveTopology::TriangleList }, ..Default::default() },
        depth_stencil: deep.map(|format| wgpu::DepthStencilState { format, depth_write_enabled: true, depth_compare: wgpu::CompareFunction::Less, stencil: Default::default(), bias: Default::default() }),
        multisample: wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false },
        multiview: None,
        cache: None,
    })
}
