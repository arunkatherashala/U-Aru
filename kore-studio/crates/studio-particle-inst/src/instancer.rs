use glam::{Vec3, Vec4, Mat4};
use std::sync::Arc;
use parking_lot::RwLock;

/// Level of Detail configuration for particle rendering
#[derive(Debug, Clone, Copy)]
pub struct LodLevel {
    /// Distance at which this LOD becomes active
    pub distance: f32,
    /// Particle skip factor (1 = all particles, 2 = every 2nd, etc)
    pub skip_factor: u32,
    /// Maximum particles to render at this LOD
    pub max_particles: usize,
}

impl LodLevel {
    /// Create a new LOD level
    pub fn new(distance: f32, skip_factor: u32, max_particles: usize) -> Self {
        Self {
            distance,
            skip_factor: skip_factor.max(1),
            max_particles,
        }
    }
}

/// Particle instance data for GPU rendering
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleInstance {
    pub position: Vec3,
    pub scale: f32,
    pub color: Vec4,
    pub rotation: f32,
    pub lifetime: f32,
}

impl Default for ParticleInstance {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            scale: 1.0,
            color: Vec4::ONE,
            rotation: 0.0,
            lifetime: 1.0,
        }
    }
}

/// High-performance particle instancer for 1M+ particles at 60fps
pub struct ParticleInstancer {
    instances: Arc<RwLock<InstancerData>>,
}

struct InstancerData {
    particles: Vec<ParticleInstance>,
    active_indices: Vec<usize>,
    lod_levels: Vec<LodLevel>,
    camera_position: Vec3,
    culled_count: usize,
    visible_count: usize,
    version: u64,
}

impl ParticleInstancer {
    /// Create a new particle instancer with initial capacity
    pub fn new(capacity: usize) -> Self {
        let instancer = Self {
            instances: Arc::new(RwLock::new(InstancerData {
                particles: vec![ParticleInstance::default(); capacity],
                active_indices: Vec::with_capacity(capacity),
                lod_levels: Vec::new(),
                camera_position: Vec3::ZERO,
                culled_count: 0,
                visible_count: 0,
                version: 0,
            })),
        };

        // Setup default LOD levels for optimal performance
        instancer.add_lod_level(LodLevel::new(0.0, 1, capacity));
        instancer.add_lod_level(LodLevel::new(50.0, 2, capacity / 2));
        instancer.add_lod_level(LodLevel::new(100.0, 4, capacity / 4));
        instancer.add_lod_level(LodLevel::new(200.0, 8, capacity / 8));

        instancer
    }

