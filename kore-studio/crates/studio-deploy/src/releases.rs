//! Release management for deployments

use crate::error::{DeployError, Result};
use crate::versioning::Version;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Release status
#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ReleaseStatus {
    Draft,
    Staged,
    Released,
    Deprecated,
    Yanked,
}

impl std::fmt::Display for ReleaseStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReleaseStatus::Draft => write!(f, "draft"),
            ReleaseStatus::Staged => write!(f, "staged"),
            ReleaseStatus::Released => write!(f, "released"),
            ReleaseStatus::Deprecated => write!(f, "deprecated"),
            ReleaseStatus::Yanked => write!(f, "yanked"),
        }
    }
}

/// Represents a release
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Release {
    pub id: String,
    pub version: Version,
    pub status: ReleaseStatus,
    pub created_at: DateTime<Utc>,
    pub released_at: Option<DateTime<Utc>>,
    pub metadata: HashMap<String, String>,
    pub changelog: Option<String>,
    pub assets: Vec<String>,
}

impl Release {
    /// Create a new release
    pub fn new(version: Version) -> Self {
        Release {
            id: Uuid::new_v4().to_string(),
            version,
            status: ReleaseStatus::Draft,
            created_at: Utc::now(),
            released_at: None,
            metadata: HashMap::new(),
            changelog: None,
            assets: Vec::new(),
        }
    }

    /// Set release notes/changelog
    pub fn with_changelog(mut self, changelog: impl Into<String>) -> Self {
        self.changelog = Some(changelog.into());
        self
    }

    /// Add metadata
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    /// Add asset
    pub fn add_asset(&mut self, asset: impl Into<String>) {
        self.assets.push(asset.into());
    }

    /// Stage the release
    pub fn stage(&mut self) -> Result<()> {
        match self.status {
            ReleaseStatus::Draft => {
                self.status = ReleaseStatus::Staged;
                Ok(())
            }
            _ => Err(DeployError::InvalidReleaseState(format!(
                "Cannot stage release in {} state",
                self.status
            ))),
        }
    }

    /// Mark as released
    pub fn mark_released(&mut self) -> Result<()> {
        match self.status {
            ReleaseStatus::Staged => {
                self.status = ReleaseStatus::Released;
                self.released_at = Some(Utc::now());
                Ok(())
            }
            _ => Err(DeployError::InvalidReleaseState(format!(
                "Cannot release from {} state",
                self.status
            ))),
        }
    }

    /// Deprecate the release
    pub fn deprecate(&mut self) -> Result<()> {
        match self.status {
            ReleaseStatus::Released => {
                self.status = ReleaseStatus::Deprecated;
                Ok(())
            }
            _ => Err(DeployError::InvalidReleaseState(format!(
                "Can only deprecate released versions"
            ))),
        }
    }

    /// Yank the release
    pub fn yank(&mut self) -> Result<()> {
        match self.status {
            ReleaseStatus::Staged | ReleaseStatus::Released | ReleaseStatus::Deprecated => {
                self.status = ReleaseStatus::Yanked;
                Ok(())
            }
            _ => Err(DeployError::InvalidReleaseState(format!(
                "Cannot yank release in {} state",
                self.status
            ))),
        }
    }
}

/// Manages releases
pub struct ReleaseManager {
    releases: HashMap<String, Release>,
}

impl ReleaseManager {
    /// Create a new release manager
    pub fn new() -> Self {
        ReleaseManager {
            releases: HashMap::new(),
        }
    }

    /// Create a new release
    pub fn create_release(&mut self, version: Version) -> Result<Release> {
        let release = Release::new(version);
        let id = release.id.clone();
        self.releases.insert(id.clone(), release.clone());
        Ok(release)
    }

    /// Get a release by ID
    pub fn get_release(&self, id: &str) -> Result<&Release> {
        self.releases
            .get(id)
            .ok_or_else(|| DeployError::ReleaseNotFound(id.to_string()))
    }

    /// Get mutable release
    pub fn get_release_mut(&mut self, id: &str) -> Result<&mut Release> {
        self.releases
            .get_mut(id)
            .ok_or_else(|| DeployError::ReleaseNotFound(id.to_string()))
    }

