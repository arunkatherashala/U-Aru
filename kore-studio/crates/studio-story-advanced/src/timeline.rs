use std::collections::HashMap;

/// Schedule entry for production
#[derive(Clone, Debug)]
pub struct ScheduleEntry {
    pub entry_id: String,
    pub date: String,
    pub scenes: Vec<String>,
    pub crew_assigned: Vec<String>,
    pub notes: String,
}

impl ScheduleEntry {
    pub fn new(entry_id: String, date: String) -> Self {
        Self {
            entry_id,
            date,
            scenes: Vec::new(),
            crew_assigned: Vec::new(),
            notes: String::new(),
        }
    }

    pub fn add_scene(&mut self, scene_id: String) {
        self.scenes.push(scene_id);
    }

    pub fn add_crew(&mut self, crew_member: String) {
        if !self.crew_assigned.contains(&crew_member) {
            self.crew_assigned.push(crew_member);
        }
    }

    pub fn with_notes(mut self, notes: String) -> Self {
        self.notes = notes;
        self
    }

    pub fn scene_count(&self) -> usize {
        self.scenes.len()
    }

    pub fn crew_count(&self) -> usize {
        self.crew_assigned.len()
    }
}

/// Crew member with role and availability
#[derive(Clone, Debug)]
pub struct CrewMember {
    pub crew_id: String,
    pub name: String,
    pub role: String,
    pub department: String,
    pub availability: Vec<String>, // dates
}

impl CrewMember {
    pub fn new(crew_id: String, name: String, role: String, department: String) -> Self {
        Self {
            crew_id,
            name,
            role,
            department,
            availability: Vec::new(),
        }
    }

    pub fn add_available_date(&mut self, date: String) {
        if !self.availability.contains(&date) {
            self.availability.push(date);
        }
    }

    pub fn is_available_on(&self, date: &str) -> bool {
        self.availability.contains(&date.to_string())
    }
}

/// Production timeline and scheduling
pub struct ProductionTimeline {
    pub project_id: String,
    pub start_date: String,
    pub end_date: String,
    pub schedule: HashMap<String, ScheduleEntry>,
    pub crew: HashMap<String, CrewMember>,
}

impl ProductionTimeline {
    pub fn new(project_id: String, start_date: String, end_date: String) -> Self {
        Self {
            project_id,
            start_date,
            end_date,
            schedule: HashMap::new(),
            crew: HashMap::new(),
        }
    }

    pub fn add_schedule_entry(&mut self, entry: ScheduleEntry) {
        self.schedule.insert(entry.entry_id.clone(), entry);
    }

    pub fn get_schedule_entry(&self, entry_id: &str) -> Option<&ScheduleEntry> {
        self.schedule.get(entry_id)
    }

    pub fn get_schedule_entry_mut(&mut self, entry_id: &str) -> Option<&mut ScheduleEntry> {
        self.schedule.get_mut(entry_id)
    }

    pub fn add_crew_member(&mut self, crew: CrewMember) {
        self.crew.insert(crew.crew_id.clone(), crew);
    }

    pub fn get_crew_member(&self, crew_id: &str) -> Option<&CrewMember> {
        self.crew.get(crew_id)
    }

    pub fn get_crew_member_mut(&mut self, crew_id: &str) -> Option<&mut CrewMember> {
        self.crew.get_mut(crew_id)
    }

    pub fn schedule_count(&self) -> usize {
        self.schedule.len()
    }

    pub fn crew_count(&self) -> usize {
        self.crew.len()
    }

    pub fn get_crew_by_department(&self, department: &str) -> Vec<&CrewMember> {
        self.crew
            .values()
            .filter(|c| c.department == department)
            .collect()
    }

    pub fn get_schedule_by_date(&self, date: &str) -> Vec<&ScheduleEntry> {
        self.schedule
            .values()
            .filter(|s| s.date == date)
            .collect()
    }

    pub fn total_shooting_days(&self) -> usize {
        self.schedule.len()
    }

    pub fn get_all_crew(&self) -> Vec<&CrewMember> {
        self.crew.values().collect()
    }
}

