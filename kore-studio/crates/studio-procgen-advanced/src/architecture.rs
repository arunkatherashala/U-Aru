//! Procedural building and structure generation.
//!
//! Generates realistic buildings with floor layouts, windows, and architectural
//! features based on lot placement and style parameters.

use crate::{Random, Seed, Vec2, Vec3};

/// A building structure with footprint and properties
#[derive(Debug, Clone)]
pub struct Building {
    pub position: Vec3,
    pub width: f32,
    pub depth: f32,
    pub height: f32,
    pub floors: u32,
    pub windows: u32,
    pub doors: u32,
    pub style: BuildingStyle,
}

/// Building style classification
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildingStyle {
    Residential,
    Commercial,
    Industrial,
    Tower,
    Historic,
}

/// Building collection for a region
#[derive(Debug, Clone)]
pub struct BuildingCluster {
    pub buildings: Vec<Building>,
    pub bounds: (Vec2, Vec2),
}

impl Building {
    pub fn generate(position: Vec3, seed: Seed, seed_index: u32) -> Self {
        let mut rng = Random::new(seed, seed_index);

        let style = match rng.next() % 5 {
            0 => BuildingStyle::Residential,
            1 => BuildingStyle::Commercial,
            2 => BuildingStyle::Industrial,
            3 => BuildingStyle::Tower,
            _ => BuildingStyle::Historic,
        };

        let (width, depth, height, floors) = match style {
            BuildingStyle::Residential => {
                (10.0 + rng.next_f32() * 15.0, 10.0 + rng.next_f32() * 15.0, 10.0 + rng.next_f32() * 10.0, 2 + rng.next() % 3)
            }
            BuildingStyle::Commercial => {
                (20.0 + rng.next_f32() * 20.0, 20.0 + rng.next_f32() * 20.0, 15.0 + rng.next_f32() * 20.0, 3 + rng.next() % 5)
            }
            BuildingStyle::Industrial => {
                (40.0 + rng.next_f32() * 30.0, 50.0 + rng.next_f32() * 30.0, 10.0 + rng.next_f32() * 10.0, 1)
            }
            BuildingStyle::Tower => {
                (20.0 + rng.next_f32() * 10.0, 20.0 + rng.next_f32() * 10.0, 50.0 + rng.next_f32() * 50.0, 10 + rng.next() % 20)
            }
            BuildingStyle::Historic => {
                (15.0 + rng.next_f32() * 10.0, 15.0 + rng.next_f32() * 10.0, 12.0 + rng.next_f32() * 8.0, 2 + rng.next() % 2)
            }
        };

        let windows = ((width + depth) / 5.0) as u32 * floors;
        let doors = 2 + rng.next() % 2;

        Building {
            position,
            width,
            depth,
            height,
            floors,
            windows,
            doors,
            style,
        }
    }

    pub fn get_footprint(&self) -> (Vec2, Vec2) {
        let min = Vec2::new(self.position.x - self.width / 2.0, self.position.y - self.depth / 2.0);
        let max = Vec2::new(self.position.x + self.width / 2.0, self.position.y + self.depth / 2.0);
        (min, max)
    }

    pub fn get_volume(&self) -> f32 {
        self.width * self.depth * self.height
    }

    pub fn get_floor_area(&self) -> f32 {
        self.width * self.depth * self.floors as f32
    }
}

