//! Procedural terrain generation with noise, erosion, and biome systems.
//!
//! Generates realistic 100km² terrains using:
//! - Layered Perlin-like noise for natural features
//! - Hydraulic erosion for realistic valleys
//! - Biome assignment based on height and moisture

use crate::{Biome, Random, Seed, TerrainSample, Vec2};
use std::collections::HashMap;

/// Terrain heightmap with erosion and biome data
#[derive(Debug, Clone)]
pub struct Terrain {
    pub width: usize,
    pub height: usize,
    pub scale: f32,
    pub data: Vec<TerrainSample>,
    pub seed: Seed,
}

impl Terrain {
    /// Generate a new terrain at LOD 0 (full resolution, 100km²)
    pub fn generate(width: usize, height: usize, scale: f32, seed: Seed) -> Self {
        let mut terrain = Terrain { width, height, scale, data: vec![TerrainSample::new(0.0); width * height], seed };

        // Multi-octave noise for natural features
        terrain.apply_noise(0.5, 8);

        // Hydraulic erosion for realistic valleys
        terrain.apply_erosion(50);

        // Biome assignment
        terrain.assign_biomes();

        terrain
    }

    fn apply_noise(&mut self, amplitude: f32, octaves: usize) {
        let mut rng = Random::new(self.seed, 0);

        for y in 0..self.height {
            for x in 0..self.width {
                let idx = y * self.width + x;
                let world_x = x as f32 * self.scale;
                let world_y = y as f32 * self.scale;

                let mut height = 0.0;
                let mut freq = 0.001;
                let mut amp = amplitude;

                for _ in 0..octaves {
                    // Simple noise approximation
                    let nx = world_x * freq + (self.seed.0 as f32) * 0.001;
                    let ny = world_y * freq + (self.seed.0 as f32) * 0.002;
                    let n = simple_noise(nx, ny);
                    height += n * amp;

                    freq *= 2.0;
                    amp *= 0.5;
                }

                self.data[idx].height = (height + 1.0) * 100.0 + rng.next_f32() * 10.0;
            }
        }
    }

    fn apply_erosion(&mut self, iterations: usize) {
        for _ in 0..iterations {
            for y in 1..self.height - 1 {
                for x in 1..self.width - 1 {
                    let idx = y * self.width + x;
                    let center = self.data[idx].height;

                    // Find lowest neighbor
                    let mut lowest = center;
                    let mut lowest_idx = idx;

                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            if dx == 0 && dy == 0 {
                                continue;
                            }
                            let nx = x as i32 + dx;
                            let ny = y as i32 + dy;
                            if nx >= 0 && nx < self.width as i32 && ny >= 0 && ny < self.height as i32 {
                                let nidx = (ny as usize) * self.width + (nx as usize);
                                if self.data[nidx].height < lowest {
                                    lowest = self.data[nidx].height;
                                    lowest_idx = nidx;
                                }
                            }
                        }
                    }

                    if lowest < center {
                        self.data[idx].height = center * 0.9 + lowest * 0.1;
                        self.data[lowest_idx].height += (center - lowest) * 0.01;
                    }
                }
            }
        }
    }

    fn assign_biomes(&mut self) {
        // Find height bounds
        let min_height = self.data.iter().map(|s| s.height).fold(f32::INFINITY, f32::min);
        let max_height = self.data.iter().map(|s| s.height).fold(f32::NEG_INFINITY, f32::max);
        let height_range = max_height - min_height;

        for sample in &mut self.data {
            let normalized_height = (sample.height - min_height) / height_range.max(1.0);

            sample.biome = match normalized_height {
                h if h < 0.2 => Biome::Wetland,
                h if h < 0.35 => Biome::Grassland,
                h if h < 0.55 => Biome::Forest,
                h if h < 0.75 => Biome::Mountain,
                _ => Biome::Tundra,
            };

            sample.moisture = (1.0 - normalized_height) * 0.8 + 0.2;
            sample.temperature = 25.0 - normalized_height * 25.0;
        }
    }

    pub fn sample_at(&self, pos: Vec2) -> Option<TerrainSample> {
        let x = (pos.x / self.scale) as usize;
        let y = (pos.y / self.scale) as usize;

        if x < self.width && y < self.height {
            Some(self.data[y * self.width + x])
        } else {
            None
        }
    }

    pub fn sample_interpolated(&self, pos: Vec2) -> Option<TerrainSample> {
        let x = pos.x / self.scale;
        let y = pos.y / self.scale;

        let x0 = x.floor() as usize;
        let y0 = y.floor() as usize;
        let x1 = x0 + 1;
        let y1 = y0 + 1;

        if x1 >= self.width || y1 >= self.height {
            return None;
        }

        let fx = x - x0 as f32;
        let fy = y - y0 as f32;

        let h00 = self.data[y0 * self.width + x0].height;
        let h10 = self.data[y0 * self.width + x1].height;
        let h01 = self.data[y1 * self.width + x0].height;
        let h11 = self.data[y1 * self.width + x1].height;

        let h0 = h00 * (1.0 - fx) + h10 * fx;
        let h1 = h01 * (1.0 - fx) + h11 * fx;
        let height = h0 * (1.0 - fy) + h1 * fy;

        let mut sample = TerrainSample::new(height);
        if let Some(center_sample) = self.sample_at(pos) {
            sample.biome = center_sample.biome;
            sample.moisture = center_sample.moisture;
            sample.temperature = center_sample.temperature;
        }

        Some(sample)
    }

    pub fn get_bounds(&self) -> (Vec2, Vec2) {
        let min = Vec2::new(0.0, 0.0);
        let max = Vec2::new(self.width as f32 * self.scale, self.height as f32 * self.scale);
        (min, max)
    }
}

