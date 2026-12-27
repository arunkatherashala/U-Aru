//! Authentication module for user identity verification

use crate::error::{Result, SecurityError};
use chrono::{Duration, Utc};
use sha2::{Digest, Sha256};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Password hash with salt
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PasswordHash {
    pub hash: String,
    pub salt: String,
}

impl PasswordHash {
    /// Create a new password hash
    pub fn new(password: &str, salt: &str) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(password.as_bytes());
        hasher.update(salt.as_bytes());
        let result = hasher.finalize();

        Self {
            hash: hex::encode(result),
            salt: salt.to_string(),
        }
    }

    /// Verify a password against this hash
    pub fn verify(&self, password: &str) -> bool {
        let test_hash = Self::new(password, &self.salt);
        self.hash == test_hash.hash
    }
}

/// Session token for authentication
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionToken {
    pub token: String,
    pub user_id: String,
    pub created_at: i64,
    pub expires_at: i64,
}

impl SessionToken {
    /// Create a new session token
    pub fn new(user_id: String, ttl_hours: i64) -> Self {
        let created_at = Utc::now().timestamp();
        let expires_at = (Utc::now() + Duration::hours(ttl_hours)).timestamp();

        let mut hasher = Sha256::new();
        hasher.update(user_id.as_bytes());
        hasher.update(created_at.to_string().as_bytes());
        let token = hex::encode(hasher.finalize());

        Self {
            token,
            user_id,
            created_at,
            expires_at,
        }
    }

    /// Check if token is expired
    pub fn is_expired(&self) -> bool {
        Utc::now().timestamp() > self.expires_at
    }

    /// Get remaining time in seconds
    pub fn remaining_seconds(&self) -> i64 {
        (self.expires_at - Utc::now().timestamp()).max(0)
    }
}

/// User account credentials
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserCredentials {
    pub user_id: String,
    pub password_hash: PasswordHash,
    pub created_at: i64,
    pub last_login: Option<i64>,
}

impl UserCredentials {
    /// Create new user credentials
    pub fn new(user_id: String, password: &str, salt: &str) -> Self {
        Self {
            user_id,
            password_hash: PasswordHash::new(password, salt),
            created_at: Utc::now().timestamp(),
            last_login: None,
        }
    }

    /// Update last login timestamp
    pub fn update_last_login(&mut self) {
        self.last_login = Some(Utc::now().timestamp());
    }
}

/// Authentication manager
pub struct AuthManager {
    users: HashMap<String, UserCredentials>,
    sessions: HashMap<String, SessionToken>,
}

impl AuthManager {
    pub fn new() -> Self {
        Self {
            users: HashMap::new(),
            sessions: HashMap::new(),
        }
    }

    /// Register a new user
    pub fn register(&mut self, user_id: String, password: &str) -> Result<()> {
        if self.users.contains_key(&user_id) {
            return Err(SecurityError::AuthenticationFailed(
                "User already exists".to_string(),
            ));
        }

        let salt = format!("{:x}", Utc::now().timestamp());
        let creds = UserCredentials::new(user_id.clone(), password, &salt);
        self.users.insert(user_id, creds);
        Ok(())
    }

    /// Authenticate user and create session
    pub fn authenticate(&mut self, user_id: &str, password: &str) -> Result<SessionToken> {
        let user = self
            .users
            .get_mut(user_id)
            .ok_or(SecurityError::UserNotFound)?;

        if !user.password_hash.verify(password) {
            return Err(SecurityError::InvalidCredentials);
        }

        user.update_last_login();

        let token = SessionToken::new(user_id.to_string(), 24);
        self.sessions.insert(token.token.clone(), token.clone());
        Ok(token)
    }

    /// Validate a session token
    pub fn validate_token(&self, token: &str) -> Result<SessionToken> {
        let session = self
            .sessions
            .get(token)
            .ok_or(SecurityError::InvalidToken)?;

        if session.is_expired() {
            return Err(SecurityError::SessionExpired);
        }

        Ok(session.clone())
    }

    /// Revoke a session token
    pub fn revoke_token(&mut self, token: &str) -> Result<()> {
        self.sessions
            .remove(token)
            .ok_or(SecurityError::InvalidToken)?;
        Ok(())
    }

    /// Get user by ID
    pub fn get_user(&self, user_id: &str) -> Result<UserCredentials> {
        self.users
            .get(user_id)
            .cloned()
            .ok_or(SecurityError::UserNotFound)
    }

    /// Change password
    pub fn change_password(&mut self, user_id: &str, old_password: &str, new_password: &str) -> Result<()> {
        let user = self
            .users
            .get_mut(user_id)
            .ok_or(SecurityError::UserNotFound)?;

        if !user.password_hash.verify(old_password) {
            return Err(SecurityError::InvalidCredentials);
        }

        let salt = format!("{:x}", Utc::now().timestamp());
        user.password_hash = PasswordHash::new(new_password, &salt);
        Ok(())
    }

    /// Get active session count
    pub fn active_session_count(&self) -> usize {
        self.sessions
            .values()
            .filter(|s| !s.is_expired())
            .count()
    }
}

