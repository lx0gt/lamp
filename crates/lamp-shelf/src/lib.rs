//! lamp's record shelf: a native 3D view of the library as vinyl on a Kallax-style cube shelf.
//!
//! Hover a spine and the record slides out a little (lamp plays a snippet); click and it comes off the shelf,
//! turns to face you and the disc slides out of the sleeve; it spins while it plays. Everything is drawn with
//! wgpu off-screen and handed to the app as BGRA frames, so it works inside any UI (lamp's GPUI window).
//! Looks: clean, VHS camcorder, early digicam.

mod scene;
mod spine;

use anyhow::{anyhow, Context};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
pub use scene::{Scene, Spring};
use scene::*;
use wgpu::util::DeviceExt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Look {
    Clean,
    #[default]
    Vhs,
    Digicam,
}

/// One record on the shelf.
#[derive(Clone, Debug)]
pub struct Album {
    pub title: String,
    pub artist: String,
    /// sRGB colour for the spine and card edges
    pub color: [u8; 3],
}

#[derive(Clone, Copy, Debug)]
pub enum Input {
    /// Mouse position in frame pixels.
    Move { x: f32, y: f32 },
    Leave,
    Click { x: f32, y: f32 },
    /// Wheel: positive moves along the shelf to the right.
    Scroll(f32),
    /// Put the held record back.
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The mouse rests on a record (play its snippet), or left it (None).
    Hover(Option<usize>),
    /// A record came off the shelf.
    Opened(usize),
    /// It went back.
    Closed,
}

const ART: u32 = 512;
const SPINE_W: u32 = 1024;
const SPINE_H: u32 = 64;
const SPINE_MIPS: u32 = 7;
const MAX_RECORDS: u32 = 240;
const SHADOW: u32 = 2048;
const MSAA: u32 = 4;
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const OUT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;
const DEPTH_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    pos: [f32; 3],
    nrm: [f32; 3],
    uv: [f32; 2],
    face: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    m: [[f32; 4]; 4],
    scale_mat: [f32; 4],
    params: [f32; 4],
    color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    light_vp: [[f32; 4]; 4],
    eye: [f32; 4],
    key_dir: [f32; 4],
    key_col: [f32; 4],
    fill_dir: [f32; 4],
    fill_col: [f32; 4],
    misc: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostU {
    res: [f32; 4],
    misc: [f32; 4],
    blur: [f32; 4],
}

struct Targets {
    w: u32,
    h: u32,
    scene_ms: wgpu::TextureView,
    scene_v: wgpu::TextureView,
    depth: wgpu::TextureView,
    fg_ms: wgpu::TextureView,
    fg_v: wgpu::TextureView,
    fg_depth: wgpu::TextureView,
    half_a: wgpu::TextureView,
    half_b: wgpu::TextureView,
    out: wgpu::Texture,
    out_v: wgpu::TextureView,
    readback: wgpu::Buffer,
    padded_row: u32,
    blur_h_bg: wgpu::BindGroup,
    blur_v_bg: wgpu::BindGroup,
    post_bg: wgpu::BindGroup,
}

pub struct Shelf {
    device: wgpu::Device,
    queue: wgpu::Queue,
    scene_pipe: wgpu::RenderPipeline,
    fg_pipe: wgpu::RenderPipeline,
    shadow_pipe: wgpu::RenderPipeline,
    blur_pipe: wgpu::RenderPipeline,
    post_pipe: wgpu::RenderPipeline,
    post_bgl: wgpu::BindGroupLayout,
    cube_vb: wgpu::Buffer,
    cube_ib: wgpu::Buffer,
    cube_n: u32,
    disc_vb: wgpu::Buffer,
    disc_ib: wgpu::Buffer,
    disc_n: u32,
    inst: wgpu::Buffer,
    globals: wgpu::Buffer,
    scene_bg: wgpu::BindGroup,
    shadow_bg: wgpu::BindGroup,
    shadow_v: wgpu::TextureView,
    art: wgpu::Texture,
    spines: wgpu::Texture,
    lin: wgpu::Sampler,
    post_u: [wgpu::Buffer; 3],
    t: Targets,
    font: Option<fontdue::Font>,

    pub scene: Scene,
    albums: Vec<Album>,
    look: Look,
    strength: f32,
    mouse: Option<(f32, f32)>,
    hover_since: f32,
    hover_sent: Option<usize>,
    events: Vec<Event>,
    frame: Vec<u8>,
}

