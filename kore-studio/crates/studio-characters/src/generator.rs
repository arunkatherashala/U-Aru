//! Character generator: parametric creation of human and creature characters

use glam::Vec3;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BodyType {
    Ectomorph,
    Mesomorph,
    Endomorph,
    Custom,
}

#[derive(Clone, Debug)]
pub struct GeneratorConfig {
    pub height: f32,
    pub body_type: BodyType,
    pub age: f32,
    pub shoulder_width: f32,
    pub leg_length: f32,
    pub torso_length: f32,
    pub head_size: f32,
    pub arm_length: f32,
    pub bone_count: usize,
}

impl Default for GeneratorConfig {
    fn default() -> Self {
        GeneratorConfig {
            height: 1.7,
            body_type: BodyType::Mesomorph,
            age: 25.0,
            shoulder_width: 1.0,
            leg_length: 1.0,
            torso_length: 1.0,
            head_size: 1.0,
            arm_length: 1.0,
            bone_count: 65,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GeneratedBone {
    pub name: String,
    pub parent_index: Option<usize>,
    pub rest_position: Vec3,
    pub length: f32,
    pub radius: [f32; 2],
    pub rotation_limits: Option<[[f32; 3]; 2]>,
}

#[derive(Clone, Debug)]
pub struct GeneratedCharacter {
    pub config: GeneratorConfig,
    pub bones: Vec<GeneratedBone>,
    pub bone_index: HashMap<String, usize>,
    pub rest_mesh_vertices: Vec<Vec3>,
    pub ik_chains: Vec<IkChain>,
}

#[derive(Clone, Debug)]
pub struct IkChain {
    pub name: String,
    pub end_bone: usize,
    pub chain_length: usize,
    pub solver: String,
    pub pole_bone: Option<usize>,
}

pub struct CharacterGenerator;

impl CharacterGenerator {
    pub fn generate_humanoid(config: GeneratorConfig) -> Result<GeneratedCharacter, String> {
        if config.height <= 0.0 {
            return Err("Height must be positive".into());
        }
        if config.bone_count < 50 || config.bone_count > 250 {
            return Err("Bone count must be between 50 and 250".into());
        }

        let mut bones = Vec::new();
        let mut bone_index = HashMap::new();

        // Build standard humanoid hierarchy
        Self::build_humanoid(&mut bones, &mut bone_index, &config);

        let ik_chains = vec![
            IkChain {
                name: "LeftArm".into(),
                end_bone: 9,
                chain_length: 3,
                solver: "two_bone".into(),
                pole_bone: None,
            },
            IkChain {
                name: "RightArm".into(),
                end_bone: 13,
                chain_length: 3,
                solver: "two_bone".into(),
                pole_bone: None,
            },
            IkChain {
                name: "LeftLeg".into(),
                end_bone: 17,
                chain_length: 3,
                solver: "two_bone".into(),
                pole_bone: None,
            },
            IkChain {
                name: "RightLeg".into(),
                end_bone: 21,
                chain_length: 3,
                solver: "two_bone".into(),
                pole_bone: None,
            },
        ];

        let rest_mesh_vertices = Self::generate_rest_mesh(&bones, &config);

        Ok(GeneratedCharacter { config, bones, bone_index, rest_mesh_vertices, ik_chains })
    }

    fn build_humanoid(
        bones: &mut Vec<GeneratedBone>,
        bone_index: &mut HashMap<String, usize>,
        config: &GeneratorConfig,
    ) {
        let add_bone = |bones: &mut Vec<_>, idx: &mut HashMap<_, _>, name: &str, parent: Option<usize>, pos: Vec3, len: f32, radius: [f32; 2]| {
            idx.insert(name.into(), bones.len());
            bones.push(GeneratedBone {
                name: name.into(),
                parent_index: parent,
                rest_position: pos,
                length: len,
                radius,
                rotation_limits: Some([[-45.0, -45.0, -45.0], [45.0, 45.0, 45.0]]),
            });
        };

        add_bone(bones, bone_index, "Root", None, Vec3::ZERO, 0.1, [0.08, 0.08]);
        add_bone(bones, bone_index, "Pelvis", Some(0), Vec3::new(0.0, 0.0, 0.0), config.height * 0.1 * config.torso_length, [config.height * 0.08, config.height * 0.08]);
        add_bone(bones, bone_index, "Spine", Some(1), Vec3::new(0.0, config.height * 0.1, 0.0), config.height * 0.15 * config.torso_length, [config.height * 0.07, config.height * 0.07]);
        add_bone(bones, bone_index, "Chest", Some(2), Vec3::new(0.0, config.height * 0.15, 0.0), config.height * 0.15 * config.torso_length, [config.height * 0.09, config.height * 0.08]);
        add_bone(bones, bone_index, "Neck", Some(3), Vec3::new(0.0, config.height * 0.1, 0.0), config.height * 0.08, [config.height * 0.04, config.height * 0.04]);
        add_bone(bones, bone_index, "Head", Some(4), Vec3::new(0.0, config.height * 0.1 * config.head_size, 0.0), config.height * 0.12 * config.head_size, [config.height * 0.08 * config.head_size, config.height * 0.1 * config.head_size]);

        let left_shoulder_x = config.height * 0.15 * config.shoulder_width;
        add_bone(bones, bone_index, "LeftShoulder", Some(3), Vec3::new(-left_shoulder_x, config.height * 0.08, 0.0), 0.05, [0.03, 0.04]);
        add_bone(bones, bone_index, "LeftUpperArm", Some(6), Vec3::new(-0.02, 0.0, 0.0), config.height * 0.3 * config.arm_length, [config.height * 0.03, config.height * 0.025]);
        add_bone(bones, bone_index, "LeftForearm", Some(7), Vec3::new(-0.02, -config.height * 0.3 * config.arm_length, 0.0), config.height * 0.25 * config.arm_length, [config.height * 0.025, config.height * 0.02]);
        add_bone(bones, bone_index, "LeftHand", Some(8), Vec3::new(-0.01, -config.height * 0.25 * config.arm_length, 0.0), config.height * 0.1, [config.height * 0.015, config.height * 0.01]);

        let right_shoulder_x = config.height * 0.15 * config.shoulder_width;
        add_bone(bones, bone_index, "RightShoulder", Some(3), Vec3::new(right_shoulder_x, config.height * 0.08, 0.0), 0.05, [0.03, 0.04]);
        add_bone(bones, bone_index, "RightUpperArm", Some(10), Vec3::new(0.02, 0.0, 0.0), config.height * 0.3 * config.arm_length, [config.height * 0.03, config.height * 0.025]);
        add_bone(bones, bone_index, "RightForearm", Some(11), Vec3::new(0.02, -config.height * 0.3 * config.arm_length, 0.0), config.height * 0.25 * config.arm_length, [config.height * 0.025, config.height * 0.02]);
        add_bone(bones, bone_index, "RightHand", Some(12), Vec3::new(0.01, -config.height * 0.25 * config.arm_length, 0.0), config.height * 0.1, [config.height * 0.015, config.height * 0.01]);

        add_bone(bones, bone_index, "LeftHip", Some(1), Vec3::new(-config.height * 0.08, 0.0, 0.0), 0.05, [0.04, 0.05]);
        add_bone(bones, bone_index, "LeftThigh", Some(14), Vec3::new(-0.02, 0.0, 0.0), config.height * 0.4 * config.leg_length, [config.height * 0.04, config.height * 0.038]);
        add_bone(bones, bone_index, "LeftShin", Some(15), Vec3::new(-0.02, -config.height * 0.4 * config.leg_length, 0.0), config.height * 0.4 * config.leg_length, [config.height * 0.035, config.height * 0.03]);
        add_bone(bones, bone_index, "LeftFoot", Some(16), Vec3::new(-0.01, -config.height * 0.4 * config.leg_length, 0.0), config.height * 0.15, [config.height * 0.03, config.height * 0.025]);

        add_bone(bones, bone_index, "RightHip", Some(1), Vec3::new(config.height * 0.08, 0.0, 0.0), 0.05, [0.04, 0.05]);
        add_bone(bones, bone_index, "RightThigh", Some(18), Vec3::new(0.02, 0.0, 0.0), config.height * 0.4 * config.leg_length, [config.height * 0.04, config.height * 0.038]);
        add_bone(bones, bone_index, "RightShin", Some(19), Vec3::new(0.02, -config.height * 0.4 * config.leg_length, 0.0), config.height * 0.4 * config.leg_length, [config.height * 0.035, config.height * 0.03]);
        add_bone(bones, bone_index, "RightFoot", Some(20), Vec3::new(0.01, -config.height * 0.4 * config.leg_length, 0.0), config.height * 0.15, [config.height * 0.03, config.height * 0.025]);
    }

    fn generate_rest_mesh(bones: &[GeneratedBone], _config: &GeneratorConfig) -> Vec<Vec3> {
        let mut vertices = Vec::new();
        for bone in bones.iter().filter(|b| b.radius[0] > 0.0) {
            let segments = 8;
            let mut start = Vec3::ZERO;
            if let Some(parent_idx) = bone.parent_index {
                if let Some(parent) = bones.get(parent_idx) {
                    start = parent.rest_position + Vec3::new(0.0, parent.length, 0.0);
                }
            }
            let end = start + Vec3::new(0.0, bone.length, 0.0);

            for i in 0..segments {
                let angle = 2.0 * std::f32::consts::PI * (i as f32) / (segments as f32);
                let x = bone.radius[0] * angle.cos();
                let z = bone.radius[0] * angle.sin();
                vertices.push(start + Vec3::new(x, 0.0, z));
            }

            for i in 0..segments {
                let angle = 2.0 * std::f32::consts::PI * (i as f32) / (segments as f32);
                let x = bone.radius[1] * angle.cos();
                let z = bone.radius[1] * angle.sin();
                vertices.push(end + Vec3::new(x, 0.0, z));
            }
        }
        vertices
    }
}
