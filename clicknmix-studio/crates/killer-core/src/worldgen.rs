//! Procedural cities + world streaming (K Studios items 68, 72).
//!
//! City: seeded block grid, 2x2 lots per block, building height
//! falls off from downtown, some lots become parks. Streaming:
//! chunk grid around the camera with load/unload deltas and
//! hysteresis so border movement does not thrash. Road networks,
//! interiors and async IO are still pending.

use crate::math::Vec3;
use crate::scene::{Color, Material, Mesh, Node};
use std::collections::HashSet;

fn hash01(seed: u64, a: i32, b: i32, c: i32) -> f32 {
    let mut x = seed ^ (a as u64).wrapping_mul(0x9E3779B97F4A7C15)
        ^ (b as u64).wrapping_mul(0xC2B2AE3D27D4EB4F)
        ^ (c as u64).wrapping_mul(0x165667B19E3779F9);
    x ^= x >> 29; x = x.wrapping_mul(0xBF58476D1CE4E5B9); x ^= x >> 32;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum District { Downtown, Residential, Park }

#[derive(Clone, Debug, PartialEq)]
pub struct Building {
    pub center: Vec3, // y = height/2
    pub size: Vec3,
    pub floors: u32,
    pub district: District,
}

#[derive(Clone, Debug)]
pub struct City {
    pub buildings: Vec<Building>,
    pub parks: usize,
    pub block_size: f32,
    pub blocks: (usize, usize),
}
impl City {
    pub fn generate(seed: u64, blocks_x: usize, blocks_z: usize,
                    block_size: f32) -> Self {
        let mut buildings = Vec::new();
        let mut parks = 0;
        let (cx, cz) = ((blocks_x as f32 - 1.0) * 0.5, (blocks_z as f32 - 1.0) * 0.5);
        let max_dist = (cx * cx + cz * cz).sqrt().max(1.0);
        for bx in 0..blocks_x { for bz in 0..blocks_z {
            let dist = (((bx as f32 - cx).powi(2) + (bz as f32 - cz).powi(2)).sqrt()
                / max_dist).clamp(0.0, 1.0);
            for lot in 0..4 {
                let (lx, lz) = ((lot % 2) as f32, (lot / 2) as f32);
                let h = hash01(seed, bx as i32, bz as i32, lot);
                if h < 0.08 { parks += 1; continue; } // park lot
                let downtown = dist < 0.35;
                let height = if downtown {
                    18.0 + h * 55.0 * (1.0 - dist)
                } else {
                    6.0 + h * 16.0 * (1.0 - dist * 0.6)
                };
                let footprint = block_size * (0.30 + 0.12 * hash01(seed, bx as i32, bz as i32, lot + 9));
                let x = (bx as f32 - cx) * block_size
                    + (lx - 0.5) * block_size * 0.5;
                let z = (bz as f32 - cz) * block_size
                    + (lz - 0.5) * block_size * 0.5;
                buildings.push(Building {
                    center: Vec3::new(x, height * 0.5, z),
                    size: Vec3::new(footprint, height, footprint),
                    floors: (height / 3.2).round().max(1.0) as u32,
                    district: if downtown { District::Downtown }
                              else { District::Residential },
                });
            }
        }}
        Self { buildings, parks, block_size, blocks: (blocks_x, blocks_z) }
    }
    pub fn avg_height(&self, district: District) -> f32 {
        let sel: Vec<f32> = self.buildings.iter()
            .filter(|b| b.district == district).map(|b| b.size.y).collect();
        if sel.is_empty() { 0.0 } else { sel.iter().sum::<f32>() / sel.len() as f32 }
    }
    pub fn to_node(&self, name: &str) -> Node {
        let mut root = Node::new(name);
        for (i, b) in self.buildings.iter().enumerate() {
            let shade = 0.45 + 0.4 * hash01(7, i as i32, 0, 0);
            let color = match b.district {
                District::Downtown => Color::rgb(shade * 0.8, shade * 0.85, shade),
                _ => Color::rgb(shade * 0.72, shade * 0.78, shade * 0.95), // VQ3.5 cool night slate, was warm beige
            };
            root.children.push(
                Node::new(&format!("Building{i}"))
                    .with_mesh(Mesh::box_mesh(b.size), Material::matte(color))
                    .at(b.center));
        }
        root
    }
}

// ------------------------------------------------------------ streaming

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkCoord(pub i32, pub i32);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StreamDelta {
    /// Chunks to load, nearest first.
    pub load: Vec<ChunkCoord>,
    pub unload: Vec<ChunkCoord>,
}

#[derive(Clone, Debug)]
pub struct WorldStreamer {
    pub chunk_size: f32,
    pub load_radius: i32, // in chunks
    pub loaded: HashSet<ChunkCoord>,
}
impl WorldStreamer {
    pub fn new(chunk_size: f32, load_radius: i32) -> Self {
        Self { chunk_size: chunk_size.max(1.0),
               load_radius: load_radius.max(0), loaded: HashSet::new() }
    }
    pub fn chunk_of(&self, pos: Vec3) -> ChunkCoord {
        ChunkCoord((pos.x / self.chunk_size).floor() as i32,
                   (pos.z / self.chunk_size).floor() as i32)
    }
    /// Update around the camera. Unload radius is load+1
    /// (hysteresis). Returns what changed.
    pub fn update(&mut self, camera: Vec3) -> StreamDelta {
        let centre = self.chunk_of(camera);
        let r = self.load_radius;
        let mut want: Vec<(i32, ChunkCoord)> = Vec::new();
        for dx in -r..=r { for dz in -r..=r {
            if dx * dx + dz * dz <= r * r + r { // rounded disc
                want.push((dx * dx + dz * dz,
                           ChunkCoord(centre.0 + dx, centre.1 + dz)));
            }
        }}
        want.sort();
        let mut delta = StreamDelta::default();
        for (_, c) in &want {
            if self.loaded.insert(*c) { delta.load.push(*c); }
        }
        let unload_r2 = (r + 1) * (r + 1) + (r + 1);
        let stale: Vec<ChunkCoord> = self.loaded.iter().copied()
            .filter(|c| {
                let (dx, dz) = (c.0 - centre.0, c.1 - centre.1);
                dx * dx + dz * dz > unload_r2
            }).collect();
        for c in stale {
            self.loaded.remove(&c);
            delta.unload.push(c);
        }
        delta.unload.sort();
        delta
    }
    pub fn loaded_count(&self) -> usize { self.loaded.len() }
    /// Rough resident memory estimate at `mb_per_chunk`.
    pub fn memory_mb(&self, mb_per_chunk: f32) -> f32 {
        self.loaded.len() as f32 * mb_per_chunk
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn city_deterministic_downtown_taller() {
        let a = City::generate(42, 9, 9, 40.0);
        let b = City::generate(42, 9, 9, 40.0);
        assert_eq!(a.buildings.len(), b.buildings.len());
        assert_eq!(a.buildings[0], b.buildings[0]);
        assert!(a.buildings.len() + a.parks == 9 * 9 * 4);
        assert!(a.avg_height(District::Downtown)
                > a.avg_height(District::Residential) + 5.0,
                "downtown {} residential {}",
                a.avg_height(District::Downtown), a.avg_height(District::Residential));
        assert!(a.buildings.iter().all(|b| b.floors >= 1 && b.size.y > 3.0));
        let node = a.to_node("City");
        assert_eq!(node.children.len(), a.buildings.len());
        let other = City::generate(43, 9, 9, 40.0);
        assert_ne!(a.buildings[5].size.y, other.buildings[5].size.y);
    }
    #[test]
    fn streaming_load_unload_hysteresis() {
        let mut s = WorldStreamer::new(100.0, 2);
        let d = s.update(Vec3::new(50.0, 0.0, 50.0));
        assert!(!d.load.is_empty() && d.unload.is_empty());
        assert_eq!(d.load[0], ChunkCoord(0, 0)); // nearest first
        let count = s.loaded_count();
        // Small move inside the chunk: nothing changes.
        let d2 = s.update(Vec3::new(60.0, 0.0, 40.0));
        assert!(d2.load.is_empty() && d2.unload.is_empty());
        assert_eq!(s.loaded_count(), count);
        // Teleport far away: old chunks unload, new ones load.
        let d3 = s.update(Vec3::new(5000.0, 0.0, 5000.0));
        assert_eq!(d3.unload.len(), count);
        assert!(!d3.load.is_empty());
        assert!(s.loaded.contains(&ChunkCoord(50, 50)));
        assert!(s.memory_mb(12.0) > 0.0);
    }
}
