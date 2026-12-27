//! Per-particle attributes management.

use glam::{Vec3, Quat, Vec4};
use std::collections::HashMap;

/// Per-particle attributes container.
#[derive(Clone, Debug)]
pub struct ParticleAttrs {
    positions: Vec<Vec3>,
    scales: Vec<Vec3>,
    rotations: Vec<Quat>,
    colors: Vec<Vec4>,
    lifetimes: Vec<(f32, f32)>,
    custom_floats: HashMap<String, Vec<f32>>,
    custom_vec3s: HashMap<String, Vec<Vec3>>,
    count: usize,
}

impl ParticleAttrs {
    /// Creates a new particle attributes container.
    pub fn new(capacity: usize) -> Self {
        Self {
            positions: vec![Vec3::ZERO; capacity],
            scales: vec![Vec3::ONE; capacity],
            rotations: vec![Quat::IDENTITY; capacity],
            colors: vec![Vec4::ONE; capacity],
            lifetimes: vec![(1.0, 1.0); capacity],
            custom_floats: HashMap::new(),
            custom_vec3s: HashMap::new(),
            count: 0,
        }
    }

    pub fn count(&self) -> usize {
        self.count
    }

    pub fn capacity(&self) -> usize {
        self.positions.len()
    }

    pub fn add(&mut self) -> Result<usize, String> {
        if self.count >= self.capacity() {
            return Err("Container at capacity".to_string());
        }
        let idx = self.count;
        self.count += 1;
        Ok(idx)
    }

    pub fn add_at(&mut self, position: Vec3) -> Result<usize, String> {
        let idx = self.add()?;
        self.positions[idx] = position;
        Ok(idx)
    }

    pub fn remove(&mut self, idx: usize) -> Result<(), String> {
        if idx >= self.count {
            return Err("Invalid index".to_string());
        }
        self.count -= 1;
        if idx != self.count {
            self.positions.swap(idx, self.count);
            self.scales.swap(idx, self.count);
            self.rotations.swap(idx, self.count);
            self.colors.swap(idx, self.count);
            self.lifetimes.swap(idx, self.count);
            for custom in self.custom_floats.values_mut() {
                custom.swap(idx, self.count);
            }
            for custom in self.custom_vec3s.values_mut() {
                custom.swap(idx, self.count);
            }
        }
        Ok(())
    }

    pub fn set_position(&mut self, idx: usize, pos: Vec3) -> Result<(), String> {
        if idx >= self.count {
            return Err("Invalid index".to_string());
        }
        self.positions[idx] = pos;
        Ok(())
    }

    pub fn get_position(&self, idx: usize) -> Result<Vec3, String> {
        if idx >= self.count {
            return Err("Invalid index".to_string());
        }
        Ok(self.positions[idx])
    }

    pub fn set_scale(&mut self, idx: usize, scale: Vec3) -> Result<(), String> {
        if idx >= self.count {
            return Err("Invalid index".to_string());
        }
        self.scales[idx] = scale;
        Ok(())
    }

    pub fn get_scale(&self, idx: usize) -> Result<Vec3, String> {
        if idx >= self.count {
            return Err("Invalid index".to_string());
        }
        Ok(self.scales[idx])
    }

    pub fn set_rotation(&mut self, idx: usize, rot: Quat) -> Result<(), String> {
        if idx >= self.count {
            return Err("Invalid index".to_string());
        }
        self.rotations[idx] = rot;
        Ok(())
    }

    pub fn get_rotation(&self, idx: usize) -> Result<Quat, String> {
        if idx >= self.count {
            return Err("Invalid index".to_string());
        }
        Ok(self.rotations[idx])
    }

    pub fn set_color(&mut self, idx: usize, color: Vec4) -> Result<(), String> {
        if idx >= self.count {
            return Err("Invalid index".to_string());
        }
        self.colors[idx] = color;
        Ok(())
    }

    pub fn get_color(&self, idx: usize) -> Result<Vec4, String> {
        if idx >= self.count {
            return Err("Invalid index".to_string());
        }
        Ok(self.colors[idx])
    }

    pub fn set_lifetime(&mut self, idx: usize, current: f32, max: f32) -> Result<(), String> {
        if idx >= self.count {
            return Err("Invalid index".to_string());
        }
        self.lifetimes[idx] = (current, max);
        Ok(())
    }

