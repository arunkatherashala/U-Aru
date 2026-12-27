//! Advanced procedural generation for KORE Studio: 100km² real-time worlds.
//!
//! This crate provides procedural generation systems for massive scale worlds:
//! * [`terrain`] generates landscapes from noise, erosion, and biome systems
//! * [`trees`] grows procedural forests using L-system algorithms
//! * [`vegetation`] places and distributes plants based on biome conditions
//! * [`architecture`] generates buildings and structures procedurally
//! * [`road_network`] creates road systems with realistic intersections
//! * [`world_tools`] provides composition, LOD, and streaming for 100km² scales
//!
//! All systems support real-time generation and streaming for massive worlds.

pub mod architecture;
pub mod road_network;
pub mod terrain;
pub mod trees;
pub mod vegetation;
pub mod world_tools;

pub use architecture::{generate_buildings, Building};
pub use road_network::{generate_road_network, RoadNetwork};
pub use terrain::{generate_terrain, Terrain};
pub use trees::{generate_forest, Tree};
pub use vegetation::{generate_vegetation, VegetationCluster};
pub use world_tools::{compose_world, World};

use std::sync::{Arc, Mutex};

/// Seed for deterministic procedural generation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Seed(pub u32);

impl Seed {
    pub fn new(value: u32) -> Self {
        Seed(value)
    }

    pub fn stream(&self, index: u32) -> u64 {
        ((self.0 as u64) << 32) | (index as u64)
    }
}

/// 2D coordinate in world space (in meters, 100km = 100,000m)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub fn new(x: f32, y: f32) -> Self {
        Vec2 { x, y }
    }

    pub fn distance_to(&self, other: Vec2) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }

    pub fn length(&self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn normalized(&self) -> Vec2 {
        let len = self.length();
        if len > 0.0 {
            Vec2 { x: self.x / len, y: self.y / len }
        } else {
            Vec2 { x: 0.0, y: 0.0 }
        }
    }
}

/// 3D coordinate with height for 3D world positions
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Vec3 { x, y, z }
    }

    pub fn from_vec2_height(pos: Vec2, height: f32) -> Self {
        Vec3 { x: pos.x, y: pos.y, z: height }
    }

    pub fn distance_to(&self, other: Vec3) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

/// Biome classification for terrain and vegetation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Biome {
    Desert,
    Grassland,
    Forest,
    Mountain,
    Tundra,
    Wetland,
}

/// Terrain height with material and biome properties
#[derive(Debug, Clone, Copy)]
pub struct TerrainSample {
    pub height: f32,
    pub slope: f32,
    pub biome: Biome,
    pub moisture: f32,
    pub temperature: f32,
}

impl TerrainSample {
    pub fn new(height: f32) -> Self {
        TerrainSample {
            height,
            slope: 0.0,
            biome: Biome::Grassland,
            moisture: 0.5,
            temperature: 20.0,
        }
    }
}

/// Fast LCG random number generator for deterministic procedural generation
#[derive(Debug, Clone, Copy)]
pub struct Random {
    state: u64,
}

impl Random {
    pub fn new(seed: Seed, stream: u32) -> Self {
        let stream_seed = seed.stream(stream);
        let mut state = stream_seed.wrapping_mul(0x9E3779B97F4A7C15);
        state ^= state >> 30;
        Random { state }
    }

    pub fn next(&mut self) -> u32 {
        self.state = self.state.wrapping_mul(0x9E3779B97F4A7C15).wrapping_add(1);
        (self.state ^ (self.state >> 33)) as u32
    }

    pub fn next_f32(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16777216.0
    }

    pub fn range(&mut self, min: i32, max: i32) -> i32 {
        min + ((self.next() as i32).wrapping_mul((max - min) as i32).wrapping_div(i32::MIN as i32)).abs()
    }
}

/// Cache for procedural generation results (LRU)
pub(crate) struct GenerationCache<K, V> {
    items: Mutex<Vec<(K, Arc<V>)>>,
    capacity: usize,
}

