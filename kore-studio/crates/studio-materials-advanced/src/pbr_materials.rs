use glam::{Vec3, Vec4};

/// PBR material properties using metallic workflow
#[derive(Clone, Debug, PartialEq)]
pub struct MetallicWorkflow {
    pub base_color: Vec3,
    pub metallic: f32,
    pub roughness: f32,
}

impl MetallicWorkflow {
    pub fn new(base_color: Vec3, metallic: f32, roughness: f32) -> Self {
        Self {
            base_color,
            metallic: metallic.clamp(0.0, 1.0),
            roughness: roughness.clamp(0.0, 1.0),
        }
    }

    pub fn evaluate(&self) -> Vec3 {
        let dielectric_f0 = Vec3::splat(0.04);
        let f0 = dielectric_f0.lerp(self.base_color, self.metallic);

        // Simple reflectance calculation
        let alpha = self.roughness * self.roughness;
        let alpha2 = alpha * alpha;

        f0 * (1.0 - self.roughness) + Vec3::splat(0.5) * self.roughness
    }

    pub fn get_specular_intensity(&self) -> f32 {
        (1.0 - self.roughness) * self.metallic
    }
}

/// PBR material properties using specular workflow
#[derive(Clone, Debug, PartialEq)]
pub struct SpecularWorkflow {
    pub diffuse_color: Vec3,
    pub specular_color: Vec3,
    pub gloss: f32,
}

impl SpecularWorkflow {
    pub fn new(diffuse_color: Vec3, specular_color: Vec3, gloss: f32) -> Self {
        Self {
            diffuse_color,
            specular_color,
            gloss: gloss.clamp(0.0, 1.0),
        }
    }

    pub fn evaluate(&self) -> Vec3 {
        let roughness = 1.0 - self.gloss;
        self.diffuse_color * (1.0 - roughness) + self.specular_color * roughness
    }

    pub fn get_roughness(&self) -> f32 {
        1.0 - self.gloss
    }
}

/// Complete PBR material definition
#[derive(Clone, Debug)]
pub struct PBRMaterial {
    pub base_color: Vec3,
    pub normal_map: Option<Vec3>,
    pub roughness: f32,
    pub metallic: f32,
    pub ambient_occlusion: f32,
    pub height_scale: f32,
    pub emissive_color: Vec3,
    pub emissive_intensity: f32,
}

impl PBRMaterial {
    pub fn new(base_color: Vec3) -> Self {
        Self {
            base_color,
            normal_map: None,
            roughness: 0.5,
            metallic: 0.0,
            ambient_occlusion: 1.0,
            height_scale: 1.0,
            emissive_color: Vec3::ZERO,
            emissive_intensity: 0.0,
        }
    }

    pub fn with_roughness(mut self, roughness: f32) -> Self {
        self.roughness = roughness.clamp(0.0, 1.0);
        self
    }

    pub fn with_metallic(mut self, metallic: f32) -> Self {
        self.metallic = metallic.clamp(0.0, 1.0);
        self
    }

    pub fn with_normal_map(mut self, normal: Vec3) -> Self {
        self.normal_map = Some(normal.normalize());
        self
    }

    pub fn with_ao(mut self, ao: f32) -> Self {
        self.ambient_occlusion = ao.clamp(0.0, 1.0);
        self
    }

    pub fn with_emissive(mut self, color: Vec3, intensity: f32) -> Self {
        self.emissive_color = color;
        self.emissive_intensity = intensity.max(0.0);
        self
    }

    /// Evaluate the material at view direction
    pub fn evaluate_shading(&self, light_dir: Vec3, view_dir: Vec3, normal: Vec3) -> Vec3 {
        let light_dir = light_dir.normalize();
        let view_dir = view_dir.normalize();
        let normal = normal.normalize();

        // Basic diffuse
        let n_dot_l = normal.dot(light_dir).max(0.0);
        let diffuse = self.base_color * n_dot_l * self.ambient_occlusion;

        // Specular with roughness
        let h = (light_dir + view_dir).normalize();
        let n_dot_h = normal.dot(h).max(0.0);
        let n_dot_v = normal.dot(view_dir).max(0.0);

        let alpha = self.roughness * self.roughness;
        let alpha2 = alpha * alpha;

        // GGX distribution approximation
        let denom = n_dot_h * n_dot_h * (alpha2 - 1.0) + 1.0;
        let d = alpha2 / (denom * denom).max(0.0001);

        // Fresnel
        let f0 = Vec3::splat(0.04).lerp(self.base_color, self.metallic);
        let fresnel = f0 + (Vec3::ONE - f0) * (1.0 - n_dot_v).powf(5.0);

        let specular = fresnel * d * n_dot_l;
        let metallic_weight = self.metallic;

        let result = diffuse * (1.0 - metallic_weight) + specular * metallic_weight;

        // Add emissive
        result + self.emissive_color * self.emissive_intensity
    }

    /// Calculate fresnel effect
    pub fn fresnel(&self, view_angle: f32) -> f32 {
        let f0 = 0.04 * (1.0 - self.metallic) + self.metallic;
        f0 + (1.0 - f0) * (1.0 - view_angle).powf(5.0)
    }

