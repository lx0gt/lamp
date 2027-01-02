//! lamp's record store: a native 3D view of the library as records in long wooden bins, the way a shop has them.
//!
//! Sleeves face you. The wheel flips through a stack, dragging walks along the aisle, resting on a sleeve lifts it (lamp
//! plays a snippet), a click picks it up: it comes to you and the disc slides out and spins while it plays. Everything
//! is drawn with wgpu off-screen and handed to the app as BGRA frames. Looks: clean, VHS camcorder, early digicam.

pub mod canvas;
pub mod flow;
pub mod gpu;
pub mod immerse;
pub mod tune;
pub mod viz;
pub mod verse;
pub mod pocket;
mod scene;
mod spine;
mod beast;
mod walker;
mod cat;
mod field;
mod dance;
pub mod drive;
mod drift;
mod highway;
mod skin;
mod marble;
mod nook;
mod pit;
mod props;
mod donut;
pub mod sung;

use anyhow::anyhow;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
pub use scene::{Scene, Spring};
/// For the tools: the arrow keys, up, down, left, right.
pub fn viz_keys(up: bool, down: bool, left: bool, right: bool) -> drive::Keys {
    drive::Keys { up, down, left, right }
}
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
    /// sRGB colour for the card
    pub color: [u8; 3],
    /// what the divider card of its section says; records of one section stand together
    pub section: String,
}

#[derive(Clone, Copy, Debug)]
pub enum Input {
    /// Mouse position in frame pixels.
    Move { x: f32, y: f32 },
    Leave,
    Click { x: f32, y: f32 },
    /// The button went down: a click if it comes up in the same place, otherwise it pulls you along the aisle.
    Down { x: f32, y: f32 },
    Up { x: f32, y: f32 },
    /// Wheel over a stack: flip through it. In notches; positive goes further back.
    Flip(f32),
    /// Along the aisle, in stacks.
    Walk(f32),
    /// Go to this record.
    Show(usize),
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
const SPINE_W: u32 = 512;
const SPINE_H: u32 = 128;
/// divider cards
const LABELS: u32 = 64;
const SPINE_MIPS: u32 = 7;
const MAX_RECORDS: u32 = 240;
/// five more pictures: what's drawn on the lamp's shade (and one free), stickers, posters, signs painted by hand
const SIGN: u32 = MAX_RECORDS;
const STICKERS: u32 = SIGN + 2;
const SIGNS: u32 = SIGN + 4;
const POSTERS: u32 = SIGN + 3;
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
    marble: [f32; 4],
    lens: [f32; 4],
    puff: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    ahead: [f32; 4],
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
    /// the room through the lens
    seen_v: wgpu::TextureView,
    lens_bg: wgpu::BindGroup,
    dust_bg: wgpu::BindGroup,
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
    lens_pipe: wgpu::RenderPipeline,
    dust_pipe: [wgpu::RenderPipeline; 2],
    dust_bgl: wgpu::BindGroupLayout,
    post_bgl: wgpu::BindGroupLayout,
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    /// index range and base vertex of each mesh
    meshes: [(std::ops::Range<u32>, i32); 7],
    inst: wgpu::Buffer,
    globals: wgpu::Buffer,
    scene_bg: wgpu::BindGroup,
    shadow_bg: wgpu::BindGroup,
    shadow_v: wgpu::TextureView,
    art: wgpu::Texture,
    spines: wgpu::Texture,
    lin: wgpu::Sampler,
    post_u: [wgpu::Buffer; 6],
    t: Targets,

