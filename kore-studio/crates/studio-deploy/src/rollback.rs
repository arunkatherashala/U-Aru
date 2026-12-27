//! Rollback management for deployments

use crate::error::{DeployError, Result};
use crate::versioning::Version;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Rollback status
#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum RollbackStatus {
    Available,
    InProgress,
    Completed,
    Failed,
    Expired,
}

impl std::fmt::Display for RollbackStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RollbackStatus::Available => write!(f, "available"),
            RollbackStatus::InProgress => write!(f, "in_progress"),
            RollbackStatus::Completed => write!(f, "completed"),
            RollbackStatus::Failed => write!(f, "failed"),
            RollbackStatus::Expired => write!(f, "expired"),
        }
    }
}

/// Represents a rollback point
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackPoint {
    pub id: String,
    pub version: Version,
    pub status: RollbackStatus,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub metadata: HashMap<String, String>,
    pub rollback_started_at: Option<DateTime<Utc>>,
    pub rollback_completed_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
}

impl RollbackPoint {
    /// Create a new rollback point
    pub fn new(version: Version, retention_days: u32) -> Self {
        let now = Utc::now();
        let expires_at = now
            + chrono::Duration::try_days(retention_days as i64).unwrap_or_default();

        RollbackPoint {
            id: uuid::Uuid::new_v4().to_string(),
            version,
            status: RollbackStatus::Available,
            created_at: now,
            expires_at,
            metadata: HashMap::new(),
            rollback_started_at: None,
            rollback_completed_at: None,
            error: None,
        }
    }

    /// Check if rollback point is expired
    pub fn is_expired(&self) -> bool {
        Utc::now() > self.expires_at
    }

    /// Mark as expired
    pub fn mark_expired(&mut self) -> Result<()> {
        if self.is_expired() {
            self.status = RollbackStatus::Expired;
            Ok(())
        } else {
            Err(DeployError::RollbackFailed(
                "Rollback point has not expired yet".to_string(),
            ))
        }
    }

    /// Start rollback
    pub fn start_rollback(&mut self) -> Result<()> {
        if self.is_expired() {
            return Err(DeployError::RollbackFailed(
                "Cannot rollback to expired version".to_string(),
            ));
        }

        match self.status {
            RollbackStatus::Available => {
                self.status = RollbackStatus::InProgress;
                self.rollback_started_at = Some(Utc::now());
                Ok(())
            }
            _ => Err(DeployError::RollbackFailed(format!(
                "Cannot rollback in {} status",
                self.status
            ))),
        }
    }

    /// Complete rollback
    pub fn complete_rollback(&mut self) -> Result<()> {
        match self.status {
            RollbackStatus::InProgress => {
                self.status = RollbackStatus::Completed;
                self.rollback_completed_at = Some(Utc::now());
                self.error = None;
                Ok(())
            }
            _ => Err(DeployError::RollbackFailed(format!(
                "Cannot complete rollback in {} status",
                self.status
            ))),
        }
    }

    /// Mark rollback as failed
    pub fn fail_rollback(&mut self, error: impl Into<String>) -> Result<()> {
        match self.status {
            RollbackStatus::InProgress => {
                self.status = RollbackStatus::Failed;
                self.rollback_completed_at = Some(Utc::now());
                self.error = Some(error.into());
                Ok(())
            }
            _ => Err(DeployError::RollbackFailed(format!(
                "Cannot fail rollback in {} status",
                self.status
            ))),
        }
    }

    /// Add metadata
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    /// Get rollback duration
    pub fn duration(&self) -> Option<std::time::Duration> {
        if let (Some(start), Some(end)) = (self.rollback_started_at, self.rollback_completed_at) {
            Some((end - start).to_std().unwrap_or_default())
        } else {
            None
        }
    }
}

/// Manages rollback points
pub struct RollbackManager {
    rollback_points: HashMap<String, RollbackPoint>,
    retention_days: u32,
}

impl RollbackManager {
    /// Create a new rollback manager
    pub fn new(retention_days: u32) -> Self {
        RollbackManager {
            rollback_points: HashMap::new(),
            retention_days,
        }
    }

