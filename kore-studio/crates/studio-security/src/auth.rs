//! Authentication module

use crate::error::{Result, SecurityError};
use chrono::{Duration, Utc};
use sha2::{Digest, Sha256};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PasswordHash {
    pub hash: String,
    pub salt: String,
}

impl PasswordHash {
    pub fn new(password: &str, salt: &str) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(password.as_bytes());
        hasher.update(salt.as_bytes());
        Self {
            hash: hex::encode(hasher.finalize()),
            salt: salt.to_string(),
        }
    }

    pub fn verify(&self, password: &str) -> bool {
        Self::new(password, &self.salt).hash == self.hash
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionToken {
    pub token: String,
    pub user_id: String,
    pub created_at: i64,
    pub expires_at: i64,
}

impl SessionToken {
    pub fn new(user_id: String, ttl_hours: i64) -> Self {
        let created_at = Utc::now().timestamp();
        let expires_at = (Utc::now() + Duration::hours(ttl_hours)).timestamp();
        let mut hasher = Sha256::new();
        hasher.update(user_id.as_bytes());
        hasher.update(created_at.to_string().as_bytes());
        Self {
            token: hex::encode(hasher.finalize()),
            user_id,
            created_at,
            expires_at,
        }
    }

    pub fn is_expired(&self) -> bool {
        Utc::now().timestamp() > self.expires_at
    }

    pub fn remaining_seconds(&self) -> i64 {
        (self.expires_at - Utc::now().timestamp()).max(0)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserCredentials {
    pub user_id: String,
    pub password_hash: PasswordHash,
    pub created_at: i64,
    pub last_login: Option<i64>,
}

impl UserCredentials {
    pub fn new(user_id: String, password: &str, salt: &str) -> Self {
        Self {
            user_id,
            password_hash: PasswordHash::new(password, salt),
            created_at: Utc::now().timestamp(),
            last_login: None,
        }
    }

    pub fn update_last_login(&mut self) {
        self.last_login = Some(Utc::now().timestamp());
    }
}

pub struct AuthManager {
    users: HashMap<String, UserCredentials>,
    sessions: HashMap<String, SessionToken>,
}

impl AuthManager {
    pub fn new() -> Self {
        Self { users: HashMap::new(), sessions: HashMap::new() }
    }

    pub fn register(&mut self, user_id: String, password: &str) -> Result<()> {
        if self.users.contains_key(&user_id) {
            return Err(SecurityError::AuthenticationFailed("User already exists".to_string()));
        }
        let salt = format!("{:x}", Utc::now().timestamp());
        self.users.insert(user_id.clone(), UserCredentials::new(user_id, password, &salt));
        Ok(())
    }

    pub fn authenticate(&mut self, user_id: &str, password: &str) -> Result<SessionToken> {
        let user = self.users.get_mut(user_id).ok_or(SecurityError::UserNotFound)?;
        if !user.password_hash.verify(password) {
            return Err(SecurityError::InvalidCredentials);
        }
        user.update_last_login();
        let token = SessionToken::new(user_id.to_string(), 24);
        self.sessions.insert(token.token.clone(), token.clone());
        Ok(token)
    }

    pub fn validate_token(&self, token: &str) -> Result<SessionToken> {
        let session = self.sessions.get(token).ok_or(SecurityError::InvalidToken)?;
        if session.is_expired() { return Err(SecurityError::SessionExpired); }
        Ok(session.clone())
    }

    pub fn revoke_token(&mut self, token: &str) -> Result<()> {
        self.sessions.remove(token).ok_or(SecurityError::InvalidToken)?;
        Ok(())
    }

    pub fn get_user(&self, user_id: &str) -> Result<UserCredentials> {
        self.users.get(user_id).cloned().ok_or(SecurityError::UserNotFound)
    }

    pub fn change_password(&mut self, user_id: &str, old: &str, new: &str) -> Result<()> {
        let user = self.users.get_mut(user_id).ok_or(SecurityError::UserNotFound)?;
        if !user.password_hash.verify(old) { return Err(SecurityError::InvalidCredentials); }
        let salt = format!("{:x}", Utc::now().timestamp());
        user.password_hash = PasswordHash::new(new, &salt);
        Ok(())
    }

    pub fn active_session_count(&self) -> usize {
        self.sessions.values().filter(|s| !s.is_expired()).count()
    }
}

impl Default for AuthManager { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn test1() { let _ = PasswordHash::new("p", "s"); }
    #[test] fn test2() { assert!(PasswordHash::new("p", "s").verify("p")); }
    #[test] fn test3() { assert!(!PasswordHash::new("p", "s").verify("x")); }
    #[test] fn test4() { let t = SessionToken::new("u".to_string(), 24); assert!(!t.is_expired()); }
    #[test] fn test5() { assert!(SessionToken::new("u".to_string(), -1).is_expired()); }
    #[test] fn test6() { assert!(SessionToken::new("u".to_string(), 24).remaining_seconds() > 0); }
    #[test] fn test7() { let _ = UserCredentials::new("u".to_string(), "p", "s"); }
    #[test] fn test8() { let mut c = UserCredentials::new("u".to_string(), "p", "s"); c.update_last_login(); assert!(c.last_login.is_some()); }
    #[test] fn test9() { let mut m = AuthManager::new(); assert!(m.register("u".to_string(), "p").is_ok()); }
    #[test] fn test10() { let mut m = AuthManager::new(); m.register("u".to_string(), "p").ok(); assert!(m.register("u".to_string(), "p").is_err()); }
    #[test] fn test11() { let mut m = AuthManager::new(); m.register("u".to_string(), "p").ok(); assert!(m.authenticate("u", "p").is_ok()); }
    #[test] fn test12() { let mut m = AuthManager::new(); m.register("u".to_string(), "p").ok(); assert!(m.authenticate("u", "x").is_err()); }
    #[test] fn test13() { let mut m = AuthManager::new(); m.register("u".to_string(), "p").ok(); let t = m.authenticate("u", "p").unwrap(); assert!(m.validate_token(&t.token).is_ok()); }
    #[test] fn test14() { let mut m = AuthManager::new(); m.register("u".to_string(), "p").ok(); let t = m.authenticate("u", "p").unwrap(); m.revoke_token(&t.token).ok(); assert!(m.validate_token(&t.token).is_err()); }
    #[test] fn test15() { let mut m = AuthManager::new(); m.register("u".to_string(), "p").ok(); assert!(m.get_user("u").is_ok()); }
    #[test] fn test16() { let mut m = AuthManager::new(); m.register("u".to_string(), "old").ok(); assert!(m.change_password("u", "old", "new").is_ok()); }
    #[test] fn test17() { let mut m = AuthManager::new(); m.register("u".to_string(), "p").ok(); m.authenticate("u", "p").ok(); assert_eq!(m.active_session_count(), 1); }
    #[test] fn test18() { let mut m = AuthManager::new(); m.register("u1".to_string(), "p").ok(); m.register("u2".to_string(), "p").ok(); m.authenticate("u1", "p").ok(); m.authenticate("u2", "p").ok(); assert_eq!(m.active_session_count(), 2); }
    #[test] fn test19() { let m = AuthManager::new(); assert!(m.validate_token("bad").is_err()); }
    #[test] fn test20() { let _ = AuthManager::default(); }
}
