//! Character Creation System: generators, digital doubles, creatures, and rigging

pub mod generator;
pub mod templates;
pub mod anatomy;
pub mod rigging;

pub use generator::{CharacterGenerator, GeneratorConfig, BodyType, GeneratedCharacter};
pub use templates::{CharacterTemplate, CreatureTemplate, TemplateLibrary};
pub use anatomy::{HumanoidAnatomy, ProportionMap};
pub use rigging::{AutoWeights, EyeRig, FacialRig, VertexInfluence};

#[cfg(test)]
mod tests {
    use crate::generator::{CharacterGenerator, GeneratorConfig};

    #[test]
    fn generate_humanoid() {
        let config = GeneratorConfig::default();
        let result = CharacterGenerator::generate_humanoid(config);
        assert!(result.is_ok());

        let character = result.unwrap();
        assert!(character.bones.len() >= 50);
    }
}
