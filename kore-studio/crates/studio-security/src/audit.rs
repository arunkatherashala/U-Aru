//! Audit logging module

use crate::error::{Result, SecurityError};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Clone, Debug, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub enum EventType {
    Login, Logout, PasswordChange, PermissionGrant, PermissionRevoke,
    DataAccess, DataModification, DataDeletion, RoleAssignment, RoleRevocation,
    UnauthorizedAttempt, Custom(String),
}

impl EventType {
    pub fn as_str(&self) -> &str {
        match self {
            EventType::Login => "login", EventType::Logout => "logout",
            EventType::PasswordChange => "password_change", EventType::PermissionGrant => "permission_grant",
            EventType::PermissionRevoke => "permission_revoke", EventType::DataAccess => "data_access",
            EventType::DataModification => "data_modification", EventType::DataDeletion => "data_deletion",
            EventType::RoleAssignment => "role_assignment", EventType::RoleRevocation => "role_revocation",
            EventType::UnauthorizedAttempt => "unauthorized_attempt", EventType::Custom(s) => s,
        }
    }
}

#[derive(Clone, Debug, Copy, Hash, Eq, PartialEq, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Severity { Info = 0, Warning = 1, Critical = 2 }

impl Severity {
    pub fn as_str(&self) -> &str {
        match self {
            Severity::Info => "info", Severity::Warning => "warning", Severity::Critical => "critical",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditEvent {
    pub event_id: String, pub timestamp: i64, pub user_id: String,
    pub event_type: EventType, pub severity: Severity,
    pub resource: String, pub description: String,
    pub ip_address: Option<String>, pub metadata: Option<String>,
}

impl AuditEvent {
    pub fn new(u: String, et: EventType, s: Severity, r: String, d: String) -> Self {
        Self {
            event_id: format!("{:x}", Utc::now().timestamp() as u64),
            timestamp: Utc::now().timestamp(),
            user_id: u, event_type: et, severity: s,
            resource: r, description: d,
            ip_address: None, metadata: None,
        }
    }

    pub fn with_ip_address(mut self, ip: String) -> Self { self.ip_address = Some(ip); self }
    pub fn with_metadata(mut self, m: String) -> Self { self.metadata = Some(m); self }
}

pub struct AuditLogger {
    events: VecDeque<AuditEvent>,
    max_events: usize,
}

impl AuditLogger {
    pub fn new(m: usize) -> Self { Self { events: VecDeque::new(), max_events: m } }

    pub fn log(&mut self, e: AuditEvent) -> Result<()> {
        if self.events.len() >= self.max_events { self.events.pop_front(); }
        self.events.push_back(e);
        Ok(())
    }

    pub fn get_event(&self, id: &str) -> Result<AuditEvent> {
        self.events.iter().find(|e| e.event_id == id).cloned()
            .ok_or(SecurityError::AuditError("Event not found".to_string()))
    }

    pub fn get_user_events(&self, uid: &str) -> Vec<AuditEvent> {
        self.events.iter().filter(|e| e.user_id == uid).cloned().collect()
    }

    pub fn get_critical_events(&self) -> Vec<AuditEvent> {
        self.events.iter().filter(|e| e.severity == Severity::Critical).cloned().collect()
    }

    pub fn get_events_in_range(&self, s: i64, e: i64) -> Vec<AuditEvent> {
        self.events.iter().filter(|ev| ev.timestamp >= s && ev.timestamp <= e).cloned().collect()
    }

    pub fn event_count(&self) -> usize { self.events.len() }

    pub fn clear_old_events(&mut self, sa: i64) -> usize {
        let c = Utc::now().timestamp() - sa;
        let ic = self.events.len();
        self.events.retain(|e| e.timestamp >= c);
        ic - self.events.len()
    }

    pub fn get_all_events(&self) -> Vec<AuditEvent> { self.events.iter().cloned().collect() }

    pub fn search_events(&self, q: &str) -> Vec<AuditEvent> {
        self.events.iter().filter(|e| e.description.contains(q) || e.resource.contains(q))
            .cloned().collect()
    }

    pub fn get_statistics(&self) -> AuditStatistics {
        let mut s = AuditStatistics::default();
        s.total_events = self.events.len();
        for e in &self.events {
            s.events_by_severity.entry(e.severity).and_modify(|c| *c += 1).or_insert(1);
            s.events_by_type.entry(e.event_type.as_str().to_string()).and_modify(|c| *c += 1).or_insert(1);
            s.events_by_user.entry(e.user_id.clone()).and_modify(|c| *c += 1).or_insert(1);
        }
        s
    }
}

impl Default for AuditLogger { fn default() -> Self { Self::new(10000) } }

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

    fn ce() -> AuditEvent {
        AuditEvent::new("u".to_string(), EventType::Login, Severity::Info, "r".to_string(), "d".to_string())
    }

    #[test] fn a1() { assert_eq!(EventType::Login.as_str(), "login"); }
    #[test] fn a2() { assert_eq!(Severity::Info.as_str(), "info"); }
    #[test] fn a3() { assert!(Severity::Info < Severity::Warning); }
    #[test] fn a4() { let e = ce(); assert_eq!(e.user_id, "u"); }
    #[test] fn a5() { let e = ce().with_ip_address("1.1.1.1".to_string()); assert_eq!(e.ip_address, Some("1.1.1.1".to_string())); }
    #[test] fn a6() { let e = ce().with_metadata("k=v".to_string()); assert_eq!(e.metadata, Some("k=v".to_string())); }
    #[test] fn a7() { let l = AuditLogger::new(100); assert_eq!(l.event_count(), 0); }
    #[test] fn a8() { let mut l = AuditLogger::new(100); assert!(l.log(ce()).is_ok()); assert_eq!(l.event_count(), 1); }
    #[test] fn a9() { let mut l = AuditLogger::new(2); l.log(ce()).ok(); l.log(ce()).ok(); l.log(ce()).ok(); assert_eq!(l.event_count(), 2); }
    #[test] fn a10() { let mut l = AuditLogger::new(100); let e = ce(); let id = e.event_id.clone(); l.log(e).ok(); assert!(l.get_event(&id).is_ok()); }
    #[test] fn a11() { let mut l = AuditLogger::new(100); let e1 = AuditEvent::new("u1".to_string(), EventType::Login, Severity::Info, "r".to_string(), "d".to_string()); let e2 = AuditEvent::new("u2".to_string(), EventType::Login, Severity::Info, "r".to_string(), "d".to_string()); l.log(e1).ok(); l.log(e2).ok(); assert_eq!(l.get_user_events("u1").len(), 1); }
    #[test] fn a12() { let mut l = AuditLogger::new(100); let e = AuditEvent::new("u".to_string(), EventType::UnauthorizedAttempt, Severity::Critical, "r".to_string(), "d".to_string()); l.log(e).ok(); assert_eq!(l.get_critical_events().len(), 1); }
    #[test] fn a13() { let mut l = AuditLogger::new(100); let now = Utc::now().timestamp(); l.log(ce()).ok(); assert_eq!(l.get_events_in_range(now - 100, now + 100).len(), 1); }
    #[test] fn a14() { let mut l = AuditLogger::new(100); l.log(ce()).ok(); assert_eq!(l.clear_old_events(0), 1); }
    #[test] fn a15() { let mut l = AuditLogger::new(100); let e = AuditEvent::new("u".to_string(), EventType::Login, Severity::Info, "auth".to_string(), "d".to_string()); l.log(e).ok(); assert_eq!(l.search_events("auth").len(), 1); }
    #[test] fn a16() { let mut l = AuditLogger::new(100); l.log(ce()).ok(); let s = l.get_statistics(); assert_eq!(s.total_events, 1); }
    #[test] fn a17() { let l = AuditLogger::default(); assert_eq!(l.max_events, 10000); }
    #[test] fn a18() { let _ = AuditLogger::new(50); }
}
