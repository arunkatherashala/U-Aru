//! GPU instancing for rendering millions of particles efficiently.
//!
//! Implements instance buffer management with per-instance variation,
//! frustum culling, and LOD support for large-scale particle rendering.

use glam::{Vec3, Vec4, Mat4};

/// Per-instance rendering data.
#[derive(Clone, Debug, Copy)]
pub struct InstanceData {
    pub position: Vec3,
    pub scale: f32,
    pub rotation: Vec3,
    pub color: Vec4,
    pub uv_offset: Vec3,
    pub _pad: f32,
}

impl InstanceData {
    /// Creates new instance data.
    pub fn new(position: Vec3, scale: f32, color: Vec4) -> Self {
        Self {
            position,
            scale,
            rotation: Vec3::ZERO,
            color,
            uv_offset: Vec3::ZERO,
            _pad: 0.0,
        }
    }

    /// Computes model matrix for this instance.
    pub fn matrix(&self) -> Mat4 {
        let translation = Mat4::from_translation(self.position);
        let scale_mat = Mat4::from_scale(Vec3::splat(self.scale));
        // Simplified rotation (assumes rotation is applied externally)
        translation * scale_mat
    }

    /// Sets rotation.
    pub fn with_rotation(mut self, rotation: Vec3) -> Self {
        self.rotation = rotation;
        self
    }

    /// Sets UV offset for texture variation.
    pub fn with_uv_offset(mut self, offset: Vec3) -> Self {
        self.uv_offset = offset;
        self
    }
}

/// GPU instance buffer management.
#[derive(Clone, Debug)]
pub struct InstanceBuffer {
    pub instances: Vec<InstanceData>,
    pub dirty: bool,
    pub max_instances: usize,
}

impl InstanceBuffer {
    /// Creates a new instance buffer.
    pub fn new(max_instances: usize) -> Self {
        Self {
            instances: Vec::with_capacity(max_instances),
            dirty: true,
            max_instances,
        }
    }

    /// Adds an instance.
    pub fn add(&mut self, instance: InstanceData) -> bool {
        if self.instances.len() < self.max_instances {
            self.instances.push(instance);
            self.dirty = true;
            true
        } else {
            false
        }
    }

    /// Clears all instances.
    pub fn clear(&mut self) {
        self.instances.clear();
        self.dirty = true;
    }

    /// Updates an instance.
    pub fn update(&mut self, index: usize, instance: InstanceData) {
        if index < self.instances.len() {
            self.instances[index] = instance;
            self.dirty = true;
        }
    }

    /// Gets instance count.
    pub fn count(&self) -> usize {
        self.instances.len()
    }

    /// Marks buffer as uploaded to GPU (not dirty).
    pub fn mark_uploaded(&mut self) {
        self.dirty = false;
    }

    /// Gets all instances.
    pub fn get_instances(&self) -> &[InstanceData] {
        &self.instances
    }

    /// Gets mutable instances.
    pub fn get_mut_instances(&mut self) -> &mut [InstanceData] {
        &mut self.instances
    }

    /// Checks if buffer needs update.
    pub fn needs_update(&self) -> bool {
        self.dirty
    }
}

/// Frustum for culling.
#[derive(Clone, Debug)]
pub struct Frustum {
    pub position: Vec3,
    pub forward: Vec3,
    pub fov: f32,
    pub near: f32,
    pub far: f32,
    pub aspect: f32,
}

impl Frustum {
    /// Creates a new frustum.
    pub fn new(position: Vec3, forward: Vec3, fov: f32, aspect: f32) -> Self {
        Self {
            position,
            forward: forward.normalize(),
            fov,
            near: 0.1,
            far: 1000.0,
            aspect,
        }
    }

    /// Checks if a sphere is in frustum.
    pub fn contains_sphere(&self, center: Vec3, radius: f32) -> bool {
        let to_sphere = center - self.position;
        let dist = to_sphere.dot(self.forward);

        // Check near/far planes
        if dist - radius > self.far || dist + radius < self.near {
            return false;
        }

        // Check FOV cone (simplified)
        let perpendicular = (to_sphere - self.forward * dist).length();
        let cone_radius = (self.fov.to_radians() / 2.0).tan() * dist;

        perpendicular < cone_radius + radius
    }

