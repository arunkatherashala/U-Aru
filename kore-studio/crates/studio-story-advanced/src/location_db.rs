use std::collections::HashMap;

/// Set location with properties
#[derive(Clone, Debug)]
pub struct Location {
    pub location_id: String,
    pub name: String,
    pub location_type: String,
    pub description: String,
    pub properties: HashMap<String, String>,
    pub access_notes: String,
}

impl Location {
    pub fn new(location_id: String, name: String, location_type: String) -> Self {
        Self {
            location_id,
            name,
            location_type,
            description: String::new(),
            properties: HashMap::new(),
            access_notes: String::new(),
        }
    }

    pub fn with_description(mut self, description: String) -> Self {
        self.description = description;
        self
    }

    pub fn with_access_notes(mut self, notes: String) -> Self {
        self.access_notes = notes;
        self
    }

    pub fn add_property(&mut self, key: String, value: String) {
        self.properties.insert(key, value);
    }

    pub fn get_property(&self, key: &str) -> Option<&String> {
        self.properties.get(key)
    }
}

/// Set dressing with specific items
#[derive(Clone, Debug)]
pub struct SetDressing {
    pub dressing_id: String,
    pub location_id: String,
    pub item_name: String,
    pub quantity: u32,
    pub notes: String,
}

impl SetDressing {
    pub fn new(dressing_id: String, location_id: String, item_name: String) -> Self {
        Self {
            dressing_id,
            location_id,
            item_name,
            quantity: 1,
            notes: String::new(),
        }
    }

    pub fn with_quantity(mut self, qty: u32) -> Self {
        self.quantity = qty;
        self
    }

    pub fn with_notes(mut self, notes: String) -> Self {
        self.notes = notes;
        self
    }
}

/// Location database for a project
pub struct LocationDatabase {
    pub project_id: String,
    pub locations: HashMap<String, Location>,
    pub set_dressings: Vec<SetDressing>,
}

impl LocationDatabase {
    pub fn new(project_id: String) -> Self {
        Self {
            project_id,
            locations: HashMap::new(),
            set_dressings: Vec::new(),
        }
    }

    pub fn add_location(&mut self, location: Location) {
        self.locations.insert(location.location_id.clone(), location);
    }

    pub fn get_location(&self, location_id: &str) -> Option<&Location> {
        self.locations.get(location_id)
    }

    pub fn get_location_mut(&mut self, location_id: &str) -> Option<&mut Location> {
        self.locations.get_mut(location_id)
    }

    pub fn remove_location(&mut self, location_id: &str) -> Option<Location> {
        self.locations.remove(location_id)
    }

    pub fn add_set_dressing(&mut self, dressing: SetDressing) {
        self.set_dressings.push(dressing);
    }

    pub fn get_set_dressings(&self, location_id: &str) -> Vec<&SetDressing> {
        self.set_dressings
            .iter()
            .filter(|d| d.location_id == location_id)
            .collect()
    }

    pub fn location_count(&self) -> usize {
        self.locations.len()
    }

    pub fn dressing_count(&self) -> usize {
        self.set_dressings.len()
    }

    pub fn get_locations_by_type(&self, location_type: &str) -> Vec<&Location> {
        self.locations
            .values()
            .filter(|l| l.location_type == location_type)
            .collect()
    }

    pub fn get_all_locations(&self) -> Vec<&Location> {
        self.locations.values().collect()
    }

    pub fn get_interior_locations(&self) -> Vec<&Location> {
        self.get_locations_by_type("interior")
    }

    pub fn get_exterior_locations(&self) -> Vec<&Location> {
        self.get_locations_by_type("exterior")
    }
}

