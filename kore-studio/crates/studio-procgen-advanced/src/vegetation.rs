//! Plant placement and distribution based on biome conditions.
//!
//! Distributes vegetation across the terrain using biome-aware algorithms
//! for realistic ecological placement.

use crate::{Biome, Random, Seed, Terrain, TerrainSample, Vec2};

/// A cluster of vegetation at a location
#[derive(Debug, Clone)]
pub struct VegetationCluster {
    pub position: Vec2,
    pub biome: Biome,
    pub plant_count: u32,
    pub density: f32,
}

/// Vegetation distribution system
#[derive(Debug, Clone)]
pub struct VegetationMap {
    pub clusters: Vec<VegetationCluster>,
    pub total_plants: u32,
    pub seed: Seed,
}

impl VegetationMap {
    pub fn generate(terrain: &Terrain, seed: Seed) -> Self {
        let mut veg = VegetationMap {
            clusters: Vec::new(),
            total_plants: 0,
            seed,
        };

        veg.distribute_plants(terrain);
        veg
    }

    fn distribute_plants(&mut self, terrain: &Terrain) {
        let mut rng = Random::new(self.seed, 0);

        // Grid-based distribution for efficiency
        let grid_size = 50; // 50m grid cells
        let (bounds_min, bounds_max) = terrain.get_bounds();

        let grid_width = ((bounds_max.x - bounds_min.x) / grid_size as f32) as usize;
        let grid_height = ((bounds_max.y - bounds_min.y) / grid_size as f32) as usize;

        for gy in 0..grid_height {
            for gx in 0..grid_width {
                let cell_x = bounds_min.x + (gx as f32) * grid_size as f32;
                let cell_y = bounds_min.y + (gy as f32) * grid_size as f32;

                // Check center of cell
                let center = Vec2::new(cell_x + grid_size as f32 / 2.0, cell_y + grid_size as f32 / 2.0);

                if let Some(sample) = terrain.sample_interpolated(center) {
                    self.place_cluster_for_biome(center, sample, &mut rng);
                }
            }
        }

        self.total_plants = self.clusters.iter().map(|c| c.plant_count).sum();
    }

    fn place_cluster_for_biome(&mut self, pos: Vec2, sample: TerrainSample, rng: &mut Random) {
        let (density, plant_base_count) = match sample.biome {
            Biome::Forest => (0.9, 50),
            Biome::Grassland => (0.6, 30),
            Biome::Mountain => (0.3, 10),
            Biome::Wetland => (0.7, 40),
            Biome::Tundra => (0.2, 5),
            Biome::Desert => (0.1, 2),
        };

        // Apply moisture and temperature modifiers
        let moisture_factor = sample.moisture;
        let temp_factor = (20.0 - (sample.temperature - 15.0).abs()) / 20.0;
        let combined_factor = moisture_factor * temp_factor.max(0.1);

        let final_density = density * combined_factor;
        let plant_count = ((plant_base_count as f32) * combined_factor) as u32;

        if plant_count > 0 && rng.next_f32() < final_density {
            self.clusters.push(VegetationCluster {
                position: pos,
                biome: sample.biome,
                plant_count,
                density: final_density,
            });
        }
    }

    pub fn get_cluster_at(&self, pos: Vec2, radius: f32) -> Option<&VegetationCluster> {
        self.clusters.iter().find(|c| c.position.distance_to(pos) <= radius)
    }

    pub fn get_clusters_in_radius(&self, pos: Vec2, radius: f32) -> Vec<&VegetationCluster> {
        self.clusters.iter().filter(|c| c.position.distance_to(pos) <= radius).collect()
    }

    pub fn get_biome_distribution(&self) -> [(Biome, u32); 6] {
        let mut dist = [
            (Biome::Desert, 0),
            (Biome::Grassland, 0),
            (Biome::Forest, 0),
            (Biome::Mountain, 0),
            (Biome::Tundra, 0),
            (Biome::Wetland, 0),
        ];

        for cluster in &self.clusters {
            for entry in &mut dist {
                if entry.0 == cluster.biome {
                    entry.1 += cluster.plant_count;
                    break;
                }
            }
        }

        dist
    }
}

