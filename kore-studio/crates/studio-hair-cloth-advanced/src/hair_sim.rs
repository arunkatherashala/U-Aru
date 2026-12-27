use glam::Vec3;
use std::collections::HashMap;

/// Verlet integration point for hair strands
#[derive(Clone, Debug)]
pub struct Verlet {
    pub position: Vec3,
    pub prev_position: Vec3,
    pub mass: f32,
    pub pinned: bool,
}

impl Verlet {
    pub fn new(position: Vec3, mass: f32) -> Self {
        Self {
            position,
            prev_position: position,
            mass,
            pinned: false,
        }
    }

    pub fn with_pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    pub fn get_velocity(&self) -> Vec3 {
        self.position - self.prev_position
    }

    pub fn set_velocity(&mut self, velocity: Vec3) {
        self.prev_position = self.position - velocity;
    }

    pub fn apply_force(&mut self, force: Vec3, dt: f32) {
        if !self.pinned {
            let acceleration = force / self.mass;
            let velocity = self.get_velocity();
            let new_position = self.position + velocity + acceleration * (dt * dt);
            self.prev_position = self.position;
            self.position = new_position;
        }
    }

    pub fn dampen_velocity(&mut self, damping: f32) {
        let velocity = self.get_velocity();
        let dampened_velocity = velocity * damping;
        self.prev_position = self.position - dampened_velocity;
    }
}

/// Single hair strand
#[derive(Clone, Debug)]
pub struct HairStrand {
    pub id: usize,
    pub particles: Vec<Verlet>,
    pub constraints: Vec<StrainConstraint>,
    pub segments: usize,
}

/// Constraint between two particles
#[derive(Clone, Debug)]
pub struct StrainConstraint {
    pub p1: usize,
    pub p2: usize,
    pub rest_distance: f32,
    pub stiffness: f32,
}

impl StrainConstraint {
    pub fn new(p1: usize, p2: usize, distance: f32, stiffness: f32) -> Self {
        Self {
            p1,
            p2,
            rest_distance: distance,
            stiffness,
        }
    }

    pub fn project(&self, particles: &mut [Verlet]) {
        let delta = particles[self.p2].position - particles[self.p1].position;
        let distance = delta.length().max(0.001);
        let error = distance - self.rest_distance;
        let correction_direction = delta / distance;

        let mass_sum = particles[self.p1].mass + particles[self.p2].mass;
        let p1_ratio = particles[self.p2].mass / mass_sum;
        let p2_ratio = particles[self.p1].mass / mass_sum;

        let correction = correction_direction * error * self.stiffness;

        if !particles[self.p1].pinned {
            particles[self.p1].position += correction * p1_ratio;
        }
        if !particles[self.p2].pinned {
            particles[self.p2].position -= correction * p2_ratio;
        }
    }
}

impl HairStrand {
    pub fn new(id: usize, root_position: Vec3, segments: usize) -> Self {
        let mut particles = Vec::new();
        let segment_length = 0.05;

        for i in 0..=segments {
            let position = root_position + Vec3::new(0.0, -(i as f32) * segment_length, 0.0);
            let mut p = Verlet::new(position, 0.1);
            if i == 0 {
                p = p.with_pinned(true);
            }
            particles.push(p);
        }

        let mut constraints = Vec::new();
        for i in 0..segments {
            let constraint = StrainConstraint::new(i, i + 1, segment_length, 0.95);
            constraints.push(constraint);
        }

        Self {
            id,
            particles,
            constraints,
            segments,
        }
    }

    pub fn get_tip_position(&self) -> Vec3 {
        if let Some(last) = self.particles.last() {
            last.position
        } else {
            Vec3::ZERO
        }
    }

    pub fn get_root_position(&self) -> Vec3 {
        if let Some(first) = self.particles.first() {
            first.position
        } else {
            Vec3::ZERO
        }
    }

    pub fn apply_gravity(&mut self, gravity: f32, dt: f32) {
        for particle in &mut self.particles {
            if !particle.pinned {
                particle.apply_force(Vec3::new(0.0, -gravity, 0.0), dt);
            }
        }
    }

