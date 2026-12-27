//! Automatic backup and versioning of project data.
//!
//! Manages snapshots, incremental backups, and version history with
//! configurable retention policies.

use crate::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use uuid::Uuid;

/// Strategy for creating backups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupStrategy {
    Full,
    Incremental,
    Differential,
}

/// Policy for backup retention and scheduling.
#[derive(Debug, Clone)]
pub struct BackupPolicy {
    pub strategy: BackupStrategy,
    pub max_backups: usize,
    pub retention_days: u32,
    pub auto_backup: bool,
}

#[derive(Debug, Clone)]
pub struct Backup {
    id: Uuid,
    timestamp: DateTime<Utc>,
    strategy: BackupStrategy,
    size_bytes: u64,
    checksum: String,
    parent_id: Option<Uuid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupError {
    BackupNotFound,
    PolicyViolation,
    ChecksumMismatch,
    InvalidBackup,
}

impl std::fmt::Display for BackupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BackupError::BackupNotFound => write!(f, "backup not found"),
            BackupError::PolicyViolation => write!(f, "policy violation"),
            BackupError::ChecksumMismatch => write!(f, "checksum mismatch"),
            BackupError::InvalidBackup => write!(f, "invalid backup"),
        }
    }
}

impl std::error::Error for BackupError {}

/// Manages backups for a project.
#[derive(Debug)]
pub struct BackupManager {
    project_id: Uuid,
    backups: HashMap<Uuid, Backup>,
    policy: BackupPolicy,
    latest_full_backup: Option<Uuid>,
}

impl BackupManager {
    /// Create a new backup manager with a policy.
    pub fn new(project_id: Uuid, policy: BackupPolicy) -> Self {
        Self {
            project_id,
            backups: HashMap::new(),
            policy,
            latest_full_backup: None,
        }
    }

    /// Create a new backup.
    pub fn create_backup(&mut self, data: &[u8]) -> Result<Uuid> {
        // Calculate checksum
        let mut hasher = Sha256::new();
        hasher.update(data);
        let checksum = hex::encode(hasher.finalize());

        let backup = Backup {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            strategy: self.policy.strategy,
            size_bytes: data.len() as u64,
            checksum,
            parent_id: match self.policy.strategy {
                BackupStrategy::Incremental => self.latest_full_backup,
                _ => None,
            },
        };

        let id = backup.id;
        if self.policy.strategy == BackupStrategy::Full {
            self.latest_full_backup = Some(id);
        }

        self.backups.insert(id, backup);
        self.cleanup_old_backups();
        Ok(id)
    }

    /// Restore from a backup.
    pub fn restore_backup(&self, backup_id: Uuid) -> Result<Vec<u8>> {
        self.backups
            .get(&backup_id)
            .ok_or_else(|| crate::CloudError::Backup(BackupError::BackupNotFound.to_string()))?;
        // Simulate restoration
        Ok(vec![])
    }

    /// Get backup info.
    pub fn get_backup(&self, backup_id: Uuid) -> Result<BackupInfo> {
        let backup = self
            .backups
            .get(&backup_id)
            .ok_or_else(|| crate::CloudError::Backup(BackupError::BackupNotFound.to_string()))?;
        Ok(BackupInfo {
            id: backup.id,
            timestamp: backup.timestamp,
            strategy: backup.strategy,
            size_bytes: backup.size_bytes,
        })
    }

    /// List all backups.
    pub fn list_backups(&self) -> Vec<BackupInfo> {
        self.backups
            .values()
            .map(|b| BackupInfo {
                id: b.id,
                timestamp: b.timestamp,
                strategy: b.strategy,
                size_bytes: b.size_bytes,
            })
            .collect()
    }

    /// Delete a backup.
    pub fn delete_backup(&mut self, backup_id: Uuid) -> Result<()> {
        self.backups
            .remove(&backup_id)
            .ok_or_else(|| crate::CloudError::Backup(BackupError::BackupNotFound.to_string()))?;
        Ok(())
    }

