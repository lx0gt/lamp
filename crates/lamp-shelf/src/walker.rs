//! LX22 for the "walk" visual: a filmed loop of him walking and nodding, cut out. Which picture is up is decided by the
//! beat, so his head is at its lowest exactly when the beat lands, whatever the song's speed.
type Tex = (wgpu::Texture, wgpu::TextureView);

pub struct Walker {
    /// each picture as a jpeg: the cut-out above, what little light there is on him below
    pictures: Vec<Vec<u8>>,
    /// how far his head moves to the next picture, in picture heights
    moves: Vec<[f32; 2]>,
    /// the pictures where a nod is lowest
    nods: Vec<usize>,
    size: (u32, u32),
    tex: Tex,
    /// the street's fog at four moments, without him and without its lights
    fog: Tex,
    /// which picture each of the two layers holds
    held: [Option<usize>; 2],
    /// nodding all the way down and up as filmed; and what to add so the pictures go on from where they are
    full: bool,
    base: f32,
    was: f32,
    /// how deep the nod goes now, on its way to what's asked
    deep: f32,
}
/// The few others on the sidewalk: five real passers-by, filmed and cut out, sixteen pictures of each. They lie in the
/// last two layers for good, twenty-five to a channel, five across.
const CELL: (u32, u32) = (176, 133);
/// Where in a nod the film should be: he comes up slowly, hangs there, and drops right onto the beat. `fall`: how much of
/// the nod the drop takes.
pub fn snap(x: f32, fall: f32) -> f32 {
    let up = 1. - fall;
    if x < up {
        let t = x / up;
        0.5 * t * t * (3. - 2. * t)
    } else {
        0.5 + 0.5 * ((x - up) / fall).powf(1.6)
    }
}
/// What the shader needs to put him together: the two layers and how far between them, how far he moves there.
#[derive(Clone, Copy, Default)]
pub struct Moment {
    pub first_layer: f32,
    pub between: f32,
    pub go: [f32; 2],
}

