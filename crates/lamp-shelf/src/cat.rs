//! The cat for the "cat" visual: photographed from 72 sides (tools/cat), and how it spins.
use crate::viz::Show;

pub const SHOTS: u32 = 72;
pub struct Cat {
    tex: (wgpu::Texture, wgpu::TextureView),
}
impl Cat {
    pub fn new(g: &crate::gpu::Gpu) -> Option<Self> {
        // every picture as a jpeg: colours above, the cut-out below
        let raw: &[u8] = include_bytes!("viz/cat/cat.bin");
        let num = |i: usize| u32::from_le_bytes(raw[i..i + 4].try_into().unwrap());
        let size = num(0);
        let mut at = 4 + SHOTS as usize * 4;
        let t = g.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("cat"),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: SHOTS },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for i in 0..SHOTS {
            let len = num(4 + i as usize * 4) as usize;
            let p = image::load_from_memory_with_format(raw.get(at..at + len)?, image::ImageFormat::Jpeg).ok()?.into_rgb8();
            at += len;
            if p.dimensions() != (size, size * 2) {
                return None;
            }
            let (rgb, cut) = p.as_raw().split_at((size * size * 3) as usize);
            let px: Vec<u8> = rgb.chunks_exact(3).zip(cut.chunks_exact(3)).flat_map(|(c, a)| [c[0], c[1], c[2], a[0]]).collect();
            crate::walker::write(g, &t, i as usize, (size, size), 4, &px);
        }
        let v = t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        Some(Self { tex: (t, v) })
    }
    pub fn view(&self) -> &wgpu::TextureView {
        &self.tex.1
    }
}

/// How it's doing.
#[derive(Clone, Debug, Default)]
pub struct Spin {
    /// turns up to the last beat; always whole, and a whole number looks at you
    pub turns: f32,
    /// turns a second
    pub speed: f32,
    /// whole turns until the next beat
    each: f32,
    /// beats, followed smoothly
    clock: f32,
    pub wild: f32,
    pub many: f32,
    pub ring: f32,
    pub punch: f32,
    pub hop: f32,
    squash: f32,
}
impl Spin {
    pub fn step(&mut self, dt: f32, sho: &Show, pulse: f32, on: f32) {
        let f = |k: f32| 1. - (-dt * k).exp();
        let s = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) };
        let e = sho.energy * on;
        // it starts all at once and takes a moment to calm down
        let want = s(0.34, 0.52, e);
        self.wild += (want - self.wild) * f(if want > self.wild { 9. } else { 2.2 });
        let want = s(0.50, 0.85, e);
        self.many += (want - self.many) * f(if want > self.many { 0.9 } else { 2.5 });
        let off = sho.count + sho.phase - self.clock;
        let off = off - off.round();
        let was = self.clock;
        self.clock += dt * on * sho.bpm / 60. * (1. + (off * 1.8).clamp(-0.6, 0.7));
        if self.clock.floor() > was.floor() {
            self.turns = (self.turns + self.each) % 512.;
            // more than three turns a second is only a blur, and hard on the eyes
            let most = (3.0 * 60. / sho.bpm).floor().max(1.);
            self.each = if self.wild < 0.35 { 0. } else { (1. + 2.2 * s(0.46, 0.90, e)).floor().min(most) };
        }
        self.speed = self.each * sho.bpm / 60. * (1. - 0.72 * (self.clock.fract() * std::f32::consts::TAU).cos()) * on;
        self.ring += dt * on * (0.10 + 0.55 * e) * (1. + pulse);
        self.punch += (pulse * self.wild - self.punch) * f(if pulse * self.wild > self.punch { 40. } else { 9. });
        // up off the floor after the beat, down before the next one
        let ph = self.clock.fract();
        self.hop = 4. * ph * (1. - ph) * (0.10 + 0.90 * self.wild) * on * s(0.10, 0.25, sho.energy);
        // flat when it lands, long on the way up
        self.squash = (0.10 * (-ph * 9.).exp() - 0.05 * (ph * std::f32::consts::PI).sin()) * (0.2 + 0.8 * self.wild);
    }
    /// For the shader: road and gait.
    pub fn numbers(&self) -> [[f32; 4]; 2] {
        [[self.turns + self.each * self.part(), self.speed, self.wild, self.many], [self.hop, self.squash, self.ring, self.punch]]
    }
    /// How far through this beat's turns: slow past the front, quick round the back.
    fn part(&self) -> f32 {
        let p = self.clock.fract();
        p - 0.115 * (p * std::f32::consts::TAU).sin()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_looks_at_you_on_every_beat_and_never_jumps() {
        let (mut sho, mut c, mut due, dt) = (Show::default(), Spin::default(), 0f32, 1. / 60.);
        let (mut was, mut seen) = (0f32, 0f32);
        for i in 0..60 * 30 {
            due -= dt;
            if due <= 0. {
                sho.beat();
                due += 60. / 128.;
            }
            sho.size = if i < 600 { 0.2 } else { 0.9 };
            sho.step(dt, 1., 1., true);
            c.step(dt, &sho, 0., 1.);
            let [[turns, speed, ..], _] = c.numbers();
            let went = (turns - was).rem_euclid(1.);
            assert!(went < 0.16 || went > 0.999, "{went} of a turn in one picture");
            assert!(i > 600 || turns == 0., "it should stand still while it's quiet");
            seen = seen.max(speed);
            was = turns;
            if c.clock.fract() < 0.02 {
                assert!((turns - turns.round()).abs() < 0.06, "{turns}");
            }
        }
        assert!(seen > 2., "{seen}");
    }
}
