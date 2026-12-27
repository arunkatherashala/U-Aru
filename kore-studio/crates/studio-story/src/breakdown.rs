//! Scene breakdown and scheduling system.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Hash, Eq)]
pub enum BreakdownType {
    Cast, Crew, Props, Vehicles, Animals, SpecialEffects, Location, Equipment,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scene {
    pub id: String,
    pub number: usize,
    pub location: String,
    pub time_of_day: String,
    pub description: String,
    pub cast: Vec<String>,
    pub crew: Vec<String>,
    pub props: Vec<String>,
    pub vehicles: Vec<String>,
    pub animals: Vec<String>,
    pub special_effects: Vec<String>,
    pub equipment: Vec<String>,
    pub duration_minutes: f32,
    pub page_count: f32,
    pub page_range: (usize, usize),
}

impl Scene {
    pub fn new(number: usize, location: String, time: String) -> Self {
        Scene {
            id: format!("SC-{:04}", number),
            number,
            location,
            time_of_day: time,
            description: String::new(),
            cast: Vec::new(),
            crew: Vec::new(),
            props: Vec::new(),
            vehicles: Vec::new(),
            animals: Vec::new(),
            special_effects: Vec::new(),
            equipment: Vec::new(),
            duration_minutes: 0.0,
            page_count: 0.0,
            page_range: (0, 0),
        }
    }

    pub fn add_cast(&mut self, actor: String) {
        if !self.cast.contains(&actor) {
            self.cast.push(actor);
        }
    }

    pub fn add_crew(&mut self, member: String) {
        if !self.crew.contains(&member) {
            self.crew.push(member);
        }
    }

    pub fn add_prop(&mut self, prop: String) {
        if !self.props.contains(&prop) {
            self.props.push(prop);
        }
    }

    pub fn add_vehicle(&mut self, vehicle: String) {
        if !self.vehicles.contains(&vehicle) {
            self.vehicles.push(vehicle);
        }
    }

    pub fn add_equipment(&mut self, equipment: String) {
        if !self.equipment.contains(&equipment) {
            self.equipment.push(equipment);
        }
    }

    pub fn get_summary(&self) -> String {
        format!("Scene {}: {} ({}) - {} cast, {} crew",
            self.id, self.location, self.time_of_day, self.cast.len(), self.crew.len())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneBreakdown {
    pub scenes: Vec<Scene>,
}

impl SceneBreakdown {
    pub fn new() -> Self {
        SceneBreakdown { scenes: Vec::new() }
    }

    pub fn add_scene(&mut self, scene: Scene) -> usize {
        self.scenes.push(scene);
        self.scenes.len()
    }

    pub fn get_scene(&self, id: &str) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == id)
    }

    pub fn scenes_at_location(&self, location: &str) -> Vec<&Scene> {
        self.scenes.iter().filter(|s| s.location.contains(location)).collect()
    }

    pub fn scenes_at_time(&self, time: &str) -> Vec<&Scene> {
        self.scenes.iter().filter(|s| s.time_of_day == time).collect()
    }

    pub fn get_all_cast(&self) -> Vec<String> {
        let mut cast: HashSet<_> = HashSet::new();
        for scene in &self.scenes {
            cast.extend(scene.cast.clone());
        }
        let mut result: Vec<_> = cast.into_iter().collect();
        result.sort();
        result
    }

    pub fn get_locations(&self) -> Vec<String> {
        let mut locations: HashSet<_> = HashSet::new();
        for scene in &self.scenes {
            locations.insert(scene.location.clone());
        }
        let mut result: Vec<_> = locations.into_iter().collect();
        result.sort();
        result
    }

    pub fn scenes_by_character(&self, character: &str) -> Vec<&Scene> {
        self.scenes.iter().filter(|s| s.cast.iter().any(|c| c.contains(character))).collect()
    }

    pub fn get_total_duration(&self) -> f32 {
        self.scenes.iter().map(|s| s.duration_minutes).sum()
    }

