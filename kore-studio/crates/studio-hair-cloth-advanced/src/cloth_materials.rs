use glam::Vec3;

/// Fabric material type
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FabricType {
    Cotton,
    Silk,
    Wool,
    Linen,
    Polyester,
    Leather,
    Denim,
    Velvet,
}

impl FabricType {
    pub fn get_density(&self) -> f32 {
        match self {
            FabricType::Cotton => 1.5,
            FabricType::Silk => 1.3,
            FabricType::Wool => 1.6,
            FabricType::Linen => 1.4,
            FabricType::Polyester => 1.4,
            FabricType::Leather => 1.2,
            FabricType::Denim => 1.8,
            FabricType::Velvet => 1.7,
        }
    }

    pub fn get_stiffness(&self) -> f32 {
        match self {
            FabricType::Cotton => 0.85,
            FabricType::Silk => 0.75,
            FabricType::Wool => 0.80,
            FabricType::Linen => 0.90,
            FabricType::Polyester => 0.88,
            FabricType::Leather => 0.95,
            FabricType::Denim => 0.92,
            FabricType::Velvet => 0.78,
        }
    }

    pub fn get_damping(&self) -> f32 {
        match self {
            FabricType::Cotton => 0.98,
            FabricType::Silk => 0.96,
            FabricType::Wool => 0.97,
            FabricType::Linen => 0.99,
            FabricType::Polyester => 0.98,
            FabricType::Leather => 0.95,
            FabricType::Denim => 0.99,
            FabricType::Velvet => 0.94,
        }
    }

    pub fn get_tear_resistance(&self) -> f32 {
        match self {
            FabricType::Cotton => 0.6,
            FabricType::Silk => 0.4,
            FabricType::Wool => 0.7,
            FabricType::Linen => 0.65,
            FabricType::Polyester => 0.75,
            FabricType::Leather => 0.9,
            FabricType::Denim => 0.85,
            FabricType::Velvet => 0.5,
        }
    }

    pub fn get_name(&self) -> &str {
        match self {
            FabricType::Cotton => "Cotton",
            FabricType::Silk => "Silk",
            FabricType::Wool => "Wool",
            FabricType::Linen => "Linen",
            FabricType::Polyester => "Polyester",
            FabricType::Leather => "Leather",
            FabricType::Denim => "Denim",
            FabricType::Velvet => "Velvet",
        }
    }
}

/// Friction model for surface interactions
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FrictionModel {
    Static,
    Kinetic,
    Viscous,
    Coulomb,
}

impl FrictionModel {
    pub fn calculate_friction(&self, velocity: Vec3, friction_coefficient: f32) -> Vec3 {
        match self {
            FrictionModel::Static => {
                if velocity.length() < 0.001 {
                    Vec3::ZERO
                } else {
                    -velocity.normalize() * friction_coefficient * 0.5
                }
            }
            FrictionModel::Kinetic => -velocity.normalize() * friction_coefficient,
            FrictionModel::Viscous => -velocity * friction_coefficient,
            FrictionModel::Coulomb => {
                let speed = velocity.length();
                if speed < 0.001 {
                    Vec3::ZERO
                } else {
                    -velocity / speed * friction_coefficient * speed.min(1.0)
                }
            }
        }
    }

    pub fn get_name(&self) -> &str {
        match self {
            FrictionModel::Static => "Static",
            FrictionModel::Kinetic => "Kinetic",
            FrictionModel::Viscous => "Viscous",
            FrictionModel::Coulomb => "Coulomb",
        }
    }
}

/// Complete fabric material definition
#[derive(Clone, Debug)]
pub struct FabricMaterial {
    pub fabric_type: FabricType,
    pub friction_model: FrictionModel,
    pub static_friction: f32,
    pub kinetic_friction: f32,
    pub thickness: f32,
    pub stretch_resistance: f32,
    pub shear_resistance: f32,
    pub bending_resistance: f32,
}