    /// Find release by version
    pub fn find_by_version(&self, version: &Version) -> Result<&Release> {
        self.releases
            .values()
            .find(|r| &r.version == version)
            .ok_or_else(|| DeployError::ReleaseNotFound(version.to_string()))
    }

    /// List all releases
    pub fn list_releases(&self) -> Vec<&Release> {
        self.releases.values().collect()
    }

    /// List released versions
    pub fn list_released(&self) -> Vec<&Release> {
        self.releases
            .values()
            .filter(|r| r.status == ReleaseStatus::Released)
            .collect()
    }

    /// Get latest released version
    pub fn latest_release(&self) -> Option<&Release> {
        self.releases
            .values()
            .filter(|r| r.status == ReleaseStatus::Released)
            .max_by(|a, b| a.version.cmp(&b.version))
    }

    /// Count releases by status
    pub fn count_by_status(&self, status: &ReleaseStatus) -> usize {
        self.releases.values().filter(|r| &r.status == status).count()
    }

    /// Remove a release
    pub fn remove_release(&mut self, id: &str) -> Result<Release> {
        self.releases
            .remove(id)
            .ok_or_else(|| DeployError::ReleaseNotFound(id.to_string()))
    }
}

impl Default for ReleaseManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_release_creation() {
        let release = Release::new(Version::new(1, 0, 0));
        assert_eq!(release.status, ReleaseStatus::Draft);
        assert!(release.released_at.is_none());
    }

    #[test]
    fn test_release_with_changelog() {
        let release = Release::new(Version::new(1, 0, 0))
            .with_changelog("Initial release");
        assert_eq!(release.changelog, Some("Initial release".to_string()));
    }

    #[test]
    fn test_release_with_metadata() {
        let release = Release::new(Version::new(1, 0, 0))
            .with_metadata("author", "team")
            .with_metadata("branch", "main");
        assert_eq!(release.metadata.get("author"), Some(&"team".to_string()));
    }

    #[test]
    fn test_release_add_asset() {
        let mut release = Release::new(Version::new(1, 0, 0));
        release.add_asset("binary-linux");
        release.add_asset("binary-windows");
        assert_eq!(release.assets.len(), 2);
    }

    #[test]
    fn test_release_stage() {
        let mut release = Release::new(Version::new(1, 0, 0));
        assert!(release.stage().is_ok());
        assert_eq!(release.status, ReleaseStatus::Staged);
    }

    #[test]
    fn test_release_stage_invalid() {
        let mut release = Release::new(Version::new(1, 0, 0));
        release.status = ReleaseStatus::Released;
        assert!(release.stage().is_err());
    }

    #[test]
    fn test_release_mark_released() {
        let mut release = Release::new(Version::new(1, 0, 0));
        release.stage().unwrap();
        assert!(release.mark_released().is_ok());
        assert_eq!(release.status, ReleaseStatus::Released);
        assert!(release.released_at.is_some());
    }

    #[test]
    fn test_release_mark_released_invalid() {
        let mut release = Release::new(Version::new(1, 0, 0));
        assert!(release.mark_released().is_err());
    }

    #[test]
    fn test_release_deprecate() {
        let mut release = Release::new(Version::new(1, 0, 0));
        release.stage().unwrap();
        release.mark_released().unwrap();
        assert!(release.deprecate().is_ok());
        assert_eq!(release.status, ReleaseStatus::Deprecated);
    }

    #[test]
    fn test_release_deprecate_invalid() {
        let mut release = Release::new(Version::new(1, 0, 0));
        assert!(release.deprecate().is_err());
    }

    #[test]
    fn test_release_yank() {
        let mut release = Release::new(Version::new(1, 0, 0));
        release.stage().unwrap();
        release.mark_released().unwrap();
        assert!(release.yank().is_ok());
        assert_eq!(release.status, ReleaseStatus::Yanked);
    }

    #[test]
    fn test_release_yank_invalid() {
        let mut release = Release::new(Version::new(1, 0, 0));
        assert!(release.yank().is_err());
    }

    #[test]
    fn test_release_serialization() {
        let release = Release::new(Version::new(1, 0, 0))
            .with_changelog("Test release");
        let json = serde_json::to_string(&release).unwrap();
        let deserialized: Release = serde_json::from_str(&json).unwrap();
        assert_eq!(release.version, deserialized.version);
    }

    #[test]
    fn test_release_manager_create() {
        let mut manager = ReleaseManager::new();
        let release = manager.create_release(Version::new(1, 0, 0)).unwrap();
        assert_eq!(release.status, ReleaseStatus::Draft);
    }

    #[test]
    fn test_release_manager_get() {
        let mut manager = ReleaseManager::new();
        let release = manager.create_release(Version::new(1, 0, 0)).unwrap();
        let id = release.id.clone();
        let found = manager.get_release(&id).unwrap();
        assert_eq!(found.version.major, 1);
    }

    #[test]
    fn test_release_manager_get_mut() {
        let mut manager = ReleaseManager::new();
        let release = manager.create_release(Version::new(1, 0, 0)).unwrap();
        let id = release.id.clone();
        let found = manager.get_release_mut(&id).unwrap();
        found.status = ReleaseStatus::Staged;
        let retrieved = manager.get_release(&id).unwrap();
        assert_eq!(retrieved.status, ReleaseStatus::Staged);
    }

    #[test]
    fn test_release_manager_find_by_version() {
        let mut manager = ReleaseManager::new();
        let v = Version::new(1, 0, 0);
        manager.create_release(v.clone()).unwrap();
        let found = manager.find_by_version(&v).unwrap();
        assert_eq!(found.version, v);
    }

    #[test]
    fn test_release_manager_list() {
        let mut manager = ReleaseManager::new();
        manager.create_release(Version::new(1, 0, 0)).unwrap();
        manager.create_release(Version::new(1, 1, 0)).unwrap();
        assert_eq!(manager.list_releases().len(), 2);
    }

    #[test]
    fn test_release_manager_list_released() {
        let mut manager = ReleaseManager::new();
        let r1 = manager.create_release(Version::new(1, 0, 0)).unwrap();
        let r2 = manager.create_release(Version::new(1, 1, 0)).unwrap();

        let id1 = r1.id.clone();
        let id2 = r2.id.clone();

        let rel1 = manager.get_release_mut(&id1).unwrap();
        rel1.stage().unwrap();
        rel1.mark_released().unwrap();

        let rel2 = manager.get_release_mut(&id2).unwrap();
        rel2.stage().unwrap();

        let released = manager.list_released();
        assert_eq!(released.len(), 1);
    }

    #[test]
    fn test_release_manager_latest() {
        let mut manager = ReleaseManager::new();
        let r1 = manager.create_release(Version::new(1, 0, 0)).unwrap();
        let r2 = manager.create_release(Version::new(2, 0, 0)).unwrap();

        let id1 = r1.id.clone();
        let id2 = r2.id.clone();

        manager.get_release_mut(&id1).unwrap().stage().unwrap();
        manager.get_release_mut(&id1).unwrap().mark_released().unwrap();
        manager.get_release_mut(&id2).unwrap().stage().unwrap();
        manager.get_release_mut(&id2).unwrap().mark_released().unwrap();

        let latest = manager.latest_release().unwrap();
        assert_eq!(latest.version.major, 2);
    }

    #[test]
    fn test_release_manager_count_by_status() {
        let mut manager = ReleaseManager::new();
        let r1 = manager.create_release(Version::new(1, 0, 0)).unwrap();
        let r2 = manager.create_release(Version::new(1, 1, 0)).unwrap();

        let id1 = r1.id.clone();

        manager.get_release_mut(&id1).unwrap().stage().unwrap();

        assert_eq!(manager.count_by_status(&ReleaseStatus::Draft), 1);
        assert_eq!(manager.count_by_status(&ReleaseStatus::Staged), 1);
    }

    #[test]
    fn test_release_manager_remove() {
        let mut manager = ReleaseManager::new();
        let release = manager.create_release(Version::new(1, 0, 0)).unwrap();
        let id = release.id.clone();
        let removed = manager.remove_release(&id).unwrap();
        assert_eq!(removed.version.major, 1);
        assert!(manager.get_release(&id).is_err());
    }

    #[test]
    fn test_release_status_display() {
        assert_eq!(ReleaseStatus::Draft.to_string(), "draft");
        assert_eq!(ReleaseStatus::Released.to_string(), "released");
        assert_eq!(ReleaseStatus::Yanked.to_string(), "yanked");
    }
}