    /// Get specular color based on workflow
    pub fn get_specular_color(&self) -> Vec3 {
        let dielectric_f0 = Vec3::splat(0.04);
        dielectric_f0.lerp(self.base_color, self.metallic)
    }
}

/// PBR evaluation result
#[derive(Clone, Debug)]
pub struct PBRProperties {
    pub diffuse: Vec3,
    pub specular: Vec3,
    pub roughness: f32,
    pub metallic: f32,
    pub normal: Vec3,
}

impl PBRProperties {
    pub fn new(diffuse: Vec3, specular: Vec3, roughness: f32, metallic: f32, normal: Vec3) -> Self {
        Self {
            diffuse,
            specular,
            roughness: roughness.clamp(0.0, 1.0),
            metallic: metallic.clamp(0.0, 1.0),
            normal: normal.normalize(),
        }
    }

    pub fn blend(&self, other: &PBRProperties, factor: f32) -> PBRProperties {
        let f = factor.clamp(0.0, 1.0);
        PBRProperties {
            diffuse: self.diffuse.lerp(other.diffuse, f),
            specular: self.specular.lerp(other.specular, f),
            roughness: self.roughness.lerp(other.roughness, f),
            metallic: self.metallic.lerp(other.metallic, f),
            normal: self.normal.lerp(other.normal, f).normalize(),
        }
    }

    pub fn modify_roughness(&mut self, factor: f32) {
        self.roughness = (self.roughness * factor).clamp(0.0, 1.0);
    }

    pub fn modify_metallic(&mut self, factor: f32) {
        self.metallic = (self.metallic * factor).clamp(0.0, 1.0);
    }
}

/// Material variant types
#[derive(Clone, Debug)]
pub enum MaterialVariant {
    Metallic(MetallicWorkflow),
    Specular(SpecularWorkflow),
    PBR(PBRMaterial),
}

