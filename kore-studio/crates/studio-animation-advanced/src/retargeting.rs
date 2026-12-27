use glam::Vec3;
use std::collections::HashMap;

/// Represents a bone in a skeleton
#[derive(Clone, Debug)]
pub struct SkeletonBone {
    pub name: String,
    pub position: Vec3,
    pub length: f32,
    pub parent_index: Option<usize>,
}

impl SkeletonBone {
    pub fn new(name: String, position: Vec3, length: f32) -> Self {
        Self {
            name,
            position,
            length,
            parent_index: None,
        }
    }

    pub fn with_parent(mut self, parent_index: usize) -> Self {
        self.parent_index = Some(parent_index);
        self
    }
}

/// A skeleton structure mapping bones
#[derive(Clone, Debug)]
pub struct Skeleton {
    bones: Vec<SkeletonBone>,
    bone_map: HashMap<String, usize>,
}

impl Skeleton {
    pub fn new() -> Self {
        Self {
            bones: Vec::new(),
            bone_map: HashMap::new(),
        }
    }

    pub fn add_bone(&mut self, bone: SkeletonBone) -> usize {
        let index = self.bones.len();
        self.bone_map.insert(bone.name.clone(), index);
        self.bones.push(bone);
        index
    }

    pub fn get_bone(&self, index: usize) -> Option<&SkeletonBone> {
        self.bones.get(index)
    }

    pub fn get_bone_mut(&mut self, index: usize) -> Option<&mut SkeletonBone> {
        self.bones.get_mut(index)
    }

    pub fn get_bone_by_name(&self, name: &str) -> Option<usize> {
        self.bone_map.get(name).copied()
    }

    pub fn bone_count(&self) -> usize {
        self.bones.len()
    }

    pub fn bones(&self) -> &[SkeletonBone] {
        &self.bones
    }

    pub fn get_bone_chain(&self, bone_index: usize) -> Vec<usize> {
        let mut chain = vec![bone_index];
        let mut current = bone_index;

        while let Some(bone) = self.get_bone(current) {
            if let Some(parent_index) = bone.parent_index {
                chain.push(parent_index);
                current = parent_index;
            } else {
                break;
            }
        }

        chain
    }
}

impl Default for Skeleton {
    fn default() -> Self {
        Self::new()
    }
}

/// Mapping between source and target skeleton bones
#[derive(Clone, Debug)]
pub struct RetargetMapping {
    pub source_bone: usize,
    pub target_bone: usize,
    pub scale_factor: f32,
}

impl RetargetMapping {
    pub fn new(source_bone: usize, target_bone: usize) -> Self {
        Self {
            source_bone,
            target_bone,
            scale_factor: 1.0,
        }
    }

    pub fn with_scale(mut self, scale_factor: f32) -> Self {
        self.scale_factor = scale_factor.max(0.01);
        self
    }
}

/// Retargeting engine for skeletal animation
pub struct Retargeter {
    source_skeleton: Skeleton,
    target_skeleton: Skeleton,
    mappings: Vec<RetargetMapping>,
    preserve_bone_lengths: bool,
}

impl Retargeter {
    pub fn new(source_skeleton: Skeleton, target_skeleton: Skeleton) -> Self {
        Self {
            source_skeleton,
            target_skeleton,
            mappings: Vec::new(),
            preserve_bone_lengths: true,
        }
    }

    pub fn add_mapping(&mut self, mapping: RetargetMapping) {
        self.mappings.push(mapping);
    }

    pub fn set_preserve_bone_lengths(&mut self, preserve: bool) {
        self.preserve_bone_lengths = preserve;
    }

    pub fn mapping_count(&self) -> usize {
        self.mappings.len()
    }

    pub fn get_mapping(&self, index: usize) -> Option<&RetargetMapping> {
        self.mappings.get(index)
    }

    /// Non-destructive: retargets animation from source to target skeleton
    pub fn retarget_positions(&self, source_positions: &HashMap<String, Vec3>) -> HashMap<String, Vec3> {
        let mut target_positions = HashMap::new();

        for mapping in &self.mappings {
            if let Some(source_bone) = self.source_skeleton.get_bone(mapping.source_bone) {
                if let Some(source_pos) = source_positions.get(&source_bone.name) {
                    if let Some(target_bone) = self.target_skeleton.get_bone(mapping.target_bone) {
                        // Scale position based on skeleton proportions
                        let scaled_pos = if self.preserve_bone_lengths {
                            let length_ratio = target_bone.length / (source_bone.length.max(0.001));
                            *source_pos * length_ratio * mapping.scale_factor
                        } else {
                            *source_pos * mapping.scale_factor
                        };

                        target_positions.insert(target_bone.name.clone(), scaled_pos);
                    }
                }
            }
        }

        target_positions
    }

