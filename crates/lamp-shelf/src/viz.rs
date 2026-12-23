//! Pictures made of sound. Each scene is a small shader that sees the music's bands and wave, the song's colours and
//! cover, and its own last picture, so light can linger, drift and pile up. Everything is worked out in high range
//! and only squeezed to the screen's at the end.

use crate::gpu::{gpu, Readback};
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;

/// id, what it is
pub const SCENES: [(&str, &str); 13] = [
    ("embers", "a ring of fire"),
    ("glass", "liquid glass"),
    ("peaks", "the song as mountains"),
    ("silk", "folds of cloth"),
    ("tunnel", "down the cover"),
    ("mirror", "kaleidoscope"),
    ("strings", "a harp of light"),
    ("record", "the song's record"),
    ("bokeh", "city lights"),
    ("sunset", "a striped sun"),
    ("rain", "on the window"),
    ("beams", "stage lights"),
    ("floor", "a dance floor"),
];
fn source(name: &str) -> &'static str {
    match name {
        "glass" => include_str!("viz/glass.wgsl"),
        "peaks" => include_str!("viz/peaks.wgsl"),
        "silk" => include_str!("viz/silk.wgsl"),
        "tunnel" => include_str!("viz/tunnel.wgsl"),
        "mirror" => include_str!("viz/mirror.wgsl"),
        "strings" => include_str!("viz/strings.wgsl"),
        "record" => include_str!("viz/record.wgsl"),
        "bokeh" => include_str!("viz/bokeh.wgsl"),
        "sunset" => include_str!("viz/sunset.wgsl"),
        "rain" => include_str!("viz/rain.wgsl"),
        "beams" => include_str!("viz/beams.wgsl"),
        "floor" => include_str!("viz/floor.wgsl"),
        _ => include_str!("viz/embers.wgsl"),
    }
}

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
    c: [[f32; 4]; 3],
    spec: [f32; 32],
    wave: [f32; 128],
}

struct Views {
    size: (u32, u32),
    /// two that take turns, and the last of the scene before
    hdr: [(wgpu::Texture, wgpu::TextureView); 3],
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

pub struct Viz {
    bgl: wgpu::BindGroupLayout,
    fbgl: wgpu::BindGroupLayout,
    scenes: HashMap<String, wgpu::RenderPipeline>,
    end: wgpu::RenderPipeline,
    uni: wgpu::Buffer,
    funi: wgpu::Buffer,
    cover: (wgpu::Texture, wgpu::TextureView),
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
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("visuals"), entries: &[uni_e(0), tex_e(1), tex_e(2), tex_e(3), smp_e(4), smp_e(5)] });
        let fbgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("visuals end"), entries: &[uni_e(0), tex_e(1), tex_e(2), smp_e(3)] });
        let end = pipeline(d, "visuals end", concat!(include_str!("full.wgsl"), include_str!("viz/final.wgsl")), &fbgl, wgpu::TextureFormat::Bgra8Unorm);
        let buf = |n: usize| d.create_buffer(&wgpu::BufferDescriptor { label: Some("visuals"), size: n as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let sampler = |m| d.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: m, address_mode_v: m, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let use_ = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let c = [lin(0xffb86b), lin(0xff7a5c), lin(0x9b6bff)];
        Ok(Self {
            end,
            scenes: HashMap::new(),
            uni: buf(std::mem::size_of::<U>()),
            funi: buf(16),
            cover: texture(d, COVER, COVER, 6, wgpu::TextureFormat::Rgba8Unorm, use_),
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
            fade: 1.,
            time: 0.,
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

    /// Change scene; the old one fades into it. Unknown names are ignored.
    pub fn show(&mut self, name: &str) {
        if name == self.scene || !SCENES.iter().any(|s| s.0 == name) {
            return;
        }
        if let (Ok(g), Some(v)) = (gpu(), &self.views) {
            let mut enc = g.device.create_command_encoder(&Default::default());
            enc.copy_texture_to_texture(v.hdr[self.flip].0.as_image_copy(), v.hdr[2].0.as_image_copy(), wgpu::Extent3d { width: v.size.0, height: v.size.1, depth_or_array_layers: 1 });
            g.queue.submit(Some(enc.finish()));
            self.fade = 0.;
        }
        self.scene = name.into();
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
        playing || on > 0.01 || self.fade < 1.
    }

    fn views(&mut self, w: u32, h: u32) -> anyhow::Result<()> {
        if self.views.as_ref().is_some_and(|v| v.size == (w, h)) {
            return Ok(());
        }
        let g = gpu()?;
        let u = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
        let t = || texture(&g.device, w, h, 1, HDR, u);
        self.views = Some(Views { size: (w, h), hdr: [t(), t(), t()], out: texture(&g.device, w, h, 1, wgpu::TextureFormat::Bgra8Unorm, u), rb: Readback::new(g, w, h) });
        self.fade = 1.;
        Ok(())
    }

    /// One picture, BGRA.
    pub fn draw(&mut self, w: u32, h: u32, dt: f32) -> anyhow::Result<Vec<u8>> {
        let g = gpu()?;
        self.views(w, h)?;
        if self.scene.is_empty() {
            self.scene = SCENES[0].0.into();
        }
        if !self.scenes.contains_key(&self.scene) {
            let src = [include_str!("full.wgsl"), include_str!("viz/common.wgsl"), source(&self.scene)].concat();
            self.scenes.insert(self.scene.clone(), pipeline(&g.device, &self.scene, &src, &self.bgl, HDR));
        }
        let c = self.colours.0.map(|c| [c[0], c[1], c[2], 1.]);
        let s = &self.s;
        let u = U {
            res: [w as f32, h as f32, w as f32 / h as f32, self.time],
            now: [s.bass, s.mid, s.high, s.level],
            beat: [self.pulse.clamp(0., 1.), self.beats, dt.clamp(0.001, 0.05), self.on],
            run: self.run,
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
            ],
        });
        let fbg = g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("visuals end"),
            layout: &self.fbgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.funi.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: tv(&v.hdr[to].1) },
                wgpu::BindGroupEntry { binding: 2, resource: tv(&v.hdr[2].1) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.clamp) },
            ],
        });
        let mut enc = g.device.create_command_encoder(&Default::default());
        for (pipe, bind, view) in [(&self.scenes[&self.scene], &bg, &v.hdr[to].1), (&self.end, &fbg, &v.out.1)] {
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
        v.rb.copy(&mut enc, &v.out.0);
        g.queue.submit(Some(enc.finish()));
        self.flip = to;
        v.rb.read(g)
    }
}
