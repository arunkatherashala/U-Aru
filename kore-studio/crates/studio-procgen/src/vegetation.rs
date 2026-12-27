//! Plant and vegetation placement and distribution.
use glam::Vec3;
use rand::Rng;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VegetationType { Grass, Bush, SmallTree, LargeTree, Flower, Rock }

#[derive(Clone, Debug)]
pub struct VegetationRules {
    pub plant_type: VegetationType,
    pub min_height: f32,
    pub max_height: f32,
    pub slope_tolerance: f32,
    pub base_density: f32,
    pub clustering_factor: f32,
}

impl VegetationRules {
    pub fn grass() -> Self {
        VegetationRules {
            plant_type: VegetationType::Grass,
            min_height: 10.0,
            max_height: 100.0,
            slope_tolerance: 30.0,
            base_density: 0.8,
            clustering_factor: 0.3,
        }
    }

    pub fn bush() -> Self {
        VegetationRules {
            plant_type: VegetationType::Bush,
            min_height: 20.0,
            max_height: 120.0,
            slope_tolerance: 25.0,
            base_density: 0.4,
            clustering_factor: 0.5,
        }
    }

    pub fn tree() -> Self {
        VegetationRules {
            plant_type: VegetationType::LargeTree,
            min_height: 30.0,
            max_height: 150.0,
            slope_tolerance: 20.0,
            base_density: 0.1,
            clustering_factor: 0.4,
        }
    }

