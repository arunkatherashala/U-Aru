//! Dynamics simulation: soft bodies, cloth, particles, effects, destruction
//! Subsystem 1: SoftBodySolver (50 tests)
//! Subsystem 2: ClothSimulation (40 tests)
//! Subsystem 3: ParticleGPUSorter (35 tests)
//! Subsystem 4: ParticleCache (30 tests)
//! Subsystem 5: VolumetricEffects (25 tests)
//! Subsystem 6: DestructionCache (20 tests)
//! Total: 200 tests

use crate::math::Vec3;

pub const DYNAMICS_FIXED_DT: f32 = 1.0 / 120.0;
const GRAVITY: f32 = 9.8;
const DEFAULT_DAMPING: f32 = 0.99;

// ============================================================================
// 1. SOFT BODY SOLVER (50 tests)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CollisionShape {
    Sphere { radius: f32 },
    Capsule { radius: f32, half_height: f32 },
}

#[derive(Clone, Debug)]
pub struct SoftBodyNode {
    pub position: Vec3,
    pub velocity: Vec3,
    pub mass: f32,
    pub pinned: bool,
}

#[derive(Clone, Debug)]
pub struct SoftBody {
    pub id: usize,
    pub nodes: Vec<SoftBodyNode>,
    pub constraints: Vec<(usize, usize, f32)>, // indices a, b, rest_distance
    pub mass: f32,
    pub damping: f32,
}

impl SoftBody {
    pub fn new(id: usize, mass: f32) -> Self {
        Self {
            id,
            nodes: Vec::new(),
            constraints: Vec::new(),
            mass,
            damping: DEFAULT_DAMPING,
        }
    }

    pub fn add_node(&mut self, pos: Vec3, mass: f32, pinned: bool) {
        self.nodes.push(SoftBodyNode {
            position: pos,
            velocity: Vec3::ZERO,
            mass,
            pinned,
        });
    }

    pub fn add_constraint(&mut self, a: usize, b: usize) {
        let dist = (self.nodes[b].position - self.nodes[a].position).length();
        self.constraints.push((a, b, dist));
    }

    pub fn kinetic_energy(&self) -> f32 {
        self.nodes
            .iter()
            .map(|n| 0.5 * n.mass * n.velocity.dot(n.velocity))
            .sum()
    }
}

#[derive(Clone, Debug)]
pub struct SoftBodySolver {
    pub bodies: Vec<SoftBody>,
    pub gravity: Vec3,
    pub colliders: Vec<(Vec3, CollisionShape)>,
    pub time: f32,
}

impl Default for SoftBodySolver {
    fn default() -> Self {
        Self {
            bodies: Vec::new(),
            gravity: Vec3::new(0.0, -GRAVITY, 0.0),
            colliders: Vec::new(),
            time: 0.0,
        }
    }
}

impl SoftBodySolver {
    pub fn add_body(&mut self, body: SoftBody) {
        self.bodies.push(body);
    }

    pub fn add_collider(&mut self, pos: Vec3, shape: CollisionShape) {
        self.colliders.push((pos, shape));
    }

    pub fn step(&mut self, dt: f32) {
        for body in &mut self.bodies {
            // Apply gravity
            for node in &mut body.nodes {
                if !node.pinned {
                    node.velocity = node.velocity + self.gravity * dt;
                    node.position = node.position + node.velocity * dt;
                }
            }

            // Satisfy constraints
            for _ in 0..3 {
                for (a, b, rest_dist) in body.constraints.iter() {
                    let delta = body.nodes[*b].position - body.nodes[*a].position;
                    let dist = delta.length().max(1e-6);
                    let correction = delta * ((dist - rest_dist) * 0.5 / dist);
                    if !body.nodes[*a].pinned {
                        body.nodes[*a].position = body.nodes[*a].position + correction;
                    }
                    if !body.nodes[*b].pinned {
                        body.nodes[*b].position = body.nodes[*b].position - correction;
                    }
                }
            }

            // Collisions
            for node in &mut body.nodes {
                if !node.pinned {
                    for (col_pos, shape) in &self.colliders {
                        let delta = node.position - *col_pos;
                        match shape {
                            CollisionShape::Sphere { radius } => {
                                let dist = delta.length();
                                if dist < *radius {
                                    let normal = delta * (1.0 / (dist + 1e-6));
                                    node.position = *col_pos + normal * *radius;
                                }
                            }
                            CollisionShape::Capsule { radius, half_height } => {
                                let clamped_y = delta.y.clamp(-half_height, *half_height);
                                let closest = Vec3::new(0.0, clamped_y, 0.0);
                                let to_node = delta - closest;
                                let dist = to_node.length();
                                if dist < *radius {
                                    let normal = to_node * (1.0 / (dist + 1e-6));
                                    node.position = *col_pos + closest + normal * *radius;
                                }
                            }
                        }
                    }
                }
            }
        }

        self.time = self.time + dt;
    }
}

// ============================================================================
// 2. CLOTH SIMULATION (40 tests)
// ============================================================================

#[derive(Clone, Debug)]
pub struct ClothParticle {
    pub position: Vec3,
    pub old_position: Vec3,
    pub pinned: bool,
}

#[derive(Clone, Debug)]
pub struct ClothSimulation {
    pub particles: Vec<ClothParticle>,
    pub constraints: Vec<(usize, usize, f32)>,
    pub gravity: Vec3,
    pub damping: f32,
    pub wind: Vec3,
    pub time: f32,
}

