//! Pictures made of sound. Each scene is a small shader that sees the music's bands and wave, the song's colours and
//! cover, and its own last picture, so light can linger, drift and pile up. Everything is worked out in high range
//! and only squeezed to the screen's at the end.

use crate::gpu::{gpu, Readback};
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;

/// id, what it is
pub const SCENES: [(&str, &str); 14] = [
    ("rave", "in the crowd"),
    ("embers", "a ring of fire"),
    ("glass", "liquid glass"),
    ("peaks", "the song as mountains"),
    ("silk", "folds of cloth"),
    ("tunnel", "down the cover"),
    ("mirror", "kaleidoscope"),
    ("strings", "a harp of light"),
    ("record", "the song's record"),
    ("bokeh", "city lights"),
    ("acid", "loops from the rave"),
    ("rain", "on the window"),
    ("beams", "stage lights"),
    ("floor", "a dance floor"),
];
fn source(name: &str) -> &'static str {
    match name {
        "rave" => RAVE,
        "glass" => include_str!("viz/glass.wgsl"),
        "peaks" => include_str!("viz/peaks.wgsl"),
        "silk" => include_str!("viz/silk.wgsl"),
        "tunnel" => include_str!("viz/tunnel.wgsl"),
        "mirror" => include_str!("viz/mirror.wgsl"),
        "strings" => include_str!("viz/strings.wgsl"),
        "record" => include_str!("viz/record.wgsl"),
        "bokeh" => include_str!("viz/bokeh.wgsl"),
        "acid" => concat!(include_str!("viz/vj.wgsl"), include_str!("viz/acid.wgsl")),
        "rain" => include_str!("viz/rain.wgsl"),
        "beams" => include_str!("viz/beams.wgsl"),
        "floor" => include_str!("viz/floor.wgsl"),
        _ => include_str!("viz/embers.wgsl"),
    }
}

include!("viz/crowd/hops.rs");
const RAVE: &str = concat!(include_str!("viz/vj.wgsl"), include_str!("viz/rave.wgsl"));
pub const COVER: u32 = 512;
const ROWS: u32 = 128;
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U {
    res: [f32; 4],
    now: [f32; 4],
    beat: [f32; 4],
    run: [f32; 4],
    rave: [f32; 4],
    show: [f32; 4],
    cam: [f32; 4],
    /// how far everyone in the crowd moves from one of their pictures to the next
    hops: [[f32; 4]; 56],
    c: [[f32; 4]; 3],
    spec: [f32; 32],
    wave: [f32; 128],
}

struct Views {
    size: (u32, u32),
    /// two that take turns, and the last of the scene before
    hdr: [(wgpu::Texture, wgpu::TextureView); 3],
    /// the spill round bright things: ever smaller pictures, then back up through the second set
    glow: Vec<[(wgpu::Texture, wgpu::TextureView); 2]>,
    out: (wgpu::Texture, wgpu::TextureView),
    rb: Readback,
}

/// What the music sounds like now (see lamp-core's `Heard`).
#[derive(Clone, Debug)]
pub struct Sound {
    pub spec: [f32; 32],
    pub wave: [f32; 128],
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    pub level: f32,
}
impl Sound {
    /// Something to look at when lamp can't hear the song: a slow swell with made-up bands.
    pub fn pretend(t: f32) -> Self {
        let beat = (-(t * 1.9).fract() * 4.).exp();
        let spec = std::array::from_fn(|k| {
            let x = k as f32 / 31.;
            ((0.34 + 0.20 * (t * (0.7 + x) + x * 9.).sin() + 0.14 * (t * 2.3 + x * 23.).sin()) * (1. - 0.45 * x) + 0.35 * beat * (1. - x * 3.).max(0.)).clamp(0., 1.)
        });
        let wave = std::array::from_fn(|k| {
            let x = k as f32 / 127. * std::f32::consts::TAU;
            0.30 * (x * 2. + t).sin() + 0.16 * (x * 5. - t * 1.7).sin() + 0.06 * (x * 13. + t * 3.).sin()
        });
        Self { spec, wave, bass: 0.7 + 0.8 * beat, mid: 1., high: 1., level: 0.5 }
    }
}