impl Default for AuthManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_password_hash_creation() {
        let hash = PasswordHash::new("password123", "salt1");
        assert!(!hash.hash.is_empty());
        assert_eq!(hash.salt, "salt1");
    }

    #[test]
    fn test_password_hash_verify_correct() {
        let hash = PasswordHash::new("password123", "salt1");
        assert!(hash.verify("password123"));
    }

    #[test]
    fn test_password_hash_verify_incorrect() {
        let hash = PasswordHash::new("password123", "salt1");
        assert!(!hash.verify("wrongpassword"));
    }

    #[test]
    fn test_session_token_creation() {
        let token = SessionToken::new("user1".to_string(), 24);
        assert!(!token.token.is_empty());
        assert_eq!(token.user_id, "user1");
        assert!(!token.is_expired());
    }

    #[test]
    fn test_session_token_expiration() {
        let token = SessionToken::new("user1".to_string(), -1);
        assert!(token.is_expired());
    }

    #[test]
    fn test_session_token_remaining_seconds() {
        let token = SessionToken::new("user1".to_string(), 24);
        let remaining = token.remaining_seconds();
        assert!(remaining > 0);
        assert!(remaining <= 24 * 3600);
    }

    #[test]
    fn test_user_credentials_creation() {
        let creds = UserCredentials::new("user1".to_string(), "password", "salt");
        assert_eq!(creds.user_id, "user1");
        assert!(creds.last_login.is_none());
    }

    #[test]
    fn test_user_credentials_update_last_login() {
        let mut creds = UserCredentials::new("user1".to_string(), "password", "salt");
        creds.update_last_login();
        assert!(creds.last_login.is_some());
    }

    #[test]
    fn test_auth_manager_register() {
        let mut manager = AuthManager::new();
        assert!(manager.register("user1".to_string(), "password").is_ok());
    }

    #[test]
    fn test_auth_manager_register_duplicate() {
        let mut manager = AuthManager::new();
        manager.register("user1".to_string(), "password").unwrap();
        let result = manager.register("user1".to_string(), "password");
        assert!(result.is_err());
    }

    #[test]
    fn test_auth_manager_authenticate() {
        let mut manager = AuthManager::new();
        manager.register("user1".to_string(), "password123").unwrap();
        let token = manager.authenticate("user1", "password123").unwrap();
        assert_eq!(token.user_id, "user1");
    }

    #[test]
    fn test_auth_manager_authenticate_wrong_password() {
        let mut manager = AuthManager::new();
        manager.register("user1".to_string(), "password123").unwrap();
        let result = manager.authenticate("user1", "wrongpassword");
        assert!(result.is_err());
    }

    #[test]
    fn test_auth_manager_authenticate_nonexistent_user() {
        let mut manager = AuthManager::new();
        let result = manager.authenticate("nonexistent", "password");
        assert!(result.is_err());
    }

    #[test]
    fn test_auth_manager_validate_token() {
        let mut manager = AuthManager::new();
        manager.register("user1".to_string(), "password").unwrap();
        let token = manager.authenticate("user1", "password").unwrap();
        let validated = manager.validate_token(&token.token).unwrap();
        assert_eq!(validated.user_id, "user1");
    }

    #[test]
    fn test_auth_manager_validate_invalid_token() {
        let manager = AuthManager::new();
        let result = manager.validate_token("invalid_token");
        assert!(result.is_err());
    }

    #[test]
    fn test_auth_manager_revoke_token() {
        let mut manager = AuthManager::new();
        manager.register("user1".to_string(), "password").unwrap();
        let token = manager.authenticate("user1", "password").unwrap();
        assert!(manager.revoke_token(&token.token).is_ok());
        assert!(manager.validate_token(&token.token).is_err());
    }

    #[test]
    fn test_auth_manager_get_user() {
        let mut manager = AuthManager::new();
        manager.register("user1".to_string(), "password").unwrap();
        let user = manager.get_user("user1").unwrap();
        assert_eq!(user.user_id, "user1");
    }

    #[test]
    fn test_auth_manager_get_user_nonexistent() {
        let manager = AuthManager::new();
        let result = manager.get_user("nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_auth_manager_change_password() {
        let mut manager = AuthManager::new();
        manager.register("user1".to_string(), "oldpass").unwrap();
        assert!(manager.change_password("user1", "oldpass", "newpass").is_ok());
        assert!(manager.authenticate("user1", "newpass").is_ok());
        assert!(manager.authenticate("user1", "oldpass").is_err());
    }

    #[test]
    fn test_auth_manager_change_password_wrong_old() {
        let mut manager = AuthManager::new();
        manager.register("user1".to_string(), "oldpass").unwrap();
        let result = manager.change_password("user1", "wrongpass", "newpass");
        assert!(result.is_err());
    }

    #[test]
    fn test_auth_manager_active_session_count() {
        let mut manager = AuthManager::new();
        manager.register("user1".to_string(), "password").unwrap();
        manager.register("user2".to_string(), "password").unwrap();
        manager.authenticate("user1", "password").unwrap();
        manager.authenticate("user2", "password").unwrap();
        assert_eq!(manager.active_session_count(), 2);
    }

    #[test]
    fn test_hex_encode_missing_dependency() {
        // This test validates the implementation doesn't panic
        let hash = PasswordHash::new("test", "salt");
        assert!(!hash.hash.is_empty());
    }
}
