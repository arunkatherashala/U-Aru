//! Version management for deployments

use crate::error::{DeployError, Result};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::str::FromStr;

/// Represents a semantic version (major.minor.patch[-prerelease][+build])
#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub prerelease: Option<String>,
    pub build: Option<String>,
}

impl Version {
    /// Create a new version
    pub fn new(major: u32, minor: u32, patch: u32) -> Self {
        Version {
            major,
            minor,
            patch,
            prerelease: None,
            build: None,
        }
    }

    /// Set prerelease identifier
    pub fn with_prerelease(mut self, prerelease: impl Into<String>) -> Self {
        self.prerelease = Some(prerelease.into());
        self
    }

    /// Set build metadata
    pub fn with_build(mut self, build: impl Into<String>) -> Self {
        self.build = Some(build.into());
        self
    }

    /// Check if this is a prerelease version
    pub fn is_prerelease(&self) -> bool {
        self.prerelease.is_some()
    }

    /// Bump major version
    pub fn bump_major(&self) -> Version {
        Version::new(self.major + 1, 0, 0)
    }

    /// Bump minor version
    pub fn bump_minor(&self) -> Version {
        Version::new(self.major, self.minor + 1, 0)
    }

    /// Bump patch version
    pub fn bump_patch(&self) -> Version {
        Version::new(self.major, self.minor, self.patch + 1)
    }
}

impl FromStr for Version {
    type Err = DeployError;

    fn from_str(s: &str) -> Result<Self> {
        // Parse semantic version format: major.minor.patch[-prerelease][+build]
        let (main, build) = s.split_once('+').unwrap_or((s, ""));
        let (version_part, prerelease) = main.split_once('-').unwrap_or((main, ""));

        let parts: Vec<&str> = version_part.split('.').collect();
        if parts.len() != 3 {
            return Err(DeployError::InvalidVersion(s.to_string()));
        }

        let major = parts[0]
            .parse()
            .map_err(|_| DeployError::InvalidVersion(s.to_string()))?;
        let minor = parts[1]
            .parse()
            .map_err(|_| DeployError::InvalidVersion(s.to_string()))?;
        let patch = parts[2]
            .parse()
            .map_err(|_| DeployError::InvalidVersion(s.to_string()))?;

        let prerelease = if prerelease.is_empty() {
            None
        } else {
            Some(prerelease.to_string())
        };

        let build = if build.is_empty() { None } else { Some(build.to_string()) };

        Ok(Version {
            major,
            minor,
            patch,
            prerelease,
            build,
        })
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(prerelease) = &self.prerelease {
            write!(f, "-{}", prerelease)?;
        }
        if let Some(build) = &self.build {
            write!(f, "+{}", build)?;
        }
        Ok(())
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        match self.major.cmp(&other.major) {
            Ordering::Equal => match self.minor.cmp(&other.minor) {
                Ordering::Equal => match self.patch.cmp(&other.patch) {
                    Ordering::Equal => {
                        // Prerelease versions have lower precedence
                        match (&self.prerelease, &other.prerelease) {
                            (None, Some(_)) => Ordering::Greater,
                            (Some(_), None) => Ordering::Less,
                            (Some(a), Some(b)) => a.cmp(b),
                            (None, None) => Ordering::Equal,
                        }
                    }
                    other => other,
                },
                other => other,
            },
            other => other,
        }
    }
}

/// Manages version history and operations
pub struct VersionManager {
    versions: Vec<Version>,
}

impl VersionManager {
    /// Create a new version manager
    pub fn new() -> Self {
        VersionManager {
            versions: Vec::new(),
        }
    }

    /// Add a version
    pub fn add_version(&mut self, version: Version) -> Result<()> {
        if self.versions.contains(&version) {
            return Err(DeployError::InvalidVersion(format!(
                "Version {} already exists",
                version
            )));
        }
        self.versions.push(version);
        self.versions.sort();
        Ok(())
    }

    /// Get the latest version
    pub fn latest(&self) -> Option<&Version> {
        self.versions.last()
    }

    /// Get a specific version
    pub fn get(&self, version: &Version) -> Result<&Version> {
        self.versions
            .iter()
            .find(|v| *v == version)
            .ok_or_else(|| DeployError::VersionNotFound(version.to_string()))
    }

    /// Check if version exists
    pub fn exists(&self, version: &Version) -> bool {
        self.versions.contains(version)
    }

    /// Get all versions
    pub fn all(&self) -> Vec<&Version> {
        self.versions.iter().collect()
    }

    /// Check if a version is compatible with another
    pub fn is_compatible(&self, from: &Version, to: &Version) -> Result<bool> {
        self.get(from)?;
        self.get(to)?;
        Ok(from.major == to.major)
    }

    /// Get versions between two versions
    pub fn get_versions_between(&self, from: &Version, to: &Version) -> Result<Vec<&Version>> {
        self.get(from)?;
        self.get(to)?;

        let result = self
            .versions
            .iter()
            .filter(|v| v > &from && v <= to)
            .collect();
        Ok(result)
    }
}