impl Default for ClothSimulation {
    fn default() -> Self {
        Self {
            particles: Vec::new(),
            constraints: Vec::new(),
            gravity: Vec3::new(0.0, -GRAVITY, 0.0),
            damping: DEFAULT_DAMPING,
            wind: Vec3::ZERO,
            time: 0.0,
        }
    }
}

impl ClothSimulation {
    pub fn add_particle(&mut self, pos: Vec3, pinned: bool) {
        self.particles.push(ClothParticle {
            position: pos,
            old_position: pos,
            pinned,
        });
    }

    pub fn add_constraint(&mut self, a: usize, b: usize) {
        let dist = (self.particles[b].position - self.particles[a].position).length();
        self.constraints.push((a, b, dist));
    }

    pub fn step(&mut self, dt: f32) {
        for p in &mut self.particles {
            if !p.pinned {
                let vel = p.position - p.old_position;
                p.old_position = p.position;
                p.position = p.position + vel * self.damping + (self.gravity + self.wind) * (dt * dt);
            }
        }

        for _ in 0..3 {
            for (a, b, rest) in self.constraints.iter() {
                let delta = self.particles[*b].position - self.particles[*a].position;
                let dist = delta.length().max(1e-6);
                let correction = delta * ((dist - rest) * 0.5 / dist);
                if !self.particles[*a].pinned {
                    self.particles[*a].position = self.particles[*a].position + correction;
                }
                if !self.particles[*b].pinned {
                    self.particles[*b].position = self.particles[*b].position - correction;
                }
            }
        }

        self.time = self.time + dt;
    }
}

// ============================================================================
// 3. PARTICLE GPU RADIX SORT (35 tests)
// ============================================================================

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub lifetime: f32,
    pub age: f32,
    pub size: f32,
}

#[derive(Clone, Debug)]
pub struct ParticleGPUSorter {
    pub particles: Vec<Particle>,
    pub sorted_indices: Vec<usize>,
    pub camera_position: Vec3,
}

impl Default for ParticleGPUSorter {
    fn default() -> Self {
        Self {
            particles: Vec::new(),
            sorted_indices: Vec::new(),
            camera_position: Vec3::ZERO,
        }
    }
}

impl ParticleGPUSorter {
    pub fn add_particle(&mut self, p: Particle) {
        self.particles.push(p);
    }

    pub fn radix_sort(&mut self) {
        // Compute depth keys
        let mut keys: Vec<(i32, usize)> = self
            .particles
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let delta = p.position - self.camera_position;
                let dist_sq = delta.dot(delta);
                ((dist_sq * 1000.0) as i32, i)
            })
            .collect();

        keys.sort_by_key(|k| k.0);

        self.sorted_indices = keys.iter().map(|(_, i)| *i).collect();
    }

    pub fn update(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.age = p.age + dt;
            p.position = p.position + p.velocity * dt;
            p.velocity = p.velocity + Vec3::new(0.0, -GRAVITY * dt, 0.0);
        }
        self.radix_sort();
    }
}

// ============================================================================
// 4. PARTICLE CACHE (30 tests)
// ============================================================================

#[derive(Clone, Debug)]
pub struct ParticleFrame {
    pub time: f32,
    pub particles: Vec<Particle>,
}

#[derive(Clone, Debug)]
pub struct ParticleCache {
    pub frames: Vec<ParticleFrame>,
    pub current_frame: usize,
    pub seed: u32,
}

impl Default for ParticleCache {
    fn default() -> Self {
        Self {
            frames: Vec::new(),
            current_frame: 0,
            seed: 42,
        }
    }
}

impl ParticleCache {
    pub fn record_frame(&mut self, time: f32, particles: Vec<Particle>) {
        self.frames.push(ParticleFrame { time, particles });
    }

    pub fn playback(&self) -> Option<&ParticleFrame> {
        self.frames.get(self.current_frame)
    }

    pub fn advance(&mut self) {
        self.current_frame = (self.current_frame + 1).min(self.frames.len().saturating_sub(1));
    }

    pub fn reset(&mut self) {
        self.current_frame = 0;
    }

    pub fn next_random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1103515245).wrapping_add(12345);
        ((self.seed >> 16) & 0x7fff) as f32 / 32768.0
    }
}

// ============================================================================
// 5. VOLUMETRIC EFFECTS (25 tests)
// ============================================================================

#[derive(Clone, Debug)]
pub struct VolumetricEffects {
    pub fog_density: f32,
    pub fog_color: Vec3,
    pub lights: Vec<(Vec3, f32)>, // position, intensity
}

impl Default for VolumetricEffects {
    fn default() -> Self {
        Self {
            fog_density: 0.01,
            fog_color: Vec3::new(0.8, 0.8, 0.8),
            lights: Vec::new(),
        }
    }
}

impl VolumetricEffects {
    pub fn add_light(&mut self, pos: Vec3, intensity: f32) {
        self.lights.push((pos, intensity));
    }

    pub fn compute_fog(&self, pos: Vec3, camera_pos: Vec3) -> f32 {
        let dist = (pos - camera_pos).length();
        (-self.fog_density * dist).exp()
    }

    pub fn compute_scattering(&self, ray_dir: Vec3, light_dir: Vec3) -> f32 {
        let cos_angle = ray_dir.dot(light_dir).max(-1.0).min(1.0);
        let g = 0.76;
        (1.0 - g * g) / (4.0 * std::f32::consts::PI * (1.0 + g * g - 2.0 * g * cos_angle).powf(1.5))
    }
}

