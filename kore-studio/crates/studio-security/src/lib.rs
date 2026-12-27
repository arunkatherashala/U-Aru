//! Studio Security - Comprehensive security module for KORE Studio
//!
//! Provides encryption, authentication, permissions, and audit logging.

pub mod encryption;
pub mod auth;
pub mod permissions;
pub mod audit;
pub mod error;

pub use error::{SecurityError, Result};

/// Security context for studio operations
#[derive(Debug, Clone)]
pub struct SecurityContext {
    pub user_id: String,
    pub session_id: String,
    pub permissions: Vec<String>,
}

impl SecurityContext {
    pub fn new(user_id: String, session_id: String) -> Self {
        Self {
            user_id,
            session_id,
            permissions: Vec::new(),
        }
    }

    pub fn with_permissions(mut self, permissions: Vec<String>) -> Self {
        self.permissions = permissions;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_security_context_creation() {
        let context = SecurityContext::new("user1".to_string(), "sess1".to_string());
        assert_eq!(context.user_id, "user1");
        assert_eq!(context.session_id, "sess1");
        assert!(context.permissions.is_empty());
    }

    #[test]
    fn test_security_context_with_permissions() {
        let permissions = vec!["read".to_string(), "write".to_string()];
        let context = SecurityContext::new("user1".to_string(), "sess1".to_string())
            .with_permissions(permissions.clone());
        assert_eq!(context.permissions, permissions);
    }
}
