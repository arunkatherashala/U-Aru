//! Production timeline and scheduling system.
//!
//! Shooting schedules, day assignments, crew scheduling, and location locks.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Location lock status
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LockStatus {
    Available,
    Provisional,
    Locked,
    Confirmed,
}

/// Location lock information
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocationLock {
    pub location: String,
    pub shooting_day: String,
    pub scenes: Vec<String>,
    pub status: LockStatus,
    pub notes: String,
}

impl LocationLock {
    pub fn new(location: String, day: String) -> Self {
        LocationLock {
            location,
            shooting_day: day,
            scenes: Vec::new(),
            status: LockStatus::Available,
            notes: String::new(),
        }
    }

    pub fn add_scene(&mut self, scene_id: String) {
        if !self.scenes.contains(&scene_id) {
            self.scenes.push(scene_id);
        }
    }

    pub fn set_status(&mut self, status: LockStatus) {
        self.status = status;
    }

    pub fn get_status_name(&self) -> &'static str {
        match self.status {
            LockStatus::Available => "Available",
            LockStatus::Provisional => "Provisional",
            LockStatus::Locked => "Locked",
            LockStatus::Confirmed => "Confirmed",
        }
    }
}

/// Shooting day information
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShootingDay {
    pub day_number: usize,
    pub date: String,
    pub day_of_week: String,
    pub scenes: Vec<String>,
    pub locations: Vec<String>,
    pub crew_size: usize,
    pub estimated_hours: f32,
    pub notes: String,
}

impl ShootingDay {
    pub fn new(day_number: usize, date: String) -> Self {
        ShootingDay {
            day_number,
            date,
            day_of_week: String::new(),
            scenes: Vec::new(),
            locations: Vec::new(),
            crew_size: 0,
            estimated_hours: 0.0,
            notes: String::new(),
        }
    }

    pub fn with_day_of_week(mut self, dow: String) -> Self {
        self.day_of_week = dow;
        self
    }

    pub fn add_scene(&mut self, scene_id: String) {
        if !self.scenes.contains(&scene_id) {
            self.scenes.push(scene_id);
        }
    }

    pub fn add_location(&mut self, location: String) {
        if !self.locations.contains(&location) {
            self.locations.push(location);
        }
    }

    pub fn set_crew_size(&mut self, size: usize) {
        self.crew_size = size;
    }

    pub fn set_estimated_hours(&mut self, hours: f32) {
        self.estimated_hours = hours;
    }

    pub fn get_summary(&self) -> String {
        format!(
            "Day {}: {} ({}) - {} scenes, {} locations, {:.1}h",
            self.day_number,
            self.date,
            self.day_of_week,
            self.scenes.len(),
            self.locations.len(),
            self.estimated_hours
        )
    }

    pub fn get_location_count(&self) -> usize {
        self.locations.len()
    }

    pub fn get_location_changes(&self) -> usize {
        if self.locations.is_empty() {
            0
        } else {
            self.locations.len() - 1
        }
    }
}

/// Production Timeline
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProductionTimeline {
    pub shooting_days: Vec<ShootingDay>,
    pub location_locks: HashMap<String, LocationLock>,
    pub total_budget_days: usize,
    pub prep_days: usize,
    pub wrap_date: String,
}

impl ProductionTimeline {
    pub fn new() -> Self {
        ProductionTimeline {
            shooting_days: Vec::new(),
            location_locks: HashMap::new(),
            total_budget_days: 0,
            prep_days: 0,
            wrap_date: String::new(),
        }
    }

    pub fn add_shooting_day(&mut self, day: ShootingDay) -> usize {
        self.shooting_days.push(day);
        self.shooting_days.len()
    }

    pub fn get_shooting_day(&self, day_number: usize) -> Option<&ShootingDay> {
        self.shooting_days.iter().find(|d| d.day_number == day_number)
    }

    pub fn get_shooting_day_mut(&mut self, day_number: usize) -> Option<&mut ShootingDay> {
        self.shooting_days.iter_mut().find(|d| d.day_number == day_number)
    }