/// Follows a song like someone running the lights would: how hard it goes, where the beat is, when it drops.
#[derive(Clone, Debug)]
pub struct Show {
    /// 0 calm .. 1 as hard as this song gets
    pub energy: f32,
    /// where in the beat, 0..1
    pub phase: f32,
    pub bpm: f32,
    pub flash: f32,
    pub dark: f32,
    pub drop: f32,
    /// whole beats since it started
    pub count: f32,
    /// how open the camera is: it closes on a flash and takes a moment to recover
    pub iris: f32,
    /// seconds since the last drop
    pub since_drop: f32,
    /// lamps with a filament go out slowly
    warm: f32,
    lights: f32,
    crowd: f32,
    quick: f32,
    lo: f32,
    hi: f32,
    slow: f32,
    gaps: Vec<f32>,
    since: f32,
    last_flash: f32,
}
impl Default for Show {
    fn default() -> Self {
        Self { energy: 0., phase: 0., bpm: 110., flash: 0., dark: 0., drop: 0., count: 0., iris: 1., since_drop: 99., warm: 0., lights: 0., crowd: 0., quick: 0., lo: 0.25, hi: 0.55, slow: 0., gaps: vec![], since: 9., last_flash: 9. }
    }
}
impl Show {
    pub fn beat(&mut self) {
        let gap = std::mem::replace(&mut self.since, 0.);
        if (0.24..1.6).contains(&gap) {
            // half and double time are the same song
            let mut g = gap;
            while g > 60. / 88. {
                g /= 2.;
            }
            while g < 60. / 176. {
                g *= 2.;
            }
            self.gaps.push(g);
            if self.gaps.len() > 12 {
                self.gaps.remove(0);
            }
            let mut s = self.gaps.clone();
            s.sort_by(f32::total_cmp);
            self.bpm += (60. / s[s.len() / 2] - self.bpm) * 0.35;
        }
        // lean toward the beat that was heard, instead of jumping there
        if self.phase < 0.5 { self.phase *= 0.45 } else { self.phase += (1. - self.phase) * 0.55 }
    }
    /// `level`: how loud, 0..1. `flashes`: false keeps the lights on instead of blacking out and bursting.
    pub fn step(&mut self, dt: f32, level: f32, bass: f32, on: f32, flashes: bool) {
        let f = |k: f32| 1. - (-dt * k).exp();
        self.since += dt;
        self.last_flash += dt;
        self.quick += (level - self.quick) * f(3.);
        // the song's own quiet and loud, forgotten slowly
        if on > 0.5 {
            self.lo += (self.quick - self.lo) * f(if self.quick < self.lo { 1.2 } else { 0.022 });
            self.hi += (self.quick - self.hi) * f(if self.quick > self.hi { 1.6 } else { 0.022 });
        }
        let s = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) };
        let range = self.hi - self.lo;
        let here = s(0.12, 0.88, (self.quick - self.lo) / range.max(0.06));
        let all = s(0.28, 0.62, self.quick);
        // a song that never changes is judged by how loud it is, one that does by itself
        let own = s(0.05, 0.20, range) * 0.65;
        let mut want = (all * (1. - own) + here * own) * on;
        if self.since > 2.5 {
            want = want.min(0.42); // no beat, nothing to jump to
        }
        want = (want + 0.10 * (bass - 1.).clamp(-1., 1.) * want).clamp(0., 1.);
        self.energy += (want - self.energy) * f(if want > self.energy { 3.2 } else { 1.3 });
        self.slow += (self.energy - self.slow) * f(0.35);
        self.since_drop = (self.since_drop + dt * (0.2 + 0.8 * on)).min(99.);
        self.drop *= (-dt * 0.75).exp();
        if self.energy > 0.66 && self.energy - self.slow > 0.30 && self.drop < 0.05 {
            self.drop = 1.;
            self.since_drop = 0.;
        }
        let e = self.energy;
        let p = self.phase + dt * self.bpm / 60. * on;
        let hit = p >= 1.;
        self.phase = p.fract();
        if hit {
            self.count += 1.;
        }
        let hard = if flashes { s(0.58, 0.80, e) } else { 0. };
        // never more than three bursts a second, however fast the song: more can hurt people sensitive to it
        if hit && hard > 0.05 && self.last_flash >= 0.334 {
            self.last_flash = 0.;
        }
        let burst = if self.last_flash < 0.03 { self.last_flash / 0.03 } else { (-(self.last_flash - 0.03) * 7.5).exp() };
        self.flash = burst * hard;
        self.warm = (self.warm * (-dt * 5.).exp()).max(self.flash * self.flash);
        let want = 1.30 / (0.80 + 0.42 * self.energy + 1.7 * self.flash * self.flash + 0.5 * self.warm);
        self.iris += (want - self.iris) * f(if want < self.iris { 9. } else { 2.6 });
        // dark between the bursts, but only for half of the bars, so the lights get their turn
        let bar = ((self.count / 8.) as i32) % 2 == 0;
        self.dark += (hard * (bar as i32 as f32) * 0.95 - self.dark) * f(12.);
        self.lights += dt * (0.10 + 0.90 * on) * (0.35 + 2.5 * e * e * self.bpm / 120.);
        self.crowd += dt * (0.15 + 0.85 * on) * (0.8 + 1.5 * e);
    }
}