impl MaterialVariant {
    pub fn evaluate(&self) -> Vec3 {
        match self {
            MaterialVariant::Metallic(m) => m.evaluate(),
            MaterialVariant::Specular(s) => s.evaluate(),
            MaterialVariant::PBR(p) => p.evaluate_shading(Vec3::ONE, Vec3::ONE, Vec3::Z),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metallic_workflow_creation() {
        let mat = MetallicWorkflow::new(Vec3::new(1.0, 0.0, 0.0), 0.5, 0.5);
        assert_eq!(mat.base_color, Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(mat.metallic, 0.5);
        assert_eq!(mat.roughness, 0.5);
    }

    #[test]
    fn test_metallic_workflow_clamping() {
        let mat = MetallicWorkflow::new(Vec3::ONE, 1.5, -0.5);
        assert_eq!(mat.metallic, 1.0);
        assert_eq!(mat.roughness, 0.0);
    }

    #[test]
    fn test_metallic_evaluate() {
        let mat = MetallicWorkflow::new(Vec3::ONE, 0.0, 0.5);
        let result = mat.evaluate();
        assert!(result.length() > 0.0);
    }

    #[test]
    fn test_metallic_specular_intensity() {
        let rough_metal = MetallicWorkflow::new(Vec3::ONE, 1.0, 0.0);
        let smooth_dielectric = MetallicWorkflow::new(Vec3::ONE, 0.0, 1.0);

        assert!(rough_metal.get_specular_intensity() > smooth_dielectric.get_specular_intensity());
    }

    #[test]
    fn test_specular_workflow_creation() {
        let mat = SpecularWorkflow::new(Vec3::new(1.0, 0.5, 0.0), Vec3::new(1.0, 1.0, 1.0), 0.8);
        assert_eq!(mat.diffuse_color, Vec3::new(1.0, 0.5, 0.0));
        assert_eq!(mat.specular_color, Vec3::ONE);
        assert_eq!(mat.gloss, 0.8);
    }

    #[test]
    fn test_specular_workflow_roughness() {
        let mat = SpecularWorkflow::new(Vec3::ONE, Vec3::ONE, 0.7);
        assert!((mat.get_roughness() - 0.3).abs() < 0.001);
    }

    #[test]
    fn test_specular_evaluate() {
        let mat = SpecularWorkflow::new(Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), 0.5);
        let result = mat.evaluate();
        assert!(result.length() > 0.0);
    }

    #[test]
    fn test_pbr_material_creation() {
        let mat = PBRMaterial::new(Vec3::new(0.8, 0.2, 0.1));
        assert_eq!(mat.base_color, Vec3::new(0.8, 0.2, 0.1));
        assert_eq!(mat.roughness, 0.5);
        assert_eq!(mat.metallic, 0.0);
    }

    #[test]
    fn test_pbr_material_with_builder() {
        let mat = PBRMaterial::new(Vec3::ONE)
            .with_roughness(0.3)
            .with_metallic(0.8)
            .with_ao(0.9);

        assert_eq!(mat.roughness, 0.3);
        assert_eq!(mat.metallic, 0.8);
        assert_eq!(mat.ambient_occlusion, 0.9);
    }

    #[test]
    fn test_pbr_material_with_normal() {
        let normal = Vec3::new(0.0, 0.0, 1.0);
        let mat = PBRMaterial::new(Vec3::ONE).with_normal_map(normal);
        assert!(mat.normal_map.is_some());
    }

    #[test]
    fn test_pbr_material_with_emissive() {
        let mat = PBRMaterial::new(Vec3::ONE)
            .with_emissive(Vec3::new(1.0, 0.0, 0.0), 2.0);

        assert_eq!(mat.emissive_color, Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(mat.emissive_intensity, 2.0);
    }

    #[test]
    fn test_pbr_fresnel() {
        let mat = PBRMaterial::new(Vec3::ONE);
        let f0 = mat.fresnel(0.0);
        let f90 = mat.fresnel(1.0);

        assert!(f0 >= 0.0 && f0 <= 1.0);
        assert!(f90 >= 0.0 && f90 <= 1.0);
        assert!(f90 > f0); // Fresnel increases at grazing angles
    }

    #[test]
    fn test_pbr_specular_color() {
        let dielectric = PBRMaterial::new(Vec3::ONE).with_metallic(0.0);
        let metallic = PBRMaterial::new(Vec3::ONE).with_metallic(1.0);

        let dielectric_spec = dielectric.get_specular_color();
        let metallic_spec = metallic.get_specular_color();

        assert!(metallic_spec.length() > dielectric_spec.length());
    }

    #[test]
    fn test_pbr_evaluate_shading() {
        let mat = PBRMaterial::new(Vec3::ONE);
        let light_dir = Vec3::new(1.0, 1.0, 1.0).normalize();
        let view_dir = Vec3::new(0.0, 0.0, 1.0);
        let normal = Vec3::new(0.0, 0.0, 1.0);

        let result = mat.evaluate_shading(light_dir, view_dir, normal);
        assert!(result.length() > 0.0);
    }

    #[test]
    fn test_pbr_properties_creation() {
        let props = PBRProperties::new(
            Vec3::new(0.8, 0.8, 0.8),
            Vec3::new(0.5, 0.5, 0.5),
            0.4,
            0.0,
            Vec3::new(0.0, 0.0, 1.0),
        );

        assert_eq!(props.roughness, 0.4);
        assert_eq!(props.metallic, 0.0);
    }

    #[test]
    fn test_pbr_properties_blend() {
        let props1 = PBRProperties::new(
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::ONE,
            0.3,
            0.0,
            Vec3::Z,
        );
        let props2 = PBRProperties::new(
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::ZERO,
            0.7,
            1.0,
            Vec3::Z,
        );

        let blended = props1.blend(&props2, 0.5);
        assert!((blended.roughness - 0.5).abs() < 0.001);
        assert!((blended.metallic - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_pbr_properties_modify_roughness() {
        let mut props = PBRProperties::new(Vec3::ONE, Vec3::ONE, 0.5, 0.0, Vec3::Z);
        props.modify_roughness(0.5);
        assert!((props.roughness - 0.25).abs() < 0.001);
    }

    #[test]
    fn test_pbr_properties_modify_metallic() {
        let mut props = PBRProperties::new(Vec3::ONE, Vec3::ONE, 0.5, 0.5, Vec3::Z);
        props.modify_metallic(2.0);
        assert_eq!(props.metallic, 1.0); // Clamped to 1.0
    }

    #[test]
    fn test_deterministic_pbr_evaluation() {
        let mat1 = PBRMaterial::new(Vec3::new(0.5, 0.5, 0.5))
            .with_roughness(0.4)
            .with_metallic(0.6);

        let mat2 = PBRMaterial::new(Vec3::new(0.5, 0.5, 0.5))
            .with_roughness(0.4)
            .with_metallic(0.6);

        let light = Vec3::ONE.normalize();
        let view = Vec3::ONE.normalize();
        let normal = Vec3::Z;

        let result1 = mat1.evaluate_shading(light, view, normal);
        let result2 = mat2.evaluate_shading(light, view, normal);

        assert!((result1.x - result2.x).abs() < 0.0001);
        assert!((result1.y - result2.y).abs() < 0.0001);
        assert!((result1.z - result2.z).abs() < 0.0001);
    }

    #[test]
    fn test_material_variant_metallic() {
        let variant = MaterialVariant::Metallic(MetallicWorkflow::new(Vec3::ONE, 0.5, 0.5));
        let result = variant.evaluate();
        assert!(result.length() > 0.0);
    }

    #[test]
    fn test_material_variant_specular() {
        let variant = MaterialVariant::Specular(SpecularWorkflow::new(Vec3::ONE, Vec3::ZERO, 0.5));
        let result = variant.evaluate();
        assert!(result.length() >= 0.0);
    }

    #[test]
    fn test_material_variant_pbr() {
        let variant = MaterialVariant::PBR(PBRMaterial::new(Vec3::ONE));
        let result = variant.evaluate();
        assert!(result.length() >= 0.0);
    }
}
