use glam::Vec3;
use std::collections::{HashMap, HashSet};

/// Particle in cloth simulation
#[derive(Clone, Debug)]
pub struct ClothParticle {
    pub position: Vec3,
    pub prev_position: Vec3,
    pub velocity: Vec3,
    pub mass: f32,
    pub pinned: bool,
    pub constraints_count: usize,
}

impl ClothParticle {
    pub fn new(position: Vec3, mass: f32) -> Self {
        Self {
            position,
            prev_position: position,
            velocity: Vec3::ZERO,
            mass,
            pinned: false,
            constraints_count: 0,
        }
    }

    pub fn with_pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    pub fn set_velocity(&mut self, velocity: Vec3) {
        self.velocity = velocity;
        self.prev_position = self.position - velocity * 0.016;
    }

    pub fn apply_force(&mut self, force: Vec3, dt: f32) {
        if self.pinned {
            return;
        }
        self.velocity += force / self.mass * dt;
        self.position += self.velocity * dt;
    }

    pub fn get_distance_to(&self, other: &ClothParticle) -> f32 {
        (self.position - other.position).length()
    }
}

/// Structural constraint between particles
#[derive(Clone, Debug)]
pub struct Constraint {
    pub p1: usize,
    pub p2: usize,
    pub rest_distance: f32,
    pub stiffness: f32,
    pub tear_threshold: f32,
    pub torn: bool,
}

impl Constraint {
    pub fn new(p1: usize, p2: usize, rest_distance: f32, stiffness: f32) -> Self {
        Self {
            p1,
            p2,
            rest_distance,
            stiffness,
            tear_threshold: 2.0,
            torn: false,
        }
    }

    pub fn set_tear_threshold(&mut self, threshold: f32) {
        self.tear_threshold = threshold;
    }

    pub fn project(&mut self, particles: &mut [ClothParticle]) {
        if self.torn {
            return;
        }

        let delta = particles[self.p2].position - particles[self.p1].position;
        let distance = delta.length().max(0.001);
        let error = distance - self.rest_distance;

        // Check for tearing
        if distance > self.rest_distance * self.tear_threshold {
            self.torn = true;
            return;
        }

        let correction = delta / distance * error * self.stiffness;

        let mass_sum = particles[self.p1].mass + particles[self.p2].mass;
        let p1_ratio = particles[self.p2].mass / mass_sum;
        let p2_ratio = particles[self.p1].mass / mass_sum;

        if !particles[self.p1].pinned {
            particles[self.p1].position += correction * p1_ratio;
        }
        if !particles[self.p2].pinned {
            particles[self.p2].position -= correction * p2_ratio;
        }
    }

    pub fn is_torn(&self) -> bool {
        self.torn
    }
}

/// Tear event for simulation
#[derive(Clone, Debug)]
pub struct TearEvent {
    pub constraint_id: usize,
    pub p1: usize,
    pub p2: usize,
    pub timestamp: f32,
}

impl TearEvent {
    pub fn new(constraint_id: usize, p1: usize, p2: usize, timestamp: f32) -> Self {
        Self {
            constraint_id,
            p1,
            p2,
            timestamp,
        }
    }
}

/// Advanced cloth mesh simulation
pub struct ClothMesh {
    pub particles: Vec<ClothParticle>,
    pub constraints: HashMap<usize, Constraint>,
    pub gravity: f32,
    pub damping: f32,
    pub constraint_iterations: usize,
    pub tear_events: Vec<TearEvent>,
    pub next_constraint_id: usize,
    pub total_time: f32,
}

impl ClothMesh {
    pub fn new() -> Self {
        Self {
            particles: Vec::new(),
            constraints: HashMap::new(),
            gravity: 9.81,
            damping: 0.99,
            constraint_iterations: 3,
            tear_events: Vec::new(),
            next_constraint_id: 0,
            total_time: 0.0,
        }
    }

    pub fn add_particle(&mut self, particle: ClothParticle) -> usize {
        let id = self.particles.len();
        self.particles.push(particle);
        id
    }

