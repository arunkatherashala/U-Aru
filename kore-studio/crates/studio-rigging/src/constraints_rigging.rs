use glam::Vec3;
use std::collections::HashMap;

/// Type of constraint
#[derive(Clone, Debug, PartialEq)]
pub enum ConstraintType {
    PointConstraint,
    OrientConstraint,
    ParentConstraint,
    PoleVectorConstraint,
    AimConstraint,
}

/// Single constraint definition
#[derive(Clone, Debug)]
pub struct Constraint {
    pub name: String,
    pub constraint_type: ConstraintType,
    pub target_bone: usize,
    pub constrained_bone: usize,
    pub weight: f32,
    pub offset: Vec3,
}

impl Constraint {
    pub fn new(
        name: String,
        constraint_type: ConstraintType,
        target_bone: usize,
        constrained_bone: usize,
    ) -> Self {
        Self {
            name,
            constraint_type,
            target_bone,
            constrained_bone,
            weight: 1.0,
            offset: Vec3::ZERO,
        }
    }

    pub fn with_weight(mut self, weight: f32) -> Self {
        self.weight = weight.max(0.0).min(1.0);
        self
    }

    pub fn with_offset(mut self, offset: Vec3) -> Self {
        self.offset = offset;
        self
    }

    pub fn is_enabled(&self) -> bool {
        self.weight > 0.001
    }
}

/// Constraint-based rigging system
pub struct ConstraintRig {
    constraints: HashMap<String, Constraint>,
    bone_constraints: HashMap<usize, Vec<String>>,
}

impl ConstraintRig {
    pub fn new() -> Self {
        Self {
            constraints: HashMap::new(),
            bone_constraints: HashMap::new(),
        }
    }

    pub fn add_constraint(&mut self, constraint: Constraint) -> bool {
        let name = constraint.name.clone();
        let constrained_bone = constraint.constrained_bone;

        self.constraints.insert(name.clone(), constraint);
        self.bone_constraints
            .entry(constrained_bone)
            .or_insert_with(Vec::new)
            .push(name);

        true
    }

    pub fn remove_constraint(&mut self, name: &str) -> bool {
        if let Some(constraint) = self.constraints.remove(name) {
            if let Some(constraints) = self.bone_constraints.get_mut(&constraint.constrained_bone) {
                constraints.retain(|c| c != name);
            }
            true
        } else {
            false
        }
    }

    pub fn get_constraint(&self, name: &str) -> Option<&Constraint> {
        self.constraints.get(name)
    }

    pub fn get_constraint_mut(&mut self, name: &str) -> Option<&mut Constraint> {
        self.constraints.get_mut(name)
    }

