use std::collections::HashMap;

/// Character profile with backstory and attributes
#[derive(Clone, Debug)]
pub struct CharacterProfile {
    pub character_id: String,
    pub name: String,
    pub role: String,
    pub description: String,
    pub age: u32,
    pub background: String,
    pub attributes: HashMap<String, String>,
}

impl CharacterProfile {
    pub fn new(character_id: String, name: String, role: String) -> Self {
        Self {
            character_id,
            name,
            role,
            description: String::new(),
            age: 0,
            background: String::new(),
            attributes: HashMap::new(),
        }
    }

    pub fn with_description(mut self, description: String) -> Self {
        self.description = description;
        self
    }

    pub fn with_age(mut self, age: u32) -> Self {
        self.age = age;
        self
    }

    pub fn with_background(mut self, background: String) -> Self {
        self.background = background;
        self
    }

    pub fn add_attribute(&mut self, key: String, value: String) {
        self.attributes.insert(key, value);
    }

    pub fn get_attribute(&self, key: &str) -> Option<&String> {
        self.attributes.get(key)
    }
}

/// Relationship between two characters
#[derive(Clone, Debug)]
pub struct CharacterRelationship {
    pub character_id_1: String,
    pub character_id_2: String,
    pub relationship_type: String,
    pub description: String,
    pub intensity: u32, // 0-100
}

impl CharacterRelationship {
    pub fn new(
        character_id_1: String,
        character_id_2: String,
        relationship_type: String,
    ) -> Self {
        Self {
            character_id_1,
            character_id_2,
            relationship_type,
            description: String::new(),
            intensity: 50,
        }
    }

    pub fn with_description(mut self, description: String) -> Self {
        self.description = description;
        self
    }

    pub fn with_intensity(mut self, intensity: u32) -> Self {
        self.intensity = intensity.min(100);
        self
    }
}

/// Character database for a project
pub struct CharacterDatabase {
    pub project_id: String,
    pub characters: HashMap<String, CharacterProfile>,
    pub relationships: Vec<CharacterRelationship>,
}

impl CharacterDatabase {
    pub fn new(project_id: String) -> Self {
        Self {
            project_id,
            characters: HashMap::new(),
            relationships: Vec::new(),
        }
    }

    pub fn add_character(&mut self, profile: CharacterProfile) {
        self.characters.insert(profile.character_id.clone(), profile);
    }

    pub fn get_character(&self, character_id: &str) -> Option<&CharacterProfile> {
        self.characters.get(character_id)
    }

    pub fn get_character_mut(&mut self, character_id: &str) -> Option<&mut CharacterProfile> {
        self.characters.get_mut(character_id)
    }

    pub fn remove_character(&mut self, character_id: &str) -> Option<CharacterProfile> {
        self.characters.remove(character_id)
    }

    pub fn add_relationship(&mut self, relationship: CharacterRelationship) {
        self.relationships.push(relationship);
    }

    pub fn get_relationships(&self, character_id: &str) -> Vec<&CharacterRelationship> {
        self.relationships
            .iter()
            .filter(|r| r.character_id_1 == character_id || r.character_id_2 == character_id)
            .collect()
    }

    pub fn character_count(&self) -> usize {
        self.characters.len()
    }

    pub fn get_characters_by_role(&self, role: &str) -> Vec<&CharacterProfile> {
        self.characters
            .values()
            .filter(|c| c.role == role)
            .collect()
    }

    pub fn get_all_characters(&self) -> Vec<&CharacterProfile> {
        self.characters.values().collect()
    }

    pub fn get_main_characters(&self) -> Vec<&CharacterProfile> {
        self.get_characters_by_role("main")
    }

    pub fn get_supporting_characters(&self) -> Vec<&CharacterProfile> {
        self.get_characters_by_role("supporting")
    }
}

