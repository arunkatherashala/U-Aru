//! Shot tracking and status management

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::error::PipelineResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ShotId(pub Uuid);

impl ShotId {
    pub fn new() -> Self {
        ShotId(Uuid::new_v4())
    }
}

impl Default for ShotId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotStatus {
    Planning, InProgress, InReview, Approved, Locked, Archived,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryStatus {
    pub format: String,
    pub status: DeliveryState,
    pub path: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    pub file_size: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeliveryState {
    Pending, InProgress, Complete, Failed,
}

impl DeliveryStatus {
    pub fn new(format: &str) -> Self {
        DeliveryStatus {
            format: format.to_string(),
            status: DeliveryState::Pending,
            path: None,
            created_at: None,
            file_size: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShotMetadata {
    pub id: ShotId,
    pub name: String,
    pub sequence: Option<String>,
    pub shot_number: u32,
    pub description: String,
    pub status: ShotStatus,
    pub duration_frames: u32,
    pub frame_rate: f32,
    pub created_at: DateTime<Utc>,
    pub modified_at: DateTime<Utc>,
    pub delivery_formats: Vec<DeliveryStatus>,
}

impl ShotMetadata {
    pub fn new(name: &str, sequence: Option<&str>, shot_number: u32) -> Self {
        ShotMetadata {
            id: ShotId::new(),
            name: name.to_string(),
            sequence: sequence.map(|s| s.to_string()),
            shot_number,
            description: String::new(),
            status: ShotStatus::Planning,
            duration_frames: 0,
            frame_rate: 24.0,
            created_at: Utc::now(),
            modified_at: Utc::now(),
            delivery_formats: vec![],
        }
    }
}

pub struct ShotTracker {
    shots: HashMap<ShotId, ShotMetadata>,
    sequence_index: HashMap<String, Vec<ShotId>>,
}

impl ShotTracker {
    pub fn new() -> Self {
        ShotTracker {
            shots: HashMap::new(),
            sequence_index: HashMap::new(),
        }
    }

    pub fn add_shot(&mut self, metadata: ShotMetadata) -> PipelineResult<ShotId> {
        let id = metadata.id;
        let sequence = metadata.sequence.clone();

        self.shots.insert(id, metadata);

        if let Some(seq) = sequence {
            self.sequence_index.entry(seq).or_default().push(id);
        }

        Ok(id)
    }

    pub fn get_shot(&self, id: ShotId) -> Option<&ShotMetadata> {
        self.shots.get(&id)
    }

    pub fn get_by_status(&self, status: ShotStatus) -> Vec<&ShotMetadata> {
        self.shots
            .values()
            .filter(|shot| shot.status == status)
            .collect()
    }

    pub fn count(&self) -> usize {
        self.shots.len()
    }
}

impl Default for ShotTracker {
    fn default() -> Self {
        Self::new()
    }
}
