//! Versioning module for managing data format versions.
//!
//! Provides version tracking, compatibility checking, and migration support.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// A semantic version (major.minor.patch)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    /// Create a new version
    pub fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }

    /// Check if this version is compatible with another
    pub fn is_compatible_with(&self, other: Version) -> bool {
        // Same major version = compatible
        self.major == other.major
    }

    /// Check if this version is compatible for upgrade
    pub fn can_upgrade_to(&self, other: Version) -> bool {
        // Can upgrade if major version is same or other is newer
        self.major <= other.major
    }

    /// Get version as tuple
    pub fn as_tuple(&self) -> (u32, u32, u32) {
        (self.major, self.minor, self.patch)
    }

    /// Parse version from string like "1.2.3"
    pub fn parse(s: &str) -> Result<Self, VersionError> {
        let parts: Vec<&str> = s.split('.').collect();
        if parts.len() != 3 {
            return Err(VersionError::InvalidFormat(s.to_string()));
        }

        let major = parts[0]
            .parse::<u32>()
            .map_err(|_| VersionError::InvalidFormat(s.to_string()))?;
        let minor = parts[1]
            .parse::<u32>()
            .map_err(|_| VersionError::InvalidFormat(s.to_string()))?;
        let patch = parts[2]
            .parse::<u32>()
            .map_err(|_| VersionError::InvalidFormat(s.to_string()))?;

        Ok(Version::new(major, minor, patch))
    }

    /// Convert version to string
    pub fn to_string(&self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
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
                Ordering::Equal => self.patch.cmp(&other.patch),
                other => other,
            },
            other => other,
        }
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Version error type
#[derive(Debug, Clone, PartialEq)]
pub enum VersionError {
    InvalidFormat(String),
    Incompatible {
        required: Version,
        found: Version,
    },
    MigrationFailed(String),
    UnknownVersion(String),
}

impl std::fmt::Display for VersionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VersionError::InvalidFormat(s) => write!(f, "Invalid version format: {}", s),
            VersionError::Incompatible { required, found } => {
                write!(f, "Incompatible version: required {}, found {}", required, found)
            }
            VersionError::MigrationFailed(msg) => write!(f, "Migration failed: {}", msg),
            VersionError::UnknownVersion(v) => write!(f, "Unknown version: {}", v),
        }
    }
}

impl std::error::Error for VersionError {}

/// Version manager for tracking and validating versions
pub struct VersionManager {
    current_version: Version,
    supported_versions: Vec<Version>,
}

impl VersionManager {
    /// Create a new version manager with current version
    pub fn new(current_version: Version) -> Self {
        Self {
            current_version,
            supported_versions: vec![current_version],
        }
    }

    /// Add a supported version for backward compatibility
    pub fn add_supported_version(mut self, version: Version) -> Self {
        if !self.supported_versions.contains(&version) {
            self.supported_versions.push(version);
            self.supported_versions.sort();
        }
        self
    }

    /// Check if a version is supported
    pub fn is_supported(&self, version: Version) -> bool {
        self.supported_versions.iter().any(|v| *v == version)
    }

    /// Get the current version
    pub fn current(&self) -> Version {
        self.current_version
    }

    /// Get all supported versions
    pub fn supported(&self) -> &[Version] {
        &self.supported_versions
    }

    /// Check compatibility and return error if incompatible
    pub fn check_compatibility(&self, version: Version) -> Result<(), VersionError> {
        if self.is_supported(version) {
            Ok(())
        } else {
            Err(VersionError::Incompatible {
                required: self.current_version,
                found: version,
            })
        }
    }

    /// Find the minimum supported version
    pub fn minimum_supported(&self) -> Option<Version> {
        self.supported_versions.iter().copied().min()
    }

    /// Find the maximum supported version
    pub fn maximum_supported(&self) -> Option<Version> {
        self.supported_versions.iter().copied().max()
    }

