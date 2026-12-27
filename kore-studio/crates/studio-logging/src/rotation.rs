//! Log rotation policies and file management module
//!
//! Provides comprehensive log rotation and file management strategies.

use serde::{Deserialize, Serialize};
use chrono::{DateTime, Duration, Utc};

/// Enumeration of rotation policy types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RotationPolicyType {
    /// No rotation
    None,
    /// Rotate based on file size
    SizeBased,
    /// Rotate hourly
    Hourly,
    /// Rotate daily
    Daily,
    /// Rotate weekly
    Weekly,
    /// Rotate monthly
    Monthly,
}

impl RotationPolicyType {
    pub fn name(&self) -> &'static str {
        match self {
            RotationPolicyType::None => "none",
            RotationPolicyType::SizeBased => "size",
            RotationPolicyType::Hourly => "hourly",
            RotationPolicyType::Daily => "daily",
            RotationPolicyType::Weekly => "weekly",
            RotationPolicyType::Monthly => "monthly",
        }
    }

    pub fn from_string(s: &str) -> Option<RotationPolicyType> {
        match s.to_lowercase().as_str() {
            "none" => Some(RotationPolicyType::None),
            "size" | "sizebased" => Some(RotationPolicyType::SizeBased),
            "hourly" => Some(RotationPolicyType::Hourly),
            "daily" => Some(RotationPolicyType::Daily),
            "weekly" => Some(RotationPolicyType::Weekly),
            "monthly" => Some(RotationPolicyType::Monthly),
            _ => None,
        }
    }
}

impl Default for RotationPolicyType {
    fn default() -> Self {
        RotationPolicyType::Daily
    }
}

impl std::fmt::Display for RotationPolicyType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// Configuration for size-based rotation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SizeRotationConfig {
    pub max_size_bytes: u64,
    pub max_files: usize,
}

impl SizeRotationConfig {
    pub fn new(max_size_bytes: u64, max_files: usize) -> Self {
        SizeRotationConfig {
            max_size_bytes,
            max_files,
        }
    }

    pub fn should_rotate(&self, current_size: u64) -> bool {
        current_size > self.max_size_bytes
    }
}

impl Default for SizeRotationConfig {
    fn default() -> Self {
        SizeRotationConfig {
            max_size_bytes: 10 * 1024 * 1024, // 10 MB
            max_files: 10,
        }
    }
}

/// Configuration for time-based rotation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeRotationConfig {
    pub rotation_type: RotationPolicyType,
    pub max_files: usize,
    pub compress_old_files: bool,
}

impl TimeRotationConfig {
    pub fn new(rotation_type: RotationPolicyType, max_files: usize) -> Self {
        TimeRotationConfig {
            rotation_type,
            max_files,
            compress_old_files: false,
        }
    }

    pub fn with_compression(mut self, compress: bool) -> Self {
        self.compress_old_files = compress;
        self
    }

    pub fn should_rotate(&self, last_rotation: DateTime<Utc>) -> bool {
        let now = Utc::now();
        let duration = now.signed_duration_since(last_rotation);

        match self.rotation_type {
            RotationPolicyType::Hourly => duration > Duration::hours(1),
            RotationPolicyType::Daily => duration > Duration::days(1),
            RotationPolicyType::Weekly => duration > Duration::weeks(1),
            RotationPolicyType::Monthly => duration > Duration::days(30),
            _ => false,
        }
    }
}

impl Default for TimeRotationConfig {
    fn default() -> Self {
        TimeRotationConfig::new(RotationPolicyType::Daily, 7)
    }
}

/// Main rotation policy
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RotationPolicy {
    None,
    SizeBased(SizeRotationConfig),
    TimeBased(TimeRotationConfig),
}

impl RotationPolicy {
    pub fn new_size(max_size_bytes: u64, max_files: usize) -> Self {
        RotationPolicy::SizeBased(SizeRotationConfig::new(max_size_bytes, max_files))
    }

    pub fn new_time(rotation_type: RotationPolicyType, max_files: usize) -> Self {
        RotationPolicy::TimeBased(TimeRotationConfig::new(rotation_type, max_files))
    }

    pub fn get_type(&self) -> &'static str {
        match self {
            RotationPolicy::None => "none",
            RotationPolicy::SizeBased(_) => "size",
            RotationPolicy::TimeBased(_) => "time",
        }
    }
}

impl Default for RotationPolicy {
    fn default() -> Self {
        RotationPolicy::TimeBased(TimeRotationConfig::default())
    }
}

/// Log rotation manager
pub struct LogRotation {
    policy: RotationPolicy,
    current_size: u64,
    last_rotation: DateTime<Utc>,
    rotation_count: u64,
}

impl LogRotation {
    pub fn new(policy: RotationPolicy) -> Self {
        LogRotation {
            policy,
            current_size: 0,
            last_rotation: Utc::now(),
            rotation_count: 0,
        }
    }

    pub fn add_bytes(&mut self, bytes: u64) {
        self.current_size += bytes;
    }

