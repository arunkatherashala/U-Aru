//! Audit logging module for security events tracking

use crate::error::{Result, SecurityError};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Type of security event
#[derive(Clone, Debug, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub enum EventType {
    Login,
    Logout,
    PasswordChange,
    PermissionGrant,
    PermissionRevoke,
    DataAccess,
    DataModification,
    DataDeletion,
    RoleAssignment,
    RoleRevocation,
    UnauthorizedAttempt,
    Custom(String),
}

impl EventType {
    pub fn as_str(&self) -> &str {
        match self {
            EventType::Login => "login",
            EventType::Logout => "logout",
            EventType::PasswordChange => "password_change",
            EventType::PermissionGrant => "permission_grant",
            EventType::PermissionRevoke => "permission_revoke",
            EventType::DataAccess => "data_access",
            EventType::DataModification => "data_modification",
            EventType::DataDeletion => "data_deletion",
            EventType::RoleAssignment => "role_assignment",
            EventType::RoleRevocation => "role_revocation",
            EventType::UnauthorizedAttempt => "unauthorized_attempt",
            EventType::Custom(s) => s,
        }
    }
}

/// Severity level of audit event
#[derive(Clone, Debug, Copy, Hash, Eq, PartialEq, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Severity {
    Info = 0,
    Warning = 1,
    Critical = 2,
}

impl Severity {
    pub fn as_str(&self) -> &str {
        match self {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Critical => "critical",
        }
    }
}

/// Audit event record
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditEvent {
    pub event_id: String,
    pub timestamp: i64,
    pub user_id: String,
    pub event_type: EventType,
    pub severity: Severity,
    pub resource: String,
    pub description: String,
    pub ip_address: Option<String>,
    pub metadata: Option<String>,
}

impl AuditEvent {
    pub fn new(
        user_id: String,
        event_type: EventType,
        severity: Severity,
        resource: String,
        description: String,
    ) -> Self {
        let event_id = format!(
            "{:x}",
            Utc::now().timestamp() as u64 * 1000 + rand::random::<u32>() as u64 % 1000
        );

        Self {
            event_id,
            timestamp: Utc::now().timestamp(),
            user_id,
            event_type,
            severity,
            resource,
            description,
            ip_address: None,
            metadata: None,
        }
    }

    pub fn with_ip_address(mut self, ip: String) -> Self {
        self.ip_address = Some(ip);
        self
    }

    pub fn with_metadata(mut self, metadata: String) -> Self {
        self.metadata = Some(metadata);
        self
    }
}

/// Audit logger for recording security events
pub struct AuditLogger {
    events: VecDeque<AuditEvent>,
    max_events: usize,
}

impl AuditLogger {
    pub fn new(max_events: usize) -> Self {
        Self {
            events: VecDeque::new(),
            max_events,
        }
    }

    /// Log an audit event
    pub fn log(&mut self, event: AuditEvent) -> Result<()> {
        if self.events.len() >= self.max_events {
            self.events.pop_front();
        }
        self.events.push_back(event);
        Ok(())
    }

    /// Get event by ID
    pub fn get_event(&self, event_id: &str) -> Result<AuditEvent> {
        self.events
            .iter()
            .find(|e| e.event_id == event_id)
            .cloned()
            .ok_or(SecurityError::AuditError("Event not found".to_string()))
    }

    /// Get all events for a user
    pub fn get_user_events(&self, user_id: &str) -> Vec<AuditEvent> {
        self.events
            .iter()
            .filter(|e| e.user_id == user_id)
            .cloned()
            .collect()
    }

    /// Get events by type
    pub fn get_events_by_type(&self, event_type: &EventType) -> Vec<AuditEvent> {
        self.events
            .iter()
            .filter(|e| std::mem::discriminant(&e.event_type) == std::mem::discriminant(event_type))
            .cloned()
            .collect()
    }

    /// Get critical events
    pub fn get_critical_events(&self) -> Vec<AuditEvent> {
        self.events
            .iter()
            .filter(|e| e.severity == Severity::Critical)
            .cloned()
            .collect()
    }

    /// Get events within time range (unix timestamps)
    pub fn get_events_in_range(&self, start: i64, end: i64) -> Vec<AuditEvent> {
        self.events
            .iter()
            .filter(|e| e.timestamp >= start && e.timestamp <= end)
            .cloned()
            .collect()
    }