impl Default for ProductionTimeline {
    fn default() -> Self {
        Self::new(
            "default".to_string(),
            "2024-01-01".to_string(),
            "2024-12-31".to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_schedule_entry_creation() {
        let entry = ScheduleEntry::new("day_01".to_string(), "2024-01-01".to_string());
        assert_eq!(entry.entry_id, "day_01");
        assert_eq!(entry.date, "2024-01-01");
        assert_eq!(entry.scene_count(), 0);
    }

    #[test]
    fn test_schedule_entry_add_scene() {
        let mut entry = ScheduleEntry::new("day_01".to_string(), "2024-01-01".to_string());
        entry.add_scene("s001".to_string());
        entry.add_scene("s002".to_string());
        assert_eq!(entry.scene_count(), 2);
    }

    #[test]
    fn test_schedule_entry_add_crew() {
        let mut entry = ScheduleEntry::new("day_01".to_string(), "2024-01-01".to_string());
        entry.add_crew("director".to_string());
        entry.add_crew("camera_op".to_string());
        assert_eq!(entry.crew_count(), 2);
    }

    #[test]
    fn test_schedule_entry_add_crew_duplicate() {
        let mut entry = ScheduleEntry::new("day_01".to_string(), "2024-01-01".to_string());
        entry.add_crew("director".to_string());
        entry.add_crew("director".to_string());
        assert_eq!(entry.crew_count(), 1);
    }

    #[test]
    fn test_schedule_entry_with_notes() {
        let entry = ScheduleEntry::new("day_01".to_string(), "2024-01-01".to_string())
            .with_notes("Early start".to_string());
        assert_eq!(entry.notes, "Early start");
    }

    #[test]
    fn test_crew_member_creation() {
        let crew = CrewMember::new(
            "crew_001".to_string(),
            "John Doe".to_string(),
            "Director".to_string(),
            "Direction".to_string(),
        );
        assert_eq!(crew.crew_id, "crew_001");
        assert_eq!(crew.name, "John Doe");
        assert_eq!(crew.role, "Director");
        assert_eq!(crew.department, "Direction");
    }

    #[test]
    fn test_crew_member_add_available_date() {
        let mut crew = CrewMember::new(
            "crew_001".to_string(),
            "John Doe".to_string(),
            "Director".to_string(),
            "Direction".to_string(),
        );
        crew.add_available_date("2024-01-01".to_string());
        crew.add_available_date("2024-01-02".to_string());
        assert_eq!(crew.availability.len(), 2);
    }

    #[test]
    fn test_crew_member_add_available_date_duplicate() {
        let mut crew = CrewMember::new(
            "crew_001".to_string(),
            "John Doe".to_string(),
            "Director".to_string(),
            "Direction".to_string(),
        );
        crew.add_available_date("2024-01-01".to_string());
        crew.add_available_date("2024-01-01".to_string());
        assert_eq!(crew.availability.len(), 1);
    }

    #[test]
    fn test_crew_member_is_available_on() {
        let mut crew = CrewMember::new(
            "crew_001".to_string(),
            "John Doe".to_string(),
            "Director".to_string(),
            "Direction".to_string(),
        );
        crew.add_available_date("2024-01-01".to_string());
        assert!(crew.is_available_on("2024-01-01"));
        assert!(!crew.is_available_on("2024-01-02"));
    }

    #[test]
    fn test_production_timeline_creation() {
        let timeline = ProductionTimeline::new(
            "proj_001".to_string(),
            "2024-01-01".to_string(),
            "2024-12-31".to_string(),
        );
        assert_eq!(timeline.project_id, "proj_001");
        assert_eq!(timeline.schedule_count(), 0);
        assert_eq!(timeline.crew_count(), 0);
    }

    #[test]
    fn test_production_timeline_default() {
        let timeline = ProductionTimeline::default();
        assert_eq!(timeline.project_id, "default");
    }

    #[test]
    fn test_production_timeline_add_schedule_entry() {
        let mut timeline = ProductionTimeline::new(
            "proj_001".to_string(),
            "2024-01-01".to_string(),
            "2024-12-31".to_string(),
        );
        let entry = ScheduleEntry::new("day_01".to_string(), "2024-01-01".to_string());
        timeline.add_schedule_entry(entry);
        assert_eq!(timeline.schedule_count(), 1);
    }

    #[test]
    fn test_production_timeline_get_schedule_entry() {
        let mut timeline = ProductionTimeline::new(
            "proj_001".to_string(),
            "2024-01-01".to_string(),
            "2024-12-31".to_string(),
        );
        let entry = ScheduleEntry::new("day_01".to_string(), "2024-01-01".to_string());
        timeline.add_schedule_entry(entry);
        let retrieved = timeline.get_schedule_entry("day_01");
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_production_timeline_add_crew_member() {
        let mut timeline = ProductionTimeline::new(
            "proj_001".to_string(),
            "2024-01-01".to_string(),
            "2024-12-31".to_string(),
        );
        let crew = CrewMember::new(
            "crew_001".to_string(),
            "John Doe".to_string(),
            "Director".to_string(),
            "Direction".to_string(),
        );
        timeline.add_crew_member(crew);
        assert_eq!(timeline.crew_count(), 1);
    }

    #[test]
    fn test_production_timeline_get_crew_member() {
        let mut timeline = ProductionTimeline::new(
            "proj_001".to_string(),
            "2024-01-01".to_string(),
            "2024-12-31".to_string(),
        );
        let crew = CrewMember::new(
            "crew_001".to_string(),
            "John Doe".to_string(),
            "Director".to_string(),
            "Direction".to_string(),
        );
        timeline.add_crew_member(crew);
        let retrieved = timeline.get_crew_member("crew_001");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name, "John Doe");
    }

    #[test]
    fn test_production_timeline_get_crew_by_department() {
        let mut timeline = ProductionTimeline::new(
            "proj_001".to_string(),
            "2024-01-01".to_string(),
            "2024-12-31".to_string(),
        );
        timeline.add_crew_member(CrewMember::new(
            "crew_001".to_string(),
            "John".to_string(),
            "Director".to_string(),
            "Direction".to_string(),
        ));
        timeline.add_crew_member(CrewMember::new(
            "crew_002".to_string(),
            "Jane".to_string(),
            "Camera Operator".to_string(),
            "Camera".to_string(),
        ));
        let direction_crew = timeline.get_crew_by_department("Direction");
        assert_eq!(direction_crew.len(), 1);
    }

    #[test]
    fn test_production_timeline_get_schedule_by_date() {
        let mut timeline = ProductionTimeline::new(
            "proj_001".to_string(),
            "2024-01-01".to_string(),
            "2024-12-31".to_string(),
        );
        timeline.add_schedule_entry(ScheduleEntry::new("day_01".to_string(), "2024-01-01".to_string()));
        timeline.add_schedule_entry(ScheduleEntry::new("day_02".to_string(), "2024-01-01".to_string()));
        timeline.add_schedule_entry(ScheduleEntry::new("day_03".to_string(), "2024-01-02".to_string()));
        let entries = timeline.get_schedule_by_date("2024-01-01");
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn test_production_timeline_total_shooting_days() {
        let mut timeline = ProductionTimeline::new(
            "proj_001".to_string(),
            "2024-01-01".to_string(),
            "2024-12-31".to_string(),
        );
        timeline.add_schedule_entry(ScheduleEntry::new("day_01".to_string(), "2024-01-01".to_string()));
        timeline.add_schedule_entry(ScheduleEntry::new("day_02".to_string(), "2024-01-02".to_string()));
        assert_eq!(timeline.total_shooting_days(), 2);
    }

    #[test]
    fn test_production_timeline_get_all_crew() {
        let mut timeline = ProductionTimeline::new(
            "proj_001".to_string(),
            "2024-01-01".to_string(),
            "2024-12-31".to_string(),
        );
        timeline.add_crew_member(CrewMember::new(
            "crew_001".to_string(),
            "John".to_string(),
            "Director".to_string(),
            "Direction".to_string(),
        ));
        timeline.add_crew_member(CrewMember::new(
            "crew_002".to_string(),
            "Jane".to_string(),
            "Camera Operator".to_string(),
            "Camera".to_string(),
        ));
        let all_crew = timeline.get_all_crew();
        assert_eq!(all_crew.len(), 2);
    }
}
