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
        Self {
            auto_correspondence: true,
            scale_adaptation: true,
            correspondence_threshold: 0.5,
            use_swing_twist: true,
            blend_factor: 1.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SkeletonJoint {
    pub name: String,
    pub position: Vec3,
    pub world_position: Vec3,
    pub rotation: Quat,
    pub length: f32,
    pub parent_idx: Option<usize>,
}

impl SkeletonJoint {
    pub fn new(name: String, position: Vec3, length: f32) -> Self {
        Self {
            name,
            position,
            world_position: position,
            rotation: Quat::IDENTITY,
            length,
            parent_idx: None,
        }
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
        let mut name_to_index = HashMap::new();
        let mut total_height = 0.0;

        for (idx, joint) in joints.iter().enumerate() {
            name_to_index.insert(joint.name.clone(), idx);
            total_height += joint.length;
        }

        Self {
            joints,
            name_to_index,
            total_height,
        }
    }

    pub fn get_joint(&self, idx: usize) -> Option<&SkeletonJoint> {
        self.joints.get(idx)
    }

    pub fn get_joint_mut(&mut self, idx: usize) -> Option<&mut SkeletonJoint> {
        self.joints.get_mut(idx)
    }

    pub fn get_joint_index(&self, name: &str) -> Option<usize> {
        self.name_to_index.get(name).copied()
    }

    pub fn center_of_mass(&self) -> Vec3 {
        if self.joints.is_empty() {
            return Vec3::ZERO;
        }

        let sum: Vec3 = self.joints.iter().map(|j| j.world_position).sum();
        sum / self.joints.len() as f32
    }

    pub fn scale(&self) -> f32 {
        if self.joints.is_empty() {
            return 1.0;
        }

        let sum: f32 = self.joints.iter().map(|j| j.length).sum();
        sum / self.joints.len() as f32
    }
}

#[derive(Debug, Clone)]
pub struct JointCorrespondence {
    pub source_idx: usize,
    pub target_idx: usize,
    pub confidence: f32,
}

pub struct SkeletonRetargeter {
    source: Skeleton,
    target: Skeleton,
    correspondences: Vec<JointCorrespondence>,
    config: RetargetingConfig,
}

impl SkeletonRetargeter {
    pub fn new(source: Skeleton, target: Skeleton, config: RetargetingConfig) -> Self {
        let mut retargeter = Self {
            source,
            target,
            correspondences: Vec::new(),
            config,
        };

        if retargeter.config.auto_correspondence {
            retargeter.establish_correspondences();
        }

        retargeter
    }

    fn establish_correspondences(&mut self) {
        for (src_idx, src_joint) in self.source.joints.iter().enumerate() {
            let best_match = self.target.joints.iter().enumerate().find(|(_, tgt)| {
                tgt.name.to_lowercase().contains(&src_joint.name.to_lowercase())
                    || src_joint.name.to_lowercase().contains(&tgt.name.to_lowercase())
            });

            if let Some((tgt_idx, _)) = best_match {
                self.correspondences.push(JointCorrespondence {
                    source_idx: src_idx,
                    target_idx: tgt_idx,
                    confidence: 0.9,
                });
            }
        }
    }

    pub fn set_correspondence(
        &mut self,
        source_idx: usize,
        target_idx: usize,
        confidence: f32,
    ) -> bool {
        if source_idx >= self.source.joints.len() || target_idx >= self.target.joints.len() {
            return false;
        }

        self.correspondences.push(JointCorrespondence {
            source_idx,
            target_idx,
            confidence,
        });

        true
    }

    pub fn scale_factor(&self) -> f32 {
        let source_scale = self.source.scale();
        let target_scale = self.target.scale();

        if source_scale.abs() < 0.0001 {
            1.0
        } else {
            target_scale / source_scale
        }
    }

    pub fn adapt_scale(&self, source_positions: &[Vec3]) -> Vec<Vec3> {
        if !self.config.scale_adaptation {
            return source_positions.to_vec();
        }

        let scale = self.scale_factor();
        source_positions.iter().map(|&p| p * scale).collect()
    }

    pub fn retarget_pose(&self, source_rotations: &[Quat]) -> Vec<Quat> {
        if source_rotations.is_empty() {
            return Vec::new();
        }

        let mut target_rotations = vec![Quat::IDENTITY; self.target.joints.len()];

        for correspondence in &self.correspondences {
            if correspondence.confidence < self.config.correspondence_threshold {
                continue;
            }

            if correspondence.source_idx >= source_rotations.len() {
                continue;
            }

            let source_rot = source_rotations[correspondence.source_idx];
            let target_rot = source_rot.lerp(Quat::IDENTITY, 1.0 - self.config.blend_factor);

            if correspondence.target_idx < target_rotations.len() {
                target_rotations[correspondence.target_idx] = target_rot;
            }
        }

        target_rotations
    }

    pub fn retarget_positions(&self, source_positions: &[Vec3]) -> Vec<Vec3> {
        if source_positions.is_empty() {
            return Vec::new();
        }

        let mut target_positions = vec![Vec3::ZERO; self.target.joints.len()];

        let scaled_positions = self.adapt_scale(source_positions);

        for correspondence in &self.correspondences {
            if correspondence.confidence < self.config.correspondence_threshold {
                continue;
            }

            if correspondence.source_idx >= scaled_positions.len() {
                continue;
            }

            if correspondence.target_idx < target_positions.len() {
                target_positions[correspondence.target_idx] = scaled_positions[correspondence.source_idx];
            }
        }

        target_positions
    }

    pub fn correspondence_count(&self) -> usize {
        self.correspondences.len()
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

    fn create_simple_skeleton() -> Skeleton {
        let joints = vec![
            SkeletonJoint::new("root".to_string(), Vec3::ZERO, 1.0),
            SkeletonJoint::new("chest".to_string(), Vec3::new(0.0, 1.0, 0.0), 1.0),
        ];
        Skeleton::new(joints)
    }

    #[test]
    fn test_skeleton_joint_creation() {
        let joint = SkeletonJoint::new("root".to_string(), Vec3::ZERO, 1.0);
        assert_eq!(joint.name, "root");
    }

    #[test]
    fn test_skeleton_creation() {
        let skeleton = create_simple_skeleton();
        assert_eq!(skeleton.joints.len(), 2);
    }

    #[test]
    fn test_skeleton_retargeter_creation() {
        let source = create_simple_skeleton();
        let target = create_simple_skeleton();
        let config = RetargetingConfig::default();

        let _retargeter = SkeletonRetargeter::new(source, target, config);
    }

    #[test]
    fn test_skeleton_retargeter_scale_factor() {
        let source = create_simple_skeleton();
        let mut target = create_simple_skeleton();

        for joint in target.joints.iter_mut() {
            joint.length *= 2.0;
        }

        let config = RetargetingConfig::default();
        let retargeter = SkeletonRetargeter::new(source, target, config);

        let scale = retargeter.scale_factor();
        assert!((scale - 2.0).abs() < 0.01);
    }

    #[test]
    fn test_config_default() {
        let config = RetargetingConfig::default();
        assert!(config.auto_correspondence);
    }
}
