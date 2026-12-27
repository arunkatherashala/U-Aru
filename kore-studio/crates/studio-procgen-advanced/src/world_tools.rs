//! World composition, LOD management, and streaming for 100km² real-time worlds.
//!
//! Manages the composition of all procedural systems (terrain, vegetation,
//! buildings, roads) with LOD streaming for real-time performance.

use crate::{Building, RoadNetwork, Seed, Terrain, Tree, Vec2, Vec3, VegetationCluster};
use std::collections::HashMap;

/// Chunk size for streaming (1000m x 1000m)
const CHUNK_SIZE: f32 = 1000.0;

/// LOD level for rendering detail
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LODLevel {
    Ultra = 0,
    High = 1,
    Medium = 2,
    Low = 3,
}

/// A chunk of the world at a specific LOD level
#[derive(Debug, Clone)]
pub struct Chunk {
    pub position: Vec2,
    pub lod_level: LODLevel,
    pub terrain: Option<Terrain>,
    pub vegetation: Vec<VegetationCluster>,
    pub buildings: Vec<Building>,
    pub roads: Option<RoadNetwork>,
    pub trees: Vec<Tree>,
    pub is_loaded: bool,
}

/// Complete world with all procedural systems
#[derive(Debug, Clone)]
pub struct World {
    pub bounds: (Vec2, Vec2),
    pub chunks: HashMap<(i32, i32), Chunk>,
    pub seed: Seed,
    pub camera_position: Vec3,
}

impl World {
    pub fn new(bounds: (Vec2, Vec2), seed: Seed) -> Self {
        World {
            bounds,
            chunks: HashMap::new(),
            seed,
            camera_position: Vec3::new(bounds.0.x + (bounds.1.x - bounds.0.x) / 2.0, bounds.0.y + (bounds.1.y - bounds.0.y) / 2.0, 100.0),
        }
    }

    pub fn stream_around_camera(&mut self, view_distance: f32) {
        let chunk_coords = self.get_chunk_coords(Vec2::new(self.camera_position.x, self.camera_position.y));

        // Calculate which chunks should be loaded
        let chunks_per_distance = (view_distance / CHUNK_SIZE).ceil() as i32;

        for cy in (chunk_coords.1 - chunks_per_distance)..=(chunk_coords.1 + chunks_per_distance) {
            for cx in (chunk_coords.0 - chunks_per_distance)..=(chunk_coords.0 + chunks_per_distance) {
                let key = (cx, cy);

                if !self.chunks.contains_key(&key) {
                    let distance_sq = (chunk_coords.0 as f32 - cx as f32).powi(2) + (chunk_coords.1 as f32 - cy as f32).powi(2);
                    let distance = distance_sq.sqrt() * CHUNK_SIZE;

                    let lod = self.get_lod_for_distance(distance);
                    self.load_chunk(cx, cy, lod);
                }
            }
        }

        // Unload far chunks
        let mut to_remove = Vec::new();
        for (key, _) in self.chunks.iter() {
            let distance_sq = (chunk_coords.0 as f32 - key.0 as f32).powi(2) + (chunk_coords.1 as f32 - key.1 as f32).powi(2);
            let distance = distance_sq.sqrt() * CHUNK_SIZE;
            if distance > view_distance * 1.5 {
                to_remove.push(*key);
            }
        }

        for key in to_remove {
            self.chunks.remove(&key);
        }
    }