    pub fn should_rotate(&self) -> bool {
        match &self.policy {
            RotationPolicy::None => false,
            RotationPolicy::SizeBased(config) => config.should_rotate(self.current_size),
            RotationPolicy::TimeBased(config) => config.should_rotate(self.last_rotation),
        }
    }

    pub fn perform_rotation(&mut self) {
        self.current_size = 0;
        self.last_rotation = Utc::now();
        self.rotation_count += 1;
    }

    pub fn get_rotation_count(&self) -> u64 {
        self.rotation_count
    }

    pub fn get_current_size(&self) -> u64 {
        self.current_size
    }

    pub fn get_last_rotation(&self) -> DateTime<Utc> {
        self.last_rotation
    }

    pub fn reset(&mut self) {
        self.current_size = 0;
        self.rotation_count = 0;
        self.last_rotation = Utc::now();
    }
}

impl Clone for LogRotation {
    fn clone(&self) -> Self {
        LogRotation {
            policy: self.policy.clone(),
            current_size: self.current_size,
            last_rotation: self.last_rotation,
            rotation_count: self.rotation_count,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rotation_policy_type_names() {
        assert_eq!(RotationPolicyType::None.name(), "none");
        assert_eq!(RotationPolicyType::SizeBased.name(), "size");
        assert_eq!(RotationPolicyType::Hourly.name(), "hourly");
        assert_eq!(RotationPolicyType::Daily.name(), "daily");
        assert_eq!(RotationPolicyType::Weekly.name(), "weekly");
        assert_eq!(RotationPolicyType::Monthly.name(), "monthly");
    }

    #[test]
    fn test_rotation_policy_type_from_string() {
        assert_eq!(
            RotationPolicyType::from_string("daily"),
            Some(RotationPolicyType::Daily)
        );
        assert_eq!(
            RotationPolicyType::from_string("HOURLY"),
            Some(RotationPolicyType::Hourly)
        );
        assert_eq!(RotationPolicyType::from_string("invalid"), None);
    }

    #[test]
    fn test_rotation_policy_type_display() {
        assert_eq!(RotationPolicyType::Daily.to_string(), "daily");
        assert_eq!(RotationPolicyType::Weekly.to_string(), "weekly");
    }

    #[test]
    fn test_rotation_policy_type_default() {
        assert_eq!(RotationPolicyType::default(), RotationPolicyType::Daily);
    }

    #[test]
    fn test_size_rotation_config_creation() {
        let config = SizeRotationConfig::new(5 * 1024 * 1024, 5);
        assert_eq!(config.max_size_bytes, 5 * 1024 * 1024);
        assert_eq!(config.max_files, 5);
    }

    #[test]
    fn test_size_rotation_config_default() {
        let config = SizeRotationConfig::default();
        assert_eq!(config.max_size_bytes, 10 * 1024 * 1024);
        assert_eq!(config.max_files, 10);
    }

    #[test]
    fn test_size_rotation_should_rotate() {
        let config = SizeRotationConfig::new(1000, 5);
        assert!(!config.should_rotate(999));
        assert!(config.should_rotate(1001));
        assert!(config.should_rotate(10000));
    }

    #[test]
    fn test_time_rotation_config_creation() {
        let config = TimeRotationConfig::new(RotationPolicyType::Daily, 7);
        assert_eq!(config.rotation_type, RotationPolicyType::Daily);
        assert_eq!(config.max_files, 7);
        assert!(!config.compress_old_files);
    }

    #[test]
    fn test_time_rotation_config_with_compression() {
        let config = TimeRotationConfig::new(RotationPolicyType::Daily, 7)
            .with_compression(true);
        assert!(config.compress_old_files);
    }

    #[test]
    fn test_time_rotation_config_default() {
        let config = TimeRotationConfig::default();
        assert_eq!(config.rotation_type, RotationPolicyType::Daily);
        assert_eq!(config.max_files, 7);
    }

    #[test]
    fn test_rotation_policy_none() {
        let policy = RotationPolicy::None;
        assert_eq!(policy.get_type(), "none");
    }

    #[test]
    fn test_rotation_policy_size() {
        let policy = RotationPolicy::new_size(5 * 1024 * 1024, 5);
        assert_eq!(policy.get_type(), "size");
    }

    #[test]
    fn test_rotation_policy_time() {
        let policy = RotationPolicy::new_time(RotationPolicyType::Daily, 7);
        assert_eq!(policy.get_type(), "time");
    }

    #[test]
    fn test_rotation_policy_default() {
        let policy = RotationPolicy::default();
        assert_eq!(policy.get_type(), "time");
    }

    #[test]
    fn test_log_rotation_creation() {
        let policy = RotationPolicy::default();
        let rotation = LogRotation::new(policy);
        assert_eq!(rotation.get_current_size(), 0);
        assert_eq!(rotation.get_rotation_count(), 0);
    }

    #[test]
    fn test_log_rotation_add_bytes() {
        let policy = RotationPolicy::default();
        let mut rotation = LogRotation::new(policy);

        rotation.add_bytes(100);
        assert_eq!(rotation.get_current_size(), 100);

        rotation.add_bytes(50);
        assert_eq!(rotation.get_current_size(), 150);
    }

    #[test]
    fn test_log_rotation_no_rotation() {
        let policy = RotationPolicy::None;
        let rotation = LogRotation::new(policy);

        assert!(!rotation.should_rotate());
    }

    #[test]
    fn test_log_rotation_perform_rotation() {
        let policy = RotationPolicy::None;
        let mut rotation = LogRotation::new(policy);

        rotation.add_bytes(1000);
        assert_eq!(rotation.get_current_size(), 1000);
        assert_eq!(rotation.get_rotation_count(), 0);

        rotation.perform_rotation();
        assert_eq!(rotation.get_current_size(), 0);
        assert_eq!(rotation.get_rotation_count(), 1);
    }

    #[test]
    fn test_log_rotation_multiple_rotations() {
        let policy = RotationPolicy::None;
        let mut rotation = LogRotation::new(policy);

        for i in 0..5 {
            rotation.add_bytes(100);
            rotation.perform_rotation();
            assert_eq!(rotation.get_rotation_count(), (i + 1) as u64);
        }
    }

    #[test]
    fn test_log_rotation_reset() {
        let policy = RotationPolicy::None;
        let mut rotation = LogRotation::new(policy);

        rotation.add_bytes(1000);
        rotation.perform_rotation();
        rotation.perform_rotation();

        assert_eq!(rotation.get_rotation_count(), 2);

        rotation.reset();
        assert_eq!(rotation.get_rotation_count(), 0);
        assert_eq!(rotation.get_current_size(), 0);
    }

    #[test]
    fn test_log_rotation_clone() {
        let policy = RotationPolicy::None;
        let mut rotation = LogRotation::new(policy);

        rotation.add_bytes(500);
        rotation.perform_rotation();

        let cloned = rotation.clone();
        assert_eq!(cloned.get_current_size(), rotation.get_current_size());
        assert_eq!(cloned.get_rotation_count(), rotation.get_rotation_count());
    }

    #[test]
    fn test_log_rotation_get_last_rotation() {
        let policy = RotationPolicy::None;
        let rotation = LogRotation::new(policy);

        let last = rotation.get_last_rotation();
        let now = Utc::now();

        // Should be very close to now
        assert!((now.signed_duration_since(last).num_seconds()) < 1);
    }

    #[test]
    fn test_size_based_rotation_check() {
        let policy = RotationPolicy::new_size(1000, 5);
        let mut rotation = LogRotation::new(policy);

        rotation.add_bytes(500);
        assert!(!rotation.should_rotate());

        rotation.add_bytes(600);
        assert!(rotation.should_rotate());
    }

    #[test]
    fn test_rotation_policy_clone() {
        let policy = RotationPolicy::new_size(5000, 5);
        let cloned = policy.clone();

        assert_eq!(policy.get_type(), cloned.get_type());
    }

    #[test]
    fn test_size_rotation_config_clone() {
        let config = SizeRotationConfig::new(1000, 5);
        let cloned = config.clone();

        assert_eq!(cloned.max_size_bytes, 1000);
        assert_eq!(cloned.max_files, 5);
    }

    #[test]
    fn test_time_rotation_config_clone() {
        let config = TimeRotationConfig::new(RotationPolicyType::Weekly, 10);
        let cloned = config.clone();

        assert_eq!(cloned.rotation_type, RotationPolicyType::Weekly);
        assert_eq!(cloned.max_files, 10);
    }

    #[test]
    fn test_rotation_policy_all_types() {
        let policies = vec![
            RotationPolicy::None,
            RotationPolicy::new_size(1000, 5),
            RotationPolicy::new_time(RotationPolicyType::Daily, 7),
        ];

        assert_eq!(policies[0].get_type(), "none");
        assert_eq!(policies[1].get_type(), "size");
        assert_eq!(policies[2].get_type(), "time");
    }

    #[test]
    fn test_log_rotation_size_based_sequence() {
        let policy = RotationPolicy::new_size(100, 3);
        let mut rotation = LogRotation::new(policy);

        for _ in 0..5 {
            rotation.add_bytes(60);
            if rotation.should_rotate() {
                rotation.perform_rotation();
            }
        }

        assert!(rotation.get_rotation_count() > 0);
    }

    #[test]
    fn test_time_rotation_config_different_types() {
        let configs = vec![
            TimeRotationConfig::new(RotationPolicyType::Hourly, 24),
            TimeRotationConfig::new(RotationPolicyType::Daily, 7),
            TimeRotationConfig::new(RotationPolicyType::Weekly, 4),
            TimeRotationConfig::new(RotationPolicyType::Monthly, 12),
        ];

        for config in configs {
            assert!(config.max_files > 0);
        }
    }
}
