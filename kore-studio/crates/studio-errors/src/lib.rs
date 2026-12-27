//! Studio error system providing comprehensive error handling, recovery, reporting, and context management.
//!
//! This crate provides a unified error handling system for KORE Studio with support for:
//! - Error recovery strategies
//! - Error reporting and formatting
//! - Error handling chains
//! - Contextual error information

pub mod context;
pub mod handling;
pub mod recovery;
pub mod reporting;

pub use context::{ErrorContext, ErrorContextBuilder};
pub use handling::{ErrorHandler, ErrorHandlerBuilder, HandlerConfig};
pub use recovery::{RecoveryStrategy, RecoveryStrategyKind, RecoveryResult};
pub use reporting::{ErrorReport, ErrorReporter, ReportFormat, ReportLevel};

use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

/// Main error type for studio operations.
#[derive(Error, Debug, Clone, Serialize, Deserialize)]
pub enum StudioError {
    #[error("Critical error: {message}")]
    Critical { message: String },

    #[error("Warning: {message}")]
    Warning { message: String },

    #[error("Recoverable error: {message}")]
    Recoverable { message: String },

    #[error("Configuration error: {message}")]
    Configuration { message: String },

    #[error("I/O error: {message}")]
    IoError { message: String },

    #[error("Validation error: {message}")]
    Validation { message: String },

    #[error("State error: {message}")]
    State { message: String },

    #[error("Resource error: {message}")]
    Resource { message: String },
}

impl StudioError {
    pub fn critical(message: impl Into<String>) -> Self {
        StudioError::Critical {
            message: message.into(),
        }
    }

    pub fn warning(message: impl Into<String>) -> Self {
        StudioError::Warning {
            message: message.into(),
        }
    }

    pub fn recoverable(message: impl Into<String>) -> Self {
        StudioError::Recoverable {
            message: message.into(),
        }
    }

    pub fn configuration(message: impl Into<String>) -> Self {
        StudioError::Configuration {
            message: message.into(),
        }
    }

    pub fn io_error(message: impl Into<String>) -> Self {
        StudioError::IoError {
            message: message.into(),
        }
    }

    pub fn validation(message: impl Into<String>) -> Self {
        StudioError::Validation {
            message: message.into(),
        }
    }

    pub fn state(message: impl Into<String>) -> Self {
        StudioError::State {
            message: message.into(),
        }
    }

    pub fn resource(message: impl Into<String>) -> Self {
        StudioError::Resource {
            message: message.into(),
        }
    }

    pub fn is_critical(&self) -> bool {
        matches!(self, StudioError::Critical { .. })
    }

    pub fn is_recoverable(&self) -> bool {
        matches!(
            self,
            StudioError::Recoverable { .. }
                | StudioError::Warning { .. }
                | StudioError::Validation { .. }
        )
    }
}

pub type Result<T> = std::result::Result<T, StudioError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_critical_error_creation() {
        let err = StudioError::critical("test error");
        assert!(err.is_critical());
        assert!(!err.is_recoverable());
    }

    #[test]
    fn test_recoverable_error_creation() {
        let err = StudioError::recoverable("test error");
        assert!(!err.is_critical());
        assert!(err.is_recoverable());
    }

    #[test]
    fn test_warning_error_creation() {
        let err = StudioError::warning("test warning");
        assert!(!err.is_critical());
        assert!(err.is_recoverable());
    }

    #[test]
    fn test_validation_error_creation() {
        let err = StudioError::validation("test validation");
        assert!(!err.is_critical());
        assert!(err.is_recoverable());
    }

    #[test]
    fn test_configuration_error_creation() {
        let err = StudioError::configuration("test config");
        assert!(err.is_critical());
    }

    #[test]
    fn test_io_error_creation() {
        let err = StudioError::io_error("test io");
        assert!(err.is_critical());
    }

    #[test]
    fn test_state_error_creation() {
        let err = StudioError::state("test state");
        assert!(err.is_critical());
    }

    #[test]
    fn test_resource_error_creation() {
        let err = StudioError::resource("test resource");
        assert!(err.is_critical());
    }

    #[test]
    fn test_error_display() {
        let err = StudioError::critical("test");
        let msg = format!("{}", err);
        assert!(msg.contains("Critical error:"));
        assert!(msg.contains("test"));
    }

    #[test]
    fn test_error_serialize() {
        let err = StudioError::warning("test");
        let json = serde_json::to_string(&err).unwrap();
        assert!(json.contains("test"));
    }

    #[test]
    fn test_error_deserialize() {
        let json = r#"{"Warning":{"message":"test"}}"#;
        let err: StudioError = serde_json::from_str(json).unwrap();
        assert!(matches!(err, StudioError::Warning { .. }));
    }
}