    pub fn get_particle(&self, id: usize) -> Option<&ClothParticle> {
        self.particles.get(id)
    }

    pub fn get_particle_mut(&mut self, id: usize) -> Option<&mut ClothParticle> {
        self.particles.get_mut(id)
    }

    pub fn create_constraint(&mut self, p1: usize, p2: usize, stiffness: f32) -> usize {
        if p1 >= self.particles.len() || p2 >= self.particles.len() {
            return usize::MAX;
        }

        let distance = self.particles[p1].get_distance_to(&self.particles[p2]);
        let id = self.next_constraint_id;
        self.next_constraint_id += 1;

        let mut constraint = Constraint::new(p1, p2, distance, stiffness);
        constraint.set_tear_threshold(2.5);

        self.particles[p1].constraints_count += 1;
        self.particles[p2].constraints_count += 1;

        self.constraints.insert(id, constraint);
        id
    }

    pub fn get_constraint(&self, id: usize) -> Option<&Constraint> {
        self.constraints.get(&id)
    }

    pub fn particle_count(&self) -> usize {
        self.particles.len()
    }

    pub fn constraint_count(&self) -> usize {
        self.constraints.len()
    }

    pub fn create_grid(
        &mut self,
        width: usize,
        height: usize,
        spacing: f32,
        stiffness: f32,
    ) -> Vec<usize> {
        let mut particle_ids = Vec::new();
        let mut grid = vec![vec![usize::MAX; width]; height];

        for y in 0..height {
            for x in 0..width {
                let position = Vec3::new(x as f32 * spacing, 0.0, y as f32 * spacing);
                let pinned = y == 0;
                let particle = ClothParticle::new(position, 1.0).with_pinned(pinned);
                let id = self.add_particle(particle);
                particle_ids.push(id);
                grid[y][x] = id;
            }
        }

        for y in 0..height {
            for x in 0..width {
                let p1 = grid[y][x];

                if x + 1 < width {
                    let p2 = grid[y][x + 1];
                    self.create_constraint(p1, p2, stiffness);
                }

                if y + 1 < height {
                    let p2 = grid[y + 1][x];
                    self.create_constraint(p1, p2, stiffness);
                }

                if x + 1 < width && y + 1 < height {
                    let p2 = grid[y + 1][x + 1];
                    self.create_constraint(p1, p2, stiffness * 0.8);
                }

                if x > 0 && y + 1 < height {
                    let p2 = grid[y + 1][x - 1];
                    self.create_constraint(p1, p2, stiffness * 0.8);
                }
            }
        }

        particle_ids
    }

    pub fn simulate_step(&mut self, dt: f32) {
        for particle in &mut self.particles {
            if !particle.pinned {
                particle.apply_force(Vec3::new(0.0, -self.gravity, 0.0), dt);
            }
        }

        for particle in &mut self.particles {
            particle.velocity *= self.damping;
        }

        for constraint in self.constraints.values_mut() {
            constraint.project(&mut self.particles);
        }

        for _ in 0..self.constraint_iterations - 1 {
            for constraint in self.constraints.values_mut() {
                constraint.project(&mut self.particles);
            }
        }

        // Check for tears
        for (constraint_id, constraint) in self.constraints.iter() {
            if constraint.is_torn() {
                let event = TearEvent::new(*constraint_id, constraint.p1, constraint.p2, self.total_time);
                self.tear_events.push(event);
            }
        }

        self.total_time += dt;
    }

    pub fn collide_with_sphere(&mut self, center: Vec3, radius: f32) {
        for particle in &mut self.particles {
            let delta = particle.position - center;
            let distance = delta.length();
            if distance < radius && distance > 0.001 {
                particle.position = center + delta.normalize() * radius;
            }
        }
    }

    pub fn collide_with_plane(&mut self, normal: Vec3, distance: f32) {
        let normal = normal.normalize();
        for particle in &mut self.particles {
            let dist_to_plane = normal.dot(particle.position) - distance;
            if dist_to_plane < 0.0 {
                particle.position -= normal * dist_to_plane;
            }
        }
    }