    /// Gets visible instances from a buffer.
    pub fn cull(&self, buffer: &InstanceBuffer) -> Vec<usize> {
        let mut visible = Vec::new();
        for (i, instance) in buffer.get_instances().iter().enumerate() {
            if self.contains_sphere(instance.position, instance.scale) {
                visible.push(i);
            }
        }
        visible
    }
}

/// Advanced instancing system with frustum culling and LOD.
#[derive(Clone, Debug)]
pub struct InstancingSystem {
    pub buffers: Vec<InstanceBuffer>,
    pub frustum: Option<Frustum>,
    pub culling_enabled: bool,
    pub lod_distance: f32,
}

impl InstancingSystem {
    /// Creates a new instancing system.
    pub fn new(buffer_count: usize, max_per_buffer: usize) -> Self {
        let mut buffers = Vec::with_capacity(buffer_count);
        for _ in 0..buffer_count {
            buffers.push(InstanceBuffer::new(max_per_buffer));
        }
        Self {
            buffers,
            frustum: None,
            culling_enabled: true,
            lod_distance: 10.0,
        }
    }

    /// Adds an instance to the first available buffer.
    pub fn add_instance(&mut self, instance: InstanceData) -> bool {
        for buffer in &mut self.buffers {
            if buffer.add(instance) {
                return true;
            }
        }
        false
    }

    /// Clears all instances.
    pub fn clear(&mut self) {
        for buffer in &mut self.buffers {
            buffer.clear();
        }
    }

    /// Sets frustum for culling.
    pub fn set_frustum(&mut self, frustum: Frustum) {
        self.frustum = Some(frustum);
    }

    /// Gets visible instance count with culling.
    pub fn visible_count(&self) -> usize {
        if let Some(frustum) = &self.frustum {
            self.buffers
                .iter()
                .map(|b| frustum.cull(b).len())
                .sum()
        } else {
            self.buffers.iter().map(|b| b.count()).sum()
        }
    }

    /// Gets total instance count.
    pub fn total_count(&self) -> usize {
        self.buffers.iter().map(|b| b.count()).sum()
    }

    /// Gets buffer count.
    pub fn buffer_count(&self) -> usize {
        self.buffers.len()
    }

    /// Updates an instance in a specific buffer.
    pub fn update_instance(&mut self, buffer_idx: usize, instance_idx: usize, instance: InstanceData) {
        if buffer_idx < self.buffers.len() {
            self.buffers[buffer_idx].update(instance_idx, instance);
        }
    }

    /// Gets all buffers.
    pub fn get_buffers(&self) -> &[InstanceBuffer] {
        &self.buffers
    }

    /// Gets mutable buffers.
    pub fn get_mut_buffers(&mut self) -> &mut [InstanceBuffer] {
        &mut self.buffers
    }

    /// Checks if any buffer needs update.
    pub fn needs_update(&self) -> bool {
        self.buffers.iter().any(|b| b.needs_update())
    }

    /// Marks all buffers as uploaded.
    pub fn mark_uploaded(&mut self) {
        for buffer in &mut self.buffers {
            buffer.mark_uploaded();
        }
    }

    /// Applies LOD-based culling.
    pub fn apply_lod_culling(&mut self, camera_pos: Vec3) {
        for buffer in &mut self.buffers {
            let mut culled_instances = Vec::new();
            for instance in buffer.get_instances() {
                let dist = (instance.position - camera_pos).length();
                if dist < self.lod_distance {
                    culled_instances.push(*instance);
                }
            }
            buffer.instances = culled_instances;
            buffer.dirty = true;
        }
    }

