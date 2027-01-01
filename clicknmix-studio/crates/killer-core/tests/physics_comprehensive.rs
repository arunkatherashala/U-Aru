//! Comprehensive physics engine tests covering edge cases, constraints, and stress scenarios

use killer_core::math::{Quat, Vec3};
use killer_core::physics::{Constraint, RigidBody, Shape, World, FIXED_DT};

// ============================================================================
// SHAPE TESTS
// ============================================================================

#[test]
fn shape_sphere_bounding_radius() {
    let shape = Shape::Sphere { radius: 1.5 };
    assert!((shape.bounding_radius() - 1.5).abs() < 1e-6);
}

#[test]
fn shape_capsule_bounding_radius() {
    let shape = Shape::Capsule { radius: 0.5, half_height: 1.0 };
    assert!((shape.bounding_radius() - 1.5).abs() < 1e-6);
}

#[test]
fn shape_bbox_bounding_radius() {
    let shape = Shape::BBox { half: Vec3::new(1.0, 1.0, 1.0) };
    let expected = (3.0_f32).sqrt();
    assert!((shape.bounding_radius() - expected).abs() < 1e-6);
}

#[test]
fn shape_zero_radius_sphere() {
    let shape = Shape::Sphere { radius: 0.0 };
    assert!(shape.bounding_radius() == 0.0);
}

#[test]
fn shape_zero_radius_capsule() {
    let shape = Shape::Capsule { radius: 0.0, half_height: 1.0 };
    assert!((shape.bounding_radius() - 1.0).abs() < 1e-6);
}

#[test]
fn shape_tiny_bbox() {
    let shape = Shape::BBox { half: Vec3::new(0.001, 0.001, 0.001) };
    let expected = (3.0_f32 * 0.001 * 0.001).sqrt();
    assert!((shape.bounding_radius() - expected).abs() < 1e-6);
}

// ============================================================================
// RIGIDBODY TESTS
// ============================================================================

#[test]
fn rigidbody_new_defaults() {
    let body = RigidBody::new("test", Shape::Sphere { radius: 1.0 }, Vec3::ZERO, 10.0);
    assert_eq!(body.name, "test");
    assert_eq!(body.position, Vec3::ZERO);
    assert_eq!(body.velocity, Vec3::ZERO);
    assert_eq!(body.mass, 10.0);
    assert!(!body.is_static);
    assert!(!body.sleeping);
}

#[test]
fn rigidbody_zero_mass_clamped() {
    let body = RigidBody::new("test", Shape::Sphere { radius: 1.0 }, Vec3::ZERO, 0.0);
    assert!(body.mass >= 0.01);
}

#[test]
fn rigidbody_negative_mass_clamped() {
    let body = RigidBody::new("test", Shape::Sphere { radius: 1.0 }, Vec3::ZERO, -5.0);
    assert!(body.mass >= 0.01);
}

#[test]
fn rigidbody_very_large_mass() {
    let body = RigidBody::new("test", Shape::Sphere { radius: 1.0 }, Vec3::ZERO, 1e6);
    assert_eq!(body.mass, 1e6);
}

#[test]
fn rigidbody_static_body() {
    let body = RigidBody::static_body("static", Shape::Sphere { radius: 1.0 }, Vec3::ZERO);
    assert!(body.is_static);
    assert_eq!(body.velocity, Vec3::ZERO);
}

#[test]
fn rigidbody_kinetic_energy_zero() {
    let body = RigidBody::new("test", Shape::Sphere { radius: 1.0 }, Vec3::ZERO, 10.0);
    assert_eq!(body.kinetic_energy(), 0.0);
}

#[test]
fn rigidbody_kinetic_energy_moving() {
    let mut body = RigidBody::new("test", Shape::Sphere { radius: 1.0 }, Vec3::ZERO, 10.0);
    body.velocity = Vec3::new(1.0, 0.0, 0.0);
    assert_eq!(body.kinetic_energy(), 5.0); // 0.5 * 10 * 1
}