pub struct Viz {
    /// the rave may black out and flash
    pub flashes: bool,
    pub sho: Show,
    bgl: wgpu::BindGroupLayout,
    fbgl: wgpu::BindGroupLayout,
    scenes: HashMap<String, wgpu::RenderPipeline>,
    /// the scene asked for, the one being got ready, and those this graphics card can't do
    asked: String,
    making: Option<(String, std::thread::JoinHandle<(wgpu::RenderPipeline, Option<Sheet>)>)>,
    broken: Vec<String>,
    end: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    uni: wgpu::Buffer,
    funi: wgpu::Buffer,
    cover: (wgpu::Texture, wgpu::TextureView),
    /// the people at the show; a single dot until someone needs them
    folk: Sheet,
    mark: Sheet,
    past: (wgpu::Texture, wgpu::TextureView),
    rows: Vec<u8>,
    row_due: f32,
    clamp: wgpu::Sampler,
    mirror: wgpu::Sampler,
    views: Option<Views>,
    flip: usize,
    scene: String,
    fade: f32,
    time: f32,
    run: [f32; 4],
    pulse: f32,
    pulse_to: f32,
    beats: f32,
    beats_to: f32,
    s: Sound,
    want: Sound,
    colours: ([[f32; 3]; 3], [[f32; 3]; 3]),
    on: f32,
}

fn texture(d: &wgpu::Device, w: u32, h: u32, mips: u32, f: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> (wgpu::Texture, wgpu::TextureView) {
    let t = d.create_texture(&wgpu::TextureDescriptor {
        label: Some("visuals"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: f,
        usage,
        view_formats: &[],
    });
    let v = t.create_view(&Default::default());
    (t, v)
}
fn read(b: &[u8]) -> Option<image::DynamicImage> {
    image::load_from_memory(b).ok()
}
/// The crowd's pictures (made by tools/crowd): one layer of people jumping, one of people swaying. Each row is
/// someone, each column a moment. Colour is how light from the stage, the left and the right falls on them.
fn people(g: &crate::gpu::Gpu) -> Option<Sheet> {
    let mut out = vec![];
    for (c, a) in [(&include_bytes!("viz/crowd/jump.jpg")[..], &include_bytes!("viz/crowd/jump-a.jpg")[..]), (&include_bytes!("viz/crowd/calm.jpg")[..], &include_bytes!("viz/crowd/calm-a.jpg")[..])] {
        let (c, a) = (read(c)?.to_rgb8(), read(a)?.to_luma8());
        let px = c.pixels().zip(a.pixels()).flat_map(|(c, a)| { let a = if a[0] < 6 { 0 } else { a[0] }; [c[0].min(a), c[1].min(a), c[2].min(a), a] }).collect();
        out.push((c.width(), c.height(), px));
    }
    Some(sheet(g, out, 6))
}
/// midnite's logo as the distance to its edge, half the picture's height being 1; more inside than out.
fn mark(g: &crate::gpu::Gpu) -> Option<Sheet> {
    let i = read(include_bytes!("viz/logo.png"))?.to_luma16();
    let px: Vec<u16> = i.pixels().map(|p| half_float(p[0] as f32 / 32767.5 - 1.)).collect();
    let t = texture(&g.device, i.width(), i.height(), 1, wgpu::TextureFormat::R16Float, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
    g.queue.write_texture(
        t.0.as_image_copy(),
        bytemuck::cast_slice(&px),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(i.width() * 2), rows_per_image: Some(i.height()) },
        wgpu::Extent3d { width: i.width(), height: i.height(), depth_or_array_layers: 1 },
    );
    Some(t)
}
/// A number between -2 and 2 in the 16 bits a graphics card likes.
fn half_float(v: f32) -> u16 {
    let b = v.to_bits();
    let (sign, e) = (((b >> 16) & 0x8000) as u16, ((b >> 23) & 0xff) as i32 - 112);
    if e <= 0 { sign } else { sign | ((e as u16) << 10) | ((b >> 13) & 0x3ff) as u16 }
}
type Sheet = (wgpu::Texture, wgpu::TextureView);
/// Pictures of one size stacked into one texture, with smaller copies for far away.
fn sheet(g: &crate::gpu::Gpu, layers: Vec<(u32, u32, Vec<u8>)>, mips: u32) -> Sheet {
    let (w, h) = (layers[0].0, layers[0].1);
    let t = g.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sheet"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: layers.len() as u32 },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (z, (_, _, mut px)) in layers.into_iter().enumerate() {
        let (mut w, mut h) = (w, h);
        for mip in 0..mips {
            g.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &t, mip_level: mip, origin: wgpu::Origin3d { x: 0, y: 0, z: z as u32 }, aspect: wgpu::TextureAspect::All },
                &px,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            if mip + 1 < mips {
                px = crate::spine::half(&px, w, h);
                (w, h) = (w / 2, h / 2);
            }
        }
    }
    let v = t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    (t, v)
}
fn pipeline(d: &wgpu::Device, label: &str, wgsl: &str, bgl: &wgpu::BindGroupLayout, f: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let sm = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(wgsl.into()) });
    let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: &[bgl], push_constant_ranges: &[] });
    d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
        fragment: Some(wgpu::FragmentState { module: &sm, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: f, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview: None,
        cache: None,
    })
}
fn lin(c: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| (((c >> s) & 0xff) as f32 / 255.).powf(2.2))
}

