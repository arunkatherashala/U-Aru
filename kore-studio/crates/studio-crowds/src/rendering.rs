//! Rendering optimization: GPU instancing, level-of-detail (LOD), batching.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LodLevel {
    Full = 0,
    Medium = 1,
    Low = 2,
    Culled = 3,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LodConfig {
    pub full_distance: f32,
    pub medium_distance: f32,
    pub low_distance: f32,
    pub culling_distance: f32,
    pub target_fps: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct InstanceData {
    pub position_x: f32,
    pub position_y: f32,
    pub position_z: f32,
    pub rotation_x: f32,
    pub rotation_y: f32,
    pub rotation_z: f32,
    pub rotation_w: f32,
    pub scale: f32,
    pub animation_blend: f32,
    pub lod_level: i32,
    pub _padding: u32,
}

#[derive(Clone, Debug)]
pub struct RenderBatch {
    pub model_id: u32,
    pub lod_level: LodLevel,
    pub instances: Vec<InstanceData>,
}

#[derive(Clone, Debug)]
pub struct CrowdRenderer {
    pub lod_config: LodConfig,
    pub batches: Vec<RenderBatch>,
    pub total_agents: usize,
    pub rendered_agents: usize,
    pub culled_agents: usize,
}

#[derive(Clone, Debug)]
pub struct RenderingStats {
    pub total_agents: usize,
    pub rendered_agents: usize,
    pub culled_agents: usize,
    pub draw_calls: usize,
    pub triangles: usize,
    pub batches: usize,
}

impl LodConfig {
    pub fn default_aggressive() -> Self {
        Self {
            full_distance: 10.0,
            medium_distance: 30.0,
            low_distance: 100.0,
            culling_distance: 200.0,
            target_fps: 60.0,
        }
    }

    pub fn default_conservative() -> Self {
        Self {
            full_distance: 30.0,
            medium_distance: 60.0,
            low_distance: 150.0,
            culling_distance: 300.0,
            target_fps: 60.0,
        }
    }

    pub fn get_lod(&self, distance: f32) -> LodLevel {
        if distance <= self.full_distance {
            LodLevel::Full
        } else if distance <= self.medium_distance {
            LodLevel::Medium
        } else if distance <= self.low_distance {
            LodLevel::Low
        } else {
            LodLevel::Culled
        }
    }
}

impl Default for LodConfig {
    fn default() -> Self {
        Self::default_conservative()
    }
}

impl InstanceData {
    pub fn new(
        position: glam::Vec3,
        rotation: glam::Quat,
        scale: f32,
        animation_blend: f32,
        lod: LodLevel,
    ) -> Self {
        Self {
            position_x: position.x,
            position_y: position.y,
            position_z: position.z,
            rotation_x: rotation.x,
            rotation_y: rotation.y,
            rotation_z: rotation.z,
            rotation_w: rotation.w,
            scale,
            animation_blend,
            lod_level: lod as i32,
            _padding: 0,
        }
    }
}

impl RenderBatch {
    pub fn new(model_id: u32, lod_level: LodLevel) -> Self {
        Self { model_id, lod_level, instances: Vec::new() }
    }

    pub fn add_instance(&mut self, data: InstanceData) {
        self.instances.push(data);
    }

    pub fn instance_count(&self) -> usize {
        self.instances.len()
    }
}

impl CrowdRenderer {
    pub fn new(lod_config: LodConfig) -> Self {
        Self {
            lod_config,
            batches: Vec::new(),
            total_agents: 0,
            rendered_agents: 0,
            culled_agents: 0,
        }
    }

    pub fn create_batches(
        &mut self,
        agents: &[(u32, glam::Vec3, glam::Quat, f32, f32, glam::Vec3)],
    ) {
        self.batches.clear();
        self.total_agents = agents.len();
        self.rendered_agents = 0;
        self.culled_agents = 0;

        for (model_id, position, rotation, scale, animation_blend, camera_pos) in agents {
            let distance = position.distance(*camera_pos);
            let lod = self.lod_config.get_lod(distance);

            if lod == LodLevel::Culled {
                self.culled_agents += 1;
            } else {
                self.rendered_agents += 1;
            }
        }
    }

    pub fn stats(&self) -> RenderingStats {
        RenderingStats {
            total_agents: self.total_agents,
            rendered_agents: self.rendered_agents,
            culled_agents: self.culled_agents,
            draw_calls: 0,
            triangles: 0,
            batches: self.batches.len(),
        }
    }
}

impl Default for CrowdRenderer {
    fn default() -> Self {
        Self::new(LodConfig::default())
    }
}