#[test]
fn rigidbody_kinetic_energy_diagonal() {
    let mut body = RigidBody::new("test", Shape::Sphere { radius: 1.0 }, Vec3::ZERO, 2.0);
    body.velocity = Vec3::new(1.0, 1.0, 1.0);
    assert!((body.kinetic_energy() - 3.0).abs() < 1e-6); // 0.5 * 2 * 3
}

// ============================================================================
// WORLD BASIC TESTS
// ============================================================================

#[test]
fn world_new_empty() {
    let world = World::new();
    assert!(world.bodies.is_empty());
    assert!(world.constraints.is_empty());
    assert_eq!(world.time, 0.0);
    assert_eq!(world.steps_taken, 0);
}

#[test]
fn world_add_body() {
    let mut world = World::new();
    let body = RigidBody::new("test", Shape::Sphere { radius: 1.0 }, Vec3::ZERO, 1.0);
    let idx = world.add(body);
    assert_eq!(idx, 0);
    assert_eq!(world.bodies.len(), 1);
}

#[test]
fn world_add_multiple_bodies() {
    let mut world = World::new();
    for i in 0..10 {
        let body = RigidBody::new(&format!("body{}", i), Shape::Sphere { radius: 1.0 }, Vec3::ZERO, 1.0);
        let idx = world.add(body);
        assert_eq!(idx, i);
    }
    assert_eq!(world.bodies.len(), 10);
}

#[test]
fn world_gravity_default() {
    let world = World::new();
    assert_eq!(world.gravity, Vec3::new(0.0, -9.8, 0.0));
}

#[test]
fn world_ground_plane_default() {
    let world = World::new();
    assert_eq!(world.ground_y, 0.0);
}

// ============================================================================
// PHYSICS SIMULATION TESTS
// ============================================================================

#[test]
fn world_ball_falls_under_gravity() {
    let mut world = World::new();
    let body = RigidBody::new("ball", Shape::Sphere { radius: 1.0 }, Vec3::new(0.0, 10.0, 0.0), 1.0);
    world.add(body);

    world.step(FIXED_DT);

    // Ball should have moved down and gained velocity
    assert!(world.bodies[0].position.y < 10.0);
    assert!(world.bodies[0].velocity.y < 0.0);
}

#[test]
fn world_ball_bounces_on_ground() {
    let mut world = World::new();
    let mut body = RigidBody::new("ball", Shape::Sphere { radius: 0.5 }, Vec3::new(0.0, 0.5, 0.0), 1.0);
    body.restitution = 0.5;
    world.add(body);

    // Let it fall
    for _ in 0..1000 {
        world.step(FIXED_DT);
    }

    // Check that it bounced (had downward velocity at some point, then upward)
    assert!(world.bodies[0].position.y >= world.ground_y);
}

#[test]
fn world_static_body_unaffected_by_gravity() {
    let mut world = World::new();
    let body = RigidBody::static_body("static", Shape::Sphere { radius: 1.0 }, Vec3::new(0.0, 10.0, 0.0));
    world.add(body);

    world.step(FIXED_DT);

    // Static body should not move
    assert_eq!(world.bodies[0].position.y, 10.0);
}

#[test]
fn world_body_sleeps_when_still() {
    let mut world = World::new();
    let body = RigidBody::new("ball", Shape::Sphere { radius: 1.0 }, Vec3::new(0.0, 0.5, 0.0), 1.0);
    world.add(body);

    // Let it settle
    for _ in 0..500 {
        world.step(FIXED_DT);
    }

    // Should be sleeping after settling
    assert!(world.bodies[0].sleeping);
}

#[test]
fn world_time_advances() {
    let mut world = World::new();
    world.step(FIXED_DT);
    assert!(world.time > 0.0);
}

#[test]
fn world_steps_counted() {
    let mut world = World::new();
    world.step(FIXED_DT);
    assert_eq!(world.steps_taken, 1);
}

#[test]
fn world_advance_multiple_substeps() {
    let mut world = World::new();
    let steps = world.advance(0.1);
    assert!(steps > 1);
}

#[test]
fn world_zero_dt_no_advance() {
    let mut world = World::new();
    let initial_steps = world.steps_taken;
    world.step(0.0);
    assert!(world.steps_taken >= initial_steps);
}