    /// Computes statistics.
    pub fn stats(&self) -> (usize, usize, usize) {
        let total = self.total_count();
        let visible = self.visible_count();
        let buffers = self.buffer_count();
        (total, visible, buffers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_instance_data_creation() {
        let instance = InstanceData::new(Vec3::new(1.0, 2.0, 3.0), 2.0, Vec4::new(1.0, 0.0, 0.0, 1.0));
        assert_eq!(instance.position, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(instance.scale, 2.0);
    }

    #[test]
    fn test_instance_data_matrix() {
        let instance = InstanceData::new(Vec3::new(1.0, 2.0, 3.0), 2.0, Vec4::ONE);
        let mat = instance.matrix();
        // Check translation component
        assert_eq!(mat.w_axis, Vec4::new(1.0, 2.0, 3.0, 1.0));
    }

    #[test]
    fn test_instance_data_with_rotation() {
        let instance = InstanceData::new(Vec3::ZERO, 1.0, Vec4::ONE);
        let rotated = instance.with_rotation(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(rotated.rotation, Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn test_instance_data_with_uv_offset() {
        let instance = InstanceData::new(Vec3::ZERO, 1.0, Vec4::ONE);
        let with_uv = instance.with_uv_offset(Vec3::new(0.5, 0.5, 0.0));
        assert_eq!(with_uv.uv_offset, Vec3::new(0.5, 0.5, 0.0));
    }

    #[test]
    fn test_instance_buffer_creation() {
        let buffer = InstanceBuffer::new(100);
        assert_eq!(buffer.max_instances, 100);
        assert_eq!(buffer.count(), 0);
    }

    #[test]
    fn test_instance_buffer_add() {
        let mut buffer = InstanceBuffer::new(100);
        let instance = InstanceData::new(Vec3::ZERO, 1.0, Vec4::ONE);
        assert!(buffer.add(instance));
        assert_eq!(buffer.count(), 1);
    }

    #[test]
    fn test_instance_buffer_at_capacity() {
        let mut buffer = InstanceBuffer::new(2);
        let instance = InstanceData::new(Vec3::ZERO, 1.0, Vec4::ONE);
        assert!(buffer.add(instance));
        assert!(buffer.add(instance));
        assert!(!buffer.add(instance));
    }

    #[test]
    fn test_instance_buffer_clear() {
        let mut buffer = InstanceBuffer::new(100);
        let instance = InstanceData::new(Vec3::ZERO, 1.0, Vec4::ONE);
        buffer.add(instance);
        assert_eq!(buffer.count(), 1);
        buffer.clear();
        assert_eq!(buffer.count(), 0);
    }

    #[test]
    fn test_instance_buffer_update() {
        let mut buffer = InstanceBuffer::new(100);
        let instance1 = InstanceData::new(Vec3::ZERO, 1.0, Vec4::ONE);
        buffer.add(instance1);
        let instance2 = InstanceData::new(Vec3::ONE, 2.0, Vec4::new(0.0, 1.0, 0.0, 1.0));
        buffer.update(0, instance2);
        assert_eq!(buffer.get_instances()[0].position, Vec3::ONE);
    }

    #[test]
    fn test_instance_buffer_dirty_flag() {
        let mut buffer = InstanceBuffer::new(100);
        assert!(buffer.needs_update());
        buffer.mark_uploaded();
        assert!(!buffer.needs_update());
        let instance = InstanceData::new(Vec3::ZERO, 1.0, Vec4::ONE);
        buffer.add(instance);
        assert!(buffer.needs_update());
    }

    #[test]
    fn test_frustum_creation() {
        let frustum = Frustum::new(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0), 60.0, 16.0 / 9.0);
        assert_eq!(frustum.fov, 60.0);
    }

    #[test]
    fn test_frustum_contains_sphere_inside() {
        let frustum = Frustum::new(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0), 60.0, 1.0);
        let contains = frustum.contains_sphere(Vec3::new(0.0, 0.0, -5.0), 1.0);
        assert!(contains);
    }

    #[test]
    fn test_frustum_contains_sphere_behind() {
        let frustum = Frustum::new(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0), 60.0, 1.0);
        let contains = frustum.contains_sphere(Vec3::new(0.0, 0.0, 5.0), 0.1);
        // Should be false (behind camera)
        assert!(!contains);
    }

    #[test]
    fn test_frustum_cull() {
        let mut buffer = InstanceBuffer::new(100);
        for i in 0..10 {
            let pos = Vec3::new(0.0, 0.0, -(i as f32 + 1.0));
            buffer.add(InstanceData::new(pos, 0.5, Vec4::ONE));
        }
        let frustum = Frustum::new(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0), 60.0, 1.0);
        let visible = frustum.cull(&buffer);
        assert!(visible.len() > 0);
    }

    #[test]
    fn test_instancing_system_creation() {
        let system = InstancingSystem::new(4, 100);
        assert_eq!(system.buffer_count(), 4);
        assert_eq!(system.total_count(), 0);
    }

    #[test]
    fn test_instancing_system_add_instance() {
        let mut system = InstancingSystem::new(1, 100);
        let instance = InstanceData::new(Vec3::ZERO, 1.0, Vec4::ONE);
        assert!(system.add_instance(instance));
        assert_eq!(system.total_count(), 1);
    }

    #[test]
    fn test_instancing_system_clear() {
        let mut system = InstancingSystem::new(1, 100);
        let instance = InstanceData::new(Vec3::ZERO, 1.0, Vec4::ONE);
        system.add_instance(instance);
        assert_eq!(system.total_count(), 1);
        system.clear();
        assert_eq!(system.total_count(), 0);
    }

    #[test]
    fn test_instancing_system_set_frustum() {
        let mut system = InstancingSystem::new(1, 100);
        let frustum = Frustum::new(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0), 60.0, 1.0);
        system.set_frustum(frustum);
        assert!(system.frustum.is_some());
    }

    #[test]
    fn test_instancing_system_visible_count() {
        let mut system = InstancingSystem::new(1, 100);
        for i in 0..10 {
            let pos = Vec3::new(0.0, 0.0, -(i as f32 + 1.0));
            system.add_instance(InstanceData::new(pos, 0.5, Vec4::ONE));
        }
        let frustum = Frustum::new(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0), 60.0, 1.0);
        system.set_frustum(frustum);
        let visible = system.visible_count();
        assert!(visible > 0);
        assert!(visible <= 10);
    }

