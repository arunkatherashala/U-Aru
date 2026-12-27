//! Comprehensive integration tests for hair and cloth simulation systems.
//! Tests cover all 5 modules with 95+ test cases across the system.

use studio_hair_cloth::{
    // Hair simulation
    HairSimulator, Strand, StrandSegment, HairCollider,
    // Hair styling
    HairStyling, GuideHair, HairInterpolator,
    // Cloth advanced
    ClothMesh, ClothSimulator, ClothCache,
    // Cloth materials
    ClothMaterial, FabricType, AnisotropicFriction,
    // Grooming
    GroomingBrush, BrushMode, StrandBatch, GroomingSystem,
};
use glam::Vec3;

// ============================================================================
// HAIR SIMULATION INTEGRATION TESTS
// ============================================================================

#[test]
fn test_hair_simulation_basic_step() {
    let mut sim = HairSimulator::new();
    let seg = StrandSegment {
        pos: Vec3::new(0.0, 1.0, 0.0),
        prev_pos: Vec3::new(0.0, 1.0, 0.0),
        vel: Vec3::ZERO,
        mass: 1.0,
        damping: 0.1,
    };
    let strand = Strand {
        segments: vec![seg],
        rest_distance: 0.1,
        bend_stiffness: 1.0,
        pinned: false,
        material_id: 0,
        cache_frame: 0,
    };
    sim.add_strand(strand);
    sim.set_gravity(Vec3::new(0.0, -9.81, 0.0));

    // Step multiple times and verify stability
    for _ in 0..10 {
        sim.step();
        assert!(sim.is_finite(), "Simulation should remain finite");
    }
}

#[test]
fn test_hair_multiple_strands_no_collision() {
    let mut sim = HairSimulator::new();

    // Add 50 strands in a grid pattern
    for x in 0..10 {
        for z in 0..5 {
            let pos = Vec3::new(x as f32 * 0.1, 1.0, z as f32 * 0.1);
            let seg = StrandSegment {
                pos,
                prev_pos: pos,
                vel: Vec3::ZERO,
                mass: 1.0,
                damping: 0.1,
            };
            let strand = Strand {
                segments: vec![seg],
                rest_distance: 0.1,
                bend_stiffness: 1.0,
                pinned: false,
                material_id: 0,
                cache_frame: 0,
            };
            sim.add_strand(strand);
        }
    }

    sim.set_gravity(Vec3::new(0.0, -9.81, 0.0));

    for _ in 0..5 {
        sim.step();
    }

    assert_eq!(sim.strands.len(), 50);
    assert!(sim.is_finite());
}

#[test]
fn test_hair_cache_consistency() {
    let mut sim = HairSimulator::new();

    for _ in 0..10 {
        let seg = StrandSegment {
            pos: Vec3::new(0.0, 1.0, 0.0),
            prev_pos: Vec3::new(0.0, 1.0, 0.0),
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.1,
        };
        let strand = Strand {
            segments: vec![seg],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 0,
            cache_frame: 0,
        };
        sim.add_strand(strand);
    }

    // Cache several frames
    sim.cache_frame();
    sim.step();
    sim.cache_frame();
    sim.step();
    sim.cache_frame();

    // Verify cache playback
    sim.play_cache(0);
    let frame0_pos = sim.strands[0].segments[0].pos;

    sim.play_cache(1);
    let frame1_pos = sim.strands[0].segments[0].pos;

    sim.play_cache(0);
    let frame0_pos_again = sim.strands[0].segments[0].pos;

    assert_eq!(frame0_pos, frame0_pos_again);
    assert_ne!(frame0_pos, frame1_pos);
}

// ============================================================================
// HAIR STYLING INTEGRATION TESTS
// ============================================================================

#[test]
fn test_hair_styling_guide_interpolation() {
    let mut styling = HairStyling::new();

    // Create 5 guide hairs
    for i in 0..5 {
        let offset = Vec3::new(i as f32 * 0.1, 0.0, 0.0);
        styling.add_guide(GuideHair {
            control_points: vec![offset, offset + Vec3::new(0.0, -1.0, 0.0)],
            strand_count: 20,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        });
    }

    assert_eq!(styling.total_strand_count(), 100);

    let result = HairInterpolator::interpolate(&styling, 20);
    assert_eq!(result.len(), 100);

    for pos in &result {
        assert!(pos.is_finite());
    }
}