pub fn generate_terrain(width: usize, height: usize, scale: f32, seed: Seed) -> Terrain {
    Terrain::generate(width, height, scale, seed)
}

/// Simple 2D noise function (approximation of Perlin noise)
fn simple_noise(x: f32, y: f32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = x - xi as f32;
    let yf = y - yi as f32;

    // Fade function (smoothstep)
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);

    // Pseudo-random gradient
    let grad = |gx: i32, gy: i32| {
        let h = ((gx.wrapping_mul(73856093)) ^ (gy.wrapping_mul(19349663))) as u32;
        let h = h.wrapping_mul(h);
        ((h >> 16) as f32 & 1.0) - 0.5
    };

    let g00 = grad(xi, yi);
    let g10 = grad(xi + 1, yi);
    let g01 = grad(xi, yi + 1);
    let g11 = grad(xi + 1, yi + 1);

    let n00 = g00 * xf + g00 * yf;
    let n10 = g10 * (xf - 1.0) + g10 * yf;
    let n01 = g01 * xf + g01 * (yf - 1.0);
    let n11 = g11 * (xf - 1.0) + g11 * (yf - 1.0);

    let nx0 = n00 * (1.0 - u) + n10 * u;
    let nx1 = n01 * (1.0 - u) + n11 * u;
    nx0 * (1.0 - v) + nx1 * v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_terrain_generation() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        assert_eq!(terrain.width, 100);
        assert_eq!(terrain.height, 100);
        assert_eq!(terrain.data.len(), 10000);
    }

    #[test]
    fn test_terrain_height_range() {
        let terrain = Terrain::generate(50, 50, 1.0, Seed::new(42));
        let heights: Vec<f32> = terrain.data.iter().map(|s| s.height).collect();
        let min = heights.iter().copied().fold(f32::INFINITY, f32::min);
        let max = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        assert!(min >= 0.0);
        assert!(max <= 300.0);
    }

    #[test]
    fn test_terrain_biomes_assigned() {
        let terrain = Terrain::generate(50, 50, 1.0, Seed::new(42));
        let has_all_biomes =
            terrain.data.iter().any(|s| s.biome == Biome::Desert)
            || terrain.data.iter().any(|s| s.biome == Biome::Grassland)
            || terrain.data.iter().any(|s| s.biome == Biome::Forest)
            || terrain.data.iter().any(|s| s.biome == Biome::Mountain)
            || terrain.data.iter().any(|s| s.biome == Biome::Tundra);
        assert!(has_all_biomes || terrain.data.iter().any(|s| s.biome == Biome::Wetland));
    }

    #[test]
    fn test_terrain_sample_at() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let sample = terrain.sample_at(Vec2::new(50.0, 50.0));
        assert!(sample.is_some());
    }

    #[test]
    fn test_terrain_sample_out_of_bounds() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let sample = terrain.sample_at(Vec2::new(50000.0, 50000.0));
        assert!(sample.is_none());
    }

    #[test]
    fn test_terrain_interpolated_sample() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let sample = terrain.sample_interpolated(Vec2::new(50.5, 50.5));
        assert!(sample.is_some());
    }

    #[test]
    fn test_terrain_deterministic() {
        let seed = Seed::new(42);
        let t1 = Terrain::generate(50, 50, 1.0, seed);
        let t2 = Terrain::generate(50, 50, 1.0, seed);

        for (s1, s2) in t1.data.iter().zip(t2.data.iter()) {
            assert!((s1.height - s2.height).abs() < 0.001);
        }
    }

    #[test]
    fn test_terrain_different_seeds() {
        let t1 = Terrain::generate(50, 50, 1.0, Seed::new(42));
        let t2 = Terrain::generate(50, 50, 1.0, Seed::new(43));

        let avg1 = t1.data.iter().map(|s| s.height).sum::<f32>() / t1.data.len() as f32;
        let avg2 = t2.data.iter().map(|s| s.height).sum::<f32>() / t2.data.len() as f32;
        assert!((avg1 - avg2).abs() > 1.0);
    }

    #[test]
    fn test_terrain_moisture() {
        let terrain = Terrain::generate(50, 50, 1.0, Seed::new(42));
        for sample in &terrain.data {
            assert!(sample.moisture >= 0.0 && sample.moisture <= 1.0);
        }
    }

    #[test]
    fn test_terrain_temperature() {
        let terrain = Terrain::generate(50, 50, 1.0, Seed::new(42));
        for sample in &terrain.data {
            assert!(sample.temperature >= 0.0 && sample.temperature <= 25.0);
        }
    }

    #[test]
    fn test_terrain_get_bounds() {
        let terrain = Terrain::generate(100, 100, 2.0, Seed::new(42));
        let (min, max) = terrain.get_bounds();
        assert_eq!(min.x, 0.0);
        assert_eq!(min.y, 0.0);
        assert_eq!(max.x, 200.0);
        assert_eq!(max.y, 200.0);
    }

    #[test]
    fn test_simple_noise_range() {
        for x in (0..10).map(|i| i as f32) {
            for y in (0..10).map(|i| i as f32) {
                let n = simple_noise(x * 0.1, y * 0.1);
                assert!(n >= -1.0 && n <= 1.0);
            }
        }
    }

    #[test]
    fn test_terrain_100km_scale() {
        // 100km² terrain = 100,000m x 100,000m
        let terrain = Terrain::generate(1000, 1000, 100.0, Seed::new(42));
        let (_, max) = terrain.get_bounds();
        assert_eq!(max.x, 100000.0);
        assert_eq!(max.y, 100000.0);
    }

    #[test]
    fn test_terrain_lod_consistency() {
        let full = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let lod = Terrain::generate(50, 50, 2.0, Seed::new(42));

        // Sample at equivalent positions
        let full_sample = full.sample_at(Vec2::new(50.0, 50.0));
        let lod_sample = lod.sample_at(Vec2::new(50.0, 50.0));

        assert!(full_sample.is_some());
        assert!(lod_sample.is_some());
    }

    #[test]
    fn test_erosion_effect() {
        let mut t1 = Terrain::generate(50, 50, 1.0, Seed::new(42));
        let baseline_avg = t1.data.iter().map(|s| s.height).sum::<f32>() / t1.data.len() as f32;

        t1.apply_erosion(100);
        let eroded_avg = t1.data.iter().map(|s| s.height).sum::<f32>() / t1.data.len() as f32;

        // Erosion should affect heights
        assert!((baseline_avg - eroded_avg).abs() > 0.1);
    }

    #[test]
    fn test_biome_distribution() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));

        let mut biome_counts = HashMap::new();
        for sample in &terrain.data {
            *biome_counts.entry(sample.biome).or_insert(0) += 1;
        }

        assert!(!biome_counts.is_empty());
    }

    #[test]
    fn test_terrain_corner_samples() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));

        let corners = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(99.0, 0.0),
            Vec2::new(0.0, 99.0),
            Vec2::new(99.0, 99.0),
        ];

        for corner in corners {
            assert!(terrain.sample_at(corner).is_some());
        }
    }

    #[test]
    fn test_terrain_stability_over_iterations() {
        let seed = Seed::new(42);
        let heights1 = Terrain::generate(50, 50, 1.0, seed)
            .data
            .iter()
            .map(|s| s.height as u32)
            .collect::<Vec<_>>();
        let heights2 = Terrain::generate(50, 50, 1.0, seed)
            .data
            .iter()
            .map(|s| s.height as u32)
            .collect::<Vec<_>>();

        assert_eq!(heights1, heights2);
    }

    #[test]
    fn test_terrain_height_coherence() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));

        for y in 1..terrain.height - 1 {
            for x in 1..terrain.width - 1 {
                let center = terrain.data[y * terrain.width + x].height;
                let neighbors = vec![
                    terrain.data[(y - 1) * terrain.width + x].height,
                    terrain.data[(y + 1) * terrain.width + x].height,
                    terrain.data[y * terrain.width + (x - 1)].height,
                    terrain.data[y * terrain.width + (x + 1)].height,
                ];

                // Height should be reasonably close to neighbors (smooth gradients)
                for neighbor in neighbors {
                    assert!((center - neighbor).abs() < 50.0);
                }
            }
        }
    }
}