impl FabricMaterial {
    pub fn new(fabric_type: FabricType) -> Self {
        Self {
            fabric_type,
            friction_model: FrictionModel::Kinetic,
            static_friction: 0.4,
            kinetic_friction: 0.3,
            thickness: 0.001,
            stretch_resistance: fabric_type.get_stiffness(),
            shear_resistance: fabric_type.get_stiffness() * 0.5,
            bending_resistance: fabric_type.get_stiffness() * 0.1,
        }
    }

    pub fn from_presets(fabric_type: FabricType) -> Self {
        let mut material = Self::new(fabric_type);

        match fabric_type {
            FabricType::Silk => {
                material.static_friction = 0.2;
                material.kinetic_friction = 0.15;
                material.thickness = 0.0005;
            }
            FabricType::Leather => {
                material.static_friction = 0.6;
                material.kinetic_friction = 0.5;
                material.thickness = 0.002;
                material.stretch_resistance = 0.98;
            }
            FabricType::Denim => {
                material.static_friction = 0.5;
                material.kinetic_friction = 0.4;
                material.thickness = 0.0015;
            }
            _ => {}
        }

        material
    }

    pub fn set_friction_model(&mut self, model: FrictionModel) {
        self.friction_model = model;
    }

    pub fn set_static_friction(&mut self, friction: f32) {
        self.static_friction = friction.clamp(0.0, 1.0);
    }

    pub fn set_kinetic_friction(&mut self, friction: f32) {
        self.kinetic_friction = friction.clamp(0.0, 1.0);
    }

    pub fn set_thickness(&mut self, thickness: f32) {
        self.thickness = thickness.max(0.0001);
    }

    pub fn get_mass_per_unit_area(&self) -> f32 {
        self.fabric_type.get_density() * self.thickness
    }

    pub fn get_damping_factor(&self) -> f32 {
        self.fabric_type.get_damping()
    }

    pub fn get_tear_threshold(&self) -> f32 {
        self.fabric_type.get_tear_resistance() * 2.5
    }

    pub fn get_name(&self) -> String {
        format!(
            "{} ({})",
            self.fabric_type.get_name(),
            self.friction_model.get_name()
        )
    }

    pub fn calculate_particle_mass(&self, area: f32) -> f32 {
        self.get_mass_per_unit_area() * area
    }

    pub fn apply_friction(&self, velocity: Vec3) -> Vec3 {
        let friction_coefficient = if velocity.length() < 0.01 {
            self.static_friction
        } else {
            self.kinetic_friction
        };
        self.friction_model.calculate_friction(velocity, friction_coefficient)
    }

    pub fn scale_stretch_resistance(&mut self, scale: f32) {
        self.stretch_resistance *= scale.clamp(0.1, 10.0);
    }

    pub fn scale_shear_resistance(&mut self, scale: f32) {
        self.shear_resistance *= scale.clamp(0.1, 10.0);
    }

    pub fn scale_bending_resistance(&mut self, scale: f32) {
        self.bending_resistance *= scale.clamp(0.1, 10.0);
    }
}