impl Default for CharacterDatabase {
    fn default() -> Self {
        Self::new("default".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_character_profile_creation() {
        let profile =
            CharacterProfile::new("c001".to_string(), "John".to_string(), "main".to_string());
        assert_eq!(profile.character_id, "c001");
        assert_eq!(profile.name, "John");
        assert_eq!(profile.role, "main");
    }

    #[test]
    fn test_character_profile_with_description() {
        let profile = CharacterProfile::new("c001".to_string(), "John".to_string(), "main".to_string())
            .with_description("Brave hero".to_string());
        assert_eq!(profile.description, "Brave hero");
    }

    #[test]
    fn test_character_profile_with_age() {
        let profile = CharacterProfile::new("c001".to_string(), "John".to_string(), "main".to_string())
            .with_age(35);
        assert_eq!(profile.age, 35);
    }

    #[test]
    fn test_character_profile_with_background() {
        let profile = CharacterProfile::new("c001".to_string(), "John".to_string(), "main".to_string())
            .with_background("Born in New York".to_string());
        assert_eq!(profile.background, "Born in New York");
    }

    #[test]
    fn test_character_profile_add_attribute() {
        let mut profile =
            CharacterProfile::new("c001".to_string(), "John".to_string(), "main".to_string());
        profile.add_attribute("hair_color".to_string(), "brown".to_string());
        assert_eq!(profile.get_attribute("hair_color"), Some(&"brown".to_string()));
    }

    #[test]
    fn test_character_relationship_creation() {
        let rel = CharacterRelationship::new(
            "c001".to_string(),
            "c002".to_string(),
            "friends".to_string(),
        );
        assert_eq!(rel.character_id_1, "c001");
        assert_eq!(rel.character_id_2, "c002");
        assert_eq!(rel.relationship_type, "friends");
        assert_eq!(rel.intensity, 50);
    }

    #[test]
    fn test_character_relationship_with_description() {
        let rel = CharacterRelationship::new(
            "c001".to_string(),
            "c002".to_string(),
            "rivals".to_string(),
        )
        .with_description("Competing for promotion".to_string());
        assert_eq!(rel.description, "Competing for promotion");
    }

    #[test]
    fn test_character_relationship_with_intensity() {
        let rel = CharacterRelationship::new(
            "c001".to_string(),
            "c002".to_string(),
            "enemies".to_string(),
        )
        .with_intensity(95);
        assert_eq!(rel.intensity, 95);
    }

    #[test]
    fn test_character_relationship_intensity_clamped() {
        let rel = CharacterRelationship::new(
            "c001".to_string(),
            "c002".to_string(),
            "enemies".to_string(),
        )
        .with_intensity(150);
        assert_eq!(rel.intensity, 100);
    }

    #[test]
    fn test_character_database_creation() {
        let db = CharacterDatabase::new("proj01".to_string());
        assert_eq!(db.project_id, "proj01");
        assert_eq!(db.character_count(), 0);
    }

    #[test]
    fn test_character_database_default() {
        let db = CharacterDatabase::default();
        assert_eq!(db.project_id, "default");
    }

    #[test]
    fn test_character_database_add_character() {
        let mut db = CharacterDatabase::new("proj01".to_string());
        let profile =
            CharacterProfile::new("c001".to_string(), "John".to_string(), "main".to_string());
        db.add_character(profile);
        assert_eq!(db.character_count(), 1);
    }

    #[test]
    fn test_character_database_get_character() {
        let mut db = CharacterDatabase::new("proj01".to_string());
        let profile =
            CharacterProfile::new("c001".to_string(), "John".to_string(), "main".to_string());
        db.add_character(profile);
        let retrieved = db.get_character("c001");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name, "John");
    }

    #[test]
    fn test_character_database_remove_character() {
        let mut db = CharacterDatabase::new("proj01".to_string());
        let profile =
            CharacterProfile::new("c001".to_string(), "John".to_string(), "main".to_string());
        db.add_character(profile);
        let removed = db.remove_character("c001");
        assert!(removed.is_some());
        assert_eq!(db.character_count(), 0);
    }

    #[test]
    fn test_character_database_add_relationship() {
        let mut db = CharacterDatabase::new("proj01".to_string());
        let rel = CharacterRelationship::new(
            "c001".to_string(),
            "c002".to_string(),
            "friends".to_string(),
        );
        db.add_relationship(rel);
        assert_eq!(db.relationships.len(), 1);
    }

    #[test]
    fn test_character_database_get_relationships() {
        let mut db = CharacterDatabase::new("proj01".to_string());
        let rel = CharacterRelationship::new(
            "c001".to_string(),
            "c002".to_string(),
            "friends".to_string(),
        );
        db.add_relationship(rel);
        let rels = db.get_relationships("c001");
        assert_eq!(rels.len(), 1);
    }

    #[test]
    fn test_character_database_get_characters_by_role() {
        let mut db = CharacterDatabase::new("proj01".to_string());
        db.add_character(
            CharacterProfile::new("c001".to_string(), "John".to_string(), "main".to_string()),
        );
        db.add_character(
            CharacterProfile::new("c002".to_string(), "Jane".to_string(), "supporting".to_string()),
        );
        let main_chars = db.get_characters_by_role("main");
        assert_eq!(main_chars.len(), 1);
        assert_eq!(main_chars[0].name, "John");
    }

    #[test]
    fn test_character_database_get_main_characters() {
        let mut db = CharacterDatabase::new("proj01".to_string());
        db.add_character(
            CharacterProfile::new("c001".to_string(), "John".to_string(), "main".to_string()),
        );
        db.add_character(
            CharacterProfile::new("c002".to_string(), "Jane".to_string(), "main".to_string()),
        );
        db.add_character(
            CharacterProfile::new("c003".to_string(), "Bob".to_string(), "supporting".to_string()),
        );
        let main_chars = db.get_main_characters();
        assert_eq!(main_chars.len(), 2);
    }

    #[test]
    fn test_character_database_get_supporting_characters() {
        let mut db = CharacterDatabase::new("proj01".to_string());
        db.add_character(
            CharacterProfile::new("c001".to_string(), "John".to_string(), "main".to_string()),
        );
        db.add_character(
            CharacterProfile::new("c002".to_string(), "Jane".to_string(), "supporting".to_string()),
        );
        let support_chars = db.get_supporting_characters();
        assert_eq!(support_chars.len(), 1);
        assert_eq!(support_chars[0].name, "Jane");
    }
}