impl Shelf {
    /// A shelf rendering `w`×`h` frames. Picks the best GPU it can find (software if there is none).
    pub fn new(w: u32, h: u32) -> anyhow::Result<Self> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: wgpu::Backends::PRIMARY, ..Default::default() });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .map_err(|e| anyhow!("no graphics adapter for the shelf: {e}"))?;
        tracing::info!("shelf renders on {:?}", adapter.get_info().name);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("lamp shelf"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits { max_texture_array_layers: 256, ..wgpu::Limits::downlevel_defaults() }.using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .context("opening the graphics device")?;

        let scene_sm = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("scene"), source: wgpu::ShaderSource::Wgsl(include_str!("scene.wgsl").into()) });
        let post_sm = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("post"), source: wgpu::ShaderSource::Wgsl(include_str!("post.wgsl").into()) });

        // --- bind group layouts ---
        let tex2 = |b, sample: wgpu::TextureSampleType, dim| wgpu::BindGroupLayoutEntry {
            binding: b,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: sample, view_dimension: dim, multisampled: false },
            count: None,
        };
        let uni = |b, vis| wgpu::BindGroupLayoutEntry {
            binding: b,
            visibility: vis,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let scene_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene"),
            entries: &[
                uni(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                tex2(1, wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2),
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison), count: None },
                tex2(3, wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D2Array),
                tex2(4, wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D2Array),
                wgpu::BindGroupLayoutEntry { binding: 5, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let shadow_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("shadow"), entries: &[uni(0, wgpu::ShaderStages::VERTEX)] });
        let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                uni(0, wgpu::ShaderStages::FRAGMENT),
                tex2(1, wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D2),
                tex2(2, wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D2),
                tex2(3, wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D2),
                wgpu::BindGroupLayoutEntry { binding: 4, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });

        // --- pipelines ---
        let vlayout = [
            wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32],
            },
            wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4],
            },
        ];
        let scene_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&scene_bgl], push_constant_ranges: &[] });
        let mk_scene = |label| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&scene_layout),
                vertex: wgpu::VertexState { module: &scene_sm, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &vlayout },
                fragment: Some(wgpu::FragmentState {
                    module: &scene_sm,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: HDR, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH_FMT, depth_write_enabled: true, depth_compare: wgpu::CompareFunction::Less, stencil: Default::default(), bias: Default::default() }),
                multisample: wgpu::MultisampleState { count: MSAA, ..Default::default() },
                multiview: None,
                cache: None,
            })
        };
        let scene_pipe = mk_scene("scene");
        let fg_pipe = mk_scene("held record");
        let shadow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&shadow_bgl], push_constant_ranges: &[] });
        let shadow_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow"),
            layout: Some(&shadow_layout),
            vertex: wgpu::VertexState { module: &scene_sm, entry_point: Some("vs_shadow"), compilation_options: Default::default(), buffers: &vlayout },
            fragment: None,
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FMT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let post_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&post_bgl], push_constant_ranges: &[] });
        let mk_full = |entry, fmt| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&post_layout),
                vertex: wgpu::VertexState { module: &post_sm, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState {
                    module: &post_sm,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let blur_pipe = mk_full("fs_blur", HDR);
        let post_pipe = mk_full("fs_post", OUT);

        // --- meshes ---
        let (cv, ci) = cube_mesh();
        let (dv, di) = disc_mesh(96);
        let cube_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("cube"), contents: bytemuck::cast_slice(&cv), usage: wgpu::BufferUsages::VERTEX });
        let cube_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("cube i"), contents: bytemuck::cast_slice(&ci), usage: wgpu::BufferUsages::INDEX });
        let disc_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("disc"), contents: bytemuck::cast_slice(&dv), usage: wgpu::BufferUsages::VERTEX });
        let disc_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("disc i"), contents: bytemuck::cast_slice(&di), usage: wgpu::BufferUsages::INDEX });
        let inst = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: (std::mem::size_of::<Instance>() * (MAX_RECORDS as usize + 400)) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor { label: Some("globals"), size: std::mem::size_of::<Globals>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });

        // --- textures ---
        let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow"),
            size: wgpu::Extent3d { width: SHADOW, height: SHADOW, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FMT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_v = shadow_tex.create_view(&Default::default());
        let mips = ART.ilog2() + 1;
        let art = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("art"),
            size: wgpu::Extent3d { width: ART, height: ART, depth_or_array_layers: MAX_RECORDS },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let spines = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("spines"),
            size: wgpu::Extent3d { width: SPINE_W, height: SPINE_H, depth_or_array_layers: MAX_RECORDS },
            mip_level_count: SPINE_MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let lin = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: 1,
            ..Default::default()
        });
        let cmp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow cmp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let art_v = art.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let spine_v = spines.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let scene_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene"),
            layout: &scene_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&shadow_v) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&cmp) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&art_v) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&spine_v) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&lin) },
            ],
        });
        let shadow_bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("shadow"), layout: &shadow_bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }] });
        let mk_u = || device.create_buffer(&wgpu::BufferDescriptor { label: Some("post u"), size: std::mem::size_of::<PostU>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let post_u = [mk_u(), mk_u(), mk_u()];
        let t = make_targets(&device, &post_bgl, &post_u, &lin, w.max(16), h.max(16));

        let mut me = Self {
            device,
            queue,
            scene_pipe,
            fg_pipe,
            shadow_pipe,
            blur_pipe,
            post_pipe,
            post_bgl,
            cube_vb,
            cube_ib,
            cube_n: ci.len() as u32,
            disc_vb,
            disc_ib,
            disc_n: di.len() as u32,
            inst,
            globals,
            scene_bg,
            shadow_bg,
            shadow_v,
            art,
            spines,
            lin,
            post_u,
            t,
            font: spine::load_font(),
            scene: Scene::new(0),
            albums: Vec::new(),
            look: Look::Vhs,
            strength: 1.0,
            mouse: None,
            hover_since: 0.,
            hover_sent: None,
            events: Vec::new(),
            frame: Vec::new(),
        };
        me.set_albums(Vec::new());
        Ok(me)
    }

    pub fn size(&self) -> (u32, u32) {
        (self.t.w, self.t.h)
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        let (w, h) = (w.clamp(16, 4096), h.clamp(16, 4096));
        if (w, h) != (self.t.w, self.t.h) {
            self.t = make_targets(&self.device, &self.post_bgl, &self.post_u, &self.lin, w, h);
        }
    }

    pub fn set_look(&mut self, look: Look) {
        self.look = look;
    }
    /// 0..1: how strong the look is.
    pub fn set_strength(&mut self, s: f32) {
        self.strength = s.clamp(0., 1.);
    }
    pub fn set_playing(&mut self, playing: bool) {
        self.scene.playing = playing;
    }
    /// The record lying on the turntable (the one lamp is playing from).
    pub fn set_on_deck(&mut self, i: Option<usize>) {
        self.scene.on_deck = i;
    }

    /// Fill the shelf. Art comes later with [`set_art`](Self::set_art); until then each sleeve shows a printed placeholder.
    pub fn set_albums(&mut self, albums: Vec<Album>) {
        let albums: Vec<Album> = albums.into_iter().take(MAX_RECORDS as usize).collect();
        self.scene = Scene::new(albums.len());
        self.hover_sent = None;
        for (i, a) in albums.iter().enumerate() {
            self.upload_spine(i, a);
            let placeholder = spine::placeholder_cover(a, ART);
            self.upload_art(i, &placeholder);
        }
        self.albums = albums;
    }

    /// Spine and card colour for record `i` (picked from its art once that has loaded).
    pub fn set_color(&mut self, i: usize, color: [u8; 3]) {
        if let Some(a) = self.albums.get_mut(i) {
            a.color = color;
            let a = a.clone();
            self.upload_spine(i, &a);
        }
    }

    fn upload_spine(&mut self, i: usize, a: &Album) {
        let (mut level, mut lw, mut lh) = (spine::render(self.font.as_ref(), a, i, SPINE_W, SPINE_H), SPINE_W, SPINE_H);
        for mip in 0..SPINE_MIPS {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.spines, mip_level: mip, origin: wgpu::Origin3d { x: 0, y: 0, z: i as u32 }, aspect: wgpu::TextureAspect::All },
                &level,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(lw * 4), rows_per_image: Some(lh) },
                wgpu::Extent3d { width: lw, height: lh, depth_or_array_layers: 1 },
            );
            level = spine::half(&level, lw, lh);
            (lw, lh) = (lw / 2, (lh / 2).max(1));
        }
    }

    /// Cover art for record `i`: RGBA8, any size (scaled to 512×512).
    pub fn set_art(&mut self, i: usize, rgba: &[u8], w: u32, h: u32) {
        if i >= self.albums.len() || rgba.len() < (w * h * 4) as usize || w == 0 || h == 0 {
            return;
        }
        let img = spine::resize_rgba(rgba, w, h, ART, ART);
        self.upload_art(i, &img);
    }

    fn upload_art(&mut self, i: usize, img: &[u8]) {
        let mut level = img.to_vec();
        let mut size = ART;
        let mut mip = 0;
        loop {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.art, mip_level: mip, origin: wgpu::Origin3d { x: 0, y: 0, z: i as u32 }, aspect: wgpu::TextureAspect::All },
                &level,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size * 4), rows_per_image: Some(size) },
                wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
            );
            if size == 1 {
                break;
            }
            level = spine::half(&level, size, size);
            size /= 2;
            mip += 1;
        }
    }

    pub fn input(&mut self, inp: Input) {
        let (w, h) = (self.t.w as f32, self.t.h as f32);
        let aspect = w / h;
        match inp {
            Input::Move { x, y } => {
                self.mouse = Some((x, y));
            }
            Input::Leave => self.mouse = None,
            Input::Scroll(d) => {
                if self.scene.opened.is_none() {
                    self.scene.cam_target_x += d * 0.0025;
                }
            }
            Input::Back => self.close(),
            Input::Click { x, y } => {
                let n = self.ndc(x, y);
                match self.scene.opened {
                    Some(_) => {
                        // clicking the held record itself does nothing (its buttons are the app's); elsewhere puts it back
                        if let Some(r) = self.scene.held_rect(aspect) {
                            let inside = n.0 >= r[0] && n.0 <= r[2] && n.1 >= r[1] && n.1 <= r[3];
                            if !inside {
                                self.close();
                            }
                        }
                    }
                    None => {
                        if let Some(i) = self.scene.pick(n, aspect) {
                            self.scene.opened = Some(i);
                            self.scene.hovered = None;
                            self.events.push(Event::Opened(i));
                        }
                    }
                }
            }
        }
    }

    /// Screen (0..1) to scene, through the same lens bend as post.wgsl's `barrel`.
    fn lens(&self, u: f32, v: f32) -> (f32, f32) {
        let k = self.strength * match self.look { Look::Clean => 0., Look::Vhs => 0.16, Look::Digicam => 0.09 };
        let a = self.t.w as f32 / self.t.h as f32;
        let (x, y) = ((u - 0.5) * a, v - 0.5);
        let f = (1. + k * (x * x + y * y)) / (1. + k * 0.25 * (a * a + 1.)) * (1. - 0.10 * k);
        (x * f / a + 0.5, y * f + 0.5)
    }
    /// Scene (0..1) back to screen: the inverse, by a few fixed-point steps.
    fn unlens(&self, u: f32, v: f32) -> (f32, f32) {
        let (mut x, mut y) = (u, v);
        for _ in 0..8 {
            let (lx, ly) = self.lens(x, y);
            (x, y) = (x + u - lx, y + v - ly);
        }
        (x, y)
    }
    /// Mouse pixels to scene ndc.
    fn ndc(&self, x: f32, y: f32) -> (f32, f32) {
        let (u, v) = self.lens(x / self.t.w as f32, y / self.t.h as f32);
        (u * 2. - 1., 1. - v * 2.)
    }

    fn close(&mut self) {
        if self.scene.opened.take().is_some() {
            self.events.push(Event::Closed);
        }
    }

    /// Open record `i` from the app (e.g. the one playing).
    pub fn open(&mut self, i: usize) {
        if i < self.albums.len() {
            self.scene.opened = Some(i);
            self.events.push(Event::Opened(i));
        }
    }
    pub fn opened(&self) -> Option<usize> {
        self.scene.opened
    }
    pub fn hovered(&self) -> Option<usize> {
        self.scene.hovered
    }

    /// The held record's cover on screen, in frame pixels: [left, top, right, bottom].
    pub fn held_rect_px(&self) -> Option<[f32; 4]> {
        let r = self.scene.held_rect(self.t.w as f32 / self.t.h as f32)?;
        if self.scene.records[self.scene.opened?].open.x < 0.95 {
            return None;
        }
        let (w, h) = (self.t.w as f32, self.t.h as f32);
        let (l, t) = self.unlens((r[0] + 1.) / 2., (1. - r[3]) / 2.);
        let (rr, b) = self.unlens((r[2] + 1.) / 2., (1. - r[1]) / 2.);
        Some([l * w, t * h, rr * w, b * h])
    }

    /// Things that happened since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// True while anything is still moving (the app can stop asking for frames when it's all still).
    pub fn animating(&self) -> bool {
        let moving = |s: &scene::Spring, t: f32| (s.x - t).abs() > 1e-3 || s.v.abs() > 1e-3;
        self.scene.playing || self.scene.deck_speed.v.abs() > 1e-3
            || moving(&self.scene.cam_x, self.scene.cam_target_x)
            || self.scene.records.iter().any(|r| r.pull.v.abs() > 1e-3 || r.open.v.abs() > 1e-3 || r.disc_out.v.abs() > 1e-3)
            || self.look != Look::Clean
    }

    /// Step the animation by `dt` seconds and draw a frame: BGRA, width×height×4 bytes, sRGB.
    pub fn render(&mut self, dt: f32) -> anyhow::Result<&[u8]> {
        let (w, h) = (self.t.w, self.t.h);
        let aspect = w as f32 / h as f32;
        // hover follows the mouse, with a short rest before the snippet starts
        let pick = self.mouse.and_then(|(x, y)| self.scene.pick(self.ndc(x, y), aspect));
        if self.scene.opened.is_none() {
            if pick != self.scene.hovered {
                self.scene.hovered = pick;
                self.hover_since = 0.;
            } else {
                self.hover_since += dt;
            }
            let settled = if self.hover_since > 0.28 { self.scene.hovered } else { self.hover_sent.filter(|_| self.scene.hovered.is_some() && self.hover_sent == self.scene.hovered) };
            let want = if self.scene.hovered.is_none() { None } else { settled };
            if want != self.hover_sent && (want.is_some() || self.scene.hovered.is_none()) {
                self.hover_sent = want;
                self.events.push(Event::Hover(want));
            }
        } else if self.hover_sent.is_some() {
            self.hover_sent = None;
            self.events.push(Event::Hover(None));
        }
        let (mx, my) = self.mouse.map(|(x, y)| (x / w as f32 * 2. - 1., 1. - y / h as f32 * 2.)).unwrap_or((0., 0.));
        let held = self.scene.opened.is_some();
        self.scene.parallax.0.step(if held { mx * 0.3 } else { mx }, 3.0, dt.min(0.05));
        self.scene.parallax.1.step(if held { my * 0.3 } else { my }, 3.0, dt.min(0.05));
        self.scene.step(dt);

        let cam = self.scene.camera(aspect);
        // key light: a warm lamp up and to the left; fill: cool daylight from the right
        let key_dir = Vec3::new(-0.42, 0.78, 0.62).normalize();
        let focus = Vec3::new(cam.target.x, scene::unit_height() * 0.5, -0.2);
        let lv = Mat4::look_at_rh(focus + key_dir * 4.0, focus, Vec3::Y);
        let half_w = scene::unit_width() * 0.75 + 0.4;
        let lp = Mat4::orthographic_rh(-half_w, half_w, -1.4, 1.4, 0.5, 8.0);
        let gl = Globals {
            view_proj: (cam.proj * cam.view).to_cols_array_2d(),
            light_vp: (lp * lv).to_cols_array_2d(),
            eye: [cam.eye.x, cam.eye.y, cam.eye.z, 1.],
            key_dir: [key_dir.x, key_dir.y, key_dir.z, self.scene.units as f32],
            key_col: [5.6, 4.25, 2.95, 0.],
            fill_dir: [0.85, 0.35, 0.55, 0.],
            fill_col: [0.40, 0.50, 0.68, 0.],
            misc: [self.scene.time, 0.0, DEPTH, cam.target.x],
        };
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&gl));

        // ---- instances: room, shelf boards, records; the held record (and disc) last, drawn on top ----
        let mut inst: Vec<Instance> = Vec::with_capacity(self.scene.records.len() + 64);
        let push = |inst: &mut Vec<Instance>, m: Mat4, scale: Vec3, mat: f32, params: [f32; 4], color: [f32; 4]| {
            inst.push(Instance { m: m.to_cols_array_2d(), scale_mat: [scale.x, scale.y, scale.z, mat], params, color });
        };
        let cx = cam.target.x;
        push(&mut inst, Mat4::from_translation(Vec3::new(cx, 2.0, -DEPTH - 0.03)), Vec3::new(8.0, 2.2, 0.02), 0., [0.; 4], [0.; 4]);
        push(&mut inst, Mat4::from_translation(Vec3::new(cx, -0.02, 0.5)), Vec3::new(8.0, 0.02, 3.5), 1., [0.; 4], [0.; 4]);
        let board = |inst: &mut Vec<Instance>, c: Vec3, half: Vec3, axis: f32| push(inst, Mat4::from_translation(c), half, 2., [0., 0., axis, 0.], [0.; 4]);
        let (uw, uh) = (scene::unit_width(), scene::unit_height());
        let dz = -DEPTH / 2.;
        for u in 0..self.scene.units {
            let x0 = u as f32 * (uw + UNIT_GAP) - uw / 2.;
            let y0 = PLINTH;
            board(&mut inst, Vec3::new(x0 + BOARD / 2., y0 + uh / 2., dz), Vec3::new(BOARD / 2., uh / 2., DEPTH / 2.), 1.);
            board(&mut inst, Vec3::new(x0 + uw - BOARD / 2., y0 + uh / 2., dz), Vec3::new(BOARD / 2., uh / 2., DEPTH / 2.), 1.);
            board(&mut inst, Vec3::new(x0 + uw / 2., y0 + BOARD / 2., dz), Vec3::new(uw / 2. - BOARD, BOARD / 2., DEPTH / 2.), 0.);
            board(&mut inst, Vec3::new(x0 + uw / 2., y0 + uh - BOARD / 2., dz), Vec3::new(uw / 2. - BOARD, BOARD / 2., DEPTH / 2.), 0.);
            for c in 1..COLS {
                let x = x0 + BOARD + c as f32 * (CUBE + SHELF_IN) - SHELF_IN / 2.;
                board(&mut inst, Vec3::new(x, y0 + uh / 2., dz), Vec3::new(SHELF_IN / 2., uh / 2. - BOARD, DEPTH / 2. - 0.001), 1.);
            }
            for r in 1..ROWS {
                let y = y0 + BOARD + r as f32 * (CUBE + SHELF_IN) - SHELF_IN / 2.;
                board(&mut inst, Vec3::new(x0 + uw / 2., y, dz), Vec3::new(uw / 2. - BOARD, SHELF_IN / 2., DEPTH / 2. - 0.001), 0.);
            }
        }
        // ---- on top: a turntable between two speakers ----
        let satin = |inst: &mut Vec<Instance>, m: Mat4, half: Vec3, rough: f32, metal: f32, c: [f32; 3]| push(inst, m, half, 5., [rough, metal, 0., 0.], [c[0], c[1], c[2], 1.]);
        let at = |x: f32, y: f32, z: f32| Mat4::from_translation(Vec3::new(x, uh + y, z));
        const INK: [f32; 3] = [0.018, 0.018, 0.020];
        const SILVER: [f32; 3] = [0.62, 0.61, 0.59];
        satin(&mut inst, at(0.0, 0.034, dz), Vec3::new(0.215, 0.024, 0.170), 0.34, 0.0, INK);
        for (x, z) in [(-0.18, -0.06), (0.18, -0.06), (-0.18, -0.33), (0.18, -0.33)] {
            satin(&mut inst, at(x, 0.005, z), Vec3::new(0.020, 0.006, 0.020), 0.6, 0.0, [0.01; 3]);
        }
        // tonearm: rests at the side, swings over the record while it plays
        let swing = 0.10 + 0.34 * self.scene.deck_speed.x.clamp(0., 1.);
        let pivot = at(0.168, 0.086, dz - 0.105) * Mat4::from_rotation_y(-swing);
        satin(&mut inst, pivot * Mat4::from_translation(Vec3::new(0., 0., 0.105)), Vec3::new(0.0032, 0.0032, 0.125), 0.25, 1.0, SILVER);
        satin(&mut inst, pivot * Mat4::from_translation(Vec3::new(0., -0.005, 0.232)), Vec3::new(0.008, 0.006, 0.014), 0.35, 0.0, INK);
        satin(&mut inst, pivot * Mat4::from_translation(Vec3::new(0., 0., -0.035)), Vec3::new(0.013, 0.013, 0.016), 0.3, 1.0, SILVER);
        for sx in [-0.50f32, 0.50] {
            satin(&mut inst, at(sx, 0.150, dz), Vec3::new(0.092, 0.150, 0.125), 0.5, 0.0, [0.030, 0.028, 0.027]);
        }
        let room_n = inst.len() as u32;
        let sleeve_half = Vec3::new(SLEEVE_T / 2., SLEEVE / 2., SLEEVE / 2.);
        let col = |a: &Album| {
            let l = |c: u8| (c as f32 / 255.).powf(2.2);
            [l(a.color[0]), l(a.color[1]), l(a.color[2]), 1.]
        };
        let opened = self.scene.opened;
        // records in your hand, or on their way back, are drawn on the sharp layer in front
        let held: Vec<usize> = (0..self.scene.records.len()).filter(|&i| Some(i) == opened || self.scene.records[i].open.x > 0.05).collect();
        for i in 0..self.scene.records.len() {
            if held.contains(&i) {
                continue;
            }
            let (m, _) = self.scene.record_mats(i, &cam);
            push(&mut inst, m, sleeve_half, 3., [i as f32, i as f32, 0., self.scene.records[i].jitter], col(&self.albums[i]));
        }
        let shelf_n = inst.len() as u32;
        satin(&mut inst, at(-0.035, 0.066, dz), Vec3::new(0.156, 0.008, 0.156), 0.22, 1.0, SILVER);
        satin(&mut inst, at(0.168, 0.068, dz - 0.105), Vec3::new(0.026, 0.012, 0.026), 0.28, 1.0, SILVER);
        let deck = at(-0.035, 0.0765, dz) * Mat4::from_rotation_y(-self.scene.deck_spin);
        match self.scene.on_deck.filter(|i| Some(*i) != opened && *i < self.albums.len()) {
            Some(i) => push(&mut inst, deck, Vec3::new(DISC_R, 0.0012, DISC_R), 4., [i as f32, 0., 0., 0.], [0.; 4]),
            None => satin(&mut inst, deck, Vec3::new(DISC_R, 0.0018, DISC_R), 0.95, 0.0, [0.02; 3]),
        }
        satin(&mut inst, at(-0.035, 0.080, dz), Vec3::new(0.0035, 0.007, 0.0035), 0.2, 1.0, SILVER);
        for sx in [-0.50f32, 0.50] {
            let face = |y: f32, z: f32| at(sx, y, dz + 0.125 + z) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
            satin(&mut inst, face(0.105, 0.001), Vec3::new(0.070, 0.004, 0.070), 0.45, 0.0, [0.012; 3]);
            satin(&mut inst, face(0.105, 0.003), Vec3::new(0.060, 0.004, 0.060), 0.7, 0.0, [0.075, 0.072, 0.068]);
            satin(&mut inst, face(0.105, 0.006), Vec3::new(0.021, 0.004, 0.021), 0.3, 0.0, [0.02; 3]);
            satin(&mut inst, face(0.232, 0.001), Vec3::new(0.034, 0.004, 0.034), 0.45, 0.0, [0.012; 3]);
            satin(&mut inst, face(0.232, 0.004), Vec3::new(0.013, 0.004, 0.013), 0.25, 1.0, SILVER);
        }
        let discs_n = inst.len() as u32;
        for &i in &held {
            let (m, _) = self.scene.record_mats(i, &cam);
            push(&mut inst, m, sleeve_half, 3., [i as f32, i as f32, 0., self.scene.records[i].jitter], col(&self.albums[i]));
        }
        let held_n = inst.len() as u32;
        for &i in &held {
            if self.scene.records[i].disc_out.x > 0.002 {
                let (_, d) = self.scene.record_mats(i, &cam);
                push(&mut inst, d, Vec3::new(DISC_R, 0.0009, DISC_R), 4., [i as f32, 0., 0., 0.], [0.; 4]);
            }
        }
        let held_discs_n = inst.len() as u32;
        self.queue.write_buffer(&self.inst, 0, bytemuck::cast_slice(&inst));
        let open_amt = opened.map(|i| self.scene.records[i].open.x).unwrap_or(0.).max(
            self.scene.records.iter().map(|r| r.open.x).fold(0., f32::max),
        );

        let pu = |blur: [f32; 4]| PostU {
            res: [w as f32, h as f32, 1. / w as f32, 1. / h as f32],
            misc: [self.scene.time, open_amt, match self.look { Look::Clean => 0., Look::Vhs => 1., Look::Digicam => 2. }, self.strength],
            blur,
        };
        let (hw, hh) = ((w / 2).max(1) as f32, (h / 2).max(1) as f32);
        self.queue.write_buffer(&self.post_u[0], 0, bytemuck::bytes_of(&pu([1. / hw * 1.0, 0., 0., 0.])));
        self.queue.write_buffer(&self.post_u[1], 0, bytemuck::bytes_of(&pu([0., 1. / hh * 1.0, 0., 0.])));
        self.queue.write_buffer(&self.post_u[2], 0, bytemuck::bytes_of(&pu([0.; 4])));

        let mut enc = self.device.create_command_encoder(&Default::default());
        // 1. shadows
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.shadow_v, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_pipeline(&self.shadow_pipe);
            rp.set_bind_group(0, &self.shadow_bg, &[]);
            rp.set_vertex_buffer(0, self.cube_vb.slice(..));
            rp.set_vertex_buffer(1, self.inst.slice(..));
            rp.set_index_buffer(self.cube_ib.slice(..), wgpu::IndexFormat::Uint32);
            rp.draw_indexed(0..self.cube_n, 0, 2..shelf_n); // everything but the wall and floor casts
            rp.set_vertex_buffer(0, self.disc_vb.slice(..));
            rp.set_index_buffer(self.disc_ib.slice(..), wgpu::IndexFormat::Uint32);
            rp.draw_indexed(0..self.disc_n, 0, shelf_n..discs_n);
        }
        // 2. the room
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("room"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.t.scene_ms,
                    resolve_target: Some(&self.t.scene_v),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.02, g: 0.018, b: 0.016, a: 1. }), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.t.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_pipeline(&self.scene_pipe);
            rp.set_bind_group(0, &self.scene_bg, &[]);
            rp.set_vertex_buffer(0, self.cube_vb.slice(..));
            rp.set_vertex_buffer(1, self.inst.slice(..));
            rp.set_index_buffer(self.cube_ib.slice(..), wgpu::IndexFormat::Uint32);
            rp.draw_indexed(0..self.cube_n, 0, 0..shelf_n);
            let _ = room_n;
            rp.set_vertex_buffer(0, self.disc_vb.slice(..));
            rp.set_index_buffer(self.disc_ib.slice(..), wgpu::IndexFormat::Uint32);
            rp.draw_indexed(0..self.disc_n, 0, shelf_n..discs_n);
        }
        // 3. the held record, on its own layer so the room can blur behind it
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("held"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.t.fg_ms,
                    resolve_target: Some(&self.t.fg_v),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.t.fg_depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            if !held.is_empty() {
                rp.set_pipeline(&self.fg_pipe);
                rp.set_bind_group(0, &self.scene_bg, &[]);
                rp.set_vertex_buffer(0, self.cube_vb.slice(..));
                rp.set_vertex_buffer(1, self.inst.slice(..));
                rp.set_index_buffer(self.cube_ib.slice(..), wgpu::IndexFormat::Uint32);
                rp.draw_indexed(0..self.cube_n, 0, discs_n..held_n);
                if held_discs_n > held_n {
                    rp.set_vertex_buffer(0, self.disc_vb.slice(..));
                    rp.set_index_buffer(self.disc_ib.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..self.disc_n, 0, held_n..held_discs_n);
                }
            }
        }
        // 4. blur the room (behind a held record, and for glow)
        let full = |enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, bg: &wgpu::BindGroup, pipe: &wgpu::RenderPipeline| {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("full"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_pipeline(pipe);
            rp.set_bind_group(0, bg, &[]);
            rp.draw(0..3, 0..1);
        };
        full(&mut enc, &self.t.half_a, &self.t.blur_h_bg, &self.blur_pipe);
        full(&mut enc, &self.t.half_b, &self.t.blur_v_bg, &self.blur_pipe);
        // 5. the look
        full(&mut enc, &self.t.out_v, &self.t.post_bg, &self.post_pipe);
        // 6. read back
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &self.t.out, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &self.t.readback, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.t.padded_row), rows_per_image: Some(h) } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit(Some(enc.finish()));
        let slice = self.t.readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(wgpu::PollType::Wait).map_err(|e| anyhow!("{e}"))?;
        rx.recv()??;
        {
            let data = slice.get_mapped_range();
            let row = (w * 4) as usize;
            self.frame.resize(row * h as usize, 0);
            for y in 0..h as usize {
                let src = y * self.t.padded_row as usize;
                self.frame[y * row..(y + 1) * row].copy_from_slice(&data[src..src + row]);
            }
        }
        self.t.readback.unmap();
        Ok(&self.frame)
    }

    pub fn album(&self, i: usize) -> Option<&Album> {
        self.albums.get(i)
    }
}

