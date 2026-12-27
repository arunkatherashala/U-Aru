//! Advanced skeleton retargeting for different proportions.

use glam::Vec3;
use std::collections::HashMap;

/// Bone definition with length and parent.
#[derive(Clone, Debug)]
pub struct BoneDefinition {
    pub name: String,
    pub length: f32,
    pub parent_index: Option<usize>,
}

impl BoneDefinition {
    pub fn new(name: String, length: f32, parent_index: Option<usize>) -> Self {
        Self { name, length, parent_index }
    }
}

/// Skeleton structure.
#[derive(Clone, Debug)]
pub struct Skeleton {
    pub bones: Vec<BoneDefinition>,
    pub root_position: Vec3,
}

impl Skeleton {
    pub fn new(bones: Vec<BoneDefinition>, root_position: Vec3) -> Self {
        Self { bones, root_position }
    }

    pub fn scale_to(&self, other: &Skeleton) -> f32 {
        let self_length: f32 = self.bones.iter().map(|b| b.length).sum();
        let other_length: f32 = other.bones.iter().map(|b| b.length).sum();

        if self_length.abs() < 1e-6 {
            1.0
        } else {
            other_length / self_length
        }
    }

    pub fn find_bone(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }
}

/// Skeleton retargeter.
#[derive(Clone, Debug)]
pub struct SkeletonRetargeter {
    source_skeleton: Skeleton,
    target_skeleton: Skeleton,
    bone_mapping: HashMap<usize, usize>,
}

impl SkeletonRetargeter {
    pub fn new(source: Skeleton, target: Skeleton) -> Self {
        Self {
            source_skeleton: source,
            target_skeleton: target,
            bone_mapping: HashMap::new(),
        }
    }

    pub fn set_bone_mapping(&mut self, source_idx: usize, target_idx: usize) {
        self.bone_mapping.insert(source_idx, target_idx);
    }

    pub fn auto_map_bones(&mut self) {
        self.bone_mapping.clear();
        for (src_idx, src_bone) in self.source_skeleton.bones.iter().enumerate() {
            if let Some(tgt_idx) = self.target_skeleton.find_bone(&src_bone.name) {
                self.bone_mapping.insert(src_idx, tgt_idx);
            }
        }
    }

    pub fn retarget_positions(&self, source_positions: &[Vec3]) -> Vec<Vec3> {
        let scale = self.source_skeleton.scale_to(&self.target_skeleton);
        let mut result = Vec::new();

        for (src_idx, pos) in source_positions.iter().enumerate() {
            if let Some(&tgt_idx) = self.bone_mapping.get(&src_idx) {
                let scaled_pos = *pos * scale;
                let adjusted = scaled_pos + 
                    (self.target_skeleton.root_position - self.source_skeleton.root_position);
                result.push((tgt_idx, adjusted));
            }
        }

        let mut output = vec![Vec3::ZERO; self.target_skeleton.bones.len()];
        for (idx, pos) in result {
            if idx < output.len() {
                output[idx] = pos;
            }
        }

        output
    }

    pub fn source_skeleton(&self) -> &Skeleton {
        &self.source_skeleton
    }

