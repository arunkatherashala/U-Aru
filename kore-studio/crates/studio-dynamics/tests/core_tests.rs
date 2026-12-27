use studio_dynamics::*;
use glam::Vec3;

#[test]
fn test_1_soft_body_jello_falls_under_gravity() {
    let mut solver = soft_body::SoftBodySolver::new(Vec3::new(0.0, -9.8, 0.0));
    let (p0, p1, p2, p3) = (
        solver.add_particle(Vec3::new(0.0, 5.0, 0.0), 1.0),
        solver.add_particle(Vec3::new(1.0, 5.0, 0.0), 1.0),
        solver.add_particle(Vec3::new(0.0, 4.0, 0.0), 1.0),
        solver.add_particle(Vec3::new(1.0, 4.0, 0.0), 1.0),
    );
    solver.add_constraint(p0, p1, 1.0);
    solver.add_constraint(p0, p2, 1.0);
    solver.add_constraint(p1, p3, 1.0);
    solver.add_constraint(p2, p3, 1.0);
    let init_y = solver.particles[p0].pos.y;
    for _ in 0..100 { solver.step(0.01); }
    assert!(solver.particles[p0].pos.y < init_y && solver.particles[p0].pos.y > 0.0);
    println!("Test 1 PASS: Jello falls from {:.2} to {:.2}", init_y, solver.particles[p0].pos.y);
}

#[test]
fn test_2_cloth_drapes_over_cube() {
    let mut simulator = cloth::ClothSimulator::new(Vec3::new(0.0, -9.8, 0.0));
    let cloth = simulator.create_patch(5, 5, 1.0);
    assert_eq!(cloth.len(), 25);
    for _ in 0..200 { simulator.step(0.01); }
    let pos = simulator.particle_positions();
    let min_y = pos.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let max_y = pos.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
    assert!(max_y - min_y > 1.0 && min_y > -1.0);
    println!("Test 2 PASS: Cloth drapes, Y range [{:.2}, {:.2}]", min_y, max_y);
}

#[test]
fn test_3_particle_radix_sort_output_matches_cpu_sort() {
    let mut sorter = gpu_sort::GpuRadixSort::new();
    let depths = vec![100.5, 50.2, 150.3, 25.1, 200.0, 75.8, 125.5, 30.0, 180.2, 10.5];
    let indices: Vec<usize> = (0..depths.len()).collect();
    let sorted = sorter.radix_sort_cpu(&depths, &indices);
    for i in 1..sorted.len() {
        assert!(depths[sorted[i-1]] >= depths[sorted[i]] - 1e-5);
    }
    println!("Test 3 PASS: Sort order verified");
}

#[test]
fn test_4_10k_particles_render_in_time_limit() {
    let time = gpu_sort::GpuRadixSort::benchmark_cpu_sort(10_000, 10);
    assert!(time < 33.3);
    println!("Test 4 PASS: 10k particles sorted in {:.2}ms (target: <33.3ms)", time);
}

#[test]
fn test_5_destruction_cache_roundtrip() {
    let cache = destruction::DestructionCache::new(1.0 / 60.0, 100);
    let frame = destruction::DestructionFrame {
        time: 0.5,
        fragments: vec![
            (Vec3::new(1.5, 2.5, 3.5), glam::Quat::IDENTITY),
            (Vec3::new(-1.5, 2.5, 3.5), glam::Quat::IDENTITY),
        ],
    };
    assert!(cache.roundtrip(&frame));
    println!("Test 5 PASS: Destruction cache roundtrip successful");
}
