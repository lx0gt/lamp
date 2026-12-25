//! Lyrics that move the way they're sung. Every letter is its own piece of glass: it lights up as the voice passes
//! over it, words lift a little, held and important ones swell and glow letter by letter, and the other lines wait out
//! of focus. Drawn on the graphics card, so it stays smooth.

use crate::gpu::{gpu, Readback};
use bytemuck::{Pod, Zeroable};
use cosmic_text::{Align, Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SubpixelBin, SwashCache, SwashContent, Weight, Wrap};
use std::collections::HashMap;
use std::ops::Range;

/// A word, or a part of one that's sung by itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Word {
    pub text: String,
    pub at: f32,
    pub end: f32,
    /// it belongs to the word before it
    pub glue: bool,
    /// it carries the song: it swells even when it's short
    pub key: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Verse {
    pub at: f32,
    pub end: f32,
    pub words: Vec<Word>,
    /// sung behind it
    pub back: Vec<Word>,
    /// the other singer
    pub right: bool,
    /// in small letters under it: what it means, or how it's said
    pub under: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    /// all of them, the one being sung a little above the middle
    Page,
    /// only the one being sung, over a picture
    Over,
}

/// Letters are drawn this big once and scaled from there.
const RASTER: f32 = 84.;
/// Room round each for blur and glow.
const PAD: u32 = 22;
const SHEET: u32 = 4096;
/// How big the letters under a line are, next to the line's own.
const UNDER: f32 = 0.46;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Quad {
    /// left, top, width, height on the picture
    at: [f32; 4],
    uv: [f32; 4],
    /// how bright before it's sung and after; how far across this letter the light is (0..1 of it), how soft its edge
    lit: [f32; 4],
    /// blur in sheet pixels, glow, 1 for a shadow, which kind of lettering
    look: [f32; 4],
    /// where the letter's line runs across it, in raster pixels from its top; how tall it is there; seconds since it
    /// was sung; a number of its own
    own: [f32; 4],
}

/// What letters are made of, by font. The shader knows them by these numbers.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
enum Kind {
    #[default]
    Light,
    Metal,
    Tube,
    Typed,
    Chalk,
    Spray,
    Torn,
    Dots,
}
fn kind_of(family: &str) -> Kind {
    match family {
        "Unbounded" => Kind::Metal,
        "Tilt Neon" => Kind::Tube,
        "Special Elite" => Kind::Typed,
        "Cabin Sketch" => Kind::Chalk,
        "Permanent Marker" => Kind::Spray,
        "Anton" => Kind::Torn,
        "Jersey 10" => Kind::Dots,
        _ => Kind::Light,
    }
}

#[derive(Clone, Copy)]
struct Cell {
    uv: [f32; 4],
    left: f32,
    top: f32,
    w: f32,
    h: f32,
}

#[derive(Clone)]
struct Letter {
    cell: usize,
    /// its origin, in raster pixels from the top left of the verse
    x: f32,
    y: f32,
    w: f32,
    word: usize,
    /// which of its word's letters
    nth: f32,
    of: f32,
    rtl: bool,
}
#[derive(Clone, Default)]
struct Laid {
    letters: Vec<Letter>,
    /// left and right of each word, and the light's way across it, in raster pixels
    words: Vec<(f32, f32)>,
    w: f32,
    h: f32,
    /// letters that hold on to each other (Arabic) move as one word
    joined: bool,
}

struct Line {
    v: Verse,
    main: Laid,
    back: Laid,
    under: Laid,
    /// a silence before this one long enough for the dots
    rest: Option<(f32, f32)>,
    y: f32,
    vy: f32,
    on: f32,
    /// over a picture: on its way out
    leaving: bool,
    blur: f32,
    dots: f32,
}

pub struct Choir {
    fonts: FontSystem,
    glyphs: SwashCache,
    family: String,
    /// what Arabic is set in
    pub arabic: String,
    cells: Vec<Cell>,
    known: HashMap<cosmic_text::CacheKey, usize>,
    pen: (u32, u32, u32),
    sheet: wgpu::Texture,
    pipe: wgpu::RenderPipeline,
    fin: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    smp: wgpu::Sampler,
    uni: wgpu::Buffer,
    quads: (wgpu::Buffer, usize),
    mid: Option<(wgpu::Texture, wgpu::TextureView)>,
    out: Option<(wgpu::Texture, wgpu::TextureView, Readback)>,
    pub way: Way,
    lines: Vec<Line>,
    /// the picture's size, and how tall a letter is on it
    size: (u32, u32),
    em: f32,
    /// what lamp's glow is made of
    pub colour: [f32; 3],
    /// how big the music is right now, 0..1
    pub energy: f32,
    /// over anything at all, not a picture lamp drew: dark edges round every letter
    pub deep: bool,
    /// scrolled by hand: how far, and for how much longer
    drag: (f32, f32),
    fresh: bool,
    pos: f32,
    /// where each verse is on the picture: top, bottom, its start in the song
    pub spots: Vec<(f32, f32, f32)>,
}