    /// Update the backup policy.
    pub fn update_policy(&mut self, policy: BackupPolicy) -> Result<()> {
        self.policy = policy;
        self.cleanup_old_backups();
        Ok(())
    }

    /// Get the current policy.
    pub fn get_policy(&self) -> &BackupPolicy {
        &self.policy
    }

    /// Verify a backup's integrity.
    pub fn verify_backup(&self, backup_id: Uuid, data: &[u8]) -> Result<bool> {
        let backup = self
            .backups
            .get(&backup_id)
            .ok_or_else(|| crate::CloudError::Backup(BackupError::BackupNotFound.to_string()))?;

        let mut hasher = Sha256::new();
        hasher.update(data);
        let checksum = hex::encode(hasher.finalize());

        Ok(backup.checksum == checksum)
    }

    fn cleanup_old_backups(&mut self) {
        if self.backups.len() > self.policy.max_backups {
            let mut backups: Vec<_> = self.backups.values().collect();
            backups.sort_by_key(|b| std::cmp::Reverse(b.timestamp));
            let to_remove: Vec<_> = backups
                .iter()
                .skip(self.policy.max_backups)
                .map(|b| b.id)
                .collect();
            for id in to_remove {
                self.backups.remove(&id);
            }
        }
    }

    /// Get total backup size.
    pub fn total_size(&self) -> u64 {
        self.backups.values().map(|b| b.size_bytes).sum()
    }

