//! Log rotation policies for file management
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Duration, Utc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RotationPolicyType {
    None,
    SizeBased,
    Hourly,
    Daily,
    Weekly,
    Monthly,
}

impl RotationPolicyType {
    pub fn name(&self) -> &'static str {
        match self { RotationPolicyType::None => "none", RotationPolicyType::SizeBased => "size",
            RotationPolicyType::Hourly => "hourly", RotationPolicyType::Daily => "daily",
            RotationPolicyType::Weekly => "weekly", RotationPolicyType::Monthly => "monthly",
        }
    }

    pub fn from_string(s: &str) -> Option<RotationPolicyType> {
        match s.to_lowercase().as_str() {
            "none" => Some(RotationPolicyType::None), "size" | "sizebased" => Some(RotationPolicyType::SizeBased),
            "hourly" => Some(RotationPolicyType::Hourly), "daily" => Some(RotationPolicyType::Daily),
            "weekly" => Some(RotationPolicyType::Weekly), "monthly" => Some(RotationPolicyType::Monthly), _ => None,
        }
    }
}

impl Default for RotationPolicyType {
    fn default() -> Self { RotationPolicyType::Daily }
}

impl std::fmt::Display for RotationPolicyType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SizeRotationConfig {
    pub max_size_bytes: u64,
    pub max_files: usize,
}

impl SizeRotationConfig {
    pub fn new(max_size_bytes: u64, max_files: usize) -> Self {
        SizeRotationConfig { max_size_bytes, max_files }
    }
    pub fn should_rotate(&self, current_size: u64) -> bool { current_size > self.max_size_bytes }
}

impl Default for SizeRotationConfig {
    fn default() -> Self { SizeRotationConfig { max_size_bytes: 10 * 1024 * 1024, max_files: 10 } }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeRotationConfig {
    pub rotation_type: RotationPolicyType,
    pub max_files: usize,
    pub compress_old_files: bool,
}

impl TimeRotationConfig {
    pub fn new(rotation_type: RotationPolicyType, max_files: usize) -> Self {
        TimeRotationConfig { rotation_type, max_files, compress_old_files: false }
    }
    pub fn with_compression(mut self, compress: bool) -> Self { self.compress_old_files = compress; self }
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
    fn default() -> Self { TimeRotationConfig::new(RotationPolicyType::Daily, 7) }
}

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
        match self { RotationPolicy::None => "none", RotationPolicy::SizeBased(_) => "size", RotationPolicy::TimeBased(_) => "time" }
    }
}

impl Default for RotationPolicy {
    fn default() -> Self { RotationPolicy::TimeBased(TimeRotationConfig::default()) }
}

pub struct LogRotation {
    policy: RotationPolicy,
    current_size: u64,
    last_rotation: DateTime<Utc>,
    rotation_count: u64,
}

impl LogRotation {
    pub fn new(policy: RotationPolicy) -> Self {
        LogRotation { policy, current_size: 0, last_rotation: Utc::now(), rotation_count: 0 }
    }
    pub fn add_bytes(&mut self, bytes: u64) { self.current_size += bytes; }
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
    pub fn get_rotation_count(&self) -> u64 { self.rotation_count }
    pub fn get_current_size(&self) -> u64 { self.current_size }
    pub fn get_last_rotation(&self) -> DateTime<Utc> { self.last_rotation }
    pub fn reset(&mut self) { self.current_size = 0; self.rotation_count = 0; self.last_rotation = Utc::now(); }
}

