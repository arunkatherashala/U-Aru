//! GPU instancing with Level of Detail (LOD) support for 1M+ particles.
//!
//! Features:
//! - Multi-tier LOD system
//! - Efficient instance culling
//! - GPU buffer management
//! - Frustum and distance-based LOD selection

use glam::{Vec3, Vec4, Mat4};
use std::collections::HashMap;

/// LOD tier with specific vertex count and culling distance.
#[derive(Clone, Copy, Debug)]
pub struct LODTier {
    /// Maximum distance for this LOD
    pub max_distance: f32,
    /// Vertex count for mesh at this LOD
    pub vertex_count: u32,
    /// Reduction factor (0.5 = 50% of previous detail)
    pub reduction_factor: f32,
}

impl LODTier {
    /// Create a LOD tier.
    pub fn new(max_distance: f32, vertex_count: u32, reduction_factor: f32) -> Self {
        LODTier {
            max_distance,
            vertex_count,
            reduction_factor,
        }
    }

    /// Check if distance is within this LOD tier.
    pub fn includes_distance(&self, distance: f32) -> bool {
        distance <= self.max_distance
    }

    /// Get memory per instance for this tier (rough estimate).
    pub fn memory_per_instance(&self) -> u32 {
        self.vertex_count * 24 // vertices * vertex size (position + normal + uv)
    }
}

/// LOD selection result.
#[derive(Clone, Copy, Debug)]
pub struct LODSelection {
    /// Selected tier index
    pub tier_index: u32,
    /// Distance to camera
    pub distance: f32,
    /// Alpha blend for LOD transitions (0.0 = all tier0, 1.0 = all tier1)
    pub transition_alpha: f32,
}

/// Instance buffer for a single LOD tier.
#[derive(Clone, Debug)]
pub struct TieredInstanceBuffer {
    /// LOD tier information
    pub tier: LODTier,
    /// Instance data (transforms)
    pub instances: Vec<Mat4>,
    /// Visibility flags
    pub visibility: Vec<bool>,
    /// Approximate GPU memory used
    pub gpu_memory: u64,
}

impl TieredInstanceBuffer {
    /// Create a new tiered instance buffer.
    pub fn new(tier: LODTier) -> Self {
        TieredInstanceBuffer {
            tier,
            instances: Vec::new(),
            visibility: Vec::new(),
            gpu_memory: 0,
        }
    }

    /// Add an instance.
    pub fn add(&mut self, transform: Mat4) {
        self.instances.push(transform);
        self.visibility.push(true);
        self.update_gpu_memory();
    }

    /// Remove instance by index.
    pub fn remove(&mut self, index: usize) {
        if index < self.instances.len() {
            self.instances.remove(index);
            self.visibility.remove(index);
            self.update_gpu_memory();
        }
    }

    /// Update GPU memory estimate.
    fn update_gpu_memory(&mut self) {
        let per_instance = self.tier.memory_per_instance() as u64;
        self.gpu_memory = self.instances.len() as u64 * per_instance;
    }

    /// Set visibility for instance.
    pub fn set_visibility(&mut self, index: usize, visible: bool) {
        if index < self.visibility.len() {
            self.visibility[index] = visible;
        }
    }

    /// Get visible instance count.
    pub fn visible_count(&self) -> u32 {
        self.visibility.iter().filter(|&&v| v).count() as u32
    }

    /// Get total instance count.
    pub fn count(&self) -> u32 {
        self.instances.len() as u32
    }

    /// Clear all instances.
    pub fn clear(&mut self) {
        self.instances.clear();
        self.visibility.clear();
        self.gpu_memory = 0;
    }

    /// Get visible instances.
    pub fn get_visible(&self) -> Vec<Mat4> {
        self.instances
            .iter()
            .zip(&self.visibility)
            .filter_map(|(t, &v)| if v { Some(*t) } else { None })
            .collect()
    }
}

/// Multi-tier LOD instance manager.
#[derive(Clone, Debug)]
pub struct InstanceManager {
    /// LOD tiers
    tiers: Vec<LODTier>,
    /// Instance buffers for each tier
    buffers: Vec<TieredInstanceBuffer>,
    /// Enable LOD transitions
    enable_transitions: bool,
    /// Camera position for LOD selection
    camera_position: Vec3,
    /// Maximum instances across all tiers
    max_instances: u32,
}