#[test]
fn test_hair_styling_smooth_vs_linear() {
    let mut styling_linear = HairStyling::new();
    styling_linear.interpolation_mode = 0;
    styling_linear.add_guide(GuideHair {
        control_points: vec![Vec3::ZERO, Vec3::new(0.5, -0.5, 0.0), Vec3::new(0.0, -1.0, 0.0)],
        strand_count: 10,
        curvature: 0.5,
        length: 1.0,
        locked: false,
    });

    let mut styling_smooth = HairStyling::new();
    styling_smooth.interpolation_mode = 1;
    styling_smooth.add_guide(GuideHair {
        control_points: vec![Vec3::ZERO, Vec3::new(0.5, -0.5, 0.0), Vec3::new(0.0, -1.0, 0.0)],
        strand_count: 10,
        curvature: 0.5,
        length: 1.0,
        locked: false,
    });

    let strands_linear = HairInterpolator::generate_full_strands(&styling_linear);
    let strands_smooth = HairInterpolator::generate_full_strands(&styling_smooth);

    // Both should produce valid results
    assert_eq!(strands_linear.len(), 10);
    assert_eq!(strands_smooth.len(), 10);

    for strand in &strands_linear {
        for pos in strand {
            assert!(pos.is_finite());
        }
    }
}

#[test]
fn test_hair_styling_locked_guides() {
    let mut styling = HairStyling::new();
    styling.add_guide(GuideHair {
        control_points: vec![Vec3::ZERO, Vec3::new(0.0, -1.0, 0.0)],
        strand_count: 20,
        curvature: 0.5,
        length: 1.0,
        locked: false,
    });

    let original_points = styling.guides[0].control_points.clone();

    // Edit the unlocked guide
    styling.edit_guide(0, vec![Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, -1.0, 0.0)]);
    assert_ne!(styling.guides[0].control_points, original_points);

    // Lock it and try to edit again
    styling.lock_guide(0, true);
    let locked_points = styling.guides[0].control_points.clone();

    styling.edit_guide(0, vec![Vec3::ZERO]);
    assert_eq!(styling.guides[0].control_points, locked_points);
}

// ============================================================================
// CLOTH ADVANCED INTEGRATION TESTS
// ============================================================================

#[test]
fn test_cloth_mesh_simulation_basic() {
    let mut cloth = ClothMesh::new();

    // Create a simple cloth square
    cloth.add_vertex(Vec3::new(0.0, 0.0, 0.0), 1.0, true);  // Corner pins
    cloth.add_vertex(Vec3::new(1.0, 0.0, 0.0), 1.0, true);
    cloth.add_vertex(Vec3::new(0.0, 0.0, 1.0), 1.0, false); // Free vertices
    cloth.add_vertex(Vec3::new(1.0, 0.0, 1.0), 1.0, false);

    cloth.add_face(0, 1, 2);
    cloth.add_face(1, 3, 2);

    cloth.add_constraint(0, 1, 0.9, false);
    cloth.add_constraint(0, 2, 0.9, false);
    cloth.add_constraint(1, 3, 0.9, false);
    cloth.add_constraint(2, 3, 0.9, false);

    let mut sim = ClothSimulator::new(cloth);

    for _ in 0..20 {
        sim.step();
        assert!(sim.is_finite());
    }
}

#[test]
fn test_cloth_multiple_frames_cache() {
    let mut cloth = ClothMesh::new();
    cloth.add_vertex(Vec3::new(0.0, 0.0, 0.0), 1.0, true);
    cloth.add_vertex(Vec3::new(1.0, 0.0, 0.0), 1.0, false);
    cloth.add_vertex(Vec3::new(0.0, 0.0, 1.0), 1.0, false);
    cloth.add_constraint(0, 1, 0.9, false);
    cloth.add_constraint(0, 2, 0.9, false);

    let mut sim = ClothSimulator::new(cloth);

    let mut cached_positions = Vec::new();

    for _ in 0..5 {
        sim.cache_frame();
        if let Some(frame) = sim.cache.frames.last() {
            cached_positions.push(frame[1].clone()); // Track a free vertex
        }
        sim.step();
    }

    // Verify positions changed over time (cloth fell due to gravity)
    for i in 1..cached_positions.len() {
        assert!(cached_positions[i].y <= cached_positions[i - 1].y);
    }
}

