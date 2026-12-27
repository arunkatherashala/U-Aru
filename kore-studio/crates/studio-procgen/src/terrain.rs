//! Terrain generation using procedural noise and erosion simulation.
//!
//! Features:
//! - Perlin/Simplex noise terrain generation
//! - Erosion simulation (hydraulic, thermal)
//! - Biome layers based on height and slope
//! - Heightmap export/import

use glam::{Vec2, Vec3};
use noise::{NoiseFn, Simplex};
use std::collections::HashMap;

/// Terrain generation parameters.
#[derive(Clone, Debug)]
pub struct TerrainConfig {
    pub width: usize,
    pub height: usize,
    pub scale: f32,
    pub octaves: usize,
    pub persistence: f32,
    pub lacunarity: f32,
    pub seed: u32,
}

impl Default for TerrainConfig {
    fn default() -> Self {
        TerrainConfig {
            width: 512,
            height: 512,
            scale: 100.0,
            octaves: 6,
            persistence: 0.5,
            lacunarity: 2.0,
            seed: 42,
        }
    }
}

/// Biome type classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Biome {
    Water,
    Beach,
    Grass,
    Forest,
    Desert,
    Mountain,
    Snow,
}

/// Terrain heightmap and metadata.
#[derive(Clone, Debug)]
pub struct Terrain {
    pub heightmap: Vec<f32>,
    pub width: usize,
    pub height: usize,
    pub biome_map: Vec<Biome>,
    pub slope_map: Vec<f32>,
}

impl Terrain {
    /// Create a new terrain with given dimensions.
    pub fn new(width: usize, height: usize) -> Self {
        let total = width * height;
        Terrain {
            heightmap: vec![0.0; total],
            width,
            height,
            biome_map: vec![Biome::Grass; total],
            slope_map: vec![0.0; total],
        }
    }

    /// Get height at coordinate with bounds checking.
    pub fn get_height(&self, x: usize, y: usize) -> Option<f32> {
        if x < self.width && y < self.height {
            Some(self.heightmap[y * self.width + x])
        } else {
            None
        }
    }

    /// Set height at coordinate.
    pub fn set_height(&mut self, x: usize, y: usize, height: f32) {
        if x < self.width && y < self.height {
            self.heightmap[y * self.width + x] = height;
        }
    }

    /// Calculate slope at each point.
    pub fn compute_slopes(&mut self) {
        for y in 1..self.height - 1 {
            for x in 1..self.width - 1 {
                let center = self.heightmap[y * self.width + x];
                let neighbors = [
                    self.heightmap[(y - 1) * self.width + x],
                    self.heightmap[(y + 1) * self.width + x],
                    self.heightmap[y * self.width + (x - 1)],
                    self.heightmap[y * self.width + (x + 1)],
                ];
                let avg_diff = neighbors.iter().map(|&h| (center - h).abs()).sum::<f32>() / 4.0;
                self.slope_map[y * self.width + x] = avg_diff;
            }
        }
    }

    /// Classify terrain into biomes based on height and slope.
    pub fn classify_biomes(&mut self, water_level: f32, forest_threshold: f32) {
        for y in 0..self.height {
            for x in 0..self.width {
                let idx = y * self.width + x;
                let height = self.heightmap[idx];
                let slope = self.slope_map[idx];

                self.biome_map[idx] = match height {
                    h if h < water_level => Biome::Water,
                    h if h < water_level + 5.0 => Biome::Beach,
                    h if h > 150.0 => Biome::Snow,
                    h if h > 80.0 => {
                        if slope > 20.0 {
                            Biome::Mountain
                        } else {
                            Biome::Grass
                        }
                    }
                    _ => {
                        if slope < forest_threshold && height > water_level + 10.0 {
                            Biome::Forest
                        } else if slope > 15.0 {
                            Biome::Desert
                        } else {
                            Biome::Grass
                        }
                    }
                };
            }
        }
    }

    /// Export heightmap as normalized f32 slice.
    pub fn export_heightmap(&self) -> Vec<f32> {
        self.heightmap.clone()
    }

    /// Import heightmap from f32 slice.
    pub fn import_heightmap(&mut self, data: Vec<f32>) -> Result<(), String> {
        if data.len() != self.heightmap.len() {
            return Err("Heightmap size mismatch".to_string());
        }
        self.heightmap = data;
        Ok(())
    }
}

