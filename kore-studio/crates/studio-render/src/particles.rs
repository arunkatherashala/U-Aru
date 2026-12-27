//! Particles as sprites that face the camera (`vs_sprite` in `film.wgsl`).

use studio_core::particles::Sprite;
use studio_core::view::View;

/// The sprites in drawing order: far to near. Added light needs no order.
pub fn ordered(sprites: &[Sprite], view: &View) -> Vec<Sprite> {
    if sprites.iter().all(|s| s[3][1] == 1.0) {
        return sprites.to_vec();
    }
    let ahead = view.forward();
    let mut keys: Vec<u64> = sprites
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let d = ahead.x * s[0][0] + ahead.y * s[0][1] + ahead.z * s[0][2];
            // Bits that sort like the number, turned around; the place in the
            // list decides between equal ones.
            let bits = d.to_bits();
            let sorted = if bits >> 31 == 1 { !bits } else { bits | 1 << 31 };
            u64::from(!sorted) << 32 | i as u64
        })
        .collect();
    keys.sort_unstable();
    keys.iter().map(|k| sprites[(k & 0xFFFF_FFFF) as usize]).collect()
}

/// Instance buffer that grows with the number of particles.
#[derive(Default)]
pub struct SpriteBuffer {
    buffer: Option<wgpu::Buffer>,
}

impl SpriteBuffer {
    pub fn fill(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, sprites: &[Sprite]) -> &wgpu::Buffer {
        let size = size_of_val(sprites) as u64;
        if self.buffer.as_ref().is_none_or(|b| b.size() < size) {
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sprites"),
                size: size.next_power_of_two().max(4096),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let buffer = self.buffer.as_ref().expect("made above");
        queue.write_buffer(buffer, 0, bytemuck::cast_slice(sprites));
        buffer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::testkit::Rng;
    use studio_core::view::OrbitCamera;

    #[test]
    fn far_ones_come_first_and_equal_ones_keep_their_order() {
        let view = OrbitCamera::default().view(1.0);
        let mut r = Rng::new(1);
        let mut all: Vec<Sprite> = (0..500)
            .map(|i| {
                let p = r.vec3(9.0);
                [[p.x, p.y, p.z, i as f32], [0.0; 4], [0.0; 4], [0.0; 4]]
            })
            .collect();
        all.extend_from_within(..100);
        (500..600).for_each(|i| all[i][0][3] = i as f32);
        let depth = |s: &Sprite| view.forward().dot(studio_core::glam::Vec3::new(s[0][0], s[0][1], s[0][2]));
        let out = ordered(&all, &view);
        assert_eq!(out.len(), all.len());
        for w in out.windows(2) {
            let (a, b) = (depth(&w[0]), depth(&w[1]));
            assert!(a > b - 1e-4 && (w[0][0][..3] != w[1][0][..3] || w[0][0][3] < w[1][0][3]), "{a} {b}");
        }
    }
}