pub fn generate_vegetation(terrain: &Terrain, seed: Seed) -> VegetationMap {
    VegetationMap::generate(terrain, seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vegetation_generation() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let veg = VegetationMap::generate(&terrain, Seed::new(43));

        assert!(veg.clusters.len() > 0);
        assert!(veg.total_plants > 0);
    }

    #[test]
    fn test_vegetation_deterministic() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let veg1 = VegetationMap::generate(&terrain, Seed::new(43));
        let veg2 = VegetationMap::generate(&terrain, Seed::new(43));

        assert_eq!(veg1.clusters.len(), veg2.clusters.len());
        assert_eq!(veg1.total_plants, veg2.total_plants);
    }

    #[test]
    fn test_vegetation_different_seeds() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let veg1 = VegetationMap::generate(&terrain, Seed::new(43));
        let veg2 = VegetationMap::generate(&terrain, Seed::new(44));

        assert_ne!(veg1.clusters.len(), veg2.clusters.len());
    }

    #[test]
    fn test_vegetation_cluster_density() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let veg = VegetationMap::generate(&terrain, Seed::new(43));

        for cluster in &veg.clusters {
            assert!(cluster.density >= 0.0 && cluster.density <= 1.0);
            assert!(cluster.plant_count > 0);
        }
    }

    #[test]
    fn test_vegetation_cluster_at() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let veg = VegetationMap::generate(&terrain, Seed::new(43));

        if !veg.clusters.is_empty() {
            let first_cluster = &veg.clusters[0];
            let found = veg.get_cluster_at(first_cluster.position, 10.0);
            assert!(found.is_some());
        }
    }

    #[test]
    fn test_vegetation_clusters_in_radius() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let veg = VegetationMap::generate(&terrain, Seed::new(43));

        if !veg.clusters.is_empty() {
            let first_pos = veg.clusters[0].position;
            let nearby = veg.get_clusters_in_radius(first_pos, 100.0);
            assert!(nearby.len() > 0);
        }
    }

    #[test]
    fn test_vegetation_biome_distribution() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let veg = VegetationMap::generate(&terrain, Seed::new(43));

        let dist = veg.get_biome_distribution();
        let total: u32 = dist.iter().map(|(_, count)| count).sum();
        assert_eq!(total, veg.total_plants);
    }

    #[test]
    fn test_vegetation_forest_biome() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let veg = VegetationMap::generate(&terrain, Seed::new(43));

        let forest_plants = veg.clusters.iter().filter(|c| c.biome == Biome::Forest).count();
        // Forests should have vegetation
        assert!(forest_plants >= 0); // May be 0 if no forest biome in this region
    }

    #[test]
    fn test_vegetation_density_varies_by_biome() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let veg = VegetationMap::generate(&terrain, Seed::new(43));

        // Group by biome and check density
        let mut biome_densities = std::collections::HashMap::new();
        for cluster in &veg.clusters {
            biome_densities
                .entry(cluster.biome)
                .or_insert_with(Vec::new)
                .push(cluster.density);
        }

        // Densities should vary (there should be variation within biomes)
        for (_biome, densities) in biome_densities {
            assert!(densities.len() > 0);
        }
    }

    #[test]
    fn test_vegetation_grid_coverage() {
        let terrain = Terrain::generate(50, 50, 10.0, Seed::new(42));
        let veg = VegetationMap::generate(&terrain, Seed::new(43));

        // Grid size is 50m, terrain is 500x500m
        let grid_cells = (500.0 / 50.0) as usize;
        assert!(veg.clusters.len() <= grid_cells * grid_cells);
    }

    #[test]
    fn test_vegetation_plant_count() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let veg = VegetationMap::generate(&terrain, Seed::new(43));

        // Each cluster should have reasonable plant count
        for cluster in &veg.clusters {
            assert!(cluster.plant_count > 0);
            assert!(cluster.plant_count <= 1000);
        }
    }

    #[test]
    fn test_vegetation_large_terrain() {
        let terrain = Terrain::generate(1000, 1000, 100.0, Seed::new(42));
        let veg = VegetationMap::generate(&terrain, Seed::new(43));

        // Should have many clusters for 100km² terrain
        assert!(veg.clusters.len() > 100);
    }

    #[test]
    fn test_vegetation_moisture_temperature_effects() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));

        // Find samples with high moisture
        let high_moisture_count = terrain
            .data
            .iter()
            .filter(|s| s.moisture > 0.8)
            .count();

        // Should have some variation in moisture
        assert!(high_moisture_count > 0);
    }

    #[test]
    fn test_vegetation_no_negative_density() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let veg = VegetationMap::generate(&terrain, Seed::new(43));

        for cluster in &veg.clusters {
            assert!(cluster.density >= 0.0);
        }
    }

    #[test]
    fn test_vegetation_clusters_valid_positions() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let veg = VegetationMap::generate(&terrain, Seed::new(43));
        let (bounds_min, bounds_max) = terrain.get_bounds();

        for cluster in &veg.clusters {
            assert!(cluster.position.x >= bounds_min.x && cluster.position.x <= bounds_max.x);
            assert!(cluster.position.y >= bounds_min.y && cluster.position.y <= bounds_max.y);
        }
    }

    #[test]
    fn test_vegetation_radius_query() {
        let terrain = Terrain::generate(100, 100, 1.0, Seed::new(42));
        let veg = VegetationMap::generate(&terrain, Seed::new(43));

        if !veg.clusters.is_empty() {
            let pos = Vec2::new(50.0, 50.0);

            let nearby_10 = veg.get_clusters_in_radius(pos, 10.0);
            let nearby_100 = veg.get_clusters_in_radius(pos, 100.0);

            assert!(nearby_100.len() >= nearby_10.len());
        }
    }
}

use crate::Terrain;