fn make_targets(device: &wgpu::Device, post_bgl: &wgpu::BindGroupLayout, post_u: &[wgpu::Buffer; 3], lin: &wgpu::Sampler, w: u32, h: u32) -> Targets {
    let tex = |label, w, h, fmt, samples, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format: fmt,
            usage,
            view_formats: &[],
        })
    };
    let ra = wgpu::TextureUsages::RENDER_ATTACHMENT;
    let rt = ra | wgpu::TextureUsages::TEXTURE_BINDING;
    let scene_ms = tex("scene ms", w, h, HDR, MSAA, ra).create_view(&Default::default());
    let scene = tex("scene", w, h, HDR, 1, rt);
    let scene_v = scene.create_view(&Default::default());
    let depth = tex("depth", w, h, DEPTH_FMT, MSAA, ra).create_view(&Default::default());
    let fg_ms = tex("fg ms", w, h, HDR, MSAA, ra).create_view(&Default::default());
    let fg_v = tex("fg", w, h, HDR, 1, rt).create_view(&Default::default());
    let fg_depth = tex("fg depth", w, h, DEPTH_FMT, MSAA, ra).create_view(&Default::default());
    let (hw, hh) = ((w / 2).max(1), (h / 2).max(1));
    let half_a = tex("half a", hw, hh, HDR, 1, rt).create_view(&Default::default());
    let half_b = tex("half b", hw, hh, HDR, 1, rt).create_view(&Default::default());
    let out = tex("out", w, h, OUT, 1, ra | wgpu::TextureUsages::COPY_SRC);
    let out_v = out.create_view(&Default::default());
    let padded_row = (w * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor { label: Some("readback"), size: (padded_row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let bg = |u: &wgpu::Buffer, a: &wgpu::TextureView, b: &wgpu::TextureView, c: &wgpu::TextureView| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post"),
            layout: post_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: u.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(a) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(b) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(c) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(lin) },
            ],
        })
    };
    let blur_h_bg = bg(&post_u[0], &scene_v, &fg_v, &fg_v);
    let blur_v_bg = bg(&post_u[1], &half_a, &fg_v, &fg_v);
    let post_bg = bg(&post_u[2], &scene_v, &half_b, &fg_v);
    Targets { w, h, scene_ms, scene_v, depth, fg_ms, fg_v, fg_depth, half_a, half_b, out, out_v, readback, padded_row, blur_h_bg, blur_v_bg, post_bg }
}

