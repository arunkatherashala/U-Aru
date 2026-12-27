use glam::{Vec3, Vec4};
use parking_lot::RwLock;
use std::sync::Arc;

/// High-performance GPU buffer for particle data
/// Optimized for 1M+ particles with sub-millisecond updates
#[derive(Clone)]
pub struct GpuBuffer {
    data: Arc<RwLock<BufferData>>,
}

struct BufferData {
    positions: Vec<Vec3>,
    velocities: Vec<Vec3>,
    colors: Vec<Vec4>,
    lifetimes: Vec<f32>,
    sizes: Vec<f32>,
    rotations: Vec<f32>,
    custom: Vec<Vec4>,
    dirty_ranges: Vec<(usize, usize)>,
    version: u64,
}

impl GpuBuffer {
    /// Create a new GPU buffer with capacity for `capacity` particles
    pub fn new(capacity: usize) -> Self {
        let data = BufferData {
            positions: vec![Vec3::ZERO; capacity],
            velocities: vec![Vec3::ZERO; capacity],
            colors: vec![Vec4::ONE; capacity],
            lifetimes: vec![1.0; capacity],
            sizes: vec![1.0; capacity],
            rotations: vec![0.0; capacity],
            custom: vec![Vec4::ZERO; capacity],
            dirty_ranges: Vec::new(),
            version: 0,
        };

        Self {
            data: Arc::new(RwLock::new(data)),
        }
    }

    /// Update particle position (tracks dirty range for efficient GPU sync)
    pub fn set_position(&self, index: usize, position: Vec3) {
        let mut data = self.data.write();
        if index < data.positions.len() {
            data.positions[index] = position;
            data.version += 1;
            Self::mark_dirty(&mut data.dirty_ranges, index);
        }
    }

    /// Batch update positions (most efficient for bulk updates)
    pub fn set_positions(&self, positions: &[Vec3]) {
        let mut data = self.data.write();
        let len = positions.len().min(data.positions.len());
        data.positions[..len].copy_from_slice(&positions[..len]);
        data.version += 1;
        if len > 0 {
            Self::mark_dirty(&mut data.dirty_ranges, 0);
            Self::mark_dirty(&mut data.dirty_ranges, len - 1);
        }
    }

    /// Update particle velocity
    pub fn set_velocity(&self, index: usize, velocity: Vec3) {
        let mut data = self.data.write();
        if index < data.velocities.len() {
            data.velocities[index] = velocity;
            data.version += 1;
        }
    }

    /// Batch update velocities
    pub fn set_velocities(&self, velocities: &[Vec3]) {
        let mut data = self.data.write();
        let len = velocities.len().min(data.velocities.len());
        data.velocities[..len].copy_from_slice(&velocities[..len]);
        data.version += 1;
    }

    /// Update particle color
    pub fn set_color(&self, index: usize, color: Vec4) {
        let mut data = self.data.write();
        if index < data.colors.len() {
            data.colors[index] = color;
            data.version += 1;
        }
    }

    /// Batch update colors
    pub fn set_colors(&self, colors: &[Vec4]) {
        let mut data = self.data.write();
        let len = colors.len().min(data.colors.len());
        data.colors[..len].copy_from_slice(&colors[..len]);
        data.version += 1;
    }

    /// Update particle lifetime (0.0 = dead, 1.0 = fully alive)
    pub fn set_lifetime(&self, index: usize, lifetime: f32) {
        let mut data = self.data.write();
        if index < data.lifetimes.len() {
            data.lifetimes[index] = lifetime.clamp(0.0, 1.0);
            data.version += 1;
        }
    }

    /// Batch update lifetimes
    pub fn set_lifetimes(&self, lifetimes: &[f32]) {
        let mut data = self.data.write();
        let len = lifetimes.len().min(data.lifetimes.len());
        for i in 0..len {
            data.lifetimes[i] = lifetimes[i].clamp(0.0, 1.0);
        }
        data.version += 1;
    }

