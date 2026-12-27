//! Location and set management system.
//!
//! Location profiles, set dressing notes, scene references, and location reports.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Set dressing note for a location
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SetDressingNote {
    pub id: String,
    pub item: String,
    pub description: String,
    pub quantity: usize,
    pub priority: String,
    pub notes: String,
}

impl SetDressingNote {
    pub fn new(item: String, description: String) -> Self {
        SetDressingNote {
            id: uuid::Uuid::new_v4().to_string(),
            item,
            description,
            quantity: 1,
            priority: "Medium".to_string(),
            notes: String::new(),
        }
    }

    pub fn with_quantity(mut self, qty: usize) -> Self {
        self.quantity = qty;
        self
    }

    pub fn with_priority(mut self, priority: String) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_notes(mut self, notes: String) -> Self {
        self.notes = notes;
        self
    }

    pub fn get_summary(&self) -> String {
        format!(
            "{} x{} [{}] - {}",
            self.item, self.quantity, self.priority, self.description
        )
    }
}

/// Location profile
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Location {
    pub id: String,
    pub name: String,
    pub location_type: String, // e.g., "Interior", "Exterior", "Studio"
    pub description: String,
    pub scenes: Vec<String>,
    pub set_dressing: Vec<SetDressingNote>,
    pub access_notes: String,
    pub parking_info: String,
    pub equipment_needs: Vec<String>,
    pub crew_size_estimate: usize,
    pub shooting_days_scheduled: Vec<String>,
    pub weather_requirements: String,
}

impl Location {
    pub fn new(name: String) -> Self {
        Location {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            location_type: String::new(),
            description: String::new(),
            scenes: Vec::new(),
            set_dressing: Vec::new(),
            access_notes: String::new(),
            parking_info: String::new(),
            equipment_needs: Vec::new(),
            crew_size_estimate: 0,
            shooting_days_scheduled: Vec::new(),
            weather_requirements: String::new(),
        }
    }

    pub fn with_type(mut self, loc_type: String) -> Self {
        self.location_type = loc_type;
        self
    }

    pub fn with_description(mut self, desc: String) -> Self {
        self.description = desc;
        self
    }

    pub fn add_scene(&mut self, scene_id: String) {
        if !self.scenes.contains(&scene_id) {
            self.scenes.push(scene_id);
        }
    }

    pub fn add_set_dressing(&mut self, dressing: SetDressingNote) {
        self.set_dressing.push(dressing);
    }

    pub fn add_equipment_need(&mut self, equipment: String) {
        if !self.equipment_needs.contains(&equipment) {
            self.equipment_needs.push(equipment);
        }
    }

    pub fn schedule_shooting_day(&mut self, day: String) {
        if !self.shooting_days_scheduled.contains(&day) {
            self.shooting_days_scheduled.push(day);
        }
    }

    pub fn get_scene_count(&self) -> usize {
        self.scenes.len()
    }

    pub fn get_dressing_item_count(&self) -> usize {
        self.set_dressing.iter().map(|d| d.quantity).sum()
    }

    pub fn get_summary(&self) -> String {
        format!(
            "{} ({}) - {} scenes, {} dressing items",
            self.name,
            self.location_type,
            self.get_scene_count(),
            self.set_dressing.len()
        )
    }

    pub fn get_dressing_by_priority(&self, priority: &str) -> Vec<&SetDressingNote> {
        self.set_dressing
            .iter()
            .filter(|d| d.priority == priority)
            .collect()
    }

    pub fn get_all_dressing_items(&self) -> Vec<String> {
        self.set_dressing.iter().map(|d| d.item.clone()).collect()
    }

    pub fn generate_location_report(&self) -> LocationReport {
        LocationReport {
            name: self.name.clone(),
            location_type: self.location_type.clone(),
            scenes: self.scenes.clone(),
            scene_count: self.get_scene_count(),
            dressing_items: self.get_all_dressing_items(),
            equipment_needs: self.equipment_needs.clone(),
            crew_size: self.crew_size_estimate,
            shooting_days: self.shooting_days_scheduled.len(),
        }
    }
}

/// Location Database
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocationDatabase {
    pub locations: HashMap<String, Location>,
}

impl LocationDatabase {
    pub fn new() -> Self {
        LocationDatabase {
            locations: HashMap::new(),
        }
    }

    pub fn add_location(&mut self, location: Location) {
        self.locations.insert(location.id.clone(), location);
    }

    pub fn get_location(&self, id: &str) -> Option<&Location> {
        self.locations.get(id)
    }

    pub fn get_location_mut(&mut self, id: &str) -> Option<&mut Location> {
        self.locations.get_mut(id)
    }