    #[test]
    fn test_instancing_system_large_count() {
        let mut system = InstancingSystem::new(10, 10000);
        for i in 0..100000 {
            let pos = Vec3::new((i as f32).sin(), (i as f32).cos(), -(i as f32 % 100.0));
            if !system.add_instance(InstanceData::new(pos, 1.0, Vec4::ONE)) {
                break;
            }
        }
        assert!(system.total_count() > 50000);
    }

    #[test]
    fn test_instancing_system_lod_culling() {
        let mut system = InstancingSystem::new(1, 100);
        system.lod_distance = 5.0;
        for i in 0..20 {
            let pos = Vec3::new(0.0, 0.0, -(i as f32 + 1.0));
            system.add_instance(InstanceData::new(pos, 1.0, Vec4::ONE));
        }
        system.apply_lod_culling(Vec3::ZERO);
        // Should have fewer instances after LOD culling
        assert!(system.total_count() < 20);
    }

    #[test]
    fn test_instancing_system_stats() {
        let mut system = InstancingSystem::new(2, 50);
        for i in 0..75 {
            let pos = Vec3::new((i as f32).sin(), 0.0, -(i as f32));
            system.add_instance(InstanceData::new(pos, 1.0, Vec4::ONE));
        }
        let (total, _visible, buffers) = system.stats();
        assert_eq!(total, 75);
        assert_eq!(buffers, 2);
    }

    #[test]
    fn test_instancing_system_needs_update() {
        let mut system = InstancingSystem::new(1, 100);
        assert!(system.needs_update());
        system.mark_uploaded();
        assert!(!system.needs_update());
        let instance = InstanceData::new(Vec3::ZERO, 1.0, Vec4::ONE);
        system.add_instance(instance);
        assert!(system.needs_update());
    }
}
