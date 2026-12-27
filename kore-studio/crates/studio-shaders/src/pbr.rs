//! Cook-Torrance BRDF and PBR Material System
//!
//! Production-quality physically-based rendering with geometry functions
//! and Cook-Torrance specular BRDF implementation.

use std::f32::consts::PI;
use thiserror::Error;

#[derive(Debug, Clone, Error)]
pub enum PbrError {
    #[error("Invalid parameter: {0}")]
    InvalidParameter(String),

    #[error("NaN encountered in calculation")]
    NaNEncountered,
}

/// Geometry function variants for microfacet BRDF
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeometryFunction {
    /// Schlick-GGX approximation
    SchlickGgx,
    /// Smith G1 with Schlick-Beckmann
    SmithSchlickBeckmann,
    /// Smith G1 with GGX (recommended)
    SmithGgx,
    /// Implicit geometry (Blinn-Phong style)
    Implicit,
    /// Kelemen geometry function
    Kelemen,
}

#[derive(Debug, Clone, Copy)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn length(&self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn normalize(&self) -> Self {
        let len = self.length();
        if len < 0.0001 {
            Self::new(0.0, 0.0, 1.0)
        } else {
            Self {
                x: self.x / len,
                y: self.y / len,
                z: self.z / len,
            }
        }
    }

    pub fn dot(&self, other: &Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(&self, other: &Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }
}

/// Cook-Torrance BRDF implementation
pub struct CookTorrance;

impl CookTorrance {
    /// Fresnel-Schlick approximation
    /// Calculates the fresnel reflectance for a given view angle
    pub fn fresnel_schlick(cos_theta: f32, f0: f32) -> f32 {
        let clamped = cos_theta.clamp(0.0, 1.0);
        f0 + (1.0 - f0) * (1.0 - clamped).powi(5)
    }

    /// Fresnel-Schlick for Vec3 (for RGB colors)
    pub fn fresnel_schlick_vec3(cos_theta: f32, f0: &Vec3) -> Vec3 {
        let clamped = cos_theta.clamp(0.0, 1.0);
        let factor = (1.0 - clamped).powi(5);
        Vec3 {
            x: f0.x + (1.0 - f0.x) * factor,
            y: f0.y + (1.0 - f0.y) * factor,
            z: f0.z + (1.0 - f0.z) * factor,
        }
    }

    /// GGX normal distribution function (Trowbridge-Reitz)
    pub fn normal_distribution_ggx(n_dot_h: f32, roughness: f32) -> f32 {
        let clamped_n_dot_h = n_dot_h.clamp(0.0, 1.0);
        let r2 = roughness * roughness;
        let r4 = r2 * r2;
        let denom = clamped_n_dot_h * clamped_n_dot_h * (r4 - 1.0) + 1.0;
        r4 / (PI * denom * denom).max(0.0001)
    }

    /// Roughness remapping for perceptual value
    pub fn perceptual_roughness_to_alpha(perceptual_roughness: f32) -> f32 {
        let clamped = perceptual_roughness.clamp(0.0, 1.0);
        clamped * clamped
    }

    /// Geometry function - Schlick-GGX approximation
    pub fn geometry_schlick_ggx(n_dot_v: f32, roughness: f32) -> f32 {
        let clamped_n_dot_v = n_dot_v.clamp(0.0, 1.0);
        let r = (roughness + 1.0) / 2.0;
        let k = (r * r) / 2.0;
        clamped_n_dot_v / (clamped_n_dot_v * (1.0 - k) + k).max(0.0001)
    }

    /// Geometry function - Smith with GGX
    pub fn geometry_smith_ggx(n_dot_v: f32, n_dot_l: f32, roughness: f32) -> f32 {
        let clamped_n_dot_v = n_dot_v.clamp(0.0, 1.0);
        let clamped_n_dot_l = n_dot_l.clamp(0.0, 1.0);
        let ggx_v = Self::geometry_schlick_ggx(clamped_n_dot_v, roughness);
        let ggx_l = Self::geometry_schlick_ggx(clamped_n_dot_l, roughness);
        ggx_v * ggx_l
    }

