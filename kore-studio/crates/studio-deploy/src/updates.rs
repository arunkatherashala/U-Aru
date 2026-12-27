//! Update management for deployments

use crate::error::{DeployError, Result};
use crate::versioning::Version;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Update strategy
#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum UpdateStrategy {
    Manual,
    Automatic,
    Scheduled,
    Progressive,
}

impl std::fmt::Display for UpdateStrategy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UpdateStrategy::Manual => write!(f, "manual"),
            UpdateStrategy::Automatic => write!(f, "automatic"),
            UpdateStrategy::Scheduled => write!(f, "scheduled"),
            UpdateStrategy::Progressive => write!(f, "progressive"),
        }
    }
}

/// Update status
#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum UpdateStatus {
    Pending,
    InProgress,
    Completed,
    Failed,
    Paused,
}

impl std::fmt::Display for UpdateStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UpdateStatus::Pending => write!(f, "pending"),
            UpdateStatus::InProgress => write!(f, "in_progress"),
            UpdateStatus::Completed => write!(f, "completed"),
            UpdateStatus::Failed => write!(f, "failed"),
            UpdateStatus::Paused => write!(f, "paused"),
        }
    }
}

/// Represents an update
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Update {
    pub id: String,
    pub from_version: Version,
    pub to_version: Version,
    pub strategy: UpdateStrategy,
    pub status: UpdateStatus,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub metadata: HashMap<String, String>,
    pub error: Option<String>,
}

impl Update {
    /// Create a new update
    pub fn new(from: Version, to: Version, strategy: UpdateStrategy) -> Self {
        Update {
            id: uuid::Uuid::new_v4().to_string(),
            from_version: from,
            to_version: to,
            strategy,
            status: UpdateStatus::Pending,
            created_at: Utc::now(),
            started_at: None,
            completed_at: None,
            metadata: HashMap::new(),
            error: None,
        }
    }

    /// Start the update
    pub fn start(&mut self) -> Result<()> {
        match self.status {
            UpdateStatus::Pending | UpdateStatus::Paused => {
                self.status = UpdateStatus::InProgress;
                self.started_at = Some(Utc::now());
                Ok(())
            }
            _ => Err(DeployError::UpdateFailed(format!(
                "Cannot start update in {} status",
                self.status
            ))),
        }
    }

    /// Mark update as completed
    pub fn complete(&mut self) -> Result<()> {
        match self.status {
            UpdateStatus::InProgress => {
                self.status = UpdateStatus::Completed;
                self.completed_at = Some(Utc::now());
                self.error = None;
                Ok(())
            }
            _ => Err(DeployError::UpdateFailed(format!(
                "Cannot complete update in {} status",
                self.status
            ))),
        }
    }

    /// Mark update as failed
    pub fn fail(&mut self, error: impl Into<String>) -> Result<()> {
        match self.status {
            UpdateStatus::InProgress => {
                self.status = UpdateStatus::Failed;
                self.completed_at = Some(Utc::now());
                self.error = Some(error.into());
                Ok(())
            }
            _ => Err(DeployError::UpdateFailed(format!(
                "Cannot fail update in {} status",
                self.status
            ))),
        }
    }

    /// Pause the update
    pub fn pause(&mut self) -> Result<()> {
        match self.status {
            UpdateStatus::InProgress => {
                self.status = UpdateStatus::Paused;
                Ok(())
            }
            _ => Err(DeployError::UpdateFailed(format!(
                "Cannot pause update in {} status",
                self.status
            ))),
        }
    }

    /// Resume the update
    pub fn resume(&mut self) -> Result<()> {
        match self.status {
            UpdateStatus::Paused => {
                self.status = UpdateStatus::InProgress;
                Ok(())
            }
            _ => Err(DeployError::UpdateFailed(format!(
                "Cannot resume update in {} status",
                self.status
            ))),
        }
    }

    /// Get duration if completed
    pub fn duration(&self) -> Option<std::time::Duration> {
        if let (Some(start), Some(end)) = (self.started_at, self.completed_at) {
            Some((end - start).to_std().unwrap_or_default())
        } else {
            None
        }
    }

    /// Add metadata
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }
}