    pub fn project_constraints(&mut self, iterations: usize) {
        for _ in 0..iterations {
            for constraint in &self.constraints.clone() {
                constraint.project(&mut self.particles);
            }
        }
    }

    pub fn collide_with_sphere(&mut self, sphere_center: Vec3, sphere_radius: f32) {
        for particle in &mut self.particles {
            let delta = particle.position - sphere_center;
            let distance = delta.length();
            if distance < sphere_radius && distance > 0.001 {
                particle.position = sphere_center + delta.normalize() * sphere_radius;
            }
        }
    }

    pub fn collide_with_plane(&mut self, plane_normal: Vec3, plane_distance: f32) {
        let normal = plane_normal.normalize();
        for particle in &mut self.particles {
            let distance_to_plane = normal.dot(particle.position) - plane_distance;
            if distance_to_plane < 0.0 {
                particle.position -= normal * distance_to_plane;
            }
        }
    }

    pub fn get_length(&self) -> f32 {
        let mut length = 0.0;
        for i in 0..self.particles.len() - 1 {
            let delta = self.particles[i + 1].position - self.particles[i].position;
            length += delta.length();
        }
        length
    }
}

/// Complete hair system with multiple strands
pub struct HairSystem {
    pub strands: HashMap<usize, HairStrand>,
    pub gravity: f32,
    pub damping: f32,
    pub constraint_iterations: usize,
    pub next_strand_id: usize,
}

impl HairSystem {
    pub fn new() -> Self {
        Self {
            strands: HashMap::new(),
            gravity: 9.81,
            damping: 0.99,
            constraint_iterations: 3,
            next_strand_id: 0,
        }
    }

    pub fn add_strand(&mut self, root_position: Vec3, segments: usize) -> usize {
        let id = self.next_strand_id;
        self.next_strand_id += 1;
        let strand = HairStrand::new(id, root_position, segments);
        self.strands.insert(id, strand);
        id
    }

    pub fn remove_strand(&mut self, id: usize) -> bool {
        self.strands.remove(&id).is_some()
    }

    pub fn get_strand(&self, id: usize) -> Option<&HairStrand> {
        self.strands.get(&id)
    }

    pub fn get_strand_mut(&mut self, id: usize) -> Option<&mut HairStrand> {
        self.strands.get_mut(&id)
    }

    pub fn strand_count(&self) -> usize {
        self.strands.len()
    }

    pub fn simulate_step(&mut self, dt: f32) {
        for strand in self.strands.values_mut() {
            strand.apply_gravity(self.gravity, dt);
        }

        for strand in self.strands.values_mut() {
            for particle in &mut strand.particles {
                particle.dampen_velocity(self.damping);
            }
        }

        for strand in self.strands.values_mut() {
            strand.project_constraints(self.constraint_iterations);
        }
    }

    pub fn collide_all_with_sphere(&mut self, center: Vec3, radius: f32) {
        for strand in self.strands.values_mut() {
            strand.collide_with_sphere(center, radius);
        }
    }

    pub fn collide_all_with_plane(&mut self, normal: Vec3, distance: f32) {
        for strand in self.strands.values_mut() {
            strand.collide_with_plane(normal, distance);
        }
    }

    pub fn get_average_length(&self) -> f32 {
        if self.strands.is_empty() {
            return 0.0;
        }
        let total_length: f32 = self.strands.values().map(|s| s.get_length()).sum();
        total_length / self.strands.len() as f32
    }
}