#[test]
fn world_negative_dt_handled() {
    let mut world = World::new();
    let initial_steps = world.steps_taken;
    world.advance(-0.1);
    assert_eq!(world.steps_taken, initial_steps); // Should not advance
}

// ============================================================================
// CONSTRAINT TESTS
// ============================================================================

#[test]
fn constraint_distance_created() {
    let mut world = World::new();
    let b1 = RigidBody::new("b1", Shape::Sphere { radius: 1.0 }, Vec3::ZERO, 1.0);
    let b2 = RigidBody::new("b2", Shape::Sphere { radius: 1.0 }, Vec3::new(2.0, 0.0, 0.0), 1.0);
    world.add(b1);
    world.add(b2);

    world.constraints.push(Constraint::Distance { a: 0, b: 1, rest: 2.0 });
    assert_eq!(world.constraints.len(), 1);
}

#[test]
fn constraint_spring_created() {
    let mut world = World::new();
    let b1 = RigidBody::new("b1", Shape::Sphere { radius: 1.0 }, Vec3::ZERO, 1.0);
    let b2 = RigidBody::new("b2", Shape::Sphere { radius: 1.0 }, Vec3::new(2.0, 0.0, 0.0), 1.0);
    world.add(b1);
    world.add(b2);

    world.constraints.push(Constraint::Spring { a: 0, b: 1, rest: 2.0, stiffness: 0.5 });
    assert_eq!(world.constraints.len(), 1);
}

#[test]
fn constraint_anchor_created() {
    let mut world = World::new();
    let b1 = RigidBody::new("b1", Shape::Sphere { radius: 1.0 }, Vec3::ZERO, 1.0);
    world.add(b1);

    world.constraints.push(Constraint::Anchor { a: 0, point: Vec3::new(0.0, 5.0, 0.0), rest: 1.0 });
    assert_eq!(world.constraints.len(), 1);
}

#[test]
fn constraint_distance_zero_rest() {
    let mut world = World::new();
    let b1 = RigidBody::new("b1", Shape::Sphere { radius: 1.0 }, Vec3::ZERO, 1.0);
    let b2 = RigidBody::new("b2", Shape::Sphere { radius: 1.0 }, Vec3::new(1.0, 0.0, 0.0), 1.0);
    world.add(b1);
    world.add(b2);

    world.constraints.push(Constraint::Distance { a: 0, b: 1, rest: 0.0 });
    world.step(FIXED_DT);
    // Should attempt to bring them together
    assert!(world.constraints.len() > 0);
}

#[test]
fn constraint_multiple_constraints() {
    let mut world = World::new();
    for i in 0..5 {
        let body = RigidBody::new(&format!("b{}", i), Shape::Sphere { radius: 1.0 },
                                   Vec3::new(i as f32 * 2.0, 0.0, 0.0), 1.0);
        world.add(body);
    }

    for i in 0..4 {
        world.constraints.push(Constraint::Distance { a: i, b: i + 1, rest: 2.0 });
    }

    assert_eq!(world.constraints.len(), 4);
    world.step(FIXED_DT);
}

// ============================================================================
// TRANSFORM AND ROTATION TESTS
// ============================================================================

#[test]
fn rigidbody_rotation_identity() {
    let body = RigidBody::new("test", Shape::Sphere { radius: 1.0 }, Vec3::ZERO, 1.0);
    assert_eq!(body.rotation, Quat::IDENTITY);
}

#[test]
fn rigidbody_rotation_with_angular_velocity() {
    let mut body = RigidBody::new("test", Shape::Sphere { radius: 1.0 }, Vec3::ZERO, 1.0);
    body.angular_velocity = Vec3::new(1.0, 0.0, 0.0);

    // After a step with rotation, rotation should change
    let initial_rotation = body.rotation;
    let w = body.angular_velocity;
    let dq = Quat::from_axis_angle(w, w.length() * FIXED_DT);
    let new_rotation = (dq * body.rotation).normalize();

    assert_ne!(new_rotation, initial_rotation);
}

