//! Error types for studio-deploy

use thiserror::Error;

/// Result type for studio-deploy operations
pub type Result<T> = std::result::Result<T, DeployError>;

/// Errors that can occur during deployment operations
#[derive(Error, Debug, Clone)]
pub enum DeployError {
    #[error("Invalid version format: {0}")]
    InvalidVersion(String),

    #[error("Version not found: {0}")]
    VersionNotFound(String),

    #[error("Release not found: {0}")]
    ReleaseNotFound(String),

    #[error("Rollback point not found: {0}")]
    RollbackPointNotFound(String),

    #[error("Cannot rollback: {0}")]
    RollbackFailed(String),

    #[error("Update failed: {0}")]
    UpdateFailed(String),

    #[error("Invalid release state: {0}")]
    InvalidReleaseState(String),

    #[error("Version compatibility issue: {0}")]
    VersionCompatibility(String),

    #[error("Deployment already in progress")]
    DeploymentInProgress,

    #[error("No rollback available for {0}")]
    NoRollbackAvailable(String),

    #[error("Invalid manifest: {0}")]
    InvalidManifest(String),

    #[error("Serialization error: {0}")]
    SerializationError(String),

    #[error("IO error: {0}")]
    IoError(String),
}

impl From<serde_json::Error> for DeployError {
    fn from(err: serde_json::Error) -> Self {
        DeployError::SerializationError(err.to_string())
    }
}

impl From<std::io::Error> for DeployError {
    fn from(err: std::io::Error) -> Self {
        DeployError::IoError(err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = DeployError::InvalidVersion("1.2".to_string());
        assert!(err.to_string().contains("Invalid version format"));
    }

    #[test]
    fn test_error_clone() {
        let err = DeployError::ReleaseNotFound("v1.0.0".to_string());
        let _cloned = err.clone();
    }

    #[test]
    fn test_serde_json_error_conversion() {
        let invalid_json = serde_json::from_str::<serde_json::Value>("invalid");
        let _err: DeployError = invalid_json.unwrap_err().into();
    }

    #[test]
    fn test_io_error_conversion() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        let err: DeployError = io_err.into();
        assert!(err.to_string().contains("IO error"));
    }
}
