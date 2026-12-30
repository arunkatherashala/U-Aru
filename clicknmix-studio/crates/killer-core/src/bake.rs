//! Displacement baking + UDIM workflows (K Studios items 24, 26).
//!
//! Displacement: signed distance from the low mesh to the nearest
//! high-mesh vertex along the low normal, encoded into a texture
//! (0.5 = no displacement), and the matching apply step. UDIM: the
//! standard 1001-based tile numbering with a per-tile texture set
//! sampled/painted by full UV coordinates. Cage/ray baking and
//! tile file naming on disk are still pending.

use crate::scene::{Color, Mesh};
use crate::texture::Texture;
use std::collections::BTreeMap;

/// Standard UDIM tile number for a UV coordinate:
/// 1001 + floor(u) + 10*floor(v). Negative UVs clamp to tile 1001's
/// row/column (documented simplification).
pub fn udim_tile(u: f32, v: f32) -> i32 {
    let tu = u.floor().max(0.0) as i32;
    let tv = v.floor().max(0.0) as i32;
    1001 + tu + tv * 10
}

/// A UDIM texture set: one texture per tile, addressed by full UVs.
#[derive(Clone, Debug)]
pub struct UdimSet {
    pub tile_size: usize,
    pub tiles: BTreeMap<i32, Texture>,
}
impl UdimSet {
    pub fn new(tile_size: usize) -> Self {
        Self { tile_size: tile_size.max(4), tiles: BTreeMap::new() }
    }
    /// Tiles a mesh's UVs touch, sorted.
    pub fn tiles_for_mesh(mesh: &Mesh) -> Vec<i32> {
        let mut set: Vec<i32> = mesh.uvs.iter().map(|uv| udim_tile(uv[0], uv[1])).collect();
        set.sort_unstable(); set.dedup(); set
    }
    pub fn ensure_tile(&mut self, tile: i32) -> &mut Texture {
        let size = self.tile_size;
        self.tiles.entry(tile)
            .or_insert_with(|| Texture::new(size, size, Color::rgb(0.5, 0.5, 0.5)))
    }
    /// Paint at full UV coordinates (creates the tile if needed).
    pub fn paint(&mut self, u: f32, v: f32, radius: f32, color: Color) -> usize {
        let tile = udim_tile(u, v);
        self.ensure_tile(tile)
            .paint_uv(u.fract().abs(), v.fract().abs(), radius, color, 1.0)
    }
    /// Sample at full UVs; untouched tiles read as mid grey.
    pub fn sample(&self, u: f32, v: f32) -> Color {
        match self.tiles.get(&udim_tile(u, v)) {
            Some(t) => t.sample(u.fract().abs(), v.fract().abs()),
            None => Color::rgb(0.5, 0.5, 0.5),
        }
    }
}

/// Bake displacement from `high` onto `low`'s UVs. Encoded value
/// 0.5 + disp/(2*max_dist), clamped. Returns (texture, max |disp|).
pub fn bake_displacement(low: &Mesh, high: &Mesh, w: usize, h: usize,
                         max_dist: f32) -> (Texture, f32) {
    let max_dist = max_dist.max(1e-6);
    let mut tex = Texture::new(w, h, Color::rgb(0.5, 0.5, 0.5));
    let mut worst = 0.0f32;
    for (i, p) in low.positions.iter().enumerate() {
        // Nearest high vertex (brute force; BVH bake is phase 2).
        let mut best: Option<(f32, crate::math::Vec3)> = None;
        for q in &high.positions {
            let d = (*q - *p).length();
            if best.map_or(true, |(bd, _)| d < bd) { best = Some((d, *q)); }
        }
        let Some((_, q)) = best else { continue };
        let n = low.normals.get(i).copied().unwrap_or(crate::math::Vec3::Y);
        let disp = (q - *p).dot(n);
        worst = worst.max(disp.abs());
        let enc = (0.5 + disp / (2.0 * max_dist)).clamp(0.0, 1.0);
        let uv = low.uv(i);
        tex.paint_uv(uv[0], uv[1], 2.5 / w as f32,
                     Color::rgb(enc, enc, enc), 1.0);
    }
    (tex, worst)
}

/// Decode one displacement sample.
pub fn decode_displacement(tex: &Texture, u: f32, v: f32, max_dist: f32) -> f32 {
    (tex.sample(u, v).r - 0.5) * 2.0 * max_dist
}

/// Apply a displacement texture along vertex normals.
/// Returns vertices moved by more than a micron.
pub fn apply_displacement(mesh: &mut Mesh, tex: &Texture,
                          max_dist: f32, scale: f32) -> usize {
    let mut moved = 0;
    for i in 0..mesh.positions.len() {
        let uv = mesh.uv(i);
        let d = decode_displacement(tex, uv[0], uv[1], max_dist) * scale;
        if d.abs() > 1e-6 {
            let n = mesh.normals[i];
            mesh.positions[i] = mesh.positions[i] + n * d;
            moved += 1;
        }
    }
    if moved > 0 { mesh.recompute_smooth_normals(); }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn udim_numbering_standard() {
        assert_eq!(udim_tile(0.2, 0.3), 1001);
        assert_eq!(udim_tile(1.2, 0.3), 1002);
        assert_eq!(udim_tile(0.2, 1.3), 1011);
        assert_eq!(udim_tile(2.9, 2.1), 1023);
    }
    #[test]
    fn udim_tiles_isolated() {
        let mut set = UdimSet::new(32);
        set.paint(0.5, 0.5, 0.2, Color::rgb(1.0, 0.0, 0.0));
        set.paint(1.5, 0.5, 0.2, Color::rgb(0.0, 0.0, 1.0));
        assert_eq!(set.tiles.len(), 2);
        assert!(set.sample(0.5, 0.5).r > 0.9 && set.sample(0.5, 0.5).b < 0.1);
        assert!(set.sample(1.5, 0.5).b > 0.9 && set.sample(1.5, 0.5).r < 0.1);
        // Untouched tile = mid grey.
        assert!((set.sample(3.5, 3.5).r - 0.5).abs() < 1e-6);
        let mut m = Mesh::sphere(1.0, 8, 6);
        m.uvs.iter_mut().for_each(|uv| *uv = [1.5, 0.5]);
        assert_eq!(UdimSet::tiles_for_mesh(&m), vec![1002]);
    }
    #[test]
    fn displacement_bake_and_apply_roundtrip() {
        let low = Mesh::sphere(1.0, 16, 12);
        let high = Mesh::sphere(1.12, 16, 12);
        let (tex, worst) = bake_displacement(&low, &high, 64, 64, 0.25);
        assert!((worst - 0.12).abs() < 0.03, "worst {worst}");
        assert!(tex.pixels.iter().map(|p| p.r).fold(0.0, f32::max) > 0.65);
        let mut copy = low.clone();
        let moved = apply_displacement(&mut copy, &tex, 0.25, 1.0);
        assert!(moved > 20, "moved {moved}");
        let max_r = copy.positions.iter().map(|p| p.length()).fold(0.0, f32::max);
        assert!(max_r > 1.04, "max_r {max_r}");
        // Zero scale = no-op.
        let mut copy2 = low.clone();
        assert_eq!(apply_displacement(&mut copy2, &tex, 0.25, 0.0), 0);
    }
}