    /// Geometry function - Implicit (simple dot product ratio)
    pub fn geometry_implicit(n_dot_v: f32, n_dot_l: f32) -> f32 {
        (n_dot_v.max(0.0) * n_dot_l.max(0.0)).max(0.0001)
    }

    /// Geometry function - Kelemen
    pub fn geometry_kelemen(n_dot_v: f32, n_dot_l: f32, v_dot_h: f32) -> f32 {
        let clamped_n_dot_v = n_dot_v.clamp(0.0, 1.0);
        let clamped_n_dot_l = n_dot_l.clamp(0.0, 1.0);
        let denom = 2.0 * v_dot_h * v_dot_h;
        (clamped_n_dot_v * clamped_n_dot_l) / denom.max(0.0001)
    }

    /// Compute all three BRDF components (D, F, G)
    pub fn compute_brdf_components(
        normal: &Vec3,
        view: &Vec3,
        light: &Vec3,
        albedo: &Vec3,
        metallic: f32,
        roughness: f32,
        geometry_fn: GeometryFunction,
    ) -> Result<(Vec3, Vec3, f32), PbrError> {
        let view_norm = view.normalize();
        let light_norm = light.normalize();
        let normal_norm = normal.normalize();

        let half_vec = Vec3 {
            x: (view_norm.x + light_norm.x) * 0.5,
            y: (view_norm.y + light_norm.y) * 0.5,
            z: (view_norm.z + light_norm.z) * 0.5,
        }.normalize();

        let n_dot_v = normal_norm.dot(&view_norm).clamp(0.0, 1.0);
        let n_dot_l = normal_norm.dot(&light_norm).clamp(0.0, 1.0);
        let n_dot_h = normal_norm.dot(&half_vec).clamp(0.0, 1.0);
        let v_dot_h = view_norm.dot(&half_vec).clamp(0.0, 1.0);

        // Clamp roughness
        let clamped_roughness = roughness.clamp(0.001, 1.0);

        // Compute D - Normal Distribution Function
        let d = Self::normal_distribution_ggx(n_dot_h, clamped_roughness);

        // Compute F - Fresnel
        let f0 = if metallic > 0.5 {
            // Metallic: use albedo as F0
            albedo.clone()
        } else {
            // Dielectric: F0 = 0.04 (typical for most materials)
            Vec3::new(0.04, 0.04, 0.04)
        };

        let f = Self::fresnel_schlick_vec3(v_dot_h, &f0);

        // Compute G - Geometry Function
        let g = match geometry_fn {
            GeometryFunction::SchlickGgx => Self::geometry_smith_ggx(n_dot_v, n_dot_l, clamped_roughness),
            GeometryFunction::SmithSchlickBeckmann => Self::geometry_smith_ggx(n_dot_v, n_dot_l, clamped_roughness),
            GeometryFunction::SmithGgx => Self::geometry_smith_ggx(n_dot_v, n_dot_l, clamped_roughness),
            GeometryFunction::Implicit => Self::geometry_implicit(n_dot_v, n_dot_l),
            GeometryFunction::Kelemen => Self::geometry_kelemen(n_dot_v, n_dot_l, v_dot_h),
        };

        Ok((f, albedo.clone(), g))
    }