/// A unit cube (-1..1) with per-face UVs. Faces: 0 +X, 1 -X, 2 +Y, 3 -Y, 4 +Z, 5 -Z.
fn cube_mesh() -> (Vec<Vertex>, Vec<u32>) {
    let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([1., 0., 0.], [0., 0., -1.], [0., 1., 0.]),
        ([-1., 0., 0.], [0., 0., 1.], [0., 1., 0.]),
        ([0., 1., 0.], [1., 0., 0.], [0., 0., -1.]),
        ([0., -1., 0.], [1., 0., 0.], [0., 0., 1.]),
        ([0., 0., 1.], [1., 0., 0.], [0., 1., 0.]),
        ([0., 0., -1.], [-1., 0., 0.], [0., 1., 0.]),
    ];
    let mut v = Vec::new();
    let mut idx = Vec::new();
    for (f, (n, u, w)) in faces.iter().enumerate() {
        let (n, u, w) = (Vec3::from(*n), Vec3::from(*u), Vec3::from(*w));
        let base = v.len() as u32;
        for (a, b) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            let p = n + u * a + w * b;
            v.push(Vertex { pos: p.into(), nrm: n.into(), uv: [(a + 1.) / 2., 1. - (b + 1.) / 2.], face: f as f32 });
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    (v, idx)
}