    /// Get event count
    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    /// Clear old events (older than seconds_ago)
    pub fn clear_old_events(&mut self, seconds_ago: i64) -> usize {
        let cutoff = Utc::now().timestamp() - seconds_ago;
        let initial_count = self.events.len();

        self.events.retain(|e| e.timestamp >= cutoff);

        initial_count - self.events.len()
    }

    /// Get all events
    pub fn get_all_events(&self) -> Vec<AuditEvent> {
        self.events.iter().cloned().collect()
    }

    /// Search events by description
    pub fn search_events(&self, query: &str) -> Vec<AuditEvent> {
        self.events
            .iter()
            .filter(|e| e.description.contains(query) || e.resource.contains(query))
            .cloned()
            .collect()
    }

    /// Get event statistics
    pub fn get_statistics(&self) -> AuditStatistics {
        let mut stats = AuditStatistics::default();
        stats.total_events = self.events.len();

        for event in &self.events {
            stats.events_by_severity
                .entry(event.severity)
                .and_modify(|c| *c += 1)
                .or_insert(1);

            stats
                .events_by_type
                .entry(event.event_type.as_str().to_string())
                .and_modify(|c| *c += 1)
                .or_insert(1);

            stats
                .events_by_user
                .entry(event.user_id.clone())
                .and_modify(|c| *c += 1)
                .or_insert(1);
        }

        stats
    }
}

impl Default for AuditLogger {
    fn default() -> Self {
        Self::new(10000)
    }
}

