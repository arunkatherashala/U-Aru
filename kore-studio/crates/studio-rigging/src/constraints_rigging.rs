//! Rigging constraints system

use glam::{Quat, Vec3};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ConstraintType { Parent, Aim, PoleVector, Blend }

#[derive(Clone, Debug)]
pub struct Constraint {
    pub id: u32,
    pub name: String,
    pub constraint_type: ConstraintType,
    pub bone_id: u32,
    pub enabled: bool,
    pub influence: f32,
}

#[derive(Clone, Debug)]
pub struct ParentConstraint {
    pub constraint: Constraint,
    pub target_bone_id: u32,
    pub translate_x: bool, pub translate_y: bool, pub translate_z: bool,
    pub rotate_x: bool, pub rotate_y: bool, pub rotate_z: bool,
    pub scale_x: bool, pub scale_y: bool, pub scale_z: bool,
}

#[derive(Clone, Debug)]
pub struct AimConstraint {
    pub constraint: Constraint,
    pub target_position: Vec3,
    pub aim_vector: Vec3,
    pub up_vector: Vec3,
    pub maintain_offset: bool,
}

#[derive(Clone, Debug)]
pub struct PoleVectorConstraint {
    pub constraint: Constraint,
    pub pole_target_position: Vec3,
    pub chain_start_id: u32,
    pub chain_end_id: u32,
    pub offset_angle: f32,
}

#[derive(Clone, Debug)]
pub struct BlendConstraint {
    pub constraint: Constraint,
    pub target_bones: Vec<u32>,
    pub blend_weights: Vec<f32>,
}

pub struct ConstraintRig {
    parent_constraints: HashMap<u32, ParentConstraint>,
    aim_constraints: HashMap<u32, AimConstraint>,
    pole_vector_constraints: HashMap<u32, PoleVectorConstraint>,
    blend_constraints: HashMap<u32, BlendConstraint>,
    all_constraints: HashMap<u32, Constraint>,
    next_constraint_id: u32,
}

impl ConstraintRig {
    pub fn new() -> Self {
        ConstraintRig {
            parent_constraints: HashMap::new(),
            aim_constraints: HashMap::new(),
            pole_vector_constraints: HashMap::new(),
            blend_constraints: HashMap::new(),
            all_constraints: HashMap::new(),
            next_constraint_id: 0,
        }
    }

    pub fn create_parent_constraint(&mut self, name: String, bone: u32, target: u32) -> u32 {
        let id = self.next_constraint_id; self.next_constraint_id += 1;
        let c = Constraint { id, name: name.clone(), constraint_type: ConstraintType::Parent, bone_id: bone, enabled: true, influence: 1.0 };
        self.all_constraints.insert(id, c.clone());
        self.parent_constraints.insert(id, ParentConstraint {
            constraint: c,
            target_bone_id: target,
            translate_x: true, translate_y: true, translate_z: true,
            rotate_x: true, rotate_y: true, rotate_z: true,
            scale_x: true, scale_y: true, scale_z: true,
        });
        id
    }

    pub fn create_aim_constraint(&mut self, name: String, bone: u32, target: Vec3) -> u32 {
        let id = self.next_constraint_id; self.next_constraint_id += 1;
        let c = Constraint { id, name, constraint_type: ConstraintType::Aim, bone_id: bone, enabled: true, influence: 1.0 };
        self.all_constraints.insert(id, c.clone());
        self.aim_constraints.insert(id, AimConstraint { constraint: c, target_position: target, aim_vector: Vec3::Z, up_vector: Vec3::Y, maintain_offset: false });
        id
    }

    pub fn create_pole_vector_constraint(&mut self, name: String, bone: u32, pole: Vec3, start: u32, end: u32) -> u32 {
        let id = self.next_constraint_id; self.next_constraint_id += 1;
        let c = Constraint { id, name, constraint_type: ConstraintType::PoleVector, bone_id: bone, enabled: true, influence: 1.0 };
        self.all_constraints.insert(id, c.clone());
        self.pole_vector_constraints.insert(id, PoleVectorConstraint { constraint: c, pole_target_position: pole, chain_start_id: start, chain_end_id: end, offset_angle: 0.0 });
        id
    }

    pub fn create_blend_constraint(&mut self, name: String, bone: u32, targets: Vec<u32>, weights: Vec<f32>) -> Result<u32, String> {
        if targets.len() != weights.len() { return Err("Mismatch".to_string()); }
        let id = self.next_constraint_id; self.next_constraint_id += 1;
        let c = Constraint { id, name, constraint_type: ConstraintType::Blend, bone_id: bone, enabled: true, influence: 1.0 };
        self.all_constraints.insert(id, c.clone());
        self.blend_constraints.insert(id, BlendConstraint { constraint: c, target_bones: targets, blend_weights: weights });
        Ok(id)
    }