    pub fn add_location_lock(&mut self, lock: LocationLock) {
        let key = format!("{}-{}", lock.location, lock.shooting_day);
        self.location_locks.insert(key, lock);
    }

    pub fn get_location_lock(&self, location: &str, day: &str) -> Option<&LocationLock> {
        let key = format!("{}-{}", location, day);
        self.location_locks.get(&key)
    }

    pub fn get_all_location_locks(&self) -> Vec<&LocationLock> {
        let mut locks: Vec<_> = self.location_locks.values().collect();
        locks.sort_by(|a, b| {
            if a.shooting_day == b.shooting_day {
                a.location.cmp(&b.location)
            } else {
                a.shooting_day.cmp(&b.shooting_day)
            }
        });
        locks
    }

    pub fn get_location_locks_by_status(&self, status: &LockStatus) -> Vec<&LocationLock> {
        self.get_all_location_locks()
            .into_iter()
            .filter(|l| l.status == *status)
            .collect()
    }

    pub fn get_total_shooting_days(&self) -> usize {
        self.shooting_days.len()
    }

    pub fn get_total_scenes(&self) -> usize {
        self.shooting_days.iter().map(|d| d.scenes.len()).sum()
    }

    pub fn get_total_hours(&self) -> f32 {
        self.shooting_days.iter().map(|d| d.estimated_hours).sum()
    }

    pub fn get_average_hours_per_day(&self) -> f32 {
        if self.get_total_shooting_days() == 0 {
            0.0
        } else {
            self.get_total_hours() / self.get_total_shooting_days() as f32
        }
    }

    pub fn get_all_locations_in_schedule(&self) -> Vec<String> {
        let mut locations = HashSet::new();
        for day in &self.shooting_days {
            for loc in &day.locations {
                locations.insert(loc.clone());
            }
        }
        let mut result: Vec<_> = locations.into_iter().collect();
        result.sort();
        result
    }

    pub fn get_all_scenes_in_schedule(&self) -> Vec<String> {
        let mut scenes = HashSet::new();
        for day in &self.shooting_days {
            for scene in &day.scenes {
                scenes.insert(scene.clone());
            }
        }
        let mut result: Vec<_> = scenes.into_iter().collect();
        result.sort();
        result
    }

    pub fn get_days_for_location(&self, location: &str) -> Vec<&ShootingDay> {
        self.shooting_days
            .iter()
            .filter(|d| d.locations.contains(&location.to_string()))
            .collect()
    }

    pub fn get_days_for_scene(&self, scene_id: &str) -> Vec<&ShootingDay> {
        self.shooting_days
            .iter()
            .filter(|d| d.scenes.contains(&scene_id.to_string()))
            .collect()
    }

    pub fn get_location_lock_coverage(&self) -> f32 {
        if self.location_locks.is_empty() {
            0.0
        } else {
            let locked = self.get_location_locks_by_status(&LockStatus::Confirmed).len();
            (locked as f32 / self.location_locks.len() as f32) * 100.0
        }
    }

    pub fn get_schedule_efficiency(&self) -> ScheduleEfficiency {
        let total_locations = self.get_all_locations_in_schedule().len();
        let total_location_moves: usize = self.shooting_days
            .iter()
            .map(|d| d.get_location_changes())
            .sum();

        ScheduleEfficiency {
            total_days: self.get_total_shooting_days(),
            total_locations,
            location_moves: total_location_moves,
            average_moves_per_day: if self.get_total_shooting_days() > 0 {
                total_location_moves as f32 / self.get_total_shooting_days() as f32
            } else {
                0.0
            },
            lock_coverage_percent: self.get_location_lock_coverage(),
        }
    }

    pub fn generate_production_schedule(&self) -> ProductionSchedule {
        ProductionSchedule {
            shooting_days: self.shooting_days.iter().map(|d| d.get_summary()).collect(),
            total_days: self.get_total_shooting_days(),
            total_hours: self.get_total_hours(),
            average_hours_per_day: self.get_average_hours_per_day(),
            locations: self.get_all_locations_in_schedule(),
            prep_days: self.prep_days,
            wrap_date: self.wrap_date.clone(),
        }
    }