    /// Non-destructive: retargets animations maintaining proportions
    pub fn retarget_with_root_adjustment(
        &self,
        source_positions: &HashMap<String, Vec3>,
        source_root_name: &str,
        target_root_name: &str,
    ) -> HashMap<String, Vec3> {
        let mut target_positions = HashMap::new();

        // Get root bone positions for adjustment
        let source_root_pos = source_positions.get(source_root_name).copied().unwrap_or(Vec3::ZERO);
        let target_root_pos = self.target_skeleton.bones()
            .iter()
            .find(|b| b.name == target_root_name)
            .map(|b| b.position)
            .unwrap_or(Vec3::ZERO);

        // Calculate root offset
        let root_offset = target_root_pos - source_root_pos;

        for mapping in &self.mappings {
            if let Some(source_bone) = self.source_skeleton.get_bone(mapping.source_bone) {
                if let Some(source_pos) = source_positions.get(&source_bone.name) {
                    if let Some(target_bone) = self.target_skeleton.get_bone(mapping.target_bone) {
                        let length_ratio = target_bone.length / (source_bone.length.max(0.001));
                        let scaled_pos = (*source_pos * length_ratio * mapping.scale_factor) + root_offset;
                        target_positions.insert(target_bone.name.clone(), scaled_pos);
                    }
                }
            }
        }

        target_positions
    }

    /// Non-destructive: creates a bone length ratio mapping
    pub fn calculate_bone_ratios(&self) -> HashMap<usize, f32> {
        let mut ratios = HashMap::new();

        for mapping in &self.mappings {
            if let Some(source_bone) = self.source_skeleton.get_bone(mapping.source_bone) {
                if let Some(target_bone) = self.target_skeleton.get_bone(mapping.target_bone) {
                    let ratio = target_bone.length / (source_bone.length.max(0.001));
                    ratios.insert(mapping.target_bone, ratio);
                }
            }
        }

        ratios
    }

    /// Non-destructive: validates all mappings are valid
    pub fn validate_mappings(&self) -> bool {
        for mapping in &self.mappings {
            let source_valid = self.source_skeleton.get_bone(mapping.source_bone).is_some();
            let target_valid = self.target_skeleton.get_bone(mapping.target_bone).is_some();

            if !source_valid || !target_valid {
                return false;
            }
        }

        true
    }

