use glam::{Vec3, Quat};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BodyType {
    Ectomorph,
    Mesomorph,
    Endomorph,
    Custom(f32, f32, f32),
}

#[derive(Clone, Debug)]
pub struct Physique {
    pub height: f32,
    pub arm_length: f32,
    pub leg_length: f32,
    pub torso_length: f32,
    pub shoulder_width: f32,
    pub hip_width: f32,
    pub muscle_mass: f32,
    pub body_fat: f32,
}

impl Physique {
    pub fn new(height: f32) -> Self {
        Self {
            height,
            arm_length: height * 0.38,
            leg_length: height * 0.50,
            torso_length: height * 0.35,
            shoulder_width: height * 0.25,
            hip_width: height * 0.20,
            muscle_mass: 0.5,
            body_fat: 0.2,
        }
    }

    pub fn scale_to_height(mut self, new_height: f32) -> Self {
        let scale = new_height / self.height;
        self.height = new_height;
        self.arm_length *= scale;
        self.leg_length *= scale;
        self.torso_length *= scale;
        self.shoulder_width *= scale;
        self.hip_width *= scale;
        self
    }

    pub fn with_muscle_mass(mut self, mass: f32) -> Self {
        self.muscle_mass = mass.max(0.0).min(1.0);
        self
    }

    pub fn with_body_fat(mut self, fat: f32) -> Self {
        self.body_fat = fat.max(0.0).min(1.0);
        self
    }

    pub fn validate(&self) -> bool {
        self.height > 0.0 && self.arm_length > 0.0 && self.leg_length > 0.0 && 
        self.torso_length > 0.0 && self.shoulder_width > 0.0 && self.hip_width > 0.0 &&
        self.muscle_mass >= 0.0 && self.muscle_mass <= 1.0 && 
        self.body_fat >= 0.0 && self.body_fat <= 1.0
    }
}

#[derive(Clone, Debug)]
pub struct ParametricShape {
    pub vertices: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub metadata: HashMap<String, f32>,
}

impl ParametricShape {
    pub fn new() -> Self {
        Self { vertices: Vec::new(), normals: Vec::new(), metadata: HashMap::new() }
    }

    pub fn vertex_count(&self) -> usize { self.vertices.len() }
    pub fn normal_count(&self) -> usize { self.normals.len() }

    pub fn scale(&mut self, factor: f32) {
        for v in &mut self.vertices { *v *= factor; }
    }

    pub fn translate(&mut self, offset: Vec3) {
        for v in &mut self.vertices { *v += offset; }
    }

    pub fn compute_bounds(&self) -> (Vec3, Vec3) {
        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);
        for v in &self.vertices {
            min = min.min(*v);
            max = max.max(*v);
        }
        (min, max)
    }
}

impl Default for ParametricShape {
    fn default() -> Self { Self::new() }
}

#[derive(Clone, Debug)]
pub struct CharacterBlueprint {
    pub body_type: BodyType,
    pub physique: Physique,
    pub skin_tone: Vec3,
    pub hair_color: Vec3,
    pub eye_color: Vec3,
    pub variations: HashMap<String, f32>,
}

impl CharacterBlueprint {
    pub fn new(body_type: BodyType, height: f32) -> Self {
        Self {
            body_type,
            physique: Physique::new(height),
            skin_tone: Vec3::new(0.9, 0.7, 0.6),
            hair_color: Vec3::new(0.3, 0.2, 0.1),
            eye_color: Vec3::new(0.2, 0.3, 0.6),
            variations: HashMap::new(),
        }
    }

    pub fn with_skin_tone(mut self, color: Vec3) -> Self { self.skin_tone = color.clamp(Vec3::ZERO, Vec3::ONE); self }
    pub fn with_hair_color(mut self, color: Vec3) -> Self { self.hair_color = color.clamp(Vec3::ZERO, Vec3::ONE); self }
    pub fn with_variation(mut self, key: String, value: f32) -> Self { self.variations.insert(key, value); self }

    pub fn validate(&self) -> bool {
        self.physique.validate() && self.skin_tone.length() > 0.0 && 
        self.hair_color.length() >= 0.0 && self.eye_color.length() > 0.0
    }
}

pub struct CharacterGenerator {
    generation_time_ms: f32,
}

impl CharacterGenerator {
    pub fn new() -> Self { Self { generation_time_ms: 0.0 } }