    pub fn get_location_by_name(&self, name: &str) -> Option<&Location> {
        self.locations.values().find(|l| l.name == name)
    }

    pub fn get_location_by_name_mut(&mut self, name: &str) -> Option<&mut Location> {
        self.locations.values_mut().find(|l| l.name == name)
    }

    pub fn has_location(&self, name: &str) -> bool {
        self.locations.values().any(|l| l.name == name)
    }

    pub fn get_all_locations(&self) -> Vec<&Location> {
        let mut locs: Vec<_> = self.locations.values().collect();
        locs.sort_by(|a, b| a.name.cmp(&b.name));
        locs
    }

    pub fn get_locations_by_type(&self, loc_type: &str) -> Vec<&Location> {
        self.get_all_locations()
            .into_iter()
            .filter(|l| l.location_type == loc_type)
            .collect()
    }

    pub fn get_locations_for_scene(&self, scene_id: &str) -> Vec<&Location> {
        self.get_all_locations()
            .into_iter()
            .filter(|l| l.scenes.contains(&scene_id.to_string()))
            .collect()
    }

    pub fn get_all_scenes(&self) -> Vec<String> {
        let mut scenes = HashSet::new();
        for loc in self.get_all_locations() {
            for scene in &loc.scenes {
                scenes.insert(scene.clone());
            }
        }
        let mut result: Vec<_> = scenes.into_iter().collect();
        result.sort();
        result
    }

    pub fn get_location_count(&self) -> usize {
        self.locations.len()
    }

    pub fn get_all_equipment_needs(&self) -> Vec<String> {
        let mut equipment = HashSet::new();
        for loc in self.get_all_locations() {
            for equip in &loc.equipment_needs {
                equipment.insert(equip.clone());
            }
        }
        let mut result: Vec<_> = equipment.into_iter().collect();
        result.sort();
        result
    }

    pub fn get_all_dressing_items(&self) -> Vec<(String, String, usize)> {
        let mut items = Vec::new();
        for loc in self.get_all_locations() {
            for dressing in &loc.set_dressing {
                items.push((
                    loc.name.clone(),
                    dressing.item.clone(),
                    dressing.quantity,
                ));
            }
        }
        items
    }

    pub fn get_locations_scheduled_for_day(&self, day: &str) -> Vec<&Location> {
        self.get_all_locations()
            .into_iter()
            .filter(|l| l.shooting_days_scheduled.contains(&day.to_string()))
            .collect()
    }

    pub fn generate_location_scouting_report(&self) -> LocationScoutingReport {
        LocationScoutingReport {
            total_locations: self.get_location_count(),
            locations: self.get_all_locations().iter().map(|l| l.get_summary()).collect(),
            total_equipment_needs: self.get_all_equipment_needs().len(),
            total_dressing_items: self.get_all_dressing_items().len(),
        }
    }

    pub fn generate_equipment_report(&self) -> EquipmentReport {
        let mut equipment_by_location = HashMap::new();
        for loc in self.get_all_locations() {
            equipment_by_location.insert(loc.name.clone(), loc.equipment_needs.clone());
        }

        EquipmentReport {
            equipment_by_location,
            all_equipment: self.get_all_equipment_needs(),
        }
    }

    pub fn generate_dressing_report(&self) -> DressingReport {
        let mut dressing_by_location = HashMap::new();
        let mut total_items = 0;

        for loc in self.get_all_locations() {
            dressing_by_location.insert(
                loc.name.clone(),
                loc.set_dressing.iter().map(|d| d.get_summary()).collect(),
            );
            total_items += loc.get_dressing_item_count();
        }

        DressingReport {
            dressing_by_location,
            total_items,
        }
    }

    pub fn get_location_lockouts(&self) -> LocationLockouts {
        let mut lockouts = Vec::new();
        for loc in self.get_all_locations() {
            if !loc.shooting_days_scheduled.is_empty() {
                lockouts.push((loc.name.clone(), loc.shooting_days_scheduled.clone()));
            }
        }
        LocationLockouts { lockouts }
    }
}

impl Default for LocationDatabase {
    fn default() -> Self {
        Self::new()
    }
}

/// Location report
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocationReport {
    pub name: String,
    pub location_type: String,
    pub scenes: Vec<String>,
    pub scene_count: usize,
    pub dressing_items: Vec<String>,
    pub equipment_needs: Vec<String>,
    pub crew_size: usize,
    pub shooting_days: usize,
}

/// Location scouting report
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocationScoutingReport {
    pub total_locations: usize,
    pub locations: Vec<String>,
    pub total_equipment_needs: usize,
    pub total_dressing_items: usize,
}

