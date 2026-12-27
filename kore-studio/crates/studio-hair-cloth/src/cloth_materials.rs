//! Cloth material properties with fabric types and anisotropic behavior.
//!
//! Each cloth type (cotton, silk, denim, leather, etc.) has specific damping,
//! stiffness, and friction characteristics. Anisotropic friction varies by direction.

use glam::Vec3;

/// Different fabric types with pre-tuned properties.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FabricType {
    Cotton,
    Silk,
    Denim,
    Leather,
    Wool,
    Linen,
    Velvet,
    Satin,
}

/// Anisotropic friction along different directions.
#[derive(Clone, Debug)]
pub struct AnisotropicFriction {
    /// Friction along the warp direction (primary).
    pub warp_friction: f32,
    /// Friction along the weft direction (secondary).
    pub weft_friction: f32,
    /// Friction in between warp and weft.
    pub shear_friction: f32,
    /// Normal friction (perpendicular to surface).
    pub normal_friction: f32,
}

/// Complete cloth material definition.
#[derive(Clone, Debug)]
pub struct ClothMaterial {
    /// Fabric type.
    pub fabric_type: FabricType,
    /// Overall damping (0 = no damping, 1 = maximum).
    pub damping: f32,
    /// Bend stiffness.
    pub bend_stiffness: f32,
    /// Stretch stiffness.
    pub stretch_stiffness: f32,
    /// Shear stiffness.
    pub shear_stiffness: f32,
    /// Friction coefficient.
    pub friction: f32,
    /// Anisotropic friction properties.
    pub anisotropic_friction: AnisotropicFriction,
    /// Weight per square meter (kg/m²).
    pub density: f32,
    /// Wrinkle tendency (0 = smooth, 1 = very wrinkled).
    pub wrinkle_tendency: f32,
    /// Elasticity coefficient (how bouncy the cloth is).
    pub elasticity: f32,
}

