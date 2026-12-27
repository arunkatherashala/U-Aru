//! Anatomical systems: bone proportions and relationships

use std::collections::HashMap;

pub struct HumanoidAnatomy {
    pub proportions: HashMap<String, f32>,
    pub bone_radii: HashMap<String, [f32; 2]>,
    pub joint_limits: HashMap<String, [[f32; 3]; 2]>,
}

impl Default for HumanoidAnatomy {
    fn default() -> Self {
        Self::new()
    }
}

impl HumanoidAnatomy {
    pub fn new() -> Self {
        let mut proportions = HashMap::new();
        let mut bone_radii = HashMap::new();
        let mut joint_limits = HashMap::new();

        proportions.insert("Head".into(), 0.133);
        proportions.insert("Neck".into(), 0.08);
        proportions.insert("LeftThigh".into(), 0.4);
        proportions.insert("LeftShin".into(), 0.4);

        bone_radii.insert("Head".into(), [0.08, 0.1]);
        bone_radii.insert("Neck".into(), [0.04, 0.04]);

        joint_limits.insert("Neck".into(), [[-45.0, -45.0, -45.0], [45.0, 45.0, 45.0]]);

        HumanoidAnatomy { proportions, bone_radii, joint_limits }
    }

    pub fn get_proportion(&self, bone: &str) -> Option<f32> {
        self.proportions.get(bone).copied()
    }

    pub fn get_radius(&self, bone: &str) -> Option<[f32; 2]> {
        self.bone_radii.get(bone).copied()
    }

    pub fn get_limits(&self, joint: &str) -> Option<[[f32; 3]; 2]> {
        self.joint_limits.get(joint).copied()
    }
}

pub struct ProportionMap {
    pub bone_mapping: HashMap<String, String>,
    pub scale_factors: HashMap<String, f32>,
}

impl ProportionMap {
    pub fn new() -> Self {
        ProportionMap {
            bone_mapping: HashMap::new(),
            scale_factors: HashMap::new(),
        }
    }

    pub fn map_bone(&mut self, source: &str, target: &str, scale: f32) {
        self.bone_mapping.insert(source.into(), target.into());
        self.scale_factors.insert(target.into(), scale);
    }
}
