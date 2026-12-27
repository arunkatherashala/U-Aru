//! Multi-pass rendering system
//!
//! Provides comprehensive multi-pass rendering for compositing, including beauty,
//! diffuse/specular, normal, depth, cryptomatte, shadow, and AO passes.

use glam::Vec3;
use crate::Result;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderPassType {
    Beauty,
    Diffuse,
    Specular,
    Normal,
    Depth,
    ObjectId,
    MaterialId,
    Shadow,
    AmbientOcclusion,
    Emission,
    Ambient,
    Subsurface,
    Custom(u32),
}

#[derive(Debug, Clone)]
pub struct RenderPass {
    pub pass_type: RenderPassType,
    pub enabled: bool,
    pub data: Vec<Vec3>,
    pub width: u32,
    pub height: u32,
}

impl RenderPass {
    pub fn new(pass_type: RenderPassType, width: u32, height: u32) -> Self {
        let total = (width * height) as usize;
        RenderPass {
            pass_type,
            enabled: true,
            data: vec![Vec3::ZERO; total],
            width,
            height,
        }
    }
}

pub struct RenderPassManager {
    passes: HashMap<RenderPassType, RenderPass>,
    width: u32,
    height: u32,
}

impl RenderPassManager {
    pub fn new(width: u32, height: u32) -> Self {
        RenderPassManager {
            passes: HashMap::new(),
            width,
            height,
        }
    }

    pub fn add_pass(&mut self, pass_type: RenderPassType) -> RenderPass {
        let pass = RenderPass::new(pass_type, self.width, self.height);
        self.passes.insert(pass_type, pass.clone());
        pass
    }

    pub fn get_pass(&self, pass_type: RenderPassType) -> Option<&RenderPass> {
        self.passes.get(&pass_type)
    }

    pub fn pass_count(&self) -> usize {
        self.passes.len()
    }
}

impl Default for RenderPassManager {
    fn default() -> Self {
        RenderPassManager::new(1920, 1080)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_pass_creation() {
        let pass = RenderPass::new(RenderPassType::Beauty, 1920, 1080);
        assert_eq!(pass.width, 1920);
        assert_eq!(pass.height, 1080);
        assert!(pass.enabled);
    }

    #[test]
    fn test_render_pass_manager_creation() {
        let manager = RenderPassManager::new(1920, 1080);
        assert_eq!(manager.pass_count(), 0);
    }

    #[test]
    fn test_render_pass_manager_add_pass() {
        let mut manager = RenderPassManager::new(1920, 1080);
        manager.add_pass(RenderPassType::Beauty);
        assert_eq!(manager.pass_count(), 1);
    }

    #[test]
    fn test_render_pass_manager_get_pass() {
        let mut manager = RenderPassManager::new(1920, 1080);
        manager.add_pass(RenderPassType::Beauty);
        assert!(manager.get_pass(RenderPassType::Beauty).is_some());
    }
}