    pub fn get_lifetime(&self, idx: usize) -> Result<(f32, f32), String> {
        if idx >= self.count {
            return Err("Invalid index".to_string());
        }
        Ok(self.lifetimes[idx])
    }

    pub fn update_lifetime(&mut self, idx: usize, delta: f32) -> Result<(), String> {
        if idx >= self.count {
            return Err("Invalid index".to_string());
        }
        let (current, max) = self.lifetimes[idx];
        self.lifetimes[idx] = ((current - delta).max(0.0), max);
        Ok(())
    }

    pub fn add_custom_float(&mut self, name: String, capacity: usize) {
        self.custom_floats.insert(name, vec![0.0; capacity]);
    }

    pub fn set_custom_float(&mut self, name: &str, idx: usize, value: f32) -> Result<(), String> {
        if let Some(values) = self.custom_floats.get_mut(name) {
            if idx < self.count && idx < values.len() {
                values[idx] = value;
                return Ok(());
            }
        }
        Err("Not found".to_string())
    }

    pub fn get_custom_float(&self, name: &str, idx: usize) -> Result<f32, String> {
        if let Some(values) = self.custom_floats.get(name) {
            if idx < self.count && idx < values.len() {
                return Ok(values[idx]);
            }
        }
        Err("Not found".to_string())
    }

    pub fn add_custom_vec3(&mut self, name: String, capacity: usize) {
        self.custom_vec3s.insert(name, vec![Vec3::ZERO; capacity]);
    }

    pub fn positions(&self) -> &[Vec3] {
        &self.positions[..self.count]
    }

    pub fn colors(&self) -> &[Vec4] {
        &self.colors[..self.count]
    }