    /// Get version migration path
    pub fn get_migration_path(&self, from: Version, to: Version) -> Result<Vec<Version>, VersionError> {
        if from == to {
            return Ok(vec![from]);
        }

        if from > to {
            return Err(VersionError::MigrationFailed(
                "Cannot migrate to older version".to_string(),
            ));
        }

        // Create a simple linear migration path
        let mut path = vec![from];
        let mut current = from;

        while current < to {
            // Find next supported version
            if let Some(next) = self.supported_versions.iter().find(|v| **v > current && **v <= to) {
                current = **next;
                path.push(current);
            } else {
                break;
            }
        }

        if path[path.len() - 1] == to {
            Ok(path)
        } else {
            Err(VersionError::MigrationFailed(
                format!("No migration path from {} to {}", from, to),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_creation() {
        let v = Version::new(1, 2, 3);
        assert_eq!(v.major, 1);
        assert_eq!(v.minor, 2);
        assert_eq!(v.patch, 3);
    }

    #[test]
    fn test_version_as_tuple() {
        let v = Version::new(1, 2, 3);
        assert_eq!(v.as_tuple(), (1, 2, 3));
    }

    #[test]
    fn test_version_parse() {
        let v = Version::parse("1.2.3").unwrap();
        assert_eq!(v, Version::new(1, 2, 3));
    }

    #[test]
    fn test_version_parse_invalid() {
        assert!(Version::parse("1.2").is_err());
        assert!(Version::parse("1.2.a").is_err());
        assert!(Version::parse("1.2.3.4").is_err());
    }

    #[test]
    fn test_version_to_string() {
        let v = Version::new(1, 2, 3);
        assert_eq!(v.to_string(), "1.2.3");
    }

    #[test]
    fn test_version_display() {
        let v = Version::new(2, 3, 4);
        assert_eq!(format!("{}", v), "2.3.4");
    }

    #[test]
    fn test_version_equality() {
        let v1 = Version::new(1, 2, 3);
        let v2 = Version::new(1, 2, 3);
        assert_eq!(v1, v2);
    }

    #[test]
    fn test_version_inequality() {
        let v1 = Version::new(1, 2, 3);
        let v2 = Version::new(1, 2, 4);
        assert_ne!(v1, v2);
    }

    #[test]
    fn test_version_comparison_major() {
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(2, 0, 0);
        assert!(v1 < v2);
        assert!(v2 > v1);
    }

    #[test]
    fn test_version_comparison_minor() {
        let v1 = Version::new(1, 2, 0);
        let v2 = Version::new(1, 3, 0);
        assert!(v1 < v2);
    }

    #[test]
    fn test_version_comparison_patch() {
        let v1 = Version::new(1, 2, 3);
        let v2 = Version::new(1, 2, 4);
        assert!(v1 < v2);
    }

    #[test]
    fn test_version_compatible_same_major() {
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 2, 3);
        assert!(v1.is_compatible_with(v2));
    }

    #[test]
    fn test_version_incompatible_different_major() {
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(2, 0, 0);
        assert!(!v1.is_compatible_with(v2));
    }

    #[test]
    fn test_version_can_upgrade() {
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(2, 0, 0);
        assert!(v1.can_upgrade_to(v2));
    }

    #[test]
    fn test_version_cannot_downgrade() {
        let v1 = Version::new(2, 0, 0);
        let v2 = Version::new(1, 0, 0);
        assert!(!v1.can_upgrade_to(v2));
    }

    #[test]
    fn test_version_error_invalid_format() {
        let err = VersionError::InvalidFormat("bad".to_string());
        assert_eq!(err.to_string(), "Invalid version format: bad");
    }

    #[test]
    fn test_version_error_incompatible() {
        let err = VersionError::Incompatible {
            required: Version::new(2, 0, 0),
            found: Version::new(1, 0, 0),
        };
        assert!(err.to_string().contains("Incompatible"));
    }

    #[test]
    fn test_version_error_migration_failed() {
        let err = VersionError::MigrationFailed("test".to_string());
        assert_eq!(err.to_string(), "Migration failed: test");
    }

    #[test]
    fn test_version_error_unknown() {
        let err = VersionError::UnknownVersion("3.0.0".to_string());
        assert_eq!(err.to_string(), "Unknown version: 3.0.0");
    }

    #[test]
    fn test_version_manager_creation() {
        let v = Version::new(1, 0, 0);
        let manager = VersionManager::new(v);
        assert_eq!(manager.current(), v);
    }

    #[test]
    fn test_version_manager_add_supported() {
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 1, 0);
        let manager = VersionManager::new(v1).add_supported_version(v2);
        assert!(manager.is_supported(v1));
        assert!(manager.is_supported(v2));
    }

    #[test]
    fn test_version_manager_is_supported() {
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 1, 0);
        let manager = VersionManager::new(v1).add_supported_version(v2);
        assert!(manager.is_supported(v1));
        assert!(manager.is_supported(v2));
        assert!(!manager.is_supported(Version::new(2, 0, 0)));
    }

    #[test]
    fn test_version_manager_check_compatibility_ok() {
        let v = Version::new(1, 0, 0);
        let manager = VersionManager::new(v);
        assert!(manager.check_compatibility(v).is_ok());
    }

    #[test]
    fn test_version_manager_check_compatibility_fail() {
        let v = Version::new(1, 0, 0);
        let manager = VersionManager::new(v);
        assert!(manager.check_compatibility(Version::new(2, 0, 0)).is_err());
    }

    #[test]
    fn test_version_manager_minimum() {
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 1, 0);
        let v3 = Version::new(1, 2, 0);
        let manager = VersionManager::new(v3)
            .add_supported_version(v1)
            .add_supported_version(v2);
        assert_eq!(manager.minimum_supported(), Some(v1));
    }