    pub fn generate_breakdown_report(&self) -> BreakdownReport {
        BreakdownReport {
            total_scenes: self.scenes.len(),
            total_duration: self.get_total_duration(),
            average_scene_duration: if self.scenes.is_empty() { 0.0 } else { self.get_total_duration() / self.scenes.len() as f32 },
            cast_count: self.get_all_cast().len(),
            crew_count: self.scenes.iter().flat_map(|s| s.crew.clone()).collect::<HashSet<_>>().len(),
            location_count: self.get_locations().len(),
            props_count: self.scenes.iter().flat_map(|s| s.props.clone()).collect::<HashSet<_>>().len(),
            cast: self.get_all_cast(),
            crew: self.scenes.iter().flat_map(|s| s.crew.clone()).collect::<HashSet<_>>().into_iter().collect(),
            locations: self.get_locations(),
        }
    }

    pub fn generate_character_report(&self, character: &str) -> CharacterReport {
        let scenes = self.scenes_by_character(character);
        CharacterReport {
            character: character.to_string(),
            scenes: scenes.iter().map(|s| s.id.clone()).collect(),
            scene_count: scenes.len(),
            total_duration: scenes.iter().map(|s| s.duration_minutes).sum(),
            first_appearance: scenes.first().map(|s| s.number).unwrap_or(0),
            last_appearance: scenes.last().map(|s| s.number).unwrap_or(0),
        }
    }

    pub fn generate_location_report(&self, location: &str) -> LocationReport {
        let scenes = self.scenes_at_location(location);
        LocationReport {
            location: location.to_string(),
            scenes: scenes.iter().map(|s| s.id.clone()).collect(),
            scene_count: scenes.len(),
            equipment_needs: scenes.iter().flat_map(|s| s.equipment.clone()).collect::<HashSet<_>>().into_iter().collect(),
        }
    }
}

impl Default for SceneBreakdown {
    fn default() -> Self { Self::new() }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BreakdownReport {
    pub total_scenes: usize,
    pub total_duration: f32,
    pub average_scene_duration: f32,
    pub cast_count: usize,
    pub crew_count: usize,
    pub location_count: usize,
    pub props_count: usize,
    pub cast: Vec<String>,
    pub crew: Vec<String>,
    pub locations: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CharacterReport {
    pub character: String,
    pub scenes: Vec<String>,
    pub scene_count: usize,
    pub total_duration: f32,
    pub first_appearance: usize,
    pub last_appearance: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocationReport {
    pub location: String,
    pub scenes: Vec<String>,
    pub scene_count: usize,
    pub equipment_needs: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scene_creation() {
        let scene = Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string());
        assert_eq!(scene.id, "SC-0001");
        assert_eq!(scene.location, "INT. BEDROOM");
    }

    #[test]
    fn test_add_cast() {
        let mut scene = Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string());
        scene.add_cast("John".to_string());
        scene.add_cast("John".to_string());
        assert_eq!(scene.cast.len(), 1);
    }

    #[test]
    fn test_scene_breakdown_creation() {
        let breakdown = SceneBreakdown::new();
        assert_eq!(breakdown.scenes.len(), 0);
    }

    #[test]
    fn test_add_scene() {
        let mut breakdown = SceneBreakdown::new();
        let scene = Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string());
        breakdown.add_scene(scene);
        assert_eq!(breakdown.scenes.len(), 1);
    }

    #[test]
    fn test_get_scene() {
        let mut breakdown = SceneBreakdown::new();
        let scene = Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string());
        breakdown.add_scene(scene);

        assert!(breakdown.get_scene("SC-0001").is_some());
    }

    #[test]
    fn test_scenes_at_location() {
        let mut breakdown = SceneBreakdown::new();
        breakdown.add_scene(Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string()));
        breakdown.add_scene(Scene::new(2, "INT. BEDROOM".to_string(), "NIGHT".to_string()));
        breakdown.add_scene(Scene::new(3, "EXT. PARK".to_string(), "DAY".to_string()));