    /// Create a rollback point
    pub fn create_rollback_point(&mut self, version: Version) -> Result<RollbackPoint> {
        let point = RollbackPoint::new(version, self.retention_days);
        let id = point.id.clone();
        self.rollback_points.insert(id, point.clone());
        Ok(point)
    }

    /// Get a rollback point
    pub fn get_rollback_point(&self, id: &str) -> Result<&RollbackPoint> {
        self.rollback_points
            .get(id)
            .ok_or_else(|| DeployError::RollbackPointNotFound(id.to_string()))
    }

    /// Get mutable rollback point
    pub fn get_rollback_point_mut(&mut self, id: &str) -> Result<&mut RollbackPoint> {
        self.rollback_points
            .get_mut(id)
            .ok_or_else(|| DeployError::RollbackPointNotFound(id.to_string()))
    }

    /// Find rollback point by version
    pub fn find_by_version(&self, version: &Version) -> Result<&RollbackPoint> {
        self.rollback_points
            .values()
            .find(|p| &p.version == version)
            .ok_or_else(|| DeployError::RollbackPointNotFound(version.to_string()))
    }

    /// List all rollback points
    pub fn list_rollback_points(&self) -> Vec<&RollbackPoint> {
        self.rollback_points.values().collect()
    }

    /// List available rollback points
    pub fn list_available(&self) -> Vec<&RollbackPoint> {
        self.rollback_points
            .values()
            .filter(|p| p.status == RollbackStatus::Available && !p.is_expired())
            .collect()
    }

    /// Start rollback to a version
    pub fn start_rollback(&mut self, id: &str) -> Result<()> {
        // Check if another rollback is in progress
        if self
            .rollback_points
            .values()
            .any(|p| p.status == RollbackStatus::InProgress)
        {
            return Err(DeployError::RollbackFailed(
                "Another rollback is already in progress".to_string(),
            ));
        }

        self.get_rollback_point_mut(id)?.start_rollback()
    }

    /// Complete rollback
    pub fn complete_rollback(&mut self, id: &str) -> Result<()> {
        self.get_rollback_point_mut(id)?.complete_rollback()
    }

    /// Fail rollback
    pub fn fail_rollback(&mut self, id: &str, error: impl Into<String>) -> Result<()> {
        self.get_rollback_point_mut(id)?.fail_rollback(error)
    }

    /// Clean up expired rollback points
    pub fn cleanup_expired(&mut self) -> usize {
        let expired: Vec<String> = self
            .rollback_points
            .iter()
            .filter(|(_, p)| p.is_expired())
            .map(|(k, _)| k.clone())
            .collect();

        let count = expired.len();
        for id in expired {
            self.rollback_points.remove(&id);
        }
        count
    }

    /// Count rollback points by status
    pub fn count_by_status(&self, status: &RollbackStatus) -> usize {
        self.rollback_points
            .values()
            .filter(|p| &p.status == status)
            .count()
    }

    /// Set retention days
    pub fn set_retention_days(&mut self, days: u32) {
        self.retention_days = days;
    }

    /// Get retention days
    pub fn retention_days(&self) -> u32 {
        self.retention_days
    }