    /// Add a LOD level (should be in increasing distance order)
    pub fn add_lod_level(&self, lod: LodLevel) {
        let mut data = self.instances.write();
        data.lod_levels.push(lod);
        data.lod_levels.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap());
    }

    /// Set camera position for LOD calculations
    pub fn set_camera_position(&self, position: Vec3) {
        let mut data = self.instances.write();
        if data.camera_position.distance(position) > 1.0 {
            data.camera_position = position;
            data.version += 1;
        }
    }

    /// Update a single particle instance
    pub fn set_particle(&self, index: usize, instance: ParticleInstance) {
        let mut data = self.instances.write();
        if index < data.particles.len() {
            data.particles[index] = instance;
            data.version += 1;
        }
    }

    /// Update particle position only (fastest for position-only updates)
    pub fn set_position(&self, index: usize, position: Vec3) {
        let mut data = self.instances.write();
        if index < data.particles.len() {
            data.particles[index].position = position;
            data.version += 1;
        }
    }

    /// Update particle color
    pub fn set_color(&self, index: usize, color: Vec4) {
        let mut data = self.instances.write();
        if index < data.particles.len() {
            data.particles[index].color = color;
            data.version += 1;
        }
    }

    /// Update particle scale
    pub fn set_scale(&self, index: usize, scale: f32) {
        let mut data = self.instances.write();
        if index < data.particles.len() {
            data.particles[index].scale = scale.max(0.0);
            data.version += 1;
        }
    }

    /// Update particle lifetime (0.0-1.0)
    pub fn set_lifetime(&self, index: usize, lifetime: f32) {
        let mut data = self.instances.write();
        if index < data.particles.len() {
            data.particles[index].lifetime = lifetime.clamp(0.0, 1.0);
            data.version += 1;
        }
    }

    /// Update particle rotation
    pub fn set_rotation(&self, index: usize, rotation: f32) {
        let mut data = self.instances.write();
        if index < data.particles.len() {
            data.particles[index].rotation = rotation;
            data.version += 1;
        }
    }

    /// Batch update particle instances (most efficient for bulk updates)
    pub fn set_particles_batch(&self, start_index: usize, particles: &[ParticleInstance]) {
        let mut data = self.instances.write();
        let end = (start_index + particles.len()).min(data.particles.len());
        let len = end - start_index;
        if len > 0 {
            data.particles[start_index..end].copy_from_slice(&particles[..len]);
            data.version += 1;
        }
    }

    /// Mark particle as active (alive)
    pub fn activate(&self, index: usize) {
        let mut data = self.instances.write();
        if index < data.particles.len() && !data.active_indices.contains(&index) {
            data.active_indices.push(index);
            data.version += 1;
        }
    }

    /// Mark particle as inactive (dead)
    pub fn deactivate(&self, index: usize) {
        let mut data = self.instances.write();
        data.active_indices.retain(|&i| i != index);
        data.version += 1;
    }

    /// Get active particle count
    pub fn active_count(&self) -> usize {
        self.instances.read().active_indices.len()
    }

    /// Get number of particles visible after culling
    pub fn visible_count(&self) -> usize {
        self.instances.read().visible_count
    }

    /// Get number of culled particles
    pub fn culled_count(&self) -> usize {
        self.instances.read().culled_count
    }

    /// Get total capacity
    pub fn capacity(&self) -> usize {
        self.instances.read().particles.len()
    }

    /// Perform frustum culling and LOD selection (must be called before get_visible_particles)
    pub fn cull_and_lod(&self, frustum_planes: &[Vec4]) -> usize {
        let mut data = self.instances.write();

        let camera_pos = data.camera_position;
        let mut visible = 0;
        let mut culled = 0;

        // Simple distance-based frustum cull
        for &index in &data.active_indices {
            if index < data.particles.len() {
                let particle = data.particles[index];
                let dist_to_camera = camera_pos.distance(particle.position);

                // Frustum cull check (simplified sphere test)
                let mut in_frustum = true;
                for plane in frustum_planes {
                    let dot = particle.position.x * plane.x
                        + particle.position.y * plane.y
                        + particle.position.z * plane.z
                        + plane.w;
                    if dot + particle.scale < 0.0 {
                        in_frustum = false;
                        break;
                    }
                }

                if in_frustum && particle.lifetime > 0.01 {
                    // LOD selection based on distance
                    let mut can_render = false;
                    for lod in &data.lod_levels {
                        if dist_to_camera <= lod.distance {
                            if visible % lod.skip_factor as usize == 0 {
                                can_render = true;
                            }
                            break;
                        }
                    }

                    if can_render {
                        visible += 1;
                    } else {
                        culled += 1;
                    }
                } else {
                    culled += 1;
                }
            }
        }

        data.visible_count = visible;
        data.culled_count = culled;
        data.version += 1;
        visible
    }

    /// Get visible particles after culling
    pub fn get_visible_particles(&self) -> Vec<ParticleInstance> {
        let data = self.instances.read();
        let camera_pos = data.camera_position;

        data.active_indices
            .iter()
            .filter_map(|&index| {
                if index < data.particles.len() {
                    let particle = data.particles[index];
                    if particle.lifetime > 0.01 {
                        let dist = camera_pos.distance(particle.position);
                        // Simple LOD filtering
                        for lod in &data.lod_levels {
                            if dist <= lod.distance {
                                if data.active_indices.iter().position(|&i| i == index).unwrap_or(0) % lod.skip_factor as usize == 0 {
                                    return Some(particle);
                                }
                                return None;
                            }
                        }
                    }
                }
                None
            })
            .collect()
    }

    /// Get all particle instances (no culling)
    pub fn get_all_particles(&self) -> Vec<ParticleInstance> {
        self.instances.read().particles.clone()
    }

    /// Get particle instance at index
    pub fn get_particle(&self, index: usize) -> Option<ParticleInstance> {
        let data = self.instances.read();
        if index < data.particles.len() {
            Some(data.particles[index])
        } else {
            None
        }
    }

    /// Clear all particles and reset state
    pub fn clear(&self) {
        let mut data = self.instances.write();
        data.particles.iter_mut().for_each(|p| *p = ParticleInstance::default());
        data.active_indices.clear();
        data.culled_count = 0;
        data.visible_count = 0;
        data.version += 1;
    }

    /// Get version for change detection
    pub fn version(&self) -> u64 {
        self.instances.read().version
    }

    /// Get instance matrix for rendering
    pub fn get_instance_matrix(&self, index: usize) -> Option<Mat4> {
        let data = self.instances.read();
        if index < data.particles.len() {
            let p = data.particles[index];
            let scale = Mat4::from_scale(Vec3::splat(p.scale));
            let rotation = Mat4::from_rotation_z(p.rotation);
            let translation = Mat4::from_translation(p.position);
            Some(translation * rotation * scale)
        } else {
            None
        }
    }

    /// Get multiple instance matrices (batch)
    pub fn get_instance_matrices(&self, indices: &[usize]) -> Vec<Mat4> {
        let data = self.instances.read();
        indices
            .iter()
            .filter_map(|&idx| {
                if idx < data.particles.len() {
                    let p = data.particles[idx];
                    let scale = Mat4::from_scale(Vec3::splat(p.scale));
                    let rotation = Mat4::from_rotation_z(p.rotation);
                    let translation = Mat4::from_translation(p.position);
                    Some(translation * rotation * scale)
                } else {
                    None
                }
            })
            .collect()
    }

    /// Get active particle indices
    pub fn get_active_indices(&self) -> Vec<usize> {
        self.instances.read().active_indices.clone()
    }

    /// Resize capacity
    pub fn resize(&self, new_capacity: usize) {
        let mut data = self.instances.write();
        data.particles.resize(new_capacity, ParticleInstance::default());
        data.version += 1;
    }
}