    pub fn target_skeleton(&self) -> &Skeleton {
        &self.target_skeleton
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bone_definition_creation() {
        let bone = BoneDefinition::new("root".to_string(), 1.0, None);
        assert_eq!(bone.name, "root");
    }

    #[test]
    fn skeleton_creation() {
        let bones = vec![BoneDefinition::new("root".to_string(), 1.0, None)];
        let skeleton = Skeleton::new(bones, Vec3::ZERO);
        assert_eq!(skeleton.bones.len(), 1);
    }

    #[test]
    fn skeleton_find_bone() {
        let bones = vec![
            BoneDefinition::new("root".to_string(), 1.0, None),
            BoneDefinition::new("chest".to_string(), 0.5, Some(0)),
        ];
        let skeleton = Skeleton::new(bones, Vec3::ZERO);
        assert_eq!(skeleton.find_bone("root"), Some(0));
    }

    #[test]
    fn skeleton_scale_calculation() {
        let bones1 = vec![BoneDefinition::new("root".to_string(), 1.0, None)];
        let skeleton1 = Skeleton::new(bones1, Vec3::ZERO);
        let bones2 = vec![BoneDefinition::new("root".to_string(), 2.0, None)];
        let skeleton2 = Skeleton::new(bones2, Vec3::ZERO);
        let scale = skeleton1.scale_to(&skeleton2);
        assert!((scale - 2.0).abs() < 1e-5);
    }

    #[test]
    fn retargeter_creation() {
        let bones = vec![BoneDefinition::new("root".to_string(), 1.0, None)];
        let skel1 = Skeleton::new(bones.clone(), Vec3::ZERO);
        let skel2 = Skeleton::new(bones, Vec3::ZERO);
        let retargeter = SkeletonRetargeter::new(skel1, skel2);
        assert_eq!(retargeter.bone_mapping.len(), 0);
    }

    #[test]
    fn retargeter_set_bone_mapping() {
        let bones = vec![BoneDefinition::new("root".to_string(), 1.0, None)];
        let skel1 = Skeleton::new(bones.clone(), Vec3::ZERO);
        let skel2 = Skeleton::new(bones, Vec3::ZERO);
        let mut retargeter = SkeletonRetargeter::new(skel1, skel2);
        retargeter.set_bone_mapping(0, 0);
        assert_eq!(retargeter.bone_mapping.len(), 1);
    }

    #[test]
    fn retargeter_auto_map_bones() {
        let bones1 = vec![
            BoneDefinition::new("root".to_string(), 1.0, None),
            BoneDefinition::new("chest".to_string(), 0.5, Some(0)),
        ];
        let bones2 = vec![
            BoneDefinition::new("root".to_string(), 2.0, None),
            BoneDefinition::new("chest".to_string(), 1.0, Some(0)),
        ];
        let skel1 = Skeleton::new(bones1, Vec3::ZERO);
        let skel2 = Skeleton::new(bones2, Vec3::ZERO);
        let mut retargeter = SkeletonRetargeter::new(skel1, skel2);
        retargeter.auto_map_bones();
        assert_eq!(retargeter.bone_mapping.len(), 2);
    }

    #[test]
    fn retargeter_retarget_positions() {
        let bones1 = vec![BoneDefinition::new("root".to_string(), 1.0, None)];
        let bones2 = vec![BoneDefinition::new("root".to_string(), 2.0, None)];
        let skel1 = Skeleton::new(bones1, Vec3::ZERO);
        let skel2 = Skeleton::new(bones2, Vec3::ZERO);
        let mut retargeter = SkeletonRetargeter::new(skel1, skel2);
        retargeter.set_bone_mapping(0, 0);
        let positions = vec![Vec3::ONE];
        let result = retargeter.retarget_positions(&positions);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn retargeter_multiple_bones() {
        let bones1 = vec![
            BoneDefinition::new("root".to_string(), 1.0, None),
            BoneDefinition::new("chest".to_string(), 0.5, Some(0)),
        ];
        let bones2 = vec![
            BoneDefinition::new("root".to_string(), 2.0, None),
            BoneDefinition::new("chest".to_string(), 1.0, Some(0)),
        ];
        let skel1 = Skeleton::new(bones1, Vec3::ZERO);
        let skel2 = Skeleton::new(bones2, Vec3::ZERO);
        let mut retargeter = SkeletonRetargeter::new(skel1, skel2);
        retargeter.auto_map_bones();
        let positions = vec![Vec3::ONE, Vec3::ONE];
        let result = retargeter.retarget_positions(&positions);
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn retargeter_deterministic() {
        let bones1 = vec![BoneDefinition::new("root".to_string(), 1.0, None)];
        let bones2 = vec![BoneDefinition::new("root".to_string(), 2.0, None)];
        let skel1 = Skeleton::new(bones1, Vec3::ZERO);
        let skel2 = Skeleton::new(bones2, Vec3::ZERO);
        let mut retargeter = SkeletonRetargeter::new(skel1, skel2);
        retargeter.set_bone_mapping(0, 0);
        let positions = vec![Vec3::new(1.5, 2.5, 3.5)];
        let result1 = retargeter.retarget_positions(&positions);
        let result2 = retargeter.retarget_positions(&positions);
        assert_eq!(result1, result2);
    }

    #[test]
    fn retargeter_access_skeletons() {
        let bones1 = vec![BoneDefinition::new("root".to_string(), 1.0, None)];
        let bones2 = vec![BoneDefinition::new("root".to_string(), 2.0, None)];
        let skel1 = Skeleton::new(bones1, Vec3::ZERO);
        let skel2 = Skeleton::new(bones2, Vec3::ZERO);
        let retargeter = SkeletonRetargeter::new(skel1, skel2);
        assert_eq!(retargeter.source_skeleton().bones.len(), 1);
    }

    #[test]
    fn retargeter_positions_with_root_offset() {
        let bones1 = vec![BoneDefinition::new("root".to_string(), 1.0, None)];
        let bones2 = vec![BoneDefinition::new("root".to_string(), 1.0, None)];
        let skel1 = Skeleton::new(bones1, Vec3::ZERO);
        let skel2 = Skeleton::new(bones2, Vec3::new(1.0, 0.0, 0.0));
        let mut retargeter = SkeletonRetargeter::new(skel1, skel2);
        retargeter.set_bone_mapping(0, 0);
        let positions = vec![Vec3::ZERO];
        let result = retargeter.retarget_positions(&positions);
        assert_eq!(result[0], Vec3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn retargeter_scale_ratio() {
        let bones1 = vec![BoneDefinition::new("root".to_string(), 10.0, None)];
        let bones2 = vec![BoneDefinition::new("root".to_string(), 5.0, None)];
        let skel1 = Skeleton::new(bones1, Vec3::ZERO);
        let skel2 = Skeleton::new(bones2, Vec3::ZERO);
        let scale = skel1.scale_to(&skel2);
        assert!((scale - 0.5).abs() < 1e-5);
    }

    #[test]
    fn retargeter_zero_length_handling() {
        let bones1 = vec![BoneDefinition::new("root".to_string(), 0.0, None)];
        let bones2 = vec![BoneDefinition::new("root".to_string(), 1.0, None)];
        let skel1 = Skeleton::new(bones1, Vec3::ZERO);
        let skel2 = Skeleton::new(bones2, Vec3::ZERO);
        let scale = skel1.scale_to(&skel2);
        assert!((scale - 1.0).abs() < 1e-5);
    }

    #[test]
    fn skeleton_multiple_bones_total_length() {
        let bones = vec![
            BoneDefinition::new("root".to_string(), 1.0, None),
            BoneDefinition::new("chest".to_string(), 0.5, Some(0)),
        ];
        let skeleton = Skeleton::new(bones, Vec3::ZERO);
        let total: f32 = skeleton.bones.iter().map(|b| b.length).sum();
        assert!((total - 1.5).abs() < 1e-5);
    }

    #[test]
    fn skeleton_find_bone_missing() {
        let bones = vec![BoneDefinition::new("root".to_string(), 1.0, None)];
        let skeleton = Skeleton::new(bones, Vec3::ZERO);
        assert_eq!(skeleton.find_bone("missing"), None);
    }

    #[test]
    fn skeleton_scale_same() {
        let bones = vec![BoneDefinition::new("root".to_string(), 1.0, None)];
        let skeleton1 = Skeleton::new(bones.clone(), Vec3::ZERO);
        let skeleton2 = Skeleton::new(bones, Vec3::ZERO);
        let scale = skeleton1.scale_to(&skeleton2);
        assert!((scale - 1.0).abs() < 1e-5);
    }

    #[test]
    fn retargeter_partial_mapping() {
        let bones1 = vec![
            BoneDefinition::new("root".to_string(), 1.0, None),
            BoneDefinition::new("chest".to_string(), 0.5, Some(0)),
        ];
        let bones2 = vec![
            BoneDefinition::new("root".to_string(), 2.0, None),
            BoneDefinition::new("chest".to_string(), 1.0, Some(0)),
        ];
        let skel1 = Skeleton::new(bones1, Vec3::ZERO);
        let skel2 = Skeleton::new(bones2, Vec3::ZERO);
        let mut retargeter = SkeletonRetargeter::new(skel1, skel2);
        retargeter.set_bone_mapping(0, 0);
        let positions = vec![Vec3::ONE, Vec3::ONE];
        let result = retargeter.retarget_positions(&positions);
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn retargeter_empty_positions() {
        let bones1 = vec![BoneDefinition::new("root".to_string(), 1.0, None)];
        let bones2 = vec![BoneDefinition::new("root".to_string(), 2.0, None)];
        let skel1 = Skeleton::new(bones1, Vec3::ZERO);
        let skel2 = Skeleton::new(bones2, Vec3::ZERO);
        let retargeter = SkeletonRetargeter::new(skel1, skel2);
        let result = retargeter.retarget_positions(&[]);
        assert_eq!(result.len(), 1);
    }
}
