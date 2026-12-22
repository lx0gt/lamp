//! lamp's record shelf: a native 3D view of the library as vinyl on a Kallax-style cube shelf.
//!
//! Hover a spine and the record slides out a little (lamp plays a snippet); click and it comes off the shelf,
//! turns to face you and the disc slides out of the sleeve; it spins while it plays. Everything is drawn with
//! wgpu off-screen and handed to the app as BGRA frames, so it works inside any UI (lamp's GPUI window).
//! Looks: clean, VHS camcorder, early digicam.

pub mod canvas;
pub mod flow;
pub mod gpu;
pub mod pocket;
mod scene;
mod spine;

use anyhow::anyhow;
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
    /// Somebody poked the egg.
    Egg(u32),
}

const ART: u32 = 512;
const SPINE_W: u32 = 1024;
const SPINE_H: u32 = 64;
const SPINE_MIPS: u32 = 7;
const MAX_RECORDS: u32 = 240;
/// one more picture: the neon sign on the wall
const SIGN: u32 = MAX_RECORDS;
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
    lamp_pos: [f32; 4],
    lamp_col: [f32; 4],
    sign_pos: [f32; 4],
    sign_col: [f32; 4],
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
    wide_a: wgpu::TextureView,
    wide_b: wgpu::TextureView,
    wide_h_bg: wgpu::BindGroup,
    wide_v_bg: wgpu::BindGroup,
    blur_h_bg: wgpu::BindGroup,
    blur_v_bg: wgpu::BindGroup,
    post_bg: wgpu::BindGroup,
}

pub struct Shelf {
    g: &'static gpu::Gpu,
    scene_pipe: wgpu::RenderPipeline,
    fg_pipe: wgpu::RenderPipeline,
    shadow_pipe: wgpu::RenderPipeline,
    blur_pipe: wgpu::RenderPipeline,
    post_pipe: wgpu::RenderPipeline,
    post_bgl: wgpu::BindGroupLayout,
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    /// index range and base vertex of each mesh
    meshes: [(std::ops::Range<u32>, i32); 5],
    inst: wgpu::Buffer,
    globals: wgpu::Buffer,
    scene_bg: wgpu::BindGroup,
    shadow_bg: wgpu::BindGroup,
    shadow_v: wgpu::TextureView,
    art: wgpu::Texture,
    spines: wgpu::Texture,
    lin: wgpu::Sampler,
    post_u: [wgpu::Buffer; 5],
    t: Targets,

    pub scene: Scene,
    albums: Vec<Album>,
    look: Look,
    strength: f32,
    mouse: Option<(f32, f32)>,
    hover_since: f32,
    hover_sent: Option<usize>,
    events: Vec<Event>,
    frame: Vec<u8>,
    /// the song's colour, 0..1 linear, and the beat
    accent: ([f32; 3], [f32; 3]),
    beat: f32,
    lamp_on: Spring,
    egg: (Spring, u32),
}