    pub fn get_torn_constraints(&self) -> Vec<usize> {
        self.constraints
            .iter()
            .filter_map(|(id, c)| if c.is_torn() { Some(*id) } else { None })
            .collect()
    }

    pub fn get_tear_count(&self) -> usize {
        self.tear_events.len()
    }

    pub fn get_average_particle_velocity(&self) -> f32 {
        if self.particles.is_empty() {
            return 0.0;
        }
        let sum: f32 = self.particles.iter().map(|p| p.velocity.length()).sum();
        sum / self.particles.len() as f32
    }
}

impl Default for ClothMesh {
    fn default() -> Self {
        Self::new()
    }
}

/// Cloth simulation system
pub struct ClothSimulation {
    pub meshes: HashMap<usize, ClothMesh>,
    pub next_mesh_id: usize,
}

impl ClothSimulation {
    pub fn new() -> Self {
        Self {
            meshes: HashMap::new(),
            next_mesh_id: 0,
        }
    }

    pub fn create_mesh(&mut self) -> usize {
        let id = self.next_mesh_id;
        self.next_mesh_id += 1;
        self.meshes.insert(id, ClothMesh::new());
        id
    }

    pub fn get_mesh(&self, id: usize) -> Option<&ClothMesh> {
        self.meshes.get(&id)
    }

    pub fn get_mesh_mut(&mut self, id: usize) -> Option<&mut ClothMesh> {
        self.meshes.get_mut(&id)
    }

    pub fn mesh_count(&self) -> usize {
        self.meshes.len()
    }

    pub fn simulate_all(&mut self, dt: f32) {
        for mesh in self.meshes.values_mut() {
            mesh.simulate_step(dt);
        }
    }
}

impl Default for ClothSimulation {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cloth_particle_creation() {
        let particle = ClothParticle::new(Vec3::new(1.0, 2.0, 3.0), 1.0);
        assert_eq!(particle.position, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(particle.mass, 1.0);
        assert!(!particle.pinned);
    }

    #[test]
    fn test_cloth_particle_with_pinned() {
        let particle = ClothParticle::new(Vec3::ZERO, 1.0).with_pinned(true);
        assert!(particle.pinned);
    }

