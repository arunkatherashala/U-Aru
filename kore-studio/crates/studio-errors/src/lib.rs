//! Studio error system providing comprehensive error handling, recovery, reporting, and context management.

pub mod context;
pub mod handling;
pub mod recovery;
pub mod reporting;

pub use context::{ErrorContext, ErrorContextBuilder};
pub use handling::{ErrorHandler, ErrorHandlerBuilder, HandlerConfig};
pub use recovery::{RecoveryStrategy, RecoveryStrategyKind, RecoveryResult};
pub use reporting::{ErrorReport, ErrorReporter, ReportFormat, ReportLevel};

use serde::{Deserialize, Serialize};
use thiserror::Error;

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
        StudioError::Critical { message: message.into() }
    }

    pub fn warning(message: impl Into<String>) -> Self {
        StudioError::Warning { message: message.into() }
    }

    pub fn recoverable(message: impl Into<String>) -> Self {
        StudioError::Recoverable { message: message.into() }
    }

    pub fn configuration(message: impl Into<String>) -> Self {
        StudioError::Configuration { message: message.into() }
    }

    pub fn io_error(message: impl Into<String>) -> Self {
        StudioError::IoError { message: message.into() }
    }

    pub fn validation(message: impl Into<String>) -> Self {
        StudioError::Validation { message: message.into() }
    }

    pub fn state(message: impl Into<String>) -> Self {
        StudioError::State { message: message.into() }
    }

    pub fn resource(message: impl Into<String>) -> Self {
        StudioError::Resource { message: message.into() }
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
    fn test_critical() { let e = StudioError::critical("test"); assert!(e.is_critical()); }
    #[test]
    fn test_recoverable() { let e = StudioError::recoverable("test"); assert!(!e.is_critical()); assert!(e.is_recoverable()); }
    #[test]
    fn test_warning() { let e = StudioError::warning("test"); assert!(!e.is_critical()); assert!(e.is_recoverable()); }
    #[test]
    fn test_validation() { let e = StudioError::validation("test"); assert!(!e.is_critical()); assert!(e.is_recoverable()); }
    #[test]
    fn test_configuration() { let e = StudioError::configuration("test"); assert!(e.is_critical()); }
    #[test]
    fn test_io_error() { let e = StudioError::io_error("test"); assert!(e.is_critical()); }
    #[test]
    fn test_state() { let e = StudioError::state("test"); assert!(e.is_critical()); }
    #[test]
    fn test_resource() { let e = StudioError::resource("test"); assert!(e.is_critical()); }
    #[test]
    fn test_display() { let e = StudioError::critical("test"); assert!(format!("{}", e).contains("Critical")); }
    #[test]
    fn test_serialize() { let e = StudioError::warning("test"); let _json = serde_json::to_string(&e).unwrap(); }
}