        let bedroom_scenes = breakdown.scenes_at_location("INT. BEDROOM");
        assert_eq!(bedroom_scenes.len(), 2);
    }

    #[test]
    fn test_scenes_at_time() {
        let mut breakdown = SceneBreakdown::new();
        breakdown.add_scene(Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string()));
        breakdown.add_scene(Scene::new(2, "EXT. PARK".to_string(), "DAY".to_string()));
        breakdown.add_scene(Scene::new(3, "EXT. STREET".to_string(), "NIGHT".to_string()));

        let day_scenes = breakdown.scenes_at_time("DAY");
        assert_eq!(day_scenes.len(), 2);
    }

    #[test]
    fn test_get_all_cast() {
        let mut breakdown = SceneBreakdown::new();
        let mut scene1 = Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string());
        let mut scene2 = Scene::new(2, "INT. LIVING".to_string(), "NIGHT".to_string());

        scene1.add_cast("John".to_string());
        scene1.add_cast("Mary".to_string());
        scene2.add_cast("Mary".to_string());
        scene2.add_cast("Bob".to_string());

        breakdown.add_scene(scene1);
        breakdown.add_scene(scene2);

        let cast = breakdown.get_all_cast();
        assert_eq!(cast.len(), 3);
    }

    #[test]
    fn test_get_locations() {
        let mut breakdown = SceneBreakdown::new();
        breakdown.add_scene(Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string()));
        breakdown.add_scene(Scene::new(2, "INT. BEDROOM".to_string(), "NIGHT".to_string()));
        breakdown.add_scene(Scene::new(3, "EXT. PARK".to_string(), "DAY".to_string()));

        let locations = breakdown.get_locations();
        assert_eq!(locations.len(), 2);
    }

    #[test]
    fn test_scenes_by_character() {
        let mut breakdown = SceneBreakdown::new();
        let mut s1 = Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string());
        let mut s2 = Scene::new(2, "INT. LIVING".to_string(), "NIGHT".to_string());

        s1.add_cast("John".to_string());
        s2.add_cast("John".to_string());

        breakdown.add_scene(s1);
        breakdown.add_scene(s2);

        assert_eq!(breakdown.scenes_by_character("John").len(), 2);
    }

    #[test]
    fn test_get_total_duration() {
        let mut breakdown = SceneBreakdown::new();
        let mut s1 = Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string());
        let mut s2 = Scene::new(2, "INT. LIVING".to_string(), "NIGHT".to_string());

        s1.duration_minutes = 5.0;
        s2.duration_minutes = 3.0;

        breakdown.add_scene(s1);
        breakdown.add_scene(s2);

        assert_eq!(breakdown.get_total_duration(), 8.0);
    }

    #[test]
    fn test_generate_breakdown_report() {
        let mut breakdown = SceneBreakdown::new();
        let mut scene = Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string());
        scene.add_cast("John".to_string());
        scene.add_crew("Director".to_string());

        breakdown.add_scene(scene);

        let report = breakdown.generate_breakdown_report();
        assert_eq!(report.total_scenes, 1);
        assert_eq!(report.cast_count, 1);
    }

    #[test]
    fn test_generate_character_report() {
        let mut breakdown = SceneBreakdown::new();
        let mut s1 = Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string());
        let mut s2 = Scene::new(2, "INT. LIVING".to_string(), "NIGHT".to_string());

        s1.add_cast("John".to_string());
        s1.duration_minutes = 5.0;
        s2.add_cast("John".to_string());
        s2.duration_minutes = 3.0;

        breakdown.add_scene(s1);
        breakdown.add_scene(s2);

        let report = breakdown.generate_character_report("John");
        assert_eq!(report.scene_count, 2);
        assert_eq!(report.total_duration, 8.0);
    }

    #[test]
    fn test_add_equipment() {
        let mut scene = Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string());
        scene.add_equipment("Camera".to_string());
        assert_eq!(scene.equipment.len(), 1);
    }

    #[test]
    fn test_add_prop() {
        let mut scene = Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string());
        scene.add_prop("Book".to_string());
        assert_eq!(scene.props.len(), 1);
    }

    #[test]
    fn test_get_summary() {
        let scene = Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string());
        let summary = scene.get_summary();
        assert!(summary.contains("SC-0001"));
    }

    #[test]
    fn test_location_report() {
        let mut breakdown = SceneBreakdown::new();
        let scene = Scene::new(1, "INT. BEDROOM".to_string(), "DAY".to_string());
        breakdown.add_scene(scene);

        let report = breakdown.generate_location_report("INT. BEDROOM");
        assert_eq!(report.scene_count, 1);
    }
}
