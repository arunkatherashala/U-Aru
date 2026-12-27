//! Material system for path tracing

use glam::Vec3;
use serde::{Serialize, Deserialize};

/// Material properties for rendering
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Material {
    pub name: String,
    pub base_color: Vec3,
    pub roughness: f32,
    pub metallic: f32,
    pub specular: f32,
    pub ior: f32,
    pub transmission: f32,
    pub emission: Vec3,
    pub emission_strength: f32,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            name: "default".to_string(),
            base_color: Vec3::ONE,
            roughness: 0.5,
            metallic: 0.0,
            specular: 0.5,
            ior: 1.5,
            transmission: 0.0,
            emission: Vec3::ZERO,
            emission_strength: 0.0,
        }
    }
}

impl Material {
    /// Create a new material
    pub fn new(name: &str, base_color: Vec3) -> Self {
        Self {
            name: name.to_string(),
            base_color,
            ..Default::default()
        }
    }

    /// Create a diffuse material
    pub fn diffuse(color: Vec3) -> Self {
        Self {
            base_color: color,
            roughness: 1.0,
            metallic: 0.0,
            ..Default::default()
        }
    }

    /// Create a specular/mirror material
    pub fn specular(color: Vec3) -> Self {
        Self {
            base_color: color,
            roughness: 0.0,
            metallic: 1.0,
            ..Default::default()
        }
    }

    /// Create a glass material
    pub fn glass(ior: f32) -> Self {
        Self {
            base_color: Vec3::ONE,
            roughness: 0.0,
            metallic: 0.0,
            transmission: 1.0,
            ior,
            ..Default::default()
        }
    }

    /// Create an emissive material
    pub fn emissive(color: Vec3, strength: f32) -> Self {
        Self {
            base_color: color,
            emission: color,
            emission_strength: strength,
            roughness: 1.0,
            ..Default::default()
        }
    }

    /// Set roughness
    pub fn with_roughness(mut self, roughness: f32) -> Self {
        self.roughness = roughness.clamp(0.0, 1.0);
        self
    }

    /// Set metallic
    pub fn with_metallic(mut self, metallic: f32) -> Self {
        self.metallic = metallic.clamp(0.0, 1.0);
        self
    }

    /// Clamp material values to valid ranges
    pub fn clamp(&mut self) {
        self.roughness = self.roughness.clamp(0.0, 1.0);
        self.metallic = self.metallic.clamp(0.0, 1.0);
        self.specular = self.specular.clamp(0.0, 1.0);
        self.transmission = self.transmission.clamp(0.0, 1.0);
        self.emission_strength = self.emission_strength.max(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_material_default() {
        let mat = Material::default();
        assert_eq!(mat.roughness, 0.5);
        assert_eq!(mat.metallic, 0.0);
    }

    #[test]
    fn test_material_diffuse() {
        let mat = Material::diffuse(Vec3::new(0.5, 0.5, 0.5));
        assert_eq!(mat.roughness, 1.0);
        assert_eq!(mat.metallic, 0.0);
    }

    #[test]
    fn test_material_specular() {
        let mat = Material::specular(Vec3::ONE);
        assert_eq!(mat.roughness, 0.0);
        assert_eq!(mat.metallic, 1.0);
    }

    #[test]
    fn test_material_glass() {
        let mat = Material::glass(1.5);
        assert_eq!(mat.transmission, 1.0);
        assert_eq!(mat.ior, 1.5);
        assert_eq!(mat.roughness, 0.0);
    }

    #[test]
    fn test_material_emissive() {
        let color = Vec3::new(1.0, 0.5, 0.0);
        let mat = Material::emissive(color, 2.0);
        assert_eq!(mat.emission, color);
        assert_eq!(mat.emission_strength, 2.0);
    }

    #[test]
    fn test_material_clamping() {
        let mut mat = Material {
            roughness: 2.0,
            metallic: -1.0,
            ..Default::default()
        };
        mat.clamp();
        assert_eq!(mat.roughness, 1.0);
        assert_eq!(mat.metallic, 0.0);
    }
}
