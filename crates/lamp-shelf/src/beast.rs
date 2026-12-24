//! Who shows up on the rave's big screen at the biggest moment of a song: a black goat, from the side, looking up.
use crate::gpu::Gpu;

pub struct Beast(wgpu::TextureView);
impl Beast {
    /// red: him; green: him, blurred, for the light creeping round his edges.
    pub fn new(g: &Gpu) -> Option<Self> {
        let p = image::load_from_memory_with_format(include_bytes!("viz/goat.png"), image::ImageFormat::Png).ok()?.into_rgba8();
        let t = g.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("goat"),
            size: wgpu::Extent3d { width: p.width(), height: p.height(), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        crate::walker::write(g, &t, 0, p.dimensions(), 4, &p);
        let v = t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        Some(Self(v))
    }
    pub fn view(&self) -> &wgpu::TextureView {
        &self.0
    }
}
