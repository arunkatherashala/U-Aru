//! Production tracking for crew and schedule

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::error::PipelineResult;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CrewRole {
    Director, Producer, Cinematographer, Editor, Animator, Other(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrewInfo {
    pub id: Uuid,
    pub name: String,
    pub role: CrewRole,
    pub email: Option<String>,
}

impl CrewInfo {
    pub fn new(name: &str, role: CrewRole) -> Self {
        CrewInfo {
            id: Uuid::new_v4(),
            name: name.to_string(),
            role,
            email: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskStatus {
    NotStarted, InProgress, Completed, Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleEntry {
    pub id: Uuid,
    pub title: String,
    pub status: TaskStatus,
    pub assigned_to: Vec<Uuid>,
}

impl ScheduleEntry {
    pub fn new(title: &str) -> Self {
        ScheduleEntry {
            id: Uuid::new_v4(),
            title: title.to_string(),
            status: TaskStatus::NotStarted,
            assigned_to: Vec::new(),
        }
    }
}

pub struct ProductionTracker {
    crew: HashMap<Uuid, CrewInfo>,
    schedule: HashMap<Uuid, ScheduleEntry>,
}

impl ProductionTracker {
    pub fn new() -> Self {
        ProductionTracker {
            crew: HashMap::new(),
            schedule: HashMap::new(),
        }
    }

    pub fn add_crew(&mut self, crew: CrewInfo) -> PipelineResult<Uuid> {
        let id = crew.id;
        self.crew.insert(id, crew);
        Ok(id)
    }

    pub fn get_crew(&self, id: Uuid) -> Option<&CrewInfo> {
        self.crew.get(&id)
    }

    pub fn add_schedule(&mut self, entry: ScheduleEntry) -> PipelineResult<Uuid> {
        let id = entry.id;
        self.schedule.insert(id, entry);
        Ok(id)
    }

    pub fn crew_count(&self) -> usize {
        self.crew.len()
    }

    pub fn schedule_count(&self) -> usize {
        self.schedule.len()
    }
}

impl Default for ProductionTracker {
    fn default() -> Self {
        Self::new()
    }
}