impl Shelf {
    /// A shelf rendering `w`×`h` frames. Picks the best GPU it can find (software if there is none).
    pub fn new(w: u32, h: u32) -> anyhow::Result<Self> {
        let g = gpu::gpu()?;
        let device = &g.device;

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
                tex2(5, wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D2),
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
        let mk_scene = |label, entry| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&scene_layout),
                vertex: wgpu::VertexState { module: &scene_sm, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &vlayout },
                fragment: Some(wgpu::FragmentState {
                    module: &scene_sm,
                    entry_point: Some(entry),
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
        let scene_pipe = mk_scene("scene", "fs");
        let fg_pipe = mk_scene("held record", "fs_held");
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
        let (mut verts, mut idx) = (Vec::new(), Vec::new());
        let meshes = [cube_mesh(), disc_mesh(96), lathe(72, &SHADE), lathe(64, &ball(1.0, 28)), lathe(64, &ball(0.78, 32))].map(|(v, i)| {
            let r = (idx.len() as u32..(idx.len() + i.len()) as u32, verts.len() as i32);
            verts.extend(v);
            idx.extend(i);
            r
        });
        let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("meshes"), contents: bytemuck::cast_slice(&verts), usage: wgpu::BufferUsages::VERTEX });
        let ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("mesh indices"), contents: bytemuck::cast_slice(&idx), usage: wgpu::BufferUsages::INDEX });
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
            size: wgpu::Extent3d { width: ART, height: ART, depth_or_array_layers: MAX_RECORDS + 1 },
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
            anisotropy_clamp: g.aniso,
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
        let post_u = [mk_u(), mk_u(), mk_u(), mk_u(), mk_u()];
        let t = make_targets(device, &post_bgl, &post_u, &lin, w.max(16), h.max(16));

        let mut me = Self {
            g,
            scene_pipe,
            fg_pipe,
            shadow_pipe,
            blur_pipe,
            post_pipe,
            post_bgl,
            vb,
            ib,
            meshes,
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
            scene: Scene::new(0),
            albums: Vec::new(),
            look: Look::Vhs,
            strength: 1.0,
            mouse: None,
            hover_since: 0.,
            hover_sent: None,
            events: Vec::new(),
            frame: Vec::new(),
            accent: ([1.0, 0.45, 0.14], [1.0, 0.45, 0.14]),
            beat: 0.,
            lamp_on: Spring::default(),
            egg: Default::default(),
        };
        me.upload_art(SIGN as usize, &spine::sign(ART));
        me.set_albums(Vec::new());
        Ok(me)
    }

    pub fn size(&self) -> (u32, u32) {
        (self.t.w, self.t.h)
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        let (w, h) = (w.clamp(16, 4096), h.clamp(16, 4096));
        if (w, h) != (self.t.w, self.t.h) {
            self.t = make_targets(&self.g.device, &self.post_bgl, &self.post_u, &self.lin, w, h);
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
    /// The song's colour (sRGB): the lamp and the sign glow in it.
    pub fn set_accent(&mut self, c: u32) {
        let f = |s: u32| (((c >> s) & 0xff) as f32 / 255.).powf(2.2);
        self.accent.1 = [f(16), f(8), f(0)];
    }
    /// 0..1, straight from the music.
    pub fn set_beat(&mut self, b: f32) {
        self.beat = b.clamp(0., 1.);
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
        let (mut level, mut lw, mut lh) = (spine::render(a, i, SPINE_W, SPINE_H), SPINE_W, SPINE_H);
        for mip in 0..SPINE_MIPS {
            self.g.queue.write_texture(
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
            self.g.queue.write_texture(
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
                        if self.scene.on_egg(n, aspect) {
                            self.egg.0.v += 9.;
                            self.egg.1 += 1;
                            self.events.push(Event::Egg(self.egg.1));
                        } else if let Some(i) = self.scene.pick(n, aspect) {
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
        let f = (1. + k * (x * x + y * y)) / (1. + k * 0.215 * (a * a + 1.));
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
            || moving(&self.lamp_on, if self.scene.playing { 1. } else { 0.42 }) || moving(&self.egg.0, 0.)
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
        self.lamp_on.step(if self.scene.playing { 1. } else { 0.42 }, 3.2, dt.min(0.05));
        for k in 0..3 {
            self.accent.0[k] += (self.accent.1[k] - self.accent.0[k]) * (1. - (-dt * 2.4).exp());
        }
        // the egg wobbles on its round end when poked
        {
            let e = &mut self.egg.0;
            for _ in 0..4 {
                let h = dt.min(0.05) / 4.;
                e.v += (-e.x * 190. - e.v * 3.2) * h;
                e.x += e.v * h;
            }
        }
        // soft daylight-from-the-next-room key, from the upper left behind you; the lamp and the sign do the rest
        let key_dir = Vec3::new(-0.46, 0.62, 0.86).normalize();
        let focus = Vec3::new(cam.target.x, scene::unit_height() * 0.6, -0.2);
        let lv = Mat4::look_at_rh(focus + key_dir * 4.0, focus, Vec3::Y);
        let half_w = scene::unit_width() * 0.72 + 0.4;
        let lp = Mat4::orthographic_rh(-half_w, half_w, -1.25, 1.25, 0.5, 8.0);
        let ac = self.accent.0;
        let on = self.lamp_on.x * (1. + 0.10 * self.beat);
        // lamplight: always warm, leaning toward the song's colour
        let lamp = [0.55 * 1.00 + 0.45 * ac[0], 0.55 * 0.55 + 0.45 * ac[1], 0.55 * 0.24 + 0.45 * ac[2]];
        let sign_on = (0.10 + 0.90 * ((self.lamp_on.x - 0.42) / 0.58).clamp(0., 1.)) * (1. + 0.45 * self.beat);
        let (uw, uh) = (scene::unit_width(), scene::unit_height());
        let dz = -DEPTH / 2.;
        let lamp_at = Vec3::new(-uw / 2. + LAMP_X, uh + 0.315, dz);
        let gl = Globals {
            view_proj: (cam.proj * cam.view).to_cols_array_2d(),
            light_vp: (lp * lv).to_cols_array_2d(),
            eye: [cam.eye.x, cam.eye.y, cam.eye.z, 1.],
            key_dir: [key_dir.x, key_dir.y, key_dir.z, self.scene.units as f32],
            key_col: [1.55, 1.30, 1.12, 0.],
            fill_dir: [0.80, 0.42, 0.60, 0.],
            fill_col: [0.20, 0.27, 0.46, 0.],
            misc: [self.scene.time, self.beat, DEPTH, cam.target.x],
            lamp_pos: [lamp_at.x, lamp_at.y, lamp_at.z, on],
            lamp_col: [lamp[0], lamp[1], lamp[2], 0.],
            sign_pos: [SIGN_X, uh + SIGN_Y, -DEPTH - 0.01, SIGN_SIZE],
            sign_col: [ac[0], ac[1], ac[2], sign_on],
        };
        self.g.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&gl));

        // ---- everything in the room, sorted into layers: backdrop, shadow casters, and what's in your hand ----
        let mut items: Vec<(Layer, Mesh, Instance)> = Vec::with_capacity(self.scene.records.len() + 96);
        let mut put = |layer: Layer, mesh: Mesh, m: Mat4, scale: Vec3, mat: f32, params: [f32; 4], color: [f32; 4]| {
            items.push((layer, mesh, Instance { m: m.to_cols_array_2d(), scale_mat: [scale.x, scale.y, scale.z, mat], params, color }));
        };
        use Layer::*;
        use Mesh::*;
        let cx = cam.target.x;
        put(Back, Cube, Mat4::from_translation(Vec3::new(cx, 2.0, -DEPTH - 0.03)), Vec3::new(8.0, 2.2, 0.02), 0., [0.; 4], [0.; 4]);
        put(Back, Cube, Mat4::from_translation(Vec3::new(cx, -0.02, 0.5)), Vec3::new(8.0, 0.02, 3.5), 1., [0.; 4], [0.; 4]);
        const BEVEL: f32 = 0.0022;
        {
            let mut board = |c: Vec3, half: Vec3, axis: f32| put(Room, Cube, Mat4::from_translation(c), half, 2., [0., 0., axis, BEVEL], [0.; 4]);
            for u in 0..self.scene.units {
                let x0 = u as f32 * (uw + UNIT_GAP) - uw / 2.;
                let y0 = PLINTH;
                board(Vec3::new(x0 + BOARD / 2., y0 + uh / 2., dz), Vec3::new(BOARD / 2., uh / 2., DEPTH / 2.), 1.);
                board(Vec3::new(x0 + uw - BOARD / 2., y0 + uh / 2., dz), Vec3::new(BOARD / 2., uh / 2., DEPTH / 2.), 1.);
                board(Vec3::new(x0 + uw / 2., y0 + BOARD / 2., dz), Vec3::new(uw / 2. - BOARD, BOARD / 2., DEPTH / 2.), 0.);
                board(Vec3::new(x0 + uw / 2., y0 + uh - BOARD / 2., dz), Vec3::new(uw / 2. - BOARD, BOARD / 2., DEPTH / 2.), 0.);
                // a wooden back panel, so an empty cube is a warm shadow and not a black hole
                board(Vec3::new(x0 + uw / 2., y0 + uh / 2., -DEPTH + 0.006), Vec3::new(uw / 2. - BOARD, uh / 2. - BOARD, 0.004), 0.);
                for c in 1..COLS {
                    let x = x0 + BOARD + c as f32 * (CUBE + SHELF_IN) - SHELF_IN / 2.;
                    board(Vec3::new(x, y0 + uh / 2., dz), Vec3::new(SHELF_IN / 2., uh / 2. - BOARD, DEPTH / 2. - 0.002), 1.);
                }
                for r in 1..ROWS {
                    let y = y0 + BOARD + r as f32 * (CUBE + SHELF_IN) - SHELF_IN / 2.;
                    board(Vec3::new(x0 + uw / 2., y, dz), Vec3::new(uw / 2. - BOARD, SHELF_IN / 2., DEPTH / 2. - 0.002), 0.);
                }
            }
        }
        let at = |x: f32, y: f32, z: f32| Mat4::from_translation(Vec3::new(x, uh + y, z));
        const INK: [f32; 3] = [0.020, 0.019, 0.023];
        const SILVER: [f32; 3] = [0.62, 0.61, 0.59];
        const BRASS: [f32; 3] = [0.58, 0.38, 0.16];
        macro_rules! satin {
            ($mesh:expr, $m:expr, $half:expr, $rough:expr, $metal:expr, $c:expr, $bevel:expr) => {
                put(Room, $mesh, $m, $half, 5., [$rough, $metal, 0., $bevel], [$c[0], $c[1], $c[2], 1.])
            };
        }
        // the lamp itself: a turned brass foot, a stem, and a linen shade with lamp's squiggle on it
        let lx = -uw / 2. + LAMP_X;
        satin!(Disc, at(lx, 0.007, dz), Vec3::new(0.066, 0.007, 0.066), 0.30, 1.0, BRASS, 0.);
        satin!(Ball, at(lx, 0.014, dz), Vec3::new(0.030, 0.020, 0.030), 0.26, 1.0, BRASS, 0.);
        satin!(Disc, at(lx, 0.120, dz), Vec3::new(0.0055, 0.110, 0.0055), 0.24, 1.0, BRASS, 0.);
        satin!(Disc, at(lx + 0.050, 0.175, dz + 0.04), Vec3::new(0.0010, 0.040, 0.0010), 0.3, 1.0, BRASS, 0.);
        satin!(Ball, at(lx + 0.050, 0.132, dz + 0.04), Vec3::new(0.0050, 0.0062, 0.0050), 0.25, 1.0, BRASS, 0.);
        put(Room, Shade, at(lx, 0.315, dz), Vec3::new(0.125, 0.098, 0.125), 6., [0.; 4], [0.; 4]);
        // turntable
        let tx = DECK_X;
        satin!(Cube, at(tx, 0.034, dz), Vec3::new(0.215, 0.024, 0.170), 0.22, 0.0, INK, 0.006);
        for (x, z) in [(-0.18, -0.06), (0.18, -0.06), (-0.18, -0.33), (0.18, -0.33)] {
            satin!(Disc, at(tx + x, 0.005, z), Vec3::new(0.018, 0.006, 0.018), 0.5, 1.0, [0.30, 0.29, 0.28], 0.);
        }
        satin!(Disc, at(tx - 0.035, 0.066, dz), Vec3::new(0.156, 0.008, 0.156), 0.22, 1.0, SILVER, 0.);
        satin!(Disc, at(tx + 0.168, 0.068, dz - 0.105), Vec3::new(0.026, 0.012, 0.026), 0.28, 1.0, SILVER, 0.);
        satin!(Disc, at(tx + 0.165, 0.060, dz + 0.125), Vec3::new(0.013, 0.005, 0.013), 0.25, 1.0, SILVER, 0.);
        let opened = self.scene.opened;
        let deck = at(tx - 0.035, 0.0765, dz) * Mat4::from_rotation_y(-self.scene.deck_spin);
        let on_deck = self.scene.on_deck.filter(|i| *i < self.albums.len());
        match on_deck.filter(|i| Some(*i) != opened) {
            Some(i) => put(Room, Disc, deck, Vec3::new(DISC_R, 0.0012, DISC_R), 4., [i as f32, 0., 0., 0.], [0.; 4]),
            None => satin!(Disc, deck, Vec3::new(DISC_R, 0.0018, DISC_R), 0.95, 0.0, [0.02; 3], 0.),
        }
        satin!(Disc, at(tx - 0.035, 0.080, dz), Vec3::new(0.0035, 0.007, 0.0035), 0.2, 1.0, SILVER, 0.);
        // tonearm: rests at the side, swings over the record while it plays
        let swing = 0.10 + 0.34 * self.scene.deck_speed.x.clamp(0., 1.);
        let pivot = at(tx + 0.168, 0.086, dz - 0.105) * Mat4::from_rotation_y(-swing);
        let arm = |x: f32, y: f32, z: f32| pivot * Mat4::from_translation(Vec3::new(x, y, z));
        satin!(Disc, arm(0., 0., 0.105) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2), Vec3::new(0.0034, 0.125, 0.0034), 0.2, 1.0, SILVER, 0.);
        satin!(Cube, arm(0., -0.005, 0.232), Vec3::new(0.008, 0.006, 0.014), 0.3, 0.0, INK, 0.002);
        satin!(Disc, arm(0., 0., -0.035) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2), Vec3::new(0.013, 0.016, 0.013), 0.3, 1.0, SILVER, 0.);
        // speakers: the cones breathe with the bass
        let thump = 0.0032 * self.beat;
        for sx in [SPEAKER_L, SPEAKER_R] {
            satin!(Cube, at(sx, 0.140, dz), Vec3::new(0.086, 0.140, 0.115), 0.45, 0.0, [0.115, 0.058, 0.031], 0.005);
            satin!(Cube, at(sx, 0.140, dz + 0.1155), Vec3::new(0.080, 0.134, 0.002), 0.6, 0.0, [0.022, 0.021, 0.024], 0.002);
            let face = |y: f32, z: f32| at(sx, y, dz + 0.117 + z) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
            satin!(Disc, face(0.100, 0.001), Vec3::new(0.066, 0.004, 0.066), 0.35, 1.0, [0.16, 0.16, 0.17], 0.);
            satin!(Disc, face(0.100, 0.003 + thump * 0.6), Vec3::new(0.059, 0.004, 0.059), 0.55, 0.0, [0.030, 0.029, 0.031], 0.);
            satin!(Disc, face(0.100, 0.004 + thump), Vec3::new(0.047, 0.004, 0.047), 0.75, 0.0, [0.21, 0.185, 0.15], 0.);
            satin!(Ball, face(0.100, 0.006 + thump), Vec3::new(0.018, 0.008, 0.018), 0.35, 0.0, [0.03; 3], 0.);
            satin!(Disc, face(0.218, 0.001), Vec3::new(0.030, 0.004, 0.030), 0.35, 1.0, [0.16, 0.16, 0.17], 0.);
            satin!(Ball, face(0.218, 0.004), Vec3::new(0.014, 0.008, 0.014), 0.22, 1.0, BRASS, 0.);
        }
        // a small cactus, because every shelf has one
        let kx = uw / 2. - 0.075;
        put(Room, Shade, at(kx, 0.030, dz + 0.02) * Mat4::from_rotation_x(std::f32::consts::PI), Vec3::new(0.042, 0.030, 0.042), 5., [0.8, 0., 0., 0.], [0.42, 0.155, 0.075, 1.]);
        satin!(Disc, at(kx, 0.054, dz + 0.02), Vec3::new(0.037, 0.002, 0.037), 0.95, 0.0, [0.035, 0.022, 0.014], 0.);
        put(Room, Ball, at(kx, 0.092, dz + 0.02), Vec3::new(0.033, 0.046, 0.033), 8., [0.; 4], [0.; 4]);
        put(Room, Ball, at(kx + 0.032, 0.105, dz + 0.02), Vec3::new(0.013, 0.020, 0.013), 8., [0.; 4], [0.; 4]);
        // the night egg, in its little brass cup
        let ex = Vec3::from(scene::EGG);
        satin!(Shade, at(ex.x, 0.012, ex.z), Vec3::new(0.026, 0.012, 0.026), 0.25, 1.0, BRASS, 0.);
        let wob = self.egg.0.x;
        let egg = at(ex.x, 0.018, ex.z) * Mat4::from_rotation_z(wob * 0.55) * Mat4::from_rotation_x(wob * 0.25) * Mat4::from_translation(Vec3::new(0., 0.034, 0.));
        put(Room, Egg, egg, Vec3::new(0.026, 0.035, 0.026), 7., [wob.abs().min(1.), 0., 0., 0.], [0.; 4]);

        let sleeve_half = Vec3::new(SLEEVE_T / 2., SLEEVE / 2., SLEEVE / 2.);
        let col = |a: &Album| {
            let l = |c: u8| (c as f32 / 255.).powf(2.2);
            [l(a.color[0]), l(a.color[1]), l(a.color[2]), 1.]
        };
        // the sleeve of what's playing stands beside the turntable, like you'd do it
        if let Some(i) = on_deck.filter(|i| Some(*i) != opened) {
            let m = at(STAND_X, SLEEVE / 2. + 0.004, -DEPTH + 0.055) * Mat4::from_rotation_x(-0.13) * Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2);
            put(Room, Cube, m, sleeve_half, 3., [i as f32, i as f32, 0., 0.3], col(&self.albums[i]));
        }
        // records in your hand, or on their way back, are drawn on the sharp layer in front
        for i in 0..self.scene.records.len() {
            let r = &self.scene.records[i];
            let in_hand = Some(i) == opened || r.open.x > 0.05;
            let (m, d) = self.scene.record_mats(i, &cam);
            put(if in_hand { Hand } else { Room }, Cube, m, sleeve_half, 3., [i as f32, i as f32, 0., r.jitter], col(&self.albums[i]));
            if in_hand && r.disc_out.x > 0.002 {
                put(Hand, Disc, d, Vec3::new(DISC_R, 0.0009, DISC_R), 4., [i as f32, 0., 0., 0.], [0.; 4]);
            }
        }
        items.sort_by_key(|(l, m, _)| (*l as u8, *m as u8));
        let inst: Vec<Instance> = items.iter().map(|i| i.2).collect();
        self.g.queue.write_buffer(&self.inst, 0, bytemuck::cast_slice(&inst));
        // runs of the same layer and mesh, drawn in one go each
        let mut runs: Vec<(Layer, Mesh, std::ops::Range<u32>)> = Vec::new();
        for (n, (l, m, _)) in items.iter().enumerate() {
            match runs.last_mut() {
                Some((rl, rm, r)) if rl == l && rm == m => r.end = n as u32 + 1,
                _ => runs.push((*l, *m, n as u32..n as u32 + 1)),
            }
        }
        let has_hand = runs.iter().any(|r| r.0 == Hand);
        let draw = |rp: &mut wgpu::RenderPass, want: &dyn Fn(Layer) -> bool| {
            rp.set_vertex_buffer(0, self.vb.slice(..));
            rp.set_vertex_buffer(1, self.inst.slice(..));
            rp.set_index_buffer(self.ib.slice(..), wgpu::IndexFormat::Uint32);
            for (l, m, r) in runs.iter().filter(|r| want(r.0)) {
                let _ = l;
                let (idx, base) = &self.meshes[*m as usize];
                rp.draw_indexed(idx.clone(), *base, r.clone());
            }
        };
        let open_amt = opened.map(|i| self.scene.records[i].open.x).unwrap_or(0.).max(
            self.scene.records.iter().map(|r| r.open.x).fold(0., f32::max),
        );

        let pu = |blur: [f32; 4]| PostU {
            res: [w as f32, h as f32, 1. / w as f32, 1. / h as f32],
            misc: [self.scene.time, open_amt, match self.look { Look::Clean => 0., Look::Vhs => 1., Look::Digicam => 2. }, self.strength],
            blur,
        };
        let (hw, hh) = ((w / 2).max(1) as f32, (h / 2).max(1) as f32);
        self.g.queue.write_buffer(&self.post_u[0], 0, bytemuck::bytes_of(&pu([1. / hw * 1.0, 0., 0., 0.])));
        self.g.queue.write_buffer(&self.post_u[1], 0, bytemuck::bytes_of(&pu([0., 1. / hh * 1.0, 0., 0.])));
        self.g.queue.write_buffer(&self.post_u[2], 0, bytemuck::bytes_of(&pu([0., 0., cam.eye.z + 0.02, 0.])));
        let (ww, wh) = ((w / 8).max(1) as f32, (h / 8).max(1) as f32);
        self.g.queue.write_buffer(&self.post_u[3], 0, bytemuck::bytes_of(&pu([1.4 / ww, 0., 0., 0.])));
        self.g.queue.write_buffer(&self.post_u[4], 0, bytemuck::bytes_of(&pu([0., 1.4 / wh, 0., 0.])));

        let mut enc = self.g.device.create_command_encoder(&Default::default());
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
            draw(&mut rp, &|l| l == Room);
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
            draw(&mut rp, &|l| l != Hand);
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
            if has_hand {
                rp.set_pipeline(&self.fg_pipe);
                rp.set_bind_group(0, &self.scene_bg, &[]);
                draw(&mut rp, &|l| l == Hand);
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
        full(&mut enc, &self.t.wide_a, &self.t.wide_h_bg, &self.blur_pipe);
        full(&mut enc, &self.t.wide_b, &self.t.wide_v_bg, &self.blur_pipe);
        // 5. the look
        full(&mut enc, &self.t.out_v, &self.t.post_bg, &self.post_pipe);
        // 6. read back
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &self.t.out, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &self.t.readback, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.t.padded_row), rows_per_image: Some(h) } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.g.queue.submit(Some(enc.finish()));
        let slice = self.t.readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.g.device.poll(wgpu::PollType::Wait).map_err(|e| anyhow!("{e}"))?;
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

fn make_targets(device: &wgpu::Device, post_bgl: &wgpu::BindGroupLayout, post_u: &[wgpu::Buffer; 5], lin: &wgpu::Sampler, w: u32, h: u32) -> Targets {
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
    let (ww, wh) = ((w / 8).max(1), (h / 8).max(1));
    let wide_a = tex("wide a", ww, wh, HDR, 1, rt).create_view(&Default::default());
    let wide_b = tex("wide b", ww, wh, HDR, 1, rt).create_view(&Default::default());
    let out = tex("out", w, h, OUT, 1, ra | wgpu::TextureUsages::COPY_SRC);
    let out_v = out.create_view(&Default::default());
    let padded_row = (w * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor { label: Some("readback"), size: (padded_row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let bg = |u: &wgpu::Buffer, a: &wgpu::TextureView, b: &wgpu::TextureView, c: &wgpu::TextureView, d: &wgpu::TextureView| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post"),
            layout: post_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: u.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(a) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(b) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(c) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(lin) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(d) },
            ],
        })
    };
    let blur_h_bg = bg(&post_u[0], &scene_v, &fg_v, &fg_v, &fg_v);
    let blur_v_bg = bg(&post_u[1], &half_a, &fg_v, &fg_v, &fg_v);
    let wide_h_bg = bg(&post_u[3], &half_b, &fg_v, &fg_v, &fg_v);
    let wide_v_bg = bg(&post_u[4], &wide_a, &fg_v, &fg_v, &fg_v);
    let post_bg = bg(&post_u[2], &scene_v, &half_b, &fg_v, &wide_b);
    Targets { w, h, scene_ms, scene_v, depth, fg_ms, fg_v, fg_depth, half_a, half_b, out, out_v, readback, padded_row, wide_a, wide_b, wide_h_bg, wide_v_bg, blur_h_bg, blur_v_bg, post_bg }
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

