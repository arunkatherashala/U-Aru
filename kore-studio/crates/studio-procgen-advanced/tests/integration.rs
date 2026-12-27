use studio_procgen_advanced::*;

#[test]
fn test_full_world_generation() {
    let seed = Seed::new(42);
    let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));

    // Generate all systems
    let terrain = generate_terrain(100, 100, 100.0, seed);
    let trees = generate_forest(50, seed);
    let vegetation = generate_vegetation(&terrain, seed);
    let buildings = generate_buildings(20, bounds, seed);
    let roads = generate_road_network(bounds, seed);

    assert!(!terrain.data.is_empty());
    assert!(!trees.is_empty());
    assert!(!vegetation.clusters.is_empty());
    assert!(!buildings.is_empty());
    assert!(!roads.segments.is_empty());
}

#[test]
fn test_world_composition() {
    let seed = Seed::new(42);
    let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));

    let mut world = world_tools::World::new(bounds, seed);
    world.stream_around_camera(world_tools::CHUNK_SIZE * 2.0);

    assert!(world.get_loaded_chunk_count() > 0);
    assert_eq!(world.bounds, bounds);
}

#[test]
fn test_terrain_biomes_match_vegetation() {
    let seed = Seed::new(42);
    let terrain = generate_terrain(100, 100, 1.0, seed);
    let vegetation = generate_vegetation(&terrain, seed);

    // All vegetation should be placed on valid terrain
    let (bounds_min, bounds_max) = terrain.get_bounds();

    for cluster in &vegetation.clusters {
        assert!(cluster.position.x >= bounds_min.x);
        assert!(cluster.position.x <= bounds_max.x);
        assert!(cluster.position.y >= bounds_min.y);
        assert!(cluster.position.y <= bounds_max.y);
    }
}

#[test]
fn test_building_placement_in_region() {
    let bounds = (Vec2::new(100.0, 100.0), Vec2::new(500.0, 500.0));
    let buildings = generate_buildings(10, bounds, Seed::new(42));

    for building in &buildings {
        assert!(building.position.x >= bounds.0.x);
        assert!(building.position.x <= bounds.1.x);
        assert!(building.position.y >= bounds.0.y);
        assert!(building.position.y <= bounds.1.y);
    }
}

#[test]
fn test_road_network_coverage() {
    let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
    let roads = generate_road_network(bounds, Seed::new(42));

    // Every point should have nearby roads
    for x in (0..1000).step_by(100) {
        for y in (0..1000).step_by(100) {
            let pos = Vec2::new(x as f32, y as f32);
            let nearby = roads.get_segments_near(pos, 150.0);
            assert!(!nearby.is_empty());
        }
    }
}

#[test]
fn test_large_scale_generation() {
    let seed = Seed::new(42);

    // 100km² terrain = 100,000m x 100,000m
    let terrain = generate_terrain(1000, 1000, 100.0, seed);
    assert_eq!(terrain.width, 1000);
    assert_eq!(terrain.height, 1000);

    let (min, max) = terrain.get_bounds();
    assert_eq!(max.x, 100000.0);
    assert_eq!(max.y, 100000.0);
}

#[test]
fn test_deterministic_full_generation() {
    let seed = Seed::new(42);
    let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));

    let t1 = generate_terrain(50, 50, 20.0, seed);
    let t2 = generate_terrain(50, 50, 20.0, seed);

    for (s1, s2) in t1.data.iter().zip(t2.data.iter()) {
        assert!((s1.height - s2.height).abs() < 0.001);
    }

    let b1 = generate_buildings(10, bounds, seed);
    let b2 = generate_buildings(10, bounds, seed);
    assert_eq!(b1.len(), b2.len());
}

#[test]
fn test_seed_variation() {
    let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
    let seed1 = Seed::new(1);
    let seed2 = Seed::new(2);

    let t1 = generate_terrain(50, 50, 20.0, seed1);
    let t2 = generate_terrain(50, 50, 20.0, seed2);

    let avg1 = t1.data.iter().map(|s| s.height).sum::<f32>() / t1.data.len() as f32;
    let avg2 = t2.data.iter().map(|s| s.height).sum::<f32>() / t2.data.len() as f32;

    assert!((avg1 - avg2).abs() > 1.0);
}

#[test]
fn test_all_modules_integration() {
    let seed = Seed::new(42);
    let bounds = (Vec2::new(0.0, 0.0), Vec2::new(2000.0, 2000.0));

    // Generate each system
    let terrain = generate_terrain(100, 100, 20.0, seed);
    let veg = generate_vegetation(&terrain, seed);
    let trees = generate_forest(100, seed);
    let buildings = generate_buildings(20, bounds, seed);
    let roads = generate_road_network(bounds, seed);
    let world = compose_world(bounds, seed);

    // Verify systems work together
    assert!(!terrain.data.is_empty());
    assert!(!veg.clusters.is_empty());
    assert!(!trees.is_empty());
    assert!(!buildings.is_empty());
    assert!(!roads.segments.is_empty());
    assert!(world.get_loaded_chunk_count() > 0);
}

#[test]
fn test_performance_large_forest() {
    let start = std::time::Instant::now();
    let forest = generate_forest(5000, Seed::new(42));
    let elapsed = start.elapsed();

    assert_eq!(forest.len(), 5000);
    // Should complete in reasonable time
    assert!(elapsed.as_secs() < 5);
}

#[test]
fn test_performance_road_generation() {
    let bounds = (Vec2::new(0.0, 0.0), Vec2::new(50000.0, 50000.0));

    let start = std::time::Instant::now();
    let roads = generate_road_network(bounds, Seed::new(42));
    let elapsed = start.elapsed();

    assert!(!roads.segments.is_empty());
    assert!(elapsed.as_secs() < 10);
}

#[test]
fn test_world_streaming_performance() {
    let bounds = (Vec2::new(0.0, 0.0), Vec2::new(100000.0, 100000.0));
    let mut world = world_tools::World::new(bounds, Seed::new(42));

    let start = std::time::Instant::now();
    world.stream_around_camera(world_tools::CHUNK_SIZE * 2.0);
    let elapsed = start.elapsed();

    assert!(world.get_loaded_chunk_count() > 0);
    assert!(elapsed.as_secs() < 5);
}
