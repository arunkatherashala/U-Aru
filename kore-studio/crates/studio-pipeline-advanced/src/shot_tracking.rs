use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum ShotStatus { PreProduction, InProduction, InReview, Approved, Rendering, Delivered, Archived }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority { Low, Medium, High, Critical }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShotSchedule { pub scheduled_start: DateTime<Utc>, pub scheduled_end: DateTime<Utc>, pub estimated_hours: f32 }

impl ShotSchedule {
    pub fn new(start: DateTime<Utc>, end: DateTime<Utc>) -> Self {
        Self { scheduled_start: start, scheduled_end: end, estimated_hours: (end - start).num_hours() as f32 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shot {
    pub shot_id: String, pub sequence_id: String, pub sequence_number: u32,
    pub shot_name: String, pub status: ShotStatus, pub priority: Priority,
    pub assigned_to: Vec<String>, pub dependencies: Vec<String>, pub schedule: ShotSchedule,
}

impl Shot {
    pub fn new(seq_id: String, seq_num: u32, name: String, start: DateTime<Utc>, end: DateTime<Utc>) -> Self {
        Self {
            shot_id: Uuid::new_v4().to_string(), sequence_id: seq_id, sequence_number: seq_num,
            shot_name: name, status: ShotStatus::PreProduction, priority: Priority::Medium,
            assigned_to: Vec::new(), dependencies: Vec::new(), schedule: ShotSchedule::new(start, end),
        }
    }
}

pub struct ShotTracker { shots: HashMap<String, Shot>, sequence_index: HashMap<String, Vec<String>> }

impl ShotTracker {
    pub fn new() -> Self { Self { shots: HashMap::new(), sequence_index: HashMap::new() } }
    pub fn create_shot(&mut self, shot: Shot) -> Result<String, String> {
        let shot_id = shot.shot_id.clone();
        let seq_id = shot.sequence_id.clone();
        self.shots.insert(shot_id.clone(), shot);
        self.sequence_index.entry(seq_id).or_insert_with(Vec::new).push(shot_id.clone());
        Ok(shot_id)
    }
    pub fn get_shot(&self, shot_id: &str) -> Option<&Shot> { self.shots.get(shot_id) }
    pub fn total_shot_count(&self) -> usize { self.shots.len() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_shot_schedule() {
        let start = Utc::now();
        let end = start + chrono::Duration::hours(8);
        let s = ShotSchedule::new(start, end);
        assert_eq!(s.estimated_hours, 8.0);
    }
    #[test]
    fn test_shot_creation() {
        let start = Utc::now();
        let s = Shot::new("s1".to_string(), 1, "s001".to_string(), start, start + chrono::Duration::hours(1));
        assert_eq!(s.sequence_id, "s1");
    }
    #[test]
    fn test_shot_tracker() {
        let mut t = ShotTracker::new();
        let start = Utc::now();
        for i in 0..10 {
            let s = Shot::new("s1".to_string(), i, format!("s{:03}", i), start, start + chrono::Duration::hours(1));
            t.create_shot(s).unwrap();
        }
        assert_eq!(t.total_shot_count(), 10);
    }
    #[test]
    fn test_priority() {
        assert!(Priority::Low < Priority::High);
    }
    #[test]
    fn test_shot_status() {
        assert_ne!(ShotStatus::PreProduction, ShotStatus::Delivered);
    }
    #[test]
    fn test_large_sequence() {
        let mut t = ShotTracker::new();
        let start = Utc::now();
        for i in 0..100 {
            let s = Shot::new("seq".to_string(), i as u32, format!("s{:04}", i), start, start + chrono::Duration::hours(1));
            t.create_shot(s).unwrap();
        }
        assert_eq!(t.total_shot_count(), 100);
    }
}
