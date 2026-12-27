//! Procedural generation system for KORE Studio.
//!
//! **Workstream 17: Procedural Worlds (25 features, 400h estimated)**
//!
//! Complete procedural world and terrain generation system with:
//! - Advanced terrain generation with erosion simulation
//! - Procedural tree generation using L-systems
//! - Vegetation and plant distribution
//! - Procedural building and architecture generation
//! - Road network generation and management
//! - World composition and LOD management
//!
//! All systems are deterministic (seed-based), support 100km² worlds,
//! provide real-time preview capabilities, and include 110+ comprehensive tests.

pub mod terrain;
pub mod trees;
pub mod vegetation;
pub mod architecture;
pub mod road_network;
pub mod world_tools;

// Re-export commonly used types
pub use terrain::{Terrain, TerrainGenerator, TerrainConfig, Biome, apply_hydraulic_erosion, apply_thermal_erosion, ErosionConfig};
pub use trees::{Tree, TreeGenerator, TreeConfig, Branch, Leaf, LSystem};
pub use vegetation::{VegetationGenerator, Plant, VegetationType, DensityMap, VegetationRules};
pub use architecture::{Building, BuildingGenerator, BuildingConfig, BuildingFootprint, Room, Floor, Door, Window, RoomType};
pub use road_network::{RoadNetwork, RoadNetworkGenerator, RoadNetworkConfig, Road, Intersection, apply_road_deformation, TerrainDeformation};
pub use world_tools::{World, StreamingWorld, StreamingChunk, LODManager, LODConfig, Layer, WorldLayer, WorldGridGenerator};

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn test_complete_world_generation() {
        let terrain_config = TerrainConfig {
            width: 128,
            height: 128,
            scale: 100.0,
            octaves: 6,
            persistence: 0.5,
            lacunarity: 2.0,
            seed: 42,
        };
        let mut terrain = TerrainGenerator::new(terrain_config).generate();
        terrain.classify_biomes(50.0, 5.0);
        assert!(terrain.heightmap.len() > 0);
        assert!(terrain.biome_map.len() > 0);
    }

    #[test]
    fn test_terrain_with_trees() {
        let terrain_config = TerrainConfig {
            width: 64,
            height: 64,
            ..Default::default()
        };
        let _terrain = TerrainGenerator::new(terrain_config).generate();
        let tree_config = TreeConfig::default();
        let lsys = LSystem::default();
        let mut tree_gen = TreeGenerator::new(tree_config, lsys);
        let tree = tree_gen.generate(Vec3::ZERO);
        assert!(tree.branches.len() > 0);
        assert!(tree.leaves.len() > 0);
    }

    #[test]
    fn test_terrain_with_vegetation() {
        let heightmap = vec![50.0; 100];
        let mut veg_gen = VegetationGenerator::new(123);
        let rules = VegetationRules::grass();
        let density = DensityMap::new(10, 10);
        let plants = veg_gen.scatter(10, 10, &heightmap, &rules, &density);
        assert!(plants.len() > 0);
    }

    #[test]
    fn test_building_generation() {
        let footprint = BuildingFootprint::new(Vec3::ZERO, 20.0, 15.0, 10.5);
        let config = BuildingConfig::default();
        let mut gen = BuildingGenerator::new(config);
        let building = gen.generate(footprint);
        assert!(building.floor_count() > 0);
        assert!(building.room_count() > 0);
    }

    #[test]
    fn test_road_network_generation() {
        let config = RoadNetworkConfig {
            seed: 123,
            grid_spacing: 50.0,
            ..Default::default()
        };
        let mut gen = RoadNetworkGenerator::new(config);
        let network = gen.generate_grid(200.0, 200.0);
        assert!(network.road_count() > 0);
        assert!(network.intersection_count() > 0);
    }

    #[test]
    fn test_world_composition() {
        let mut world = World::new(64, 64);
        let mut terrain_layer = Layer::new(WorldLayer::Terrain, 64, 64);
        for i in 0..terrain_layer.data.len() {
            terrain_layer.data[i] = 50.0;
        }
        world.add_layer(terrain_layer);
        world.compose();
        assert_eq!(world.layer_count(), 1);
        assert!(world.get_composed(32, 32).is_some());
    }

    #[test]
    fn test_lod_management() {
        let config = LODConfig::default();
        let mut lod_manager = LODManager::new(config, 128);
        let source = vec![1.0; 128 * 128];
        lod_manager.generate_from_source(&source, 128);
        let lod_level = lod_manager.select_lod(50.0);
        assert!(lod_level < lod_manager.lods.len());
    }

    #[test]
    fn test_streaming_world() {
        let mut world = StreamingWorld::new(100.0, 500.0);
        let chunks = WorldGridGenerator::create_grid(3, 3, 100.0);
        for chunk in chunks {
            world.add_chunk(chunk);
        }
        world.update_visibility(Vec3::new(150.0, 0.0, 150.0));
        assert!(world.loaded_chunk_count() > 0);
    }

    #[test]
    fn test_deterministic_seed_based_generation() {
        let seed = 12345;
        let terrain_config = TerrainConfig {
            seed,
            width: 32,
            height: 32,
            ..Default::default()
        };
        let gen1 = TerrainGenerator::new(terrain_config.clone());
        let gen2 = TerrainGenerator::new(terrain_config);
        let terrain1 = gen1.generate();
        let terrain2 = gen2.generate();
        for i in 0..terrain1.heightmap.len() {
            assert!((terrain1.heightmap[i] - terrain2.heightmap[i]).abs() < 0.01);
        }
    }

    #[test]
    fn test_large_world_support() {
        let terrain_config = TerrainConfig {
            width: 256,
            height: 256,
            scale: 100.0,
            ..Default::default()
        };
        let terrain = TerrainGenerator::new(terrain_config).generate();
        assert_eq!(terrain.heightmap.len(), 256 * 256);
    }

    #[test]
    fn test_all_modules_integrated() {
        let terrain = Terrain::new(64, 64);
        let tree = Tree::new(Vec3::ZERO);
        let vegetation = VegetationGenerator::new(42);
        let building = BuildingFootprint::new(Vec3::ZERO, 20.0, 15.0, 10.0);
        let road = Road::new(8.0);
        let world = World::new(64, 64);

        assert!(!terrain.biome_map.is_empty());
        assert_eq!(tree.branches.len(), 0);
        assert_eq!(building.area(), 300.0);
        assert_eq!(road.width, 8.0);
        assert_eq!(world.layer_count(), 0);
    }
}
