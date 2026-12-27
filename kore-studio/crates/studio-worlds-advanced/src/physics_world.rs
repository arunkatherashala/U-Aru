use glam::{Vec3, Quat, Mat4};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct RigidBodyId(pub u64);

impl RigidBodyId {
    pub fn new(id: u64) -> Self {
        Self(id)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RigidBody {
    pub id: RigidBodyId,
    pub position: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
    pub angular_velocity: Vec3,
    pub mass: f32,
    pub inverse_mass: f32,
    pub restitution: f32,
    pub friction: f32,
    pub is_kinematic: bool,
}

impl RigidBody {
    pub fn new(id: RigidBodyId, position: Vec3, mass: f32) -> Self {
        let inverse_mass = if mass > 0.0 { 1.0 / mass } else { 0.0 };
        Self {
            id,
            position,
            rotation: Quat::IDENTITY,
            velocity: Vec3::ZERO,
            angular_velocity: Vec3::ZERO,
            mass,
            inverse_mass,
            restitution: 0.5,
            friction: 0.3,
            is_kinematic: false,
        }
    }

    pub fn kinematic(id: RigidBodyId, position: Vec3) -> Self {
        Self {
            id,
            position,
            rotation: Quat::IDENTITY,
            velocity: Vec3::ZERO,
            angular_velocity: Vec3::ZERO,
            mass: 0.0,
            inverse_mass: 0.0,
            restitution: 0.0,
            friction: 0.0,
            is_kinematic: true,
        }
    }

    pub fn with_restitution(mut self, r: f32) -> Self {
        self.restitution = r.clamp(0.0, 1.0);
        self
    }

    pub fn with_friction(mut self, f: f32) -> Self {
        self.friction = f.clamp(0.0, 1.0);
        self
    }

    pub fn apply_force(&mut self, force: Vec3) {
        if !self.is_kinematic {
            self.velocity += force * self.inverse_mass;
        }
    }

    pub fn apply_impulse(&mut self, impulse: Vec3) {
        if !self.is_kinematic {
            self.velocity += impulse * self.inverse_mass;
        }
    }

    pub fn apply_torque(&mut self, torque: Vec3) {
        if !self.is_kinematic {
            self.angular_velocity += torque * self.inverse_mass;
        }
    }

    pub fn get_world_transform(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.rotation, self.position)
    }

    pub fn is_dynamic(&self) -> bool {
        !self.is_kinematic && self.mass > 0.0
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Constraint {
    pub body_a: RigidBodyId,
    pub body_b: RigidBodyId,
    pub constraint_type: ConstraintType,
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ConstraintType {
    Distance {
        max_distance: f32,
        min_distance: f32,
    },
    HingeJoint {
        axis: Vec3,
        min_angle: f32,
        max_angle: f32,
    },
    BallSocket {
        offset_a: Vec3,
        offset_b: Vec3,
    },
    FixedJoint {
        offset_a: Vec3,
        offset_b: Vec3,
    },
}

impl Constraint {
    pub fn distance_constraint(body_a: RigidBodyId, body_b: RigidBodyId, max_distance: f32, min_distance: f32) -> Self {
        Self {
            body_a,
            body_b,
            constraint_type: ConstraintType::Distance {
                max_distance: max_distance.max(min_distance),
                min_distance,
            },
            enabled: true,
        }
    }

    pub fn hinge_joint(body_a: RigidBodyId, body_b: RigidBodyId, axis: Vec3, min_angle: f32, max_angle: f32) -> Self {
        Self {
            body_a,
            body_b,
            constraint_type: ConstraintType::HingeJoint {
                axis: axis.normalize(),
                min_angle: min_angle.min(max_angle),
                max_angle: max_angle.max(min_angle),
            },
            enabled: true,
        }
    }

    pub fn ball_socket(body_a: RigidBodyId, body_b: RigidBodyId, offset_a: Vec3, offset_b: Vec3) -> Self {
        Self {
            body_a,
            body_b,
            constraint_type: ConstraintType::BallSocket { offset_a, offset_b },
            enabled: true,
        }
    }

    pub fn fixed_joint(body_a: RigidBodyId, body_b: RigidBodyId, offset_a: Vec3, offset_b: Vec3) -> Self {
        Self {
            body_a,
            body_b,
            constraint_type: ConstraintType::FixedJoint { offset_a, offset_b },
            enabled: true,
        }
    }

    pub fn enable(&mut self) {
        self.enabled = true;
    }

    pub fn disable(&mut self) {
        self.enabled = false;
    }
}

pub struct PhysicsWorld {
    bodies: HashMap<RigidBodyId, RigidBody>,
    constraints: Vec<Constraint>,
    gravity: Vec3,
    time_step: f32,
    iterations: u32,
    next_body_id: u64,
}

impl PhysicsWorld {
    pub fn new() -> Self {
        Self {
            bodies: HashMap::new(),
            constraints: Vec::new(),
            gravity: Vec3::new(0.0, -9.81, 0.0),
            time_step: 1.0 / 60.0,
            iterations: 10,
            next_body_id: 0,
        }
    }

    pub fn with_gravity(mut self, gravity: Vec3) -> Self {
        self.gravity = gravity;
        self
    }

    pub fn with_iterations(mut self, iterations: u32) -> Self {
        self.iterations = iterations.max(1);
        self
    }

    pub fn with_time_step(mut self, time_step: f32) -> Self {
        self.time_step = time_step.max(0.0001);
        self
    }

    pub fn create_rigid_body(&mut self, position: Vec3, mass: f32) -> RigidBodyId {
        let id = RigidBodyId::new(self.next_body_id);
        self.next_body_id += 1;
        let body = RigidBody::new(id, position, mass);
        self.bodies.insert(id, body);
        id
    }

    pub fn create_kinematic_body(&mut self, position: Vec3) -> RigidBodyId {
        let id = RigidBodyId::new(self.next_body_id);
        self.next_body_id += 1;
        let body = RigidBody::kinematic(id, position);
        self.bodies.insert(id, body);
        id
    }

    pub fn get_body(&self, id: RigidBodyId) -> Option<&RigidBody> {
        self.bodies.get(&id)
    }

    pub fn get_body_mut(&mut self, id: RigidBodyId) -> Option<&mut RigidBody> {
        self.bodies.get_mut(&id)
    }

    pub fn add_constraint(&mut self, constraint: Constraint) {
        self.constraints.push(constraint);
    }

    pub fn remove_body(&mut self, id: RigidBodyId) -> Option<RigidBody> {
        self.bodies.remove(&id)
    }

    pub fn step(&mut self, delta_time: f32) {
        let steps = ((delta_time / self.time_step).ceil() as u32).max(1);
        let substep = delta_time / steps as f32;
        for _ in 0..steps {
            self.substep(substep);
        }
    }

    fn substep(&mut self, dt: f32) {
        for body in self.bodies.values_mut() {
            if !body.is_kinematic {
                body.apply_force(self.gravity * body.mass);
            }
        }

        for _ in 0..self.iterations {
            for constraint in self.constraints.iter() {
                if !constraint.enabled {
                    continue;
                }
                let body_a = match self.bodies.get(&constraint.body_a) {
                    Some(b) => b.clone(),
                    None => continue,
                };
                let body_b = match self.bodies.get(&constraint.body_b) {
                    Some(b) => b.clone(),
                    None => continue,
                };

                match &constraint.constraint_type {
                    ConstraintType::Distance {
                        max_distance,
                        min_distance,
                    } => {
                        let delta = body_b.position - body_a.position;
                        let distance = delta.length();
                        if distance > *max_distance || distance < *min_distance {
                            let target_distance = distance.clamp(*min_distance, *max_distance);
                            let direction = if distance > 0.0 {
                                delta / distance
                            } else {
                                Vec3::Y
                            };
                            let correction = (target_distance - distance) * 0.1;
                            if body_a.is_dynamic() {
                                if let Some(a) = self.bodies.get_mut(&constraint.body_a) {
                                    a.position -= direction * correction * 0.5;
                                }
                            }
                            if body_b.is_dynamic() {
                                if let Some(b) = self.bodies.get_mut(&constraint.body_b) {
                                    b.position += direction * correction * 0.5;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        for body in self.bodies.values_mut() {
            if !body.is_kinematic {
                body.position += body.velocity * dt;
                body.rotation = (body.rotation
                    + Quat::from_vec4(body.angular_velocity.extend(0.0)) * body.rotation * 0.5 * dt)
                    .normalize();
                body.velocity *= 0.99;
                body.angular_velocity *= 0.99;
            }
        }
    }

    pub fn body_count(&self) -> usize {
        self.bodies.len()
    }

    pub fn constraint_count(&self) -> usize {
        self.constraints.len()
    }

    pub fn all_bodies(&self) -> Vec<RigidBody> {
        self.bodies.values().cloned().collect()
    }
}

impl Default for PhysicsWorld {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rigid_body_id() {
        let id1 = RigidBodyId::new(0);
        let id2 = RigidBodyId::new(1);
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_rigid_body_new() {
        let id = RigidBodyId::new(0);
        let body = RigidBody::new(id, Vec3::new(1.0, 2.0, 3.0), 10.0);
        assert_eq!(body.mass, 10.0);
    }

    #[test]
    fn test_rigid_body_kinematic() {
        let id = RigidBodyId::new(0);
        let body = RigidBody::kinematic(id, Vec3::ZERO);
        assert!(body.is_kinematic);
    }

    #[test]
    fn test_rigid_body_properties() {
        let id = RigidBodyId::new(0);
        let body = RigidBody::new(id, Vec3::ZERO, 10.0).with_restitution(0.8).with_friction(0.5);
        assert_eq!(body.restitution, 0.8);
        assert_eq!(body.friction, 0.5);
    }

    #[test]
    fn test_rigid_body_apply_force() {
        let id = RigidBodyId::new(0);
        let mut body = RigidBody::new(id, Vec3::ZERO, 10.0);
        let init = body.velocity;
        body.apply_force(Vec3::new(10.0, 0.0, 0.0));
        assert_ne!(body.velocity, init);
    }

    #[test]
    fn test_rigid_body_apply_impulse() {
        let id = RigidBodyId::new(0);
        let mut body = RigidBody::new(id, Vec3::ZERO, 10.0);
        body.apply_impulse(Vec3::new(10.0, 0.0, 0.0));
        assert!((body.velocity.x - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_rigid_body_apply_torque() {
        let id = RigidBodyId::new(0);
        let mut body = RigidBody::new(id, Vec3::ZERO, 10.0);
        let init = body.angular_velocity;
        body.apply_torque(Vec3::new(1.0, 0.0, 0.0));
        assert_ne!(body.angular_velocity, init);
    }

    #[test]
    fn test_rigid_body_is_dynamic() {
        let id1 = RigidBodyId::new(0);
        let dynamic = RigidBody::new(id1, Vec3::ZERO, 10.0);
        let id2 = RigidBodyId::new(1);
        let kinematic = RigidBody::kinematic(id2, Vec3::ZERO);
        assert!(dynamic.is_dynamic());
        assert!(!kinematic.is_dynamic());
    }

    #[test]
    fn test_constraint_distance() {
        let id1 = RigidBodyId::new(0);
        let id2 = RigidBodyId::new(1);
        let constraint = Constraint::distance_constraint(id1, id2, 10.0, 5.0);
        assert!(constraint.enabled);
    }

    #[test]
    fn test_constraint_hinge() {
        let id1 = RigidBodyId::new(0);
        let id2 = RigidBodyId::new(1);
        let constraint = Constraint::hinge_joint(id1, id2, Vec3::Y, -1.57, 1.57);
        assert!(constraint.enabled);
    }

    #[test]
    fn test_constraint_ball_socket() {
        let id1 = RigidBodyId::new(0);
        let id2 = RigidBodyId::new(1);
        let constraint = Constraint::ball_socket(id1, id2, Vec3::ZERO, Vec3::ONE);
        assert!(constraint.enabled);
    }

    #[test]
    fn test_constraint_enable_disable() {
        let id1 = RigidBodyId::new(0);
        let id2 = RigidBodyId::new(1);
        let mut constraint = Constraint::distance_constraint(id1, id2, 10.0, 5.0);
        assert!(constraint.enabled);
        constraint.disable();
        assert!(!constraint.enabled);
        constraint.enable();
        assert!(constraint.enabled);
    }

    #[test]
    fn test_physics_world_new() {
        let world = PhysicsWorld::new();
        assert_eq!(world.body_count(), 0);
    }

    #[test]
    fn test_physics_world_create_body() {
        let mut world = PhysicsWorld::new();
        let id = world.create_rigid_body(Vec3::ZERO, 10.0);
        assert_eq!(world.body_count(), 1);
        assert!(world.get_body(id).is_some());
    }

    #[test]
    fn test_physics_world_create_kinematic() {
        let mut world = PhysicsWorld::new();
        let id = world.create_kinematic_body(Vec3::ZERO);
        let body = world.get_body(id).unwrap();
        assert!(body.is_kinematic);
    }

    #[test]
    fn test_physics_world_remove_body() {
        let mut world = PhysicsWorld::new();
        let id = world.create_rigid_body(Vec3::ZERO, 10.0);
        let removed = world.remove_body(id);
        assert!(removed.is_some());
        assert_eq!(world.body_count(), 0);
    }

    #[test]
    fn test_physics_world_add_constraint() {
        let mut world = PhysicsWorld::new();
        let id1 = world.create_rigid_body(Vec3::ZERO, 10.0);
        let id2 = world.create_rigid_body(Vec3::ONE, 10.0);
        let constraint = Constraint::distance_constraint(id1, id2, 10.0, 5.0);
        world.add_constraint(constraint);
        assert_eq!(world.constraint_count(), 1);
    }

    #[test]
    fn test_physics_world_step_deterministic() {
        let mut world1 = PhysicsWorld::new();
        let mut world2 = PhysicsWorld::new();
        let id1 = world1.create_rigid_body(Vec3::ZERO, 10.0);
        let id2 = world2.create_rigid_body(Vec3::ZERO, 10.0);
        for _ in 0..10 {
            world1.step(0.016);
            world2.step(0.016);
        }
        let pos1 = world1.get_body(id1).unwrap().position;
        let pos2 = world2.get_body(id2).unwrap().position;
        assert!((pos1 - pos2).length() < 0.0001);
    }

    #[test]
    fn test_physics_world_gravity() {
        let world = PhysicsWorld::new().with_gravity(Vec3::new(0.0, -20.0, 0.0));
        assert_eq!(world.gravity.y, -20.0);
    }

    #[test]
    fn test_physics_world_all_bodies() {
        let mut world = PhysicsWorld::new();
        world.create_rigid_body(Vec3::ZERO, 10.0);
        world.create_rigid_body(Vec3::ONE, 5.0);
        let bodies = world.all_bodies();
        assert_eq!(bodies.len(), 2);
    }

    #[test]
    fn test_deterministic_physics() {
        let mut world = PhysicsWorld::new();
        let id = world.create_rigid_body(Vec3::ZERO, 1.0);
        if let Some(body) = world.get_body_mut(id) {
            body.velocity = Vec3::new(1.0, 0.0, 0.0);
        }
        let pos_before = world.get_body(id).unwrap().position;
        world.step(0.1);
        let pos_after = world.get_body(id).unwrap().position;
        assert!(pos_after.x > pos_before.x);
    }

    #[test]
    fn test_constraint_distance_enforcement() {
        let mut world = PhysicsWorld::new();
        let id1 = world.create_rigid_body(Vec3::ZERO, 10.0);
        let id2 = world.create_rigid_body(Vec3::new(100.0, 0.0, 0.0), 10.0);
        let constraint = Constraint::distance_constraint(id1, id2, 10.0, 5.0);
        world.add_constraint(constraint);
        for _ in 0..100 {
            world.step(0.016);
        }
        let body1 = world.get_body(id1).unwrap();
        let body2 = world.get_body(id2).unwrap();
        let distance = (body2.position - body1.position).length();
        assert!(distance <= 10.1);
    }

    #[test]
    fn test_physics_world_time_step() {
        let world = PhysicsWorld::new().with_time_step(0.01).with_iterations(20);
        assert!((world.time_step - 0.01).abs() < 0.0001);
    }
}
