use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use chrono::{DateTime, Utc, Duration};
use uuid::Uuid;

/// Shot status enumeration
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum ShotStatus {
    PreProduction,
    InProduction,
    InReview,
    Approved,
    Rendering,
    Delivered,
    Archived,
}

/// Priority level for shots
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Low,
    Medium,
    High,
    Critical,
}

/// Shot scheduling information
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShotSchedule {
    pub scheduled_start: DateTime<Utc>,
    pub scheduled_end: DateTime<Utc>,
    pub actual_start: Option<DateTime<Utc>>,
    pub actual_end: Option<DateTime<Utc>>,
    pub estimated_hours: f32,
    pub actual_hours: Option<f32>,
}

impl ShotSchedule {
    pub fn new(start: DateTime<Utc>, end: DateTime<Utc>) -> Self {
        let duration = (end - start).num_hours() as f32;
        Self {
            scheduled_start: start,
            scheduled_end: end,
            actual_start: None,
            actual_end: None,
            estimated_hours: duration,
            actual_hours: None,
        }
    }

    pub fn start_work(&mut self) {
        self.actual_start = Some(Utc::now());
    }

    pub fn complete_work(&mut self) {
        self.actual_end = Some(Utc::now());
        if let (Some(start), Some(end)) = (self.actual_start, self.actual_end) {
            self.actual_hours = Some((end - start).num_minutes() as f32 / 60.0);
        }
    }

    pub fn is_overdue(&self) -> bool {
        Utc::now() > self.scheduled_end && self.actual_end.is_none()
    }

    pub fn get_time_remaining(&self) -> Option<Duration> {
        if self.actual_end.is_none() {
            Some(self.scheduled_end - Utc::now())
        } else {
            None
        }
    }

    pub fn is_on_track(&self) -> bool {
        if let Some(actual_hours) = self.actual_hours {
            actual_hours <= self.estimated_hours * 1.1 // 10% tolerance
        } else {
            Utc::now() <= self.scheduled_end
        }
    }
}

/// Individual shot information
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shot {
    pub shot_id: String,
    pub sequence_id: String,
    pub sequence_number: u32,
    pub shot_name: String,
    pub status: ShotStatus,
    pub priority: Priority,
    pub description: String,
    pub assigned_to: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub schedule: ShotSchedule,
    pub notes: Vec<String>,
    pub dependencies: Vec<String>,
}