impl Walker {
    pub fn new(g: &crate::gpu::Gpu) -> Option<Self> {
        let raw: &[u8] = include_bytes!("viz/walk/him.bin");
        let num = |i: usize| u32::from_le_bytes(raw[i..i + 4].try_into().unwrap());
        let real = |i: usize| f32::from_le_bytes(raw[i..i + 4].try_into().unwrap());
        let (n, w, h, k) = (num(4) as usize, num(8), num(12), num(16) as usize);
        let nods = (0..k).map(|i| num(20 + i * 4) as usize).collect();
        let table = 20 + k * 4;
        let mut at = table + n * 12;
        let (mut pictures, mut moves) = (vec![], vec![]);
        for i in 0..n {
            let t = table + i * 12;
            let len = num(t + 8) as usize;
            moves.push([real(t), real(t + 4)]);
            pictures.push(raw.get(at..at + len)?.to_vec());
            at += len;
        }
        let make = |w, h, layers, format| {
            let t = g.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("lx22"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: layers },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let v = t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
            (t, v)
        };
        let fogs: [&[u8]; 4] = [include_bytes!("viz/walk/fog0.jpg"), include_bytes!("viz/walk/fog1.jpg"), include_bytes!("viz/walk/fog2.jpg"), include_bytes!("viz/walk/fog3.jpg")];
        let fog = make(960, 540, 4, wgpu::TextureFormat::Rgba8Unorm);
        for (i, f) in fogs.iter().enumerate() {
            let f = image::load_from_memory_with_format(f, image::ImageFormat::Jpeg).ok()?.into_rgba8();
            write(g, &fog.0, i, (960, 540), 4, &f);
        }
        let tex = make(w, h, 4, wgpu::TextureFormat::Rg8Unorm);
        folk(g, &tex.0, (w, h))?;
        Some(Self { pictures, moves, nods, size: (w, h), tex, fog, held: [None; 2], full: true, base: 0., was: 0., deep: 1. })
    }
    /// The picture for this many nods since the start (3.5: halfway from the third to the fourth).
    fn place(&self, nods: f32) -> f32 {
        let k = self.nods.len();
        let i = nods.floor().rem_euclid(k as f32) as usize;
        let (a, b) = (self.nods[i], if i + 1 < k { self.nods[i + 1] } else { self.pictures.len() });
        a as f32 + (b - a) as f32 * nods.rem_euclid(1.)
    }
    /// The same with a nod that only goes part of the way down (0: he holds his head still). He goes down and back up
    /// through the same pictures then, as far as it takes.
    fn part(&mut self, nods: f32, amp: f32) -> f32 {
        let (i, x) = (nods.floor(), nods.rem_euclid(1.));
        let went = (nods - self.was).clamp(0., 1.);
        self.deep += (if self.full { 1. } else { amp.clamp(0., 1.) } - self.deep) * (went * 3.).min(1.);
        if i != self.was.floor() {
            // right on the beat both ways show the same picture, so that's where they can change over
            match (self.full, amp > 0.93) {
                (true, false) => (self.full, self.base) = (false, i - 1. + self.base),
                (false, true) if self.deep > 0.96 => (self.full, self.base) = (true, self.base + 1. - i),
                _ => {}
            }
        }
        self.was = nods;
        if self.full {
            return self.place(nods + self.base);
        }
        let down = (2. * x - 1.).abs();
        self.place(self.base + 0.5 + 0.4999 * down * self.deep)
    }
    /// Gets the two pictures around this moment onto the graphics card.
    pub fn at(&mut self, g: &crate::gpu::Gpu, nods: f32, amp: f32, fall: f32) -> Moment {
        let p = self.part(nods.floor() + snap(nods.rem_euclid(1.), fall), amp);
        let n = self.pictures.len();
        let a = p.floor() as usize % n;
        let b = (a + 1) % n;
        let layer = if self.held[1] == Some(a) || self.held[0] == Some(b) { 1 } else { 0 };
        self.put(g, layer, a);
        self.put(g, 1 - layer, b);
        Moment { first_layer: layer as f32, between: p.fract(), go: self.moves[a] }
    }
    fn put(&mut self, g: &crate::gpu::Gpu, layer: usize, i: usize) {
        if self.held[layer] == Some(i) {
            return;
        }
        let Ok(p) = image::load_from_memory_with_format(&self.pictures[i], image::ImageFormat::Jpeg) else { return };
        let p = p.into_luma8();
        let (w, h) = self.size;
        if p.dimensions() != (w, h * 2) {
            return;
        }
        let (cut, light) = p.as_raw().split_at((w * h) as usize);
        let px: Vec<u8> = cut.iter().zip(light).flat_map(|(a, l)| [*a, *l]).collect();
        write(g, &self.tex.0, layer, self.size, 2, &px);
        self.held[layer] = Some(i);
    }
    /// Him, and the fog.
    pub fn views(&self) -> [&wgpu::TextureView; 2] {
        [&self.tex.1, &self.fog.1]
    }
}
fn folk(g: &crate::gpu::Gpu, to: &wgpu::Texture, (w, h): (u32, u32)) -> Option<()> {
    let sheet = image::load_from_memory_with_format(include_bytes!("viz/walk/folk.png"), image::ImageFormat::Png).ok()?.into_luma8();
    let high = CELL.1 * 5;
    for layer in 0..2 {
        let mut px = vec![0u8; (w * h * 2) as usize];
        for (x, y, p) in sheet.enumerate_pixels() {
            let part = y / high;
            if part / 2 == layer && x < w.min(CELL.0 * 5) && y % high < h {
                px[(((y % high) * w + x) * 2 + part % 2) as usize] = p[0];
            }
        }
        write(g, to, 2 + layer as usize, (w, h), 2, &px);
    }
    Some(())
}
pub fn write(g: &crate::gpu::Gpu, to: &wgpu::Texture, layer: usize, (w, h): (u32, u32), bytes: u32, px: &[u8]) {
    g.queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: to, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 }, aspect: wgpu::TextureAspect::All },
        px,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bytes), rows_per_image: Some(h) },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_beat_is_the_bottom_of_a_nod() {
        let Ok(g) = crate::gpu::gpu() else { return };
        let mut w = Walker::new(g).unwrap();
        for i in 0..w.nods.len() * 3 {
            assert_eq!(w.place(i as f32) as usize, w.nods[i % w.nods.len()]);
        }
        // and it never jumps, also where it starts over
        let n = w.pictures.len() as f32;
        let mut was = w.place(0.);
        for i in 1..2000 {
            let p = w.place(i as f32 * 0.01);
            assert!((p - was).rem_euclid(n) < 0.3, "{was} to {p}");
            was = p;
        }
        assert!(w.at(g, 0.5, 1., 0.3).between < 1. && w.held.iter().all(|h| h.is_some()));
        // hardly nodding, not at all, and back to all of it: still no jumps
        let mut was = w.part(0., 1.);
        for i in 1..4000 {
            let amp = [1., 0.4, 0., 0.5, 1.][(i / 800) as usize];
            let amp = if i % 800 < 100 && i >= 800 { let b = [1., 0.4, 0., 0.5, 1.][(i / 800 - 1) as usize]; b + (amp - b) * (i % 800) as f32 / 100. } else { amp };
            let p = w.part(i as f32 * 0.01, amp);
            let d = (p - was).rem_euclid(n);
            assert!(d.min(n - d) < 0.9, "{was} to {p} at {i}");
            was = p;
        }
        // up slowly, down fast, and always down on the beat
        for fall in [0.18, 0.3, 0.42] {
            assert!(snap(0., fall) == 0. && (snap(0.99999, fall) - 1.).abs() < 1e-3 && (snap(1. - fall, fall) - 0.5).abs() < 1e-3);
            assert!((1..1000).all(|i| snap(i as f32 / 1000., fall) >= snap((i - 1) as f32 / 1000., fall)));
        }
        let total: [f32; 2] = w.moves.iter().fold([0.; 2], |a, m| [a[0] + m[0], a[1] + m[1]]);
        assert!(total[0].abs() < 0.002 && total[1].abs() < 0.002, "{total:?}");
    }
}