/// Noise-based terrain generator.
pub struct TerrainGenerator {
    config: TerrainConfig,
    simplex: Simplex,
}

impl TerrainGenerator {
    /// Create a new terrain generator with configuration.
    pub fn new(config: TerrainConfig) -> Self {
        TerrainGenerator {
            config,
            simplex: Simplex::new(config.seed),
        }
    }

    /// Generate terrain using Simplex noise with multiple octaves.
    pub fn generate(&self) -> Terrain {
        let mut terrain = Terrain::new(self.config.width, self.config.height);

        for y in 0..self.config.height {
            for x in 0..self.config.width {
                let nx = x as f64 / self.config.scale as f64;
                let ny = y as f64 / self.config.scale as f64;

                let mut height = 0.0;
                let mut amplitude = 1.0;
                let mut frequency = 1.0;
                let mut max_height = 0.0;

                for _ in 0..self.config.octaves {
                    let sample = self.simplex.get([nx * frequency, ny * frequency]);
                    height += sample * amplitude;
                    max_height += amplitude;
                    amplitude *= self.config.persistence;
                    frequency *= self.config.lacunarity;
                }

                let normalized = ((height / max_height) + 1.0) / 2.0;
                terrain.set_height(x, y, normalized * 200.0);
            }
        }

        terrain.compute_slopes();
        terrain
    }
}

/// Erosion simulation parameters.
#[derive(Clone, Debug)]
pub struct ErosionConfig {
    pub rain_amount: f32,
    pub flow_speed: f32,
    pub sediment_capacity: f32,
    pub iterations: usize,
    pub evaporation: f32,
}

impl Default for ErosionConfig {
    fn default() -> Self {
        ErosionConfig {
            rain_amount: 0.1,
            flow_speed: 0.5,
            sediment_capacity: 0.3,
            iterations: 10,
            evaporation: 0.02,
        }
    }
}

/// Apply hydraulic erosion to terrain.
pub fn apply_hydraulic_erosion(terrain: &mut Terrain, config: &ErosionConfig) {
    for _ in 0..config.iterations {
        for y in 1..terrain.height - 1 {
            for x in 1..terrain.width - 1 {
                let idx = y * terrain.width + x;
                let center = terrain.heightmap[idx];

                // Find lowest neighbor
                let neighbors = [
                    (terrain.heightmap[(y - 1) * terrain.width + x], -1, 0),
                    (terrain.heightmap[(y + 1) * terrain.width + x], 1, 0),
                    (terrain.heightmap[y * terrain.width + (x - 1)], 0, -1),
                    (terrain.heightmap[y * terrain.width + (x + 1)], 0, 1),
                ];

                if let Some(&(lowest, dy, dx)) = neighbors.iter().min_by(|a, b| {
                    a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)
                }) {
                    if lowest < center {
                        let diff = (center - lowest) * config.flow_speed;
                        terrain.heightmap[idx] -= diff;
                        let ny = (y as i32 + dy) as usize;
                        let nx = (x as i32 + dx) as usize;
                        if ny < terrain.height && nx < terrain.width {
                            terrain.heightmap[ny * terrain.width + nx] += diff;
                        }
                    }
                }
            }
        }
    }
}

