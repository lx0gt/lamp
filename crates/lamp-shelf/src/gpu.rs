//! One graphics device shared by everything lamp draws in 3D (record room, cover flow, pocket player), and a small
//! off-screen "one shader over the whole frame" helper that hands pictures back as BGRA.

use anyhow::{anyhow, Context};
use std::sync::OnceLock;

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub name: String,
    /// Sharper lettering at an angle, where the card can do it.
    pub aniso: u16,
}

/// Opens the best graphics card once; every later call gets the same one.
pub fn gpu() -> anyhow::Result<&'static Gpu> {
    static GPU: OnceLock<Result<Gpu, String>> = OnceLock::new();
    GPU.get_or_init(|| open().map_err(|e| format!("{e:#}"))).as_ref().map_err(|e| anyhow!("{e}"))
}

fn open() -> anyhow::Result<Gpu> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: wgpu::Backends::PRIMARY, ..Default::default() });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
    }))
    .map_err(|e| anyhow!("no graphics adapter: {e}"))?;
    let name = adapter.get_info().name;
    tracing::info!("lamp's 3D runs on {name:?}");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("lamp"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits { max_texture_array_layers: 256, ..wgpu::Limits::downlevel_defaults() }.using_resolution(adapter.limits()),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .context("opening the graphics device")?;
    let aniso = if adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING) { 16 } else { 1 };
    Ok(Gpu { device, queue, name, aniso })
}

/// Copies a finished BGRA texture back to memory.
pub struct Readback {
    buf: wgpu::Buffer,
    w: u32,
    h: u32,
    padded: u32,
}

impl Readback {
    pub fn new(g: &Gpu, w: u32, h: u32) -> Self {
        let padded = (w * 4).div_ceil(256) * 256;
        let buf = g.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (padded * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self { buf, w, h, padded }
    }
    pub fn copy(&self, enc: &mut wgpu::CommandEncoder, tex: &wgpu::Texture) {
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &self.buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.padded), rows_per_image: Some(self.h) } },
            wgpu::Extent3d { width: self.w, height: self.h, depth_or_array_layers: 1 },
        );
    }
    /// Waits for the frame and returns it, width × height × 4 bytes.
    pub fn read(&self, g: &Gpu) -> anyhow::Result<Vec<u8>> {
        let slice = self.buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        g.device.poll(wgpu::PollType::Wait).map_err(|e| anyhow!("{e}"))?;
        rx.recv()??;
        let row = (self.w * 4) as usize;
        let mut out = Vec::with_capacity(row * self.h as usize);
        {
            let data = slice.get_mapped_range();
            for y in 0..self.h as usize {
                let src = y * self.padded as usize;
                out.extend_from_slice(&data[src..src + row]);
            }
        }
        self.buf.unmap();
        Ok(out)
    }
}

/// A full-frame shader with one uniform block and one array of RGBA pictures. Output is straight-alpha BGRA.
pub struct Painter {
    pipe: wgpu::RenderPipeline,
    uni: wgpu::Buffer,
    tex: wgpu::Texture,
    bg: wgpu::BindGroup,
    layer: (u32, u32, u32),
    mips: u32,
    /// one for each size asked for lately: making them takes long enough to be seen as a hitch
    out: Vec<(wgpu::Texture, wgpu::TextureView, Readback)>,
}

impl Painter {
    /// `layer`: width, height and count of the pictures the shader samples.
    pub fn new(label: &str, wgsl: &str, uni_size: u64, layer: (u32, u32, u32)) -> anyhow::Result<Self> {
        let g = gpu()?;
        let d = &g.device;
        let sm = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(wgsl.into()) });
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: &[&bgl], push_constant_ranges: &[] });
        let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState {
                module: &sm,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Bgra8Unorm, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let uni = d.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: uni_size, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mips = layer.0.min(layer.1).ilog2().clamp(1, 5);
        let tex = d.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: layer.0, height: layer.1, depth_or_array_layers: layer.2.max(2) },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let smp = d.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: g.aniso,
            ..Default::default()
        });
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uni.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&smp) },
            ],
        });
        Ok(Self { pipe, uni, tex, bg, layer, mips, out: vec![] })
    }

    /// Replace picture `i` (RGBA, exactly the layer size).
    pub fn set_layer(&self, i: u32, rgba: &[u8]) {
        let Ok(g) = gpu() else { return };
        let (w, h, n) = self.layer;
        if i >= n || rgba.len() != (w * h * 4) as usize {
            return;
        }
        let (mut level, mut lw, mut lh) = (std::borrow::Cow::Borrowed(rgba), w, h);
        for mip in 0..self.mips {
            g.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.tex, mip_level: mip, origin: wgpu::Origin3d { x: 0, y: 0, z: i }, aspect: wgpu::TextureAspect::All },
                &level,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(lw * 4), rows_per_image: Some(lh) },
                wgpu::Extent3d { width: lw, height: lh, depth_or_array_layers: 1 },
            );
            if mip + 1 < self.mips {
                level = std::borrow::Cow::Owned(crate::spine::half(&level, lw, lh));
                (lw, lh) = ((lw / 2).max(1), (lh / 2).max(1));
            }
        }
    }

    /// Keep what picture `from` shows now as picture `to`.
    pub fn copy_layer(&self, from: u32, to: u32) {
        let Ok(g) = gpu() else { return };
        let mut enc = g.device.create_command_encoder(&Default::default());
        let at = |mip, z| wgpu::TexelCopyTextureInfo { texture: &self.tex, mip_level: mip, origin: wgpu::Origin3d { x: 0, y: 0, z }, aspect: wgpu::TextureAspect::All };
        for m in 0..self.mips {
            enc.copy_texture_to_texture(at(m, from), at(m, to), wgpu::Extent3d { width: (self.layer.0 >> m).max(1), height: (self.layer.1 >> m).max(1), depth_or_array_layers: 1 });
        }
        g.queue.submit(Some(enc.finish()));
    }

    pub fn draw(&mut self, uniforms: &[u8], w: u32, h: u32) -> anyhow::Result<Vec<u8>> {
        let g = gpu()?;
        if !self.out.iter().any(|(_, _, r)| (r.w, r.h) == (w, h)) {
            if self.out.len() > 4 {
                self.out.remove(0);
            }
            let t = g.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("painted"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Bgra8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let v = t.create_view(&Default::default());
            self.out.push((t, v, Readback::new(g, w, h)));
        }
        let (tex, view, rb) = self.out.iter().find(|(_, _, r)| (r.w, r.h) == (w, h)).unwrap();
        g.queue.write_buffer(&self.uni, 0, uniforms);
        let mut enc = g.device.create_command_encoder(&Default::default());
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("painted"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_pipeline(&self.pipe);
            rp.set_bind_group(0, &self.bg, &[]);
            rp.draw(0..3, 0..1);
        }
        rb.copy(&mut enc, tex);
        g.queue.submit(Some(enc.finish()));
        rb.read(g)
    }
}