    pub fn generate_crew_schedule(&self) -> CrewSchedule {
        let mut crew_days = HashMap::new();
        let mut total_crew = 0;

        for day in &self.shooting_days {
            crew_days.insert(day.day_number, day.crew_size);
            total_crew = total_crew.max(day.crew_size);
        }

        CrewSchedule {
            crew_days,
            peak_crew_size: total_crew,
            average_crew_size: if self.get_total_shooting_days() > 0 {
                self.shooting_days.iter().map(|d| d.crew_size).sum::<usize>()
                    / self.get_total_shooting_days()
            } else {
                0
            },
        }
    }

    pub fn has_schedule_conflict(&self) -> bool {
        for day in &self.shooting_days {
            if day.locations.len() > 1 {
                // Multiple locations in one day might indicate conflicts
                if day.estimated_hours > 12.0 {
                    return true;
                }
            }
        }
        false
    }
}

impl Default for ProductionTimeline {
    fn default() -> Self {
        Self::new()
    }
}

/// Schedule efficiency metrics
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScheduleEfficiency {
    pub total_days: usize,
    pub total_locations: usize,
    pub location_moves: usize,
    pub average_moves_per_day: f32,
    pub lock_coverage_percent: f32,
}

/// Production schedule report
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProductionSchedule {
    pub shooting_days: Vec<String>,
    pub total_days: usize,
    pub total_hours: f32,
    pub average_hours_per_day: f32,
    pub locations: Vec<String>,
    pub prep_days: usize,
    pub wrap_date: String,
}