/// Equipment report
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EquipmentReport {
    pub equipment_by_location: HashMap<String, Vec<String>>,
    pub all_equipment: Vec<String>,
}

/// Dressing report
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DressingReport {
    pub dressing_by_location: HashMap<String, Vec<String>>,
    pub total_items: usize,
}

/// Location lockouts
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocationLockouts {
    pub lockouts: Vec<(String, Vec<String>)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_dressing_note_creation() {
        let note = SetDressingNote::new("Chair".to_string(), "Red leather chair".to_string());
        assert_eq!(note.item, "Chair");
        assert_eq!(note.description, "Red leather chair");
        assert_eq!(note.quantity, 1);
    }

    #[test]
    fn test_set_dressing_note_with_quantity() {
        let note = SetDressingNote::new("Chair".to_string(), "Red leather chair".to_string())
            .with_quantity(5);
        assert_eq!(note.quantity, 5);
    }

    #[test]
    fn test_set_dressing_note_with_priority() {
        let note = SetDressingNote::new("Chair".to_string(), "Red leather chair".to_string())
            .with_priority("High".to_string());
        assert_eq!(note.priority, "High");
    }

    #[test]
    fn test_set_dressing_note_get_summary() {
        let note = SetDressingNote::new("Chair".to_string(), "Red leather chair".to_string())
            .with_quantity(5)
            .with_priority("High".to_string());

        let summary = note.get_summary();
        assert!(summary.contains("Chair"));
        assert!(summary.contains("5"));
        assert!(summary.contains("High"));
    }

    #[test]
    fn test_location_creation() {
        let loc = Location::new("Living Room".to_string());
        assert_eq!(loc.name, "Living Room");
        assert_eq!(loc.get_scene_count(), 0);
    }

    #[test]
    fn test_location_with_type() {
        let loc = Location::new("Living Room".to_string())
            .with_type("Interior".to_string());
        assert_eq!(loc.location_type, "Interior");
    }

    #[test]
    fn test_location_with_description() {
        let loc = Location::new("Living Room".to_string())
            .with_description("A cozy living room".to_string());
        assert_eq!(loc.description, "A cozy living room");
    }

    #[test]
    fn test_location_add_scene() {
        let mut loc = Location::new("Living Room".to_string());
        loc.add_scene("SC-001".to_string());
        loc.add_scene("SC-001".to_string()); // Duplicate
        assert_eq!(loc.get_scene_count(), 1);
    }

    #[test]
    fn test_location_add_set_dressing() {
        let mut loc = Location::new("Living Room".to_string());
        let dressing = SetDressingNote::new("Chair".to_string(), "Red chair".to_string());
        loc.add_set_dressing(dressing);
        assert_eq!(loc.set_dressing.len(), 1);
    }

    #[test]
    fn test_location_add_equipment_need() {
        let mut loc = Location::new("Living Room".to_string());
        loc.add_equipment_need("Camera".to_string());
        loc.add_equipment_need("Camera".to_string()); // Duplicate
        assert_eq!(loc.equipment_needs.len(), 1);
    }

    #[test]
    fn test_location_schedule_shooting_day() {
        let mut loc = Location::new("Living Room".to_string());
        loc.schedule_shooting_day("Monday".to_string());
        loc.schedule_shooting_day("Monday".to_string()); // Duplicate
        assert_eq!(loc.shooting_days_scheduled.len(), 1);
    }

    #[test]
    fn test_location_get_summary() {
        let loc = Location::new("Living Room".to_string())
            .with_type("Interior".to_string());
        let summary = loc.get_summary();
        assert!(summary.contains("Living Room"));
        assert!(summary.contains("Interior"));
    }

    #[test]
    fn test_location_database_creation() {
        let db = LocationDatabase::new();
        assert_eq!(db.get_location_count(), 0);
    }

    #[test]
    fn test_add_location() {
        let mut db = LocationDatabase::new();
        let loc = Location::new("Living Room".to_string());
        db.add_location(loc);
        assert_eq!(db.get_location_count(), 1);
    }

    #[test]
    fn test_get_location_by_name() {
        let mut db = LocationDatabase::new();
        let loc = Location::new("Living Room".to_string());
        db.add_location(loc.clone());

        let retrieved = db.get_location_by_name("Living Room");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name, "Living Room");
    }

    #[test]
    fn test_has_location() {
        let mut db = LocationDatabase::new();
        let loc = Location::new("Living Room".to_string());
        db.add_location(loc);

        assert!(db.has_location("Living Room"));
        assert!(!db.has_location("Kitchen"));
    }

    #[test]
    fn test_get_locations_by_type() {
        let mut db = LocationDatabase::new();
        let loc1 = Location::new("Living Room".to_string())
            .with_type("Interior".to_string());
        let loc2 = Location::new("Park".to_string())
            .with_type("Exterior".to_string());

        db.add_location(loc1);
        db.add_location(loc2);

        let interior = db.get_locations_by_type("Interior");
        assert_eq!(interior.len(), 1);
    }

    #[test]
    fn test_get_all_equipment_needs() {
        let mut db = LocationDatabase::new();
        let mut loc1 = Location::new("Living Room".to_string());
        let mut loc2 = Location::new("Kitchen".to_string());

        loc1.add_equipment_need("Camera".to_string());
        loc2.add_equipment_need("Lights".to_string());

        db.add_location(loc1);
        db.add_location(loc2);

        let equipment = db.get_all_equipment_needs();
        assert_eq!(equipment.len(), 2);
    }

    #[test]
    fn test_generate_location_scouting_report() {
        let mut db = LocationDatabase::new();
        let loc = Location::new("Living Room".to_string());
        db.add_location(loc);

        let report = db.generate_location_scouting_report();
        assert_eq!(report.total_locations, 1);
    }

    #[test]
    fn test_generate_equipment_report() {
        let mut db = LocationDatabase::new();
        let mut loc = Location::new("Living Room".to_string());
        loc.add_equipment_need("Camera".to_string());

        db.add_location(loc);

        let report = db.generate_equipment_report();
        assert_eq!(report.all_equipment.len(), 1);
    }

    #[test]
    fn test_generate_dressing_report() {
        let mut db = LocationDatabase::new();
        let mut loc = Location::new("Living Room".to_string());
        let dressing = SetDressingNote::new("Chair".to_string(), "Chair".to_string())
            .with_quantity(3);
        loc.add_set_dressing(dressing);

        db.add_location(loc);

        let report = db.generate_dressing_report();
        assert_eq!(report.total_items, 3);
    }

    #[test]
    fn test_location_get_dressing_by_priority() {
        let mut loc = Location::new("Living Room".to_string());
        let note1 = SetDressingNote::new("Chair".to_string(), "Chair".to_string())
            .with_priority("High".to_string());
        let note2 = SetDressingNote::new("Table".to_string(), "Table".to_string())
            .with_priority("Low".to_string());

        loc.add_set_dressing(note1);
        loc.add_set_dressing(note2);

        let high_priority = loc.get_dressing_by_priority("High");
        assert_eq!(high_priority.len(), 1);
    }

    #[test]
    fn test_location_get_all_dressing_items() {
        let mut loc = Location::new("Living Room".to_string());
        let note1 = SetDressingNote::new("Chair".to_string(), "Chair".to_string());
        let note2 = SetDressingNote::new("Table".to_string(), "Table".to_string());

        loc.add_set_dressing(note1);
        loc.add_set_dressing(note2);

        let items = loc.get_all_dressing_items();
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn test_location_get_dressing_item_count() {
        let mut loc = Location::new("Living Room".to_string());
        let note1 = SetDressingNote::new("Chair".to_string(), "Chair".to_string())
            .with_quantity(5);
        let note2 = SetDressingNote::new("Table".to_string(), "Table".to_string())
            .with_quantity(2);

        loc.add_set_dressing(note1);
        loc.add_set_dressing(note2);

        assert_eq!(loc.get_dressing_item_count(), 7);
    }

    #[test]
    fn test_location_generate_report() {
        let loc = Location::new("Living Room".to_string())
            .with_type("Interior".to_string());

        let report = loc.generate_location_report();
        assert_eq!(report.name, "Living Room");
        assert_eq!(report.location_type, "Interior");
    }

    #[test]
    fn test_get_locations_scheduled_for_day() {
        let mut db = LocationDatabase::new();
        let mut loc1 = Location::new("Living Room".to_string());
        let mut loc2 = Location::new("Kitchen".to_string());

        loc1.schedule_shooting_day("Monday".to_string());
        loc2.schedule_shooting_day("Tuesday".to_string());

        db.add_location(loc1);
        db.add_location(loc2);

        let locs = db.get_locations_scheduled_for_day("Monday");
        assert_eq!(locs.len(), 1);
    }

    #[test]
    fn test_location_lockouts() {
        let mut db = LocationDatabase::new();
        let mut loc = Location::new("Living Room".to_string());
        loc.schedule_shooting_day("Monday".to_string());

        db.add_location(loc);

        let lockouts = db.get_location_lockouts();
        assert_eq!(lockouts.lockouts.len(), 1);
    }

    #[test]
    fn test_empty_location_database() {
        let db = LocationDatabase::new();
        assert_eq!(db.get_all_locations().len(), 0);
        assert_eq!(db.get_all_equipment_needs().len(), 0);
    }
}