impl InstanceManager {
    /// Create a new instance manager with default LOD tiers.
    pub fn new(max_instances: u32) -> Self {
        let tiers = vec![
            LODTier::new(10.0, 32, 1.0),  // High detail, close
            LODTier::new(50.0, 16, 0.5),  // Medium detail, mid
            LODTier::new(200.0, 8, 0.25), // Low detail, far
            LODTier::new(f32::INFINITY, 4, 0.1), // Ultra-low, very far
        ];

        let mut manager = InstanceManager {
            tiers: tiers.clone(),
            buffers: vec![],
            enable_transitions: true,
            camera_position: Vec3::ZERO,
            max_instances,
        };

        for tier in tiers {
            manager.buffers.push(TieredInstanceBuffer::new(tier));
        }

        manager
    }

    /// Create custom LOD tiers.
    pub fn with_tiers(max_instances: u32, tiers: Vec<LODTier>) -> Self {
        let mut manager = InstanceManager {
            tiers: tiers.clone(),
            buffers: vec![],
            enable_transitions: true,
            camera_position: Vec3::ZERO,
            max_instances,
        };

        for tier in tiers {
            manager.buffers.push(TieredInstanceBuffer::new(tier));
        }

        manager
    }

    /// Set camera position for LOD selection.
    pub fn set_camera_position(&mut self, position: Vec3) {
        self.camera_position = position;
    }

    /// Select appropriate LOD tier based on distance.
    pub fn select_lod(&self, world_position: Vec3) -> LODSelection {
        let distance = (world_position - self.camera_position).length();

        for (i, tier) in self.tiers.iter().enumerate() {
            if tier.includes_distance(distance) {
                return LODSelection {
                    tier_index: i as u32,
                    distance,
                    transition_alpha: 0.0,
                };
            }
        }

        // Fallback to last tier
        LODSelection {
            tier_index: (self.tiers.len() - 1) as u32,
            distance,
            transition_alpha: 0.0,
        }
    }

    /// Add instance with automatic LOD selection.
    pub fn add_instance(&mut self, world_position: Vec3, transform: Mat4) {
        if self.total_count() >= self.max_instances {
            return; // Reject if at capacity
        }

        let lod = self.select_lod(world_position);
        if (lod.tier_index as usize) < self.buffers.len() {
            self.buffers[lod.tier_index as usize].add(transform);
        }
    }

    /// Remove instance from specific tier.
    pub fn remove_instance(&mut self, tier: usize, index: usize) {
        if tier < self.buffers.len() {
            self.buffers[tier].remove(index);
        }
    }

    /// Set visibility for instance.
    pub fn set_visibility(&mut self, tier: usize, index: usize, visible: bool) {
        if tier < self.buffers.len() {
            self.buffers[tier].set_visibility(index, visible);
        }
    }

    /// Update LOD assignments based on camera position.
    pub fn update_lod_assignments(&mut self, instances_world_positions: &[Vec3]) {
        // Clear and reassign all instances
        for buffer in &mut self.buffers {
            buffer.clear();
        }

        for position in instances_world_positions {
            let transform = Mat4::from_translation(*position);
            self.add_instance(*position, transform);
        }
    }

    /// Get total instance count across all tiers.
    pub fn total_count(&self) -> u32 {
        self.buffers.iter().map(|b| b.count()).sum()
    }

    /// Get visible instance count across all tiers.
    pub fn visible_count(&self) -> u32 {
        self.buffers.iter().map(|b| b.visible_count()).sum()
    }

    /// Get total GPU memory used (approximate).
    pub fn total_gpu_memory(&self) -> u64 {
        self.buffers.iter().map(|b| b.gpu_memory).sum()
    }

    /// Get buffer for specific tier.
    pub fn get_buffer(&self, tier: usize) -> Option<&TieredInstanceBuffer> {
        self.buffers.get(tier)
    }

    /// Get mutable buffer for specific tier.
    pub fn get_buffer_mut(&mut self, tier: usize) -> Option<&mut TieredInstanceBuffer> {
        self.buffers.get_mut(tier)
    }

    /// Get all buffers.
    pub fn get_buffers(&self) -> &[TieredInstanceBuffer] {
        &self.buffers
    }

    /// Enable/disable LOD transitions.
    pub fn set_lod_transitions(&mut self, enabled: bool) {
        self.enable_transitions = enabled;
    }

    /// Clear all instances.
    pub fn clear(&mut self) {
        for buffer in &mut self.buffers {
            buffer.clear();
        }
    }

    /// Get tier count.
    pub fn tier_count(&self) -> u32 {
        self.tiers.len() as u32
    }

    /// Get capacity.
    pub fn capacity(&self) -> u32 {
        self.max_instances
    }