impl Viz {
    pub fn new() -> anyhow::Result<Self> {
        let g = gpu()?;
        let d = &g.device;
        let uni_e = |b| wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let tex_e = |b| wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None };
        let smp_e = |b| wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None };
        let arr_e = |b| wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }, count: None };
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("visuals"), entries: &[uni_e(0), tex_e(1), tex_e(2), tex_e(3), smp_e(4), smp_e(5), arr_e(6), tex_e(7)] });
        let fbgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("visuals end"), entries: &[uni_e(0), tex_e(1), tex_e(2), smp_e(3), tex_e(4)] });
        let end = pipeline(d, "visuals end", concat!(include_str!("full.wgsl"), include_str!("viz/final.wgsl")), &fbgl, wgpu::TextureFormat::Bgra8Unorm);
        let down = pipeline(d, "glow down", concat!(include_str!("full.wgsl"), include_str!("viz/down.wgsl")), &fbgl, HDR);
        let up = pipeline(d, "glow up", concat!(include_str!("full.wgsl"), include_str!("viz/up.wgsl")), &fbgl, HDR);
        let buf = |n: usize| d.create_buffer(&wgpu::BufferDescriptor { label: Some("visuals"), size: n as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let sampler = |m| d.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: m, address_mode_v: m, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let use_ = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let c = [lin(0xffb86b), lin(0xff7a5c), lin(0x9b6bff)];
        Ok(Self {
            end,
            down,
            up,
            scenes: HashMap::new(),
            uni: buf(std::mem::size_of::<U>()),
            funi: buf(16),
            cover: texture(d, COVER, COVER, 6, wgpu::TextureFormat::Rgba8Unorm, use_),
            folk: sheet(g, vec![(1, 1, vec![0; 4]); 2], 1),
            mark: mark(g).ok_or_else(|| anyhow::anyhow!("no logo"))?,
            past: texture(d, 32, ROWS, 1, wgpu::TextureFormat::Rgba8Unorm, use_),
            rows: vec![0; (32 * ROWS * 4) as usize],
            row_due: 0.,
            clamp: sampler(wgpu::AddressMode::ClampToEdge),
            mirror: sampler(wgpu::AddressMode::MirrorRepeat),
            bgl,
            fbgl,
            views: None,
            flip: 0,
            scene: String::new(),
            asked: String::new(),
            making: None,
            broken: vec![],
            fade: 1.,
            time: 0.,
            flashes: true,
            sho: Show::default(),
            run: [0.; 4],
            pulse: 0.,
            pulse_to: 0.,
            beats: 0.,
            beats_to: 0.,
            s: Sound { spec: [0.; 32], wave: [0.; 128], bass: 0., mid: 0., high: 0., level: 0. },
            want: Sound { spec: [0.; 32], wave: [0.; 128], bass: 0., mid: 0., high: 0., level: 0. },
            colours: (c, c),
            on: 0.,
        })
    }

    /// Change scene; the old one stays until the new one is ready and then fades into it. Unknown names are ignored.
    pub fn show(&mut self, name: &str) {
        if name == self.asked || !SCENES.iter().any(|s| s.0 == name) {
            return;
        }
        self.asked = name.into();
        self.catch_up(false);
    }
    /// Is there something to draw? Getting a scene ready for the graphics card can take seconds, so that happens on
    /// the side.
    pub fn ready(&mut self) -> bool {
        self.catch_up(false);
        !self.scene.is_empty()
    }
    /// Wait for the scene that was asked for.
    pub fn finish(&mut self) {
        while self.scene != self.asked {
            self.catch_up(true);
        }
    }
    fn catch_up(&mut self, wait: bool) {
        if self.making.as_ref().is_some_and(|m| wait || m.1.is_finished()) {
            let (name, job) = self.making.take().unwrap();
            match job.join() {
                Ok((pipe, folk)) => {
                    self.scenes.insert(name, pipe);
                    if let Some(f) = folk {
                        self.folk = f;
                    }
                }
                Err(_) => {
                    tracing::error!("visual {name} doesn't work on this graphics card");
                    self.broken.push(name);
                }
            }
        }
        if self.broken.contains(&self.asked) {
            self.asked = if !self.scene.is_empty() { self.scene.clone() } else { SCENES.iter().map(|s| s.0).find(|s| !self.broken.iter().any(|b| b == s)).unwrap_or("").into() };
        }
        if self.scene == self.asked {
            return;
        }
        if self.scenes.contains_key(&self.asked) {
            if let (Ok(g), Some(v), false) = (gpu(), &self.views, self.scene.is_empty()) {
                let mut enc = g.device.create_command_encoder(&Default::default());
                enc.copy_texture_to_texture(v.hdr[self.flip].0.as_image_copy(), v.hdr[2].0.as_image_copy(), wgpu::Extent3d { width: v.size.0, height: v.size.1, depth_or_array_layers: 1 });
                g.queue.submit(Some(enc.finish()));
                self.fade = 0.;
            }
            self.scene = self.asked.clone();
        } else if self.making.is_none() {
            let (name, bgl, crowd) = (self.asked.clone(), self.bgl.clone(), self.asked == "rave" && self.folk.0.width() == 1);
            let job = std::thread::spawn(move || {
                let g = gpu().expect("it was there a moment ago");
                let t = std::time::Instant::now();
                let src = [include_str!("full.wgsl"), include_str!("viz/common.wgsl"), source(&name)].concat();
                let pipe = pipeline(&g.device, &name, &src, &bgl, HDR);
                let folk = if crowd { people(g) } else { None };
                tracing::info!("visual {name} ready in {:.1?}", t.elapsed());
                (pipe, folk)
            });
            self.making = Some((self.asked.clone(), job));
        }
    }
    pub fn scene(&self) -> &str {
        &self.scene
    }
    /// RGBA, any size.
    pub fn set_cover(&mut self, rgba: &[u8], w: u32, h: u32) {
        let Ok(g) = gpu() else { return };
        let mut level = crate::spine::resize_rgba(rgba, w, h, COVER, COVER);
        let mut s = COVER;
        for mip in 0..6 {
            g.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.cover.0, mip_level: mip, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &level,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(s * 4), rows_per_image: Some(s) },
                wgpu::Extent3d { width: s, height: s, depth_or_array_layers: 1 },
            );
            level = crate::spine::half(&level, s, s);
            s /= 2;
        }
    }
    pub fn set_colours(&mut self, c: [u32; 3]) {
        self.colours.1 = c.map(|c| {
            // dark colours still have to shine
            let l = lin(c);
            let m = l.iter().cloned().fold(0.02, f32::max);
            l.map(|v| v * (0.80 / m).clamp(1., 4.))
        });
    }
    pub fn hear(&mut self, s: Sound, beat: bool) {
        self.want = s;
        if beat {
            self.pulse_to = 1.;
            self.beats_to += 1.;
            self.sho.beat();
        }
    }

    /// Move on by `dt` seconds. True while something can still be seen moving.
    pub fn step(&mut self, dt: f32, playing: bool) -> bool {
        let dt = dt.clamp(0.001, 0.05);
        let f = |k: f32| 1. - (-dt * k).exp();
        self.on += (playing as u8 as f32 - self.on) * f(2.2);
        self.time += dt;
        self.fade = (self.fade + dt / 0.9).min(1.);
        self.pulse_to *= (-dt * 6.).exp();
        self.pulse += (self.pulse_to - self.pulse) * f(28.);
        self.beats += (self.beats_to - self.beats) * f(9.);
        let on = self.on;
        for k in 0..32 {
            let w = self.want.spec[k] * on;
            let s = &mut self.s.spec[k];
            *s += (w - *s) * f(if w > *s { 34. } else { 9. });
        }
        for k in 0..128 {
            self.s.wave[k] += (self.want.wave[k] * on - self.s.wave[k]) * f(30.);
        }
        let g = |a: &mut f32, b: f32| *a += (b * on - *a) * f(16.);
        g(&mut self.s.bass, self.want.bass);
        g(&mut self.s.mid, self.want.mid);
        g(&mut self.s.high, self.want.high);
        g(&mut self.s.level, self.want.level);
        let s = &self.s;
        let slow = 0.10 + 0.90 * on;
        self.run[0] += dt * slow * (0.55 + 0.75 * s.level + 0.35 * self.pulse);
        self.run[1] += dt * slow * s.bass;
        self.run[2] += dt * slow * s.mid;
        self.run[3] += dt * slow * s.high;
        self.sho.step(dt, self.want.level * on, self.want.bass, on, self.flashes);
        for k in 0..3 {
            for j in 0..3 {
                self.colours.0[k][j] += (self.colours.1[k][j] - self.colours.0[k][j]) * f(2.);
            }
        }
        // a new row of the past, twenty times a second
        self.row_due += dt * on;
        while self.row_due > 0.05 {
            self.row_due -= 0.05;
            self.rows.copy_within(0..(32 * (ROWS as usize - 1) * 4), 32 * 4);
            for k in 0..32 {
                let a = self.s.spec[k.max(1) - 1] + self.s.spec[k] * 2. + self.s.spec[(k + 1).min(31)];
                self.rows[k * 4..k * 4 + 4].copy_from_slice(&[(a * 63.75) as u8; 4]);
            }
        }
        playing || on > 0.01 || self.fade < 1. || self.scene != self.asked
    }

    fn views(&mut self, w: u32, h: u32) -> anyhow::Result<()> {
        if self.views.as_ref().is_some_and(|v| v.size == (w, h)) {
            return Ok(());
        }
        let g = gpu()?;
        let u = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
        let t = || texture(&g.device, w, h, 1, HDR, u);
        let small = |k: u32| texture(&g.device, (w >> k).max(1), (h >> k).max(1), 1, HDR, u);
        let glow = (1..=6).map(|k| [small(k), small(k)]).collect();
        self.views = Some(Views { size: (w, h), hdr: [t(), t(), t()], glow, out: texture(&g.device, w, h, 1, wgpu::TextureFormat::Bgra8Unorm, u), rb: Readback::new(g, w, h) });
        self.fade = 1.;
        Ok(())
    }

    /// One picture, BGRA.
    pub fn draw(&mut self, w: u32, h: u32, dt: f32) -> anyhow::Result<Vec<u8>> {
        let g = gpu()?;
        self.views(w, h)?;
        if self.asked.is_empty() {
            self.asked = SCENES[0].0.into();
        }
        self.catch_up(false);
        if self.scene.is_empty() {
            self.finish();
        }
        let c = self.colours.0.map(|c| [c[0], c[1], c[2], 1.]);
        let s = &self.s;
        let u = U {
            res: [w as f32, h as f32, w as f32 / h as f32, self.time],
            now: [s.bass, s.mid, s.high, s.level],
            beat: [self.pulse.clamp(0., 1.), self.beats, dt.clamp(0.001, 0.05), self.on],
            run: self.run,
            rave: [self.sho.energy, self.sho.phase, self.sho.lights, self.sho.flash],
            show: [self.sho.dark, self.sho.count, self.sho.drop, self.sho.crowd],
            cam: [self.sho.iris, self.sho.since_drop, self.sho.warm, (self.sho.bpm > 165.) as u8 as f32],
            hops: HOPS,
            c,
            spec: s.spec,
            wave: s.wave,
        };
        g.queue.write_buffer(&self.uni, 0, bytemuck::bytes_of(&u));
        g.queue.write_buffer(&self.funi, 0, bytemuck::bytes_of(&[self.fade, w as f32, h as f32, 0f32]));
        g.queue.write_texture(
            self.past.0.as_image_copy(),
            &self.rows,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(32 * 4), rows_per_image: Some(ROWS) },
            wgpu::Extent3d { width: 32, height: ROWS, depth_or_array_layers: 1 },
        );
        let v = self.views.as_ref().unwrap();
        let (from, to) = (self.flip, 1 - self.flip);
        let tv = wgpu::BindingResource::TextureView;
        let bg = g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("visuals"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uni.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: tv(&v.hdr[from].1) },
                wgpu::BindGroupEntry { binding: 2, resource: tv(&self.cover.1) },
                wgpu::BindGroupEntry { binding: 3, resource: tv(&self.past.1) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.clamp) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&self.mirror) },
                wgpu::BindGroupEntry { binding: 6, resource: tv(&self.folk.1) },
                wgpu::BindGroupEntry { binding: 7, resource: tv(&self.mark.1) },
            ],
        });
        let finish = |a: &wgpu::TextureView, glow: &wgpu::TextureView| g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("visuals end"),
            layout: &self.fbgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.funi.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(a) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&v.hdr[2].1) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.clamp) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(glow) },
            ],
        });
        let mut enc = g.device.create_command_encoder(&Default::default());
        let last = v.glow.len() - 1;
        let mut passes = vec![(&self.scenes[&self.scene], bg, &v.hdr[to].1)];
        for k in 0..=last {
            let from = if k == 0 { &v.hdr[to].1 } else { &v.glow[k - 1][0].1 };
            passes.push((&self.down, finish(from, &self.cover.1), &v.glow[k][0].1));
        }
        for k in (0..last).rev() {
            let wider = &v.glow[k + 1][(k + 1 != last) as usize].1;
            passes.push((&self.up, finish(&v.glow[k][0].1, wider), &v.glow[k][1].1));
        }
        passes.push((&self.end, finish(&v.hdr[to].1, &v.glow[0][1].1), &v.out.1));
        for (pipe, bind, view) in &passes {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("visuals"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_pipeline(pipe);
            rp.set_bind_group(0, bind, &[]);
            rp.draw(0..3, 0..1);
        }
        drop(passes);
        v.rb.copy(&mut enc, &v.out.0);
        g.queue.submit(Some(enc.finish()));
        self.flip = to;
        v.rb.read(g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Plays `secs` of a steady beat at one loudness; how many flashes there were.
    fn play(s: &mut Show, secs: f32, bpm: f32, level: f32) -> usize {
        let (dt, mut n, mut was, mut due) = (1. / 60., 0, s.last_flash, 0f32);
        for _ in 0..(secs * 60.) as usize {
            due -= dt;
            if due <= 0. {
                s.beat();
                due += 60. / bpm;
            }
            s.step(dt, level, 1., 1., true);
            n += (s.last_flash < was) as usize;
            was = s.last_flash;
        }
        n
    }
    #[test]
    fn the_lights_follow_the_song() {
        let mut s = Show::default();
        assert_eq!(play(&mut s, 15., 126., 0.30), 0);
        assert!(s.energy < 0.35 && s.dark < 0.05, "{s:?}");
        let calm = s.lights;
        play(&mut s, 3., 126., 0.68);
        assert!(s.drop > 0.05 && s.energy > 0.8, "{s:?}");
        play(&mut s, 12., 126., 0.68);
        assert!((s.bpm - 126.).abs() < 4., "{}", s.bpm);
        assert!(s.lights - calm > calm * 2.);
        play(&mut s, 8., 126., 0.28);
        assert!(s.energy < 0.35, "{s:?}");
    }
    #[test]
    fn never_flashes_more_than_three_times_a_second() {
        for bpm in [90., 128., 150., 174., 200., 240.] {
            let mut s = Show::default();
            play(&mut s, 6., bpm, 0.7);
            let n = play(&mut s, 10., bpm, 0.7);
            assert!((10..=30).contains(&n), "{n} in ten seconds at {bpm}");
        }
    }
}
