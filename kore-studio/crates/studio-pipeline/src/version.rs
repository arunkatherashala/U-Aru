//! Version control and history management

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::error::PipelineResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VersionId(pub Uuid);

impl VersionId {
    pub fn new() -> Self {
        VersionId(Uuid::new_v4())
    }
}

impl Default for VersionId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChangeType {
    Created, Modified, Deleted, Merged, Branched, Restored,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionEntry {
    pub id: VersionId,
    pub version_number: u32,
    pub target_id: Uuid,
    pub change_type: ChangeType,
    pub timestamp: DateTime<Utc>,
    pub author: String,
    pub description: String,
}

impl VersionEntry {
    pub fn new(
        version_number: u32,
        target_id: Uuid,
        change_type: ChangeType,
        author: &str,
        description: &str,
    ) -> Self {
        VersionEntry {
            id: VersionId::new(),
            version_number,
            target_id,
            change_type,
            timestamp: Utc::now(),
            author: author.to_string(),
            description: description.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeLog {
    pub entries: Vec<VersionEntry>,
}

impl ChangeLog {
    pub fn new() -> Self {
        ChangeLog {
            entries: Vec::new(),
        }
    }

    pub fn add_entry(&mut self, entry: VersionEntry) {
        self.entries.push(entry);
    }
}

impl Default for ChangeLog {
    fn default() -> Self {
        Self::new()
    }
}

pub struct VersionManager {
    changelog: ChangeLog,
}

impl VersionManager {
    pub fn new() -> Self {
        VersionManager {
            changelog: ChangeLog::new(),
        }
    }

    pub fn create_version(
        &mut self,
        target_id: Uuid,
        change_type: ChangeType,
        author: &str,
        description: &str,
    ) -> PipelineResult<VersionId> {
        let entries = self.changelog.entries.iter().filter(|e| e.target_id == target_id).count();
        let version_number = entries as u32 + 1;

        let entry = VersionEntry::new(version_number, target_id, change_type, author, description);
        let version_id = entry.id;
        self.changelog.add_entry(entry);

        Ok(version_id)
    }

    pub fn get_version(&self, version_id: VersionId) -> Option<&VersionEntry> {
        self.changelog
            .entries
            .iter()
            .find(|e| e.id == version_id)
    }

    pub fn get_versions(&self, target_id: Uuid) -> Vec<&VersionEntry> {
        self.changelog
            .entries
            .iter()
            .filter(|e| e.target_id == target_id)
            .collect()
    }

    pub fn count(&self) -> usize {
        self.changelog.entries.len()
    }
}

impl Default for VersionManager {
    fn default() -> Self {
        Self::new()
    }
}