impl Clone for LogRotation {
    fn clone(&self) -> Self {
        LogRotation { policy: self.policy.clone(), current_size: self.current_size, last_rotation: self.last_rotation, rotation_count: self.rotation_count }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn test_rotation_policy_type_names() { assert_eq!(RotationPolicyType::None.name(), "none"); }
    #[test] fn test_rotation_policy_type_from_string() { assert_eq!(RotationPolicyType::from_string("daily"), Some(RotationPolicyType::Daily)); }
    #[test] fn test_rotation_policy_type_display() { assert_eq!(RotationPolicyType::Daily.to_string(), "daily"); }
    #[test] fn test_rotation_policy_type_default() { assert_eq!(RotationPolicyType::default(), RotationPolicyType::Daily); }
    #[test] fn test_size_rotation_config_creation() { let c = SizeRotationConfig::new(5*1024*1024, 5); assert_eq!(c.max_size_bytes, 5*1024*1024); }
    #[test] fn test_size_rotation_config_default() { let c = SizeRotationConfig::default(); assert_eq!(c.max_size_bytes, 10*1024*1024); }
    #[test] fn test_size_rotation_should_rotate() { let c = SizeRotationConfig::new(1000, 5); assert!(!c.should_rotate(999)); assert!(c.should_rotate(1001)); }
    #[test] fn test_time_rotation_config_creation() { let c = TimeRotationConfig::new(RotationPolicyType::Daily, 7); assert_eq!(c.rotation_type, RotationPolicyType::Daily); }
    #[test] fn test_time_rotation_config_with_compression() { let c = TimeRotationConfig::new(RotationPolicyType::Daily, 7).with_compression(true); assert!(c.compress_old_files); }
    #[test] fn test_time_rotation_config_default() { let c = TimeRotationConfig::default(); assert_eq!(c.rotation_type, RotationPolicyType::Daily); }
    #[test] fn test_rotation_policy_none() { let p = RotationPolicy::None; assert_eq!(p.get_type(), "none"); }
    #[test] fn test_rotation_policy_size() { let p = RotationPolicy::new_size(5*1024*1024, 5); assert_eq!(p.get_type(), "size"); }
    #[test] fn test_rotation_policy_time() { let p = RotationPolicy::new_time(RotationPolicyType::Daily, 7); assert_eq!(p.get_type(), "time"); }
    #[test] fn test_rotation_policy_default() { let p = RotationPolicy::default(); assert_eq!(p.get_type(), "time"); }
    #[test] fn test_log_rotation_creation() { let r = LogRotation::new(RotationPolicy::default()); assert_eq!(r.get_current_size(), 0); }
    #[test] fn test_log_rotation_add_bytes() { let mut r = LogRotation::new(RotationPolicy::default()); r.add_bytes(100); assert_eq!(r.get_current_size(), 100); }
    #[test] fn test_log_rotation_no_rotation() { let r = LogRotation::new(RotationPolicy::None); assert!(!r.should_rotate()); }
    #[test] fn test_log_rotation_perform_rotation() { let mut r = LogRotation::new(RotationPolicy::None); r.add_bytes(1000); r.perform_rotation(); assert_eq!(r.get_current_size(), 0); assert_eq!(r.get_rotation_count(), 1); }
    #[test] fn test_log_rotation_multiple_rotations() { let mut r = LogRotation::new(RotationPolicy::None); for i in 0..5 { r.add_bytes(100); r.perform_rotation(); assert_eq!(r.get_rotation_count(), (i+1) as u64); } }
    #[test] fn test_log_rotation_reset() { let mut r = LogRotation::new(RotationPolicy::None); r.add_bytes(1000); r.perform_rotation(); r.perform_rotation(); r.reset(); assert_eq!(r.get_rotation_count(), 0); }
    #[test] fn test_log_rotation_clone() { let mut r = LogRotation::new(RotationPolicy::None); r.add_bytes(500); r.perform_rotation(); let c = r.clone(); assert_eq!(c.get_rotation_count(), r.get_rotation_count()); }
    #[test] fn test_log_rotation_get_last_rotation() { let r = LogRotation::new(RotationPolicy::None); let _l = r.get_last_rotation(); assert_eq!(r.get_rotation_count(), 0); }
    #[test] fn test_size_based_rotation_check() { let p = RotationPolicy::new_size(1000, 5); let mut r = LogRotation::new(p); r.add_bytes(500); assert!(!r.should_rotate()); r.add_bytes(600); assert!(r.should_rotate()); }
    #[test] fn test_rotation_policy_clone() { let p = RotationPolicy::new_size(5000, 5); let _c = p.clone(); }
    #[test] fn test_rotation_policy_all_types() { let _policies = vec![RotationPolicy::None, RotationPolicy::new_size(1000, 5)]; }
}