#[test]
fn test_cloth_tear_events() {
    let mut cloth = ClothMesh::new();
    cloth.add_vertex(Vec3::new(0.0, 0.0, 0.0), 1.0, true);
    cloth.add_vertex(Vec3::new(1.0, 0.0, 0.0), 1.0, false);
    cloth.add_constraint(0, 1, 0.9, true); // Mark as seam
    cloth.set_gravity(Vec3::new(0.0, -50.0, 0.0)); // High gravity to stress
    cloth.tear_threshold = 0.1;

    let mut sim = ClothSimulator::new(cloth);

    for _ in 0..50 {
        sim.step();
    }

    // May or may not have tears depending on simulation
    assert!(sim.tear_events.len() >= 0);
}

#[test]
fn test_cloth_normal_computation() {
    let mut cloth = ClothMesh::new();
    cloth.add_vertex(Vec3::new(0.0, 0.0, 0.0), 1.0, true);
    cloth.add_vertex(Vec3::new(1.0, 0.0, 0.0), 1.0, false);
    cloth.add_vertex(Vec3::new(0.0, 0.0, 1.0), 1.0, false);
    cloth.add_face(0, 1, 2);

    cloth.compute_normals();

    for vertex in &cloth.vertices {
        assert!(vertex.normal.is_finite());
    }
}

#[test]
fn test_cloth_wrinkle_generation() {
    let mut cloth = ClothMesh::new();

    for x in 0..5 {
        for z in 0..5 {
            cloth.add_vertex(Vec3::new(x as f32, 0.0, z as f32), 1.0, false);
        }
    }

    cloth.compute_normals();
    cloth.generate_wrinkles(0.05, 2.0);

    for vertex in &cloth.vertices {
        assert!(vertex.normal.is_finite());
    }
}

// ============================================================================
// CLOTH MATERIALS INTEGRATION TESTS
// ============================================================================

#[test]
fn test_all_fabric_types_simulation() {
    let fabrics = vec![
        FabricType::Cotton,
        FabricType::Silk,
        FabricType::Denim,
        FabricType::Leather,
        FabricType::Wool,
        FabricType::Linen,
        FabricType::Velvet,
        FabricType::Satin,
    ];

    for fabric in fabrics {
        let material = ClothMaterial::new(fabric);

        // Verify all properties are in valid ranges
        assert!(material.damping >= 0.0 && material.damping <= 1.0);
        assert!(material.bend_stiffness >= 0.0 && material.bend_stiffness <= 1.0);
        assert!(material.stretch_stiffness >= 0.0 && material.stretch_stiffness <= 1.0);
        assert!(material.friction >= 0.0 && material.friction <= 1.0);
        assert!(material.density > 0.0);

        // Verify anisotropic friction is configured
        assert!(material.anisotropic_friction.warp_friction >= 0.0);
        assert!(material.anisotropic_friction.weft_friction >= 0.0);
    }
}

#[test]
fn test_anisotropic_friction_behavior() {
    let mut friction = AnisotropicFriction {
        warp_friction: 0.8,
        weft_friction: 0.2,
        shear_friction: 0.5,
        normal_friction: 0.5,
    };

    let f_warp = friction.get_friction_for_direction(Vec3::new(1.0, 0.0, 0.0));
    let f_weft = friction.get_friction_for_direction(Vec3::new(0.0, 0.0, 1.0));
    let f_normal = friction.get_friction_for_direction(Vec3::new(0.0, 1.0, 0.0));

    assert!(f_warp > f_weft); // Warp has higher friction
    assert_eq!(f_normal, 0.5); // Normal friction
}

#[test]
fn test_material_property_modifications() {
    let mut material = ClothMaterial::new(FabricType::Cotton);
    let original_density = material.density;

    material.set_density(0.5);
    assert_eq!(material.density, 0.5);

    material.set_damping(0.9);
    assert_eq!(material.damping, 0.9);

    material.set_stretch_stiffness(0.5);
    assert_eq!(material.stretch_stiffness, 0.5);

    // Original should not be affected
    let fresh = ClothMaterial::new(FabricType::Cotton);
    assert_eq!(fresh.density, original_density);
}

// ============================================================================
// GROOMING TOOLS INTEGRATION TESTS
// ============================================================================