impl Default for VersionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_creation() {
        let version = Version::new(1, 2, 3);
        assert_eq!(version.major, 1);
        assert_eq!(version.minor, 2);
        assert_eq!(version.patch, 3);
        assert!(!version.is_prerelease());
    }

    #[test]
    fn test_version_prerelease() {
        let version = Version::new(1, 0, 0).with_prerelease("alpha.1");
        assert!(version.is_prerelease());
    }

    #[test]
    fn test_version_build() {
        let version = Version::new(1, 0, 0).with_build("build.123");
        assert_eq!(version.build, Some("build.123".to_string()));
    }

    #[test]
    fn test_version_parsing() {
        let v = "1.2.3".parse::<Version>().unwrap();
        assert_eq!(v.major, 1);
        assert_eq!(v.minor, 2);
        assert_eq!(v.patch, 3);
    }

    #[test]
    fn test_version_parsing_with_prerelease() {
        let v = "1.2.3-alpha.1".parse::<Version>().unwrap();
        assert_eq!(v.prerelease, Some("alpha.1".to_string()));
    }

    #[test]
    fn test_version_parsing_with_build() {
        let v = "1.2.3+build.123".parse::<Version>().unwrap();
        assert_eq!(v.build, Some("build.123".to_string()));
    }

    #[test]
    fn test_version_parsing_full() {
        let v = "1.2.3-rc.1+build.456".parse::<Version>().unwrap();
        assert_eq!(v.prerelease, Some("rc.1".to_string()));
        assert_eq!(v.build, Some("build.456".to_string()));
    }

    #[test]
    fn test_version_parsing_invalid() {
        assert!("1.2".parse::<Version>().is_err());
        assert!("a.b.c".parse::<Version>().is_err());
    }

    #[test]
    fn test_version_display() {
        let v = Version::new(1, 2, 3);
        assert_eq!(v.to_string(), "1.2.3");

        let v = v.with_prerelease("alpha");
        assert_eq!(v.to_string(), "1.2.3-alpha");

        let v = v.with_build("build.1");
        assert_eq!(v.to_string(), "1.2.3-alpha+build.1");
    }

    #[test]
    fn test_version_ordering() {
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 1, 0);
        let v3 = Version::new(2, 0, 0);

        assert!(v1 < v2);
        assert!(v2 < v3);
    }

    #[test]
    fn test_version_prerelease_ordering() {
        let v1 = Version::new(1, 0, 0).with_prerelease("alpha");
        let v2 = Version::new(1, 0, 0);

        assert!(v1 < v2);
    }

    #[test]
    fn test_version_bump_major() {
        let v = Version::new(1, 2, 3);
        let bumped = v.bump_major();
        assert_eq!(bumped.major, 2);
        assert_eq!(bumped.minor, 0);
        assert_eq!(bumped.patch, 0);
    }

    #[test]
    fn test_version_bump_minor() {
        let v = Version::new(1, 2, 3);
        let bumped = v.bump_minor();
        assert_eq!(bumped.major, 1);
        assert_eq!(bumped.minor, 3);
        assert_eq!(bumped.patch, 0);
    }

    #[test]
    fn test_version_bump_patch() {
        let v = Version::new(1, 2, 3);
        let bumped = v.bump_patch();
        assert_eq!(bumped.major, 1);
        assert_eq!(bumped.minor, 2);
        assert_eq!(bumped.patch, 4);
    }

    #[test]
    fn test_version_manager_add() {
        let mut manager = VersionManager::new();
        let v1 = Version::new(1, 0, 0);
        manager.add_version(v1.clone()).unwrap();
        assert!(manager.exists(&v1));
    }

    #[test]
    fn test_version_manager_duplicate() {
        let mut manager = VersionManager::new();
        let v1 = Version::new(1, 0, 0);
        manager.add_version(v1.clone()).unwrap();
        assert!(manager.add_version(v1).is_err());
    }

    #[test]
    fn test_version_manager_latest() {
        let mut manager = VersionManager::new();
        manager.add_version(Version::new(1, 0, 0)).unwrap();
        manager.add_version(Version::new(2, 0, 0)).unwrap();
        let latest = manager.latest().unwrap();
        assert_eq!(latest.major, 2);
    }

    #[test]
    fn test_version_manager_get() {
        let mut manager = VersionManager::new();
        let v = Version::new(1, 2, 3);
        manager.add_version(v.clone()).unwrap();
        let found = manager.get(&v).unwrap();
        assert_eq!(found, &v);
    }

    #[test]
    fn test_version_manager_get_not_found() {
        let manager = VersionManager::new();
        let v = Version::new(1, 0, 0);
        assert!(manager.get(&v).is_err());
    }

    #[test]
    fn test_version_manager_all() {
        let mut manager = VersionManager::new();
        manager.add_version(Version::new(1, 0, 0)).unwrap();
        manager.add_version(Version::new(2, 0, 0)).unwrap();
        let all = manager.all();
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn test_version_manager_compatibility() {
        let mut manager = VersionManager::new();
        manager.add_version(Version::new(1, 0, 0)).unwrap();
        manager.add_version(Version::new(1, 2, 0)).unwrap();
        manager.add_version(Version::new(2, 0, 0)).unwrap();

        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 2, 0);
        let v3 = Version::new(2, 0, 0);

        assert!(manager.is_compatible(&v1, &v2).unwrap());
        assert!(!manager.is_compatible(&v1, &v3).unwrap());
    }

    #[test]
    fn test_version_manager_versions_between() {
        let mut manager = VersionManager::new();
        manager.add_version(Version::new(1, 0, 0)).unwrap();
        manager.add_version(Version::new(1, 1, 0)).unwrap();
        manager.add_version(Version::new(1, 2, 0)).unwrap();
        manager.add_version(Version::new(2, 0, 0)).unwrap();

        let from = Version::new(1, 0, 0);
        let to = Version::new(1, 2, 0);

        let between = manager.get_versions_between(&from, &to).unwrap();
        assert_eq!(between.len(), 2);
    }

    #[test]
    fn test_version_serialization() {
        let v = Version::new(1, 2, 3).with_prerelease("alpha");
        let json = serde_json::to_string(&v).unwrap();
        let deserialized: Version = serde_json::from_str(&json).unwrap();
        assert_eq!(v, deserialized);
    }
}