impl<K: Clone + PartialEq, V> GenerationCache<K, V> {
    pub(crate) fn new(capacity: usize) -> Self {
        GenerationCache { items: Mutex::new(Vec::new()), capacity }
    }

    pub(crate) fn get_or_create(&self, key: K, f: impl FnOnce() -> V) -> Arc<V> {
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());

        if let Some(pos) = items.iter().position(|(k, _)| k == key) {
            let (k, v) = items.remove(pos);
            let result = v.clone();
            items.push((k, v));
            return result;
        }

        drop(items);
        let value = Arc::new(f());

        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        items.push((key, value.clone()));
        if items.len() > self.capacity {
            items.remove(0);
        }

        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_seed_creation() {
        let seed = Seed::new(42);
        assert_eq!(seed.0, 42);
    }

    #[test]
    fn test_seed_stream() {
        let seed = Seed::new(42);
        let stream0 = seed.stream(0);
        let stream1 = seed.stream(1);
        assert_ne!(stream0, stream1);
    }

    #[test]
    fn test_vec2_creation() {
        let v = Vec2::new(3.0, 4.0);
        assert_eq!(v.x, 3.0);
        assert_eq!(v.y, 4.0);
    }

    #[test]
    fn test_vec2_distance() {
        let v1 = Vec2::new(0.0, 0.0);
        let v2 = Vec2::new(3.0, 4.0);
        assert!((v1.distance_to(v2) - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_vec2_length() {
        let v = Vec2::new(3.0, 4.0);
        assert!((v.length() - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_vec2_normalize() {
        let v = Vec2::new(3.0, 4.0);
        let n = v.normalized();
        assert!((n.length() - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_vec3_creation() {
        let v = Vec3::new(1.0, 2.0, 3.0);
        assert_eq!(v.x, 1.0);
        assert_eq!(v.y, 2.0);
        assert_eq!(v.z, 3.0);
    }

    #[test]
    fn test_vec3_from_vec2() {
        let v2 = Vec2::new(1.0, 2.0);
        let v3 = Vec3::from_vec2_height(v2, 5.0);
        assert_eq!(v3.x, 1.0);
        assert_eq!(v3.y, 2.0);
        assert_eq!(v3.z, 5.0);
    }

    #[test]
    fn test_vec3_distance() {
        let v1 = Vec3::new(0.0, 0.0, 0.0);
        let v2 = Vec3::new(1.0, 2.0, 2.0);
        assert!((v1.distance_to(v2) - 3.0).abs() < 0.001);
    }

    #[test]
    fn test_random_deterministic() {
        let seed = Seed::new(42);
        let mut rng1 = Random::new(seed, 0);
        let mut rng2 = Random::new(seed, 0);

        for _ in 0..10 {
            assert_eq!(rng1.next(), rng2.next());
        }
    }

    #[test]
    fn test_random_f32() {
        let seed = Seed::new(42);
        let mut rng = Random::new(seed, 0);
        let val = rng.next_f32();
        assert!(val >= 0.0 && val < 1.0);
    }

    #[test]
    fn test_random_range() {
        let seed = Seed::new(42);
        let mut rng = Random::new(seed, 0);
        for _ in 0..100 {
            let val = rng.range(10, 20);
            assert!(val >= 10 && val < 20);
        }
    }

    #[test]
    fn test_terrain_sample() {
        let sample = TerrainSample::new(100.0);
        assert_eq!(sample.height, 100.0);
        assert_eq!(sample.biome, Biome::Grassland);
    }

    #[test]
    fn test_generation_cache() {
        let cache = GenerationCache::new(2);
        let key1 = "key1";
        let val1 = cache.get_or_create(key1, || "value1".to_string());
        let val1_again = cache.get_or_create(key1, || "value1_new".to_string());
        assert_eq!(*val1, *val1_again);
    }

    #[test]
    fn test_generation_cache_lru() {
        let cache = GenerationCache::new(2);
        cache.get_or_create("a", || 1);
        cache.get_or_create("b", || 2);
        cache.get_or_create("c", || 3);
        // 'a' should be evicted
        let items = cache.items.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(items.len(), 2);
    }
}