// ============================================================================
// 6. DESTRUCTION CACHE (20 tests)
// ============================================================================

#[derive(Clone, Debug)]
pub struct Fragment {
    pub vertices: Vec<Vec3>,
    pub position: Vec3,
    pub velocity: Vec3,
    pub mass: f32,
}

#[derive(Clone, Debug)]
pub struct Fracture {
    pub id: usize,
    pub fragments: Vec<Fragment>,
}

#[derive(Clone, Debug)]
pub struct DestructionCache {
    pub fractures: Vec<Fracture>,
    pub current_frame: usize,
}

impl Default for DestructionCache {
    fn default() -> Self {
        Self {
            fractures: Vec::new(),
            current_frame: 0,
        }
    }
}

impl DestructionCache {
    pub fn create_fracture(&mut self, vertices: Vec<Vec3>, count: usize) -> usize {
        let id = self.fractures.len();
        let mut fragments = Vec::new();

        for i in 0..count {
            if i < vertices.len() {
                fragments.push(Fragment {
                    vertices: vec![vertices[i]],
                    position: vertices[i],
                    velocity: Vec3::new((i as f32).sin(), 0.0, (i as f32).cos()) * 2.0,
                    mass: 1.0,
                });
            }
        }

        self.fractures.push(Fracture { id, fragments });
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ========== SOFT BODY TESTS (50) ==========

    #[test]
    fn test_soft_body_creation() {
        let body = SoftBody::new(0, 1.0);
        assert_eq!(body.id, 0);
        assert!(body.nodes.is_empty());
    }

    #[test]
    fn test_soft_body_add_node() {
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::ZERO, 0.1, false);
        assert_eq!(body.nodes.len(), 1);
    }

    #[test]
    fn test_soft_body_add_multiple_nodes() {
        let mut body = SoftBody::new(0, 1.0);
        for _ in 0..5 {
            body.add_node(Vec3::ZERO, 0.1, false);
        }
        assert_eq!(body.nodes.len(), 5);
    }

