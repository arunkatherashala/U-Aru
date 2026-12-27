//! Character database and tracking system.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Hash, Eq)]
pub enum CharacterRelationship {
    Parent, Child, Sibling, Spouse, Friend, Enemy, Mentor, Student, Colleague, Stranger,
}

impl CharacterRelationship {
    pub fn get_description(&self) -> &'static str {
        match self {
            CharacterRelationship::Parent => "Parent",
            CharacterRelationship::Child => "Child",
            CharacterRelationship::Sibling => "Sibling",
            CharacterRelationship::Spouse => "Spouse",
            CharacterRelationship::Friend => "Friend",
            CharacterRelationship::Enemy => "Enemy",
            CharacterRelationship::Mentor => "Mentor",
            CharacterRelationship::Student => "Student",
            CharacterRelationship::Colleague => "Colleague",
            CharacterRelationship::Stranger => "Stranger",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CharacterArcStage {
    Exposition, RisingAction, Climax, FallingAction, Resolution,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Character {
    pub name: String,
    pub age: Option<usize>,
    pub description: String,
    pub role: String,
    pub scenes: Vec<String>,
    pub motivation: String,
    pub arc_stage: CharacterArcStage,
    pub appearance_notes: String,
    pub backstory: String,
    pub relationships: HashMap<String, CharacterRelationship>,
}

impl Character {
    pub fn new(name: String) -> Self {
        Character {
            name,
            age: None,
            description: String::new(),
            role: String::new(),
            scenes: Vec::new(),
            motivation: String::new(),
            arc_stage: CharacterArcStage::Exposition,
            appearance_notes: String::new(),
            backstory: String::new(),
            relationships: HashMap::new(),
        }
    }

    pub fn with_age(mut self, age: usize) -> Self {
        self.age = Some(age);
        self
    }

    pub fn with_description(mut self, desc: String) -> Self {
        self.description = desc;
        self
    }

    pub fn with_role(mut self, role: String) -> Self {
        self.role = role;
        self
    }

    pub fn with_motivation(mut self, motive: String) -> Self {
        self.motivation = motive;
        self
    }

    pub fn with_arc_stage(mut self, stage: CharacterArcStage) -> Self {
        self.arc_stage = stage;
        self
    }

    pub fn add_scene(&mut self, scene_id: String) {
        if !self.scenes.contains(&scene_id) {
            self.scenes.push(scene_id);
        }
    }

    pub fn add_relationship(&mut self, other: String, relationship: CharacterRelationship) {
        self.relationships.insert(other, relationship);
    }

    pub fn get_relationship(&self, other: &str) -> Option<&CharacterRelationship> {
        self.relationships.get(other)
    }

    pub fn has_relationship_with(&self, other: &str) -> bool {
        self.relationships.contains_key(other)
    }

    pub fn get_all_related_characters(&self) -> Vec<String> {
        let mut chars: Vec<_> = self.relationships.keys().cloned().collect();
        chars.sort();
        chars
    }

    pub fn get_summary(&self) -> String {
        let age_str = self.age.map(|a| format!("({})", a)).unwrap_or_default();
        format!("{} {} - {} - {} scenes", self.name, age_str, self.role, self.scenes.len())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CharacterDatabase {
    pub characters: HashMap<String, Character>,
}

impl CharacterDatabase {
    pub fn new() -> Self {
        CharacterDatabase { characters: HashMap::new() }
    }

    pub fn add_character(&mut self, character: Character) {
        self.characters.insert(character.name.clone(), character);
    }

    pub fn get_character(&self, name: &str) -> Option<&Character> {
        self.characters.get(name)
    }

    pub fn get_character_mut(&mut self, name: &str) -> Option<&mut Character> {
        self.characters.get_mut(name)
    }

    pub fn has_character(&self, name: &str) -> bool {
        self.characters.contains_key(name)
    }

    pub fn remove_character(&mut self, name: &str) -> Option<Character> {
        self.characters.remove(name)
    }

    pub fn get_all_characters(&self) -> Vec<&Character> {
        let mut chars: Vec<_> = self.characters.values().collect();
        chars.sort_by(|a, b| a.name.cmp(&b.name));
        chars
    }

    pub fn get_characters_by_role(&self, role: &str) -> Vec<&Character> {
        self.get_all_characters()
            .into_iter()
            .filter(|c| c.role.contains(role))
            .collect()
    }

    pub fn get_characters_in_scene(&self, scene_id: &str) -> Vec<&Character> {
        self.get_all_characters()
            .into_iter()
            .filter(|c| c.scenes.contains(&scene_id.to_string()))
            .collect()
    }

    pub fn get_characters_by_age_range(&self, min: usize, max: usize) -> Vec<&Character> {
        self.get_all_characters()
            .into_iter()
            .filter(|c| {
                if let Some(age) = c.age {
                    age >= min && age <= max
                } else {
                    false
                }
            })
            .collect()
    }

    pub fn get_character_count(&self) -> usize {
        self.characters.len()
    }

    pub fn generate_relationship_matrix(&self) -> RelationshipMatrix {
        let characters: Vec<_> = self.get_all_characters().iter().map(|c| c.name.clone()).collect();
        let mut matrix = HashMap::new();

        for char1 in &characters {
            if let Some(c1) = self.get_character(char1) {
                for (char2, rel) in &c1.relationships {
                    let key = format!("{} -> {}", char1, char2);
                    matrix.insert(key, rel.clone());
                }
            }
        }

        RelationshipMatrix { characters, relationships: matrix }
    }

    pub fn get_main_characters(&self) -> Vec<&Character> {
        self.get_all_characters()
            .into_iter()
            .filter(|c| c.role.contains("Main") || c.role.contains("Protagonist") || c.role.contains("Antagonist"))
            .collect()
    }

    pub fn get_scene_appearances_summary(&self) -> HashMap<String, usize> {
        let mut summary = HashMap::new();
        for char in self.get_all_characters() {
            summary.insert(char.name.clone(), char.scenes.len());
        }
        summary
    }

    pub fn generate_cast_list(&self) -> Vec<(String, String, usize)> {
        let mut cast: Vec<_> = self.get_all_characters()
            .iter()
            .map(|c| (c.name.clone(), c.role.clone(), c.scenes.len()))
            .collect();
        cast.sort_by(|a, b| b.2.cmp(&a.2));
        cast
    }

    pub fn get_characters_with_arc(&self, arc: &CharacterArcStage) -> Vec<&Character> {
        self.get_all_characters()
            .into_iter()
            .filter(|c| c.arc_stage == *arc)
            .collect()
    }

    pub fn get_all_unique_roles(&self) -> Vec<String> {
        let mut roles: HashSet<_> = HashSet::new();
        for char in self.get_all_characters() {
            roles.insert(char.role.clone());
        }
        let mut result: Vec<_> = roles.into_iter().collect();
        result.sort();
        result
    }
}

impl Default for CharacterDatabase {
    fn default() -> Self { Self::new() }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RelationshipMatrix {
    pub characters: Vec<String>,
    pub relationships: HashMap<String, CharacterRelationship>,
}

impl RelationshipMatrix {
    pub fn get_relationships_for(&self, character: &str) -> Vec<(String, CharacterRelationship)> {
        let mut rels = Vec::new();
        for (key, rel) in &self.relationships {
            if key.starts_with(&format!("{} ->", character)) {
                if let Some(other) = key.split(" -> ").nth(1) {
                    rels.push((other.to_string(), rel.clone()));
                }
            }
        }
        rels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_character_creation() {
        let char = Character::new("John".to_string());
        assert_eq!(char.name, "John");
        assert_eq!(char.age, None);
    }

    #[test]
    fn test_character_with_age() {
        let char = Character::new("John".to_string()).with_age(30);
        assert_eq!(char.age, Some(30));
    }

    #[test]
    fn test_character_with_role() {
        let char = Character::new("John".to_string()).with_role("Protagonist".to_string());
        assert_eq!(char.role, "Protagonist");
    }

    #[test]
    fn test_character_add_scene() {
        let mut char = Character::new("John".to_string());
        char.add_scene("SC-001".to_string());
        char.add_scene("SC-001".to_string());
        assert_eq!(char.scenes.len(), 1);
    }

    #[test]
    fn test_character_add_relationship() {
        let mut char = Character::new("John".to_string());
        char.add_relationship("Mary".to_string(), CharacterRelationship::Spouse);
        assert_eq!(char.get_relationship("Mary"), Some(&CharacterRelationship::Spouse));
    }

    #[test]
    fn test_character_get_summary() {
        let mut char = Character::new("John".to_string())
            .with_age(30)
            .with_role("Protagonist".to_string());
        char.add_scene("SC-001".to_string());

        let summary = char.get_summary();
        assert!(summary.contains("John"));
        assert!(summary.contains("30"));
    }

    #[test]
    fn test_character_database_creation() {
        let db = CharacterDatabase::new();
        assert_eq!(db.get_character_count(), 0);
    }

    #[test]
    fn test_add_character() {
        let mut db = CharacterDatabase::new();
        let char = Character::new("John".to_string());
        db.add_character(char);
        assert_eq!(db.get_character_count(), 1);
    }

    #[test]
    fn test_get_character() {
        let mut db = CharacterDatabase::new();
        let char = Character::new("John".to_string());
        db.add_character(char);

        assert!(db.get_character("John").is_some());
    }

    #[test]
    fn test_has_character() {
        let mut db = CharacterDatabase::new();
        let char = Character::new("John".to_string());
        db.add_character(char);

        assert!(db.has_character("John"));
        assert!(!db.has_character("Mary"));
    }

    #[test]
    fn test_remove_character() {
        let mut db = CharacterDatabase::new();
        let char = Character::new("John".to_string());
        db.add_character(char);

        let removed = db.remove_character("John");
        assert!(removed.is_some());
        assert_eq!(db.get_character_count(), 0);
    }

    #[test]
    fn test_get_characters_by_role() {
        let mut db = CharacterDatabase::new();
        let c1 = Character::new("John".to_string()).with_role("Protagonist".to_string());
        let c2 = Character::new("Mary".to_string()).with_role("Protagonist".to_string());

        db.add_character(c1);
        db.add_character(c2);

        let protagonists = db.get_characters_by_role("Protagonist");
        assert_eq!(protagonists.len(), 2);
    }

    #[test]
    fn test_get_characters_in_scene() {
        let mut db = CharacterDatabase::new();
        let mut c1 = Character::new("John".to_string());
        let mut c2 = Character::new("Mary".to_string());

        c1.add_scene("SC-001".to_string());
        c2.add_scene("SC-002".to_string());

        db.add_character(c1);
        db.add_character(c2);

        let in_scene = db.get_characters_in_scene("SC-001");
        assert_eq!(in_scene.len(), 1);
    }

    #[test]
    fn test_get_characters_by_age_range() {
        let mut db = CharacterDatabase::new();
        let c1 = Character::new("John".to_string()).with_age(25);
        let c2 = Character::new("Mary".to_string()).with_age(35);
        let c3 = Character::new("Bob".to_string()).with_age(50);

        db.add_character(c1);
        db.add_character(c2);
        db.add_character(c3);

        let chars = db.get_characters_by_age_range(20, 40);
        assert_eq!(chars.len(), 2);
    }

    #[test]
    fn test_generate_cast_list() {
        let mut db = CharacterDatabase::new();
        let mut c1 = Character::new("John".to_string());
        let mut c2 = Character::new("Mary".to_string());

        c1.add_scene("SC-001".to_string());
        c1.add_scene("SC-002".to_string());
        c2.add_scene("SC-003".to_string());

        db.add_character(c1);
        db.add_character(c2);

        let cast = db.generate_cast_list();
        assert_eq!(cast[0].0, "John");
    }

    #[test]
    fn test_get_characters_with_arc() {
        let mut db = CharacterDatabase::new();
        let c1 = Character::new("John".to_string())
            .with_arc_stage(CharacterArcStage::Climax);
        let c2 = Character::new("Mary".to_string())
            .with_arc_stage(CharacterArcStage::Exposition);

        db.add_character(c1);
        db.add_character(c2);

        let climax = db.get_characters_with_arc(&CharacterArcStage::Climax);
        assert_eq!(climax.len(), 1);
    }

    #[test]
    fn test_get_all_unique_roles() {
        let mut db = CharacterDatabase::new();
        let c1 = Character::new("John".to_string()).with_role("Protagonist".to_string());
        let c2 = Character::new("Mary".to_string()).with_role("Protagonist".to_string());
        let c3 = Character::new("Bob".to_string()).with_role("Antagonist".to_string());

        db.add_character(c1);
        db.add_character(c2);
        db.add_character(c3);

        let roles = db.get_all_unique_roles();
        assert_eq!(roles.len(), 2);
    }

    #[test]
    fn test_relationship_description() {
        assert_eq!(CharacterRelationship::Parent.get_description(), "Parent");
        assert_eq!(CharacterRelationship::Spouse.get_description(), "Spouse");
    }

    #[test]
    fn test_relationship_matrix() {
        let mut db = CharacterDatabase::new();
        let mut c = Character::new("John".to_string());
        c.add_relationship("Mary".to_string(), CharacterRelationship::Spouse);
        db.add_character(c);

        let matrix = db.generate_relationship_matrix();
        assert!(matrix.characters.contains(&"John".to_string()));
    }

    #[test]
    fn test_get_all_related_characters() {
        let mut char = Character::new("John".to_string());
        char.add_relationship("Mary".to_string(), CharacterRelationship::Spouse);
        char.add_relationship("Bob".to_string(), CharacterRelationship::Friend);

        let related = char.get_all_related_characters();
        assert_eq!(related.len(), 2);
    }

    #[test]
    fn test_get_main_characters() {
        let mut db = CharacterDatabase::new();
        let c1 = Character::new("John".to_string()).with_role("Protagonist".to_string());
        let c2 = Character::new("Mary".to_string()).with_role("Supporting".to_string());

        db.add_character(c1);
        db.add_character(c2);

        let main = db.get_main_characters();
        assert_eq!(main.len(), 1);
    }
}