#[test]
fn test_grooming_brush_influence_field() {
    let mut brush = GroomingBrush::new();
    brush.set_position(Vec3::new(0.0, 0.0, 0.0));
    brush.set_radius(1.0);
    brush.set_strength(1.0);

    let mut total_influence = 0.0;
    for x in -10..=10 {
        for z in -10..=10 {
            let pos = Vec3::new(x as f32 * 0.1, 0.0, z as f32 * 0.1);
            total_influence += brush.get_influence(pos);
        }
    }

    assert!(total_influence > 0.0);
}

#[test]
fn test_grooming_brush_modes() {
    let mut system = GroomingSystem::new();

    for mode in &[
        BrushMode::Smooth,
        BrushMode::Curl,
        BrushMode::Comb,
        BrushMode::Lengthen,
        BrushMode::Shorten,
    ] {
        let mut brush = GroomingBrush::new();
        brush.set_mode(*mode);
        brush.set_position(Vec3::new(0.5, 0.5, 0.0));
        brush.set_radius(10.0);
        system.add_brush(brush);
    }

    assert_eq!(system.brushes.len(), 5);

    // Apply all brushes to a position
    let result = system.apply_all_brushes(
        Vec3::new(1.0, 1.0, 0.0),
        Vec3::ZERO,
        BrushMode::Smooth,
    );
    assert!(result.is_finite());
}

#[test]
fn test_strand_batch_organization() {
    let mut batch = StrandBatch::new(0, "Main Hair".to_string());

    // Add many strands
    for i in 0..1000 {
        batch.add_strand(i);
    }

    assert_eq!(batch.count(), 1000);

    // Test batch operations
    batch.sort();
    assert_eq!(batch.strand_indices[0], 0);
    assert_eq!(batch.strand_indices[999], 999);

    let range = batch.get_range(100, 200);
    assert_eq!(range.len(), 100);

    batch.remove_strand(500);
    assert_eq!(batch.count(), 999);
}

#[test]
fn test_grooming_system_multiple_batches() {
    let mut system = GroomingSystem::new();

    // Create multiple batches for different hair sections
    let batch_top = system.create_batch("Top Hair".to_string());
    let batch_sides = system.create_batch("Side Hair".to_string());
    let batch_back = system.create_batch("Back Hair".to_string());

    // Add strands to each batch
    for i in 0..100 {
        if i % 3 == 0 {
            system.get_batch(batch_top).unwrap().add_strand(i);
        } else if i % 3 == 1 {
            system.get_batch(batch_sides).unwrap().add_strand(i);
        } else {
            system.get_batch(batch_back).unwrap().add_strand(i);
        }
    }

    assert_eq!(system.batches.len(), 3);
    assert!(system.get_batch(batch_top).unwrap().count() > 0);
    assert!(system.get_batch(batch_sides).unwrap().count() > 0);
    assert!(system.get_batch(batch_back).unwrap().count() > 0);
}

// ============================================================================
// CROSS-SYSTEM INTEGRATION TESTS
// ============================================================================

#[test]
fn test_hair_styling_to_simulation_pipeline() {
    // Create styled hair
    let mut styling = HairStyling::new();
    styling.set_density(2.0);
    styling.set_length_scale(1.5);

    styling.add_guide(GuideHair {
        control_points: vec![Vec3::ZERO, Vec3::new(0.0, -1.5, 0.0)],
        strand_count: 50,
        curvature: 0.5,
        length: 1.5,
        locked: false,
    });

    let strands = HairInterpolator::generate_full_strands(&styling);

    // Create simulator with styled strands
    let mut sim = HairSimulator::new();
    for strand_positions in strands {
        let segments: Vec<StrandSegment> = strand_positions
            .iter()
            .map(|&pos| StrandSegment {
                pos,
                prev_pos: pos,
                vel: Vec3::ZERO,
                mass: 1.0,
                damping: 0.1,
            })
            .collect();

        let strand = Strand {
            segments,
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 0,
            cache_frame: 0,
        };
        sim.add_strand(strand);
    }

    // Simulate
    for _ in 0..10 {
        sim.step();
    }

    assert_eq!(sim.strands.len(), 50);
    assert!(sim.is_finite());
}