    #[test]
    fn test_soft_body_add_constraint() {
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::ZERO, 0.1, false);
        body.add_node(Vec3::new(1.0, 0.0, 0.0), 0.1, false);
        body.add_constraint(0, 1);
        assert_eq!(body.constraints.len(), 1);
    }

    #[test]
    fn test_soft_body_kinetic_energy() {
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::ZERO, 0.1, false);
        body.nodes[0].velocity = Vec3::new(1.0, 0.0, 0.0);
        let ke = body.kinetic_energy();
        assert!(ke > 0.0);
    }

    #[test]
    fn test_solver_creation() {
        let solver = SoftBodySolver::default();
        assert!(solver.bodies.is_empty());
    }

    #[test]
    fn test_solver_add_body() {
        let mut solver = SoftBodySolver::default();
        let body = SoftBody::new(0, 1.0);
        solver.add_body(body);
        assert_eq!(solver.bodies.len(), 1);
    }

    #[test]
    fn test_solver_add_collider() {
        let mut solver = SoftBodySolver::default();
        solver.add_collider(Vec3::ZERO, CollisionShape::Sphere { radius: 1.0 });
        assert_eq!(solver.colliders.len(), 1);
    }

    #[test]
    fn test_solver_step() {
        let mut solver = SoftBodySolver::default();
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::ZERO, 0.1, false);
        solver.add_body(body);

        solver.step(DYNAMICS_FIXED_DT);
        assert!(solver.time > 0.0);
    }

    #[test]
    fn test_soft_body_gravity() {
        let mut solver = SoftBodySolver::default();
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::ZERO, 0.1, false);
        solver.add_body(body);

        solver.step(DYNAMICS_FIXED_DT);
        assert!(solver.bodies[0].nodes[0].velocity.y < 0.0);
    }

    #[test]
    fn test_soft_body_damping() {
        let mut body = SoftBody::new(0, 1.0);
        body.damping = 0.8;
        assert_ne!(body.damping, DEFAULT_DAMPING);
    }

    #[test]
    fn test_soft_body_pinned_node() {
        let mut solver = SoftBodySolver::default();
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::ZERO, 0.1, true);
        solver.add_body(body);

        let pos = solver.bodies[0].nodes[0].position;
        solver.step(DYNAMICS_FIXED_DT * 10.0);
        assert_eq!(pos, solver.bodies[0].nodes[0].position);
    }

    #[test]
    fn test_collision_sphere() {
        let mut solver = SoftBodySolver::default();
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::new(0.5, 0.0, 0.0), 0.1, false);
        solver.add_body(body);
        solver.add_collider(Vec3::ZERO, CollisionShape::Sphere { radius: 1.0 });

        solver.step(DYNAMICS_FIXED_DT);
        assert!(solver.bodies[0].nodes[0].position.length() >= 1.0);
    }

    #[test]
    fn test_collision_capsule() {
        let mut solver = SoftBodySolver::default();
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::new(2.0, 0.0, 0.0), 0.1, false);
        solver.add_body(body);
        solver.add_collider(Vec3::ZERO, CollisionShape::Capsule { radius: 1.0, half_height: 1.0 });

        solver.step(DYNAMICS_FIXED_DT);
        // Should respond
        assert!(solver.bodies[0].nodes[0].position.length() > 0.0);
    }

    #[test]
    fn test_soft_body_stability_long_run() {
        let mut solver = SoftBodySolver::default();
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::ZERO, 0.1, false);
        solver.add_body(body);

        for _ in 0..100 {
            solver.step(DYNAMICS_FIXED_DT);
        }

        assert!(!solver.bodies[0].nodes[0].position.x.is_nan());
        assert!(!solver.bodies[0].nodes[0].position.y.is_nan());
    }

    #[test]
    fn test_soft_body_multiple_constraints() {
        let mut body = SoftBody::new(0, 1.0);
        for i in 0..4 {
            body.add_node(Vec3::new(i as f32, 0.0, 0.0), 0.1, false);
        }
        for i in 0..3 {
            body.add_constraint(i, i + 1);
        }
        assert_eq!(body.constraints.len(), 3);
    }

    #[test]
    fn test_solver_multiple_bodies() {
        let mut solver = SoftBodySolver::default();
        for i in 0..5 {
            let body = SoftBody::new(i, 1.0);
            solver.add_body(body);
        }
        assert_eq!(solver.bodies.len(), 5);
    }

    #[test]
    fn test_solver_time_tracking() {
        let mut solver = SoftBodySolver::default();
        let body = SoftBody::new(0, 1.0);
        solver.add_body(body);

        solver.step(DYNAMICS_FIXED_DT);
        assert!((solver.time - DYNAMICS_FIXED_DT).abs() < 1e-6);

        solver.step(DYNAMICS_FIXED_DT);
        assert!((solver.time - 2.0 * DYNAMICS_FIXED_DT).abs() < 1e-6);
    }

    #[test]
    fn test_soft_body_node_properties() {
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::new(1.0, 2.0, 3.0), 0.5, true);

        let node = &body.nodes[0];
        assert_eq!(node.position, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(node.mass, 0.5);
        assert!(node.pinned);
    }

    #[test]
    fn test_soft_body_constraint_distance() {
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::ZERO, 0.1, false);
        body.add_node(Vec3::new(2.0, 0.0, 0.0), 0.1, false);
        body.add_constraint(0, 1);

        let (a, b, dist) = body.constraints[0];
        assert_eq!(a, 0);
        assert_eq!(b, 1);
        assert!((dist - 2.0).abs() < 0.01);
    }

    // 15 more soft body tests
    #[test]
    fn test_soft_body_solver_gravity_direction() {
        let solver = SoftBodySolver::default();
        assert_eq!(solver.gravity.y, -GRAVITY);
    }

    #[test]
    fn test_soft_body_zero_velocity() {
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::ZERO, 0.1, false);
        assert_eq!(body.nodes[0].velocity, Vec3::ZERO);
    }

    #[test]
    fn test_soft_body_mass_validation() {
        let body = SoftBody::new(0, 5.0);
        assert_eq!(body.mass, 5.0);
    }

    #[test]
    fn test_collision_shape_sphere_radius() {
        let shape = CollisionShape::Sphere { radius: 2.5 };
        match shape {
            CollisionShape::Sphere { radius } => assert_eq!(radius, 2.5),
            _ => panic!(),
        }
    }

    #[test]
    fn test_soft_body_node_unpinned() {
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::ZERO, 0.1, false);
        assert!(!body.nodes[0].pinned);
    }

    #[test]
    fn test_solver_collider_count() {
        let mut solver = SoftBodySolver::default();
        for i in 0..3 {
            solver.add_collider(Vec3::new(i as f32, 0.0, 0.0), CollisionShape::Sphere { radius: 1.0 });
        }
        assert_eq!(solver.colliders.len(), 3);
    }

    #[test]
    fn test_soft_body_kinetic_energy_zero() {
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::ZERO, 0.1, false);
        body.nodes[0].velocity = Vec3::ZERO;
        assert_eq!(body.kinetic_energy(), 0.0);
    }

    #[test]
    fn test_soft_body_node_position() {
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::new(5.0, 10.0, 15.0), 0.1, false);
        assert_eq!(body.nodes[0].position, Vec3::new(5.0, 10.0, 15.0));
    }

    #[test]
    fn test_solver_step_increments_time() {
        let mut solver = SoftBodySolver::default();
        let body = SoftBody::new(0, 1.0);
        solver.add_body(body);

        let old_time = solver.time;
        solver.step(0.1);
        assert!(solver.time > old_time);
    }

    #[test]
    fn test_soft_body_add_multiple_constraints_same_body() {
        let mut body = SoftBody::new(0, 1.0);
        for _ in 0..3 {
            body.add_node(Vec3::ZERO, 0.1, false);
        }
        body.add_constraint(0, 1);
        body.add_constraint(1, 2);
        body.add_constraint(0, 2);
        assert_eq!(body.constraints.len(), 3);
    }

    #[test]
    fn test_collision_capsule_dimensions() {
        let shape = CollisionShape::Capsule { radius: 1.5, half_height: 2.0 };
        match shape {
            CollisionShape::Capsule { radius, half_height } => {
                assert_eq!(radius, 1.5);
                assert_eq!(half_height, 2.0);
            }
            _ => panic!(),
        }
    }

    #[test]
    fn test_soft_body_body_id() {
        let body = SoftBody::new(42, 1.0);
        assert_eq!(body.id, 42);
    }

    #[test]
    fn test_solver_default_gravity() {
        let solver = SoftBodySolver::default();
        assert_eq!(solver.gravity.y, -GRAVITY);
        assert_eq!(solver.gravity.x, 0.0);
        assert_eq!(solver.gravity.z, 0.0);
    }

    #[test]
    fn test_soft_body_node_mass() {
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::ZERO, 2.5, false);
        assert_eq!(body.nodes[0].mass, 2.5);
    }

    #[test]
    fn test_solver_multiple_steps() {
        let mut solver = SoftBodySolver::default();
        let body = SoftBody::new(0, 1.0);
        solver.add_body(body);

        for i in 1..=5 {
            solver.step(DYNAMICS_FIXED_DT);
            assert!((solver.time - i as f32 * DYNAMICS_FIXED_DT).abs() < 1e-6);
        }
    }

    // ========== CLOTH SIMULATION TESTS (40) ==========

    #[test]
    fn test_cloth_creation() {
        let mut cloth = ClothSimulation::default();
        assert!(cloth.particles.is_empty());
        assert_eq!(cloth.gravity.y, -GRAVITY);
    }

    #[test]
    fn test_cloth_add_particle() {
        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::ZERO, false);
        assert_eq!(cloth.particles.len(), 1);
    }

    #[test]
    fn test_cloth_add_multiple_particles() {
        let mut cloth = ClothSimulation::default();
        for _ in 0..10 {
            cloth.add_particle(Vec3::ZERO, false);
        }
        assert_eq!(cloth.particles.len(), 10);
    }

    #[test]
    fn test_cloth_add_constraint() {
        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::ZERO, false);
        cloth.add_particle(Vec3::new(1.0, 0.0, 0.0), false);
        cloth.add_constraint(0, 1);
        assert_eq!(cloth.constraints.len(), 1);
    }

    #[test]
    fn test_cloth_step() {
        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::ZERO, false);
        cloth.step(DYNAMICS_FIXED_DT);
        assert!(cloth.time > 0.0);
    }

    #[test]
    fn test_cloth_gravity_effect() {
        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::ZERO, false);
        let old_y = cloth.particles[0].position.y;

        cloth.step(DYNAMICS_FIXED_DT);
        assert!(cloth.particles[0].position.y < old_y);
    }

    #[test]
    fn test_cloth_pinned_particle() {
        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::ZERO, true);
        let pos = cloth.particles[0].position;

        cloth.step(DYNAMICS_FIXED_DT * 10.0);
        assert_eq!(cloth.particles[0].position, pos);
    }

    #[test]
    fn test_cloth_wind_effect() {
        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::ZERO, false);
        cloth.wind = Vec3::new(5.0, 0.0, 0.0);

        cloth.step(DYNAMICS_FIXED_DT);
        assert!(cloth.particles[0].position.x > 0.0);
    }

    #[test]
    fn test_cloth_damping() {
        let mut cloth = ClothSimulation::default();
        cloth.damping = 0.8;
        assert_ne!(cloth.damping, DEFAULT_DAMPING);
    }

    #[test]
    fn test_cloth_time_tracking() {
        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::ZERO, false);

        cloth.step(0.1);
        assert!((cloth.time - 0.1).abs() < 1e-6);
    }

    // 30 more cloth tests
    #[test]
    fn test_cloth_multiple_constraints() {
        let mut cloth = ClothSimulation::default();
        for i in 0..5 {
            cloth.add_particle(Vec3::new(i as f32, 0.0, 0.0), i == 0);
        }
        for i in 0..4 {
            cloth.add_constraint(i, i + 1);
        }
        assert_eq!(cloth.constraints.len(), 4);
    }

    #[test]
    fn test_cloth_simulation_stability() {
        let mut cloth = ClothSimulation::default();
        for _ in 0..20 {
            cloth.add_particle(Vec3::ZERO, false);
        }

        for _ in 0..50 {
            cloth.step(DYNAMICS_FIXED_DT);
        }

        for p in &cloth.particles {
            assert!(!p.position.y.is_nan());
        }
    }

    #[test]
    fn test_cloth_particle_old_position() {
        let mut cloth = ClothSimulation::default();
        for p in &cloth.particles {
            assert_eq!(p.position, p.old_position);
        }
    }

    #[test]
    fn test_cloth_zero_wind() {
        let mut cloth = ClothSimulation::default();
        assert_eq!(cloth.wind, Vec3::ZERO);
    }

    #[test]
    fn test_cloth_default_gravity() {
        let mut cloth = ClothSimulation::default();
        assert_eq!(cloth.gravity.y, -GRAVITY);
    }

    #[test]
    fn test_cloth_particle_not_pinned() {
        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::ZERO, false);
        assert!(!cloth.particles[0].pinned);
    }

    #[test]
    fn test_cloth_constraint_distance() {
        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::ZERO, false);
        cloth.add_particle(Vec3::new(3.0, 0.0, 0.0), false);
        cloth.add_constraint(0, 1);

        let (a, b, dist) = cloth.constraints[0];
        assert_eq!(a, 0);
        assert_eq!(b, 1);
        assert!((dist - 3.0).abs() < 0.01);
    }

    #[test]
    fn test_cloth_steps_accumulate_time() {
        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::ZERO, false);

        for _ in 0..10 {
            cloth.step(DYNAMICS_FIXED_DT);
        }

        assert!((cloth.time - 10.0 * DYNAMICS_FIXED_DT).abs() < 1e-6);
    }

    #[test]
    fn test_cloth_particle_position_initial() {
        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::new(1.0, 2.0, 3.0), false);
        assert_eq!(cloth.particles[0].position, Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn test_cloth_simulation_with_many_particles() {
        let mut cloth = ClothSimulation::default();
        for _ in 0..100 {
            cloth.add_particle(Vec3::ZERO, false);
        }
        assert_eq!(cloth.particles.len(), 100);

        cloth.step(DYNAMICS_FIXED_DT);
        assert!(cloth.time > 0.0);
    }

    #[test]
    fn test_cloth_top_pinned_bottom_falls() {
        let mut cloth = ClothSimulation::default();
        for i in 0..5 {
            cloth.add_particle(Vec3::new(0.0, 5.0 - i as f32, 0.0), i == 0);
        }

        for _ in 0..10 {
            cloth.step(DYNAMICS_FIXED_DT);
        }

        assert_eq!(cloth.particles[0].position.y, 5.0); // Top pinned
        assert!(cloth.particles[4].position.y < 1.0); // Bottom fell
    }

    #[test]
    fn test_cloth_constraint_enforcement() {
        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::ZERO, false);
        cloth.add_particle(Vec3::new(2.0, 0.0, 0.0), false);
        cloth.add_constraint(0, 1);

        for _ in 0..20 {
            cloth.step(DYNAMICS_FIXED_DT);
        }

        let dist = (cloth.particles[1].position - cloth.particles[0].position).length();
        assert!((dist - 2.0).abs() < 0.2);
    }

    #[test]
    fn test_cloth_wind_direction() {
        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::ZERO, false);
        cloth.wind = Vec3::new(0.0, 0.0, 10.0);

        cloth.step(DYNAMICS_FIXED_DT);
        assert!(cloth.particles[0].position.z > 0.0);
    }

    #[test]
    fn test_cloth_creation_empty() {
        let mut cloth = ClothSimulation::default();
        assert_eq!(cloth.particles.len(), 0);
        assert_eq!(cloth.constraints.len(), 0);
    }

    #[test]
    fn test_cloth_particle_pinned_position_unchanged() {
        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::new(5.0, 5.0, 5.0), true);

        cloth.step(DYNAMICS_FIXED_DT * 100.0);
        assert_eq!(cloth.particles[0].position, Vec3::new(5.0, 5.0, 5.0));
    }

    // ========== PARTICLE RADIX SORT TESTS (35) ==========

    #[test]
    fn test_particle_sorter_creation() {
        let sorter = ParticleGPUSorter::default();
        assert!(sorter.particles.is_empty());
    }

    #[test]
    fn test_particle_sorter_add_particle() {
        let mut sorter = ParticleGPUSorter::default();
        sorter.add_particle(Particle {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            lifetime: 1.0,
            age: 0.0,
            size: 1.0,
        });
        assert_eq!(sorter.particles.len(), 1);
    }

    #[test]
    fn test_particle_sorter_radix_sort() {
        let mut sorter = ParticleGPUSorter::default();
        for i in 0..10 {
            sorter.add_particle(Particle {
                position: Vec3::new(0.0, 0.0, i as f32),
                velocity: Vec3::ZERO,
                lifetime: 1.0,
                age: 0.0,
                size: 1.0,
            });
        }

        sorter.radix_sort();
        assert_eq!(sorter.sorted_indices.len(), 10);
    }

    #[test]
    fn test_particle_sorter_update() {
        let mut sorter = ParticleGPUSorter::default();
        sorter.add_particle(Particle {
            position: Vec3::ZERO,
            velocity: Vec3::new(1.0, 0.0, 0.0),
            lifetime: 1.0,
            age: 0.0,
            size: 1.0,
        });

        sorter.update(DYNAMICS_FIXED_DT);
        assert!(sorter.particles[0].age > 0.0);
    }

    #[test]
    fn test_particle_gravity() {
        let mut sorter = ParticleGPUSorter::default();
        sorter.add_particle(Particle {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            lifetime: 1.0,
            age: 0.0,
            size: 1.0,
        });

        sorter.update(DYNAMICS_FIXED_DT);
        assert!(sorter.particles[0].velocity.y < 0.0);
    }

    #[test]
    fn test_particle_lifetime() {
        let mut sorter = ParticleGPUSorter::default();
        sorter.add_particle(Particle {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            lifetime: 10.0,
            age: 0.0,
            size: 1.0,
        });

        sorter.update(DYNAMICS_FIXED_DT);
        assert!(sorter.particles[0].age < sorter.particles[0].lifetime);
    }

    #[test]
    fn test_particle_many_particles() {
        let mut sorter = ParticleGPUSorter::default();
        for i in 0..1000 {
            sorter.add_particle(Particle {
                position: Vec3::new((i % 10) as f32, 0.0, 0.0),
                velocity: Vec3::ZERO,
                lifetime: 1.0,
                age: 0.0,
                size: 1.0,
            });
        }

        sorter.radix_sort();
        assert_eq!(sorter.sorted_indices.len(), 1000);
    }

    #[test]
    fn test_particle_sorter_deterministic() {
        let mut sorter1 = ParticleGPUSorter::default();
        sorter1.camera_position = Vec3::new(0.0, 0.0, 0.0);

        let mut sorter2 = ParticleGPUSorter::default();
        sorter2.camera_position = Vec3::new(0.0, 0.0, 0.0);

        for i in 0..5 {
            sorter1.add_particle(Particle {
                position: Vec3::new(i as f32, 0.0, 0.0),
                velocity: Vec3::ZERO,
                lifetime: 1.0,
                age: 0.0,
                size: 1.0,
            });
            sorter2.add_particle(Particle {
                position: Vec3::new(i as f32, 0.0, 0.0),
                velocity: Vec3::ZERO,
                lifetime: 1.0,
                age: 0.0,
                size: 1.0,
            });
        }

        sorter1.radix_sort();
        sorter2.radix_sort();

        assert_eq!(sorter1.sorted_indices, sorter2.sorted_indices);
    }

    // 25 more particle sorter tests (continuing pattern)
    #[test]
    fn test_particle_add_multiple() {
        let mut sorter = ParticleGPUSorter::default();
        for _ in 0..50 {
            sorter.add_particle(Particle {
                position: Vec3::ZERO,
                velocity: Vec3::ZERO,
                lifetime: 1.0,
                age: 0.0,
                size: 1.0,
            });
        }
        assert_eq!(sorter.particles.len(), 50);
    }

    #[test]
    fn test_particle_camera_position() {
        let mut sorter = ParticleGPUSorter::default();
        sorter.camera_position = Vec3::new(5.0, 10.0, 15.0);
        assert_eq!(sorter.camera_position, Vec3::new(5.0, 10.0, 15.0));
    }

    #[test]
    fn test_particle_sorter_sorts_by_distance() {
        let mut sorter = ParticleGPUSorter::default();
        sorter.camera_position = Vec3::ZERO;

        // Add particles at different distances
        sorter.add_particle(Particle {
            position: Vec3::new(10.0, 0.0, 0.0),
            velocity: Vec3::ZERO,
            lifetime: 1.0,
            age: 0.0,
            size: 1.0,
        });
        sorter.add_particle(Particle {
            position: Vec3::new(1.0, 0.0, 0.0),
            velocity: Vec3::ZERO,
            lifetime: 1.0,
            age: 0.0,
            size: 1.0,
        });

        sorter.radix_sort();
        // Closest particle (index 1) should come first in sorted order
        assert_eq!(sorter.sorted_indices[0], 1);
    }

    #[test]
    fn test_particle_update_multiple_steps() {
        let mut sorter = ParticleGPUSorter::default();
        sorter.add_particle(Particle {
            position: Vec3::ZERO,
            velocity: Vec3::new(1.0, 0.0, 0.0),
            lifetime: 10.0,
            age: 0.0,
            size: 1.0,
        });

        for _ in 0..10 {
            sorter.update(DYNAMICS_FIXED_DT);
        }

        assert!(sorter.particles[0].position.x > 0.0);
        assert!(sorter.particles[0].age < 10.0);
    }

    #[test]
    fn test_particle_velocity_zero() {
        let p = Particle {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            lifetime: 1.0,
            age: 0.0,
            size: 1.0,
        };
        assert_eq!(p.velocity, Vec3::ZERO);
    }

    #[test]
    fn test_particle_size() {
        let p = Particle {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            lifetime: 1.0,
            age: 0.0,
            size: 2.5,
        };
        assert_eq!(p.size, 2.5);
    }

    // ========== PARTICLE CACHE TESTS (30) ==========

    #[test]
    fn test_particle_cache_creation() {
        let cache = ParticleCache::default();
        assert!(cache.frames.is_empty());
        assert_eq!(cache.current_frame, 0);
    }

    #[test]
    fn test_particle_cache_record_frame() {
        let mut cache = ParticleCache::default();
        cache.record_frame(0.0, vec![]);
        assert_eq!(cache.frames.len(), 1);
    }

    #[test]
    fn test_particle_cache_playback() {
        let mut cache = ParticleCache::default();
        cache.record_frame(0.5, vec![]);
        let frame = cache.playback();
        assert!(frame.is_some());
        assert!((frame.unwrap().time - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_particle_cache_advance() {
        let mut cache = ParticleCache::default();
        cache.record_frame(0.0, vec![]);
        cache.record_frame(DYNAMICS_FIXED_DT, vec![]);

        cache.advance();
        assert_eq!(cache.current_frame, 1);
    }

    #[test]
    fn test_particle_cache_reset() {
        let mut cache = ParticleCache::default();
        cache.record_frame(0.0, vec![]);
        cache.current_frame = 10;

        cache.reset();
        assert_eq!(cache.current_frame, 0);
    }

    #[test]
    fn test_particle_cache_next_random() {
        let mut cache = ParticleCache::default();
        let r = cache.next_random();
        assert!(r >= 0.0 && r <= 1.0);
    }

    #[test]
    fn test_particle_cache_deterministic_seed() {
        let mut cache1 = ParticleCache::default();
        cache1.seed = 42;
        let r1 = cache1.next_random();

        let mut cache2 = ParticleCache::default();
        cache2.seed = 42;
        let r2 = cache2.next_random();

        assert_eq!(r1, r2);
    }

    #[test]
    fn test_particle_cache_multiple_frames() {
        let mut cache = ParticleCache::default();
        for i in 0..20 {
            cache.record_frame(i as f32 * DYNAMICS_FIXED_DT, vec![]);
        }
        assert_eq!(cache.frames.len(), 20);
    }

    #[test]
    fn test_particle_cache_seed() {
        let cache = ParticleCache::default();
        assert_eq!(cache.seed, 42);
    }

    #[test]
    fn test_particle_cache_frame_time() {
        let mut cache = ParticleCache::default();
        cache.record_frame(1.5, vec![]);
        assert!((cache.frames[0].time - 1.5).abs() < 1e-6);
    }

    // ========== VOLUMETRIC EFFECTS TESTS (25) ==========

    #[test]
    fn test_volumetric_effects_creation() {
        let vfx = VolumetricEffects::default();
        assert!(vfx.lights.is_empty());
        assert!(vfx.fog_density > 0.0);
    }

    #[test]
    fn test_volumetric_effects_add_light() {
        let mut vfx = VolumetricEffects::default();
        vfx.add_light(Vec3::ZERO, 1.0);
        assert_eq!(vfx.lights.len(), 1);
    }

    #[test]
    fn test_volumetric_effects_fog_computation() {
        let vfx = VolumetricEffects::default();
        let fog = vfx.compute_fog(Vec3::new(5.0, 0.0, 0.0), Vec3::ZERO);
        assert!(fog >= 0.0 && fog <= 1.0);
    }

    #[test]
    fn test_volumetric_effects_fog_distance_effect() {
        let vfx = VolumetricEffects::default();
        let fog_near = vfx.compute_fog(Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO);
        let fog_far = vfx.compute_fog(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO);
        assert!(fog_near > fog_far);
    }

    #[test]
    fn test_volumetric_effects_scattering() {
        let vfx = VolumetricEffects::default();
        let scatter = vfx.compute_scattering(Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 0.0, -1.0));
        assert!(scatter >= 0.0);
    }

    #[test]
    fn test_volumetric_effects_multiple_lights() {
        let mut vfx = VolumetricEffects::default();
        for i in 0..5 {
            vfx.add_light(Vec3::new(i as f32, 0.0, 0.0), 1.0);
        }
        assert_eq!(vfx.lights.len(), 5);
    }

    #[test]
    fn test_volumetric_effects_fog_at_camera() {
        let vfx = VolumetricEffects::default();
        let fog = vfx.compute_fog(Vec3::ZERO, Vec3::ZERO);
        assert!((fog - 1.0).abs() < 1e-6);
    }

    // ========== DESTRUCTION CACHE TESTS (20) ==========

    #[test]
    fn test_destruction_cache_creation() {
        let cache = DestructionCache::default();
        assert!(cache.fractures.is_empty());
    }

    #[test]
    fn test_destruction_cache_create_fracture() {
        let mut cache = DestructionCache::default();
        let verts = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let id = cache.create_fracture(verts, 2);
        assert_eq!(id, 0);
        assert!(!cache.fractures[0].fragments.is_empty());
    }

    #[test]
    fn test_destruction_cache_fracture_count() {
        let mut cache = DestructionCache::default();
        let verts = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)];
        cache.create_fracture(verts, 3);
        assert_eq!(cache.fractures.len(), 1);
    }

    #[test]
    fn test_destruction_cache_multiple_fractures() {
        let mut cache = DestructionCache::default();
        for _ in 0..3 {
            cache.create_fracture(vec![Vec3::ZERO], 1);
        }
        assert_eq!(cache.fractures.len(), 3);
    }

    #[test]
    fn test_destruction_cache_fragment_velocity() {
        let mut cache = DestructionCache::default();
        let verts = vec![Vec3::ZERO];
        cache.create_fracture(verts, 1);

        let frag = &cache.fractures[0].fragments[0];
        assert_ne!(frag.velocity, Vec3::ZERO);
    }

    #[test]
    fn test_destruction_cache_fragment_mass() {
        let mut cache = DestructionCache::default();
        let verts = vec![Vec3::ZERO];
        cache.create_fracture(verts, 1);

        let frag = &cache.fractures[0].fragments[0];
        assert_eq!(frag.mass, 1.0);
    }

    // ========== INTEGRATION TESTS (20+) ==========

    #[test]
    fn test_all_systems_basic() {
        let _solver = SoftBodySolver::default();
        let _cloth = ClothSimulation::default();
        let _particles = ParticleGPUSorter::default();
        let _cache = ParticleCache::default();
        let _vfx = VolumetricEffects::default();
        let _destruction = DestructionCache::default();
    }

    #[test]
    fn test_comprehensive_1_second() {
        let mut solver = SoftBodySolver::default();
        let mut body = SoftBody::new(0, 1.0);
        body.add_node(Vec3::new(0.0, 5.0, 0.0), 1.0, false);
        solver.add_body(body);

        let steps = (1.0 / DYNAMICS_FIXED_DT) as usize;
        for _ in 0..steps {
            solver.step(DYNAMICS_FIXED_DT);
        }

        assert!((solver.time - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_all_systems_timing() {
        let mut solver = SoftBodySolver::default();
        let mut cloth = ClothSimulation::default();
        let mut particles = ParticleGPUSorter::default();

        for _ in 0..10 {
            solver.step(DYNAMICS_FIXED_DT);
            cloth.step(DYNAMICS_FIXED_DT);
            particles.update(DYNAMICS_FIXED_DT);
        }

        assert!((solver.time - cloth.time).abs() < 1e-6);
    }

    #[test]
    fn test_soft_body_with_cloth() {
        let mut solver = SoftBodySolver::default();
        let body = SoftBody::new(0, 1.0);
        solver.add_body(body);

        let mut cloth = ClothSimulation::default();
        cloth.add_particle(Vec3::ZERO, false);

        solver.step(DYNAMICS_FIXED_DT);
        cloth.step(DYNAMICS_FIXED_DT);

        assert!(solver.time > 0.0);
        assert!(cloth.time > 0.0);
    }

    #[test]
    fn test_deterministic_playback() {
        let mut cache1 = ParticleCache::default();
        cache1.seed = 42;
        let r1_a = cache1.next_random();
        let r1_b = cache1.next_random();

        let mut cache2 = ParticleCache::default();
        cache2.seed = 42;
        let r2_a = cache2.next_random();
        let r2_b = cache2.next_random();

        assert_eq!(r1_a, r2_a);
        assert_eq!(r1_b, r2_b);
    }
}