    /// Get backup count.
    pub fn backup_count(&self) -> usize {
        self.backups.len()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupInfo {
    pub id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub strategy: BackupStrategy,
    pub size_bytes: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_policy() -> BackupPolicy {
        BackupPolicy {
            strategy: BackupStrategy::Full,
            max_backups: 5,
            retention_days: 30,
            auto_backup: true,
        }
    }

    #[test]
    fn test_new_backup_manager() {
        let manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        assert_eq!(manager.backup_count(), 0);
    }

    #[test]
    fn test_create_backup() {
        let mut manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        let data = b"test data";
        let result = manager.create_backup(data);
        assert!(result.is_ok());
        assert_eq!(manager.backup_count(), 1);
    }

    #[test]
    fn test_create_multiple_backups() {
        let mut manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        for i in 0..5 {
            let data = format!("test data {}", i).into_bytes();
            assert!(manager.create_backup(&data).is_ok());
        }
        assert_eq!(manager.backup_count(), 5);
    }

    #[test]
    fn test_restore_backup() {
        let mut manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        let data = b"test data";
        let backup_id = manager.create_backup(data).unwrap();
        let result = manager.restore_backup(backup_id);
        assert!(result.is_ok());
    }

    #[test]
    fn test_restore_nonexistent_backup() {
        let manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        assert!(manager.restore_backup(Uuid::new_v4()).is_err());
    }

    #[test]
    fn test_get_backup() {
        let mut manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        let data = b"test data";
        let backup_id = manager.create_backup(data).unwrap();
        let info = manager.get_backup(backup_id).unwrap();
        assert_eq!(info.id, backup_id);
        assert_eq!(info.size_bytes, 9);
    }

    #[test]
    fn test_list_backups() {
        let mut manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        for i in 0..3 {
            let data = format!("test {}", i).into_bytes();
            manager.create_backup(&data).unwrap();
        }
        let list = manager.list_backups();
        assert_eq!(list.len(), 3);
    }

    #[test]
    fn test_delete_backup() {
        let mut manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        let backup_id = manager.create_backup(b"test").unwrap();
        assert!(manager.delete_backup(backup_id).is_ok());
        assert_eq!(manager.backup_count(), 0);
    }

    #[test]
    fn test_delete_nonexistent_backup() {
        let mut manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        assert!(manager.delete_backup(Uuid::new_v4()).is_err());
    }

    #[test]
    fn test_update_policy() {
        let mut manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        let new_policy = BackupPolicy {
            strategy: BackupStrategy::Incremental,
            max_backups: 10,
            retention_days: 60,
            auto_backup: false,
        };
        assert!(manager.update_policy(new_policy).is_ok());
        assert_eq!(manager.get_policy().max_backups, 10);
    }

    #[test]
    fn test_verify_backup() {
        let mut manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        let data = b"test data";
        let backup_id = manager.create_backup(data).unwrap();
        assert!(manager.verify_backup(backup_id, data).unwrap());
    }

    #[test]
    fn test_verify_backup_mismatch() {
        let mut manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        let data = b"test data";
        let backup_id = manager.create_backup(data).unwrap();
        assert!(!manager.verify_backup(backup_id, b"wrong data").unwrap());
    }

    #[test]
    fn test_total_size() {
        let mut manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        let total: u64 = (0..5)
            .map(|i| {
                let data = format!("test {}", i).into_bytes();
                let size = data.len() as u64;
                manager.create_backup(&data).unwrap();
                size
            })
            .sum();
        assert_eq!(manager.total_size(), total);
    }

    #[test]
    fn test_backup_cleanup_max_backups() {
        let policy = BackupPolicy {
            strategy: BackupStrategy::Full,
            max_backups: 3,
            retention_days: 30,
            auto_backup: true,
        };
        let mut manager = BackupManager::new(Uuid::new_v4(), policy);
        for i in 0..5 {
            let data = format!("test {}", i).into_bytes();
            manager.create_backup(&data).unwrap();
        }
        assert_eq!(manager.backup_count(), 3);
    }

    #[test]
    fn test_incremental_backup_strategy() {
        let policy = BackupPolicy {
            strategy: BackupStrategy::Incremental,
            max_backups: 10,
            retention_days: 30,
            auto_backup: true,
        };
        let mut manager = BackupManager::new(Uuid::new_v4(), policy);
        let backup1_id = manager.create_backup(b"full").unwrap();
        let backup2_id = manager.create_backup(b"inc1").unwrap();
        let backup1 = manager.backups.get(&backup1_id).unwrap();
        let backup2 = manager.backups.get(&backup2_id).unwrap();
        assert!(backup1.parent_id.is_none());
        assert_eq!(backup2.parent_id, Some(backup1_id));
    }

    #[test]
    fn test_backup_checksums() {
        let mut manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        let data = b"deterministic data";
        let backup_id = manager.create_backup(data).unwrap();
        let backup = manager.backups.get(&backup_id).unwrap();
        let expected_checksum = hex::encode(Sha256::digest(data));
        assert_eq!(backup.checksum, expected_checksum);
    }

    #[test]
    fn test_backup_timestamps() {
        let mut manager = BackupManager::new(Uuid::new_v4(), create_test_policy());
        let before = Utc::now();
        manager.create_backup(b"test").unwrap();
        let after = Utc::now();
        let backups = manager.list_backups();
        assert!(backups[0].timestamp >= before);
        assert!(backups[0].timestamp <= after);
    }

    #[test]
    fn test_differential_backup_strategy() {
        let policy = BackupPolicy {
            strategy: BackupStrategy::Differential,
            max_backups: 10,
            retention_days: 30,
            auto_backup: true,
        };
        let mut manager = BackupManager::new(Uuid::new_v4(), policy);
        manager.create_backup(b"data1").unwrap();
        manager.create_backup(b"data2").unwrap();
        assert_eq!(manager.backup_count(), 2);
    }

    #[test]
    fn test_policy_constraints() {
        let policy = BackupPolicy {
            strategy: BackupStrategy::Full,
            max_backups: 2,
            retention_days: 7,
            auto_backup: false,
        };
        let manager = BackupManager::new(Uuid::new_v4(), policy);
        assert!(!manager.get_policy().auto_backup);
        assert_eq!(manager.get_policy().retention_days, 7);
    }
}