    pub fn generate(&mut self, blueprint: &CharacterBlueprint) -> Result<GeneratedCharacter, String> {
        let start = Instant::now();
        if !blueprint.validate() { return Err("Invalid character blueprint".to_string()); }

        let mut character = GeneratedCharacter::new(blueprint.clone());
        self.generate_head(&blueprint.physique, &mut character);
        self.generate_torso(&blueprint.physique, &mut character);
        self.generate_limbs(&blueprint.physique, &mut character);
        self.apply_variations(blueprint, &mut character);

        self.generation_time_ms = start.elapsed().as_secs_f32() * 1000.0;
        if self.generation_time_ms > 5000.0 {
            return Err(format!("Generation took too long: {} ms", self.generation_time_ms));
        }
        Ok(character)
    }

    fn generate_head(&self, physique: &Physique, character: &mut GeneratedCharacter) {
        let head_radius = physique.height * 0.08;
        let mut head_shape = ParametricShape::new();
        head_shape.vertices.push(Vec3::new(0.0, 0.0, 0.0));
        head_shape.vertices.push(Vec3::new(head_radius, 0.0, 0.0));
        head_shape.vertices.push(Vec3::new(0.0, head_radius * 1.3, 0.0));
        head_shape.metadata.insert("radius".to_string(), head_radius);
        character.body_parts.insert("head".to_string(), head_shape);
    }

    fn generate_torso(&self, physique: &Physique, character: &mut GeneratedCharacter) {
        let torso_width = physique.shoulder_width;
        let torso_height = physique.torso_length;
        let mut torso_shape = ParametricShape::new();
        torso_shape.vertices.push(Vec3::new(-torso_width / 2.0, 0.0, 0.0));
        torso_shape.vertices.push(Vec3::new(torso_width / 2.0, 0.0, 0.0));
        torso_shape.vertices.push(Vec3::new(torso_width / 2.0, torso_height, 0.0));
        torso_shape.vertices.push(Vec3::new(-torso_width / 2.0, torso_height, 0.0));
        torso_shape.metadata.insert("width".to_string(), torso_width);
        torso_shape.metadata.insert("height".to_string(), torso_height);
        character.body_parts.insert("torso".to_string(), torso_shape);
    }

    fn generate_limbs(&self, physique: &Physique, character: &mut GeneratedCharacter) {
        let arm_length = physique.arm_length;
        let leg_length = physique.leg_length;
        for arm_name in &["left_arm", "right_arm"] {
            let mut arm_shape = ParametricShape::new();
            arm_shape.vertices.push(Vec3::ZERO);
            arm_shape.vertices.push(Vec3::new(0.0, arm_length, 0.0));
            arm_shape.metadata.insert("length".to_string(), arm_length);
            character.body_parts.insert(arm_name.to_string(), arm_shape);
        }
        for leg_name in &["left_leg", "right_leg"] {
            let mut leg_shape = ParametricShape::new();
            leg_shape.vertices.push(Vec3::ZERO);
            leg_shape.vertices.push(Vec3::new(0.0, -leg_length, 0.0));
            leg_shape.metadata.insert("length".to_string(), leg_length);
            character.body_parts.insert(leg_name.to_string(), leg_shape);
        }
    }

    fn apply_variations(&self, blueprint: &CharacterBlueprint, character: &mut GeneratedCharacter) {
        for (key, value) in &blueprint.variations {
            if let Some(shape) = character.body_parts.get_mut(key) {
                shape.metadata.insert(key.clone(), *value);
            }
        }
    }

    pub fn get_generation_time_ms(&self) -> f32 { self.generation_time_ms }
}

impl Default for CharacterGenerator {
    fn default() -> Self { Self::new() }
}

#[derive(Clone, Debug)]
pub struct GeneratedCharacter {
    pub blueprint: CharacterBlueprint,
    pub body_parts: HashMap<String, ParametricShape>,
    pub joint_positions: HashMap<String, Vec3>,
}

impl GeneratedCharacter {
    pub fn new(blueprint: CharacterBlueprint) -> Self {
        Self { blueprint, body_parts: HashMap::new(), joint_positions: HashMap::new() }
    }

    pub fn body_part_count(&self) -> usize { self.body_parts.len() }
    pub fn total_vertices(&self) -> usize { self.body_parts.values().map(|s| s.vertex_count()).sum() }
}