/// Statistics about audit events
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AuditStatistics {
    pub total_events: usize,
    pub events_by_severity: std::collections::HashMap<Severity, usize>,
    pub events_by_type: std::collections::HashMap<String, usize>,
    pub events_by_user: std::collections::HashMap<String, usize>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_event() -> AuditEvent {
        AuditEvent::new(
            "user1".to_string(),
            EventType::Login,
            Severity::Info,
            "login_resource".to_string(),
            "User logged in".to_string(),
        )
    }

    #[test]
    fn test_event_type_as_str() {
        assert_eq!(EventType::Login.as_str(), "login");
        assert_eq!(EventType::Logout.as_str(), "logout");
        assert_eq!(EventType::PasswordChange.as_str(), "password_change");
    }

    #[test]
    fn test_severity_as_str() {
        assert_eq!(Severity::Info.as_str(), "info");
        assert_eq!(Severity::Warning.as_str(), "warning");
        assert_eq!(Severity::Critical.as_str(), "critical");
    }

    #[test]
    fn test_severity_ordering() {
        assert!(Severity::Info < Severity::Warning);
        assert!(Severity::Warning < Severity::Critical);
    }

    #[test]
    fn test_audit_event_creation() {
        let event = create_test_event();
        assert_eq!(event.user_id, "user1");
        assert!(!event.event_id.is_empty());
    }

    #[test]
    fn test_audit_event_with_ip() {
        let event = create_test_event().with_ip_address("192.168.1.1".to_string());
        assert_eq!(event.ip_address, Some("192.168.1.1".to_string()));
    }

    #[test]
    fn test_audit_event_with_metadata() {
        let event = create_test_event().with_metadata("key=value".to_string());
        assert_eq!(event.metadata, Some("key=value".to_string()));
    }

    #[test]
    fn test_audit_logger_creation() {
        let logger = AuditLogger::new(1000);
        assert_eq!(logger.event_count(), 0);
    }

    #[test]
    fn test_audit_logger_log_event() {
        let mut logger = AuditLogger::new(1000);
        let event = create_test_event();
        assert!(logger.log(event).is_ok());
        assert_eq!(logger.event_count(), 1);
    }

    #[test]
    fn test_audit_logger_max_events() {
        let mut logger = AuditLogger::new(2);
        let event1 = AuditEvent::new(
            "user1".to_string(),
            EventType::Login,
            Severity::Info,
            "res1".to_string(),
            "Event 1".to_string(),
        );
        let event2 = AuditEvent::new(
            "user1".to_string(),
            EventType::Logout,
            Severity::Info,
            "res2".to_string(),
            "Event 2".to_string(),
        );
        let event3 = AuditEvent::new(
            "user1".to_string(),
            EventType::Login,
            Severity::Info,
            "res3".to_string(),
            "Event 3".to_string(),
        );

        logger.log(event1).unwrap();
        logger.log(event2).unwrap();
        logger.log(event3).unwrap();

        assert_eq!(logger.event_count(), 2);
    }

    #[test]
    fn test_audit_logger_get_event() {
        let mut logger = AuditLogger::new(1000);
        let event = create_test_event();
        let event_id = event.event_id.clone();
        logger.log(event).unwrap();

        let retrieved = logger.get_event(&event_id).unwrap();
        assert_eq!(retrieved.event_id, event_id);
    }

    #[test]
    fn test_audit_logger_get_nonexistent_event() {
        let logger = AuditLogger::new(1000);
        assert!(logger.get_event("nonexistent").is_err());
    }

    #[test]
    fn test_audit_logger_get_user_events() {
        let mut logger = AuditLogger::new(1000);
        let event1 = AuditEvent::new(
            "user1".to_string(),
            EventType::Login,
            Severity::Info,
            "res".to_string(),
            "Event 1".to_string(),
        );
        let event2 = AuditEvent::new(
            "user2".to_string(),
            EventType::Login,
            Severity::Info,
            "res".to_string(),
            "Event 2".to_string(),
        );

        logger.log(event1).unwrap();
        logger.log(event2).unwrap();

        let user1_events = logger.get_user_events("user1");
        assert_eq!(user1_events.len(), 1);
    }

    #[test]
    fn test_audit_logger_get_critical_events() {
        let mut logger = AuditLogger::new(1000);
        let event1 = AuditEvent::new(
            "user1".to_string(),
            EventType::UnauthorizedAttempt,
            Severity::Critical,
            "res".to_string(),
            "Critical event".to_string(),
        );
        let event2 = AuditEvent::new(
            "user1".to_string(),
            EventType::Login,
            Severity::Info,
            "res".to_string(),
            "Info event".to_string(),
        );

        logger.log(event1).unwrap();
        logger.log(event2).unwrap();

        let critical = logger.get_critical_events();
        assert_eq!(critical.len(), 1);
    }

    #[test]
    fn test_audit_logger_get_events_in_range() {
        let mut logger = AuditLogger::new(1000);
        let now = Utc::now().timestamp();

        let event = AuditEvent::new(
            "user1".to_string(),
            EventType::Login,
            Severity::Info,
            "res".to_string(),
            "Event".to_string(),
        );
        logger.log(event).unwrap();

        let events = logger.get_events_in_range(now - 100, now + 100);
        assert_eq!(events.len(), 1);

        let events = logger.get_events_in_range(now + 1000, now + 2000);
        assert_eq!(events.len(), 0);
    }

    #[test]
    fn test_audit_logger_clear_old_events() {
        let mut logger = AuditLogger::new(1000);
        let event = create_test_event();
        logger.log(event).unwrap();

        let cleared = logger.clear_old_events(0);
        assert_eq!(cleared, 1);
        assert_eq!(logger.event_count(), 0);
    }

    #[test]
    fn test_audit_logger_search_events() {
        let mut logger = AuditLogger::new(1000);
        let event1 = AuditEvent::new(
            "user1".to_string(),
            EventType::Login,
            Severity::Info,
            "authentication".to_string(),
            "User logged in".to_string(),
        );
        let event2 = AuditEvent::new(
            "user1".to_string(),
            EventType::Logout,
            Severity::Info,
            "logout".to_string(),
            "User logged out".to_string(),
        );

        logger.log(event1).unwrap();
        logger.log(event2).unwrap();

        let results = logger.search_events("authentication");
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn test_audit_logger_get_statistics() {
        let mut logger = AuditLogger::new(1000);
        let event1 = AuditEvent::new(
            "user1".to_string(),
            EventType::Login,
            Severity::Info,
            "res".to_string(),
            "Event 1".to_string(),
        );
        let event2 = AuditEvent::new(
            "user1".to_string(),
            EventType::Logout,
            Severity::Warning,
            "res".to_string(),
            "Event 2".to_string(),
        );

        logger.log(event1).unwrap();
        logger.log(event2).unwrap();

        let stats = logger.get_statistics();
        assert_eq!(stats.total_events, 2);
        assert_eq!(stats.events_by_severity.len(), 2);
        assert_eq!(stats.events_by_type.len(), 2);
        assert_eq!(stats.events_by_user.get("user1"), Some(&2));
    }

    #[test]
    fn test_default_audit_logger() {
        let logger = AuditLogger::default();
        assert_eq!(logger.max_events, 10000);
    }
}