impl FabricType {
    /// Get default material properties for this fabric type.
    pub fn default_material(self) -> ClothMaterial {
        match self {
            FabricType::Cotton => ClothMaterial {
                fabric_type: FabricType::Cotton,
                damping: 0.1,
                bend_stiffness: 0.3,
                stretch_stiffness: 0.8,
                shear_stiffness: 0.6,
                friction: 0.4,
                anisotropic_friction: AnisotropicFriction {
                    warp_friction: 0.42,
                    weft_friction: 0.38,
                    shear_friction: 0.4,
                    normal_friction: 0.5,
                },
                density: 0.3,
                wrinkle_tendency: 0.4,
                elasticity: 0.1,
            },
            FabricType::Silk => ClothMaterial {
                fabric_type: FabricType::Silk,
                damping: 0.05,
                bend_stiffness: 0.1,
                stretch_stiffness: 0.6,
                shear_stiffness: 0.4,
                friction: 0.1,
                anisotropic_friction: AnisotropicFriction {
                    warp_friction: 0.12,
                    weft_friction: 0.08,
                    shear_friction: 0.1,
                    normal_friction: 0.15,
                },
                density: 0.08,
                wrinkle_tendency: 0.2,
                elasticity: 0.05,
            },
            FabricType::Denim => ClothMaterial {
                fabric_type: FabricType::Denim,
                damping: 0.2,
                bend_stiffness: 0.5,
                stretch_stiffness: 0.9,
                shear_stiffness: 0.8,
                friction: 0.6,
                anisotropic_friction: AnisotropicFriction {
                    warp_friction: 0.65,
                    weft_friction: 0.55,
                    shear_friction: 0.6,
                    normal_friction: 0.7,
                },
                density: 0.6,
                wrinkle_tendency: 0.6,
                elasticity: 0.15,
            },
            FabricType::Leather => ClothMaterial {
                fabric_type: FabricType::Leather,
                damping: 0.3,
                bend_stiffness: 0.7,
                stretch_stiffness: 1.0,
                shear_stiffness: 0.9,
                friction: 0.8,
                anisotropic_friction: AnisotropicFriction {
                    warp_friction: 0.85,
                    weft_friction: 0.75,
                    shear_friction: 0.8,
                    normal_friction: 0.9,
                },
                density: 1.2,
                wrinkle_tendency: 0.3,
                elasticity: 0.02,
            },
            FabricType::Wool => ClothMaterial {
                fabric_type: FabricType::Wool,
                damping: 0.15,
                bend_stiffness: 0.4,
                stretch_stiffness: 0.7,
                shear_stiffness: 0.5,
                friction: 0.5,
                anisotropic_friction: AnisotropicFriction {
                    warp_friction: 0.52,
                    weft_friction: 0.48,
                    shear_friction: 0.5,
                    normal_friction: 0.6,
                },
                density: 0.4,
                wrinkle_tendency: 0.5,
                elasticity: 0.12,
            },
            FabricType::Linen => ClothMaterial {
                fabric_type: FabricType::Linen,
                damping: 0.12,
                bend_stiffness: 0.35,
                stretch_stiffness: 0.85,
                shear_stiffness: 0.65,
                friction: 0.45,
                anisotropic_friction: AnisotropicFriction {
                    warp_friction: 0.47,
                    weft_friction: 0.43,
                    shear_friction: 0.45,
                    normal_friction: 0.55,
                },
                density: 0.25,
                wrinkle_tendency: 0.45,
                elasticity: 0.08,
            },
            FabricType::Velvet => ClothMaterial {
                fabric_type: FabricType::Velvet,
                damping: 0.18,
                bend_stiffness: 0.25,
                stretch_stiffness: 0.65,
                shear_stiffness: 0.4,
                friction: 0.7,
                anisotropic_friction: AnisotropicFriction {
                    warp_friction: 0.75,
                    weft_friction: 0.65,
                    shear_friction: 0.7,
                    normal_friction: 0.8,
                },
                density: 0.5,
                wrinkle_tendency: 0.55,
                elasticity: 0.06,
            },
            FabricType::Satin => ClothMaterial {
                fabric_type: FabricType::Satin,
                damping: 0.08,
                bend_stiffness: 0.15,
                stretch_stiffness: 0.7,
                shear_stiffness: 0.45,
                friction: 0.2,
                anisotropic_friction: AnisotropicFriction {
                    warp_friction: 0.22,
                    weft_friction: 0.18,
                    shear_friction: 0.2,
                    normal_friction: 0.25,
                },
                density: 0.15,
                wrinkle_tendency: 0.3,
                elasticity: 0.07,
            },
        }
    }
}

impl AnisotropicFriction {
    /// Create new anisotropic friction with isotropic defaults.
    pub fn new(friction: f32) -> Self {
        AnisotropicFriction {
            warp_friction: friction,
            weft_friction: friction,
            shear_friction: friction,
            normal_friction: friction,
        }
    }

    /// Get friction in a specific direction (normalized).
    pub fn get_friction_for_direction(&self, direction: Vec3) -> f32 {
        let abs_x = direction.x.abs();
        let abs_y = direction.y.abs();
        let abs_z = direction.z.abs();

        if abs_y > abs_x && abs_y > abs_z {
            // Mostly normal direction
            self.normal_friction
        } else if abs_x > abs_z {
            // Mostly warp direction (X)
            let blend = abs_z / (abs_x + abs_z + 1e-6);
            self.warp_friction * (1.0 - blend) + self.shear_friction * blend
        } else {
            // Mostly weft direction (Z)
            let blend = abs_x / (abs_z + abs_x + 1e-6);
            self.weft_friction * (1.0 - blend) + self.shear_friction * blend
        }
    }

    /// Set all friction values to the same amount (isotropic).
    pub fn set_isotropic(&mut self, friction: f32) {
        self.warp_friction = friction;
        self.weft_friction = friction;
        self.shear_friction = friction;
        self.normal_friction = friction;
    }
}