    pub fn set_constraint_influence(&mut self, id: u32, inf: f32) -> Result<(), String> {
        if let Some(c) = self.all_constraints.get_mut(&id) { c.influence = inf.clamp(0.0, 1.0); Ok(()) } else { Err("Not found".to_string()) }
    }

    pub fn set_constraint_enabled(&mut self, id: u32, enabled: bool) -> Result<(), String> {
        if let Some(c) = self.all_constraints.get_mut(&id) { c.enabled = enabled; Ok(()) } else { Err("Not found".to_string()) }
    }

    pub fn set_parent_constraint_axes(&mut self, id: u32, trans: (bool, bool, bool), rot: (bool, bool, bool)) -> Result<(), String> {
        if let Some(pc) = self.parent_constraints.get_mut(&id) {
            pc.translate_x = trans.0; pc.translate_y = trans.1; pc.translate_z = trans.2;
            pc.rotate_x = rot.0; pc.rotate_y = rot.1; pc.rotate_z = rot.2;
            Ok(())
        } else { Err("Not found".to_string()) }
    }

    pub fn set_aim_constraint_target(&mut self, id: u32, target: Vec3) -> Result<(), String> {
        if let Some(ac) = self.aim_constraints.get_mut(&id) { ac.target_position = target; Ok(()) } else { Err("Not found".to_string()) }
    }

    pub fn set_pole_vector_target(&mut self, id: u32, target: Vec3) -> Result<(), String> {
        if let Some(pc) = self.pole_vector_constraints.get_mut(&id) { pc.pole_target_position = target; Ok(()) } else { Err("Not found".to_string()) }
    }

    pub fn set_blend_weights(&mut self, id: u32, weights: Vec<f32>) -> Result<(), String> {
        if let Some(bc) = self.blend_constraints.get_mut(&id) {
            if weights.len() != bc.blend_weights.len() { return Err("Mismatch".to_string()); }
            let total: f32 = weights.iter().sum();
            if total > 0.0 { bc.blend_weights = weights.iter().map(|w| w / total).collect(); }
            Ok(())
        } else { Err("Not found".to_string()) }
    }

    pub fn evaluate_parent_constraint(&self, id: u32, current: Vec3, target: Vec3) -> Result<Vec3, String> {
        if let Some(c) = self.all_constraints.get(&id) {
            if !c.enabled { return Ok(current); }
            Ok(current.lerp(target, c.influence))
        } else { Err("Not found".to_string()) }
    }

    pub fn evaluate_blend_constraint(&self, id: u32, positions: &[Vec3]) -> Result<Vec3, String> {
        if let Some(bc) = self.blend_constraints.get(&id) {
            if !bc.constraint.enabled { return Ok(Vec3::ZERO); }
            if positions.len() != bc.blend_weights.len() { return Err("Mismatch".to_string()); }
            let mut res = Vec3::ZERO;
            for (p, &w) in positions.iter().zip(bc.blend_weights.iter()) { res += p * w; }
            Ok(res * bc.constraint.influence)
        } else { Err("Not found".to_string()) }
    }

    pub fn get_constraint(&self, id: u32) -> Option<&Constraint> { self.all_constraints.get(&id) }
    pub fn get_parent_constraint(&self, id: u32) -> Option<&ParentConstraint> { self.parent_constraints.get(&id) }
    pub fn get_bone_constraints(&self, bone_id: u32) -> Vec<&Constraint> {
        self.all_constraints.values().filter(|c| c.bone_id == bone_id).collect()
    }
}

impl Default for ConstraintRig { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_constraint_rig() { let r = ConstraintRig::new(); assert_eq!(r.all_constraints.len(), 0); }

    #[test]
    fn test_create_parent_constraint() { let mut r = ConstraintRig::new(); let id = r.create_parent_constraint("P".to_string(), 0, 1); assert!(r.all_constraints.contains_key(&id)); }

    #[test]
    fn test_constraint_id_increment() { let mut r = ConstraintRig::new(); let id1 = r.create_parent_constraint("C1".to_string(), 0, 1); let id2 = r.create_parent_constraint("C2".to_string(), 2, 3); assert_eq!(id1, 0); assert_eq!(id2, 1); }

    #[test]
    fn test_create_aim_constraint() { let mut r = ConstraintRig::new(); let id = r.create_aim_constraint("A".to_string(), 0, Vec3::ONE); assert!(r.aim_constraints.contains_key(&id)); }

    #[test]
    fn test_create_pole_vector_constraint() { let mut r = ConstraintRig::new(); let id = r.create_pole_vector_constraint("P".to_string(), 0, Vec3::ONE, 1, 2); assert!(r.pole_vector_constraints.contains_key(&id)); }