    /// Remove a rollback point
    pub fn remove_rollback_point(&mut self, id: &str) -> Result<RollbackPoint> {
        self.rollback_points
            .remove(id)
            .ok_or_else(|| DeployError::RollbackPointNotFound(id.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rollback_point_creation() {
        let point = RollbackPoint::new(Version::new(1, 0, 0), 30);
        assert_eq!(point.status, RollbackStatus::Available);
        assert!(!point.is_expired());
    }

    #[test]
    fn test_rollback_point_is_expired_false() {
        let point = RollbackPoint::new(Version::new(1, 0, 0), 30);
        assert!(!point.is_expired());
    }

    #[test]
    fn test_rollback_point_start_rollback() {
        let mut point = RollbackPoint::new(Version::new(1, 0, 0), 30);
        assert!(point.start_rollback().is_ok());
        assert_eq!(point.status, RollbackStatus::InProgress);
        assert!(point.rollback_started_at.is_some());
    }

    #[test]
    fn test_rollback_point_complete_rollback() {
        let mut point = RollbackPoint::new(Version::new(1, 0, 0), 30);
        point.start_rollback().unwrap();
        assert!(point.complete_rollback().is_ok());
        assert_eq!(point.status, RollbackStatus::Completed);
        assert!(point.rollback_completed_at.is_some());
    }

    #[test]
    fn test_rollback_point_fail_rollback() {
        let mut point = RollbackPoint::new(Version::new(1, 0, 0), 30);
        point.start_rollback().unwrap();
        assert!(point.fail_rollback("Storage error").is_ok());
        assert_eq!(point.status, RollbackStatus::Failed);
        assert_eq!(point.error, Some("Storage error".to_string()));
    }

    #[test]
    fn test_rollback_point_with_metadata() {
        let point = RollbackPoint::new(Version::new(1, 0, 0), 30)
            .with_metadata("environment", "production")
            .with_metadata("region", "us-west");

        assert_eq!(point.metadata.get("environment"), Some(&"production".to_string()));
    }

    #[test]
    fn test_rollback_point_duration() {
        let mut point = RollbackPoint::new(Version::new(1, 0, 0), 30);
        point.start_rollback().unwrap();
        point.complete_rollback().unwrap();
        assert!(point.duration().is_some());
    }

    #[test]
    fn test_rollback_manager_creation() {
        let manager = RollbackManager::new(30);
        assert_eq!(manager.retention_days(), 30);
    }

    #[test]
    fn test_rollback_manager_create_point() {
        let mut manager = RollbackManager::new(30);
        let point = manager.create_rollback_point(Version::new(1, 0, 0)).unwrap();
        assert_eq!(point.status, RollbackStatus::Available);
    }

    #[test]
    fn test_rollback_manager_get() {
        let mut manager = RollbackManager::new(30);
        let point = manager.create_rollback_point(Version::new(1, 0, 0)).unwrap();
        let id = point.id.clone();
        let found = manager.get_rollback_point(&id).unwrap();
        assert_eq!(found.id, id);
    }

    #[test]
    fn test_rollback_manager_find_by_version() {
        let mut manager = RollbackManager::new(30);
        let v = Version::new(1, 0, 0);
        manager.create_rollback_point(v.clone()).unwrap();
        let found = manager.find_by_version(&v).unwrap();
        assert_eq!(found.version, v);
    }

    #[test]
    fn test_rollback_manager_list() {
        let mut manager = RollbackManager::new(30);
        manager.create_rollback_point(Version::new(1, 0, 0)).unwrap();
        manager.create_rollback_point(Version::new(1, 1, 0)).unwrap();
        assert_eq!(manager.list_rollback_points().len(), 2);
    }

    #[test]
    fn test_rollback_manager_list_available() {
        let mut manager = RollbackManager::new(30);
        let p1 = manager.create_rollback_point(Version::new(1, 0, 0)).unwrap();
        let p2 = manager.create_rollback_point(Version::new(1, 1, 0)).unwrap();

        let id1 = p1.id.clone();

        manager.get_rollback_point_mut(&id1).unwrap().start_rollback().unwrap();

        let available = manager.list_available();
        assert_eq!(available.len(), 1);
    }

    #[test]
    fn test_rollback_manager_start_rollback() {
        let mut manager = RollbackManager::new(30);
        let point = manager.create_rollback_point(Version::new(1, 0, 0)).unwrap();
        let id = point.id.clone();
        assert!(manager.start_rollback(&id).is_ok());
    }

    #[test]
    fn test_rollback_manager_complete_rollback() {
        let mut manager = RollbackManager::new(30);
        let point = manager.create_rollback_point(Version::new(1, 0, 0)).unwrap();
        let id = point.id.clone();
        manager.start_rollback(&id).unwrap();
        assert!(manager.complete_rollback(&id).is_ok());
    }

    #[test]
    fn test_rollback_manager_fail_rollback() {
        let mut manager = RollbackManager::new(30);
        let point = manager.create_rollback_point(Version::new(1, 0, 0)).unwrap();
        let id = point.id.clone();
        manager.start_rollback(&id).unwrap();
        assert!(manager.fail_rollback(&id, "Database error").is_ok());
    }

    #[test]
    fn test_rollback_manager_concurrent_rollbacks() {
        let mut manager = RollbackManager::new(30);
        let p1 = manager.create_rollback_point(Version::new(1, 0, 0)).unwrap();
        let p2 = manager.create_rollback_point(Version::new(1, 1, 0)).unwrap();

        let id1 = p1.id.clone();
        let id2 = p2.id.clone();

        manager.start_rollback(&id1).unwrap();
        assert!(manager.start_rollback(&id2).is_err());
    }

    #[test]
    fn test_rollback_manager_count_by_status() {
        let mut manager = RollbackManager::new(30);
        let p1 = manager.create_rollback_point(Version::new(1, 0, 0)).unwrap();
        let p2 = manager.create_rollback_point(Version::new(1, 1, 0)).unwrap();

        let id1 = p1.id.clone();

        manager.start_rollback(&id1).unwrap();

        assert_eq!(manager.count_by_status(&RollbackStatus::InProgress), 1);
        assert_eq!(manager.count_by_status(&RollbackStatus::Available), 1);
    }

    #[test]
    fn test_rollback_manager_set_retention() {
        let mut manager = RollbackManager::new(30);
        manager.set_retention_days(60);
        assert_eq!(manager.retention_days(), 60);
    }

    #[test]
    fn test_rollback_manager_remove_point() {
        let mut manager = RollbackManager::new(30);
        let point = manager.create_rollback_point(Version::new(1, 0, 0)).unwrap();
        let id = point.id.clone();
        let removed = manager.remove_rollback_point(&id).unwrap();
        assert_eq!(removed.version.major, 1);
        assert!(manager.get_rollback_point(&id).is_err());
    }

    #[test]
    fn test_rollback_manager_cleanup_expired() {
        let mut manager = RollbackManager::new(0); // 0 days = already expired
        manager.create_rollback_point(Version::new(1, 0, 0)).unwrap();
        manager.create_rollback_point(Version::new(1, 1, 0)).unwrap();

        let initial_count = manager.list_rollback_points().len();
        assert_eq!(initial_count, 2);

        // Wait a bit to ensure expiration
        std::thread::sleep(std::time::Duration::from_millis(10));

        let cleaned = manager.cleanup_expired();
        assert!(cleaned > 0);
    }

    #[test]
    fn test_rollback_status_display() {
        assert_eq!(RollbackStatus::Available.to_string(), "available");
        assert_eq!(RollbackStatus::Completed.to_string(), "completed");
        assert_eq!(RollbackStatus::Failed.to_string(), "failed");
    }

    #[test]
    fn test_rollback_point_serialization() {
        let point = RollbackPoint::new(Version::new(1, 0, 0), 30)
            .with_metadata("key", "value");
        let json = serde_json::to_string(&point).unwrap();
        let deserialized: RollbackPoint = serde_json::from_str(&json).unwrap();
        assert_eq!(point.version, deserialized.version);
    }

    #[test]
    fn test_rollback_point_start_then_invalid_actions() {
        let mut point = RollbackPoint::new(Version::new(1, 0, 0), 30);
        point.start_rollback().unwrap();
        // Can't start again
        assert!(point.start_rollback().is_err());
    }

    #[test]
    fn test_rollback_manager_get_mut() {
        let mut manager = RollbackManager::new(30);
        let point = manager.create_rollback_point(Version::new(1, 0, 0)).unwrap();
        let id = point.id.clone();
        {
            let p = manager.get_rollback_point_mut(&id).unwrap();
            p.start_rollback().unwrap();
        }
        let retrieved = manager.get_rollback_point(&id).unwrap();
        assert_eq!(retrieved.status, RollbackStatus::InProgress);
    }
}