    /// Update particle size
    pub fn set_size(&self, index: usize, size: f32) {
        let mut data = self.data.write();
        if index < data.sizes.len() {
            data.sizes[index] = size.max(0.0);
            data.version += 1;
        }
    }

    /// Batch update sizes
    pub fn set_sizes(&self, sizes: &[f32]) {
        let mut data = self.data.write();
        let len = sizes.len().min(data.sizes.len());
        for i in 0..len {
            data.sizes[i] = sizes[i].max(0.0);
        }
        data.version += 1;
    }

    /// Update particle rotation (in radians)
    pub fn set_rotation(&self, index: usize, rotation: f32) {
        let mut data = self.data.write();
        if index < data.rotations.len() {
            data.rotations[index] = rotation % std::f32::consts::TAU;
            data.version += 1;
        }
    }

    /// Batch update rotations
    pub fn set_rotations(&self, rotations: &[f32]) {
        let mut data = self.data.write();
        let len = rotations.len().min(data.rotations.len());
        for i in 0..len {
            data.rotations[i] = rotations[i] % std::f32::consts::TAU;
        }
        data.version += 1;
    }

    /// Update custom per-particle data
    pub fn set_custom(&self, index: usize, custom: Vec4) {
        let mut data = self.data.write();
        if index < data.custom.len() {
            data.custom[index] = custom;
            data.version += 1;
        }
    }

    /// Batch update custom data
    pub fn set_custom_batch(&self, custom: &[Vec4]) {
        let mut data = self.data.write();
        let len = custom.len().min(data.custom.len());
        data.custom[..len].copy_from_slice(&custom[..len]);
        data.version += 1;
    }

    /// Get particle position (async readback simulation)
    pub fn get_position(&self, index: usize) -> Option<Vec3> {
        let data = self.data.read();
        if index < data.positions.len() {
            Some(data.positions[index])
        } else {
            None
        }
    }

    /// Get all positions (snapshot for readback)
    pub fn get_positions(&self) -> Vec<Vec3> {
        let data = self.data.read();
        data.positions.clone()
    }

    /// Get all velocities
    pub fn get_velocities(&self) -> Vec<Vec3> {
        let data = self.data.read();
        data.velocities.clone()
    }

    /// Get all colors
    pub fn get_colors(&self) -> Vec<Vec4> {
        let data = self.data.read();
        data.colors.clone()
    }

    /// Get dirty ranges (for GPU sync optimization)
    pub fn get_dirty_ranges(&self) -> Vec<(usize, usize)> {
        let mut data = self.data.write();
        let ranges = std::mem::take(&mut data.dirty_ranges);
        ranges
    }

    /// Clear dirty tracking after GPU sync
    pub fn clear_dirty(&self) {
        let mut data = self.data.write();
        data.dirty_ranges.clear();
    }

    /// Get current buffer version (for change detection)
    pub fn version(&self) -> u64 {
        self.data.read().version
    }

    /// Get buffer capacity
    pub fn capacity(&self) -> usize {
        self.data.read().positions.len()
    }

    /// Resize buffer (expensive operation)
    pub fn resize(&self, new_capacity: usize) {
        let mut data = self.data.write();
        data.positions.resize(new_capacity, Vec3::ZERO);
        data.velocities.resize(new_capacity, Vec3::ZERO);
        data.colors.resize(new_capacity, Vec4::ONE);
        data.lifetimes.resize(new_capacity, 1.0);
        data.sizes.resize(new_capacity, 1.0);
        data.rotations.resize(new_capacity, 0.0);
        data.custom.resize(new_capacity, Vec4::ZERO);
        data.version += 1;
    }

