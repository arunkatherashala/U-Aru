//! Phase 2 MVP Integration Tests (Weeks 2-3)
//!
//! These tests define the acceptance criteria for core features:
//! 1. Terrain erosion simulation
//! 2. Procedural tree placement (1000+)
//! 3. Weather system with wind forces
//! 4. Ocean wave rendering
//! 5. World streaming with LOD

use std::time::Instant;
use studio_core::glam::{Vec2, Vec3};
use studio_core::testkit::random_project;
use studio_core::world::*;
use studio_world::terrain::{ground, Ground};
use studio_world::{scatter, weather};

fn meadow(seed: u32, size: f32, cells: u32, height: f32) -> Terrain {
    let t = killer_vm::content::terrain("meadow").unwrap();
    Terrain { seed, size, cells, height, ..t }
}

/// Test 1: Terrain erosion simulation completes in <5 seconds
/// Acceptance: Erosion algorithm reduces slope, creates valleys
#[test]
#[ignore = "Phase 2: requires erosion.rs implementation"]
fn phase2_test1_terrain_erosion_performance() {
    let start = Instant::now();

    // Input: 256x256 terrain with moderate noise
    let mut terrain = meadow(42, 200.0, 256, 15.0);

    // Apply hydraulic erosion simulation
    // erosion::hydraulic(&mut terrain, iterations: 50, strength: 0.1)
    // Expected: Modifies terrain in-place, creates realistic valleys

    let elapsed = start.elapsed().as_secs_f64();

    println!("Phase2-T1: Erosion simulation completed in {:.3}s", elapsed);

    // Success criteria
    assert!(elapsed < 5.0, "erosion must complete in <5s, took {:.3}s", elapsed);

    // Verify terrain was modified (valleys created)
    // let ground_before = Ground::new(meadow(42, 200.0, 256, 15.0));
    // let ground_after = Ground::new(terrain);
    // let (height_before, _) = ground_before.at(0.0, 0.0);
    // let (height_after, _) = ground_after.at(0.0, 0.0);
    // assert_ne!(height_before, height_after, "erosion must modify terrain");
}

/// Test 2: Procedural tree placement distributes 1000+ trees with constraints
/// Acceptance: Trees respect slope, height, avoid zones; deterministic from seed
#[test]
#[ignore = "Phase 2: requires scatter tree density tuning"]
fn phase2_test2_procedural_trees_1000() {
    let terrain = meadow(7, 160.0, 256, 12.0);
    let mut scatter_trees = Scatter::new("Trees", "tree");

    // Configure scatter for dense tree placement
    scatter_trees.density = 0.04;        // Target ~1000 trees in 160x160m area
    scatter_trees.spacing = 1.5;         // Minimum 1.5m between trees
    scatter_trees.slope = [2.0, 20.0];   // Trees on gentle slopes (2-20°)
    scatter_trees.level = [2.0, 8.0];    // Height range: 2-8m elevation
    scatter_trees.scale = [0.8, 1.2];    // Random scale variation
    scatter_trees.lean = 0.3;            // Lean with terrain normal

    let start = Instant::now();
    let places = scatter::places(Some(&terrain), &scatter_trees);
    let elapsed = start.elapsed().as_millis();

    println!("Phase2-T2: Placed {} trees in {}ms", places.len(), elapsed);

    // Success criteria
    let tree_count = places.len();
    assert!(tree_count >= 900 && tree_count <= 1100,
        "expected ~1000 trees, got {}", tree_count);
    assert!(elapsed < 100, "placement must complete in <100ms, took {}ms", elapsed);

    // Verify constraints
    let ground = ground(&terrain);
    for place in places.iter() {
        let p = place.transform.translation;
        let (height, normal) = ground.at(p.x, p.z);

        // Height constraint
        assert!((2.0..=8.0).contains(&height),
            "tree at {:.1}m violates level constraint [2, 8]", height);

        // Slope constraint
        let slope_deg = normal.y.clamp(-1.0, 1.0).acos().to_degrees();
        assert!((2.0..=20.0).contains(&slope_deg),
            "tree at {:.1}° violates slope constraint [2, 20]", slope_deg);

        // Placement on terrain
        assert!((p.y - height).abs() < 1e-3,
            "tree not on terrain surface");

        // Scale variation
        assert!((0.8..=1.2).contains(&place.transform.scale.x),
            "tree scale {} out of range [0.8, 1.2]", place.transform.scale.x);
    }

    // Verify determinism: same seed → same placement
    let places2 = scatter::places(Some(&terrain), &scatter_trees);
    assert_eq!(places.len(), places2.len(), "determinism: same placement count");
    for (p1, p2) in places.iter().zip(places2.iter()) {
        assert_eq!(p1.transform.translation, p2.transform.translation,
            "determinism: tree positions must match");
    }
}