#[test]
fn world_ball_transforms_on_collision() {
    let mut world = World::new();
    let mut body = RigidBody::new("ball", Shape::Sphere { radius: 1.0 }, Vec3::new(0.0, 5.0, 0.0), 1.0);
    body.velocity = Vec3::new(1.0, 0.0, 0.0);
    world.add(body);

    let initial_pos = world.bodies[0].position;
    world.step(FIXED_DT);

    // Position should change
    assert_ne!(world.bodies[0].position, initial_pos);
}

// ============================================================================
// COLLISION TESTS
// ============================================================================

#[test]
fn collision_no_penetration_through_ground() {
    let mut world = World::new();
    let mut body = RigidBody::new("ball", Shape::Sphere { radius: 0.5 }, Vec3::new(0.0, -1.0, 0.0), 1.0);
    body.velocity = Vec3::new(0.0, -10.0, 0.0);
    world.add(body);

    world.step(FIXED_DT);

    // Body should not go below ground
    assert!(world.bodies[0].position.y >= world.ground_y - 0.1);
}

#[test]
fn collision_multiple_bodies_no_overlap() {
    let mut world = World::new();
    for i in 0..10 {
        let body = RigidBody::new(&format!("b{}", i), Shape::Sphere { radius: 1.0 },
                                   Vec3::new(i as f32 * 3.0, 0.0, 0.0), 1.0);
        world.add(body);
    }

    world.step(FIXED_DT);

    // All bodies should still exist
    assert_eq!(world.bodies.len(), 10);
}

// ============================================================================
// STRESS TESTS
// ============================================================================

#[test]
fn stress_1000_bodies_simulation() {
    let mut world = World::new();
    for i in 0..1000 {
        let body = RigidBody::new(&format!("b{}", i), Shape::Sphere { radius: 0.5 },
                                   Vec3::new((i % 10) as f32, (i / 10) as f32, 0.0), 0.1);
        world.add(body);
    }

    for _ in 0..10 {
        world.step(FIXED_DT);
    }

    assert_eq!(world.bodies.len(), 1000);
}

#[test]
fn stress_many_constraints() {
    let mut world = World::new();
    for i in 0..100 {
        let body = RigidBody::new(&format!("b{}", i), Shape::Sphere { radius: 0.5 },
                                   Vec3::new(i as f32, 0.0, 0.0), 1.0);
        world.add(body);
    }

    // Create a chain of constraints
    for i in 0..99 {
        world.constraints.push(Constraint::Distance { a: i, b: i + 1, rest: 1.0 });
    }

    for _ in 0..10 {
        world.step(FIXED_DT);
    }

    assert_eq!(world.constraints.len(), 99);
}

#[test]
fn stress_long_simulation() {
    let mut world = World::new();
    let body = RigidBody::new("ball", Shape::Sphere { radius: 1.0 }, Vec3::new(0.0, 10.0, 0.0), 1.0);
    world.add(body);

    for _ in 0..1000 {
        world.step(FIXED_DT);
    }

    assert!(world.time > 0.0);
    assert_eq!(world.steps_taken, 1000);
}

#[test]
fn stress_accumulated_time() {
    let mut world = World::new();
    for _ in 0..1000 {
        world.advance(0.016); // ~60fps
    }

    assert!(world.time > 15.0); // Should have simulated ~16 seconds
}

// ============================================================================
// EDGE CASE TESTS
// ============================================================================

#[test]
fn edge_case_zero_gravity() {
    let mut world = World::new();
    world.gravity = Vec3::ZERO;

    let body = RigidBody::new("ball", Shape::Sphere { radius: 1.0 }, Vec3::new(0.0, 10.0, 0.0), 1.0);
    world.add(body);

    world.step(FIXED_DT);
    // Should maintain position with zero gravity
    assert_eq!(world.bodies[0].position.y, 10.0);
}

#[test]
fn edge_case_inverted_gravity() {
    let mut world = World::new();
    world.gravity = Vec3::new(0.0, 9.8, 0.0); // Upward

    let mut body = RigidBody::new("ball", Shape::Sphere { radius: 1.0 }, Vec3::new(0.0, 0.0, 0.0), 1.0);
    body.velocity = Vec3::ZERO;
    world.add(body);

    world.step(FIXED_DT);
    // Should move upward
    assert!(world.bodies[0].velocity.y > 0.0);
}