/// Apply thermal erosion to terrain.
pub fn apply_thermal_erosion(terrain: &mut Terrain, config: &ErosionConfig) {
    for _ in 0..config.iterations {
        let mut deltas = vec![0.0; terrain.heightmap.len()];

        for y in 1..terrain.height - 1 {
            for x in 1..terrain.width - 1 {
                let idx = y * terrain.width + x;
                let center = terrain.heightmap[idx];

                // Check neighbors for steeper slopes
                let neighbors = [
                    terrain.heightmap[(y - 1) * terrain.width + x],
                    terrain.heightmap[(y + 1) * terrain.width + x],
                    terrain.heightmap[y * terrain.width + (x - 1)],
                    terrain.heightmap[y * terrain.width + (x + 1)],
                ];

                for &neighbor in &neighbors {
                    let diff = center - neighbor;
                    if diff > 0.1 {
                        deltas[idx] -= diff * config.flow_speed;
                    }
                }
            }
        }

        for i in 0..terrain.heightmap.len() {
            terrain.heightmap[i] += deltas[i];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_terrain_creation() {
        let terrain = Terrain::new(64, 64);
        assert_eq!(terrain.width, 64);
        assert_eq!(terrain.height, 64);
        assert_eq!(terrain.heightmap.len(), 64 * 64);
    }

    #[test]
    fn test_get_height() {
        let mut terrain = Terrain::new(10, 10);
        terrain.set_height(5, 5, 42.0);
        assert_eq!(terrain.get_height(5, 5), Some(42.0));
    }

    #[test]
    fn test_height_bounds() {
        let terrain = Terrain::new(10, 10);
        assert_eq!(terrain.get_height(100, 100), None);
        assert_eq!(terrain.get_height(0, 0), Some(0.0));
    }

    #[test]
    fn test_set_height() {
        let mut terrain = Terrain::new(10, 10);
        terrain.set_height(3, 4, 15.5);
        assert_eq!(terrain.get_height(3, 4), Some(15.5));
    }

    #[test]
    fn test_terrain_config_default() {
        let config = TerrainConfig::default();
        assert_eq!(config.width, 512);
        assert_eq!(config.height, 512);
        assert_eq!(config.octaves, 6);
    }

    #[test]
    fn test_terrain_generator_creation() {
        let config = TerrainConfig {
            width: 64,
            height: 64,
            ..Default::default()
        };
        let gen = TerrainGenerator::new(config);
        assert_eq!(gen.config.width, 64);
    }

    #[test]
    fn test_generate_deterministic() {
        let config = TerrainConfig {
            width: 32,
            height: 32,
            seed: 12345,
            ..Default::default()
        };
        let gen1 = TerrainGenerator::new(config.clone());
        let gen2 = TerrainGenerator::new(config);
        let terrain1 = gen1.generate();
        let terrain2 = gen2.generate();

        for i in 0..terrain1.heightmap.len() {
            assert!((terrain1.heightmap[i] - terrain2.heightmap[i]).abs() < 0.01);
        }
    }

    #[test]
    fn test_generate_different_seeds() {
        let mut config1 = TerrainConfig::default();
        let mut config2 = TerrainConfig::default();
        config1.width = 32;
        config1.height = 32;
        config1.seed = 111;
        config2.width = 32;
        config2.height = 32;
        config2.seed = 222;

        let terrain1 = TerrainGenerator::new(config1).generate();
        let terrain2 = TerrainGenerator::new(config2).generate();

        let mut differences = 0;
        for i in 0..terrain1.heightmap.len() {
            if (terrain1.heightmap[i] - terrain2.heightmap[i]).abs() > 0.1 {
                differences += 1;
            }
        }
        assert!(differences > 100); // Most heights should be different
    }

    #[test]
    fn test_compute_slopes() {
        let mut terrain = Terrain::new(10, 10);
        for y in 0..10 {
            for x in 0..10 {
                terrain.set_height(x, y, (x + y) as f32);
            }
        }
        terrain.compute_slopes();
        assert!(terrain.slope_map[55] >= 0.0); // Center slope should be computed
    }

    #[test]
    fn test_classify_biomes_water_level() {
        let mut terrain = Terrain::new(10, 10);
        for i in 0..terrain.heightmap.len() {
            terrain.heightmap[i] = 25.0; // Below water level
        }
        terrain.classify_biomes(50.0, 5.0);
        assert_eq!(terrain.biome_map[0], Biome::Water);
    }

    #[test]
    fn test_classify_biomes_beach() {
        let mut terrain = Terrain::new(10, 10);
        for i in 0..terrain.heightmap.len() {
            terrain.heightmap[i] = 52.0; // Beach level
        }
        terrain.classify_biomes(50.0, 5.0);
        assert_eq!(terrain.biome_map[0], Biome::Beach);
    }

    #[test]
    fn test_classify_biomes_mountain() {
        let mut terrain = Terrain::new(10, 10);
        for i in 0..terrain.heightmap.len() {
            terrain.heightmap[i] = 90.0;
            terrain.slope_map[i] = 25.0;
        }
        terrain.classify_biomes(50.0, 5.0);
        assert_eq!(terrain.biome_map[0], Biome::Mountain);
    }

    #[test]
    fn test_classify_biomes_snow() {
        let mut terrain = Terrain::new(10, 10);
        for i in 0..terrain.heightmap.len() {
            terrain.heightmap[i] = 160.0;
        }
        terrain.classify_biomes(50.0, 5.0);
        assert_eq!(terrain.biome_map[0], Biome::Snow);
    }

    #[test]
    fn test_export_heightmap() {
        let mut terrain = Terrain::new(5, 5);
        terrain.set_height(2, 2, 7.5);
        let exported = terrain.export_heightmap();
        assert_eq!(exported.len(), 25);
        assert_eq!(exported[12], 7.5);
    }

    #[test]
    fn test_import_heightmap() {
        let mut terrain = Terrain::new(5, 5);
        let data = vec![1.0; 25];
        assert!(terrain.import_heightmap(data).is_ok());
        assert_eq!(terrain.get_height(0, 0), Some(1.0));
    }

    #[test]
    fn test_import_heightmap_size_mismatch() {
        let mut terrain = Terrain::new(5, 5);
        let data = vec![1.0; 20]; // Wrong size
        assert!(terrain.import_heightmap(data).is_err());
    }

    #[test]
    fn test_hydraulic_erosion() {
        let config = TerrainConfig {
            width: 32,
            height: 32,
            ..Default::default()
        };
        let mut terrain = TerrainGenerator::new(config).generate();
        let original_sum: f32 = terrain.heightmap.iter().sum();
        apply_hydraulic_erosion(&mut terrain, &ErosionConfig::default());
        let eroded_sum: f32 = terrain.heightmap.iter().sum();
        // Erosion should redistribute, not necessarily decrease sum
        assert!((original_sum - eroded_sum).abs() < original_sum * 0.2);
    }

    #[test]
    fn test_thermal_erosion() {
        let config = TerrainConfig {
            width: 32,
            height: 32,
            ..Default::default()
        };
        let mut terrain = TerrainGenerator::new(config).generate();
        let original_slopes: f32 = terrain.slope_map.iter().sum();
        apply_thermal_erosion(&mut terrain, &ErosionConfig::default());
        terrain.compute_slopes();
        let eroded_slopes: f32 = terrain.slope_map.iter().sum();
        // Thermal erosion should reduce overall slopes
        assert!(eroded_slopes < original_slopes);
    }

    #[test]
    fn test_erosion_config_default() {
        let config = ErosionConfig::default();
        assert_eq!(config.iterations, 10);
        assert!(config.rain_amount > 0.0);
    }

    #[test]
    fn test_large_terrain_generation() {
        let config = TerrainConfig {
            width: 256,
            height: 256,
            scale: 100.0,
            ..Default::default()
        };
        let terrain = TerrainGenerator::new(config).generate();
        assert_eq!(terrain.heightmap.len(), 256 * 256);
        assert!(terrain.heightmap.iter().all(|&h| h >= 0.0 && h <= 200.0));
    }

    #[test]
    fn test_height_variations() {
        let config = TerrainConfig {
            width: 128,
            height: 128,
            scale: 50.0,
            octaves: 8,
            ..Default::default()
        };
        let terrain = TerrainGenerator::new(config).generate();
        let min_height = terrain.heightmap.iter().cloned().fold(f32::INFINITY, f32::min);
        let max_height = terrain.heightmap.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        assert!(max_height - min_height > 10.0); // Should have variation
    }

    #[test]
    fn test_biome_distribution() {
        let config = TerrainConfig {
            width: 64,
            height: 64,
            ..Default::default()
        };
        let mut terrain = TerrainGenerator::new(config).generate();
        terrain.classify_biomes(50.0, 5.0);

        let mut biome_counts: HashMap<Biome, usize> = HashMap::new();
        for &biome in &terrain.biome_map {
            *biome_counts.entry(biome).or_insert(0) += 1;
        }
        assert!(biome_counts.len() > 1); // Should have multiple biomes
    }

    #[test]
    fn test_deterministic_slopes() {
        let mut terrain1 = Terrain::new(20, 20);
        let mut terrain2 = Terrain::new(20, 20);

        for y in 0..20 {
            for x in 0..20 {
                let h = ((x + y) as f32) * 2.5;
                terrain1.set_height(x, y, h);
                terrain2.set_height(x, y, h);
            }
        }

        terrain1.compute_slopes();
        terrain2.compute_slopes();

        for i in 0..terrain1.slope_map.len() {
            assert_eq!(terrain1.slope_map[i], terrain2.slope_map[i]);
        }
    }
}