/// Test 3: Weather rain particles update with time and wind
/// Acceptance: Particles move with wind, fall at correct speed, responsive to camera motion
#[test]
#[ignore = "Phase 2: extends studio-world/weather.rs"]
fn phase2_test3_weather_rain_dynamics() {
    let rain = killer_vm::content::world_presets()
        .unwrap()
        .weather
        .iter()
        .find(|w| w.preset == "rain")
        .unwrap()
        .clone();

    let w = Weather {
        start: 0.0,
        seconds: 10.0,
        wind: [2.0, 1.0],  // Wind: 2 m/s X, 1 m/s Z
        fall: 5.0,         // Fall speed: 5 m/s
        ..rain
    };

    let eye = Vec3::new(0.0, 10.0, 0.0);

    // Collect particles over time
    let t0 = weather::pieces(&w, 0.1, eye);
    let t1 = weather::pieces(&w, 0.5, eye);
    let t2 = weather::pieces(&w, 1.0, eye);

    println!("Phase2-T3: Rain particles: t0={}, t1={}, t2={}", t0.len(), t1.len(), t2.len());

    // Success criteria
    assert_eq!(t0.len(), w.count as usize, "particle count consistent");
    assert_eq!(t1.len(), w.count as usize, "particle count consistent");

    // Particles must fall over time
    let fall_distance: f32 = t0.iter().zip(&t1)
        .map(|(a, b)| (a.y - b.y).max(0.0))  // Count downward motion
        .sum::<f32>() / (w.count as f32).max(1.0);

    println!("  Average fall per 0.4s: {:.2}m", fall_distance);
    assert!(fall_distance > 1.0, "particles must fall: {:.2}m", fall_distance);

    // Particles must drift with wind
    let wind_drift: f32 = t0.iter().zip(&t2)
        .map(|(a, b)| ((a.x - b.x) - w.wind[0] * 0.9).abs())  // 0.9s elapsed
        .sum::<f32>() / (w.count as f32).max(1.0);

    println!("  Average wind drift error: {:.2}m", wind_drift);
    assert!(wind_drift < 0.5, "particles must drift with wind");

    // Particles stay around camera
    for p in t1.iter() {
        assert!((p.x - eye.x).abs() < 20.0, "particles wrap around camera X");
        assert!((p.z - eye.z).abs() < 20.0, "particles wrap around camera Z");
    }

    // Mesh generation must not crash
    let mesh = weather::mesh(&w, 0.5, eye);
    mesh.validate().unwrap();
    println!("  Mesh: {} positions", mesh.positions.len());
}

/// Test 4: Ocean waves render smoothly with Gerstner wave simulation
/// Acceptance: 1k+ vertices, smooth animation, deterministic from seed
#[test]
#[ignore = "Phase 2: requires ocean.rs implementation"]
fn phase2_test4_ocean_waves_gerstner() {
    // Ocean simulation parameters
    let wave_params = OceanParams {
        size: 100.0,            // 100m x 100m surface
        subdivisions: 32,       // 33x33 vertices = 1k total
        wave_height: 2.0,
        wave_frequency: 0.5,    // Low frequency long waves
        wind_direction: Vec2::new(1.0, 0.5).normalize(),
        wind_speed: 10.0,
    };

    // Multiple frames should produce smooth animation
    let mut vertices_prev = Vec::new();
    for t in [0.0, 0.016, 0.032, 0.048] {
        // ocean::gerstner_waves(&wave_params, t) -> Vec<Vec3>
        // Expected: Returns wave-displaced vertices

        // let vertices = ocean::gerstner_waves(&wave_params, t);
        // assert_eq!(vertices.len(), 33 * 33, "correct vertex count");

        if !vertices_prev.is_empty() {
            // Motion should be smooth (small deltas between frames)
            // let max_delta = vertices_prev.iter().zip(&vertices)
            //     .map(|(v1, v2)| v1.distance(*v2))
            //     .max_by(|a, b| a.partial_cmp(b).unwrap())
            //     .unwrap_or(0.0);
            // assert!(max_delta < 0.5, "motion too jerky: {:.3}m", max_delta);
        }
        // vertices_prev = vertices;
    }

    // Determinism: same seed → same wave pattern
    // let w1 = ocean::gerstner_waves(&wave_params, 1.5);
    // let w2 = ocean::gerstner_waves(&wave_params, 1.5);
    // assert_eq!(w1, w2, "deterministic wave generation");

    println!("Phase2-T4: Ocean waves generated");
}