    #[test]
    fn test_create_blend_constraint() { let mut r = ConstraintRig::new(); let res = r.create_blend_constraint("B".to_string(), 0, vec![1, 2], vec![0.5, 0.5]); assert!(res.is_ok()); }

    #[test]
    fn test_set_constraint_influence() { let mut r = ConstraintRig::new(); let id = r.create_parent_constraint("P".to_string(), 0, 1); r.set_constraint_influence(id, 0.75).ok(); assert_eq!(r.all_constraints[&id].influence, 0.75); }

    #[test]
    fn test_set_constraint_enabled() { let mut r = ConstraintRig::new(); let id = r.create_parent_constraint("P".to_string(), 0, 1); r.set_constraint_enabled(id, false).ok(); assert!(!r.all_constraints[&id].enabled); }

    #[test]
    fn test_set_parent_constraint_axes() { let mut r = ConstraintRig::new(); let id = r.create_parent_constraint("P".to_string(), 0, 1); r.set_parent_constraint_axes(id, (true, false, true), (true, true, false)).ok(); }

    #[test]
    fn test_set_aim_constraint_target() { let mut r = ConstraintRig::new(); let id = r.create_aim_constraint("A".to_string(), 0, Vec3::ZERO); r.set_aim_constraint_target(id, Vec3::ONE).ok(); }

    #[test]
    fn test_set_pole_vector_target() { let mut r = ConstraintRig::new(); let id = r.create_pole_vector_constraint("P".to_string(), 0, Vec3::ZERO, 1, 2); r.set_pole_vector_target(id, Vec3::new(1.0, 0.0, 0.0)).ok(); }

    #[test]
    fn test_set_blend_weights() { let mut r = ConstraintRig::new(); let id = r.create_blend_constraint("B".to_string(), 0, vec![1, 2], vec![0.5, 0.5]).ok(); r.set_blend_weights(id.unwrap(), vec![0.3, 0.7]).ok(); }

    #[test]
    fn test_evaluate_parent_constraint() {
        let mut r = ConstraintRig::new();
        let id = r.create_parent_constraint("P".to_string(), 0, 1);
        r.set_constraint_influence(id, 0.5).ok();
        let res = r.evaluate_parent_constraint(id, Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0));
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), Vec3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn test_evaluate_blend_constraint() {
        let mut r = ConstraintRig::new();
        let id = r.create_blend_constraint("B".to_string(), 0, vec![1, 2], vec![0.5, 0.5]).ok();
        let targets = vec![Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)];
        let res = r.evaluate_blend_constraint(id.unwrap(), &targets);
        assert!(res.is_ok());
    }

    #[test]
    fn test_get_constraint() { let mut r = ConstraintRig::new(); let id = r.create_parent_constraint("P".to_string(), 0, 1); assert!(r.get_constraint(id).is_some()); }

    #[test]
    fn test_get_parent_constraint() { let mut r = ConstraintRig::new(); let id = r.create_parent_constraint("P".to_string(), 0, 1); assert!(r.get_parent_constraint(id).is_some()); }

    #[test]
    fn test_get_bone_constraints() {
        let mut r = ConstraintRig::new();
        r.create_parent_constraint("C1".to_string(), 0, 1);
        r.create_aim_constraint("C2".to_string(), 0, Vec3::ONE);
        r.create_parent_constraint("C3".to_string(), 1, 2);
        assert_eq!(r.get_bone_constraints(0).len(), 2);
    }

    #[test]
    fn test_constraint_disabled() {
        let mut r = ConstraintRig::new();
        let id = r.create_parent_constraint("P".to_string(), 0, 1);
        r.set_constraint_enabled(id, false).ok();
        let res = r.evaluate_parent_constraint(id, Vec3::ZERO, Vec3::ONE);
        assert_eq!(res.ok(), Some(Vec3::ZERO));
    }

    #[test]
    fn test_deterministic_constraint_evaluation() {
        let mut r1 = ConstraintRig::new();
        let id1 = r1.create_parent_constraint("P".to_string(), 0, 1);
        r1.set_constraint_influence(id1, 0.5).ok();
        let res1 = r1.evaluate_parent_constraint(id1, Vec3::ZERO, Vec3::new(2.0, 2.0, 2.0)).ok();

        let mut r2 = ConstraintRig::new();
        let id2 = r2.create_parent_constraint("P".to_string(), 0, 1);
        r2.set_constraint_influence(id2, 0.5).ok();
        let res2 = r2.evaluate_parent_constraint(id2, Vec3::ZERO, Vec3::new(2.0, 2.0, 2.0)).ok();

        assert_eq!(res1, res2);
    }
}
