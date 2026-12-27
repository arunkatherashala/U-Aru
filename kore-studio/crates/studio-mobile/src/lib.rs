//! KORE Studio Mobile: Remote control, mobile UI, and synchronization for mobile devices.
//!
//! This crate provides:
//! * [`remote_control`] - Remote control protocol and handlers for mobile devices
//! * [`mobile_ui`] - UI state management and rendering for mobile interfaces
//! * [`sync`] - Data synchronization between mobile and desktop clients

pub mod mobile_ui;
pub mod remote_control;
pub mod sync;

use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;
use uuid::Uuid;

pub use mobile_ui::{UiComponent, UiLayout, UiManager};
pub use remote_control::{Command, CommandHandler, RemoteDevice};
pub use sync::{SyncManager, SyncMessage, SyncState};

/// Unique identifier for a mobile device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeviceId(pub Uuid);

impl DeviceId {
    /// Create a new random device ID.
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for DeviceId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Session identifier for a mobile session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionId(pub Uuid);

impl SessionId {
    /// Create a new random session ID.
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for SessionId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Error types for mobile operations.
#[derive(Debug, Clone, Error, Serialize, Deserialize)]
pub enum MobileError {
    #[error("Device not found: {0}")]
    DeviceNotFound(String),

    #[error("Session expired: {0}")]
    SessionExpired(String),

    #[error("Sync failed: {0}")]
    SyncFailed(String),

    #[error("Command failed: {0}")]
    CommandFailed(String),

    #[error("UI error: {0}")]
    UiError(String),

    #[error("Network error: {0}")]
    NetworkError(String),

    #[error("Invalid state: {0}")]
    InvalidState(String),

    #[error("Serialization error: {0}")]
    SerializationError(String),
}

/// Result type for mobile operations.
pub type MobileResult<T> = Result<T, MobileError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_device_id_creation() {
        let id1 = DeviceId::new();
        let id2 = DeviceId::new();
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_device_id_default() {
        let id = DeviceId::default();
        assert_eq!(id, DeviceId::default());
    }

    #[test]
    fn test_session_id_creation() {
        let id1 = SessionId::new();
        let id2 = SessionId::new();
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_session_id_default() {
        let id = SessionId::default();
        assert_eq!(id, SessionId::default());
    }

    #[test]
    fn test_device_id_display() {
        let id = DeviceId::new();
        let display = id.to_string();
        assert!(!display.is_empty());
    }

    #[test]
    fn test_session_id_display() {
        let id = SessionId::new();
        let display = id.to_string();
        assert!(!display.is_empty());
    }

    #[test]
    fn test_mobile_error_display() {
        let err = MobileError::DeviceNotFound("test-device".to_string());
        let msg = err.to_string();
        assert!(msg.contains("Device not found"));
    }

    #[test]
    fn test_mobile_error_session_expired() {
        let err = MobileError::SessionExpired("old-session".to_string());
        let msg = err.to_string();
        assert!(msg.contains("Session expired"));
    }

    #[test]
    fn test_mobile_error_sync_failed() {
        let err = MobileError::SyncFailed("connection lost".to_string());
        let msg = err.to_string();
        assert!(msg.contains("Sync failed"));
    }

    #[test]
    fn test_mobile_error_command_failed() {
        let err = MobileError::CommandFailed("invalid command".to_string());
        let msg = err.to_string();
        assert!(msg.contains("Command failed"));
    }

    #[test]
    fn test_device_id_serialization() {
        let id = DeviceId::new();
        let json = serde_json::to_string(&id).unwrap();
        let deserialized: DeviceId = serde_json::from_str(&json).unwrap();
        assert_eq!(id, deserialized);
    }

    #[test]
    fn test_session_id_serialization() {
        let id = SessionId::new();
        let json = serde_json::to_string(&id).unwrap();
        let deserialized: SessionId = serde_json::from_str(&json).unwrap();
        assert_eq!(id, deserialized);
    }
}