impl Default for FabricMaterial {
    fn default() -> Self {
        Self::new(FabricType::Cotton)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fabric_type_cotton_density() {
        assert_eq!(FabricType::Cotton.get_density(), 1.5);
    }

    #[test]
    fn test_fabric_type_silk_density() {
        assert_eq!(FabricType::Silk.get_density(), 1.3);
    }

    #[test]
    fn test_fabric_type_cotton_stiffness() {
        assert_eq!(FabricType::Cotton.get_stiffness(), 0.85);
    }

    #[test]
    fn test_fabric_type_leather_stiffness() {
        assert_eq!(FabricType::Leather.get_stiffness(), 0.95);
    }

    #[test]
    fn test_fabric_type_cotton_damping() {
        assert_eq!(FabricType::Cotton.get_damping(), 0.98);
    }

    #[test]
    fn test_fabric_type_denim_damping() {
        assert_eq!(FabricType::Denim.get_damping(), 0.99);
    }

    #[test]
    fn test_fabric_type_cotton_tear_resistance() {
        assert_eq!(FabricType::Cotton.get_tear_resistance(), 0.6);
    }

    #[test]
    fn test_fabric_type_leather_tear_resistance() {
        assert_eq!(FabricType::Leather.get_tear_resistance(), 0.9);
    }

    #[test]
    fn test_fabric_type_cotton_name() {
        assert_eq!(FabricType::Cotton.get_name(), "Cotton");
    }

    #[test]
    fn test_fabric_type_all_types() {
        let types = vec![
            FabricType::Cotton,
            FabricType::Silk,
            FabricType::Wool,
            FabricType::Linen,
            FabricType::Polyester,
            FabricType::Leather,
            FabricType::Denim,
            FabricType::Velvet,
        ];

        for fabric_type in types {
            assert!(fabric_type.get_density() > 0.0);
            assert!(fabric_type.get_stiffness() > 0.0);
            assert!(fabric_type.get_damping() > 0.0);
            assert!(fabric_type.get_tear_resistance() > 0.0);
        }
    }

    #[test]
    fn test_friction_model_static() {
        let model = FrictionModel::Static;
        let velocity = Vec3::new(0.5, 0.0, 0.0);
        let friction = model.calculate_friction(velocity, 0.4);
        assert!(friction.x < 0.0);
    }

    #[test]
    fn test_friction_model_static_zero_velocity() {
        let model = FrictionModel::Static;
        let friction = model.calculate_friction(Vec3::ZERO, 0.4);
        assert_eq!(friction, Vec3::ZERO);
    }

    #[test]
    fn test_friction_model_kinetic() {
        let model = FrictionModel::Kinetic;
        let velocity = Vec3::new(1.0, 0.0, 0.0);
        let friction = model.calculate_friction(velocity, 0.3);
        assert!(friction.x < 0.0);
    }

    #[test]
    fn test_friction_model_viscous() {
        let model = FrictionModel::Viscous;
        let velocity = Vec3::new(1.0, 2.0, 3.0);
        let friction = model.calculate_friction(velocity, 0.1);
        assert!(friction.length() > 0.0);
    }

    #[test]
    fn test_friction_model_coulomb() {
        let model = FrictionModel::Coulomb;
        let velocity = Vec3::new(1.0, 0.0, 0.0);
        let friction = model.calculate_friction(velocity, 0.4);
        assert!(friction.x < 0.0);
    }

    #[test]
    fn test_friction_model_names() {
        assert_eq!(FrictionModel::Static.get_name(), "Static");
        assert_eq!(FrictionModel::Kinetic.get_name(), "Kinetic");
        assert_eq!(FrictionModel::Viscous.get_name(), "Viscous");
        assert_eq!(FrictionModel::Coulomb.get_name(), "Coulomb");
    }

    #[test]
    fn test_fabric_material_creation() {
        let material = FabricMaterial::new(FabricType::Cotton);
        assert_eq!(material.fabric_type, FabricType::Cotton);
        assert_eq!(material.friction_model, FrictionModel::Kinetic);
    }

    #[test]
    fn test_fabric_material_from_presets_silk() {
        let material = FabricMaterial::from_presets(FabricType::Silk);
        assert_eq!(material.static_friction, 0.2);
        assert_eq!(material.kinetic_friction, 0.15);
    }

    #[test]
    fn test_fabric_material_from_presets_leather() {
        let material = FabricMaterial::from_presets(FabricType::Leather);
        assert_eq!(material.static_friction, 0.6);
        assert_eq!(material.kinetic_friction, 0.5);
    }

    #[test]
    fn test_fabric_material_set_friction_model() {
        let mut material = FabricMaterial::new(FabricType::Cotton);
        material.set_friction_model(FrictionModel::Static);
        assert_eq!(material.friction_model, FrictionModel::Static);
    }

    #[test]
    fn test_fabric_material_set_static_friction() {
        let mut material = FabricMaterial::new(FabricType::Cotton);
        material.set_static_friction(0.6);
        assert_eq!(material.static_friction, 0.6);
        material.set_static_friction(2.0);
        assert_eq!(material.static_friction, 1.0);
    }

    #[test]
    fn test_fabric_material_set_kinetic_friction() {
        let mut material = FabricMaterial::new(FabricType::Cotton);
        material.set_kinetic_friction(0.5);
        assert_eq!(material.kinetic_friction, 0.5);
    }

    #[test]
    fn test_fabric_material_set_thickness() {
        let mut material = FabricMaterial::new(FabricType::Cotton);
        material.set_thickness(0.002);
        assert_eq!(material.thickness, 0.002);
        material.set_thickness(0.0);
        assert!(material.thickness > 0.0);
    }

    #[test]
    fn test_fabric_material_mass_per_unit_area() {
        let material = FabricMaterial::new(FabricType::Cotton);
        let mass = material.get_mass_per_unit_area();
        assert!(mass > 0.0);
    }

    #[test]
    fn test_fabric_material_damping_factor() {
        let material = FabricMaterial::new(FabricType::Cotton);
        let damping = material.get_damping_factor();
        assert!(damping > 0.0 && damping <= 1.0);
    }

    #[test]
    fn test_fabric_material_tear_threshold() {
        let material = FabricMaterial::new(FabricType::Cotton);
        let threshold = material.get_tear_threshold();
        assert!(threshold > 0.0);
    }

    #[test]
    fn test_fabric_material_name() {
        let material = FabricMaterial::new(FabricType::Cotton);
        let name = material.get_name();
        assert!(name.contains("Cotton"));
    }

    #[test]
    fn test_fabric_material_calculate_particle_mass() {
        let material = FabricMaterial::new(FabricType::Cotton);
        let mass = material.calculate_particle_mass(1.0);
        assert!(mass > 0.0);
    }

    #[test]
    fn test_fabric_material_apply_friction_static() {
        let material = FabricMaterial::new(FabricType::Cotton);
        let velocity = Vec3::new(0.0001, 0.0, 0.0);
        let friction = material.apply_friction(velocity);
        assert_eq!(friction, Vec3::ZERO);
    }

    #[test]
    fn test_fabric_material_apply_friction_kinetic() {
        let material = FabricMaterial::new(FabricType::Cotton);
        let velocity = Vec3::new(1.0, 0.0, 0.0);
        let friction = material.apply_friction(velocity);
        assert!(friction.length() > 0.0);
    }

    #[test]
    fn test_fabric_material_scale_stretch_resistance() {
        let mut material = FabricMaterial::new(FabricType::Cotton);
        let original = material.stretch_resistance;
        material.scale_stretch_resistance(2.0);
        assert!((material.stretch_resistance - original * 2.0).abs() < 0.001);
    }

    #[test]
    fn test_fabric_material_scale_shear_resistance() {
        let mut material = FabricMaterial::new(FabricType::Cotton);
        let original = material.shear_resistance;
        material.scale_shear_resistance(0.5);
        assert!((material.shear_resistance - original * 0.5).abs() < 0.001);
    }

    #[test]
    fn test_fabric_material_scale_bending_resistance() {
        let mut material = FabricMaterial::new(FabricType::Cotton);
        let original = material.bending_resistance;
        material.scale_bending_resistance(1.5);
        assert!((material.bending_resistance - original * 1.5).abs() < 0.001);
    }

    #[test]
    fn test_fabric_material_default() {
        let material = FabricMaterial::default();
        assert_eq!(material.fabric_type, FabricType::Cotton);
    }

    #[test]
    fn test_fabric_material_different_types() {
        let cotton = FabricMaterial::new(FabricType::Cotton);
        let silk = FabricMaterial::new(FabricType::Silk);
        let denim = FabricMaterial::new(FabricType::Denim);

        assert_ne!(cotton.get_mass_per_unit_area(), silk.get_mass_per_unit_area());
        assert_ne!(cotton.get_tear_threshold(), denim.get_tear_threshold());
    }

    #[test]
    fn test_friction_model_zero_velocity() {
        let models = vec![
            FrictionModel::Static,
            FrictionModel::Kinetic,
            FrictionModel::Viscous,
            FrictionModel::Coulomb,
        ];

        for model in models {
            let friction = model.calculate_friction(Vec3::ZERO, 0.5);
            assert!(friction.length() < 0.01);
        }
    }
}
