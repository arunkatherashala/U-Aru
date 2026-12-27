//! Error types for security operations

use thiserror::Error;

#[derive(Error, Debug)]
pub enum SecurityError {
    #[error("Authentication failed: {0}")]
    AuthenticationFailed(String),

    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("Invalid token")]
    InvalidToken,

    #[error("Encryption error: {0}")]
    EncryptionError(String),

    #[error("Decryption error: {0}")]
    DecryptionError(String),

    #[error("Invalid credentials")]
    InvalidCredentials,

    #[error("User not found")]
    UserNotFound,

    #[error("Audit error: {0}")]
    AuditError(String),

    #[error("Session expired")]
    SessionExpired,

    #[error("Invalid permission: {0}")]
    InvalidPermission(String),

    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),

    #[error("Internal error: {0}")]
    InternalError(String),
}

pub type Result<T> = std::result::Result<T, SecurityError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = SecurityError::AuthenticationFailed("test".to_string());
        assert_eq!(err.to_string(), "Authentication failed: test");
    }

    #[test]
    fn test_error_permission_denied() {
        let err = SecurityError::PermissionDenied("admin".to_string());
        assert_eq!(err.to_string(), "Permission denied: admin");
    }

    #[test]
    fn test_error_invalid_token() {
        let err = SecurityError::InvalidToken;
        assert_eq!(err.to_string(), "Invalid token");
    }

    #[test]
    fn test_error_session_expired() {
        let err = SecurityError::SessionExpired;
        assert_eq!(err.to_string(), "Session expired");
    }
}