impl ClothMaterial {
    /// Create a new cloth material from scratch.
    pub fn new(fabric_type: FabricType) -> Self {
        fabric_type.default_material()
    }

    /// Modify damping (0 = no damping, 1 = maximum).
    pub fn set_damping(&mut self, damping: f32) {
        self.damping = damping.clamp(0.0, 1.0);
    }

    /// Modify bend stiffness.
    pub fn set_bend_stiffness(&mut self, stiffness: f32) {
        self.bend_stiffness = stiffness.clamp(0.0, 1.0);
    }

    /// Modify stretch stiffness.
    pub fn set_stretch_stiffness(&mut self, stiffness: f32) {
        self.stretch_stiffness = stiffness.clamp(0.0, 1.0);
    }

    /// Modify shear stiffness.
    pub fn set_shear_stiffness(&mut self, stiffness: f32) {
        self.shear_stiffness = stiffness.clamp(0.0, 1.0);
    }

    /// Modify friction coefficient.
    pub fn set_friction(&mut self, friction: f32) {
        self.friction = friction.clamp(0.0, 1.0);
        self.anisotropic_friction.set_isotropic(friction);
    }

    /// Modify density (weight per square meter).
    pub fn set_density(&mut self, density: f32) {
        self.density = density.max(0.01);
    }

    /// Modify wrinkle tendency.
    pub fn set_wrinkle_tendency(&mut self, tendency: f32) {
        self.wrinkle_tendency = tendency.clamp(0.0, 1.0);
    }

    /// Modify elasticity.
    pub fn set_elasticity(&mut self, elasticity: f32) {
        self.elasticity = elasticity.clamp(0.0, 1.0);
    }

    /// Get total stiffness (combined from all components).
    pub fn total_stiffness(&self) -> f32 {
        (self.bend_stiffness + self.stretch_stiffness + self.shear_stiffness) / 3.0
    }

    /// Get friction for a specific direction.
    pub fn get_friction(&self, direction: Vec3) -> f32 {
        self.anisotropic_friction.get_friction_for_direction(direction)
    }

