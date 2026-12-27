//! Character and creature template library

use crate::generator::{GeneratorConfig, BodyType};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct CharacterTemplate {
    pub name: String,
    pub category: String,
    pub config: GeneratorConfig,
}

#[derive(Clone, Debug)]
pub struct CreatureTemplate {
    pub name: String,
    pub species: String,
    pub bone_count: usize,
}

pub struct TemplateLibrary {
    character_templates: HashMap<String, CharacterTemplate>,
    creature_templates: HashMap<String, CreatureTemplate>,
}

impl Default for TemplateLibrary {
    fn default() -> Self {
        Self::new()
    }
}

impl TemplateLibrary {
    pub fn new() -> Self {
        let mut lib = TemplateLibrary {
            character_templates: HashMap::new(),
            creature_templates: HashMap::new(),
        };
        lib.load_defaults();
        lib
    }

    fn load_defaults(&mut self) {
        let tall = CharacterTemplate {
            name: "Tall Human".into(),
            category: "humanoid".into(),
            config: GeneratorConfig {
                height: 1.9,
                body_type: BodyType::Ectomorph,
                age: 25.0,
                shoulder_width: 1.1,
                leg_length: 1.15,
                torso_length: 0.95,
                head_size: 1.0,
                arm_length: 1.1,
                bone_count: 65,
            },
        };
        self.character_templates.insert("tall_human".into(), tall);

        let avg = CharacterTemplate {
            name: "Average Human".into(),
            category: "humanoid".into(),
            config: GeneratorConfig::default(),
        };
        self.character_templates.insert("average_human".into(), avg);

        let short = CharacterTemplate {
            name: "Short Human".into(),
            category: "humanoid".into(),
            config: GeneratorConfig {
                height: 1.5,
                body_type: BodyType::Endomorph,
                age: 25.0,
                shoulder_width: 0.9,
                leg_length: 0.85,
                torso_length: 1.05,
                head_size: 1.0,
                arm_length: 0.9,
                bone_count: 65,
            },
        };
        self.character_templates.insert("short_human".into(), short);

        let alien = CreatureTemplate {
            name: "Humanoid Alien".into(),
            species: "alien".into(),
            bone_count: 70,
        };
        self.creature_templates.insert("humanoid_alien".into(), alien);

        let quad = CreatureTemplate {
            name: "Quadruped".into(),
            species: "fantasy_beast".into(),
            bone_count: 60,
        };
        self.creature_templates.insert("quadruped".into(), quad);
    }

    pub fn character(&self, name: &str) -> Option<&CharacterTemplate> {
        self.character_templates.get(name)
    }

    pub fn creature(&self, name: &str) -> Option<&CreatureTemplate> {
        self.creature_templates.get(name)
    }

    pub fn list_characters(&self) -> Vec<&str> {
        self.character_templates.keys().map(|k| k.as_str()).collect()
    }

    pub fn list_creatures(&self) -> Vec<&str> {
        self.creature_templates.keys().map(|k| k.as_str()).collect()
    }
}