/// Manages updates
pub struct UpdateManager {
    updates: HashMap<String, Update>,
    current_version: Version,
}

impl UpdateManager {
    /// Create a new update manager
    pub fn new(current_version: Version) -> Self {
        UpdateManager {
            updates: HashMap::new(),
            current_version,
        }
    }

    /// Create a new update
    pub fn create_update(
        &mut self,
        to_version: Version,
        strategy: UpdateStrategy,
    ) -> Result<Update> {
        let update = Update::new(self.current_version.clone(), to_version.clone(), strategy);
        let id = update.id.clone();
        self.updates.insert(id, update.clone());
        Ok(update)
    }

    /// Get an update
    pub fn get_update(&self, id: &str) -> Result<&Update> {
        self.updates
            .get(id)
            .ok_or_else(|| DeployError::UpdateFailed(format!("Update not found: {}", id)))
    }

    /// Get mutable update
    pub fn get_update_mut(&mut self, id: &str) -> Result<&mut Update> {
        self.updates
            .get_mut(id)
            .ok_or_else(|| DeployError::UpdateFailed(format!("Update not found: {}", id)))
    }

    /// Start an update
    pub fn start_update(&mut self, id: &str) -> Result<()> {
        // Check if another update is in progress
        if self.updates.values().any(|u| u.status == UpdateStatus::InProgress) {
            return Err(DeployError::DeploymentInProgress);
        }

        self.get_update_mut(id)?.start()
    }

    /// Complete an update
    pub fn complete_update(&mut self, id: &str) -> Result<()> {
        {
            let update = self.get_update_mut(id)?;
            update.complete()?;
            self.current_version = update.to_version.clone();
        }
        Ok(())
    }

    /// Fail an update
    pub fn fail_update(&mut self, id: &str, error: impl Into<String>) -> Result<()> {
        self.get_update_mut(id)?.fail(error)
    }

    /// List all updates
    pub fn list_updates(&self) -> Vec<&Update> {
        self.updates.values().collect()
    }

    /// List completed updates
    pub fn list_completed(&self) -> Vec<&Update> {
        self.updates
            .values()
            .filter(|u| u.status == UpdateStatus::Completed)
            .collect()
    }

    /// List failed updates
    pub fn list_failed(&self) -> Vec<&Update> {
        self.updates
            .values()
            .filter(|u| u.status == UpdateStatus::Failed)
            .collect()
    }

    /// Count updates by status
    pub fn count_by_status(&self, status: &UpdateStatus) -> usize {
        self.updates.values().filter(|u| &u.status == status).count()
    }

    /// Get current version
    pub fn current_version(&self) -> &Version {
        &self.current_version
    }

    /// Set current version
    pub fn set_current_version(&mut self, version: Version) {
        self.current_version = version;
    }

    /// Find update from version to version
    pub fn find_update(&self, from: &Version, to: &Version) -> Option<&Update> {
        self.updates.values().find(|u| {
            u.from_version == *from && u.to_version == *to && u.status == UpdateStatus::Completed
        })
    }