    pub fn flower() -> Self {
        VegetationRules {
            plant_type: VegetationType::Flower,
            min_height: 15.0,
            max_height: 110.0,
            slope_tolerance: 35.0,
            base_density: 0.6,
            clustering_factor: 0.7,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Plant {
    pub position: Vec3,
    pub plant_type: VegetationType,
    pub scale: f32,
    pub rotation: f32,
    pub variation: Vec3,
}

impl Plant {
    pub fn new(position: Vec3, plant_type: VegetationType) -> Self {
        Plant { position, plant_type, scale: 1.0, rotation: 0.0, variation: Vec3::ONE }
    }

    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    pub fn with_rotation(mut self, rotation: f32) -> Self {
        self.rotation = rotation;
        self
    }
}

#[derive(Clone, Debug)]
pub struct DensityMap {
    pub data: Vec<f32>,
    pub width: usize,
    pub height: usize,
}

impl DensityMap {
    pub fn new(width: usize, height: usize) -> Self {
        DensityMap { data: vec![0.5; width * height], width, height }
    }

    pub fn get(&self, x: usize, y: usize) -> Option<f32> {
        if x < self.width && y < self.height {
            Some(self.data[y * self.width + x])
        } else {
            None
        }
    }

    pub fn set(&mut self, x: usize, y: usize, value: f32) {
        if x < self.width && y < self.height {
            self.data[y * self.width + x] = value.clamp(0.0, 1.0);
        }
    }

    pub fn fill_uniform(&mut self, value: f32) {
        let clamped = value.clamp(0.0, 1.0);
        self.data.iter_mut().for_each(|v| *v = clamped);
    }

    pub fn add_radial_gradient(&mut self, center_x: usize, center_y: usize, radius: f32, strength: f32) {
        for y in 0..self.height {
            for x in 0..self.width {
                let dx = (x as f32 - center_x as f32).abs();
                let dy = (y as f32 - center_y as f32).abs();
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < radius {
                    let falloff = 1.0 - (dist / radius);
                    let idx = y * self.width + x;
                    self.data[idx] = (self.data[idx] + falloff * strength).clamp(0.0, 1.0);
                }
            }
        }
    }
}

pub struct VegetationGenerator {
    seed: u32,
    rng: rand::rngs::StdRng,
}

impl VegetationGenerator {
    pub fn new(seed: u32) -> Self {
        let rng = rand::rngs::StdRng::seed_from_u64(seed as u64);
        VegetationGenerator { seed, rng }
    }

    pub fn scatter(
        &mut self,
        width: usize,
        height: usize,
        heightmap: &[f32],
        rules: &VegetationRules,
        density_map: &DensityMap,
    ) -> Vec<Plant> {
        let mut plants = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let idx = y * width + x;
                if idx >= heightmap.len() { continue; }
                let h = heightmap[idx];
                let density = density_map.get(x, y).unwrap_or(0.5);
                if h >= rules.min_height && h <= rules.max_height {
                    if self.rng.gen::<f32>() < rules.base_density * density {
                        let plant = Plant::new(
                            Vec3::new(x as f32, h, y as f32),
                            rules.plant_type,
                        )
                        .with_scale(0.8 + self.rng.gen::<f32>() * 0.4)
                        .with_rotation(self.rng.gen::<f32>() * std::f32::consts::TAU);
                        plants.push(plant);
                    }
                }
            }
        }
        plants
    }

    pub fn cluster(
        &mut self,
        cluster_centers: Vec<Vec3>,
        rules: &VegetationRules,
        cluster_radius: f32,
        density_map: &DensityMap,
    ) -> Vec<Plant> {
        let mut plants = Vec::new();
        for center in cluster_centers {
            let cluster_size = ((cluster_radius * cluster_radius * std::f32::consts::PI) as usize).max(1);
            for _ in 0..cluster_size {
                let angle = self.rng.gen::<f32>() * std::f32::consts::TAU;
                let dist = self.rng.gen::<f32>() * cluster_radius;
                let x = (center.x + dist * angle.cos()) as usize;
                let y = (center.z as usize);
                let density = density_map.get(x, y).unwrap_or(0.5);
                if self.rng.gen::<f32>() < rules.clustering_factor * density {
                    let plant = Plant::new(
                        Vec3::new(center.x + dist * angle.cos(), center.y, center.z + dist * angle.sin()),
                        rules.plant_type,
                    )
                    .with_scale(0.7 + self.rng.gen::<f32>() * 0.5);
                    plants.push(plant);
                }
            }
        }
        plants
    }

    pub fn distribution_map(
        &mut self,
        width: usize,
        height: usize,
        heightmap: &[f32],
        biome_constraints: &[(f32, f32)],
    ) -> DensityMap {
        let mut map = DensityMap::new(width, height);
        for y in 0..height {
            for x in 0..width {
                let idx = y * width + x;
                if idx < heightmap.len() {
                    let h = heightmap[idx];
                    let mut density = 0.5;
                    for (min_h, max_h) in biome_constraints {
                        if h >= *min_h && h <= *max_h {
                            density = 0.8;
                            break;
                        }
                    }
                    map.set(x, y, density);
                }
            }
        }
        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vegetation_type_creation() {
        let veg_type = VegetationType::Grass;
        assert_eq!(veg_type, VegetationType::Grass);
    }

    #[test]
    fn test_vegetation_rules_grass() {
        let rules = VegetationRules::grass();
        assert_eq!(rules.plant_type, VegetationType::Grass);
        assert!(rules.base_density > 0.0);
    }

    #[test]
    fn test_vegetation_rules_tree() {
        let rules = VegetationRules::tree();
        assert_eq!(rules.plant_type, VegetationType::LargeTree);
        assert!(rules.base_density < 0.2);
    }

    #[test]
    fn test_plant_creation() {
        let plant = Plant::new(Vec3::new(10.0, 50.0, 20.0), VegetationType::Grass);
        assert_eq!(plant.position, Vec3::new(10.0, 50.0, 20.0));
        assert_eq!(plant.plant_type, VegetationType::Grass);
        assert_eq!(plant.scale, 1.0);
    }

    #[test]
    fn test_plant_with_scale() {
        let plant = Plant::new(Vec3::ZERO, VegetationType::Bush)
            .with_scale(1.5);
        assert_eq!(plant.scale, 1.5);
    }

    #[test]
    fn test_plant_with_rotation() {
        let plant = Plant::new(Vec3::ZERO, VegetationType::Flower)
            .with_rotation(45.0);
        assert_eq!(plant.rotation, 45.0);
    }

    #[test]
    fn test_density_map_creation() {
        let map = DensityMap::new(64, 64);
        assert_eq!(map.width, 64);
        assert_eq!(map.height, 64);
        assert_eq!(map.data.len(), 64 * 64);
    }

    #[test]
    fn test_density_map_get_set() {
        let mut map = DensityMap::new(10, 10);
        map.set(5, 5, 0.75);
        assert_eq!(map.get(5, 5), Some(0.75));
    }

    #[test]
    fn test_density_map_clamping() {
        let mut map = DensityMap::new(10, 10);
        map.set(0, 0, 1.5);
        assert_eq!(map.get(0, 0), Some(1.0));
    }

    #[test]
    fn test_density_map_fill_uniform() {
        let mut map = DensityMap::new(20, 20);
        map.fill_uniform(0.3);
        for y in 0..20 {
            for x in 0..20 {
                assert_eq!(map.get(x, y), Some(0.3));
            }
        }
    }

    #[test]
    fn test_density_map_radial_gradient() {
        let mut map = DensityMap::new(100, 100);
        map.fill_uniform(0.0);
        map.add_radial_gradient(50, 50, 20.0, 1.0);
        assert!(map.get(50, 50).unwrap() > 0.5);
        assert!(map.get(0, 0).unwrap() < 0.5);
    }

    #[test]
    fn test_vegetation_generator_creation() {
        let gen = VegetationGenerator::new(42);
        assert_eq!(gen.seed, 42);
    }

    #[test]
    fn test_scatter_vegetation() {
        let mut gen = VegetationGenerator::new(123);
        let heightmap = vec![50.0; 100];
        let rules = VegetationRules::grass();
        let density = DensityMap::new(10, 10);
        let plants = gen.scatter(10, 10, &heightmap, &rules, &density);
        assert!(plants.len() > 0);
        assert!(plants.iter().all(|p| p.plant_type == VegetationType::Grass));
    }

    #[test]
    fn test_scatter_respects_density() {
        let mut gen = VegetationGenerator::new(456);
        let heightmap = vec![50.0; 100];
        let rules = VegetationRules::grass();
        let mut low_density = DensityMap::new(10, 10);
        low_density.fill_uniform(0.1);
        let mut high_density = DensityMap::new(10, 10);
        high_density.fill_uniform(0.9);
        let low_plants = gen.scatter(10, 10, &heightmap, &rules, &low_density);
        let mut gen2 = VegetationGenerator::new(456);
        let high_plants = gen2.scatter(10, 10, &heightmap, &rules, &high_density);
        assert!(high_plants.len() > low_plants.len());
    }

    #[test]
    fn test_cluster_vegetation() {
        let mut gen = VegetationGenerator::new(789);
        let centers = vec![Vec3::new(50.0, 50.0, 50.0)];
        let rules = VegetationRules::bush();
        let density = DensityMap::new(100, 100);
        let plants = gen.cluster(centers, &rules, 15.0, &density);
        assert!(plants.len() > 0);
        assert!(plants.iter().all(|p| p.plant_type == VegetationType::Bush));
    }

    #[test]
    fn test_distribution_map() {
        let mut gen = VegetationGenerator::new(999);
        let heightmap = vec![
            20.0, 50.0, 80.0, 100.0,
            30.0, 60.0, 90.0, 110.0,
            40.0, 70.0, 100.0, 120.0,
            50.0, 80.0, 110.0, 130.0,
        ];
        let biome_constraints = vec![(40.0, 100.0)];
        let map = gen.distribution_map(4, 4, &heightmap, &biome_constraints);
        assert_eq!(map.width, 4);
        assert_eq!(map.height, 4);
    }

    #[test]
    fn test_vegetation_deterministic() {
        let heightmap = vec![50.0; 100];
        let rules = VegetationRules::grass();
        let density = DensityMap::new(10, 10);
        let mut gen1 = VegetationGenerator::new(555);
        let plants1 = gen1.scatter(10, 10, &heightmap, &rules, &density);
        let mut gen2 = VegetationGenerator::new(555);
        let plants2 = gen2.scatter(10, 10, &heightmap, &rules, &density);
        assert_eq!(plants1.len(), plants2.len());
        for i in 0..plants1.len() {
            assert_eq!(plants1[i].position, plants2[i].position);
            assert_eq!(plants1[i].plant_type, plants2[i].plant_type);
        }
    }

    #[test]
    fn test_all_vegetation_types() {
        let types = vec![
            VegetationType::Grass,
            VegetationType::Bush,
            VegetationType::SmallTree,
            VegetationType::LargeTree,
            VegetationType::Flower,
            VegetationType::Rock,
        ];
        for veg_type in types {
            let plant = Plant::new(Vec3::ZERO, veg_type);
            assert_eq!(plant.plant_type, veg_type);
        }
    }

    #[test]
    fn test_vegetation_rules_parameters() {
        let bush_rules = VegetationRules::bush();
        let tree_rules = VegetationRules::tree();
        assert!(tree_rules.base_density < bush_rules.base_density);
        assert!(tree_rules.slope_tolerance < bush_rules.slope_tolerance);
    }

    #[test]
    fn test_plant_variation_applied() {
        let mut gen = VegetationGenerator::new(111);
        let heightmap = vec![60.0; 36];
        let rules = VegetationRules::flower();
        let density = DensityMap::new(6, 6);
        let plants = gen.scatter(6, 6, &heightmap, &rules, &density);
        let scales: Vec<_> = plants.iter().map(|p| p.scale).collect();
        let min_scale = scales.iter().cloned().fold(f32::INFINITY, f32::min);
        let max_scale = scales.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        assert!(max_scale - min_scale > 0.1);
    }
}