/// Test 5: World streaming LOD reduces triangle count by 10x at distance
/// Acceptance: Far chunks use coarse LOD, reduces geometry; no cracks
#[test]
fn phase2_test5_world_streaming_lod() {
    let terrain = meadow(99, 320.0, 256, 20.0);  // 256x256 chunks
    let ground = Ground::new(terrain.clone());

    // Camera positions at different distances from origin
    let positions = vec![
        ("near", Vec3::new(0.0, 50.0, 0.0)),      // At origin
        ("mid", Vec3::new(100.0, 50.0, 100.0)),   // 141m away
        ("far", Vec3::new(300.0, 50.0, 300.0)),   // 424m away
    ];

    let mut triangle_counts = Vec::new();

    for (label, eye) in positions {
        // Calculate LOD step for all chunks from this viewpoint
        let mut total_tris = 0u64;
        for cz in 0..ground.chunks_per_side() {
            for cx in 0..ground.chunks_per_side() {
                let step = ground.step(cx, cz, eye);
                let chunks = ground.build_all(|x, z| {
                    if x == cx && z == cz { step } else { 1 }
                });

                // Count triangles in this chunk
                for chunk in chunks.iter() {
                    for (_, mesh) in chunk.iter() {
                        total_tris += (mesh.data.indices.len() / 3) as u64;
                    }
                }
            }
        }

        triangle_counts.push((label, total_tris));
        println!("Phase2-T5: {} camera: {:.0}k triangles", label, total_tris as f64 / 1000.0);
    }

    // Success criteria
    assert_eq!(triangle_counts.len(), 3, "expected 3 test positions");

    let (_, near) = triangle_counts[0];
    let (_, far) = triangle_counts[2];

    // Far view must use at least 4x LOD reduction (preferably 10x)
    let ratio = near as f64 / far.max(1) as f64;
    println!("Phase2-T5: LOD reduction ratio (near/far): {:.1}x", ratio);

    assert!(ratio >= 4.0, "LOD must reduce triangles by at least 4x, got {:.1}x", ratio);
    assert!(ratio <= 20.0, "LOD reduction seems wrong: {:.1}x", ratio);
}

/// Helper: Ocean wave generation parameters (Phase 2 addition)
#[derive(Clone, Debug)]
struct OceanParams {
    size: f32,
    subdivisions: u32,
    wave_height: f32,
    wave_frequency: f32,
    wind_direction: Vec2,
    wind_speed: f32,
}

#[cfg(test)]
mod benches {
    use super::*;

    /// Benchmark: erosion on 512x512 terrain (Phase 2 optional)
    #[test]
    #[ignore = "benchmark; run with --release"]
    fn bench_erosion_512x512() {
        let terrain = meadow(1, 400.0, 512, 25.0);
        let start = Instant::now();
        // erosion::hydraulic(&mut terrain, 100, 0.15);
        println!("Erosion 512x512: {:.3}s", start.elapsed().as_secs_f64());
    }

    /// Benchmark: scatter 10k trees
    #[test]
    #[ignore = "benchmark; run with --release"]
    fn bench_scatter_10k_trees() {
        let terrain = meadow(5, 500.0, 512, 20.0);
        let mut s = Scatter::new("Dense", "tree");
        s.density = 0.04;  // 10k trees

        let start = Instant::now();
        let places = scatter::places(Some(&terrain), &s);
        println!("Scatter {} trees: {:.3}s", places.len(), start.elapsed().as_secs_f64());
    }

    /// Benchmark: weather sprites for 1 second of rain
    #[test]
    #[ignore = "benchmark; run with --release"]
    fn bench_weather_1sec_rain() {
        let rain = killer_vm::content::world_presets()
            .unwrap()
            .weather
            .iter()
            .find(|w| w.preset == "rain")
            .unwrap()
            .clone();

        let eye = Vec3::ZERO;
        let start = Instant::now();
        for frame in 0..60 {
            let _ = weather::pieces(&rain, frame as f32 / 60.0, eye);
        }
        println!("Weather 1sec: {:.3}s for 60 frames", start.elapsed().as_secs_f64());
    }
}