    fn load_chunk(&mut self, chunk_x: i32, chunk_y: i32, lod: LODLevel) {
        let base_x = chunk_x as f32 * CHUNK_SIZE;
        let base_y = chunk_y as f32 * CHUNK_SIZE;
        let pos = Vec2::new(base_x, base_y);

        let chunk_seed = Seed::new(self.seed.0.wrapping_add((chunk_x as u32).wrapping_mul(31)).wrapping_add((chunk_y as u32).wrapping_mul(97)));

        let mut chunk = Chunk {
            position: pos,
            lod_level: lod,
            terrain: None,
            vegetation: Vec::new(),
            buildings: Vec::new(),
            roads: None,
            trees: Vec::new(),
            is_loaded: false,
        };

        match lod {
            LODLevel::Ultra | LODLevel::High => {
                // Full generation
                let terrain = Terrain::generate(100, 100, 10.0, chunk_seed);
                chunk.terrain = Some(terrain.clone());

                // Load vegetation from terrain
                let veg_map = crate::vegetation::VegetationMap::generate(&terrain, chunk_seed);
                chunk.vegetation = veg_map.clusters;

                // Load buildings
                let region = (Vec2::new(base_x, base_y), Vec2::new(base_x + CHUNK_SIZE, base_y + CHUNK_SIZE));
                chunk.buildings = crate::architecture::generate_buildings(10, region, chunk_seed);

                // Load trees
                chunk.trees = crate::trees::generate_forest(50, chunk_seed);

                // Load roads
                chunk.roads = Some(RoadNetwork::generate(region, chunk_seed));
            }
            LODLevel::Medium => {
                // Reduced generation
                let terrain = Terrain::generate(50, 50, 20.0, chunk_seed);
                chunk.terrain = Some(terrain.clone());

                let region = (Vec2::new(base_x, base_y), Vec2::new(base_x + CHUNK_SIZE, base_y + CHUNK_SIZE));
                chunk.buildings = crate::architecture::generate_buildings(5, region, chunk_seed);
                chunk.trees = crate::trees::generate_forest(25, chunk_seed);
                chunk.roads = Some(RoadNetwork::generate(region, chunk_seed));
            }
            LODLevel::Low => {
                // Minimal generation (billboards only)
                let terrain = Terrain::generate(25, 25, 40.0, chunk_seed);
                chunk.terrain = Some(terrain);
                chunk.trees = crate::trees::generate_forest(10, chunk_seed);
            }
        }

        chunk.is_loaded = true;
        self.chunks.insert((chunk_x, chunk_y), chunk);
    }

    fn get_chunk_coords(&self, pos: Vec2) -> (i32, i32) {
        ((pos.x / CHUNK_SIZE).floor() as i32, (pos.y / CHUNK_SIZE).floor() as i32)
    }

    fn get_lod_for_distance(&self, distance: f32) -> LODLevel {
        match distance {
            d if d < CHUNK_SIZE => LODLevel::Ultra,
            d if d < CHUNK_SIZE * 2.0 => LODLevel::High,
            d if d < CHUNK_SIZE * 4.0 => LODLevel::Medium,
            _ => LODLevel::Low,
        }
    }

    pub fn get_loaded_chunk_count(&self) -> usize {
        self.chunks.values().filter(|c| c.is_loaded).count()
    }

    pub fn get_lod_distribution(&self) -> [(LODLevel, usize); 4] {
        let mut dist = [(LODLevel::Ultra, 0), (LODLevel::High, 0), (LODLevel::Medium, 0), (LODLevel::Low, 0)];

        for chunk in self.chunks.values() {
            for entry in &mut dist {
                if entry.0 == chunk.lod_level {
                    entry.1 += 1;
                    break;
                }
            }
        }

        dist
    }

    pub fn get_total_vertices(&self) -> u32 {
        self.chunks
            .values()
            .map(|chunk| {
                let terrain_verts = chunk.terrain.as_ref().map(|t| (t.width * t.height) as u32).unwrap_or(0);
                let building_verts = chunk.buildings.len() as u32 * 24; // Approximate cubes
                let tree_verts = chunk.trees.iter().map(|t| (t.branches.len() * 4) as u32).sum::<u32>();
                terrain_verts + building_verts + tree_verts
            })
            .sum()
    }

    pub fn update_camera(&mut self, position: Vec3) {
        self.camera_position = position;
    }
}