/// Which mesh an object uses, in the order they're packed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mesh {
    Cube,
    Disc,
    /// an open cone: the lamp's shade, a flower pot
    Shade,
    Ball,
    Egg,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layer {
    /// wall and floor: they catch shadows but don't cast any
    Back,
    Room,
    Hand,
}

const SHADE: [(f32, f32); 5] = [(1.0, -1.0), (0.905, -0.5), (0.81, 0.0), (0.715, 0.5), (0.62, 1.0)];

/// Half a circle from pole to pole; `tip` < 1 narrows the top, like an egg.
fn ball(tip: f32, n: usize) -> Vec<(f32, f32)> {
    (0..=n)
        .map(|i| {
            let a = std::f32::consts::PI * (i as f32 / n as f32 - 0.5);
            let y = a.sin();
            (a.cos().max(0.) * (1. - (1. - tip) * smoothstep(-0.2, 1., y)), y)
        })
        .collect()
}

/// Spin a profile (radius, height) around the Y axis.
fn lathe(seg: u32, prof: &[(f32, f32)]) -> (Vec<Vertex>, Vec<u32>) {
    let mut v = Vec::new();
    let mut idx = Vec::new();
    let n = prof.len();
    for (k, &(r, y)) in prof.iter().enumerate() {
        let (p, q) = (prof[k.saturating_sub(1)], prof[(k + 1).min(n - 1)]);
        let (dr, dy) = (q.0 - p.0, q.1 - p.1);
        let l = (dr * dr + dy * dy).sqrt().max(1e-6);
        for s in 0..=seg {
            let a = s as f32 / seg as f32 * std::f32::consts::TAU;
            v.push(Vertex { pos: [r * a.cos(), y, r * a.sin()], nrm: [dy / l * a.cos(), -dr / l, dy / l * a.sin()], uv: [s as f32 / seg as f32, (y + 1.) / 2.], face: 4. });
        }
    }
    for k in 0..n as u32 - 1 {
        for s in 0..seg {
            let a = k * (seg + 1) + s;
            let b = a + seg + 1;
            idx.extend_from_slice(&[a, b, b + 1, a, b + 1, a + 1]);
        }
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