    /// Get update history
    pub fn history(&self) -> Vec<&Update> {
        let mut updates: Vec<_> = self
            .updates
            .values()
            .filter(|u| u.status == UpdateStatus::Completed)
            .collect();
        updates.sort_by(|a, b| b.completed_at.cmp(&a.completed_at));
        updates
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_update_creation() {
        let update = Update::new(
            Version::new(1, 0, 0),
            Version::new(1, 1, 0),
            UpdateStrategy::Manual,
        );
        assert_eq!(update.status, UpdateStatus::Pending);
    }

    #[test]
    fn test_update_start() {
        let mut update = Update::new(
            Version::new(1, 0, 0),
            Version::new(1, 1, 0),
            UpdateStrategy::Manual,
        );
        assert!(update.start().is_ok());
        assert_eq!(update.status, UpdateStatus::InProgress);
        assert!(update.started_at.is_some());
    }

    #[test]
    fn test_update_complete() {
        let mut update = Update::new(
            Version::new(1, 0, 0),
            Version::new(1, 1, 0),
            UpdateStrategy::Manual,
        );
        update.start().unwrap();
        assert!(update.complete().is_ok());
        assert_eq!(update.status, UpdateStatus::Completed);
        assert!(update.completed_at.is_some());
    }

    #[test]
    fn test_update_fail() {
        let mut update = Update::new(
            Version::new(1, 0, 0),
            Version::new(1, 1, 0),
            UpdateStrategy::Manual,
        );
        update.start().unwrap();
        assert!(update.fail("Network error").is_ok());
        assert_eq!(update.status, UpdateStatus::Failed);
        assert_eq!(update.error, Some("Network error".to_string()));
    }

    #[test]
    fn test_update_pause() {
        let mut update = Update::new(
            Version::new(1, 0, 0),
            Version::new(1, 1, 0),
            UpdateStrategy::Manual,
        );
        update.start().unwrap();
        assert!(update.pause().is_ok());
        assert_eq!(update.status, UpdateStatus::Paused);
    }

    #[test]
    fn test_update_resume() {
        let mut update = Update::new(
            Version::new(1, 0, 0),
            Version::new(1, 1, 0),
            UpdateStrategy::Manual,
        );
        update.start().unwrap();
        update.pause().unwrap();
        assert!(update.resume().is_ok());
        assert_eq!(update.status, UpdateStatus::InProgress);
    }

    #[test]
    fn test_update_duration() {
        let mut update = Update::new(
            Version::new(1, 0, 0),
            Version::new(1, 1, 0),
            UpdateStrategy::Manual,
        );
        update.start().unwrap();
        update.complete().unwrap();
        assert!(update.duration().is_some());
    }

    #[test]
    fn test_update_with_metadata() {
        let update = Update::new(
            Version::new(1, 0, 0),
            Version::new(1, 1, 0),
            UpdateStrategy::Manual,
        )
        .with_metadata("environment", "staging")
        .with_metadata("initiated_by", "user");

        assert_eq!(update.metadata.get("environment"), Some(&"staging".to_string()));
    }

    #[test]
    fn test_update_manager_creation() {
        let manager = UpdateManager::new(Version::new(1, 0, 0));
        assert_eq!(manager.current_version().major, 1);
    }

    #[test]
    fn test_update_manager_create_update() {
        let mut manager = UpdateManager::new(Version::new(1, 0, 0));
        let update = manager
            .create_update(Version::new(1, 1, 0), UpdateStrategy::Manual)
            .unwrap();
        assert_eq!(update.from_version.minor, 0);
        assert_eq!(update.to_version.minor, 1);
    }

    #[test]
    fn test_update_manager_get() {
        let mut manager = UpdateManager::new(Version::new(1, 0, 0));
        let update = manager
            .create_update(Version::new(1, 1, 0), UpdateStrategy::Manual)
            .unwrap();
        let id = update.id.clone();
        let found = manager.get_update(&id).unwrap();
        assert_eq!(found.id, id);
    }

    #[test]
    fn test_update_manager_start_update() {
        let mut manager = UpdateManager::new(Version::new(1, 0, 0));
        let update = manager
            .create_update(Version::new(1, 1, 0), UpdateStrategy::Manual)
            .unwrap();
        let id = update.id.clone();
        assert!(manager.start_update(&id).is_ok());
    }

    #[test]
    fn test_update_manager_complete_update() {
        let mut manager = UpdateManager::new(Version::new(1, 0, 0));
        let update = manager
            .create_update(Version::new(1, 1, 0), UpdateStrategy::Manual)
            .unwrap();
        let id = update.id.clone();
        manager.start_update(&id).unwrap();
        assert!(manager.complete_update(&id).is_ok());
        assert_eq!(manager.current_version().minor, 1);
    }

    #[test]
    fn test_update_manager_fail_update() {
        let mut manager = UpdateManager::new(Version::new(1, 0, 0));
        let update = manager
            .create_update(Version::new(1, 1, 0), UpdateStrategy::Manual)
            .unwrap();
        let id = update.id.clone();
        manager.start_update(&id).unwrap();
        assert!(manager.fail_update(&id, "Connection failed").is_ok());
    }

    #[test]
    fn test_update_manager_concurrent_updates() {
        let mut manager = UpdateManager::new(Version::new(1, 0, 0));
        let u1 = manager
            .create_update(Version::new(1, 1, 0), UpdateStrategy::Manual)
            .unwrap();
        let u2 = manager
            .create_update(Version::new(2, 0, 0), UpdateStrategy::Manual)
            .unwrap();

        let id1 = u1.id.clone();
        let id2 = u2.id.clone();

        manager.start_update(&id1).unwrap();
        assert!(manager.start_update(&id2).is_err());
    }

    #[test]
    fn test_update_manager_list() {
        let mut manager = UpdateManager::new(Version::new(1, 0, 0));
        manager
            .create_update(Version::new(1, 1, 0), UpdateStrategy::Manual)
            .unwrap();
        manager
            .create_update(Version::new(1, 2, 0), UpdateStrategy::Manual)
            .unwrap();
        assert_eq!(manager.list_updates().len(), 2);
    }

    #[test]
    fn test_update_manager_list_completed() {
        let mut manager = UpdateManager::new(Version::new(1, 0, 0));
        let u1 = manager
            .create_update(Version::new(1, 1, 0), UpdateStrategy::Manual)
            .unwrap();
        let u2 = manager
            .create_update(Version::new(1, 2, 0), UpdateStrategy::Manual)
            .unwrap();

        let id1 = u1.id.clone();

        manager.start_update(&id1).unwrap();
        manager.complete_update(&id1).unwrap();

        assert_eq!(manager.list_completed().len(), 1);
    }

    #[test]
    fn test_update_manager_count_by_status() {
        let mut manager = UpdateManager::new(Version::new(1, 0, 0));
        let u1 = manager
            .create_update(Version::new(1, 1, 0), UpdateStrategy::Manual)
            .unwrap();
        let u2 = manager
            .create_update(Version::new(1, 2, 0), UpdateStrategy::Manual)
            .unwrap();

        let id1 = u1.id.clone();

        manager.start_update(&id1).unwrap();

        assert_eq!(manager.count_by_status(&UpdateStatus::InProgress), 1);
        assert_eq!(manager.count_by_status(&UpdateStatus::Pending), 1);
    }

    #[test]
    fn test_update_manager_set_current_version() {
        let mut manager = UpdateManager::new(Version::new(1, 0, 0));
        manager.set_current_version(Version::new(2, 0, 0));
        assert_eq!(manager.current_version().major, 2);
    }

    #[test]
    fn test_update_manager_find_update() {
        let mut manager = UpdateManager::new(Version::new(1, 0, 0));
        let update = manager
            .create_update(Version::new(1, 1, 0), UpdateStrategy::Manual)
            .unwrap();
        let id = update.id.clone();

        manager.start_update(&id).unwrap();
        manager.complete_update(&id).unwrap();

        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 1, 0);
        let found = manager.find_update(&v1, &v2);
        assert!(found.is_some());
    }