    pub fn clear(&mut self) {
        self.count = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_creation() {
        let attrs = ParticleAttrs::new(100);
        assert_eq!(attrs.capacity(), 100);
        assert_eq!(attrs.count(), 0);
    }

    #[test]
    fn test_add_particle() {
        let mut attrs = ParticleAttrs::new(100);
        let idx = attrs.add().unwrap();
        assert_eq!(idx, 0);
        assert_eq!(attrs.count(), 1);
    }

    #[test]
    fn test_add_at() {
        let mut attrs = ParticleAttrs::new(100);
        let pos = Vec3::new(1.0, 2.0, 3.0);
        let idx = attrs.add_at(pos).unwrap();
        assert_eq!(attrs.get_position(idx).unwrap(), pos);
    }

    #[test]
    fn test_capacity_limit() {
        let mut attrs = ParticleAttrs::new(1);
        attrs.add().unwrap();
        assert!(attrs.add().is_err());
    }

    #[test]
    fn test_set_position() {
        let mut attrs = ParticleAttrs::new(100);
        let idx = attrs.add().unwrap();
        let pos = Vec3::new(5.0, 6.0, 7.0);
        attrs.set_position(idx, pos).unwrap();
        assert_eq!(attrs.get_position(idx).unwrap(), pos);
    }

    #[test]
    fn test_set_scale() {
        let mut attrs = ParticleAttrs::new(100);
        let idx = attrs.add().unwrap();
        let scale = Vec3::new(2.0, 2.0, 2.0);
        attrs.set_scale(idx, scale).unwrap();
        assert_eq!(attrs.get_scale(idx).unwrap(), scale);
    }

    #[test]
    fn test_set_color() {
        let mut attrs = ParticleAttrs::new(100);
        let idx = attrs.add().unwrap();
        let color = Vec4::new(1.0, 0.5, 0.25, 0.75);
        attrs.set_color(idx, color).unwrap();
        assert_eq!(attrs.get_color(idx).unwrap(), color);
    }

    #[test]
    fn test_lifetime() {
        let mut attrs = ParticleAttrs::new(100);
        let idx = attrs.add().unwrap();
        attrs.set_lifetime(idx, 2.5, 5.0).unwrap();
        let (current, max) = attrs.get_lifetime(idx).unwrap();
        assert_eq!(current, 2.5);
        assert_eq!(max, 5.0);
    }

    #[test]
    fn test_update_lifetime() {
        let mut attrs = ParticleAttrs::new(100);
        let idx = attrs.add().unwrap();
        attrs.set_lifetime(idx, 5.0, 5.0).unwrap();
        attrs.update_lifetime(idx, 1.5).unwrap();
        let (current, _) = attrs.get_lifetime(idx).unwrap();
        assert_eq!(current, 3.5);
    }

    #[test]
    fn test_remove() {
        let mut attrs = ParticleAttrs::new(100);
        let idx0 = attrs.add().unwrap();
        let idx1 = attrs.add().unwrap();
        attrs.set_position(idx0, Vec3::new(1.0, 0.0, 0.0)).unwrap();
        attrs.set_position(idx1, Vec3::new(2.0, 0.0, 0.0)).unwrap();
        attrs.remove(0).unwrap();
        assert_eq!(attrs.count(), 1);
        assert_eq!(attrs.get_position(0).unwrap(), Vec3::new(2.0, 0.0, 0.0));
    }

    #[test]
    fn test_custom_float() {
        let mut attrs = ParticleAttrs::new(100);
        attrs.add_custom_float("speed".to_string(), 100);
        let idx = attrs.add().unwrap();
        attrs.set_custom_float("speed", idx, 3.5).unwrap();
        let speed = attrs.get_custom_float("speed", idx).unwrap();
        assert_eq!(speed, 3.5);
    }

    #[test]
    fn test_custom_vec3() {
        let mut attrs = ParticleAttrs::new(100);
        attrs.add_custom_vec3("velocity".to_string(), 100);
        let idx = attrs.add().unwrap();
        let vel = Vec3::new(1.0, 2.0, 3.0);
        attrs.custom_vec3s.get_mut("velocity").unwrap()[idx] = vel;
        assert_eq!(attrs.custom_vec3s.get("velocity").unwrap()[idx], vel);
    }

    #[test]
    fn test_multiple_particles() {
        let mut attrs = ParticleAttrs::new(1000);
        for i in 0..100 {
            let pos = Vec3::new(i as f32, (i * 2) as f32, (i * 3) as f32);
            let idx = attrs.add_at(pos).unwrap();
            assert_eq!(idx, i);
        }
        assert_eq!(attrs.count(), 100);
        for i in 0..100 {
            let pos = attrs.get_position(i).unwrap();
            assert_eq!(pos.x, i as f32);
        }
    }

    #[test]
    fn test_positions_slice() {
        let mut attrs = ParticleAttrs::new(100);
        for i in 0..10 {
            attrs.add_at(Vec3::new(i as f32, 0.0, 0.0)).unwrap();
        }
        let positions = attrs.positions();
        assert_eq!(positions.len(), 10);
    }

    #[test]
    fn test_colors_slice() {
        let mut attrs = ParticleAttrs::new(100);
        for _ in 0..5 {
            let idx = attrs.add().unwrap();
            attrs.set_color(idx, Vec4::new(0.5, 0.5, 0.5, 1.0)).unwrap();
        }
        let colors = attrs.colors();
        assert_eq!(colors.len(), 5);
    }

    #[test]
    fn test_clear() {
        let mut attrs = ParticleAttrs::new(100);
        for _ in 0..50 {
            attrs.add().unwrap();
        }
        assert_eq!(attrs.count(), 50);
        attrs.clear();
        assert_eq!(attrs.count(), 0);
    }

    #[test]
    fn test_large_capacity() {
        let attrs = ParticleAttrs::new(1_000_000);
        assert_eq!(attrs.capacity(), 1_000_000);
    }

    #[test]
    fn test_set_rotation() {
        let mut attrs = ParticleAttrs::new(100);
        let idx = attrs.add().unwrap();
        let rot = Quat::from_xyzw(0.0, 0.0, 0.0, 1.0);
        attrs.set_rotation(idx, rot).unwrap();
        assert_eq!(attrs.get_rotation(idx).unwrap(), rot);
    }

    #[test]
    fn test_remove_last() {
        let mut attrs = ParticleAttrs::new(100);
        let idx0 = attrs.add().unwrap();
        let idx1 = attrs.add().unwrap();
        attrs.set_position(idx1, Vec3::new(2.0, 0.0, 0.0)).unwrap();
        attrs.remove(1).unwrap();
        assert_eq!(attrs.count(), 1);
        assert_eq!(attrs.get_position(0).unwrap(), Vec3::new(1.0, 0.0, 0.0));
    }
}