    /// Full Cook-Torrance specular BRDF
    pub fn specular_brdf(
        normal: &Vec3,
        view: &Vec3,
        light: &Vec3,
        albedo: &Vec3,
        metallic: f32,
        roughness: f32,
        light_color: &Vec3,
        geometry_fn: GeometryFunction,
    ) -> Result<Vec3, PbrError> {
        let view_norm = view.normalize();
        let light_norm = light.normalize();
        let normal_norm = normal.normalize();

        let n_dot_v = normal_norm.dot(&view_norm).max(0.0);
        let n_dot_l = normal_norm.dot(&light_norm).max(0.0);

        if n_dot_v < 0.0001 || n_dot_l < 0.0001 {
            return Ok(Vec3::new(0.0, 0.0, 0.0));
        }

        let (f, _, g) = Self::compute_brdf_components(
            &normal_norm,
            &view_norm,
            &light_norm,
            albedo,
            metallic,
            roughness,
            geometry_fn,
        )?;

        let half_vec = Vec3 {
            x: (view_norm.x + light_norm.x) * 0.5,
            y: (view_norm.y + light_norm.y) * 0.5,
            z: (view_norm.z + light_norm.z) * 0.5,
        }.normalize();

        let n_dot_h = normal_norm.dot(&half_vec).max(0.0);
        let d = Self::normal_distribution_ggx(n_dot_h, roughness.clamp(0.001, 1.0));

        // Specular = (D * F * G) / (4 * (N·V) * (N·L))
        let denom = (4.0 * n_dot_v * n_dot_l).max(0.0001);
        let specular_x = (d * f.x * g) / denom;
        let specular_y = (d * f.y * g) / denom;
        let specular_z = (d * f.z * g) / denom;

        // Check for NaN
        if specular_x.is_nan() || specular_y.is_nan() || specular_z.is_nan() {
            return Err(PbrError::NaNEncountered);
        }

        Ok(Vec3 {
            x: (specular_x * light_color.x * n_dot_l).clamp(0.0, 1.0),
            y: (specular_y * light_color.y * n_dot_l).clamp(0.0, 1.0),
            z: (specular_z * light_color.z * n_dot_l).clamp(0.0, 1.0),
        })
    }

    /// Diffuse Lambert BRDF
    pub fn diffuse_lambert(
        normal: &Vec3,
        light: &Vec3,
        albedo: &Vec3,
        light_color: &Vec3,
    ) -> Vec3 {
        let normal_norm = normal.normalize();
        let light_norm = light.normalize();

        let n_dot_l = normal_norm.dot(&light_norm).max(0.0);
        Vec3 {
            x: albedo.x * light_color.x * n_dot_l / PI,
            y: albedo.y * light_color.y * n_dot_l / PI,
            z: albedo.z * light_color.z * n_dot_l / PI,
        }
    }

    /// Complete PBR evaluation with both diffuse and specular
    pub fn evaluate(
        normal: &Vec3,
        view: &Vec3,
        light: &Vec3,
        albedo: &Vec3,
        metallic: f32,
        roughness: f32,
        light_color: &Vec3,
        geometry_fn: GeometryFunction,
    ) -> Result<Vec3, PbrError> {
        let clamped_metallic = metallic.clamp(0.0, 1.0);

        let diffuse = Self::diffuse_lambert(normal, light, albedo, light_color);

        let specular = Self::specular_brdf(
            normal, view, light, albedo,
            clamped_metallic, roughness, light_color, geometry_fn,
        )?;

        let f = Self::fresnel_schlick(view.normalize().dot(&{
            let half = Vec3 {
                x: (view.x + light.x) * 0.5,
                y: (view.y + light.y) * 0.5,
                z: (view.z + light.z) * 0.5,
            };
            &half.normalize()
        }), 0.04);

        let ks = f + (1.0 - f) * clamped_metallic;
        let kd = (1.0 - ks) * (1.0 - clamped_metallic);

        Ok(Vec3 {
            x: (kd * diffuse.x + ks * specular.x).clamp(0.0, 1.0),
            y: (kd * diffuse.y + ks * specular.y).clamp(0.0, 1.0),
            z: (kd * diffuse.z + ks * specular.z).clamp(0.0, 1.0),
        })
    }
}

pub struct PbrMaterial {
    pub albedo: Vec3,
    pub metallic: f32,
    pub roughness: f32,
    pub ambient_occlusion: f32,
    pub normal_map_strength: f32,
    pub emissive: Vec3,
    pub emission_strength: f32,
}