pub fn generate_character(body_type: BodyType, height: f32) -> Result<GeneratedCharacter, String> {
    let blueprint = CharacterBlueprint::new(body_type, height);
    let mut generator = CharacterGenerator::new();
    generator.generate(&blueprint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn test_physique_new() { let p = Physique::new(180.0); assert_eq!(p.height, 180.0); }
    #[test] fn test_physique_scale() { let p = Physique::new(180.0).scale_to_height(200.0); assert_eq!(p.height, 200.0); }
    #[test] fn test_physique_muscle() { let p = Physique::new(180.0).with_muscle_mass(0.8); assert_eq!(p.muscle_mass, 0.8); }
    #[test] fn test_physique_fat() { let p = Physique::new(180.0).with_body_fat(0.25); assert_eq!(p.body_fat, 0.25); }
    #[test] fn test_physique_clamp_muscle() { let p = Physique::new(180.0).with_muscle_mass(1.5); assert_eq!(p.muscle_mass, 1.0); }
    #[test] fn test_physique_clamp_fat() { let p = Physique::new(180.0).with_body_fat(-0.1); assert_eq!(p.body_fat, 0.0); }
    #[test] fn test_physique_validate() { assert!(Physique::new(180.0).validate()); }
    #[test] fn test_shape_new() { let s = ParametricShape::new(); assert_eq!(s.vertex_count(), 0); }
    #[test] fn test_shape_scale() { let mut s = ParametricShape::new(); s.vertices.push(Vec3::ONE); s.scale(2.0); assert_eq!(s.vertices[0], Vec3::splat(2.0)); }
    #[test] fn test_shape_translate() { let mut s = ParametricShape::new(); s.vertices.push(Vec3::ONE); s.translate(Vec3::ONE); assert_eq!(s.vertices[0], Vec3::splat(2.0)); }
    #[test] fn test_shape_bounds() { let mut s = ParametricShape::new(); s.vertices.push(Vec3::ZERO); s.vertices.push(Vec3::splat(10.0)); let (min, max) = s.compute_bounds(); assert_eq!(min, Vec3::ZERO); assert_eq!(max, Vec3::splat(10.0)); }
    #[test] fn test_blueprint_new() { let bp = CharacterBlueprint::new(BodyType::Mesomorph, 180.0); assert_eq!(bp.body_type, BodyType::Mesomorph); }
    #[test] fn test_blueprint_skin() { let bp = CharacterBlueprint::new(BodyType::Ectomorph, 170.0).with_skin_tone(Vec3::new(0.8, 0.6, 0.5)); assert!(bp.skin_tone.length() > 0.0); }
    #[test] fn test_blueprint_hair() { let bp = CharacterBlueprint::new(BodyType::Endomorph, 160.0).with_hair_color(Vec3::new(0.5, 0.3, 0.1)); assert!(bp.hair_color.length() > 0.0); }
    #[test] fn test_blueprint_variation() { let bp = CharacterBlueprint::new(BodyType::Mesomorph, 180.0).with_variation("test".to_string(), 0.8); assert_eq!(bp.variations.get("test"), Some(&0.8)); }
    #[test] fn test_blueprint_validate() { assert!(CharacterBlueprint::new(BodyType::Mesomorph, 180.0).validate()); }
    #[test] fn test_generator_new() { let gen = CharacterGenerator::new(); assert_eq!(gen.generation_time_ms, 0.0); }
    #[test] fn test_generator_generate() { let blueprint = CharacterBlueprint::new(BodyType::Mesomorph, 180.0); let mut gen = CharacterGenerator::new(); let result = gen.generate(&blueprint); assert!(result.is_ok()); }
    #[test] fn test_generator_parts() { let blueprint = CharacterBlueprint::new(BodyType::Ectomorph, 180.0); let mut gen = CharacterGenerator::new(); let char = gen.generate(&blueprint).unwrap(); assert!(char.body_parts.len() >= 6); }
    #[test] fn test_generator_vertices() { let blueprint = CharacterBlueprint::new(BodyType::Mesomorph, 180.0); let mut gen = CharacterGenerator::new(); let char = gen.generate(&blueprint).unwrap(); assert!(char.total_vertices() > 0); }
    #[test] fn test_generate_function() { let result = generate_character(BodyType::Mesomorph, 180.0); assert!(result.is_ok()); }
    #[test] fn test_generation_perf() { let blueprint = CharacterBlueprint::new(BodyType::Mesomorph, 180.0); let mut gen = CharacterGenerator::new(); let _ = gen.generate(&blueprint); assert!(gen.generation_time_ms < 5000.0); }
    #[test] fn test_body_type_eq() { assert_eq!(BodyType::Mesomorph, BodyType::Mesomorph); }
    #[test] fn test_custom_body_type() { let bt = BodyType::Custom(0.5, 0.6, 0.7); assert!(matches!(bt, BodyType::Custom(_, _, _))); }
}