/// Words nobody sings: there all along.
fn said(s: &str) -> Vec<Word> {
    s.split_whitespace().map(|w| Word { text: w.into(), at: -90., end: -89., ..Default::default() }).collect()
}
fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn out(x: f32) -> f32 {
    1. - (1. - x.clamp(0., 1.)).powi(3)
}
/// Up quickly, down slowly, 0 at both ends.
fn swell(x: f32) -> f32 {
    if x <= 0. || x >= 1. { 0. } else if x < 0.42 { ease(0., 0.42, x) } else { 1. - ease(0.42, 1., x) }
}

/// Arabic lettering with the same feel: plain and strong, written by hand, or cut for posters.
fn arabic_for(family: &str) -> &'static str {
    match family {
        "Gochi Hand" | "Pirata One" | "Playfair Display" | "Special Elite" => "Aref Ruqaa",
        "Anton" | "Bebas Neue" | "Permanent Marker" | "Cabin Sketch" => "Changa",
        _ => "Alexandria",
    }
}

impl Choir {
    pub fn new(fonts: &[&'static [u8]]) -> anyhow::Result<Self> {
        let g = gpu()?;
        let d = &g.device;
        let mut fs = FontSystem::new();
        for f in fonts {
            fs.db_mut().load_font_data(f.to_vec());
        }
        let sm = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("lyrics"), source: wgpu::ShaderSource::Wgsl(concat!(include_str!("full.wgsl"), include_str!("verse.wgsl")).into()) });
        let sheet = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("letters"),
            size: wgpu::Extent3d { width: SHEET, height: SHEET, depth_or_array_layers: 1 },
            mip_level_count: 4,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let vis = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lyrics"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: vis, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: vis, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: vis, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("lyrics"), bind_group_layouts: &[&bgl], push_constant_ranges: &[] });
        let make = |vs: &str, fsn: &str, bufs: &[wgpu::VertexBufferLayout], format, blend| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("lyrics"),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &sm, entry_point: Some(vs), compilation_options: Default::default(), buffers: bufs },
                fragment: Some(wgpu::FragmentState { module: &sm, entry_point: Some(fsn), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })] }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4];
        let vb = wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Quad>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &attrs };
        let pipe = make("vs", "fs", &[vb], wgpu::TextureFormat::Rgba16Float, // the brighter one wins: letters that overlap, as Arabic's do where they join, don't add up to a seam
            Some({
                let c = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Max };
                wgpu::BlendState { color: c, alpha: c }
            }));
        let fin = make("vs_full", "fs_end", &[], wgpu::TextureFormat::Bgra8Unorm, None);
        let smp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let uni = d.create_buffer(&wgpu::BufferDescriptor { label: Some("lyrics"), size: 48, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let quads = (Self::room(256)?, 256);
        Ok(Self {
            fonts: fs,
            glyphs: SwashCache::new(),
            family: "Inter".into(),
            arabic: arabic_for("Inter").into(),
            cells: vec![],
            known: HashMap::new(),
            pen: (1, 1, 0),
            sheet,
            pipe,
            fin,
            bgl,
            smp,
            uni,
            quads,
            mid: None,
            out: None,
            way: Way::Page,
            lines: vec![],
            size: (640, 640),
            em: 34.,
            colour: [1.; 3],
            energy: 0.,
            deep: false,
            drag: (0., 0.),
            fresh: true,
            pos: 0.,
            spots: vec![],
        })
    }
    fn room(n: usize) -> anyhow::Result<wgpu::Buffer> {
        Ok(gpu()?.device.create_buffer(&wgpu::BufferDescriptor { label: Some("letters"), size: (n * std::mem::size_of::<Quad>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }))
    }

    pub fn set(&mut self, verses: Vec<Verse>) {
        let mut was = 0.;
        self.lines = verses
            .into_iter()
            .map(|v| {
                let rest = (v.at - was > 6.).then_some((was + 0.4, v.at - 0.3));
                was = v.end.max(was);
                Line { v, main: Laid::default(), back: Laid::default(), under: Laid::default(), rest, y: 0., vy: 0., on: 0., leaving: false, blur: 0., dots: 0. }
            })
            .collect();
        self.drag = (0., 0.);
        self.lay_out();
    }
    pub fn set_font(&mut self, family: &str) {
        if self.family != family {
            self.family = family.into();
            self.arabic = arabic_for(family).into();
            self.lay_out();
        }
    }
    /// `em`: how tall a letter is, in the picture's pixels.
    pub fn set_size(&mut self, w: u32, h: u32, em: f32) {
        if (self.size, self.em) != ((w, h), em) && w > 0 && h > 0 {
            let again = self.size.0 != w || self.em != em;
            (self.size, self.em) = ((w, h), em);
            if again {
                self.lay_out();
            }
        }
    }
    pub fn set_way(&mut self, way: Way) {
        if self.way != way {
            self.way = way;
            self.lay_out();
        }
    }
    /// The wheel: look around by hand. It goes back to the singing by itself.
    pub fn scroll(&mut self, by: f32) {
        self.drag = (self.drag.0 + by, 3.5);
    }
    pub fn let_go(&mut self) {
        self.drag.1 = 0.;
    }

    fn lay_out(&mut self) {
        let room = self.size.0 as f32 / self.em * RASTER;
        let wide = match self.way {
            Way::Page => room * 0.90,
            Way::Over => room * 0.88,
        };
        let middle = self.way == Way::Over;
        let mut lines = std::mem::take(&mut self.lines);
        // a sheet with letters of many songs on it is started over, so the next song's have room
        if self.pen.1 > SHEET / 2 {
            self.pen = (1, 1, 0);
            self.known.clear();
            self.cells.clear();
        }
        for l in &mut lines {
            let right = l.v.right && !middle;
            l.main = self.lay(&l.v.words, wide, right, middle, false);
            l.under = if l.v.under.is_empty() { Laid::default() } else { self.lay(&said(&l.v.under), wide / UNDER, right, middle, true) };
            l.back = if l.v.back.is_empty() || middle { Laid::default() } else { self.lay(&l.v.back, wide / 0.62, right, false, false) };
        }
        self.lines = lines;
        self.fresh = true;
    }
    fn lay(&mut self, words: &[Word], wide: f32, right: bool, middle: bool, small: bool) -> Laid {
        let mut text = String::new();
        let mut spans: Vec<Range<usize>> = Vec::new();
        for (i, w) in words.iter().enumerate() {
            if i > 0 && !w.glue {
                text.push(' ');
            }
            let a = text.len();
            text.push_str(&w.text);
            spans.push(a..text.len());
        }
        let high = RASTER * 1.20;
        let mut b = Buffer::new(&mut self.fonts, Metrics::new(RASTER, high));
        {
            let mut b = b.borrow_with(&mut self.fonts);
            b.set_wrap(Wrap::WordOrGlyph);
            b.set_size(Some(wide), None);
            let bold = !matches!(self.family.as_str(), "Gochi Hand" | "Anton" | "Bebas Neue" | "Special Elite" | "Tilt Neon" | "Permanent Marker" | "Jersey 10" | "Pirata One" | "Playfair Display");
            let base = Attrs::new();
            let mut a = base.clone().family(Family::Name(if small { "Inter" } else { &self.family })).weight(if small { Weight::MEDIUM } else if bold { Weight::BOLD } else if self.family == "Playfair Display" { Weight::MEDIUM } else { Weight::NORMAL });
            if self.family == "Playfair Display" && !small {
                a = a.style(cosmic_text::Style::Italic);
            }
            // Arabic gets lettering drawn for it, whatever the rest is in
            let arabic = |c: char| matches!(c, '\u{600}'..='\u{6ff}' | '\u{750}'..='\u{77f}' | '\u{8a0}'..='\u{8ff}' | '\u{fb50}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}');
            let ar = base.family(Family::Name(if small { "Alexandria" } else { &self.arabic })).weight(if small { Weight::MEDIUM } else { Weight::BOLD });
            let mut parts: Vec<(&str, Attrs)> = vec![];
            let (mut from, mut is) = (0, None);
            for (i, c) in text.char_indices() {
                // spaces and commas go with what's before them
                let now = if c.is_alphabetic() || arabic(c) { Some(arabic(c)) } else { is };
                if is.is_some() && now != is {
                    parts.push((&text[from..i], if is == Some(true) { ar.clone() } else { a.clone() }));
                    from = i;
                }
                is = now;
            }
            parts.push((&text[from..], if is == Some(true) { ar } else { a.clone() }));
            b.set_rich_text(parts, &a, Shaping::Advanced, middle.then_some(Align::Center));
            b.shape_until_scroll(true);
        }
        let mut l = Laid { words: vec![(f32::MAX, f32::MIN); words.len()], joined: text.chars().any(|c| ('\u{600}'..'\u{8ff}').contains(&c) || ('\u{fb50}'..'\u{feff}').contains(&c) || ('\u{900}'..'\u{dff}').contains(&c)), ..Default::default() };
        let mut found = vec![];
        for run in b.layout_runs() {
            let shift = match () {
                _ if middle => 0.,
                _ if right && !run.rtl => wide - run.line_w,
                _ if right && run.rtl => run.line_w - wide,
                // small ones stay under the line they belong to, whichever way they're read
                _ if small && run.rtl => run.line_w - wide,
                _ => 0.,
            };
            for g in run.glyphs.iter() {
                let Some(word) = spans.iter().position(|s| g.start < s.end && g.end > s.start) else { continue };
                let mut key = g.physical((0., 0.), 1.).cache_key;
                (key.x_bin, key.y_bin) = (SubpixelBin::Zero, SubpixelBin::Zero);
                found.push((key, g.x + shift + RASTER * g.x_offset, run.line_y + g.y - RASTER * g.y_offset, g.w, word, g.level.is_rtl(), g.start));
                let w = &mut l.words[word];
                *w = (w.0.min(g.x + shift), w.1.max(g.x + shift + g.w));
                l.w = l.w.max(g.x + shift + g.w);
            }
            l.h = l.h.max(run.line_top + high);
        }
        let mut count = vec![0f32; words.len()];
        for f in &found {
            count[f.4] += 1.;
        }
        let mut seen = vec![0f32; words.len()];
        found.sort_by_key(|f| f.6);
        for (key, x, y, w, word, rtl, _) in found {
            let nth = seen[word];
            seen[word] += 1.;
            if let Some(cell) = self.cell(key) {
                l.letters.push(Letter { cell, x, y, w, word, nth, of: count[word], rtl });
            }
        }
        l
    }
    /// This letter's place on the sheet, drawn there the first time.
    fn cell(&mut self, key: cosmic_text::CacheKey) -> Option<usize> {
        if let Some(c) = self.known.get(&key) {
            return Some(*c);
        }
        let i = self.glyphs.get_image_uncached(&mut self.fonts, key)?;
        let (w, h) = (i.placement.width, i.placement.height);
        if w == 0 || h == 0 {
            return None;
        }
        let (tw, th) = ((w + PAD * 2).div_ceil(8) * 8, (h + PAD * 2).div_ceil(8) * 8);
        if self.pen.0 + tw > SHEET {
            self.pen = (0, self.pen.1 + self.pen.2, 0);
        }
        let at = (self.pen.0.div_ceil(8) * 8, self.pen.1.div_ceil(8) * 8);
        if at.0 + tw > SHEET || at.1 + th > SHEET {
            return None; // a sheet holds some four hundred letters: more than any one song uses
        }
        self.pen = (at.0 + tw, self.pen.1, self.pen.2.max(th + 8));
        let mut px = vec![0u8; (tw * th) as usize];
        for y in 0..h {
            for x in 0..w {
                let k = (y * w + x) as usize;
                let v = match i.content {
                    SwashContent::Mask => i.data[k],
                    _ => i.data[k * 4 + 3],
                };
                px[((y + PAD) * tw + x + PAD) as usize] = v;
            }
        }
        let g = gpu().ok()?;
        let (mut lw, mut lh) = (tw, th);
        for m in 0..4 {
            g.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.sheet, mip_level: m, origin: wgpu::Origin3d { x: at.0 >> m, y: at.1 >> m, z: 0 }, aspect: wgpu::TextureAspect::All },
                &px,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(lw), rows_per_image: Some(lh) },
                wgpu::Extent3d { width: lw, height: lh, depth_or_array_layers: 1 },
            );
            let (hw, hh) = (lw / 2, lh / 2);
            px = (0..hh).flat_map(|y| (0..hw).map(move |x| (x, y))).map(|(x, y)| { let p = |a: u32, b: u32| px[((y * 2 + b) * lw + x * 2 + a) as usize] as u32; ((p(0, 0) + p(1, 0) + p(0, 1) + p(1, 1) + 2) / 4) as u8 }).collect();
            (lw, lh) = (hw, hh);
        }
        let s = SHEET as f32;
        self.cells.push(Cell { uv: [at.0 as f32 / s, at.1 as f32 / s, tw as f32 / s, th as f32 / s], left: i.placement.left as f32 - PAD as f32, top: -(i.placement.top as f32) - PAD as f32, w: tw as f32, h: th as f32 });
        self.known.insert(key, self.cells.len() - 1);
        Some(self.cells.len() - 1)
    }

    /// Move on to `pos` seconds into the song. True while anything can still be seen moving.
    pub fn step(&mut self, pos: f32, dt: f32, playing: bool) -> bool {
        let dt = dt.clamp(0.0005, 0.05);
        let jumped = (pos - self.pos).abs() > 1.5;
        self.pos = pos;
        self.drag.1 -= dt;
        let free = self.drag.1 > 0.;
        if !free {
            self.drag.0 = 0.;
        }
        // it has been sung until the next one starts, unless there's a long rest
        let now = self.lines.iter().rposition(|l| pos >= l.v.at - 0.12);
        let k = self.em / RASTER;
        let gap = self.em * 0.62;
        let mut moving = playing || free;
        let mut y = 0.;
        let mut want = Vec::with_capacity(self.lines.len());
        // over a picture there's room for one: it's gone before the next one comes
        let starts: Vec<f32> = self.lines.iter().map(|l| l.v.at).collect();
        let alone = |i: usize, all: &[Line]| !all.iter().enumerate().any(|(j, l)| j != i && l.on > 0.02);
        let free_: Vec<bool> = if self.way == Way::Over { (0..self.lines.len()).map(|i| Some(i) == now && alone(i, &self.lines)).collect() } else { vec![] };
        for (i, l) in self.lines.iter_mut().enumerate() {
            let dots = l.rest.is_some_and(|(a, b)| pos > a && pos < b) as u8 as f32;
            l.dots += (dots - l.dots) * (1. - (-dt * if dots > l.dots { 6. } else { 9. }).exp());
            y += l.dots * self.em * 1.5;
            want.push(y);
            let singing = l.v.at - 0.12 <= pos && (Some(i) == now || pos < l.v.end + 0.15);
            let on = singing as u8 as f32 * if Some(i) == now && pos > l.v.end + 2.5 { 0. } else { 1. };
            if self.way == Way::Over {
                let next = starts.get(i + 1).map_or(f32::MAX, |n| (n - 0.17).max(l.v.at + 0.25));
                let on = on > 0. && Some(i) == now && pos < next;
                l.leaving = !on;
                l.on = if !on { (l.on - dt / 0.14).max(0.) } else if free_[i] { (l.on + dt / 0.20).min(1.) } else { l.on };
                moving |= l.on > 0. && l.on < 1.;
            }
            let on = if self.way == Way::Over { l.on } else { on };
            l.on += (on - l.on) * (1. - (-dt * if on > l.on { 9. } else { 4.5 }).exp());
            moving |= (on - l.on).abs() > 0.01 || (dots - l.dots).abs() > 0.01;
            // behind it, sung lines need more room than waiting ones
            y += l.main.h * k + l.under.h * k * UNDER + if l.back.letters.is_empty() { 0. } else { l.back.h * k * 0.62 * l.on.max(0.0) } + gap;
        }
        let total = y;
        let target = now.unwrap_or(0);
        let resting = self.lines.get(target + 1).is_some_and(|l| l.dots > 0.5) || (now.is_none() && self.lines.first().is_some_and(|l| l.dots > 0.5));
        let line_y = want.get(target).copied().unwrap_or(0.) + if now.is_none() { -self.em * 0.8 } else if resting { (self.lines[target].main.h + self.lines[target].under.h * UNDER) * k + gap } else { 0. };
        let h = self.size.1 as f32;
        let from = h * 0.34;
        self.drag.0 = self.drag.0.clamp(line_y - total, line_y);
        self.spots.clear();
        for (i, l) in self.lines.iter_mut().enumerate() {
            let to = from + want[i] - line_y + self.drag.0;
            if self.fresh || jumped && (l.y - to).abs() > h * 2. {
                (l.y, l.vy) = (to, 0.);
            }
            // the ones below follow a little later, like cloth being pulled
            let far = i as f32 - target as f32;
            let w = if free { 26. } else { 10.5 / (1. + 0.085 * far.clamp(0., 9.)) };
            let n = (dt / 0.006).ceil();
            for _ in 0..n as u32 {
                l.vy += ((to - l.y) * w * w - 1.86 * w * l.vy) * dt / n;
                l.y += l.vy * dt / n;
            }
            if (l.y - to).abs() < 0.15 && l.vy.abs() < 1. {
                (l.y, l.vy) = (to, 0.);
            } else {
                moving |= l.y > -h && l.y < h * 2.;
            }
            let blur = if free { 0. } else { (far.abs() - l.on).clamp(0., 5.) * 1.9 * (1. - l.on) };
            l.blur += (blur - l.blur) * (1. - (-dt * 7.).exp());
            moving |= (blur - l.blur).abs() > 0.05;
            let tall = (l.main.h + l.under.h * UNDER) * k;
            if l.y < h && l.y + tall > 0. && !l.v.words.is_empty() {
                self.spots.push((l.y - gap * 0.4, l.y + tall + gap * 0.4, l.v.at));
            }
        }
        self.fresh = false;
        moving
    }

    fn write(&self, quads: &mut Vec<Quad>, laid: &Laid, words: &[Word], x: f32, y: f32, scale: f32, on: f32, blur: f32, alpha: f32) {
        let k = scale / RASTER;
        let em = scale;
        let over = self.way == Way::Over;
        let kind = if em < self.em * 0.7 { Kind::Light } else { kind_of(&self.family) };
        // these come out letter by letter and then stay put, like the real thing
        let struck = matches!(kind, Kind::Typed | Kind::Dots);
        let (dim, full) = (0.36 + 0.08 * on, 0.36 + 0.64 * on);
        let (dim, full) = if over { (if self.deep { 0.76 } else { 0.52 }, 1.) } else { (dim, full) };
        let dim = match kind {
            Kind::Typed if !self.deep => dim * if on > 0.02 { 0.42 } else { 1. },
            Kind::Tube => dim * 0.62,
            _ => dim,
        };
        for l in &laid.letters {
            let (Some(w), c) = (words.get(l.word), self.cells[l.cell]) else { continue };
            // a word is all its parts: they swell together
            let dur = (w.end - w.at).max(0.05);
            let t = self.pos - w.at;
            let soft = RASTER * 0.55;
            let (a, b) = laid.words[l.word];
            let done = (t / dur).clamp(0., 1.);
            // the light runs over the word, from the side it's read from
            let edge = if l.rtl { b + soft * 0.5 - (b - a + soft) * done } else { a - soft * 0.5 + (b - a + soft) * done };
            let (gx, gw) = (l.x + c.left, c.w);
            let mut fill = (edge - gx) / gw;
            let mut soft = soft / gw;
            if t <= 0. {
                (fill, soft) = (if l.rtl { 9. } else { -9. }, 1.);
            } else if done >= 1. {
                (fill, soft) = (if l.rtl { -9. } else { 9. }, 1.);
            }
            let mut since = t;
            if struck {
                // when the light would have reached its middle
                let when = dur * (if l.rtl { (b - l.x - l.w * 0.5) / (b - a).max(1.) } else { (l.x + l.w * 0.5 - a) / (b - a).max(1.) }).clamp(0., 0.92);
                since = t - when;
                (fill, soft) = (if (since >= 0.) != l.rtl { 9. } else { -9. }, 1.);
            }
            // it floats up as it's sung, and stays there till the line is over
            let mut dy = if struck { 0. } else { -0.050 * em * out(t / dur.max(0.7)) * on };
            let mut dx = 0.;
            let mut grow = 1.;
            let mut glow = 0.;
            // held notes and the words that matter swell, letter after letter
            let letters = if laid.joined { 1. } else { l.of };
            let nth = if laid.joined { 0. } else { l.nth };
            let held = ease(0.55, 2.2, dur) + if w.key { 0.42 } else { 0. };
            if held > 0.02 && letters <= 14. && on > 0.02 && !struck {
                let held = held.min(1.25) * (1. + 0.35 * self.energy);
                let long = dur.clamp(0.75, 3.2);
                let start = nth / letters * long * 0.42;
                let s = swell((t - start) / (long * 0.95)) * held * on;
                grow += 0.115 * s;
                dx = s * 0.030 * em * (nth - (letters - 1.) * 0.12) * if l.rtl { -1. } else { 1. };
                dy -= s * 0.045 * em;
                glow = s * 0.95;
            } else if t > 0. && !struck {
                // even a short one leaves a little light behind
                glow = swell(t / (dur + 0.45)) * 0.16 * on;
            }
            let (px, py) = (x + (l.x + l.w * 0.5) * k + dx, y + l.y * k + dy);
            // grown round its middle, a third of the way up
            let up = 0.33 * em;
            let at = [px + (c.left - l.w * 0.5) * k * grow, py - up + (c.top * k + up) * grow, c.w * k * grow, c.h * k * grow];
            if at[1] > self.size.1 as f32 || at[1] + at[3] < 0. {
                continue;
            }
            // the light runs the other way in Arabic and Hebrew: negative softness says so
            let soft = if l.rtl { -soft } else { soft };
            if over && self.deep {
                // whatever is behind, a white page too: a dark edge all round
                for (blur_, a, down) in [(13., 0.95, 0.03), (6., 0.95, 0.02), (2.6, 0.95, 0.01)] {
                    quads.push(Quad { at: [at[0], at[1] + down * em, at[2], at[3]], uv: c.uv, lit: [a * alpha, a * alpha, 9., 1.], look: [blur_ + blur, 0., 1., 0.], own: [0.; 4] });
                }
            } else if over {
                quads.push(Quad { at: [at[0], at[1] + 0.035 * em, at[2], at[3]], uv: c.uv, lit: [0.62 * alpha, 0.62 * alpha, 9., 1.], look: [6.5 + blur, 0., 1., 0.], own: [0.; 4] });
            }
            quads.push(Quad { at, uv: c.uv, lit: [dim * alpha, full * alpha, fill, soft], look: [blur, glow * alpha, 0., kind as u32 as f32], own: [-c.top, c.h, since, (l.x * 0.37 + l.y * 0.11 + l.word as f32 * 7.3).rem_euclid(97.)] });
        }
    }

    /// Straight-alpha BGRA, as big as `set_size` said.
    pub fn draw(&mut self) -> anyhow::Result<Vec<u8>> {
        let g = gpu()?;
        let mut q: Vec<Quad> = Vec::with_capacity(800);
        let k = self.em / RASTER;
        let h = self.size.1 as f32;
        for l in &self.lines {
            match self.way {
                Way::Page => {
                    if l.y > h || l.y + (l.main.h + l.back.h + l.under.h * UNDER) * k < -self.em {
                        continue;
                    }
                    // lines fade out toward the top and bottom of the page
                    let mid = l.y + l.main.h * k * 0.5;
                    let melt = ease(0., h * 0.10, mid + l.main.h * k * 0.3) * ease(0., h * 0.16, h - mid);
                    // a line that isn't sung is a touch smaller
                    let s = 0.965 + 0.035 * l.on;
                    let side = if l.v.right { self.size.0 as f32 * (1. - s) * 0.93 } else { 0. };
                    let x = self.em * 0.25 + side;
                    self.write(&mut q, &l.main, &l.v.words, x, l.y + l.main.h * k * (1. - s) * 0.5, self.em * s, l.on, l.blur, melt);
                    if !l.under.letters.is_empty() {
                        self.write(&mut q, &l.under, &said(&l.v.under), x + self.em * 0.03, l.y + l.main.h * k * (1. + s) * 0.5 - self.em * 0.04, self.em * UNDER * s, l.on, l.blur * 0.8, melt * (0.62 + 0.10 * l.on));
                    }
                    if !l.back.letters.is_empty() && l.on > 0.02 {
                        self.write(&mut q, &l.back, &l.v.back, x, l.y + (l.main.h + l.under.h * UNDER) * k - self.em * 0.02, self.em * 0.62 * s, l.on, l.blur + (1. - l.on) * 6., melt * l.on * 0.72);
                    }
                }
                Way::Over => {
                    if l.on < 0.01 {
                        continue;
                    }
                    // comes up out of a blur, and leaves the same way
                    let gone = l.leaving;
                    let off = (1. - out(l.on)) * self.em * if gone { -0.30 } else { 0.30 };
                    let x = (self.size.0 as f32 - self.size.0 as f32 * 0.88) * 0.5;
                    let low = l.under.h * k * UNDER;
                    if low > 0. {
                        self.write(&mut q, &l.under, &said(&l.v.under), x, h - low - self.em * 0.22 + off, self.em * UNDER, 1., (1. - l.on) * 9., out(l.on) * 0.85);
                    }
                    let y = h - l.main.h * k - low - self.em * if low > 0. { 0.20 } else { 0.30 } + off;
                    self.write(&mut q, &l.main, &l.v.words, x, y, self.em, 1., (1. - l.on) * 9., out(l.on));
                }
            }
            // three dots breathe through a long silence, one after another
            if let (Some((a, b)), Way::Page) = (l.rest, self.way) {
                if l.dots > 0.02 {
                    let p = ((self.pos - a) / (b - a)).clamp(0., 1.);
                    let left = b - self.pos;
                    let breath = 1. + 0.10 * (self.pos * 2.1).sin() + 0.35 * ease(0.9, 0.3, left) * ease(0., 0.25, left);
                    let y = l.y - self.em * 0.95;
                    for i in 0..3 {
                        let lit = ((p * 3.) - i as f32).clamp(0., 1.);
                        let r = self.em * 0.17 * breath * l.dots * ease(0., 0.2, left);
                        let c = (self.em * (0.52 + 0.56 * i as f32), y);
                        let pad = 3.;
                        q.push(Quad { at: [c.0 - r * pad, c.1 - r * pad, r * 2. * pad, r * 2. * pad], uv: [-1., -1., 2., 2.], lit: [0.30 + 0.65 * lit, 0.30 + 0.65 * lit, 9., 1.], look: [pad, 0.35 * lit * l.dots, 2., 0.], own: [0.; 4] });
                    }
                }
            }
        }
        if q.len() > self.quads.1 {
            let n = q.len().next_power_of_two();
            self.quads = (Self::room(n)?, n);
        }
        g.queue.write_buffer(&self.quads.0, 0, bytemuck::cast_slice(&q));
        let (w, hh) = self.size;
        g.queue.write_buffer(&self.uni, 0, bytemuck::cast_slice(&[w as f32, hh as f32, SHEET as f32, self.em / RASTER, self.colour[0], self.colour[1], self.colour[2], 0., self.pos.rem_euclid(600.), self.energy, self.em, 0.]));
        if self.out.as_ref().is_none_or(|o| (o.0.width(), o.0.height()) != (w, hh)) {
            let tex = |format, usage| {
                let t = g.device.create_texture(&wgpu::TextureDescriptor { label: Some("lyrics"), size: wgpu::Extent3d { width: w, height: hh, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage, view_formats: &[] });
                let v = t.create_view(&Default::default());
                (t, v)
            };
            self.mid = Some(tex(wgpu::TextureFormat::Rgba16Float, wgpu::TextureUsages::TEXTURE_BINDING));
            let (t, v) = tex(wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureUsages::COPY_SRC);
            self.out = Some((t, v, Readback::new(g, w, hh)));
        }
        let (mid, out) = (self.mid.as_ref().unwrap(), self.out.as_ref().unwrap());
        let bind = |t: &wgpu::TextureView| g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lyrics"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uni.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(t) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.smp) },
            ],
        });
        let (letters, whole) = (bind(&self.sheet.create_view(&Default::default())), bind(&mid.1));
        let mut enc = g.device.create_command_encoder(&Default::default());
        for (view, pipe, bg, n) in [(&mid.1, &self.pipe, &letters, q.len() as u32), (&out.1, &self.fin, &whole, 0)] {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lyrics"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_pipeline(pipe);
            rp.set_bind_group(0, bg, &[]);
            if n > 0 {
                rp.set_vertex_buffer(0, self.quads.0.slice(..));
                rp.draw(0..6, 0..n);
            } else if std::ptr::eq(pipe, &self.fin) {
                rp.draw(0..3, 0..1);
            }
        }
        out.2.copy(&mut enc, &out.0);
        g.queue.submit(Some(enc.finish()));
        out.2.read(g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn over_a_picture_theres_only_ever_one_line() {
        let font: &'static [u8] = include_bytes!("../../lamp-app/assets/fonts/Inter_700Bold.ttf");
        let Ok(mut c) = Choir::new(&[font]) else { return };
        c.set_size(900, 200, 40.);
        c.set_way(Way::Over);
        let line = |at: f32, end: f32| Verse { at, end, words: vec![Word { text: "round".into(), at, end, glue: false, key: false }], under: String::new(), back: vec![], right: false };
        // one after another, one before the last is over, and a very quick one
        c.set(vec![line(1., 3.), line(3., 6.), line(5., 8.), line(8., 8.4), line(8.4, 11.)]);
        let mut seen = [0f32; 5];
        for i in 0..(12 * 60) {
            c.step(i as f32 / 60., 1. / 60., true);
            assert!(c.lines.iter().filter(|l| l.on > 0.02).count() < 2, "at {}", i as f32 / 60.);
            for (s, l) in seen.iter_mut().zip(&c.lines) {
                *s = s.max(l.on);
            }
        }
        assert!(seen.iter().all(|s| *s > 0.6), "{seen:?}");
    }
}