pub fn compose_world(bounds: (Vec2, Vec2), seed: Seed) -> World {
    let mut world = World::new(bounds, seed);
    world.stream_around_camera(CHUNK_SIZE * 2.0);
    world
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_world_creation() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));
        let world = World::new(bounds, Seed::new(42));

        assert_eq!(world.bounds, bounds);
    }

    #[test]
    fn test_world_streaming() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));
        let mut world = World::new(bounds, Seed::new(42));

        world.stream_around_camera(CHUNK_SIZE * 2.0);

        assert!(world.get_loaded_chunk_count() > 0);
    }

    #[test]
    fn test_world_chunk_coords() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));
        let world = World::new(bounds, Seed::new(42));

        let pos = Vec2::new(500.0, 500.0);
        let (cx, cy) = world.get_chunk_coords(pos);

        assert_eq!(cx, 0);
        assert_eq!(cy, 0);
    }

    #[test]
    fn test_world_chunk_coords_multiple() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));
        let world = World::new(bounds, Seed::new(42));

        let pos = Vec2::new(2500.0, 2500.0);
        let (cx, cy) = world.get_chunk_coords(pos);

        assert_eq!(cx, 2);
        assert_eq!(cy, 2);
    }

    #[test]
    fn test_world_lod_distance() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));
        let world = World::new(bounds, Seed::new(42));

        assert_eq!(world.get_lod_for_distance(500.0), LODLevel::Ultra);
        assert_eq!(world.get_lod_for_distance(1500.0), LODLevel::High);
        assert_eq!(world.get_lod_for_distance(3000.0), LODLevel::Medium);
        assert_eq!(world.get_lod_for_distance(6000.0), LODLevel::Low);
    }

    #[test]
    fn test_world_camera_update() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));
        let mut world = World::new(bounds, Seed::new(42));

        let new_pos = Vec3::new(1000.0, 1000.0, 50.0);
        world.update_camera(new_pos);

        assert_eq!(world.camera_position, new_pos);
    }

    #[test]
    fn test_world_streaming_large_view() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(100000.0, 100000.0));
        let mut world = World::new(bounds, Seed::new(42));

        world.stream_around_camera(CHUNK_SIZE * 3.0);

        let count = world.get_loaded_chunk_count();
        assert!(count > 10);
    }

    #[test]
    fn test_world_chunk_unloading() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(100000.0, 100000.0));
        let mut world = World::new(bounds, Seed::new(42));

        world.stream_around_camera(CHUNK_SIZE * 2.0);
        let initial_count = world.get_loaded_chunk_count();

        // Move camera far away
        world.update_camera(Vec3::new(50000.0, 50000.0, 100.0));
        world.stream_around_camera(CHUNK_SIZE * 2.0);

        let new_count = world.get_loaded_chunk_count();
        assert!(new_count < initial_count || new_count == initial_count);
    }

    #[test]
    fn test_world_lod_distribution() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));
        let mut world = World::new(bounds, Seed::new(42));

        world.stream_around_camera(CHUNK_SIZE * 2.0);

        let dist = world.get_lod_distribution();
        let total: usize = dist.iter().map(|(_, count)| count).sum();

        assert!(total > 0);
    }

    #[test]
    fn test_world_vertices_count() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(5000.0, 5000.0));
        let mut world = World::new(bounds, Seed::new(42));

        world.stream_around_camera(CHUNK_SIZE * 2.0);

        let verts = world.get_total_vertices();
        assert!(verts > 0);
    }

    #[test]
    fn test_compose_world() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));
        let world = compose_world(bounds, Seed::new(42));

        assert!(world.get_loaded_chunk_count() > 0);
    }

    #[test]
    fn test_world_deterministic() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(5000.0, 5000.0));
        let seed = Seed::new(42);

        let mut w1 = World::new(bounds, seed);
        w1.stream_around_camera(CHUNK_SIZE);

        let mut w2 = World::new(bounds, seed);
        w2.stream_around_camera(CHUNK_SIZE);

        assert_eq!(w1.get_loaded_chunk_count(), w2.get_loaded_chunk_count());
    }

    #[test]
    fn test_world_100km_scale() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(100000.0, 100000.0));
        let mut world = World::new(bounds, Seed::new(42));

        world.stream_around_camera(CHUNK_SIZE * 2.0);

        // Should be able to handle 100km² world
        let chunks = world.get_loaded_chunk_count();
        assert!(chunks > 0);
    }

    #[test]
    fn test_chunk_lod_ultra() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));
        let mut world = World::new(bounds, Seed::new(42));

        world.load_chunk(0, 0, LODLevel::Ultra);

        let chunk = world.chunks.get(&(0, 0)).unwrap();
        assert!(chunk.is_loaded);
        assert!(chunk.terrain.is_some());
        assert!(!chunk.buildings.is_empty());
    }

    #[test]
    fn test_chunk_lod_high() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));
        let mut world = World::new(bounds, Seed::new(42));

        world.load_chunk(0, 0, LODLevel::High);

        let chunk = world.chunks.get(&(0, 0)).unwrap();
        assert!(chunk.is_loaded);
        assert!(chunk.terrain.is_some());
    }

    #[test]
    fn test_chunk_lod_medium() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));
        let mut world = World::new(bounds, Seed::new(42));

        world.load_chunk(0, 0, LODLevel::Medium);

        let chunk = world.chunks.get(&(0, 0)).unwrap();
        assert!(chunk.is_loaded);
        assert!(chunk.terrain.is_some());
    }

    #[test]
    fn test_chunk_lod_low() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));
        let mut world = World::new(bounds, Seed::new(42));

        world.load_chunk(0, 0, LODLevel::Low);

        let chunk = world.chunks.get(&(0, 0)).unwrap();
        assert!(chunk.is_loaded);
        assert!(chunk.terrain.is_some());
    }
}