    #[test]
    fn test_cloth_particle_set_velocity() {
        let mut particle = ClothParticle::new(Vec3::ZERO, 1.0);
        particle.set_velocity(Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(particle.velocity, Vec3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn test_cloth_particle_apply_force() {
        let mut particle = ClothParticle::new(Vec3::ZERO, 1.0);
        particle.apply_force(Vec3::new(10.0, 0.0, 0.0), 0.016);
        assert!(particle.position.x > 0.0);
    }

    #[test]
    fn test_cloth_particle_apply_force_pinned() {
        let mut particle = ClothParticle::new(Vec3::ZERO, 1.0).with_pinned(true);
        let orig = particle.position;
        particle.apply_force(Vec3::new(100.0, 100.0, 100.0), 0.016);
        assert_eq!(particle.position, orig);
    }

    #[test]
    fn test_cloth_particle_distance() {
        let p1 = ClothParticle::new(Vec3::ZERO, 1.0);
        let p2 = ClothParticle::new(Vec3::new(3.0, 4.0, 0.0), 1.0);
        let distance = p1.get_distance_to(&p2);
        assert!((distance - 5.0).abs() < 0.0001);
    }

    #[test]
    fn test_constraint_creation() {
        let constraint = Constraint::new(0, 1, 1.0, 0.95);
        assert_eq!(constraint.p1, 0);
        assert_eq!(constraint.p2, 1);
        assert_eq!(constraint.rest_distance, 1.0);
        assert!(!constraint.torn);
    }

    #[test]
    fn test_constraint_set_tear_threshold() {
        let mut constraint = Constraint::new(0, 1, 1.0, 0.95);
        constraint.set_tear_threshold(3.0);
        assert_eq!(constraint.tear_threshold, 3.0);
    }

    #[test]
    fn test_constraint_project() {
        let mut particles = vec![
            ClothParticle::new(Vec3::ZERO, 1.0),
            ClothParticle::new(Vec3::new(2.0, 0.0, 0.0), 1.0),
        ];
        let mut constraint = Constraint::new(0, 1, 1.0, 0.95);
        constraint.project(&mut particles);
        let distance = particles[0].get_distance_to(&particles[1]);
        assert!((distance - 1.0).abs() < 0.1);
    }

    #[test]
    fn test_constraint_tearing() {
        let mut particles = vec![
            ClothParticle::new(Vec3::ZERO, 1.0),
            ClothParticle::new(Vec3::new(3.0, 0.0, 0.0), 1.0),
        ];
        let mut constraint = Constraint::new(0, 1, 1.0, 0.95);
        constraint.set_tear_threshold(2.0);
        constraint.project(&mut particles);
        assert!(constraint.is_torn());
    }

    #[test]
    fn test_tear_event_creation() {
        let event = TearEvent::new(0, 1, 2, 0.5);
        assert_eq!(event.constraint_id, 0);
        assert_eq!(event.p1, 1);
        assert_eq!(event.p2, 2);
        assert_eq!(event.timestamp, 0.5);
    }

    #[test]
    fn test_cloth_mesh_creation() {
        let mesh = ClothMesh::new();
        assert_eq!(mesh.particle_count(), 0);
        assert_eq!(mesh.constraint_count(), 0);
    }

    #[test]
    fn test_cloth_mesh_add_particle() {
        let mut mesh = ClothMesh::new();
        let p1 = mesh.add_particle(ClothParticle::new(Vec3::ZERO, 1.0));
        let p2 = mesh.add_particle(ClothParticle::new(Vec3::ONE, 1.0));
        assert_eq!(mesh.particle_count(), 2);
        assert_ne!(p1, p2);
    }

    #[test]
    fn test_cloth_mesh_create_constraint() {
        let mut mesh = ClothMesh::new();
        mesh.add_particle(ClothParticle::new(Vec3::ZERO, 1.0));
        mesh.add_particle(ClothParticle::new(Vec3::ONE, 1.0));
        let c_id = mesh.create_constraint(0, 1, 0.95);
        assert_eq!(mesh.constraint_count(), 1);
        assert_ne!(c_id, usize::MAX);
    }

    #[test]
    fn test_cloth_mesh_create_constraint_invalid() {
        let mut mesh = ClothMesh::new();
        let c_id = mesh.create_constraint(0, 1, 0.95);
        assert_eq!(c_id, usize::MAX);
    }

    #[test]
    fn test_cloth_mesh_create_grid() {
        let mut mesh = ClothMesh::new();
        let particles = mesh.create_grid(5, 5, 0.1, 0.95);
        assert_eq!(particles.len(), 25);
        assert!(mesh.particle_count() > 0);
        assert!(mesh.constraint_count() > 0);
    }

    #[test]
    fn test_cloth_mesh_simulate_step() {
        let mut mesh = ClothMesh::new();
        mesh.add_particle(ClothParticle::new(Vec3::ZERO, 1.0));
        let p = mesh.add_particle(ClothParticle::new(Vec3::new(0.0, 1.0, 0.0), 1.0));
        mesh.create_constraint(0, p, 0.95);

        let pos_before = mesh.get_particle(p).unwrap().position;
        mesh.simulate_step(0.016);
        let pos_after = mesh.get_particle(p).unwrap().position;

        assert!(pos_after.y <= pos_before.y);
    }

    #[test]
    fn test_cloth_mesh_collide_sphere() {
        let mut mesh = ClothMesh::new();
        mesh.add_particle(ClothParticle::new(Vec3::new(0.0, 1.0, 0.0), 1.0));
        mesh.collide_with_sphere(Vec3::new(0.0, 0.5, 0.0), 0.1);
        let distance = (mesh.get_particle(0).unwrap().position - Vec3::new(0.0, 0.5, 0.0)).length();
        assert!(distance >= 0.1 - 0.001);
    }

    #[test]
    fn test_cloth_mesh_collide_plane() {
        let mut mesh = ClothMesh::new();
        mesh.add_particle(ClothParticle::new(Vec3::new(0.0, -1.0, 0.0), 1.0));
        mesh.collide_with_plane(Vec3::Y, 0.0);
        assert!(mesh.get_particle(0).unwrap().position.y >= -0.001);
    }

    #[test]
    fn test_cloth_mesh_average_velocity() {
        let mut mesh = ClothMesh::new();
        let p1 = mesh.add_particle(ClothParticle::new(Vec3::ZERO, 1.0));
        let p2 = mesh.add_particle(ClothParticle::new(Vec3::ONE, 1.0));

        mesh.particles[p1].velocity = Vec3::new(1.0, 0.0, 0.0);
        mesh.particles[p2].velocity = Vec3::new(0.0, 1.0, 0.0);

        let avg = mesh.get_average_particle_velocity();
        assert!(avg > 0.0);
    }

    #[test]
    fn test_cloth_simulation_creation() {
        let sim = ClothSimulation::new();
        assert_eq!(sim.mesh_count(), 0);
    }

    #[test]
    fn test_cloth_simulation_create_mesh() {
        let mut sim = ClothSimulation::new();
        let m1 = sim.create_mesh();
        let m2 = sim.create_mesh();
        assert_eq!(sim.mesh_count(), 2);
        assert_ne!(m1, m2);
    }

    #[test]
    fn test_cloth_simulation_get_mesh() {
        let mut sim = ClothSimulation::new();
        let id = sim.create_mesh();
        let mesh = sim.get_mesh(id).unwrap();
        assert_eq!(mesh.particle_count(), 0);
    }

    #[test]
    fn test_cloth_simulation_simulate_all() {
        let mut sim = ClothSimulation::new();
        let id = sim.create_mesh();
        {
            let mesh = sim.get_mesh_mut(id).unwrap();
            mesh.add_particle(ClothParticle::new(Vec3::ZERO, 1.0));
            mesh.add_particle(ClothParticle::new(Vec3::new(0.0, 1.0, 0.0), 1.0));
            mesh.create_constraint(0, 1, 0.95);
        }

        sim.simulate_all(0.016);
        assert!(sim.get_mesh(id).is_some());
    }

    #[test]
    fn test_cloth_mesh_default() {
        let mesh = ClothMesh::default();
        assert_eq!(mesh.particle_count(), 0);
    }

    #[test]
    fn test_cloth_simulation_default() {
        let sim = ClothSimulation::default();
        assert_eq!(sim.mesh_count(), 0);
    }

    #[test]
    fn test_cloth_mesh_torn_constraints() {
        let mut mesh = ClothMesh::new();
        mesh.add_particle(ClothParticle::new(Vec3::ZERO, 1.0));
        mesh.add_particle(ClothParticle::new(Vec3::new(3.0, 0.0, 0.0), 1.0));

        let cid = mesh.create_constraint(0, 1, 0.95);
        {
            let constraint = mesh.constraints.get_mut(&cid).unwrap();
            constraint.set_tear_threshold(2.0);
            constraint.project(&mut mesh.particles);
        }

        let torn = mesh.get_torn_constraints();
        assert!(torn.contains(&cid));
    }

    #[test]
    fn test_cloth_mesh_tear_count() {
        let mut mesh = ClothMesh::new();
        mesh.add_particle(ClothParticle::new(Vec3::ZERO, 1.0));
        mesh.add_particle(ClothParticle::new(Vec3::new(3.0, 0.0, 0.0), 1.0));

        let cid = mesh.create_constraint(0, 1, 0.95);
        {
            let constraint = mesh.constraints.get_mut(&cid).unwrap();
            constraint.set_tear_threshold(2.0);
            constraint.project(&mut mesh.particles);
        }

        mesh.simulate_step(0.016);
        assert!(mesh.get_tear_count() > 0);
    }
}