/// A unit disc: radius 1, y from -1 to 1. Caps are faces 2 (top) / 3 (bottom), the rim is face 4.
fn disc_mesh(seg: u32) -> (Vec<Vertex>, Vec<u32>) {
    let mut v = Vec::new();
    let mut idx = Vec::new();
    for (face, y) in [(2u32, 1f32), (3, -1.)] {
        let c = v.len() as u32;
        v.push(Vertex { pos: [0., y, 0.], nrm: [0., y, 0.], uv: [0.5, 0.5], face: face as f32 });
        for s in 0..=seg {
            let a = s as f32 / seg as f32 * std::f32::consts::TAU;
            v.push(Vertex { pos: [a.cos(), y, a.sin()], nrm: [0., y, 0.], uv: [0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()], face: face as f32 });
        }
        for s in 0..seg {
            idx.extend_from_slice(&[c, c + 1 + s, c + 2 + s]);
        }
    }
    let base = v.len() as u32;
    for s in 0..=seg {
        let a = s as f32 / seg as f32 * std::f32::consts::TAU;
        for y in [-1f32, 1.] {
            v.push(Vertex { pos: [a.cos(), y, a.sin()], nrm: [a.cos(), 0., a.sin()], uv: [s as f32 / seg as f32, y], face: 4. });
        }
    }
    for s in 0..seg {
        let i = base + s * 2;
        idx.extend_from_slice(&[i, i + 1, i + 3, i, i + 3, i + 2]);
    }
    (v, idx)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lens_round_trip() {
        let Ok(mut s) = Shelf::new(640, 360) else { return }; // no graphics at all on this machine
        for look in [Look::Clean, Look::Vhs, Look::Digicam] {
            s.set_look(look);
            for (u, v) in [(0.1, 0.2), (0.5, 0.5), (0.93, 0.88)] {
                let (a, b) = s.lens(u, v);
                let (x, y) = s.unlens(a, b);
                assert!((x - u).abs() < 1e-3 && (y - v).abs() < 1e-3, "{look:?} {u},{v} -> {x},{y}");
            }
        }
    }
}