    #[test]
    fn test_version_manager_maximum() {
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 1, 0);
        let v3 = Version::new(1, 2, 0);
        let manager = VersionManager::new(v1)
            .add_supported_version(v2)
            .add_supported_version(v3);
        assert_eq!(manager.maximum_supported(), Some(v3));
    }

    #[test]
    fn test_version_manager_migration_same() {
        let v = Version::new(1, 0, 0);
        let manager = VersionManager::new(v);
        let path = manager.get_migration_path(v, v);
        assert!(path.is_ok());
        assert_eq!(path.unwrap(), vec![v]);
    }

    #[test]
    fn test_version_manager_migration_upgrade() {
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 1, 0);
        let manager = VersionManager::new(v2).add_supported_version(v1);
        let path = manager.get_migration_path(v1, v2);
        assert!(path.is_ok());
    }

    #[test]
    fn test_version_manager_migration_downgrade_fails() {
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 1, 0);
        let manager = VersionManager::new(v2).add_supported_version(v1);
        let path = manager.get_migration_path(v2, v1);
        assert!(path.is_err());
    }

    #[test]
    fn test_version_error_clone() {
        let err = VersionError::UnknownVersion("1.0.0".to_string());
        let err2 = err.clone();
        assert_eq!(err, err2);
    }

    #[test]
    fn test_version_copy() {
        let v = Version::new(1, 2, 3);
        let v2 = v;
        assert_eq!(v, v2);
    }

    #[test]
    fn test_version_manager_supported_versions() {
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 1, 0);
        let v3 = Version::new(1, 2, 0);
        let manager = VersionManager::new(v1)
            .add_supported_version(v2)
            .add_supported_version(v3);
        let supported = manager.supported();
        assert_eq!(supported.len(), 3);
    }

    #[test]
    fn test_version_zero() {
        let v = Version::new(0, 0, 0);
        assert_eq!(v.to_string(), "0.0.0");
    }

    #[test]
    fn test_version_large_numbers() {
        let v = Version::new(999, 999, 999);
        assert_eq!(v.to_string(), "999.999.999");
    }

    #[test]
    fn test_version_parse_zero() {
        let v = Version::parse("0.0.0").unwrap();
        assert_eq!(v, Version::new(0, 0, 0));
    }

    #[test]
    fn test_version_manager_duplicate_versions() {
        let v = Version::new(1, 0, 0);
        let manager = VersionManager::new(v)
            .add_supported_version(v)
            .add_supported_version(v);
        // Should only have one copy
        assert_eq!(manager.supported().len(), 1);
    }
}
