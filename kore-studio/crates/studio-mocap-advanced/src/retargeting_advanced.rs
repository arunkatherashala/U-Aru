//! Advanced retargeting: skeleton mapping and motion transfer.
use glam::{Vec3, Quat};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct RetargetingConfig {
    pub auto_correspondence: bool,
    pub scale_adaptation: bool,
    pub correspondence_threshold: f32,
    pub use_swing_twist: bool,
    pub blend_factor: f32,
}

impl Default for RetargetingConfig {
    fn default() -> Self {
        Self {auto_correspondence: true, scale_adaptation: true, correspondence_threshold: 0.5, use_swing_twist: true, blend_factor: 1.0}
    }
}

#[derive(Debug, Clone)]
pub struct SkeletonJoint {
    pub name: String,
    pub position: Vec3,
    pub world_position: Vec3,
    pub rotation: Quat,
    pub length: f32,
}

impl SkeletonJoint {
    pub fn new(name: String, position: Vec3, length: f32) -> Self {
        Self {name, position, world_position: position, rotation: Quat::IDENTITY, length}
    }
}

#[derive(Debug, Clone)]
pub struct Skeleton {
    pub joints: Vec<SkeletonJoint>,
    pub name_to_index: HashMap<String, usize>,
    pub total_height: f32,
}

impl Skeleton {
    pub fn new(joints: Vec<SkeletonJoint>) -> Self {
        let mut map = HashMap::new();
        let mut height = 0.0;
        for (idx, joint) in joints.iter().enumerate() {
            map.insert(joint.name.clone(), idx);
            height += joint.length;
        }
        Self {joints, name_to_index: map, total_height: height}
    }

    pub fn get_joint(&self, idx: usize) -> Option<&SkeletonJoint> {
        self.joints.get(idx)
    }

    pub fn get_joint_mut(&mut self, idx: usize) -> Option<&mut SkeletonJoint> {
        self.joints.get_mut(idx)
    }

    pub fn scale(&self) -> f32 {
        if self.joints.is_empty() {1.0} else {self.total_height / self.joints.len() as f32}
    }
}

pub struct SkeletonRetargeter {
    source: Skeleton,
    target: Skeleton,
    config: RetargetingConfig,
}

impl SkeletonRetargeter {
    pub fn new(source: Skeleton, target: Skeleton, config: RetargetingConfig) -> Self {
        Self {source, target, config}
    }

    pub fn scale_factor(&self) -> f32 {
        let ss = self.source.scale();
        let ts = self.target.scale();
        if ss.abs() < 0.0001 {1.0} else {ts / ss}
    }

    pub fn adapt_scale(&self, positions: &[Vec3]) -> Vec<Vec3> {
        if !self.config.scale_adaptation {positions.to_vec()} else {
            let scale = self.scale_factor();
            positions.iter().map(|p| p * scale).collect()
        }
    }

    pub fn correspondence_count(&self) -> usize {
        0
    }

    pub fn source(&self) -> &Skeleton {
        &self.source
    }

    pub fn target(&self) -> &Skeleton {
        &self.target
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn create_skeleton() -> Skeleton {
        Skeleton::new(vec![
            SkeletonJoint::new("root".to_string(), Vec3::ZERO, 1.0),
            SkeletonJoint::new("chest".to_string(), Vec3::new(0.0, 1.0, 0.0), 1.0),
        ])
    }

    #[test]
    fn test_skeleton_creation() {
        let s = create_skeleton();
        assert_eq!(s.joints.len(), 2);
    }

    #[test]
    fn test_retargeter() {
        let r = SkeletonRetargeter::new(create_skeleton(), create_skeleton(), RetargetingConfig::default());
        assert!(r.scale_factor().is_finite());
    }

    #[test]
    fn test_scale_factor() {
        let s1 = create_skeleton();
        let mut s2 = create_skeleton();
        for j in s2.joints.iter_mut() {
            j.length *= 2.0;
        }
        let r = SkeletonRetargeter::new(s1, s2, RetargetingConfig::default());
        assert!((r.scale_factor() - 2.0).abs() < 0.01);
    }

    #[test]
    fn test_config_default() {
        let c = RetargetingConfig::default();
        assert!(c.auto_correspondence);
    }

    #[test]
    fn test_adapt_scale() {
        let r = SkeletonRetargeter::new(create_skeleton(), create_skeleton(), RetargetingConfig {scale_adaptation: false, ..Default::default()});
        let pos = vec![Vec3::new(1.0, 1.0, 1.0)];
        let adapted = r.adapt_scale(&pos);
        assert_eq!(adapted[0], pos[0]);
    }
}