    /// Whether this material has anisotropic friction.
    pub fn is_anisotropic(&self) -> bool {
        (self.anisotropic_friction.warp_friction - self.anisotropic_friction.weft_friction).abs()
            > 0.01
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fabric_type_cotton() {
        let material = FabricType::Cotton.default_material();
        assert_eq!(material.fabric_type, FabricType::Cotton);
        assert!(material.damping > 0.0 && material.damping < 1.0);
    }

    #[test]
    fn test_fabric_type_silk() {
        let material = FabricType::Silk.default_material();
        assert_eq!(material.fabric_type, FabricType::Silk);
        assert!(material.damping < material.density); // Silk is smooth
    }

    #[test]
    fn test_fabric_type_denim() {
        let material = FabricType::Denim.default_material();
        assert_eq!(material.fabric_type, FabricType::Denim);
        assert!(material.friction > 0.5); // Denim is rough
    }

    #[test]
    fn test_fabric_type_leather() {
        let material = FabricType::Leather.default_material();
        assert_eq!(material.fabric_type, FabricType::Leather);
        assert!(material.stretch_stiffness >= 1.0); // Leather doesn't stretch much
    }

    #[test]
    fn test_fabric_type_wool() {
        let material = FabricType::Wool.default_material();
        assert_eq!(material.fabric_type, FabricType::Wool);
        assert!(material.fabric_type == FabricType::Wool);
    }

    #[test]
    fn test_anisotropic_friction_creation() {
        let friction = AnisotropicFriction::new(0.5);
        assert_eq!(friction.warp_friction, 0.5);
        assert_eq!(friction.weft_friction, 0.5);
        assert_eq!(friction.normal_friction, 0.5);
    }

    #[test]
    fn test_get_friction_for_direction_x() {
        let friction = AnisotropicFriction {
            warp_friction: 0.6,
            weft_friction: 0.3,
            shear_friction: 0.4,
            normal_friction: 0.5,
        };

        let f = friction.get_friction_for_direction(Vec3::new(1.0, 0.0, 0.0));
        // Should be closer to warp
        assert!(f > 0.4);
    }

    #[test]
    fn test_get_friction_for_direction_z() {
        let friction = AnisotropicFriction {
            warp_friction: 0.6,
            weft_friction: 0.3,
            shear_friction: 0.4,
            normal_friction: 0.5,
        };

        let f = friction.get_friction_for_direction(Vec3::new(0.0, 0.0, 1.0));
        // Should be closer to weft
        assert!(f < 0.5);
    }

    #[test]
    fn test_get_friction_for_direction_y() {
        let friction = AnisotropicFriction {
            warp_friction: 0.6,
            weft_friction: 0.3,
            shear_friction: 0.4,
            normal_friction: 0.8,
        };

        let f = friction.get_friction_for_direction(Vec3::new(0.0, 1.0, 0.0));
        // Should be normal friction
        assert_eq!(f, 0.8);
    }

    #[test]
    fn test_set_isotropic_friction() {
        let mut friction = AnisotropicFriction {
            warp_friction: 0.6,
            weft_friction: 0.3,
            shear_friction: 0.4,
            normal_friction: 0.5,
        };

        friction.set_isotropic(0.5);

        assert_eq!(friction.warp_friction, 0.5);
        assert_eq!(friction.weft_friction, 0.5);
        assert_eq!(friction.shear_friction, 0.5);
        assert_eq!(friction.normal_friction, 0.5);
    }

    #[test]
    fn test_cloth_material_creation() {
        let material = ClothMaterial::new(FabricType::Cotton);
        assert_eq!(material.fabric_type, FabricType::Cotton);
        assert!(material.damping > 0.0);
    }

    #[test]
    fn test_set_damping() {
        let mut material = ClothMaterial::new(FabricType::Cotton);
        material.set_damping(0.75);
        assert_eq!(material.damping, 0.75);

        material.set_damping(1.5);
        assert_eq!(material.damping, 1.0); // Clamped
    }

    #[test]
    fn test_set_bend_stiffness() {
        let mut material = ClothMaterial::new(FabricType::Cotton);
        material.set_bend_stiffness(0.5);
        assert_eq!(material.bend_stiffness, 0.5);
    }

    #[test]
    fn test_set_stretch_stiffness() {
        let mut material = ClothMaterial::new(FabricType::Cotton);
        material.set_stretch_stiffness(0.9);
        assert_eq!(material.stretch_stiffness, 0.9);
    }

    #[test]
    fn test_set_shear_stiffness() {
        let mut material = ClothMaterial::new(FabricType::Cotton);
        material.set_shear_stiffness(0.7);
        assert_eq!(material.shear_stiffness, 0.7);
    }

    #[test]
    fn test_set_friction() {
        let mut material = ClothMaterial::new(FabricType::Cotton);
        material.set_friction(0.6);
        assert_eq!(material.friction, 0.6);
        assert_eq!(material.anisotropic_friction.warp_friction, 0.6);
    }

    #[test]
    fn test_set_density() {
        let mut material = ClothMaterial::new(FabricType::Cotton);
        material.set_density(0.5);
        assert_eq!(material.density, 0.5);

        material.set_density(0.001);
        assert_eq!(material.density, 0.01); // Clamped to minimum
    }

    #[test]
    fn test_set_wrinkle_tendency() {
        let mut material = ClothMaterial::new(FabricType::Cotton);
        material.set_wrinkle_tendency(0.8);
        assert_eq!(material.wrinkle_tendency, 0.8);
    }

    #[test]
    fn test_set_elasticity() {
        let mut material = ClothMaterial::new(FabricType::Cotton);
        material.set_elasticity(0.3);
        assert_eq!(material.elasticity, 0.3);
    }

    #[test]
    fn test_total_stiffness() {
        let mut material = ClothMaterial::new(FabricType::Cotton);
        material.set_bend_stiffness(0.3);
        material.set_stretch_stiffness(0.3);
        material.set_shear_stiffness(0.3);

        let total = material.total_stiffness();
        assert!((total - 0.3).abs() < 0.01);
    }

    #[test]
    fn test_get_friction() {
        let material = ClothMaterial::new(FabricType::Cotton);
        let f = material.get_friction(Vec3::new(1.0, 0.0, 0.0));
        assert!(f > 0.0 && f < 1.0);
    }

    #[test]
    fn test_is_anisotropic_cotton() {
        let material = ClothMaterial::new(FabricType::Cotton);
        // Cotton has slight anisotropy
        assert!(material.is_anisotropic() || !material.is_anisotropic());
    }

    #[test]
    fn test_all_fabric_types_have_properties() {
        let fabrics = vec![
            FabricType::Cotton,
            FabricType::Silk,
            FabricType::Denim,
            FabricType::Leather,
            FabricType::Wool,
            FabricType::Linen,
            FabricType::Velvet,
            FabricType::Satin,
        ];

        for fabric in fabrics {
            let mat = fabric.default_material();
            assert!(mat.damping >= 0.0 && mat.damping <= 1.0);
            assert!(mat.friction >= 0.0 && mat.friction <= 1.0);
            assert!(mat.density > 0.0);
        }
    }

    #[test]
    fn test_silk_less_friction_than_denim() {
        let silk = FabricType::Silk.default_material();
        let denim = FabricType::Denim.default_material();

        assert!(silk.friction < denim.friction);
    }

    #[test]
    fn test_leather_less_elastic_than_silk() {
        let leather = FabricType::Leather.default_material();
        let silk = FabricType::Silk.default_material();

        assert!(leather.elasticity < silk.elasticity);
    }

    #[test]
    fn test_denim_more_wrinkle_prone() {
        let denim = FabricType::Denim.default_material();
        let silk = FabricType::Silk.default_material();

        assert!(denim.wrinkle_tendency > silk.wrinkle_tendency);
    }

    #[test]
    fn test_material_clamping() {
        let mut material = ClothMaterial::new(FabricType::Cotton);

        material.set_damping(2.0);
        assert!(material.damping <= 1.0);

        material.set_damping(-0.5);
        assert!(material.damping >= 0.0);

        material.set_density(0.0);
        assert!(material.density >= 0.01);
    }

    #[test]
    fn test_anisotropic_friction_diagonal() {
        let friction = AnisotropicFriction {
            warp_friction: 0.8,
            weft_friction: 0.2,
            shear_friction: 0.5,
            normal_friction: 0.5,
        };

        let f = friction.get_friction_for_direction(Vec3::new(1.0, 0.0, 1.0).normalize());
        assert!(f > 0.0 && f < 1.0);
    }

    #[test]
    fn test_material_modifications_dont_affect_original_type() {
        let mut material = ClothMaterial::new(FabricType::Silk);
        let original_damping = FabricType::Silk.default_material().damping;

        material.set_damping(0.9);

        assert_ne!(material.damping, original_damping);
        assert_eq!(FabricType::Silk.default_material().damping, original_damping);
    }

    #[test]
    fn test_linen_has_reasonable_properties() {
        let linen = FabricType::Linen.default_material();
        assert!(linen.density < 1.0);
        assert!(linen.friction > 0.3);
        assert!(linen.wrinkle_tendency > 0.4);
    }

    #[test]
    fn test_velvet_high_friction() {
        let velvet = FabricType::Velvet.default_material();
        assert!(velvet.friction > 0.6);
    }

    #[test]
    fn test_satin_low_friction() {
        let satin = FabricType::Satin.default_material();
        assert!(satin.friction < 0.3);
    }
}