    pub fn get_bone_constraints(&self, bone_index: usize) -> Vec<&Constraint> {
        self.bone_constraints.get(&bone_index)
            .map(|names| {
                names.iter()
                    .filter_map(|name| self.constraints.get(name))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn constraint_count(&self) -> usize {
        self.constraints.len()
    }

    pub fn set_constraint_weight(&mut self, name: &str, weight: f32) -> bool {
        if let Some(constraint) = self.constraints.get_mut(name) {
            constraint.weight = weight.max(0.0).min(1.0);
            true
        } else {
            false
        }
    }

    pub fn enable_constraint(&mut self, name: &str) -> bool {
        self.set_constraint_weight(name, 1.0)
    }

    pub fn disable_constraint(&mut self, name: &str) -> bool {
        self.set_constraint_weight(name, 0.0)
    }

    pub fn get_enabled_constraints_for_bone(&self, bone_index: usize) -> Vec<&Constraint> {
        self.get_bone_constraints(bone_index)
            .into_iter()
            .filter(|c| c.is_enabled())
            .collect()
    }

    pub fn blend_constraints(&self, bone_index: usize) -> (Vec3, f32) {
        let constraints = self.get_enabled_constraints_for_bone(bone_index);

        let mut total_offset = Vec3::ZERO;
        let mut total_weight = 0.0;

        for constraint in constraints {
            total_offset += constraint.offset * constraint.weight;
            total_weight += constraint.weight;
        }

        if total_weight > 0.0 {
            (total_offset / total_weight, total_weight)
        } else {
            (Vec3::ZERO, 0.0)
        }
    }

    pub fn all_constraints(&self) -> Vec<&Constraint> {
        self.constraints.values().collect()
    }

    pub fn constraints_by_type(&self, constraint_type: ConstraintType) -> Vec<&Constraint> {
        self.constraints.values()
            .filter(|c| c.constraint_type == constraint_type)
            .collect()
    }

    pub fn clear_constraints(&mut self) {
        self.constraints.clear();
        self.bone_constraints.clear();
    }

    pub fn clone_constraints_to_bone(&mut self, source_bone: usize, target_bone: usize) {
        let constraints_to_clone = self.bone_constraints.get(&source_bone)
            .cloned()
            .unwrap_or_default();

        for constraint_name in constraints_to_clone {
            if let Some(source_constraint) = self.constraints.get(&constraint_name) {
                let mut cloned = source_constraint.clone();
                cloned.name = format!("{}_clone", constraint_name);
                cloned.constrained_bone = target_bone;
                self.add_constraint(cloned);
            }
        }
    }
}

impl Default for ConstraintRig {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constraint_type_eq() {
        assert_eq!(ConstraintType::PointConstraint, ConstraintType::PointConstraint);
        assert_ne!(ConstraintType::PointConstraint, ConstraintType::OrientConstraint);
    }

    #[test]
    fn test_constraint_creation() {
        let c = Constraint::new(
            "test".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        );
        assert_eq!(c.name, "test");
        assert_eq!(c.weight, 1.0);
        assert_eq!(c.offset, Vec3::ZERO);
        assert!(c.is_enabled());
    }

    #[test]
    fn test_constraint_with_weight() {
        let c = Constraint::new(
            "test".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        ).with_weight(0.5);
        assert_eq!(c.weight, 0.5);
    }

    #[test]
    fn test_constraint_with_offset() {
        let offset = Vec3::new(1.0, 2.0, 3.0);
        let c = Constraint::new(
            "test".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        ).with_offset(offset);
        assert_eq!(c.offset, offset);
    }

    #[test]
    fn test_constraint_is_enabled() {
        let c1 = Constraint::new(
            "test".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        ).with_weight(0.5);
        assert!(c1.is_enabled());

        let c2 = c1.clone().with_weight(0.0);
        assert!(!c2.is_enabled());
    }

    #[test]
    fn test_constraint_rig_creation() {
        let rig = ConstraintRig::new();
        assert_eq!(rig.constraint_count(), 0);
    }

    #[test]
    fn test_constraint_rig_add_constraint() {
        let mut rig = ConstraintRig::new();
        let c = Constraint::new(
            "test".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        );
        assert!(rig.add_constraint(c));
        assert_eq!(rig.constraint_count(), 1);
    }

    #[test]
    fn test_constraint_rig_get_constraint() {
        let mut rig = ConstraintRig::new();
        let c = Constraint::new(
            "test".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        );
        rig.add_constraint(c);

        let retrieved = rig.get_constraint("test").unwrap();
        assert_eq!(retrieved.name, "test");
    }

    #[test]
    fn test_constraint_rig_remove_constraint() {
        let mut rig = ConstraintRig::new();
        let c = Constraint::new(
            "test".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        );
        rig.add_constraint(c);
        assert!(rig.remove_constraint("test"));
        assert_eq!(rig.constraint_count(), 0);
    }

    #[test]
    fn test_constraint_rig_get_bone_constraints() {
        let mut rig = ConstraintRig::new();
        let c1 = Constraint::new(
            "c1".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        );
        let c2 = Constraint::new(
            "c2".to_string(),
            ConstraintType::OrientConstraint,
            0,
            1,
        );

        rig.add_constraint(c1);
        rig.add_constraint(c2);

        let bone_constraints = rig.get_bone_constraints(1);
        assert_eq!(bone_constraints.len(), 2);
    }

    #[test]
    fn test_constraint_rig_set_constraint_weight() {
        let mut rig = ConstraintRig::new();
        let c = Constraint::new(
            "test".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        );
        rig.add_constraint(c);

        assert!(rig.set_constraint_weight("test", 0.3));
        let updated = rig.get_constraint("test").unwrap();
        assert_eq!(updated.weight, 0.3);
    }

    #[test]
    fn test_constraint_rig_enable_constraint() {
        let mut rig = ConstraintRig::new();
        let c = Constraint::new(
            "test".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        ).with_weight(0.0);
        rig.add_constraint(c);

        assert!(rig.enable_constraint("test"));
        assert_eq!(rig.get_constraint("test").unwrap().weight, 1.0);
    }

    #[test]
    fn test_constraint_rig_disable_constraint() {
        let mut rig = ConstraintRig::new();
        let c = Constraint::new(
            "test".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        );
        rig.add_constraint(c);

        assert!(rig.disable_constraint("test"));
        assert_eq!(rig.get_constraint("test").unwrap().weight, 0.0);
    }

    #[test]
    fn test_constraint_rig_get_enabled_constraints() {
        let mut rig = ConstraintRig::new();
        let c1 = Constraint::new(
            "c1".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        );
        let c2 = Constraint::new(
            "c2".to_string(),
            ConstraintType::OrientConstraint,
            0,
            1,
        ).with_weight(0.0);

        rig.add_constraint(c1);
        rig.add_constraint(c2);

        let enabled = rig.get_enabled_constraints_for_bone(1);
        assert_eq!(enabled.len(), 1);
    }

    #[test]
    fn test_constraint_rig_blend_constraints() {
        let mut rig = ConstraintRig::new();
        let c = Constraint::new(
            "test".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        ).with_offset(Vec3::new(1.0, 2.0, 3.0)).with_weight(0.5);

        rig.add_constraint(c);

        let (offset, weight) = rig.blend_constraints(1);
        assert!((offset.x - 1.0).abs() < 0.0001);
        assert!((weight - 0.5).abs() < 0.0001);
    }

    #[test]
    fn test_constraint_rig_all_constraints() {
        let mut rig = ConstraintRig::new();
        for i in 0..5 {
            let c = Constraint::new(
                format!("c{}", i),
                ConstraintType::PointConstraint,
                0,
                i,
            );
            rig.add_constraint(c);
        }

        assert_eq!(rig.all_constraints().len(), 5);
    }

    #[test]
    fn test_constraint_rig_constraints_by_type() {
        let mut rig = ConstraintRig::new();
        let c1 = Constraint::new(
            "c1".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        );
        let c2 = Constraint::new(
            "c2".to_string(),
            ConstraintType::OrientConstraint,
            0,
            1,
        );

        rig.add_constraint(c1);
        rig.add_constraint(c2);

        let point_constraints = rig.constraints_by_type(ConstraintType::PointConstraint);
        assert_eq!(point_constraints.len(), 1);
    }

    #[test]
    fn test_constraint_rig_clear_constraints() {
        let mut rig = ConstraintRig::new();
        let c = Constraint::new(
            "test".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        );
        rig.add_constraint(c);

        rig.clear_constraints();
        assert_eq!(rig.constraint_count(), 0);
    }

    #[test]
    fn test_constraint_rig_clone_constraints() {
        let mut rig = ConstraintRig::new();
        let c = Constraint::new(
            "test".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        );
        rig.add_constraint(c);

        rig.clone_constraints_to_bone(1, 2);

        let bone2_constraints = rig.get_bone_constraints(2);
        assert_eq!(bone2_constraints.len(), 1);
    }

    #[test]
    fn test_constraint_rig_default() {
        let rig = ConstraintRig::default();
        assert_eq!(rig.constraint_count(), 0);
    }

    #[test]
    fn test_constraint_rig_weight_clamped() {
        let mut rig = ConstraintRig::new();
        let c = Constraint::new(
            "test".to_string(),
            ConstraintType::PointConstraint,
            0,
            1,
        );
        rig.add_constraint(c);

        rig.set_constraint_weight("test", 1.5);
        assert_eq!(rig.get_constraint("test").unwrap().weight, 1.0);
    }
}