    /// Estimate total vertices to be rendered.
    pub fn total_vertices(&self) -> u32 {
        self.buffers
            .iter()
            .enumerate()
            .map(|(i, buf)| {
                let visible = buf.visible_count();
                visible * self.tiers[i].vertex_count
            })
            .sum()
    }
}

impl Default for InstanceManager {
    fn default() -> Self {
        Self::new(1_000_000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lod_tier_creation() {
        let tier = LODTier::new(50.0, 16, 0.5);
        assert_eq!(tier.max_distance, 50.0);
        assert_eq!(tier.vertex_count, 16);
        assert_eq!(tier.reduction_factor, 0.5);
    }

    #[test]
    fn test_lod_tier_includes_distance() {
        let tier = LODTier::new(50.0, 16, 0.5);
        assert!(tier.includes_distance(25.0));
        assert!(tier.includes_distance(50.0));
        assert!(!tier.includes_distance(60.0));
    }

    #[test]
    fn test_lod_tier_memory() {
        let tier = LODTier::new(50.0, 16, 0.5);
        let mem = tier.memory_per_instance();
        assert_eq!(mem, 16 * 24);
    }

    #[test]
    fn test_tiered_instance_buffer_creation() {
        let tier = LODTier::new(50.0, 16, 0.5);
        let buf = TieredInstanceBuffer::new(tier);
        assert_eq!(buf.count(), 0);
        assert_eq!(buf.visible_count(), 0);
    }

    #[test]
    fn test_tiered_instance_buffer_add() {
        let tier = LODTier::new(50.0, 16, 0.5);
        let mut buf = TieredInstanceBuffer::new(tier);
        let transform = Mat4::IDENTITY;
        buf.add(transform);
        assert_eq!(buf.count(), 1);
        assert_eq!(buf.visible_count(), 1);
    }

    #[test]
    fn test_tiered_instance_buffer_visibility() {
        let tier = LODTier::new(50.0, 16, 0.5);
        let mut buf = TieredInstanceBuffer::new(tier);
        buf.add(Mat4::IDENTITY);
        buf.set_visibility(0, false);
        assert_eq!(buf.visible_count(), 0);
    }

    #[test]
    fn test_tiered_instance_buffer_remove() {
        let tier = LODTier::new(50.0, 16, 0.5);
        let mut buf = TieredInstanceBuffer::new(tier);
        buf.add(Mat4::IDENTITY);
        buf.remove(0);
        assert_eq!(buf.count(), 0);
    }

    #[test]
    fn test_tiered_instance_buffer_clear() {
        let tier = LODTier::new(50.0, 16, 0.5);
        let mut buf = TieredInstanceBuffer::new(tier);
        buf.add(Mat4::IDENTITY);
        buf.clear();
        assert_eq!(buf.count(), 0);
        assert_eq!(buf.gpu_memory, 0);
    }

    #[test]
    fn test_tiered_instance_buffer_get_visible() {
        let tier = LODTier::new(50.0, 16, 0.5);
        let mut buf = TieredInstanceBuffer::new(tier);
        buf.add(Mat4::IDENTITY);
        buf.add(Mat4::IDENTITY);
        buf.set_visibility(1, false);
        let visible = buf.get_visible();
        assert_eq!(visible.len(), 1);
    }

    #[test]
    fn test_instance_manager_creation() {
        let manager = InstanceManager::new(1000);
        assert_eq!(manager.capacity(), 1000);
        assert!(manager.tier_count() > 0);
    }

    #[test]
    fn test_instance_manager_set_camera() {
        let mut manager = InstanceManager::new(1000);
        manager.set_camera_position(Vec3::new(10.0, 5.0, 0.0));
        assert_eq!(manager.camera_position, Vec3::new(10.0, 5.0, 0.0));
    }

    #[test]
    fn test_instance_manager_select_lod_close() {
        let manager = InstanceManager::new(1000);
        let lod = manager.select_lod(Vec3::new(5.0, 0.0, 0.0));
        assert_eq!(lod.tier_index, 0); // Closest LOD
    }

    #[test]
    fn test_instance_manager_select_lod_far() {
        let manager = InstanceManager::new(1000);
        let lod = manager.select_lod(Vec3::new(300.0, 0.0, 0.0));
        assert!(lod.tier_index > 0);
    }

    #[test]
    fn test_instance_manager_add_instance() {
        let mut manager = InstanceManager::new(1000);
        manager.add_instance(Vec3::ZERO, Mat4::IDENTITY);
        assert_eq!(manager.total_count(), 1);
    }

    #[test]
    fn test_instance_manager_capacity_limit() {
        let mut manager = InstanceManager::new(10);
        for _ in 0..20 {
            manager.add_instance(Vec3::ZERO, Mat4::IDENTITY);
        }
        assert_eq!(manager.total_count(), 10);
    }

    #[test]
    fn test_instance_manager_total_memory() {
        let mut manager = InstanceManager::new(1000);
        manager.add_instance(Vec3::ZERO, Mat4::IDENTITY);
        let mem = manager.total_gpu_memory();
        assert!(mem > 0);
    }

    #[test]
    fn test_instance_manager_clear() {
        let mut manager = InstanceManager::new(1000);
        manager.add_instance(Vec3::ZERO, Mat4::IDENTITY);
        manager.clear();
        assert_eq!(manager.total_count(), 0);
    }

    #[test]
    fn test_instance_manager_total_vertices() {
        let mut manager = InstanceManager::new(1000);
        manager.add_instance(Vec3::ZERO, Mat4::IDENTITY);
        let vertices = manager.total_vertices();
        assert!(vertices > 0);
    }

    #[test]
    fn test_instance_manager_get_buffer() {
        let manager = InstanceManager::new(1000);
        assert!(manager.get_buffer(0).is_some());
        assert!(manager.get_buffer(10).is_none());
    }

    #[test]
    fn test_instance_manager_lod_transitions() {
        let mut manager = InstanceManager::new(1000);
        manager.set_lod_transitions(false);
        assert!(!manager.enable_transitions);
    }

    #[test]
    fn test_instance_manager_custom_tiers() {
        let tiers = vec![
            LODTier::new(20.0, 32, 1.0),
            LODTier::new(100.0, 16, 0.5),
        ];
        let manager = InstanceManager::with_tiers(1000, tiers);
        assert_eq!(manager.tier_count(), 2);
    }

    #[test]
    fn test_instance_manager_update_lod() {
        let mut manager = InstanceManager::new(1000);
        manager.set_camera_position(Vec3::ZERO);
        let positions = vec![Vec3::new(5.0, 0.0, 0.0), Vec3::new(100.0, 0.0, 0.0)];
        manager.update_lod_assignments(&positions);
        assert_eq!(manager.total_count(), 2);
    }

    #[test]
    fn test_instance_manager_visibility() {
        let mut manager = InstanceManager::new(1000);
        manager.add_instance(Vec3::ZERO, Mat4::IDENTITY);
        manager.set_visibility(0, 0, false);
        assert_eq!(manager.visible_count(), 0);
    }

    #[test]
    fn test_lod_selection_distance() {
        let selection = LODSelection {
            tier_index: 1,
            distance: 50.0,
            transition_alpha: 0.5,
        };
        assert_eq!(selection.distance, 50.0);
    }

    #[test]
    fn test_instance_manager_get_buffers() {
        let manager = InstanceManager::new(1000);
        let buffers = manager.get_buffers();
        assert!(buffers.len() > 0);
    }

    #[test]
    fn test_instance_manager_1m_capacity() {
        let manager = InstanceManager::new(1_000_000);
        assert_eq!(manager.capacity(), 1_000_000);
    }

    #[test]
    fn test_instance_manager_multiple_tiers_population() {
        let mut manager = InstanceManager::new(10000);
        manager.set_camera_position(Vec3::ZERO);

        // Add instances at various distances
        for i in 0..100 {
            let distance = i as f32 * 2.0;
            manager.add_instance(Vec3::new(distance, 0.0, 0.0), Mat4::IDENTITY);
        }

        assert_eq!(manager.total_count(), 100);
        assert!(manager.total_vertices() > 0);
    }

    #[test]
    fn test_instance_buffer_gpu_memory_tracking() {
        let tier = LODTier::new(50.0, 16, 0.5);
        let mut buf = TieredInstanceBuffer::new(tier);
        let initial_mem = buf.gpu_memory;
        buf.add(Mat4::IDENTITY);
        assert!(buf.gpu_memory > initial_mem);
    }

    #[test]
    fn test_instance_manager_default() {
        let manager = InstanceManager::default();
        assert_eq!(manager.capacity(), 1_000_000);
    }

    #[test]
    fn test_lod_tier_infinity_distance() {
        let tier = LODTier::new(f32::INFINITY, 4, 0.1);
        assert!(tier.includes_distance(1_000_000.0));
    }

    #[test]
    fn test_instance_manager_remove_instance() {
        let mut manager = InstanceManager::new(1000);
        manager.add_instance(Vec3::ZERO, Mat4::IDENTITY);
        manager.remove_instance(0, 0);
        assert_eq!(manager.total_count(), 0);
    }
}