impl PbrMaterial {
    pub fn new(albedo: Vec3, metallic: f32, roughness: f32) -> Result<Self, PbrError> {
        if metallic < 0.0 || metallic > 1.0 {
            return Err(PbrError::InvalidParameter("metallic must be [0, 1]".to_string()));
        }
        if roughness < 0.0 || roughness > 1.0 {
            return Err(PbrError::InvalidParameter("roughness must be [0, 1]".to_string()));
        }

        Ok(Self {
            albedo,
            metallic,
            roughness,
            ambient_occlusion: 1.0,
            normal_map_strength: 1.0,
            emissive: Vec3::new(0.0, 0.0, 0.0),
            emission_strength: 0.0,
        })
    }

    pub fn with_ao(mut self, ao: f32) -> Self {
        self.ambient_occlusion = ao.clamp(0.0, 1.0);
        self
    }

    pub fn with_emissive(mut self, color: Vec3, strength: f32) -> Self {
        self.emissive = color;
        self.emission_strength = strength.max(0.0);
        self
    }

    pub fn evaluate_shading(
        &self,
        normal: &Vec3,
        view: &Vec3,
        light: &Vec3,
        light_color: &Vec3,
        geometry_fn: GeometryFunction,
    ) -> Result<Vec3, PbrError> {
        let mut result = CookTorrance::evaluate(
            normal,
            view,
            light,
            &self.albedo,
            self.metallic,
            self.roughness,
            light_color,
            geometry_fn,
        )?;

        // Apply AO
        result.x *= self.ambient_occlusion;
        result.y *= self.ambient_occlusion;
        result.z *= self.ambient_occlusion;

        // Apply emissive
        result.x += self.emissive.x * self.emission_strength;
        result.y += self.emissive.y * self.emission_strength;
        result.z += self.emissive.z * self.emission_strength;

        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vec3_creation() {
        let v = Vec3::new(1.0, 2.0, 3.0);
        assert_eq!(v.x, 1.0);
        assert_eq!(v.y, 2.0);
        assert_eq!(v.z, 3.0);
    }

    #[test]
    fn test_vec3_length() {
        let v = Vec3::new(3.0, 4.0, 0.0);
        assert!((v.length() - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_vec3_normalize() {
        let v = Vec3::new(3.0, 4.0, 0.0);
        let n = v.normalize();
        let len = n.length();
        assert!((len - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_vec3_dot() {
        let v1 = Vec3::new(1.0, 0.0, 0.0);
        let v2 = Vec3::new(1.0, 0.0, 0.0);
        assert_eq!(v1.dot(&v2), 1.0);

        let v3 = Vec3::new(0.0, 1.0, 0.0);
        assert_eq!(v1.dot(&v3), 0.0);
    }

    #[test]
    fn test_vec3_cross() {
        let v1 = Vec3::new(1.0, 0.0, 0.0);
        let v2 = Vec3::new(0.0, 1.0, 0.0);
        let v3 = v1.cross(&v2);
        assert!((v3.x - 0.0).abs() < 0.001);
        assert!((v3.y - 0.0).abs() < 0.001);
        assert!((v3.z - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_fresnel_schlick_basic() {
        let f0 = 0.04;
        let result = CookTorrance::fresnel_schlick(1.0, f0);
        assert!((result - f0).abs() < 0.001);
    }

    #[test]
    fn test_fresnel_schlick_grazing() {
        let f0 = 0.04;
        let result = CookTorrance::fresnel_schlick(0.0, f0);
        assert!((result - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_fresnel_schlick_clamping() {
        let f0 = 0.04;
        let result_neg = CookTorrance::fresnel_schlick(-1.0, f0);
        let result_pos = CookTorrance::fresnel_schlick(2.0, f0);
        assert!(result_neg >= f0);
        assert!(result_pos <= 1.0);
    }

    #[test]
    fn test_fresnel_schlick_vec3() {
        let f0 = Vec3::new(0.04, 0.04, 0.04);
        let result = CookTorrance::fresnel_schlick_vec3(1.0, &f0);
        assert!((result.x - f0.x).abs() < 0.001);
    }

    #[test]
    fn test_normal_distribution_ggx_basic() {
        let result = CookTorrance::normal_distribution_ggx(1.0, 0.5);
        assert!(result > 0.0);
    }

    #[test]
    fn test_normal_distribution_ggx_smooth() {
        let rough = CookTorrance::normal_distribution_ggx(0.5, 0.9);
        let smooth = CookTorrance::normal_distribution_ggx(0.5, 0.1);
        assert!(rough > smooth);
    }

    #[test]
    fn test_perceptual_roughness_to_alpha() {
        let result = CookTorrance::perceptual_roughness_to_alpha(0.5);
        assert!(result > 0.0 && result < 1.0);

        let result_zero = CookTorrance::perceptual_roughness_to_alpha(0.0);
        assert_eq!(result_zero, 0.0);

        let result_one = CookTorrance::perceptual_roughness_to_alpha(1.0);
        assert_eq!(result_one, 1.0);
    }

    #[test]
    fn test_geometry_schlick_ggx() {
        let result = CookTorrance::geometry_schlick_ggx(0.5, 0.5);
        assert!(result > 0.0 && result <= 1.0);
    }

    #[test]
    fn test_geometry_smith_ggx() {
        let result = CookTorrance::geometry_smith_ggx(0.7, 0.7, 0.5);
        assert!(result > 0.0 && result <= 1.0);
    }

    #[test]
    fn test_geometry_implicit() {
        let result = CookTorrance::geometry_implicit(0.8, 0.8);
        assert!(result > 0.0);
    }

    #[test]
    fn test_geometry_kelemen() {
        let result = CookTorrance::geometry_kelemen(0.8, 0.8, 0.5);
        assert!(result >= 0.0);
    }

    #[test]
    fn test_compute_brdf_components_success() {
        let normal = Vec3::new(0.0, 0.0, 1.0);
        let view = Vec3::new(0.0, 0.0, 1.0);
        let light = Vec3::new(0.707, 0.707, 0.0);
        let albedo = Vec3::new(1.0, 1.0, 1.0);

        let result = CookTorrance::compute_brdf_components(
            &normal, &view, &light, &albedo,
            0.0, 0.5, GeometryFunction::SmithGgx
        );

        assert!(result.is_ok());
    }

    #[test]
    fn test_specular_brdf() {
        let normal = Vec3::new(0.0, 0.0, 1.0);
        let view = Vec3::new(0.0, 0.0, 1.0);
        let light = Vec3::new(0.707, 0.707, 0.0);
        let albedo = Vec3::new(1.0, 1.0, 1.0);
        let light_color = Vec3::new(1.0, 1.0, 1.0);

        let result = CookTorrance::specular_brdf(
            &normal, &view, &light, &albedo,
            0.0, 0.5, &light_color, GeometryFunction::SmithGgx
        );

        assert!(result.is_ok());
        let color = result.unwrap();
        assert!(color.x >= 0.0 && color.x <= 1.0);
        assert!(color.y >= 0.0 && color.y <= 1.0);
        assert!(color.z >= 0.0 && color.z <= 1.0);
    }

    #[test]
    fn test_diffuse_lambert() {
        let normal = Vec3::new(0.0, 0.0, 1.0);
        let light = Vec3::new(0.707, 0.707, 0.0);
        let albedo = Vec3::new(1.0, 1.0, 1.0);
        let light_color = Vec3::new(1.0, 1.0, 1.0);

        let result = CookTorrance::diffuse_lambert(&normal, &light, &albedo, &light_color);
        assert!(result.x > 0.0);
        assert!(result.y > 0.0);
        assert!(result.z > 0.0);
    }

    #[test]
    fn test_pbr_evaluate() {
        let normal = Vec3::new(0.0, 0.0, 1.0);
        let view = Vec3::new(0.0, 0.0, 1.0);
        let light = Vec3::new(0.707, 0.707, 0.0);
        let albedo = Vec3::new(1.0, 1.0, 1.0);
        let light_color = Vec3::new(1.0, 1.0, 1.0);

        let result = CookTorrance::evaluate(
            &normal, &view, &light, &albedo,
            0.0, 0.5, &light_color, GeometryFunction::SmithGgx
        );

        assert!(result.is_ok());
        let color = result.unwrap();
        assert!(color.x >= 0.0 && color.x <= 1.0);
        assert!(color.y >= 0.0 && color.y <= 1.0);
        assert!(color.z >= 0.0 && color.z <= 1.0);
    }

    #[test]
    fn test_pbr_material_creation() {
        let albedo = Vec3::new(1.0, 1.0, 1.0);
        let result = PbrMaterial::new(albedo, 0.0, 0.5);
        assert!(result.is_ok());
    }

    #[test]
    fn test_pbr_material_invalid_metallic() {
        let albedo = Vec3::new(1.0, 1.0, 1.0);
        let result = PbrMaterial::new(albedo, 1.5, 0.5);
        assert!(result.is_err());
    }

    #[test]
    fn test_pbr_material_invalid_roughness() {
        let albedo = Vec3::new(1.0, 1.0, 1.0);
        let result = PbrMaterial::new(albedo, 0.0, 1.5);
        assert!(result.is_err());
    }

    #[test]
    fn test_pbr_material_with_ao() {
        let albedo = Vec3::new(1.0, 1.0, 1.0);
        let mat = PbrMaterial::new(albedo, 0.0, 0.5).unwrap()
            .with_ao(0.8);
        assert!((mat.ambient_occlusion - 0.8).abs() < 0.001);
    }

    #[test]
    fn test_pbr_material_with_emissive() {
        let albedo = Vec3::new(1.0, 1.0, 1.0);
        let emissive = Vec3::new(1.0, 0.0, 0.0);
        let mat = PbrMaterial::new(albedo, 0.0, 0.5).unwrap()
            .with_emissive(emissive, 0.5);
        assert_eq!(mat.emission_strength, 0.5);
    }

    #[test]
    fn test_pbr_material_evaluate_shading() {
        let albedo = Vec3::new(1.0, 1.0, 1.0);
        let mat = PbrMaterial::new(albedo, 0.0, 0.5).unwrap();

        let normal = Vec3::new(0.0, 0.0, 1.0);
        let view = Vec3::new(0.0, 0.0, 1.0);
        let light = Vec3::new(0.707, 0.707, 0.0);
        let light_color = Vec3::new(1.0, 1.0, 1.0);

        let result = mat.evaluate_shading(&normal, &view, &light, &light_color, GeometryFunction::SmithGgx);
        assert!(result.is_ok());
    }

    #[test]
    fn test_geometry_function_variants() {
        let normal = Vec3::new(0.0, 0.0, 1.0);
        let view = Vec3::new(0.0, 0.0, 1.0);
        let light = Vec3::new(0.707, 0.707, 0.0);
        let albedo = Vec3::new(1.0, 1.0, 1.0);
        let light_color = Vec3::new(1.0, 1.0, 1.0);

        for geom_fn in [
            GeometryFunction::SchlickGgx,
            GeometryFunction::SmithSchlickBeckmann,
            GeometryFunction::SmithGgx,
            GeometryFunction::Implicit,
            GeometryFunction::Kelemen,
        ].iter() {
            let result = CookTorrance::evaluate(
                &normal, &view, &light, &albedo,
                0.0, 0.5, &light_color, *geom_fn
            );
            assert!(result.is_ok());
        }
    }
}