impl Shot {
    pub fn new(
        sequence_id: String,
        sequence_number: u32,
        shot_name: String,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Self {
        Self {
            shot_id: Uuid::new_v4().to_string(),
            sequence_id,
            sequence_number,
            shot_name,
            status: ShotStatus::PreProduction,
            priority: Priority::Medium,
            description: String::new(),
            assigned_to: Vec::new(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
            schedule: ShotSchedule::new(start, end),
            notes: Vec::new(),
            dependencies: Vec::new(),
        }
    }

    pub fn set_status(&mut self, status: ShotStatus) {
        self.status = status;
        self.updated_at = Utc::now();
    }

    pub fn assign_to(&mut self, artist: String) {
        if !self.assigned_to.contains(&artist) {
            self.assigned_to.push(artist);
            self.updated_at = Utc::now();
        }
    }

    pub fn unassign_from(&mut self, artist: &str) {
        self.assigned_to.retain(|a| a != artist);
        self.updated_at = Utc::now();
    }

    pub fn add_dependency(&mut self, shot_id: String) {
        if !self.dependencies.contains(&shot_id) {
            self.dependencies.push(shot_id);
        }
    }

    pub fn add_note(&mut self, note: String) {
        self.notes.push(format!("[{}] {}", Utc::now().to_rfc3339(), note));
        self.updated_at = Utc::now();
    }

    pub fn can_start(&self, completed_shots: &[&Shot]) -> bool {
        self.dependencies.iter().all(|dep_id| {
            completed_shots.iter().any(|shot| shot.shot_id == *dep_id)
        })
    }
}

/// Shot tracking and management system
pub struct ShotTracker {
    shots: HashMap<String, Shot>,
    sequence_index: HashMap<String, Vec<String>>, // sequence_id -> shot_ids
}

impl ShotTracker {
    pub fn new() -> Self {
        Self {
            shots: HashMap::new(),
            sequence_index: HashMap::new(),
        }
    }

    pub fn create_shot(&mut self, shot: Shot) -> Result<String, String> {
        if self.shots.contains_key(&shot.shot_id) {
            return Err(format!("Shot {} already exists", shot.shot_id));
        }

        let shot_id = shot.shot_id.clone();
        let sequence_id = shot.sequence_id.clone();

        self.shots.insert(shot_id.clone(), shot);
        self.sequence_index
            .entry(sequence_id)
            .or_insert_with(Vec::new)
            .push(shot_id.clone());

        Ok(shot_id)
    }

    pub fn get_shot(&self, shot_id: &str) -> Option<&Shot> {
        self.shots.get(shot_id)
    }

    pub fn update_shot_status(&mut self, shot_id: &str, status: ShotStatus) -> Result<(), String> {
        self.shots
            .get_mut(shot_id)
            .ok_or_else(|| format!("Shot {} not found", shot_id))
            .map(|shot| shot.set_status(status))
    }

    pub fn get_shots_by_sequence(&self, sequence_id: &str) -> Vec<&Shot> {
        self.sequence_index
            .get(sequence_id)
            .unwrap_or(&Vec::new())
            .iter()
            .filter_map(|shot_id| self.shots.get(shot_id))
            .collect()
    }

    pub fn get_shots_by_status(&self, status: &ShotStatus) -> Vec<&Shot> {
        self.shots
            .values()
            .filter(|shot| shot.status == *status)
            .collect()
    }

    pub fn get_shots_by_artist(&self, artist: &str) -> Vec<&Shot> {
        self.shots
            .values()
            .filter(|shot| shot.assigned_to.contains(&artist.to_string()))
            .collect()
    }

    pub fn get_overdue_shots(&self) -> Vec<&Shot> {
        self.shots
            .values()
            .filter(|shot| shot.schedule.is_overdue())
            .collect()
    }

    pub fn get_critical_priority_shots(&self) -> Vec<&Shot> {
        self.shots
            .values()
            .filter(|shot| shot.priority == Priority::Critical)
            .collect()
    }

    pub fn get_completion_percentage(&self) -> f32 {
        if self.shots.is_empty() {
            return 0.0;
        }
        let completed = self.shots
            .values()
            .filter(|s| s.status == ShotStatus::Delivered)
            .count();
        (completed as f32 / self.shots.len() as f32) * 100.0
    }

    pub fn get_sequence_completion(&self, sequence_id: &str) -> f32 {
        let shots = self.get_shots_by_sequence(sequence_id);
        if shots.is_empty() {
            return 0.0;
        }
        let completed = shots
            .iter()
            .filter(|s| s.status == ShotStatus::Delivered)
            .count();
        (completed as f32 / shots.len() as f32) * 100.0
    }

    pub fn total_shot_count(&self) -> usize {
        self.shots.len()
    }

    pub fn sequence_count(&self) -> usize {
        self.sequence_index.len()
    }

    pub fn delete_shot(&mut self, shot_id: &str) -> Result<(), String> {
        if let Some(shot) = self.shots.remove(shot_id) {
            if let Some(shots) = self.sequence_index.get_mut(&shot.sequence_id) {
                shots.retain(|id| id != shot_id);
            }
            Ok(())
        } else {
            Err(format!("Shot {} not found", shot_id))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shot_schedule_creation() {
        let start = Utc::now();
        let end = start + Duration::hours(8);
        let schedule = ShotSchedule::new(start, end);

        assert_eq!(schedule.estimated_hours, 8.0);
        assert!(schedule.actual_start.is_none());
        assert!(schedule.actual_end.is_none());
    }

    #[test]
    fn test_shot_schedule_work_tracking() {
        let start = Utc::now();
        let end = start + Duration::hours(8);
        let mut schedule = ShotSchedule::new(start, end);

        schedule.start_work();
        assert!(schedule.actual_start.is_some());

        schedule.complete_work();
        assert!(schedule.actual_end.is_some());
        assert!(schedule.actual_hours.is_some());
    }

    #[test]
    fn test_shot_schedule_is_overdue() {
        let start = Utc::now() - Duration::hours(10);
        let end = Utc::now() - Duration::hours(1);
        let schedule = ShotSchedule::new(start, end);

        assert!(schedule.is_overdue());
    }

    #[test]
    fn test_shot_schedule_not_overdue() {
        let start = Utc::now();
        let end = Utc::now() + Duration::hours(8);
        let schedule = ShotSchedule::new(start, end);

        assert!(!schedule.is_overdue());
    }

    #[test]
    fn test_shot_creation() {
        let start = Utc::now();
        let end = start + Duration::hours(8);
        let shot = Shot::new(
            "seq_001".to_string(),
            1,
            "shot_001".to_string(),
            start,
            end,
        );

        assert_eq!(shot.sequence_id, "seq_001");
        assert_eq!(shot.sequence_number, 1);
        assert_eq!(shot.status, ShotStatus::PreProduction);
        assert_eq!(shot.priority, Priority::Medium);
    }

    #[test]
    fn test_shot_assign_artist() {
        let start = Utc::now();
        let end = start + Duration::hours(8);
        let mut shot = Shot::new(
            "seq_001".to_string(),
            1,
            "shot_001".to_string(),
            start,
            end,
        );

        shot.assign_to("alice".to_string());
        shot.assign_to("bob".to_string());

        assert_eq!(shot.assigned_to.len(), 2);
        assert!(shot.assigned_to.contains(&"alice".to_string()));
    }

    #[test]
    fn test_shot_no_duplicate_assignments() {
        let start = Utc::now();
        let end = start + Duration::hours(8);
        let mut shot = Shot::new(
            "seq_001".to_string(),
            1,
            "shot_001".to_string(),
            start,
            end,
        );

        shot.assign_to("alice".to_string());
        shot.assign_to("alice".to_string());

        assert_eq!(shot.assigned_to.len(), 1);
    }

    #[test]
    fn test_shot_unassign_artist() {
        let start = Utc::now();
        let end = start + Duration::hours(8);
        let mut shot = Shot::new(
            "seq_001".to_string(),
            1,
            "shot_001".to_string(),
            start,
            end,
        );

        shot.assign_to("alice".to_string());
        shot.assign_to("bob".to_string());
        shot.unassign_from("alice");

        assert_eq!(shot.assigned_to.len(), 1);
        assert_eq!(shot.assigned_to[0], "bob");
    }

    #[test]
    fn test_shot_dependencies() {
        let start = Utc::now();
        let end = start + Duration::hours(8);
        let mut shot = Shot::new(
            "seq_001".to_string(),
            1,
            "shot_001".to_string(),
            start,
            end,
        );

        shot.add_dependency("shot_000".to_string());
        shot.add_dependency("shot_prev".to_string());

        assert!(shot.dependencies.contains(&"shot_000".to_string()));
    }

    #[test]
    fn test_shot_no_duplicate_dependencies() {
        let start = Utc::now();
        let end = start + Duration::hours(8);
        let mut shot = Shot::new(
            "seq_001".to_string(),
            1,
            "shot_001".to_string(),
            start,
            end,
        );

        shot.add_dependency("shot_000".to_string());
        shot.add_dependency("shot_000".to_string());

        assert_eq!(shot.dependencies.len(), 1);
    }

    #[test]
    fn test_shot_notes() {
        let start = Utc::now();
        let end = start + Duration::hours(8);
        let mut shot = Shot::new(
            "seq_001".to_string(),
            1,
            "shot_001".to_string(),
            start,
            end,
        );

        shot.add_note("First pass completed".to_string());
        shot.add_note("Needs revision".to_string());

        assert_eq!(shot.notes.len(), 2);
        assert!(shot.notes[0].contains("First pass completed"));
    }

    #[test]
    fn test_shot_status_change() {
        let start = Utc::now();
        let end = start + Duration::hours(8);
        let mut shot = Shot::new(
            "seq_001".to_string(),
            1,
            "shot_001".to_string(),
            start,
            end,
        );

        assert_eq!(shot.status, ShotStatus::PreProduction);
        shot.set_status(ShotStatus::InProduction);
        assert_eq!(shot.status, ShotStatus::InProduction);
    }

    #[test]
    fn test_shot_tracker_creation() {
        let tracker = ShotTracker::new();
        assert_eq!(tracker.total_shot_count(), 0);
    }

    #[test]
    fn test_shot_tracker_create_shot() {
        let mut tracker = ShotTracker::new();
        let start = Utc::now();
        let end = start + Duration::hours(8);
        let shot = Shot::new(
            "seq_001".to_string(),
            1,
            "shot_001".to_string(),
            start,
            end,
        );

        let result = tracker.create_shot(shot);
        assert!(result.is_ok());
        assert_eq!(tracker.total_shot_count(), 1);
    }

    #[test]
    fn test_shot_tracker_get_shot() {
        let mut tracker = ShotTracker::new();
        let start = Utc::now();
        let end = start + Duration::hours(8);
        let shot = Shot::new(
            "seq_001".to_string(),
            1,
            "shot_001".to_string(),
            start,
            end,
        );
        let shot_id = shot.shot_id.clone();

        tracker.create_shot(shot).unwrap();
        let retrieved = tracker.get_shot(&shot_id);

        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().shot_name, "shot_001");
    }

    #[test]
    fn test_shot_tracker_get_shots_by_sequence() {
        let mut tracker = ShotTracker::new();
        let start = Utc::now();

        for i in 0..5 {
            let shot = Shot::new(
                "seq_001".to_string(),
                i,
                format!("shot_{:03}", i),
                start + Duration::hours(i as i64),
                start + Duration::hours(i as i64 + 1),
            );
            tracker.create_shot(shot).unwrap();
        }

        let shots = tracker.get_shots_by_sequence("seq_001");
        assert_eq!(shots.len(), 5);
    }

    #[test]
    fn test_shot_tracker_get_shots_by_status() {
        let mut tracker = ShotTracker::new();
        let start = Utc::now();

        for i in 0..3 {
            let mut shot = Shot::new(
                "seq_001".to_string(),
                i,
                format!("shot_{:03}", i),
                start + Duration::hours(i as i64),
                start + Duration::hours(i as i64 + 1),
            );
            if i == 0 {
                shot.set_status(ShotStatus::Delivered);
            }
            tracker.create_shot(shot).unwrap();
        }

        let delivered = tracker.get_shots_by_status(&ShotStatus::Delivered);
        let in_prod = tracker.get_shots_by_status(&ShotStatus::PreProduction);

        assert_eq!(delivered.len(), 1);
        assert_eq!(in_prod.len(), 2);
    }

    #[test]
    fn test_shot_tracker_get_shots_by_artist() {
        let mut tracker = ShotTracker::new();
        let start = Utc::now();

        let mut shot1 = Shot::new(
            "seq_001".to_string(),
            1,
            "shot_001".to_string(),
            start,
            start + Duration::hours(1),
        );
        let mut shot2 = Shot::new(
            "seq_001".to_string(),
            2,
            "shot_002".to_string(),
            start,
            start + Duration::hours(1),
        );

        shot1.assign_to("alice".to_string());
        shot2.assign_to("alice".to_string());
        shot2.assign_to("bob".to_string());

        tracker.create_shot(shot1).unwrap();
        tracker.create_shot(shot2).unwrap();

        let alice_shots = tracker.get_shots_by_artist("alice");
        let bob_shots = tracker.get_shots_by_artist("bob");

        assert_eq!(alice_shots.len(), 2);
        assert_eq!(bob_shots.len(), 1);
    }

    #[test]
    fn test_shot_tracker_get_critical_shots() {
        let mut tracker = ShotTracker::new();
        let start = Utc::now();

        for i in 0..3 {
            let mut shot = Shot::new(
                "seq_001".to_string(),
                i,
                format!("shot_{:03}", i),
                start + Duration::hours(i as i64),
                start + Duration::hours(i as i64 + 1),
            );
            if i == 1 {
                shot.priority = Priority::Critical;
            }
            tracker.create_shot(shot).unwrap();
        }

        let critical = tracker.get_critical_priority_shots();
        assert_eq!(critical.len(), 1);
    }

    #[test]
    fn test_shot_tracker_completion_percentage() {
        let mut tracker = ShotTracker::new();
        let start = Utc::now();

        for i in 0..4 {
            let mut shot = Shot::new(
                "seq_001".to_string(),
                i,
                format!("shot_{:03}", i),
                start + Duration::hours(i as i64),
                start + Duration::hours(i as i64 + 1),
            );
            if i < 2 {
                shot.set_status(ShotStatus::Delivered);
            }
            tracker.create_shot(shot).unwrap();
        }

        assert_eq!(tracker.get_completion_percentage(), 50.0);
    }

    #[test]
    fn test_shot_tracker_sequence_completion() {
        let mut tracker = ShotTracker::new();
        let start = Utc::now();

        for i in 0..4 {
            let mut shot = Shot::new(
                "seq_001".to_string(),
                i,
                format!("shot_{:03}", i),
                start + Duration::hours(i as i64),
                start + Duration::hours(i as i64 + 1),
            );
            if i < 3 {
                shot.set_status(ShotStatus::Delivered);
            }
            tracker.create_shot(shot).unwrap();
        }

        assert_eq!(tracker.get_sequence_completion("seq_001"), 75.0);
    }

    #[test]
    fn test_shot_tracker_delete_shot() {
        let mut tracker = ShotTracker::new();
        let start = Utc::now();
        let shot = Shot::new(
            "seq_001".to_string(),
            1,
            "shot_001".to_string(),
            start,
            start + Duration::hours(1),
        );
        let shot_id = shot.shot_id.clone();

        tracker.create_shot(shot).unwrap();
        assert_eq!(tracker.total_shot_count(), 1);

        tracker.delete_shot(&shot_id).unwrap();
        assert_eq!(tracker.total_shot_count(), 0);
    }

    #[test]
    fn test_priority_ordering() {
        let p1 = Priority::Low;
        let p2 = Priority::Medium;
        let p3 = Priority::High;
        let p4 = Priority::Critical;

        assert!(p1 < p2);
        assert!(p2 < p3);
        assert!(p3 < p4);
    }
}