/// Crew schedule report
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CrewSchedule {
    pub crew_days: HashMap<usize, usize>,
    pub peak_crew_size: usize,
    pub average_crew_size: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_location_lock_creation() {
        let lock = LocationLock::new("Living Room".to_string(), "Monday".to_string());
        assert_eq!(lock.location, "Living Room");
        assert_eq!(lock.shooting_day, "Monday");
        assert_eq!(lock.status, LockStatus::Available);
    }

    #[test]
    fn test_location_lock_add_scene() {
        let mut lock = LocationLock::new("Living Room".to_string(), "Monday".to_string());
        lock.add_scene("SC-001".to_string());
        lock.add_scene("SC-001".to_string()); // Duplicate
        assert_eq!(lock.scenes.len(), 1);
    }

    #[test]
    fn test_location_lock_set_status() {
        let mut lock = LocationLock::new("Living Room".to_string(), "Monday".to_string());
        lock.set_status(LockStatus::Locked);
        assert_eq!(lock.status, LockStatus::Locked);
    }

    #[test]
    fn test_location_lock_get_status_name() {
        let lock = LocationLock::new("Living Room".to_string(), "Monday".to_string());
        assert_eq!(lock.get_status_name(), "Available");
    }

    #[test]
    fn test_shooting_day_creation() {
        let day = ShootingDay::new(1, "2026-12-28".to_string());
        assert_eq!(day.day_number, 1);
        assert_eq!(day.date, "2026-12-28");
        assert_eq!(day.scenes.len(), 0);
    }

    #[test]
    fn test_shooting_day_with_day_of_week() {
        let day = ShootingDay::new(1, "2026-12-28".to_string())
            .with_day_of_week("Monday".to_string());
        assert_eq!(day.day_of_week, "Monday");
    }

    #[test]
    fn test_shooting_day_add_scene() {
        let mut day = ShootingDay::new(1, "2026-12-28".to_string());
        day.add_scene("SC-001".to_string());
        day.add_scene("SC-001".to_string()); // Duplicate
        assert_eq!(day.scenes.len(), 1);
    }

    #[test]
    fn test_shooting_day_add_location() {
        let mut day = ShootingDay::new(1, "2026-12-28".to_string());
        day.add_location("Living Room".to_string());
        day.add_location("Living Room".to_string()); // Duplicate
        assert_eq!(day.locations.len(), 1);
    }

    #[test]
    fn test_shooting_day_set_crew_size() {
        let mut day = ShootingDay::new(1, "2026-12-28".to_string());
        day.set_crew_size(50);
        assert_eq!(day.crew_size, 50);
    }

    #[test]
    fn test_shooting_day_set_estimated_hours() {
        let mut day = ShootingDay::new(1, "2026-12-28".to_string());
        day.set_estimated_hours(10.5);
        assert_eq!(day.estimated_hours, 10.5);
    }

    #[test]
    fn test_shooting_day_get_summary() {
        let day = ShootingDay::new(1, "2026-12-28".to_string())
            .with_day_of_week("Monday".to_string());
        let summary = day.get_summary();
        assert!(summary.contains("Day 1"));
        assert!(summary.contains("Monday"));
    }

    #[test]
    fn test_shooting_day_get_location_changes() {
        let mut day = ShootingDay::new(1, "2026-12-28".to_string());
        day.add_location("Living Room".to_string());
        day.add_location("Kitchen".to_string());
        day.add_location("Bedroom".to_string());

        // Location changes = locations - 1
        assert_eq!(day.get_location_changes(), 2);
    }

    #[test]
    fn test_production_timeline_creation() {
        let timeline = ProductionTimeline::new();
        assert_eq!(timeline.get_total_shooting_days(), 0);
        assert_eq!(timeline.location_locks.len(), 0);
    }

    #[test]
    fn test_add_shooting_day() {
        let mut timeline = ProductionTimeline::new();
        let day = ShootingDay::new(1, "2026-12-28".to_string());
        timeline.add_shooting_day(day);
        assert_eq!(timeline.get_total_shooting_days(), 1);
    }

    #[test]
    fn test_get_shooting_day() {
        let mut timeline = ProductionTimeline::new();
        let day = ShootingDay::new(1, "2026-12-28".to_string());
        timeline.add_shooting_day(day);

        let retrieved = timeline.get_shooting_day(1);
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().date, "2026-12-28");
    }

    #[test]
    fn test_add_location_lock() {
        let mut timeline = ProductionTimeline::new();
        let lock = LocationLock::new("Living Room".to_string(), "Monday".to_string());
        timeline.add_location_lock(lock);
        assert_eq!(timeline.location_locks.len(), 1);
    }

    #[test]
    fn test_get_location_lock() {
        let mut timeline = ProductionTimeline::new();
        let lock = LocationLock::new("Living Room".to_string(), "Monday".to_string());
        timeline.add_location_lock(lock);

        let retrieved = timeline.get_location_lock("Living Room", "Monday");
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_get_total_scenes() {
        let mut timeline = ProductionTimeline::new();
        let mut day = ShootingDay::new(1, "2026-12-28".to_string());
        day.add_scene("SC-001".to_string());
        day.add_scene("SC-002".to_string());

        timeline.add_shooting_day(day);

        assert_eq!(timeline.get_total_scenes(), 2);
    }

    #[test]
    fn test_get_total_hours() {
        let mut timeline = ProductionTimeline::new();
        let mut day1 = ShootingDay::new(1, "2026-12-28".to_string());
        let mut day2 = ShootingDay::new(2, "2026-12-29".to_string());

        day1.set_estimated_hours(8.0);
        day2.set_estimated_hours(10.0);

        timeline.add_shooting_day(day1);
        timeline.add_shooting_day(day2);

        assert_eq!(timeline.get_total_hours(), 18.0);
    }

    #[test]
    fn test_get_average_hours_per_day() {
        let mut timeline = ProductionTimeline::new();
        let mut day1 = ShootingDay::new(1, "2026-12-28".to_string());
        let mut day2 = ShootingDay::new(2, "2026-12-29".to_string());

        day1.set_estimated_hours(8.0);
        day2.set_estimated_hours(10.0);

        timeline.add_shooting_day(day1);
        timeline.add_shooting_day(day2);

        assert_eq!(timeline.get_average_hours_per_day(), 9.0);
    }

    #[test]
    fn test_get_all_locations_in_schedule() {
        let mut timeline = ProductionTimeline::new();
        let mut day1 = ShootingDay::new(1, "2026-12-28".to_string());
        let mut day2 = ShootingDay::new(2, "2026-12-29".to_string());

        day1.add_location("Living Room".to_string());
        day2.add_location("Kitchen".to_string());

        timeline.add_shooting_day(day1);
        timeline.add_shooting_day(day2);

        let locations = timeline.get_all_locations_in_schedule();
        assert_eq!(locations.len(), 2);
    }

    #[test]
    fn test_get_days_for_location() {
        let mut timeline = ProductionTimeline::new();
        let mut day1 = ShootingDay::new(1, "2026-12-28".to_string());
        let mut day2 = ShootingDay::new(2, "2026-12-29".to_string());

        day1.add_location("Living Room".to_string());
        day2.add_location("Living Room".to_string());

        timeline.add_shooting_day(day1);
        timeline.add_shooting_day(day2);

        let days = timeline.get_days_for_location("Living Room");
        assert_eq!(days.len(), 2);
    }

    #[test]
    fn test_get_schedule_efficiency() {
        let mut timeline = ProductionTimeline::new();
        let mut day = ShootingDay::new(1, "2026-12-28".to_string());
        day.add_location("Living Room".to_string());
        day.add_location("Kitchen".to_string());

        timeline.add_shooting_day(day);

        let efficiency = timeline.get_schedule_efficiency();
        assert_eq!(efficiency.total_days, 1);
        assert_eq!(efficiency.total_locations, 2);
    }

    #[test]
    fn test_generate_production_schedule() {
        let mut timeline = ProductionTimeline::new();
        timeline.prep_days = 5;
        timeline.wrap_date = "2026-12-30".to_string();

        let mut day = ShootingDay::new(1, "2026-12-28".to_string());
        day.set_estimated_hours(8.0);

        timeline.add_shooting_day(day);

        let schedule = timeline.generate_production_schedule();
        assert_eq!(schedule.total_days, 1);
        assert_eq!(schedule.prep_days, 5);
    }

    #[test]
    fn test_generate_crew_schedule() {
        let mut timeline = ProductionTimeline::new();
        let mut day = ShootingDay::new(1, "2026-12-28".to_string());
        day.set_crew_size(50);

        timeline.add_shooting_day(day);

        let crew_schedule = timeline.generate_crew_schedule();
        assert_eq!(crew_schedule.peak_crew_size, 50);
    }

    #[test]
    fn test_location_lock_coverage() {
        let mut timeline = ProductionTimeline::new();
        let mut lock1 = LocationLock::new("Living Room".to_string(), "Monday".to_string());
        let mut lock2 = LocationLock::new("Kitchen".to_string(), "Tuesday".to_string());

        lock1.set_status(LockStatus::Confirmed);
        lock2.set_status(LockStatus::Available);

        timeline.add_location_lock(lock1);
        timeline.add_location_lock(lock2);

        let coverage = timeline.get_location_lock_coverage();
        assert_eq!(coverage, 50.0);
    }

    #[test]
    fn test_has_schedule_conflict() {
        let mut timeline = ProductionTimeline::new();
        let mut day = ShootingDay::new(1, "2026-12-28".to_string());
        day.add_location("Living Room".to_string());
        day.add_location("Kitchen".to_string());
        day.set_estimated_hours(14.0);

        timeline.add_shooting_day(day);

        assert!(timeline.has_schedule_conflict());
    }

    #[test]
    fn test_empty_timeline() {
        let timeline = ProductionTimeline::new();
        assert_eq!(timeline.get_total_hours(), 0.0);
        assert_eq!(timeline.get_average_hours_per_day(), 0.0);
    }

    #[test]
    fn test_location_lock_multiple() {
        let mut timeline = ProductionTimeline::new();
        let lock1 = LocationLock::new("Living Room".to_string(), "Monday".to_string());
        let lock2 = LocationLock::new("Living Room".to_string(), "Tuesday".to_string());

        timeline.add_location_lock(lock1);
        timeline.add_location_lock(lock2);

        let all_locks = timeline.get_all_location_locks();
        assert_eq!(all_locks.len(), 2);
    }

    #[test]
    fn test_shooting_day_get_location_count() {
        let mut day = ShootingDay::new(1, "2026-12-28".to_string());
        day.add_location("Living Room".to_string());
        day.add_location("Kitchen".to_string());

        assert_eq!(day.get_location_count(), 2);
    }
}