impl Default for HairSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_verlet_creation() {
        let pos = Vec3::new(1.0, 2.0, 3.0);
        let v = Verlet::new(pos, 0.1);
        assert_eq!(v.position, pos);
        assert_eq!(v.prev_position, pos);
        assert_eq!(v.mass, 0.1);
        assert!(!v.pinned);
    }

    #[test]
    fn test_verlet_with_pinned() {
        let v = Verlet::new(Vec3::ZERO, 0.1).with_pinned(true);
        assert!(v.pinned);
    }

    #[test]
    fn test_verlet_velocity() {
        let mut v = Verlet::new(Vec3::new(0.0, 0.0, 0.0), 0.1);
        v.prev_position = Vec3::new(1.0, 0.0, 0.0);
        let vel = v.get_velocity();
        assert_eq!(vel, Vec3::new(-1.0, 0.0, 0.0));
    }

    #[test]
    fn test_verlet_set_velocity() {
        let mut v = Verlet::new(Vec3::new(1.0, 0.0, 0.0), 0.1);
        v.set_velocity(Vec3::new(2.0, 0.0, 0.0));
        let vel = v.get_velocity();
        assert!((vel.x - 2.0).abs() < 0.0001);
    }

    #[test]
    fn test_verlet_apply_force() {
        let mut v = Verlet::new(Vec3::ZERO, 1.0);
        v.apply_force(Vec3::new(10.0, 0.0, 0.0), 0.01);
        assert!(v.position.x > 0.0);
    }

    #[test]
    fn test_verlet_pinned_no_move() {
        let mut v = Verlet::new(Vec3::ZERO, 1.0).with_pinned(true);
        let orig = v.position;
        v.apply_force(Vec3::new(100.0, 100.0, 100.0), 0.1);
        assert_eq!(v.position, orig);
    }

    #[test]
    fn test_verlet_dampen_velocity() {
        let mut v = Verlet::new(Vec3::new(1.0, 0.0, 0.0), 0.1);
        v.prev_position = Vec3::new(0.0, 0.0, 0.0);
        v.dampen_velocity(0.5);
        let vel = v.get_velocity();
        assert!((vel.x - 0.5).abs() < 0.0001);
    }

    #[test]
    fn test_strain_constraint_creation() {
        let c = StrainConstraint::new(0, 1, 1.0, 0.95);
        assert_eq!(c.p1, 0);
        assert_eq!(c.p2, 1);
        assert_eq!(c.rest_distance, 1.0);
        assert_eq!(c.stiffness, 0.95);
    }

    #[test]
    fn test_strain_constraint_project() {
        let mut particles = vec![
            Verlet::new(Vec3::ZERO, 1.0),
            Verlet::new(Vec3::new(2.0, 0.0, 0.0), 1.0),
        ];
        let constraint = StrainConstraint::new(0, 1, 1.0, 0.95);
        constraint.project(&mut particles);
        let distance = (particles[1].position - particles[0].position).length();
        assert!((distance - 1.0).abs() < 0.1);
    }

    #[test]
    fn test_hair_strand_creation() {
        let strand = HairStrand::new(0, Vec3::new(0.0, 1.0, 0.0), 10);
        assert_eq!(strand.id, 0);
        assert_eq!(strand.particles.len(), 11);
        assert_eq!(strand.constraints.len(), 10);
        assert!(strand.particles[0].pinned);
        assert!(!strand.particles[1].pinned);
    }

    #[test]
    fn test_hair_strand_root_position() {
        let root = Vec3::new(1.0, 2.0, 3.0);
        let strand = HairStrand::new(0, root, 5);
        assert_eq!(strand.get_root_position(), root);
    }

    #[test]
    fn test_hair_strand_tip_position() {
        let root = Vec3::new(0.0, 1.0, 0.0);
        let strand = HairStrand::new(0, root, 5);
        let tip = strand.get_tip_position();
        assert!(tip.y < root.y);
    }

    #[test]
    fn test_hair_strand_length() {
        let strand = HairStrand::new(0, Vec3::ZERO, 10);
        let length = strand.get_length();
        assert!(length > 0.0);
        assert!((length - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_hair_strand_apply_gravity() {
        let mut strand = HairStrand::new(0, Vec3::ZERO, 5);
        let tip_before = strand.get_tip_position();
        strand.apply_gravity(9.81, 0.016);
        let tip_after = strand.get_tip_position();
        assert!(tip_after.y <= tip_before.y);
    }

    #[test]
    fn test_hair_strand_project_constraints() {
        let mut strand = HairStrand::new(0, Vec3::ZERO, 5);
        strand.particles[1].position = Vec3::new(0.0, -0.2, 0.0);
        strand.project_constraints(5);
        let dist = (strand.particles[1].position - strand.particles[0].position).length();
        assert!((dist - 0.05).abs() < 0.01);
    }

    #[test]
    fn test_hair_strand_collide_sphere() {
        let mut strand = HairStrand::new(0, Vec3::new(0.0, 1.0, 0.0), 10);
        strand.collide_with_sphere(Vec3::new(0.0, 0.5, 0.0), 0.1);
        for particle in &strand.particles {
            let distance = (particle.position - Vec3::new(0.0, 0.5, 0.0)).length();
            assert!(distance >= 0.1 - 0.001);
        }
    }

    #[test]
    fn test_hair_strand_collide_plane() {
        let mut strand = HairStrand::new(0, Vec3::new(0.0, 1.0, 0.0), 10);
        strand.collide_with_plane(Vec3::Y, 0.0);
        for particle in &strand.particles {
            assert!(particle.position.y >= -0.001);
        }
    }

    #[test]
    fn test_hair_system_creation() {
        let system = HairSystem::new();
        assert_eq!(system.strand_count(), 0);
        assert_eq!(system.gravity, 9.81);
        assert_eq!(system.damping, 0.99);
    }

    #[test]
    fn test_hair_system_add_strand() {
        let mut system = HairSystem::new();
        let id1 = system.add_strand(Vec3::ZERO, 10);
        let id2 = system.add_strand(Vec3::ONE, 10);
        assert_eq!(system.strand_count(), 2);
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_hair_system_remove_strand() {
        let mut system = HairSystem::new();
        let id = system.add_strand(Vec3::ZERO, 10);
        assert!(system.remove_strand(id));
        assert_eq!(system.strand_count(), 0);
        assert!(!system.remove_strand(id));
    }

    #[test]
    fn test_hair_system_get_strand() {
        let mut system = HairSystem::new();
        let id = system.add_strand(Vec3::ZERO, 5);
        let strand = system.get_strand(id).unwrap();
        assert_eq!(strand.id, id);
    }

    #[test]
    fn test_hair_system_get_strand_mut() {
        let mut system = HairSystem::new();
        let id = system.add_strand(Vec3::ZERO, 5);
        let strand = system.get_strand_mut(id).unwrap();
        strand.particles[1].position = Vec3::new(1.0, 0.0, 0.0);
        let strand = system.get_strand(id).unwrap();
        assert_eq!(strand.particles[1].position.x, 1.0);
    }

    #[test]
    fn test_hair_system_simulate_step() {
        let mut system = HairSystem::new();
        system.add_strand(Vec3::ZERO, 5);
        let tip_before = system.get_strand(0).unwrap().get_tip_position();
        system.simulate_step(0.016);
        let tip_after = system.get_strand(0).unwrap().get_tip_position();
        assert!(tip_after.y <= tip_before.y);
    }

    #[test]
    fn test_hair_system_collide_sphere() {
        let mut system = HairSystem::new();
        system.add_strand(Vec3::new(0.0, 1.0, 0.0), 10);
        system.collide_all_with_sphere(Vec3::new(0.0, 0.5, 0.0), 0.1);
        for particle in &system.get_strand(0).unwrap().particles {
            let distance = (particle.position - Vec3::new(0.0, 0.5, 0.0)).length();
            assert!(distance >= 0.1 - 0.001);
        }
    }

    #[test]
    fn test_hair_system_collide_plane() {
        let mut system = HairSystem::new();
        system.add_strand(Vec3::new(0.0, 1.0, 0.0), 10);
        system.collide_all_with_plane(Vec3::Y, 0.0);
        for particle in &system.get_strand(0).unwrap().particles {
            assert!(particle.position.y >= -0.001);
        }
    }

    #[test]
    fn test_hair_system_average_length() {
        let mut system = HairSystem::new();
        system.add_strand(Vec3::ZERO, 10);
        system.add_strand(Vec3::ONE, 10);
        let avg = system.get_average_length();
        assert!(avg > 0.0);
    }

    #[test]
    fn test_hair_system_default() {
        let system = HairSystem::default();
        assert_eq!(system.strand_count(), 0);
    }
}