    #[test]
    fn test_update_manager_history() {
        let mut manager = UpdateManager::new(Version::new(1, 0, 0));
        let u1 = manager
            .create_update(Version::new(1, 1, 0), UpdateStrategy::Manual)
            .unwrap();
        let u2 = manager
            .create_update(Version::new(1, 2, 0), UpdateStrategy::Manual)
            .unwrap();

        let id1 = u1.id.clone();
        let id2 = u2.id.clone();

        manager.start_update(&id1).unwrap();
        manager.complete_update(&id1).unwrap();

        manager.start_update(&id2).unwrap();
        manager.complete_update(&id2).unwrap();

        let history = manager.history();
        assert_eq!(history.len(), 2);
    }

    #[test]
    fn test_update_strategy_display() {
        assert_eq!(UpdateStrategy::Manual.to_string(), "manual");
        assert_eq!(UpdateStrategy::Automatic.to_string(), "automatic");
    }

    #[test]
    fn test_update_status_display() {
        assert_eq!(UpdateStatus::Pending.to_string(), "pending");
        assert_eq!(UpdateStatus::Completed.to_string(), "completed");
    }

    #[test]
    fn test_update_serialization() {
        let update = Update::new(
            Version::new(1, 0, 0),
            Version::new(1, 1, 0),
            UpdateStrategy::Manual,
        );
        let json = serde_json::to_string(&update).unwrap();
        let deserialized: Update = serde_json::from_str(&json).unwrap();
        assert_eq!(update.from_version, deserialized.from_version);
    }
}