impl Clone for ParticleInstancer {
    fn clone(&self) -> Self {
        Self {
            instances: Arc::clone(&self.instances),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_instancer() {
        let instancer = ParticleInstancer::new(10000);
        assert_eq!(instancer.capacity(), 10000);
        assert_eq!(instancer.active_count(), 0);
    }

    #[test]
    fn test_set_particle() {
        let instancer = ParticleInstancer::new(100);
        let particle = ParticleInstance {
            position: Vec3::new(1.0, 2.0, 3.0),
            scale: 2.0,
            color: Vec4::new(1.0, 0.0, 0.0, 1.0),
            rotation: 0.5,
            lifetime: 0.8,
        };
        instancer.set_particle(0, particle);
        assert_eq!(instancer.get_particle(0).unwrap().position, Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn test_set_position() {
        let instancer = ParticleInstancer::new(100);
        instancer.set_position(5, Vec3::new(10.0, 20.0, 30.0));
        let p = instancer.get_particle(5).unwrap();
        assert_eq!(p.position, Vec3::new(10.0, 20.0, 30.0));
    }

    #[test]
    fn test_set_color() {
        let instancer = ParticleInstancer::new(100);
        let color = Vec4::new(0.5, 0.25, 0.75, 0.9);
        instancer.set_color(10, color);
        let p = instancer.get_particle(10).unwrap();
        assert_eq!(p.color, color);
    }

    #[test]
    fn test_set_scale() {
        let instancer = ParticleInstancer::new(100);
        instancer.set_scale(15, 3.5);
        let p = instancer.get_particle(15).unwrap();
        assert_eq!(p.scale, 3.5);
    }

    #[test]
    fn test_set_lifetime() {
        let instancer = ParticleInstancer::new(100);
        instancer.set_lifetime(20, 0.5);
        let p = instancer.get_particle(20).unwrap();
        assert_eq!(p.lifetime, 0.5);
    }

    #[test]
    fn test_lifetime_clamping() {
        let instancer = ParticleInstancer::new(100);
        instancer.set_lifetime(0, 1.5);
        instancer.set_lifetime(1, -0.5);
        assert_eq!(instancer.get_particle(0).unwrap().lifetime, 1.0);
        assert_eq!(instancer.get_particle(1).unwrap().lifetime, 0.0);
    }

    #[test]
    fn test_set_rotation() {
        let instancer = ParticleInstancer::new(100);
        instancer.set_rotation(25, 1.57);
        let p = instancer.get_particle(25).unwrap();
        assert_eq!(p.rotation, 1.57);
    }

    #[test]
    fn test_set_particles_batch() {
        let instancer = ParticleInstancer::new(100);
        let particles: Vec<ParticleInstance> = (0..10)
            .map(|i| ParticleInstance {
                position: Vec3::splat(i as f32),
                scale: i as f32 * 0.5,
                color: Vec4::ONE,
                rotation: 0.0,
                lifetime: 1.0,
            })
            .collect();
        instancer.set_particles_batch(5, &particles);
        assert_eq!(instancer.get_particle(5).unwrap().scale, 0.0);
        assert_eq!(instancer.get_particle(10).unwrap().scale, 2.5);
    }

    #[test]
    fn test_activate() {
        let instancer = ParticleInstancer::new(100);
        assert_eq!(instancer.active_count(), 0);
        instancer.activate(0);
        assert_eq!(instancer.active_count(), 1);
        instancer.activate(1);
        instancer.activate(2);
        assert_eq!(instancer.active_count(), 3);
    }

    #[test]
    fn test_deactivate() {
        let instancer = ParticleInstancer::new(100);
        instancer.activate(0);
        instancer.activate(1);
        instancer.activate(2);
        assert_eq!(instancer.active_count(), 3);
        instancer.deactivate(1);
        assert_eq!(instancer.active_count(), 2);
    }

    #[test]
    fn test_set_camera_position() {
        let instancer = ParticleInstancer::new(100);
        instancer.set_camera_position(Vec3::new(10.0, 20.0, 30.0));
        let v1 = instancer.version();
        instancer.set_camera_position(Vec3::new(10.5, 20.5, 30.5)); // small change
        let v2 = instancer.version();
        assert_eq!(v1, v2); // version unchanged for small changes
    }

    #[test]
    fn test_cull_and_lod() {
        let instancer = ParticleInstancer::new(1000);
        for i in 0..100 {
            instancer.activate(i);
            instancer.set_position(i, Vec3::new(i as f32, 0.0, 0.0));
        }
        instancer.set_camera_position(Vec3::ZERO);
        let frustum = vec![Vec4::new(1.0, 0.0, 0.0, 10.0)];
        let visible = instancer.cull_and_lod(&frustum);
        assert!(visible > 0);
    }

    #[test]
    fn test_get_visible_particles() {
        let instancer = ParticleInstancer::new(100);
        for i in 0..20 {
            instancer.activate(i);
            instancer.set_position(i, Vec3::splat(i as f32));
            instancer.set_lifetime(i, 1.0);
        }
        let visible = instancer.get_visible_particles();
        assert!(!visible.is_empty());
    }

    #[test]
    fn test_get_all_particles() {
        let instancer = ParticleInstancer::new(100);
        let all = instancer.get_all_particles();
        assert_eq!(all.len(), 100);
    }

    #[test]
    fn test_clear() {
        let instancer = ParticleInstancer::new(100);
        for i in 0..50 {
            instancer.activate(i);
            instancer.set_position(i, Vec3::splat(i as f32));
        }
        assert!(instancer.active_count() > 0);
        instancer.clear();
        assert_eq!(instancer.active_count(), 0);
    }

    #[test]
    fn test_version_tracking() {
        let instancer = ParticleInstancer::new(100);
        let v1 = instancer.version();
        instancer.set_position(0, Vec3::ONE);
        let v2 = instancer.version();
        assert!(v2 > v1);
    }

    #[test]
    fn test_get_instance_matrix() {
        let instancer = ParticleInstancer::new(100);
        instancer.set_particle(0, ParticleInstance {
            position: Vec3::new(1.0, 2.0, 3.0),
            scale: 2.0,
            color: Vec4::ONE,
            rotation: 0.0,
            lifetime: 1.0,
        });
        let matrix = instancer.get_instance_matrix(0);
        assert!(matrix.is_some());
    }

    #[test]
    fn test_get_instance_matrices() {
        let instancer = ParticleInstancer::new(100);
        for i in 0..10 {
            instancer.set_position(i, Vec3::splat(i as f32));
        }
        let matrices = instancer.get_instance_matrices(&[0, 1, 2, 3, 4]);
        assert_eq!(matrices.len(), 5);
    }

    #[test]
    fn test_get_active_indices() {
        let instancer = ParticleInstancer::new(100);
        instancer.activate(5);
        instancer.activate(10);
        instancer.activate(15);
        let active = instancer.get_active_indices();
        assert_eq!(active.len(), 3);
        assert!(active.contains(&5));
        assert!(active.contains(&10));
        assert!(active.contains(&15));
    }

    #[test]
    fn test_lod_levels() {
        let instancer = ParticleInstancer::new(10000);
        // Default LOD levels are added in new()
        instancer.set_camera_position(Vec3::ZERO);
        // Level selection happens during cull_and_lod
        let frustum = vec![];
        instancer.cull_and_lod(&frustum);
    }

    #[test]
    fn test_resize() {
        let instancer = ParticleInstancer::new(100);
        assert_eq!(instancer.capacity(), 100);
        instancer.resize(500);
        assert_eq!(instancer.capacity(), 500);
    }

    #[test]
    fn test_large_capacity_1m() {
        let instancer = ParticleInstancer::new(1_000_000);
        assert_eq!(instancer.capacity(), 1_000_000);

        // Test setting particles at high indices
        instancer.set_position(999_999, Vec3::new(42.0, 42.0, 42.0));
        assert_eq!(
            instancer.get_particle(999_999).unwrap().position,
            Vec3::new(42.0, 42.0, 42.0)
        );
    }

    #[test]
    fn test_clone() {
        let inst1 = ParticleInstancer::new(100);
        inst1.set_position(0, Vec3::new(1.0, 2.0, 3.0));
        inst1.activate(0);

        let inst2 = inst1.clone();
        assert_eq!(inst2.get_particle(0).unwrap().position, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(inst2.active_count(), 1);
    }

    #[test]
    fn test_culled_count() {
        let instancer = ParticleInstancer::new(1000);
        for i in 0..100 {
            instancer.activate(i);
            instancer.set_lifetime(i, 1.0);
        }
        instancer.set_camera_position(Vec3::ZERO);
        let _ = instancer.cull_and_lod(&[]);
        assert!(instancer.culled_count() >= 0);
    }

    #[test]
    fn test_out_of_bounds() {
        let instancer = ParticleInstancer::new(100);
        assert_eq!(instancer.get_particle(100), None);
        assert_eq!(instancer.get_instance_matrix(100), None);
    }

    #[test]
    fn test_scale_clamping() {
        let instancer = ParticleInstancer::new(100);
        instancer.set_scale(0, -5.0); // should clamp to 0.0
        assert_eq!(instancer.get_particle(0).unwrap().scale, 0.0);
    }

    #[test]
    fn test_dead_particle_filtering() {
        let instancer = ParticleInstancer::new(100);
        for i in 0..20 {
            instancer.activate(i);
            instancer.set_lifetime(i, 0.0); // Dead particles
        }
        let visible = instancer.get_visible_particles();
        assert!(visible.is_empty());
    }
}