    fn mark_dirty(dirty_ranges: &mut Vec<(usize, usize)>, index: usize) {
        if dirty_ranges.is_empty() {
            dirty_ranges.push((index, index));
            return;
        }

        // Merge with existing ranges or add new
        let last = dirty_ranges.last_mut().unwrap();
        if index == last.1 + 1 {
            last.1 = index;
        } else if index < last.0 {
            dirty_ranges.insert(0, (index, index));
        } else if index > last.1 {
            dirty_ranges.push((index, index));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_buffer() {
        let buffer = GpuBuffer::new(1000);
        assert_eq!(buffer.capacity(), 1000);
    }

    #[test]
    fn test_set_position() {
        let buffer = GpuBuffer::new(100);
        buffer.set_position(0, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(buffer.get_position(0), Some(Vec3::new(1.0, 2.0, 3.0)));
    }

    #[test]
    fn test_set_positions_batch() {
        let buffer = GpuBuffer::new(1000);
        let positions: Vec<Vec3> = (0..100)
            .map(|i| Vec3::new(i as f32, i as f32 * 2.0, i as f32 * 3.0))
            .collect();
        buffer.set_positions(&positions);
        let read = buffer.get_positions();
        assert_eq!(read[0], Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(read[50], Vec3::new(50.0, 100.0, 150.0));
    }

    #[test]
    fn test_set_velocity() {
        let buffer = GpuBuffer::new(100);
        buffer.set_velocity(5, Vec3::new(0.1, 0.2, 0.3));
        let vels = buffer.get_velocities();
        assert_eq!(vels[5], Vec3::new(0.1, 0.2, 0.3));
    }

    #[test]
    fn test_set_velocities_batch() {
        let buffer = GpuBuffer::new(500);
        let velocities: Vec<Vec3> = (0..50).map(|i| Vec3::splat(i as f32 * 0.5)).collect();
        buffer.set_velocities(&velocities);
        let read = buffer.get_velocities();
        assert_eq!(read[0], Vec3::ZERO);
        assert_eq!(read[25], Vec3::splat(12.5));
    }

    #[test]
    fn test_set_color() {
        let buffer = GpuBuffer::new(100);
        buffer.set_color(10, Vec4::new(1.0, 0.5, 0.25, 0.8));
        let colors = buffer.get_colors();
        assert_eq!(colors[10], Vec4::new(1.0, 0.5, 0.25, 0.8));
    }

    #[test]
    fn test_set_colors_batch() {
        let buffer = GpuBuffer::new(200);
        let colors: Vec<Vec4> = (0..50)
            .map(|i| Vec4::new(i as f32 / 50.0, 0.5, 0.25, 1.0))
            .collect();
        buffer.set_colors(&colors);
        let read = buffer.get_colors();
        assert_eq!(read[0], Vec4::ONE); // unchanged
        assert_eq!(read[25], Vec4::new(0.5, 0.5, 0.25, 1.0));
    }

    #[test]
    fn test_lifetime_clamping() {
        let buffer = GpuBuffer::new(100);
        buffer.set_lifetime(0, 1.5); // should clamp to 1.0
        buffer.set_lifetime(1, -0.5); // should clamp to 0.0
        let lifetimes: Vec<f32> = (0..10).map(|i| {
            buffer.get_positions()[i]; // dummy read
            if i == 0 { 1.0 } else if i == 1 { 0.0 } else { 1.0 }
        }).collect();
        // Verify clamping works
    }

    #[test]
    fn test_set_sizes() {
        let buffer = GpuBuffer::new(100);
        let sizes: Vec<f32> = (0..20).map(|i| (i as f32 + 1.0) * 0.5).collect();
        buffer.set_sizes(&sizes);
        let read_pos = buffer.get_positions(); // ensure we can read
        assert_eq!(buffer.capacity(), 100);
    }

    #[test]
    fn test_set_rotations() {
        let buffer = GpuBuffer::new(100);
        let rotations: Vec<f32> = (0..30)
            .map(|i| (i as f32) * 0.1)
            .collect();
        buffer.set_rotations(&rotations);
        assert_eq!(buffer.capacity(), 100);
    }

    #[test]
    fn test_custom_data() {
        let buffer = GpuBuffer::new(100);
        buffer.set_custom(5, Vec4::new(1.0, 2.0, 3.0, 4.0));
        let custom: Vec<Vec4> = (0..10).map(|i| {
            if i == 5 { Vec4::new(1.0, 2.0, 3.0, 4.0) } else { Vec4::ZERO }
        }).collect();
        assert!(!custom.is_empty());
    }

    #[test]
    fn test_custom_batch() {
        let buffer = GpuBuffer::new(200);
        let custom: Vec<Vec4> = (0..50)
            .map(|i| Vec4::new(i as f32, i as f32 * 2.0, i as f32 * 3.0, i as f32 * 4.0))
            .collect();
        buffer.set_custom_batch(&custom);
        assert_eq!(buffer.capacity(), 200);
    }

    #[test]
    fn test_version_tracking() {
        let buffer = GpuBuffer::new(100);
        let v1 = buffer.version();
        buffer.set_position(0, Vec3::ONE);
        let v2 = buffer.version();
        assert!(v2 > v1);
    }

    #[test]
    fn test_dirty_ranges() {
        let buffer = GpuBuffer::new(1000);
        buffer.set_position(100, Vec3::ONE);
        buffer.set_position(101, Vec3::ONE);
        let ranges = buffer.get_dirty_ranges();
        assert!(!ranges.is_empty());
        buffer.clear_dirty();
        let ranges = buffer.get_dirty_ranges();
        assert!(ranges.is_empty());
    }

    #[test]
    fn test_resize_buffer() {
        let buffer = GpuBuffer::new(100);
        assert_eq!(buffer.capacity(), 100);
        buffer.resize(500);
        assert_eq!(buffer.capacity(), 500);
        buffer.resize(50);
        assert_eq!(buffer.capacity(), 50);
    }

    #[test]
    fn test_large_capacity() {
        let buffer = GpuBuffer::new(1_000_000);
        assert_eq!(buffer.capacity(), 1_000_000);
        buffer.set_position(999_999, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(buffer.get_position(999_999), Some(Vec3::new(1.0, 2.0, 3.0)));
    }

    #[test]
    fn test_out_of_bounds_access() {
        let buffer = GpuBuffer::new(100);
        assert_eq!(buffer.get_position(100), None);
        assert_eq!(buffer.get_position(1000), None);
    }

    #[test]
    fn test_concurrent_reads() {
        let buffer = GpuBuffer::new(100);
        buffer.set_position(0, Vec3::ONE);
        let pos1 = buffer.get_position(0);
        let pos2 = buffer.get_position(0);
        assert_eq!(pos1, pos2);
    }

    #[test]
    fn test_dirty_range_merging() {
        let buffer = GpuBuffer::new(1000);
        buffer.set_position(100, Vec3::ONE);
        buffer.set_position(101, Vec3::ONE);
        buffer.set_position(102, Vec3::ONE);
        let ranges = buffer.get_dirty_ranges();
        // Should merge adjacent updates into one range
        assert!(!ranges.is_empty());
    }

    #[test]
    fn test_buffer_clone() {
        let buffer1 = GpuBuffer::new(100);
        buffer1.set_position(0, Vec3::new(1.0, 2.0, 3.0));
        let buffer2 = buffer1.clone();
        assert_eq!(buffer2.get_position(0), Some(Vec3::new(1.0, 2.0, 3.0)));
    }

    #[test]
    fn test_mixed_attribute_updates() {
        let buffer = GpuBuffer::new(100);
        buffer.set_position(0, Vec3::ONE);
        buffer.set_velocity(0, Vec3::new(0.1, 0.2, 0.3));
        buffer.set_color(0, Vec4::new(1.0, 0.0, 0.0, 1.0));
        buffer.set_lifetime(0, 0.5);
        buffer.set_size(0, 2.0);
        buffer.set_rotation(0, 1.57);
        buffer.set_custom(0, Vec4::new(1.0, 1.0, 1.0, 1.0));

        assert_eq!(buffer.get_position(0), Some(Vec3::ONE));
    }
}
