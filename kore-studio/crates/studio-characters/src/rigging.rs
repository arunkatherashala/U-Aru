//! Rigging systems: skin weights, eye and facial rigs

use glam::Vec3;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct VertexInfluence {
    pub bones: [u16; 4],
    pub weights: [f32; 4],
}

impl Default for VertexInfluence {
    fn default() -> Self {
        VertexInfluence { bones: [0; 4], weights: [1.0, 0.0, 0.0, 0.0] }
    }
}

impl VertexInfluence {
    pub fn single(bone_idx: u16) -> Self {
        VertexInfluence { bones: [bone_idx, 0, 0, 0], weights: [1.0, 0.0, 0.0, 0.0] }
    }

    pub fn add(&mut self, bone: u16, weight: f32) {
        for i in 0..4 {
            if self.weights[i] == 0.0 {
                self.bones[i] = bone;
                self.weights[i] = weight;
                self.normalize();
                return;
            }
        }
        let min_idx = self.weights.iter().enumerate().min_by(|a, b| a.1.partial_cmp(b.1).unwrap()).map(|(i, _)| i).unwrap();
        self.bones[min_idx] = bone;
        self.weights[min_idx] = weight;
        self.normalize();
    }

    fn normalize(&mut self) {
        let sum: f32 = self.weights.iter().sum();
        if sum > 0.0 {
            for w in &mut self.weights {
                *w /= sum;
            }
        }
    }
}

pub struct AutoWeights {
    pub falloff: f32,
    pub radius_scale: f32,
}

impl Default for AutoWeights {
    fn default() -> Self {
        AutoWeights { falloff: 4.0, radius_scale: 1.0 }
    }
}

impl AutoWeights {
    pub fn compute_weights(
        &self,
        vertex_pos: Vec3,
        bones: &[(Vec3, Vec3, f32)],
    ) -> VertexInfluence {
        let mut distances = Vec::new();

        for (i, (bone_pos, bone_end, radius)) in bones.iter().enumerate() {
            let bone_dir = (*bone_end - *bone_pos).normalize();
            let v_rel = vertex_pos - bone_pos;
            let t = v_rel.dot(bone_dir).max(0.0).min((*bone_end - *bone_pos).length());
            let closest = *bone_pos + bone_dir * t;
            let dist = (vertex_pos - closest).length();

            let effective_radius = radius * self.radius_scale;
            let falloff_dist = (dist / effective_radius.max(0.001)).max(0.0);
            let weight = (1.0 / (1.0 + falloff_dist.powf(self.falloff))).max(0.0);

            distances.push((i as u16, weight));
        }

        distances.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

        let mut influence = VertexInfluence::default();
        for (i, (bone, weight)) in distances.iter().take(4).enumerate() {
            if *weight > 0.001 {
                influence.bones[i] = *bone;
                influence.weights[i] = *weight;
            }
        }
        influence.normalize();
        influence
    }

    pub fn compute_mesh_weights(
        &self,
        vertices: &[Vec3],
        bones: &[(Vec3, Vec3, f32)],
    ) -> Vec<VertexInfluence> {
        vertices.iter().map(|v| self.compute_weights(*v, bones)).collect()
    }
}

#[derive(Clone, Debug)]
pub struct EyeRig {
    pub name: String,
    pub left_eye: usize,
    pub right_eye: usize,
    pub look_at_target: u64,
    pub pupil_min: f32,
    pub pupil_max: f32,
}

impl EyeRig {
    pub fn new(name: &str, left_eye: usize, right_eye: usize, look_at_target: u64) -> Self {
        EyeRig {
            name: name.into(),
            left_eye,
            right_eye,
            look_at_target,
            pupil_min: 0.5,
            pupil_max: 1.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FacialRig {
    pub name: String,
    pub head_bone: usize,
    pub blend_shapes: HashMap<String, f32>,
    pub jaw_bone: Option<usize>,
    pub eye_rig: Option<EyeRig>,
}

impl FacialRig {
    pub fn new(name: &str, head_bone: usize) -> Self {
        let mut blend_shapes = HashMap::new();
        for expr in &[
            "neutral", "happy", "sad", "angry", "surprised", "disgusted",
            "smile", "frown", "open_mouth", "blink", "blink_left", "blink_right",
            "wide_eyes", "squint", "brow_raise", "brow_furrow", "cheek_raise",
        ] {
            blend_shapes.insert(expr.to_string(), 0.0);
        }

        FacialRig {
            name: name.into(),
            head_bone,
            blend_shapes,
            jaw_bone: None,
            eye_rig: None,
        }
    }

    pub fn set_blend_shape(&mut self, name: &str, value: f32) {
        if let Some(shape) = self.blend_shapes.get_mut(name) {
            *shape = value.clamp(0.0, 1.0);
        }
    }

    pub fn get_blend_shape(&self, name: &str) -> Option<f32> {
        self.blend_shapes.get(name).copied()
    }

    pub fn active_count(&self) -> usize {
        self.blend_shapes.values().filter(|v| **v > 0.001).count()
    }
}