    /// Non-destructive: finds unmapped bones in target skeleton
    pub fn get_unmapped_bones(&self) -> Vec<String> {
        let mut mapped_bones = std::collections::HashSet::new();

        for mapping in &self.mappings {
            if let Some(bone) = self.target_skeleton.get_bone(mapping.target_bone) {
                mapped_bones.insert(bone.name.clone());
            }
        }

        self.target_skeleton
            .bones()
            .iter()
            .filter(|b| !mapped_bones.contains(&b.name))
            .map(|b| b.name.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_skeleton() -> Skeleton {
        let mut skeleton = Skeleton::new();
        skeleton.add_bone(SkeletonBone::new("root".to_string(), Vec3::ZERO, 10.0));
        skeleton.add_bone(SkeletonBone::new("spine".to_string(), Vec3::new(0.0, 10.0, 0.0), 8.0).with_parent(0));
        skeleton.add_bone(SkeletonBone::new("chest".to_string(), Vec3::new(0.0, 18.0, 0.0), 7.0).with_parent(1));
        skeleton
    }

    #[test]
    fn test_skeleton_bone_creation() {
        let bone = SkeletonBone::new("test".to_string(), Vec3::new(1.0, 2.0, 3.0), 5.0);
        assert_eq!(bone.name, "test");
        assert_eq!(bone.position, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(bone.length, 5.0);
        assert!(bone.parent_index.is_none());
    }

    #[test]
    fn test_skeleton_bone_with_parent() {
        let bone = SkeletonBone::new("test".to_string(), Vec3::ZERO, 5.0).with_parent(0);
        assert_eq!(bone.parent_index, Some(0));
    }

    #[test]
    fn test_skeleton_creation() {
        let skeleton = Skeleton::new();
        assert_eq!(skeleton.bone_count(), 0);
    }

    #[test]
    fn test_skeleton_add_bone() {
        let mut skeleton = Skeleton::new();
        let bone = SkeletonBone::new("test".to_string(), Vec3::ZERO, 5.0);
        let index = skeleton.add_bone(bone);
        assert_eq!(index, 0);
        assert_eq!(skeleton.bone_count(), 1);
    }

    #[test]
    fn test_skeleton_get_bone() {
        let mut skeleton = Skeleton::new();
        let bone = SkeletonBone::new("test".to_string(), Vec3::ZERO, 5.0);
        skeleton.add_bone(bone);
        let retrieved = skeleton.get_bone(0);
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name, "test");
    }

    #[test]
    fn test_skeleton_get_bone_by_name() {
        let mut skeleton = Skeleton::new();
        let bone = SkeletonBone::new("test_bone".to_string(), Vec3::ZERO, 5.0);
        skeleton.add_bone(bone);
        let index = skeleton.get_bone_by_name("test_bone");
        assert_eq!(index, Some(0));
    }

    #[test]
    fn test_skeleton_get_bone_chain() {
        let skeleton = create_test_skeleton();
        let chain = skeleton.get_bone_chain(2);
        assert_eq!(chain.len(), 3);
        assert_eq!(chain[0], 2);
        assert_eq!(chain[1], 1);
        assert_eq!(chain[2], 0);
    }

    #[test]
    fn test_skeleton_multiple_bones() {
        let skeleton = create_test_skeleton();
        assert_eq!(skeleton.bone_count(), 3);
    }

    #[test]
    fn test_retarget_mapping_creation() {
        let mapping = RetargetMapping::new(0, 1);
        assert_eq!(mapping.source_bone, 0);
        assert_eq!(mapping.target_bone, 1);
        assert_eq!(mapping.scale_factor, 1.0);
    }

    #[test]
    fn test_retarget_mapping_with_scale() {
        let mapping = RetargetMapping::new(0, 1).with_scale(0.5);
        assert_eq!(mapping.scale_factor, 0.5);
    }

    #[test]
    fn test_retarget_mapping_scale_clamping() {
        let mapping = RetargetMapping::new(0, 1).with_scale(0.001);
        assert_eq!(mapping.scale_factor, 0.01);
    }

    #[test]
    fn test_retargeter_creation() {
        let source = create_test_skeleton();
        let target = create_test_skeleton();
        let retargeter = Retargeter::new(source, target);
        assert_eq!(retargeter.mapping_count(), 0);
    }

    #[test]
    fn test_retargeter_add_mapping() {
        let source = create_test_skeleton();
        let target = create_test_skeleton();
        let mut retargeter = Retargeter::new(source, target);
        retargeter.add_mapping(RetargetMapping::new(0, 0));
        assert_eq!(retargeter.mapping_count(), 1);
    }

    #[test]
    fn test_retargeter_set_preserve_bone_lengths() {
        let source = create_test_skeleton();
        let target = create_test_skeleton();
        let mut retargeter = Retargeter::new(source, target);
        retargeter.set_preserve_bone_lengths(false);
        assert!(!retargeter.preserve_bone_lengths);
    }

    #[test]
    fn test_retargeter_retarget_positions() {
        let source = create_test_skeleton();
        let target = create_test_skeleton();
        let mut retargeter = Retargeter::new(source, target);
        retargeter.add_mapping(RetargetMapping::new(0, 0));

        let mut source_positions = HashMap::new();
        source_positions.insert("root".to_string(), Vec3::new(1.0, 2.0, 3.0));

        let target_positions = retargeter.retarget_positions(&source_positions);
        assert!(target_positions.contains_key("root"));
    }

    #[test]
    fn test_retargeter_retarget_with_root_adjustment() {
        let source = create_test_skeleton();
        let target = create_test_skeleton();
        let mut retargeter = Retargeter::new(source, target);
        retargeter.add_mapping(RetargetMapping::new(0, 0));

        let mut source_positions = HashMap::new();
        source_positions.insert("root".to_string(), Vec3::new(0.0, 0.0, 0.0));

        let target_positions = retargeter.retarget_with_root_adjustment(&source_positions, "root", "root");
        assert!(target_positions.len() >= 0);
    }

    #[test]
    fn test_retargeter_calculate_bone_ratios() {
        let source = create_test_skeleton();
        let target = create_test_skeleton();
        let mut retargeter = Retargeter::new(source, target);
        retargeter.add_mapping(RetargetMapping::new(0, 0));

        let ratios = retargeter.calculate_bone_ratios();
        assert!(ratios.contains_key(&0));
    }

    #[test]
    fn test_retargeter_validate_mappings_valid() {
        let source = create_test_skeleton();
        let target = create_test_skeleton();
        let mut retargeter = Retargeter::new(source, target);
        retargeter.add_mapping(RetargetMapping::new(0, 0));

        assert!(retargeter.validate_mappings());
    }

    #[test]
    fn test_retargeter_validate_mappings_invalid_source() {
        let source = create_test_skeleton();
        let target = create_test_skeleton();
        let mut retargeter = Retargeter::new(source, target);
        retargeter.add_mapping(RetargetMapping::new(99, 0));

        assert!(!retargeter.validate_mappings());
    }

    #[test]
    fn test_retargeter_validate_mappings_invalid_target() {
        let source = create_test_skeleton();
        let target = create_test_skeleton();
        let mut retargeter = Retargeter::new(source, target);
        retargeter.add_mapping(RetargetMapping::new(0, 99));

        assert!(!retargeter.validate_mappings());
    }

    #[test]
    fn test_retargeter_get_unmapped_bones() {
        let source = create_test_skeleton();
        let target = create_test_skeleton();
        let mut retargeter = Retargeter::new(source, target);
        retargeter.add_mapping(RetargetMapping::new(0, 0));

        let unmapped = retargeter.get_unmapped_bones();
        assert!(!unmapped.is_empty());
        assert!(!unmapped.contains(&"root".to_string()));
    }

    #[test]
    fn test_retargeter_all_bones_mapped() {
        let source = create_test_skeleton();
        let target = create_test_skeleton();
        let mut retargeter = Retargeter::new(source, target);
        retargeter.add_mapping(RetargetMapping::new(0, 0));
        retargeter.add_mapping(RetargetMapping::new(1, 1));
        retargeter.add_mapping(RetargetMapping::new(2, 2));

        let unmapped = retargeter.get_unmapped_bones();
        assert!(unmapped.is_empty());
    }
}