impl Default for LocationDatabase {
    fn default() -> Self {
        Self::new("default".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_location_creation() {
        let loc = Location::new(
            "loc_001".to_string(),
            "Office".to_string(),
            "interior".to_string(),
        );
        assert_eq!(loc.location_id, "loc_001");
        assert_eq!(loc.name, "Office");
        assert_eq!(loc.location_type, "interior");
    }

    #[test]
    fn test_location_with_description() {
        let loc = Location::new(
            "loc_001".to_string(),
            "Office".to_string(),
            "interior".to_string(),
        )
        .with_description("Modern office space".to_string());
        assert_eq!(loc.description, "Modern office space");
    }

    #[test]
    fn test_location_with_access_notes() {
        let loc = Location::new(
            "loc_001".to_string(),
            "Office".to_string(),
            "interior".to_string(),
        )
        .with_access_notes("Requires permits".to_string());
        assert_eq!(loc.access_notes, "Requires permits");
    }

    #[test]
    fn test_location_add_property() {
        let mut loc = Location::new(
            "loc_001".to_string(),
            "Office".to_string(),
            "interior".to_string(),
        );
        loc.add_property("size".to_string(), "1000 sqft".to_string());
        assert_eq!(loc.get_property("size"), Some(&"1000 sqft".to_string()));
    }

    #[test]
    fn test_set_dressing_creation() {
        let dressing = SetDressing::new(
            "d_001".to_string(),
            "loc_001".to_string(),
            "Chair".to_string(),
        );
        assert_eq!(dressing.dressing_id, "d_001");
        assert_eq!(dressing.location_id, "loc_001");
        assert_eq!(dressing.item_name, "Chair");
        assert_eq!(dressing.quantity, 1);
    }

    #[test]
    fn test_set_dressing_with_quantity() {
        let dressing = SetDressing::new(
            "d_001".to_string(),
            "loc_001".to_string(),
            "Chair".to_string(),
        )
        .with_quantity(5);
        assert_eq!(dressing.quantity, 5);
    }

    #[test]
    fn test_set_dressing_with_notes() {
        let dressing = SetDressing::new(
            "d_001".to_string(),
            "loc_001".to_string(),
            "Chair".to_string(),
        )
        .with_notes("Red velvet".to_string());
        assert_eq!(dressing.notes, "Red velvet");
    }

    #[test]
    fn test_location_database_creation() {
        let db = LocationDatabase::new("proj_001".to_string());
        assert_eq!(db.project_id, "proj_001");
        assert_eq!(db.location_count(), 0);
    }

    #[test]
    fn test_location_database_default() {
        let db = LocationDatabase::default();
        assert_eq!(db.project_id, "default");
    }

    #[test]
    fn test_location_database_add_location() {
        let mut db = LocationDatabase::new("proj_001".to_string());
        let loc = Location::new(
            "loc_001".to_string(),
            "Office".to_string(),
            "interior".to_string(),
        );
        db.add_location(loc);
        assert_eq!(db.location_count(), 1);
    }

    #[test]
    fn test_location_database_get_location() {
        let mut db = LocationDatabase::new("proj_001".to_string());
        let loc = Location::new(
            "loc_001".to_string(),
            "Office".to_string(),
            "interior".to_string(),
        );
        db.add_location(loc);
        let retrieved = db.get_location("loc_001");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name, "Office");
    }

    #[test]
    fn test_location_database_remove_location() {
        let mut db = LocationDatabase::new("proj_001".to_string());
        let loc = Location::new(
            "loc_001".to_string(),
            "Office".to_string(),
            "interior".to_string(),
        );
        db.add_location(loc);
        let removed = db.remove_location("loc_001");
        assert!(removed.is_some());
        assert_eq!(db.location_count(), 0);
    }

    #[test]
    fn test_location_database_add_set_dressing() {
        let mut db = LocationDatabase::new("proj_001".to_string());
        let dressing = SetDressing::new(
            "d_001".to_string(),
            "loc_001".to_string(),
            "Chair".to_string(),
        );
        db.add_set_dressing(dressing);
        assert_eq!(db.dressing_count(), 1);
    }

    #[test]
    fn test_location_database_get_set_dressings() {
        let mut db = LocationDatabase::new("proj_001".to_string());
        db.add_set_dressing(SetDressing::new(
            "d_001".to_string(),
            "loc_001".to_string(),
            "Chair".to_string(),
        ));
        db.add_set_dressing(SetDressing::new(
            "d_002".to_string(),
            "loc_001".to_string(),
            "Desk".to_string(),
        ));
        let dressings = db.get_set_dressings("loc_001");
        assert_eq!(dressings.len(), 2);
    }

    #[test]
    fn test_location_database_get_locations_by_type() {
        let mut db = LocationDatabase::new("proj_001".to_string());
        db.add_location(Location::new(
            "loc_001".to_string(),
            "Office".to_string(),
            "interior".to_string(),
        ));
        db.add_location(Location::new(
            "loc_002".to_string(),
            "Park".to_string(),
            "exterior".to_string(),
        ));
        let interiors = db.get_locations_by_type("interior");
        assert_eq!(interiors.len(), 1);
        assert_eq!(interiors[0].name, "Office");
    }

    #[test]
    fn test_location_database_get_interior_locations() {
        let mut db = LocationDatabase::new("proj_001".to_string());
        db.add_location(Location::new(
            "loc_001".to_string(),
            "Office".to_string(),
            "interior".to_string(),
        ));
        db.add_location(Location::new(
            "loc_002".to_string(),
            "Office2".to_string(),
            "interior".to_string(),
        ));
        db.add_location(Location::new(
            "loc_003".to_string(),
            "Park".to_string(),
            "exterior".to_string(),
        ));
        let interiors = db.get_interior_locations();
        assert_eq!(interiors.len(), 2);
    }

    #[test]
    fn test_location_database_get_exterior_locations() {
        let mut db = LocationDatabase::new("proj_001".to_string());
        db.add_location(Location::new(
            "loc_001".to_string(),
            "Office".to_string(),
            "interior".to_string(),
        ));
        db.add_location(Location::new(
            "loc_002".to_string(),
            "Park".to_string(),
            "exterior".to_string(),
        ));
        let exteriors = db.get_exterior_locations();
        assert_eq!(exteriors.len(), 1);
        assert_eq!(exteriors[0].name, "Park");
    }
}