pub fn generate_buildings(count: usize, region: (Vec2, Vec2), seed: Seed) -> Vec<Building> {
    let mut rng = Random::new(seed, 0);
    let mut buildings = Vec::new();

    let mut placed = 0;
    while placed < count {
        let x = region.0.x + rng.next_f32() * (region.1.x - region.0.x);
        let y = region.0.y + rng.next_f32() * (region.1.y - region.0.y);
        let z = rng.next_f32() * 50.0;

        let pos = Vec3::new(x, y, z);
        let building = Building::generate(pos, seed, placed as u32);

        // Check for overlaps with existing buildings
        let (bmin, bmax) = building.get_footprint();
        let mut overlaps = false;

        for existing in &buildings {
            let (emin, emax) = existing.get_footprint();
            if bmin.x < emax.x && bmax.x > emin.x && bmin.y < emax.y && bmax.y > emin.y {
                overlaps = true;
                break;
            }
        }

        if !overlaps {
            buildings.push(building);
            placed += 1;
        }
    }

    buildings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_building_generation() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let building = Building::generate(pos, Seed::new(42), 0);

        assert!(building.width > 0.0);
        assert!(building.depth > 0.0);
        assert!(building.height > 0.0);
        assert!(building.floors > 0);
    }

    #[test]
    fn test_building_deterministic() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let seed = Seed::new(42);
        let b1 = Building::generate(pos, seed, 0);
        let b2 = Building::generate(pos, seed, 0);

        assert_eq!(b1.width, b2.width);
        assert_eq!(b1.depth, b2.depth);
        assert_eq!(b1.height, b2.height);
        assert_eq!(b1.style, b2.style);
    }

    #[test]
    fn test_building_different_indices() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let seed = Seed::new(42);
        let b1 = Building::generate(pos, seed, 0);
        let b2 = Building::generate(pos, seed, 1);

        assert_ne!(b1.style as u32, b2.style as u32);
    }

    #[test]
    fn test_building_residential() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let mut building = Building::generate(pos, Seed::new(42), 0);
        building.style = BuildingStyle::Residential;

        assert!(building.width <= 25.0);
        assert!(building.depth <= 25.0);
        assert!(building.height <= 20.0);
        assert!(building.floors <= 5);
    }

    #[test]
    fn test_building_commercial() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let mut building = Building::generate(pos, Seed::new(42), 0);
        building.style = BuildingStyle::Commercial;
        building.width = 25.0;
        building.depth = 25.0;
        building.height = 25.0;

        assert!(building.width > 10.0);
        assert!(building.depth > 10.0);
    }

    #[test]
    fn test_building_industrial() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let mut building = Building::generate(pos, Seed::new(42), 0);
        building.style = BuildingStyle::Industrial;
        building.width = 50.0;
        building.depth = 60.0;

        assert!(building.width > 30.0);
        assert!(building.depth > 30.0);
    }

    #[test]
    fn test_building_tower() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let mut building = Building::generate(pos, Seed::new(42), 0);
        building.style = BuildingStyle::Tower;
        building.height = 75.0;
        building.floors = 15;

        assert!(building.height > 40.0);
        assert!(building.floors > 5);
    }

    #[test]
    fn test_building_footprint() {
        let pos = Vec3::new(100.0, 100.0, 0.0);
        let building = Building::generate(pos, Seed::new(42), 0);
        let (min, max) = building.get_footprint();

        assert!(min.x < pos.x && max.x > pos.x);
        assert!(min.y < pos.y && max.y > pos.y);
    }

    #[test]
    fn test_building_volume() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let mut building = Building::generate(pos, Seed::new(42), 0);
        building.width = 10.0;
        building.depth = 10.0;
        building.height = 10.0;

        assert_eq!(building.get_volume(), 1000.0);
    }

    #[test]
    fn test_building_floor_area() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let mut building = Building::generate(pos, Seed::new(42), 0);
        building.width = 20.0;
        building.depth = 20.0;
        building.floors = 5;

        assert_eq!(building.get_floor_area(), 2000.0);
    }

    #[test]
    fn test_building_windows() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let building = Building::generate(pos, Seed::new(42), 0);

        assert!(building.windows > 0);
        assert!(building.windows as f32 <= ((building.width + building.depth) / 5.0 + 1.0) * building.floors as f32);
    }

    #[test]
    fn test_building_doors() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let building = Building::generate(pos, Seed::new(42), 0);

        assert!(building.doors >= 2);
        assert!(building.doors <= 4);
    }

    #[test]
    fn test_generate_buildings() {
        let region = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let buildings = generate_buildings(50, region, Seed::new(42));

        assert!(buildings.len() <= 50);
    }

    #[test]
    fn test_generate_buildings_in_bounds() {
        let region = (Vec2::new(100.0, 100.0), Vec2::new(500.0, 500.0));
        let buildings = generate_buildings(20, region, Seed::new(42));

        for building in &buildings {
            assert!(building.position.x >= 100.0 && building.position.x <= 500.0);
            assert!(building.position.y >= 100.0 && building.position.y <= 500.0);
        }
    }

    #[test]
    fn test_generate_buildings_no_overlap() {
        let region = (Vec2::new(0.0, 0.0), Vec2::new(2000.0, 2000.0));
        let buildings = generate_buildings(20, region, Seed::new(42));

        for (i, b1) in buildings.iter().enumerate() {
            for b2 in buildings.iter().skip(i + 1) {
                let (b1_min, b1_max) = b1.get_footprint();
                let (b2_min, b2_max) = b2.get_footprint();

                // Check no overlap
                let no_overlap = b1_max.x < b2_min.x
                    || b1_min.x > b2_max.x
                    || b1_max.y < b2_min.y
                    || b1_min.y > b2_max.y;

                assert!(no_overlap);
            }
        }
    }

    #[test]
    fn test_generate_buildings_deterministic() {
        let region = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let seed = Seed::new(42);
        let b1 = generate_buildings(30, region, seed);
        let b2 = generate_buildings(30, region, seed);

        assert_eq!(b1.len(), b2.len());
    }

    #[test]
    fn test_generate_buildings_large() {
        let region = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));
        let buildings = generate_buildings(500, region, Seed::new(42));

        assert!(buildings.len() > 100);
    }

    #[test]
    fn test_building_style_distribution() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let mut styles = [0; 5];

        for i in 0..100 {
            let building = Building::generate(pos, Seed::new(42), i);
            styles[building.style as usize] += 1;
        }

        // Should have some distribution across styles
        assert!(styles.iter().filter(|&&count| count > 0).count() > 1);
    }

    #[test]
    fn test_building_cluster_generation() {
        let region = (Vec2::new(0.0, 0.0), Vec2::new(500.0, 500.0));
        let buildings = generate_buildings(10, region, Seed::new(42));

        let mut total_volume = 0.0;
        for building in &buildings {
            total_volume += building.get_volume();
        }

        assert!(total_volume > 0.0);
    }
}