    pub scene: Scene,
    albums: Vec<Album>,
    has_art: Vec<bool>,
    /// where the button went down, where the aisle was then, and whether it became a drag
    down: Option<(f32, f32, f32, bool)>,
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
    /// what comes in at the window: linear colour
    sun: [f32; 3],
    /// how far away things are sharp
    focus: Spring,
    focus_on: f32,
    /// where dust was shaken off a record, and how long ago
    puff: [f32; 4],
    plant: nook::Plant,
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
        let lens_pipe = mk_full("fs_lens", HDR);
        // dust: no meshes, only light added on top of the room
        let dust_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("dust"), entries: &[tex2(0, wgpu::TextureSampleType::Float { filterable: false }, wgpu::TextureViewDimension::D2)] });
        let dust_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&scene_bgl, &dust_bgl], push_constant_ranges: &[] });
        let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let mk_dust = |vs, fs| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("dust"),
            layout: Some(&dust_layout),
            vertex: wgpu::VertexState { module: &scene_sm, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState {
                module: &scene_sm,
                entry_point: Some(fs),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: HDR, blend: Some(wgpu::BlendState { color: add, alpha: add }), write_mask: wgpu::ColorWrites::COLOR })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let dust_pipe = [mk_dust("vs_haze", "fs_haze"), mk_dust("vs_dust", "fs_dust")];

        // --- meshes ---
        let (mut verts, mut idx) = (Vec::new(), Vec::new());
        let meshes = [cube_mesh(), disc_mesh(96), marble::mesh(), nook::foot(), nook::shade(), nook::pot(), nook::leaf()].map(|(v, i)| {
            let r = (idx.len() as u32..(idx.len() + i.len()) as u32, verts.len() as i32);
            verts.extend(v);
            idx.extend(i);
            r
        });
        let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("meshes"), contents: bytemuck::cast_slice(&verts), usage: wgpu::BufferUsages::VERTEX });
        let ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("mesh indices"), contents: bytemuck::cast_slice(&idx), usage: wgpu::BufferUsages::INDEX });
        let inst = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: (std::mem::size_of::<Instance>() * (MAX_RECORDS as usize + 2000)) as u64,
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
            size: wgpu::Extent3d { width: ART, height: ART, depth_or_array_layers: SIGNS + 1 },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let spines = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("spines"),
            size: wgpu::Extent3d { width: SPINE_W, height: SPINE_H, depth_or_array_layers: LABELS },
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
        let post_u = [mk_u(), mk_u(), mk_u(), mk_u(), mk_u(), mk_u()];
        let t = make_targets(device, &post_bgl, &post_u, &dust_bgl, &lin, w.max(16), h.max(16));

        let mut me = Self {
            g,
            scene_pipe,
            fg_pipe,
            shadow_pipe,
            blur_pipe,
            post_pipe,
            lens_pipe,
            dust_pipe,
            dust_bgl,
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
            scene: Scene::new(&[]),
            albums: Vec::new(),
            has_art: Vec::new(),
            down: None,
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
            sun: daylight(15.),
            focus: Spring { x: REST, v: 0. },
            focus_on: REST,
            puff: [0., 0., 0., 99.],
            plant: nook::plant(),
        };
        me.upload_art(SIGN as usize, &spine::scribble(ART));
        me.upload_art(STICKERS as usize, &spine::stickers(ART));
        me.upload_art(POSTERS as usize, &spine::posters(ART));
        me.upload_art(SIGNS as usize, &spine::signs(ART));
        me.set_albums(Vec::new());
        Ok(me)
    }

    pub fn size(&self) -> (u32, u32) {
        (self.t.w, self.t.h)
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        let (w, h) = (w.clamp(16, 4096), h.clamp(16, 4096));
        if (w, h) != (self.t.w, self.t.h) {
            self.t = make_targets(&self.g.device, &self.post_bgl, &self.post_u, &self.dust_bgl, &self.lin, w, h);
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
    /// Somebody comes in: from the door over to the bins.
    pub fn enter(&mut self) {
        self.scene.door = Spring { x: 1., v: 0. };
    }
    /// The time outside, 0..24: sun, evening or street light through the window.
    pub fn set_hour(&mut self, h: f32) {
        self.sun = daylight(h);
    }
    /// 0..1, straight from the music.
    pub fn set_beat(&mut self, b: f32) {
        self.beat = b.clamp(0., 1.);
    }
    /// The record lying on the turntable (the one lamp is playing from).
    pub fn set_on_deck(&mut self, i: Option<usize>) {
        self.scene.on_deck = i;
        if !self.albums.is_empty() {
            self.hang_picks();
        }
    }

    /// Fill the bins. Art comes later with [`set_art`](Self::set_art); until then a sleeve is plain card in its colour.
    /// Nothing is drawn or uploaded here, so the store opens at once however many records there are.
    pub fn set_albums(&mut self, albums: Vec<Album>) {
        let albums: Vec<Album> = albums.into_iter().take(MAX_RECORDS as usize).collect();
        let mut sections: Vec<(String, usize)> = Vec::new();
        for a in &albums {
            match sections.last_mut() {
                Some((s, n)) if *s == a.section => *n += 1,
                _ => sections.push((a.section.clone(), 1)),
            }
        }
        self.scene = Scene::new(&sections.iter().map(|s| s.1).collect::<Vec<_>>());
        self.hover_sent = None;
        self.down = None;
        self.has_art = vec![false; albums.len()];
        for (k, st) in self.scene.stacks.iter().enumerate().take(LABELS as usize) {
            self.upload_label(k, &albums[st.first].section);
        }
        self.albums = albums;
        self.hang_picks();
    }
    /// The wall shows what's playing, then records from all over the store that have a cover.
    fn hang_picks(&mut self) {
        let n = self.albums.len();
        let want = self.scene.hooks.len().min(n);
        let mut l: Vec<usize> = self.scene.on_deck.into_iter().filter(|i| *i < n).collect();
        // from all over the store, not the first few letters
        let step = (n / want.max(1)).max(1) | 1;
        for i in (0..n).step_by(step).chain(0..n) {
            if l.len() >= want {
                break;
            }
            if self.has_art[i] && !l.contains(&i) {
                l.push(i);
            }
        }
        self.scene.picks = l;
    }

    /// Card colour for record `i` (picked from its art once that has loaded).
    pub fn set_color(&mut self, i: usize, color: [u8; 3]) {
        if let Some(a) = self.albums.get_mut(i) {
            a.color = color;
        }
    }

    fn upload_label(&self, k: usize, text: &str) {
        let (mut level, mut lw, mut lh) = (spine::label(text, SPINE_W, SPINE_H), SPINE_W, SPINE_H);
        for mip in 0..SPINE_MIPS {
            self.g.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.spines, mip_level: mip, origin: wgpu::Origin3d { x: 0, y: 0, z: k as u32 }, aspect: wgpu::TextureAspect::All },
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
        self.has_art[i] = true;
        if self.scene.picks.len() < self.scene.hooks.len() {
            self.hang_picks();
        }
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
                if let Some((dx, _, from, dragged)) = &mut self.down {
                    if *dragged || (x - *dx).abs() > w * 0.008 {
                        *dragged = true;
                        // the bins stay under the mouse as you pull them
                        self.scene.cam_target_x = *from - (x - *dx) / h * 1.75;
                    }
                }
            }
            Input::Down { x, y } => self.down = self.scene.opened.is_none().then_some((x, y, self.scene.cam_target_x, false)),
            Input::Up { x, y } => {
                if !self.down.take().is_some_and(|d| d.3) {
                    self.input(Input::Click { x, y });
                }
            }
            Input::Flip(d) => {
                if self.scene.opened.is_none() {
                    if let Some(s) = self.mouse.and_then(|(x, y)| self.scene.stack_at(self.ndc(x, y), aspect)) {
                        let st = &mut self.scene.stacks[s];
                        // a slow wheel moves one record per notch, a trackpad adds up to one
                        st.want = (st.want + d).clamp(-0.4, st.n as f32 - 0.6);
                        if d.abs() >= 0.9 {
                            st.want = st.want.round();
                        }
                        let i = st.first + st.target() as usize;
                        self.dust_off(i);
                        self.hover_since = 0.;
                    }
                }
            }
            Input::Show(i) => {
                self.close();
                self.scene.show(i);
            }
            Input::Leave => {
                self.mouse = None;
                self.down = None;
            }
            Input::Walk(d) => {
                if self.scene.opened.is_none() {
                    self.scene.cam_target_x += d * COL;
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
                            self.dust_off(i);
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

    /// A little dust comes off a record that's moved, not every time.
    fn dust_off(&mut self, i: usize) {
        if self.puff[3] > 0.7 {
            let cam = self.scene.camera(self.t.w as f32 / self.t.h as f32);
            let top = self.scene.record_mats(i, &cam).0.transform_point3(Vec3::new(0., SLEEVE / 2., 0.));
            self.puff = [top.x, top.y, top.z + 0.02, 0.];
        }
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
        self.scene.opened.is_some() && self.scene.playing
            || moving(&self.scene.cam_x, self.scene.cam_target_x)
            || self.scene.stacks.iter().any(|s| moving(&s.front, s.target()))
            || self.scene.records.iter().any(|r| r.pull.v.abs() > 1e-3 || r.open.v.abs() > 1e-3 || r.disc_out.v.abs() > 1e-3)
            || moving(&self.lamp_on, if self.scene.playing { 1. } else { 0.42 }) || moving(&self.scene.door, 0.)
    }

    /// Step the animation by `dt` seconds and draw a frame: BGRA, width×height×4 bytes, sRGB.
    pub fn render(&mut self, dt: f32) -> anyhow::Result<&[u8]> {
        let (w, h) = (self.t.w, self.t.h);
        let aspect = w as f32 / h as f32;
        // hover follows the mouse, with a short rest before the snippet starts
        let dragging = self.down.is_some_and(|d| d.3);
        let pick = self.mouse.filter(|_| !dragging).and_then(|(x, y)| self.scene.pick(self.ndc(x, y), aspect));
        if self.scene.opened.is_none() {
            if pick != self.scene.hovered {
                self.scene.hovered = pick;
                self.hover_since = 0.;
            } else {
                self.hover_since += dt;
            }
            let settled = if self.hover_since > 0.55 { self.scene.hovered } else { self.hover_sent.filter(|_| self.scene.hovered.is_some() && self.hover_sent == self.scene.hovered) };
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
        self.scene.step(dt, aspect);

        let cam = self.scene.camera(aspect);
        // the lens looks for whatever you point at, and stays there until you point at something else
        if let (None, Some((x, y))) = (self.scene.opened, self.mouse) {
            let n = self.ndc(x, y);
            let on = match self.scene.hovered {
                Some(i) if !self.scene.picks.contains(&i) || n.1 < 0.3 => Some(self.scene.record_mats(i, &cam).0.w_axis.truncate()),
                _ if n.1 > 0.28 => Some(Vec3::new(cam.eye.x, MIDDLE, WALL_Z + 0.05)),
                _ => self.scene.stack_at(n, aspect).map(|s| {
                    let (c, t) = Scene::place(s);
                    let (y, z) = tier(t);
                    Vec3::new(c as f32 * COL, y + 0.15, z - 0.05)
                }),
            };
            if let Some(p) = on {
                self.focus_on = (p - cam.eye).dot((cam.target - cam.eye).normalize());
            }
        }
        if self.mouse.is_none() {
            self.focus_on = REST;
        }
        self.focus.step(self.focus_on, 4.6, dt.min(0.05));
        self.puff[3] += dt.min(0.05);
        self.lamp_on.step(if self.scene.playing { 1. } else { 0.42 }, 3.2, dt.min(0.05));
        for k in 0..3 {
            self.accent.0[k] += (self.accent.1[k] - self.accent.0[k]) * (1. - (-dt * 2.4).exp());
        }
        // the sun, low, from the window on the right; the spots on their track do the rest
        let key_dir = Vec3::new(0.84, 0.42, 0.34).normalize();
        let focus = Vec3::new(self.scene.cam_x.x, 1.0, -0.55);
        let lv = Mat4::look_at_rh(focus + key_dir * 5.0, focus, Vec3::Y);
        let half_w = 1.35 * aspect.max(1.3);
        let lp = Mat4::orthographic_rh(-half_w, half_w, -1.35, 1.35, 0.5, 10.0);
        let ac = self.accent.0;
        let sun = self.sun;
        // spots: warm white, a touch of the song's colour, a little lower while the sun is out
        let on = (0.88 + 0.12 * self.lamp_on.x) * (1.10 - 0.04 * sun[0].min(8.));
        let lamp = [0.92 + 0.08 * ac[0], 0.92 * 0.76 + 0.08 * ac[1], 0.92 * 0.50 + 0.08 * ac[2]];
        let lit = (0.35 + 0.65 * ((self.lamp_on.x - 0.42) / 0.58).clamp(0., 1.)) * (1. + 0.45 * self.beat);
        let ahead = (cam.target - cam.eye).normalize();
        let right = ahead.cross(Vec3::Y).normalize();
        let (up, tan) = (right.cross(ahead), 1. / cam.proj.y_axis.y);
        let gl = Globals {
            view_proj: (cam.proj * cam.view).to_cols_array_2d(),
            light_vp: (lp * lv).to_cols_array_2d(),
            eye: [cam.eye.x, cam.eye.y, cam.eye.z, 1.],
            key_dir: [key_dir.x, key_dir.y, key_dir.z, 0.],
            key_col: [sun[0], sun[1], sun[2], 0.],
            fill_dir: [0.70, 0.36, 0.62, 0.],
            fill_col: [0.10 + sun[0] * 0.018, 0.095 + sun[1] * 0.021, 0.10 + sun[2] * 0.027, 0.],
            misc: [self.scene.time, self.beat, self.scene.cols() as f32, self.scene.cam_x.x],
            lamp_pos: [PICK_STEP * 2., pair_x(NOOK_COL), 0., on],
            lamp_col: [lamp[0], lamp[1], lamp[2], 0.],
            sign_pos: [pair_x(NOOK_COL) + nook::LAMP.x, nook::TOP + nook::BULB, WALL_Z + nook::LAMP.z, nook::TOP],
            sign_col: [1.02 + 0.14 * ac[0], 0.56 + 0.14 * ac[1], 0.21 + 0.14 * ac[2], lit],
            marble: [pair_x(MARBLE_COL), MIDDLE, WALL_N as f32 * PICK_STEP, SUN_X],
            lens: [self.focus.x, h as f32 * BLUR, w as f32, h as f32],
            puff: self.puff,
            right: (right * tan * aspect).extend(0.).into(),
            up: (up * tan).extend(0.).into(),
            ahead: ahead.extend(0.).into(),
        };
        self.g.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&gl));

        // ---- everything in the room, sorted into layers: backdrop, shadow casters, and what's in your hand ----
        let mut items: Vec<(Layer, Mesh, Instance)> = Vec::with_capacity(self.scene.records.len() + 96);
        let mut put = |layer: Layer, mesh: Mesh, m: Mat4, scale: Vec3, mat: f32, params: [f32; 4], color: [f32; 4]| {
            items.push((layer, mesh, Instance { m: m.to_cols_array_2d(), scale_mat: [scale.x, scale.y, scale.z, mat], params, color }));
        };
        use Layer::*;
        use Mesh::*;
        let cx = self.scene.cam_x.x;
        put(Back, Cube, Mat4::from_translation(Vec3::new(cx, 1.6, WALL_Z - 0.02)), Vec3::new(9.0, 1.8, 0.02), 0., [0.; 4], [0.; 4]);
        put(Back, Cube, Mat4::from_translation(Vec3::new(cx, -0.02, 1.0)), Vec3::new(9.0, 0.02, 3.5), 1., [0.; 4], [0.; 4]);
        // a cream ceiling
        put(Back, Cube, Mat4::from_translation(Vec3::new(cx, 2.74, 1.0)), Vec3::new(9.0, 0.02, 3.5), 5., [0.9, 0., 0., 0.], [0.46, 0.38, 0.27, 1.]);
        const BEVEL: f32 = 0.0026;
        let near = |x: f32, r: f32| (x - cx).abs() < r;
        let reach = 1.15 * aspect.max(1.2) + 0.5;
        macro_rules! satin {
            ($mesh:expr, $m:expr, $half:expr, $rough:expr, $metal:expr, $c:expr, $bevel:expr) => {
                put(Room, $mesh, $m, $half, 5., [$rough, $metal, 0., $bevel], [$c[0], $c[1], $c[2], 1.])
            };
        }
        let cols = self.scene.cols();
        {
            // params: how deep inside a bin the board is (it darkens there), left as wood, grain, bevel
            let mut board = |c: Vec3, half: Vec3, axis: f32, inside: f32| put(Room, Cube, Mat4::from_translation(c), half, 2., [if inside > 1.5 { 0. } else { inside }, (inside > 1.5) as u8 as f32, axis, BEVEL], [0.; 4]);
            let (x0, x1) = (-COL / 2., (cols as f32 - 0.5) * COL);
            let (mid, half) = ((x0 + x1) / 2., (x1 - x0) / 2.);
            for t in 0..TIERS {
                let (y, z) = tier(t);
                let zc = z - BIN_D / 2.;
                let skirt = if t == 0 { 0.16 } else { 0.56 };
                // the long front board, its cap, and the panel under it
                board(Vec3::new(mid, y + 0.010, z + 0.011), Vec3::new(half + 0.022, 0.062, 0.011), 0., 0.);
                board(Vec3::new(mid, y + 0.076, z + 0.010), Vec3::new(half + 0.026, 0.006, 0.017), 0., 2.);
                board(Vec3::new(mid, y - 0.052 - skirt / 2., z - 0.006), Vec3::new(half + 0.018, skirt / 2., 0.010), 0., 0.);
                // the panel is in fields, with a plinth under them
                for c in (0..=cols).step_by(2) {
                    let x = x0 + c as f32 * COL;
                    if t == 1 && near(x, reach + 1.) {
                        board(Vec3::new(x.clamp(x0 + 0.02, x1 - 0.02), y - 0.052 - skirt / 2., z + 0.007), Vec3::new(0.030, skirt / 2., 0.006), 1., 0.);
                    }
                }
                if t == 1 {
                    board(Vec3::new(mid, 0.045, z + 0.009), Vec3::new(half + 0.022, 0.045, 0.009), 0., 0.);
                }
                board(Vec3::new(mid, y - 0.010, zc), Vec3::new(half, 0.008, BIN_D / 2.), 0., 1.);
                board(Vec3::new(mid, y + 0.115, z - BIN_D - 0.008), Vec3::new(half + 0.022, 0.125, 0.009), 0., 0.5);
                for c in 0..=cols {
                    let x = x0 + c as f32 * COL;
                    if near(x, reach) {
                        let end = c == 0 || c == cols;
                        board(Vec3::new(x, y + RIM / 2., zc), Vec3::new(if end { 0.016 } else { (COL - STACK_W) / 2. }, RIM / 2. + 0.012, BIN_D / 2. + if end { 0.012 } else { 0. }), 2., if end { 0. } else { 0.4 });
                    }
                }
            }
            // ledges on the wall, wherever covers stand
            let mut cols: Vec<i32> = self.scene.hooks.iter().filter(|h| h.1 == 0).map(|h| h.0).collect();
            cols.sort();
            for run in cols.chunk_by(|a, b| a + 1 == *b) {
                let (a, b) = (wall_x(run[0]) - PICK_STEP / 2. - 0.03, wall_x(run[run.len() - 1]) + PICK_STEP / 2. + 0.03);
                for y in ROW_Y {
                    let y = y - SLEEVE / 2. - 0.010;
                    board(Vec3::new((a + b) / 2., y, WALL_Z + 0.036), Vec3::new((b - a) / 2., 0.008, 0.036), 0., 2.);
                    board(Vec3::new((a + b) / 2., y + 0.010, WALL_Z + 0.075), Vec3::new((b - a) / 2., 0.018, 0.004), 0., 2.);
                }
            }
        }
        // what's on the wall besides records, over and over along the aisle
        let wood = |inside: f32, axis: f32| [inside, 1., axis, BEVEL];
        put(Room, Cube, Mat4::from_translation(Vec3::new(cx, 2.665, WALL_Z + 0.035)), Vec3::new(9., 0.055, 0.035), 2., wood(0., 0.), [0.; 4]);
        put(Room, Cube, Mat4::from_translation(Vec3::new(cx, 2.600, WALL_Z + 0.018)), Vec3::new(9., 0.012, 0.018), 2., wood(0., 0.), [0.; 4]);
        const BLACK: [f32; 3] = [0.010, 0.010, 0.011];
        // the track the spots hang from
        satin!(Cube, Mat4::from_translation(Vec3::new(cx, TRACK.1 + 0.165, TRACK.0)), Vec3::new(9., 0.012, 0.016), 0.45, 0.2, BLACK, 0.002);
        let first = ((cx - reach - pair_x(NOOK_COL)) / (PICK_STEP * 2.)).floor() as i32;
        for k in first..=first + (2. * reach / (PICK_STEP * 2.)).ceil() as i32 + 1 {
            let x = pair_x(NOOK_COL) + k as f32 * PICK_STEP * 2.;
            let can = Mat4::from_translation(Vec3::new(x, TRACK.1 + 0.052, TRACK.0 + 0.050)) * Mat4::from_rotation_x(0.82);
            satin!(Disc, can, Vec3::new(0.034, 0.058, 0.034), 0.42, 0.3, BLACK, 0.);
            satin!(Cube, Mat4::from_translation(Vec3::new(x, TRACK.1 + 0.115, TRACK.0 + 0.020)), Vec3::new(0.005, 0.045, 0.005), 0.42, 0.3, BLACK, 0.);
            // the lamp in it, seen from the side
            put(Room, Disc, can * Mat4::from_translation(Vec3::new(0., -0.0585, 0.)), Vec3::new(0.027, 0.0006, 0.027), 14., [0.; 4], [0.; 4]);
        }
        let round = WALL_N as f32 * PICK_STEP;
        for lap in -2..=(cols as f32 * COL / round).ceil() as i32 {
            let off = lap as f32 * round;
            let x = pair_x(MARBLE_COL) + off;
            if near(x, reach + 0.4) {
                put(Room, Marble, Mat4::from_translation(Vec3::new(x, MIDDLE, WALL_Z + 0.012)), Vec3::ONE, 12., [0.; 4], [0.; 4]);
            }
            // a shelf with the lamp on it
            let x = pair_x(NOOK_COL) + off;
            if near(x, reach + 0.3) {
                let at = Mat4::from_translation(Vec3::new(x, nook::TOP, WALL_Z));
                let brass = [0.72, 0.43, 0.17];
                put(Room, Cube, at * Mat4::from_translation(Vec3::new(0., -0.012, nook::DEEP / 2.)), Vec3::new(nook::HALF, 0.012, nook::DEEP / 2.), 2., wood(0., 0.), [0.; 4]);
                for s in [-1f32, 1.] {
                    let b = at * Mat4::from_translation(Vec3::new(s * (nook::HALF - 0.085), -0.024, 0.));
                    satin!(Cube, b * Mat4::from_translation(Vec3::new(0., -0.045, 0.004)), Vec3::new(0.007, 0.045, 0.003), 0.30, 1., brass, 0.002);
                    satin!(Cube, b * Mat4::from_translation(Vec3::new(0., -0.003, 0.062)), Vec3::new(0.007, 0.003, 0.062), 0.30, 1., brass, 0.002);
                    let (m, half) = nook::stick(Vec3::new(0., -0.080, 0.006), Vec3::new(0., -0.006, 0.108));
                    satin!(Disc, b * m, Vec3::new(0.0032, half, 0.0032), 0.30, 1., brass, 0.);
                }
                let lamp = at * Mat4::from_translation(nook::LAMP);
                satin!(Foot, lamp, Vec3::ONE, 0.24, 1., brass, 0.);
                // crooked, like the one it's named after
                let bulb = Mat4::from_translation(Vec3::new(0., nook::BULB, 0.));
                put(Room, Shade, lamp * bulb * Mat4::from_rotation_z(-0.105) * bulb.inverse(), Vec3::ONE, 15., [SIGN as f32, 0., 0., 0.], [0.; 4]);
                satin!(Pot, at * Mat4::from_translation(nook::PLANT), Vec3::ONE, 0.78, 0., [0.42, 0.155, 0.072], 0.);
                for (m, size, tone) in &self.plant.leaves {
                    put(Room, Leaf, at * *m, Vec3::splat(*size), 16., [0.; 4], [*tone, 0., 0., 0.]);
                }
                for (a, b) in &self.plant.stalks {
                    let (m, half) = nook::stick(*a, *b);
                    satin!(Disc, at * m, Vec3::new(0.0011, half, 0.0011), 0.6, 0., [0.085, 0.120, 0.028], 0.);
                }
                // a few records on their side, the last one leaning
                for k in 0..6usize {
                    let c = self.albums.get((k * 7 + lap.rem_euclid(5) as usize * 3) % self.albums.len().max(1)).map_or([90, 60, 40], |a| a.color).map(|c| (c as f32 / 255.).powf(2.2) * 0.9 + 0.01);
                    let lean = if k == 5 { 0.16 } else { 0.012 * (scene::hash(k + 60) - 0.5) };
                    let m = at * Mat4::from_translation(Vec3::new(-0.368 + k as f32 * 0.0085 + if k == 5 { 0.006 } else { 0. }, 0., 0.080 + 0.006 * scene::hash(k + 66))) * Mat4::from_rotation_z(lean) * Mat4::from_translation(Vec3::new(0., 0.0905, 0.));
                    satin!(Cube, m, Vec3::new(0.0036, 0.0905, 0.0740), 0.62, 0., c, 0.001);
                }
            }
            let x = wall_x(POSTER_COL) + off;
            if near(x, reach) {
                let k = lap.rem_euclid(2) as usize;
                let m = Mat4::from_translation(Vec3::new(x, MIDDLE, WALL_Z + 0.006)) * Mat4::from_rotation_z([0.012, -0.016][k]);
                put(Room, Cube, m, Vec3::new(0.198, 0.297, 0.0008), 11., [POSTERS as f32, 0.5 * k as f32, 0., 0.], [0.5, 0.75, 1., 0.]);
            }
            // a window with wooden blinds, half open
            let x = pair_x(WINDOW_COL) + off;
            if near(x, reach + 0.5) {
                let (y, w, h) = (1.835, 0.335, 0.575);
                let mut part = |c: Vec3, half: Vec3, axis: f32| put(Room, Cube, Mat4::from_translation(Vec3::new(x, y, WALL_Z) + c), half, 2., wood(0., axis), [0.; 4]);
                part(Vec3::new(-w - 0.036, 0., 0.024), Vec3::new(0.036, h + 0.002, 0.024), 1.);
                part(Vec3::new(w + 0.036, 0., 0.024), Vec3::new(0.036, h + 0.002, 0.024), 1.);
                part(Vec3::new(0., h + 0.042, 0.029), Vec3::new(w + 0.090, 0.040, 0.029), 0.);
                part(Vec3::new(0., -h - 0.020, 0.050), Vec3::new(w + 0.096, 0.018, 0.050), 0.);
                part(Vec3::new(0., h - 0.030, 0.042), Vec3::new(w - 0.004, 0.028, 0.026), 0.);
                put(Room, Cube, Mat4::from_translation(Vec3::new(x, y, WALL_Z + 0.004)), Vec3::new(w, h, 0.001), 7., [0.; 4], [0.; 4]);
                let n = 26;
                for k in 0..n {
                    let sy = y - h + 0.012 + (k as f32 + 0.5) * (2. * h - 0.085) / n as f32;
                    let tilt = 0.50 + 0.05 * (scene::hash(k + 40) - 0.5);
                    put(Room, Cube, Mat4::from_translation(Vec3::new(x, sy, WALL_Z + 0.044)) * Mat4::from_rotation_x(tilt), Vec3::new(w - 0.006, 0.0014, 0.0245), 13., [0.; 4], [0.; 4]);
                }
                for s in [-1f32, 1.] {
                    satin!(Cube, Mat4::from_translation(Vec3::new(x + s * w * 0.62, y - 0.02, WALL_Z + 0.0705)), Vec3::new(0.0035, h - 0.035, 0.0006), 0.8, 0., [0.16, 0.085, 0.040], 0.);
                }
            }
        }
        // white boards somebody lettered by hand
        for t in 0..TIERS {
            let (y, z) = tier(t);
            let mut k = 0;
            loop {
                let x = [0.62, 1.55][t] + k as f32 * 2.05;
                if x > (cols as f32 - 1.) * COL {
                    break;
                }
                if near(x, reach) {
                    let which = (k * 2 + t) % 8;
                    let m = Mat4::from_translation(Vec3::new(x, y + 0.010, z + 0.0232)) * Mat4::from_rotation_z((scene::hash(k * 5 + t) - 0.5) * 0.030);
                    put(Room, Cube, m, Vec3::new(0.232, 0.029, 0.0008), 11., [SIGNS as f32, 0., which as f32 * 0.125, 0.], [1., 0.125, 0.6, 0.]);
                }
                k += 1;
            }
        }
        // stickers on the front boards of the bins
        for t in 0..TIERS {
            let (y, z) = tier(t);
            let mut x = -0.11 + 0.21 * t as f32;
            let mut k = t * 5;
            let mut near_by = 0;
            while x < (cols as f32 - 0.6) * COL {
                let h = scene::hash(k * 7 + t * 31 + 3);
                let clear = (x - [0.62, 1.55][t]).rem_euclid(2.05);
                if near(x, reach) && clear > 0.31 && clear < 1.74 {
                    let which = [0, 1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15][(k * 4 + t * 3) % 15];
                    let m = Mat4::from_translation(Vec3::new(x, y + 0.012 + (h - 0.5) * 0.030, z + 0.0226)) * Mat4::from_rotation_z((scene::hash(k * 13 + 1) - 0.5) * 0.55);
                    let size = 0.043 + 0.012 * scene::hash(k * 3 + 2);
                    put(Room, Cube, m, Vec3::new(size, size, 0.0004), 11., [STICKERS as f32, (which % 4) as f32 * 0.25, (which / 4) as f32 * 0.25, 0.], [0.25, 0.25, 0., 0.]);
                }
                // in twos and threes, then a while nothing
                near_by = if h > 0.42 && near_by < 2 { near_by + 1 } else { 0 };
                x += if near_by > 0 { 0.085 + 0.055 * h } else { 0.60 + 0.80 * h };
                k += 1;
            }
        }
        // divider cards stand at the back of every stack, a head above the records
        for (k, st) in self.scene.stacks.iter().enumerate().take(LABELS as usize) {
            let (c, t) = Scene::place(k);
            let (y, z) = tier(t);
            let x = c as f32 * COL;
            if near(x, reach) {
                let room = 0.300 * ease(st.front.x.min(1.));
                let back = z - 0.045 - room - PITCH * (st.n as f32 - 1. - st.front.x).max(0.) - 0.022;
                let m = Mat4::from_translation(Vec3::new(x, y, back)) * Mat4::from_rotation_x(-0.25);
                put(Room, Cube, m * Mat4::from_translation(Vec3::new(0., 0.165, 0.)), Vec3::new(0.160, 0.165, 0.0012), 10., [0., -1., 0., 0.], [0.; 4]);
                put(Room, Cube, m * Mat4::from_translation(Vec3::new(0., 0.352, 0.)), Vec3::new(0.090, 0.0225, 0.0014), 10., [0., k as f32, 0., 0.], [0.; 4]);
            }
        }

        let opened = self.scene.opened;
        let sleeve_half = Vec3::new(SLEEVE_T / 2., SLEEVE / 2., SLEEVE / 2.);
        let has = &self.has_art;
        let layer = |i: usize| if has[i] { i as f32 } else { -1. };
        let col = |a: &Album| {
            let l = |c: u8| (c as f32 / 255.).powf(2.2);
            [l(a.color[0]), l(a.color[1]), l(a.color[2]), 1.]
        };
        for (k, &i) in self.scene.picks.iter().enumerate() {
            let m = self.scene.pick_mat(k);
            if near(m.w_axis.x, reach) {
                put(Room, Cube, m, sleeve_half, 3., [layer(i), 0., 0., 0.1], col(&self.albums[i]));
                // some of them show their record
                let (c, row) = self.scene.hooks[k];
                if (c * 2 + row as i32).rem_euclid(5) < 2 {
                    let d = m * Mat4::from_translation(Vec3::new(-0.001, 0.002, -0.078)) * Mat4::from_rotation_x(c as f32) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
                    put(Room, Disc, d, Vec3::new(DISC_R, 0.0009, DISC_R), 4., [layer(i), 0., 0., 0.], col(&self.albums[i]));
                }
            }
        }
        // records in your hand, or on their way back, are drawn on the sharp layer in front
        for i in 0..self.scene.records.len() {
            let r = &self.scene.records[i];
            let in_hand = Some(i) == opened || r.open.x > 0.05;
            if !in_hand && (!self.scene.seen(i) || !near(Scene::place(r.stack).0 as f32 * COL, reach)) {
                continue;
            }
            let (m, d) = self.scene.record_mats(i, &cam);
            // how much of it is down between the others
            let deep = if in_hand { 0. } else { smoothstep(0., 1., self.scene.depth(i)) * (1. - 0.6 * r.pull.x.min(1.)) };
            put(if in_hand { Hand } else { Room }, Cube, m, sleeve_half, 3., [layer(i), 0., deep, r.jitter * 0.6], col(&self.albums[i]));
            if in_hand && r.disc_out.x > 0.002 {
                put(Hand, Disc, d, Vec3::new(DISC_R, 0.0009, DISC_R), 4., [layer(i), 0., 0., 0.], col(&self.albums[i]));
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
        self.g.queue.write_buffer(&self.post_u[2], 0, bytemuck::bytes_of(&pu([0., 0., 2.45, 0.80])));
        let (ww, wh) = ((w / 8).max(1) as f32, (h / 8).max(1) as f32);
        self.g.queue.write_buffer(&self.post_u[3], 0, bytemuck::bytes_of(&pu([1.4 / ww, 0., 0., 0.])));
        self.g.queue.write_buffer(&self.post_u[5], 0, bytemuck::bytes_of(&pu([self.focus.x, h as f32 * BLUR, h as f32 * 0.0100, 0.])));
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
        full(&mut enc, &self.t.seen_v, &self.t.lens_bg, &self.lens_pipe);
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("dust"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &self.t.seen_v, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_bind_group(0, &self.scene_bg, &[]);
            rp.set_bind_group(1, &self.t.dust_bg, &[]);
            rp.set_pipeline(&self.dust_pipe[0]);
            rp.draw(0..3, 0..1);
            rp.set_pipeline(&self.dust_pipe[1]);
            rp.draw(0..6, 0..if self.puff[3] < 5.5 { DUST } else { AIR });
        }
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

fn make_targets(device: &wgpu::Device, post_bgl: &wgpu::BindGroupLayout, post_u: &[wgpu::Buffer; 6], dust_bgl: &wgpu::BindGroupLayout, lin: &wgpu::Sampler, w: u32, h: u32) -> Targets {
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
    let seen_v = tex("seen", w, h, HDR, 1, rt).create_view(&Default::default());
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
    let lens_bg = bg(&post_u[5], &scene_v, &fg_v, &fg_v, &fg_v);
    let dust_bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("dust"), layout: dust_bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&scene_v) }] });
    let blur_h_bg = bg(&post_u[0], &seen_v, &fg_v, &fg_v, &fg_v);
    let blur_v_bg = bg(&post_u[1], &half_a, &fg_v, &fg_v, &fg_v);
    let wide_h_bg = bg(&post_u[3], &half_b, &fg_v, &fg_v, &fg_v);
    let wide_v_bg = bg(&post_u[4], &wide_a, &fg_v, &fg_v, &fg_v);
    let post_bg = bg(&post_u[2], &seen_v, &half_b, &fg_v, &wide_b);
    Targets { w, h, scene_ms, scene_v, seen_v, lens_bg, dust_bg, depth, fg_ms, fg_v, fg_depth, half_a, half_b, out, out_v, readback, padded_row, wide_a, wide_b, wide_h_bg, wide_v_bg, blur_h_bg, blur_v_bg, post_bg }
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
    Marble,
    Foot,
    Shade,
    Pot,
    Leaf,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layer {
    /// wall and floor: they catch shadows but don't cast any
    Back,
    Room,
    Hand,
}

/// What's sharp when you point at nothing: the back row, with the rest a little soft on either side of it.
const REST: f32 = 2.90;
/// How fast things go out of focus, in heights of the picture.
const BLUR: f32 = 0.0145;
/// Motes in the air (as scene.wgsl counts them), and in a puff off a record.
const DUST: u32 = AIR + 90;
const AIR: u32 = 5200;
/// The spots' track: how far from the wall, and how high the lamps are.
const TRACK: (f32, f32) = (-0.66, 2.44);
/// Where the sun crosses the aisle.
const SUN_X: f32 = 2.30;
/// The middle of the wall.
const MIDDLE: f32 = ROW_Y[1];

/// What comes in at the shop's window at this hour, linear.
fn daylight(h: f32) -> [f32; 3] {
    // at night it's the street lamp
    const DAY: [(f32, [f32; 3]); 8] = [
        (0., [3.6, 2.05, 1.02]),
        (5.2, [3.4, 2.0, 1.1]),
        (6.8, [8.0, 4.9, 2.7]),
        (9.0, [12.0, 9.4, 6.4]),
        (15.0, [12.6, 9.4, 5.9]),
        (17.4, [11.5, 6.0, 2.5]),
        (19.0, [3.8, 2.1, 1.15]),
        (20.0, [3.6, 2.05, 1.02]),
    ];
    let h = h.rem_euclid(24.);
    let i = DAY.iter().rposition(|d| d.0 <= h).unwrap_or(0);
    let (a, b) = (DAY[i], *DAY.get(i + 1).unwrap_or(&(24., DAY[0].1)));
    let t = smoothstep(a.0, b.0, h);
    std::array::from_fn(|k| a.1[k] + (b.1[k] - a.1[k]) * t)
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