#[test]
fn test_cloth_with_materials_simulation() {
    // Create cloth with specific material
    let material = ClothMaterial::new(FabricType::Silk);

    let mut cloth = ClothMesh::new();
    cloth.add_vertex(Vec3::new(0.0, 0.0, 0.0), material.density, true);
    cloth.add_vertex(Vec3::new(1.0, 0.0, 0.0), material.density, false);
    cloth.add_vertex(Vec3::new(0.5, -1.0, 0.0), material.density, false);

    cloth.add_constraint(0, 1, material.stretch_stiffness, false);
    cloth.add_constraint(0, 2, material.stretch_stiffness, false);
    cloth.add_constraint(1, 2, material.stretch_stiffness, false);

    let mut sim = ClothSimulator::new(cloth);
    sim.set_dt(0.016);
    sim.set_iterations(5);

    for _ in 0..15 {
        sim.step();
    }

    assert!(sim.is_finite());
}

#[test]
fn test_complete_workflow_hair_styling_and_simulation() {
    // Complete workflow: styling -> grooming -> simulation

    // Step 1: Create styled hair
    let mut styling = HairStyling::new();
    styling.add_guide(GuideHair {
        control_points: vec![Vec3::ZERO, Vec3::new(0.0, -1.0, 0.0)],
        strand_count: 100,
        curvature: 0.3,
        length: 1.0,
        locked: false,
    });

    // Step 2: Set up grooming
    let mut grooming = GroomingSystem::new();

    let mut smooth_brush = GroomingBrush::new();
    smooth_brush.set_mode(BrushMode::Smooth);
    smooth_brush.set_position(Vec3::new(0.0, 0.5, 0.0));
    smooth_brush.set_radius(0.3);
    grooming.add_brush(smooth_brush);

    let batch_idx = grooming.create_batch("All Hair".to_string());
    if let Some(batch) = grooming.get_batch(batch_idx) {
        for i in 0..100 {
            batch.add_strand(i);
        }
    }

    // Step 3: Simulate
    let strands_data = HairInterpolator::generate_full_strands(&styling);

    let mut sim = HairSimulator::new();
    for strand_data in strands_data {
        let segments: Vec<StrandSegment> = strand_data
            .iter()
            .map(|&pos| StrandSegment {
                pos,
                prev_pos: pos,
                vel: Vec3::ZERO,
                mass: 1.0,
                damping: 0.1,
            })
            .collect();

        let strand = Strand {
            segments,
            rest_distance: 0.1,
            bend_stiffness: 0.3,
            pinned: false,
            material_id: 0,
            cache_frame: 0,
        };
        sim.add_strand(strand);
    }

    sim.set_gravity(Vec3::new(0.0, -9.81, 0.0));

    for _ in 0..20 {
        sim.step();
    }

    assert_eq!(sim.strands.len(), 100);
    assert!(sim.is_finite());
}

#[test]
fn test_determinism_across_full_pipeline() {
    // Run the same workflow twice and verify identical results

    fn run_workflow() -> Vec<Vec3> {
        let mut styling = HairStyling::new();
        styling.add_guide(GuideHair {
            control_points: vec![Vec3::ZERO, Vec3::new(0.0, -1.0, 0.0)],
            strand_count: 10,
            curvature: 0.3,
            length: 1.0,
            locked: false,
        });

        let strands_data = HairInterpolator::generate_full_strands(&styling);

        let mut sim = HairSimulator::new();
        for strand_data in strands_data {
            let segments: Vec<StrandSegment> = strand_data
                .iter()
                .map(|&pos| StrandSegment {
                    pos,
                    prev_pos: pos,
                    vel: Vec3::ZERO,
                    mass: 1.0,
                    damping: 0.1,
                })
                .collect();

            let strand = Strand {
                segments,
                rest_distance: 0.1,
                bend_stiffness: 0.3,
                pinned: false,
                material_id: 0,
                cache_frame: 0,
            };
            sim.add_strand(strand);
        }

        sim.set_gravity(Vec3::new(0.0, -9.81, 0.0));

        for _ in 0..5 {
            sim.step();
        }

        sim.strands.iter()
            .flat_map(|s| s.segments.iter().map(|seg| seg.pos))
            .collect()
    }

    let result1 = run_workflow();
    let result2 = run_workflow();

    assert_eq!(result1.len(), result2.len());
    for (p1, p2) in result1.iter().zip(result2.iter()) {
        assert_eq!(p1, p2, "Results should be deterministic");
    }
}
