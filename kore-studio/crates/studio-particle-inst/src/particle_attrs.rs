//! Per-particle attributes.

use glam::{Vec3, Quat, Vec4};
use std::collections::HashMap;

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

    pub fn count(&self) -> usize { self.count }
    pub fn capacity(&self) -> usize { self.positions.len() }

    pub fn add(&mut self) -> Result<usize, String> {
        if self.count >= self.capacity() { return Err("Full".to_string()); }
        let idx = self.count; self.count += 1; Ok(idx)
    }

    pub fn add_at(&mut self, pos: Vec3) -> Result<usize, String> {
        let idx = self.add()?; self.positions[idx] = pos; Ok(idx)
    }

    pub fn remove(&mut self, idx: usize) -> Result<(), String> {
        if idx >= self.count { return Err("Bad idx".to_string()); }
        self.count -= 1;
        if idx != self.count {
            self.positions.swap(idx, self.count);
            self.scales.swap(idx, self.count);
            self.rotations.swap(idx, self.count);
            self.colors.swap(idx, self.count);
            self.lifetimes.swap(idx, self.count);
        }
        Ok(())
    }

    pub fn set_position(&mut self, idx: usize, pos: Vec3) -> Result<(), String> {
        if idx >= self.count { return Err("Bad idx".to_string()); }
        self.positions[idx] = pos; Ok(())
    }

    pub fn get_position(&self, idx: usize) -> Result<Vec3, String> {
        if idx >= self.count { return Err("Bad idx".to_string()); }
        Ok(self.positions[idx])
    }

    pub fn set_scale(&mut self, idx: usize, scale: Vec3) -> Result<(), String> {
        if idx >= self.count { return Err("Bad idx".to_string()); }
        self.scales[idx] = scale; Ok(())
    }

    pub fn get_scale(&self, idx: usize) -> Result<Vec3, String> {
        if idx >= self.count { return Err("Bad idx".to_string()); }
        Ok(self.scales[idx])
    }

    pub fn set_rotation(&mut self, idx: usize, rot: Quat) -> Result<(), String> {
        if idx >= self.count { return Err("Bad idx".to_string()); }
        self.rotations[idx] = rot; Ok(())
    }

    pub fn get_rotation(&self, idx: usize) -> Result<Quat, String> {
        if idx >= self.count { return Err("Bad idx".to_string()); }
        Ok(self.rotations[idx])
    }

    pub fn set_color(&mut self, idx: usize, color: Vec4) -> Result<(), String> {
        if idx >= self.count { return Err("Bad idx".to_string()); }
        self.colors[idx] = color; Ok(())
    }

    pub fn get_color(&self, idx: usize) -> Result<Vec4, String> {
        if idx >= self.count { return Err("Bad idx".to_string()); }
        Ok(self.colors[idx])
    }

    pub fn set_lifetime(&mut self, idx: usize, cur: f32, max: f32) -> Result<(), String> {
        if idx >= self.count { return Err("Bad idx".to_string()); }
        self.lifetimes[idx] = (cur, max); Ok(())
    }

    pub fn get_lifetime(&self, idx: usize) -> Result<(f32, f32), String> {
        if idx >= self.count { return Err("Bad idx".to_string()); }
        Ok(self.lifetimes[idx])
    }

    pub fn update_lifetime(&mut self, idx: usize, delta: f32) -> Result<(), String> {
        if idx >= self.count { return Err("Bad idx".to_string()); }
        let (cur, max) = self.lifetimes[idx];
        self.lifetimes[idx] = ((cur - delta).max(0.0), max); Ok(())
    }

    pub fn add_custom_float(&mut self, name: String, cap: usize) {
        self.custom_floats.insert(name, vec![0.0; cap]);
    }

    pub fn positions(&self) -> &[Vec3] { &self.positions[..self.count] }
    pub fn colors(&self) -> &[Vec4] { &self.colors[..self.count] }
    pub fn clear(&mut self) { self.count = 0; }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t1() { let a = ParticleAttrs::new(100); assert_eq!(a.capacity(), 100); }

    #[test]
    fn t2() { let mut a = ParticleAttrs::new(100); let i = a.add().unwrap(); assert_eq!(i, 0); }

    #[test]
    fn t3() { let mut a = ParticleAttrs::new(100); let p = Vec3::new(1,2,3).into(); let i = a.add_at(p).unwrap(); assert_eq!(a.get_position(i).unwrap(), p); }

    #[test]
    fn t4() { let mut a = ParticleAttrs::new(1); a.add().unwrap(); assert!(a.add().is_err()); }

    #[test]
    fn t5() { let mut a = ParticleAttrs::new(100); let i = a.add().unwrap(); let p = Vec3::new(5,6,7).into(); a.set_position(i, p).unwrap(); assert_eq!(a.get_position(i).unwrap(), p); }

    #[test]
    fn t6() { let mut a = ParticleAttrs::new(100); let i = a.add().unwrap(); let s = Vec3::new(2,2,2).into(); a.set_scale(i, s).unwrap(); assert_eq!(a.get_scale(i).unwrap(), s); }

    #[test]
    fn t7() { let mut a = ParticleAttrs::new(100); let i = a.add().unwrap(); let c = Vec4::new(1,0.5,0.25,0.75).into(); a.set_color(i, c).unwrap(); assert_eq!(a.get_color(i).unwrap(), c); }

    #[test]
    fn t8() { let mut a = ParticleAttrs::new(100); let i = a.add().unwrap(); a.set_lifetime(i, 2.5, 5.0).unwrap(); let (cur, max) = a.get_lifetime(i).unwrap(); assert_eq!(cur, 2.5); }

    #[test]
    fn t9() { let mut a = ParticleAttrs::new(100); let i = a.add().unwrap(); a.set_lifetime(i, 5.0, 5.0).unwrap(); a.update_lifetime(i, 1.5).unwrap(); let (cur, _) = a.get_lifetime(i).unwrap(); assert_eq!(cur, 3.5); }

    #[test]
    fn t10() { let mut a = ParticleAttrs::new(100); a.add().unwrap(); a.add().unwrap(); a.remove(0).unwrap(); assert_eq!(a.count(), 1); }

    #[test]
    fn t11() { let mut a = ParticleAttrs::new(100); for _ in 0..10 { a.add().unwrap(); } assert_eq!(a.count(), 10); }

    #[test]
    fn t12() { let mut a = ParticleAttrs::new(1000); for i in 0..100 { a.add_at(Vec3::new(i as f32, 0, 0)).unwrap(); } assert_eq!(a.count(), 100); }

    #[test]
    fn t13() { let mut a = ParticleAttrs::new(100); for i in 0..10 { a.add_at(Vec3::new(i as f32, 0, 0)).unwrap(); } assert_eq!(a.positions().len(), 10); }

    #[test]
    fn t14() { let mut a = ParticleAttrs::new(100); for _ in 0..5 { let i = a.add().unwrap(); a.set_color(i, Vec4::ONE).unwrap(); } assert_eq!(a.colors().len(), 5); }

    #[test]
    fn t15() { let mut a = ParticleAttrs::new(100); for _ in 0..50 { a.add().unwrap(); } a.clear(); assert_eq!(a.count(), 0); }
}
