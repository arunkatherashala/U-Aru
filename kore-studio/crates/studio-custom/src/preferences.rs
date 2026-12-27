use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum PreferenceError {
    #[error("Preference not found: {0}")]
    NotFound(String),
    #[error("Invalid preference type: {0}")]
    InvalidType(String),
    #[error("Invalid preference value: {0}")]
    InvalidValue(String),
    #[error("Preference is locked: {0}")]
    Locked(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum PreferenceType {
    Bool,
    Int,
    Float,
    String,
    Json,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreferenceValue {
    pub value: Value,
    pub pref_type: PreferenceType,
    pub locked: bool,
}

impl PreferenceValue {
    pub fn new_bool(value: bool) -> Self {
        PreferenceValue {
            value: Value::Bool(value),
            pref_type: PreferenceType::Bool,
            locked: false,
        }
    }

    pub fn new_int(value: i64) -> Self {
        PreferenceValue {
            value: Value::Number(value.into()),
            pref_type: PreferenceType::Int,
            locked: false,
        }
    }

    pub fn new_float(value: f64) -> Self {
        PreferenceValue {
            value: Value::Number(
                serde_json::Number::from_f64(value)
                    .unwrap_or_else(|| serde_json::Number::from(0)),
            ),
            pref_type: PreferenceType::Float,
            locked: false,
        }
    }

    pub fn new_string(value: String) -> Self {
        PreferenceValue {
            value: Value::String(value),
            pref_type: PreferenceType::String,
            locked: false,
        }
    }

    pub fn new_json(value: Value) -> Self {
        PreferenceValue {
            value,
            pref_type: PreferenceType::Json,
            locked: false,
        }
    }

    pub fn as_bool(&self) -> Result<bool, PreferenceError> {
        self.value
            .as_bool()
            .ok_or_else(|| PreferenceError::InvalidType("bool".to_string()))
    }

    pub fn as_int(&self) -> Result<i64, PreferenceError> {
        self.value
            .as_i64()
            .ok_or_else(|| PreferenceError::InvalidType("int".to_string()))
    }

    pub fn as_float(&self) -> Result<f64, PreferenceError> {
        self.value
            .as_f64()
            .ok_or_else(|| PreferenceError::InvalidType("float".to_string()))
    }

    pub fn as_string(&self) -> Result<String, PreferenceError> {
        self.value
            .as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| PreferenceError::InvalidType("string".to_string()))
    }

    pub fn as_json(&self) -> Result<&Value, PreferenceError> {
        Ok(&self.value)
    }

    pub fn lock(&mut self) {
        self.locked = true;
    }

    pub fn unlock(&mut self) {
        self.locked = false;
    }
}

pub struct PreferenceManager {
    preferences: HashMap<String, PreferenceValue>,
}

impl PreferenceManager {
    pub fn new() -> Self {
        PreferenceManager {
            preferences: HashMap::new(),
        }
    }

    pub fn set(&mut self, key: String, value: PreferenceValue) -> Result<(), PreferenceError> {
        if let Some(existing) = self.preferences.get(&key) {
            if existing.locked {
                return Err(PreferenceError::Locked(key));
            }
        }

        self.preferences.insert(key, value);
        Ok(())
    }

    pub fn get(&self, key: &str) -> Result<&PreferenceValue, PreferenceError> {
        self.preferences
            .get(key)
            .ok_or_else(|| PreferenceError::NotFound(key.to_string()))
    }

    pub fn get_bool(&self, key: &str) -> Result<bool, PreferenceError> {
        self.get(key)?.as_bool()
    }

    pub fn get_int(&self, key: &str) -> Result<i64, PreferenceError> {
        self.get(key)?.as_int()
    }

    pub fn get_float(&self, key: &str) -> Result<f64, PreferenceError> {
        self.get(key)?.as_float()
    }

    pub fn get_string(&self, key: &str) -> Result<String, PreferenceError> {
        self.get(key)?.as_string()
    }

    pub fn get_json(&self, key: &str) -> Result<&Value, PreferenceError> {
        self.get(key)?.as_json()
    }

    pub fn unset(&mut self, key: &str) -> Result<(), PreferenceError> {
        if let Some(pref) = self.preferences.get(key) {
            if pref.locked {
                return Err(PreferenceError::Locked(key.to_string()));
            }
        }

        self.preferences.remove(key)
            .ok_or_else(|| PreferenceError::NotFound(key.to_string()))?;

        Ok(())
    }

    pub fn exists(&self, key: &str) -> bool {
        self.preferences.contains_key(key)
    }

    pub fn list_keys(&self) -> Vec<String> {
        self.preferences.keys().cloned().collect()
    }

    pub fn lock(&mut self, key: &str) -> Result<(), PreferenceError> {
        self.preferences
            .get_mut(key)
            .ok_or_else(|| PreferenceError::NotFound(key.to_string()))?
            .lock();

        Ok(())
    }

    pub fn unlock(&mut self, key: &str) -> Result<(), PreferenceError> {
        self.preferences
            .get_mut(key)
            .ok_or_else(|| PreferenceError::NotFound(key.to_string()))?
            .unlock();

        Ok(())
    }

    pub fn is_locked(&self, key: &str) -> Result<bool, PreferenceError> {
        self.get(key).map(|p| p.locked)
    }

    pub fn clear(&mut self) {
        self.preferences.clear();
    }

    pub fn get_all(&self) -> HashMap<String, PreferenceValue> {
        self.preferences.clone()
    }

    pub fn get_locked_keys(&self) -> Vec<String> {
        self.preferences
            .iter()
            .filter(|(_, v)| v.locked)
            .map(|(k, _)| k.clone())
            .collect()
    }
}

impl Default for PreferenceManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for PreferenceValue {
    fn clone(&self) -> Self {
        PreferenceValue {
            value: self.value.clone(),
            pref_type: self.pref_type,
            locked: self.locked,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preference_value_bool() {
        let pref = PreferenceValue::new_bool(true);
        assert_eq!(pref.as_bool().unwrap(), true);
        assert_eq!(pref.pref_type, PreferenceType::Bool);
    }

    #[test]
    fn test_preference_value_int() {
        let pref = PreferenceValue::new_int(42);
        assert_eq!(pref.as_int().unwrap(), 42);
        assert_eq!(pref.pref_type, PreferenceType::Int);
    }

    #[test]
    fn test_preference_value_float() {
        let pref = PreferenceValue::new_float(3.14);
        assert!((pref.as_float().unwrap() - 3.14).abs() < 0.01);
        assert_eq!(pref.pref_type, PreferenceType::Float);
    }

    #[test]
    fn test_preference_value_string() {
        let pref = PreferenceValue::new_string("hello".to_string());
        assert_eq!(pref.as_string().unwrap(), "hello");
        assert_eq!(pref.pref_type, PreferenceType::String);
    }

    #[test]
    fn test_preference_value_json() {
        let json_val = json!({"key": "value"});
        let pref = PreferenceValue::new_json(json_val.clone());
        assert_eq!(pref.as_json().unwrap(), &json_val);
        assert_eq!(pref.pref_type, PreferenceType::Json);
    }

    #[test]
    fn test_preference_value_type_mismatch() {
        let pref = PreferenceValue::new_bool(true);
        assert!(pref.as_int().is_err());
        assert!(pref.as_string().is_err());
    }

    #[test]
    fn test_preference_value_lock() {
        let mut pref = PreferenceValue::new_bool(true);
        assert!(!pref.locked);
        pref.lock();
        assert!(pref.locked);
        pref.unlock();
        assert!(!pref.locked);
    }

    #[test]
    fn test_preference_manager_creation() {
        let manager = PreferenceManager::new();
        assert_eq!(manager.list_keys().len(), 0);
    }

    #[test]
    fn test_set_and_get_preference() {
        let mut manager = PreferenceManager::new();
        manager.set("test".to_string(), PreferenceValue::new_bool(true)).ok();

        let result = manager.get_bool("test");
        assert_eq!(result.unwrap(), true);
    }

    #[test]
    fn test_get_nonexistent_preference() {
        let manager = PreferenceManager::new();
        let result = manager.get_bool("nonexistent");

        assert!(matches!(result, Err(PreferenceError::NotFound(_))));
    }

    #[test]
    fn test_set_bool() {
        let mut manager = PreferenceManager::new();
        manager.set("flag".to_string(), PreferenceValue::new_bool(true)).ok();

        assert_eq!(manager.get_bool("flag").unwrap(), true);
    }

    #[test]
    fn test_set_int() {
        let mut manager = PreferenceManager::new();
        manager.set("count".to_string(), PreferenceValue::new_int(100)).ok();

        assert_eq!(manager.get_int("count").unwrap(), 100);
    }

    #[test]
    fn test_set_float() {
        let mut manager = PreferenceManager::new();
        manager.set("rate".to_string(), PreferenceValue::new_float(0.5)).ok();

        let rate = manager.get_float("rate").unwrap();
        assert!((rate - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_set_string() {
        let mut manager = PreferenceManager::new();
        manager.set("name".to_string(), PreferenceValue::new_string("test".to_string())).ok();

        assert_eq!(manager.get_string("name").unwrap(), "test");
    }

    #[test]
    fn test_unset_preference() {
        let mut manager = PreferenceManager::new();
        manager.set("test".to_string(), PreferenceValue::new_bool(true)).ok();
        manager.unset("test").ok();

        assert!(!manager.exists("test"));
    }

    #[test]
    fn test_unset_nonexistent_preference() {
        let mut manager = PreferenceManager::new();
        let result = manager.unset("nonexistent");

        assert!(matches!(result, Err(PreferenceError::NotFound(_))));
    }

    #[test]
    fn test_exists_preference() {
        let mut manager = PreferenceManager::new();
        manager.set("test".to_string(), PreferenceValue::new_bool(true)).ok();

        assert!(manager.exists("test"));
        assert!(!manager.exists("nonexistent"));
    }

    #[test]
    fn test_list_keys() {
        let mut manager = PreferenceManager::new();
        manager.set("key1".to_string(), PreferenceValue::new_bool(true)).ok();
        manager.set("key2".to_string(), PreferenceValue::new_int(42)).ok();
        manager.set("key3".to_string(), PreferenceValue::new_string("test".to_string())).ok();

        let keys = manager.list_keys();
        assert_eq!(keys.len(), 3);
    }

    #[test]
    fn test_lock_preference() {
        let mut manager = PreferenceManager::new();
        manager.set("test".to_string(), PreferenceValue::new_bool(true)).ok();
        manager.lock("test").ok();

        assert!(manager.is_locked("test").unwrap());
    }

    #[test]
    fn test_unlock_preference() {
        let mut manager = PreferenceManager::new();
        manager.set("test".to_string(), PreferenceValue::new_bool(true)).ok();
        manager.lock("test").ok();
        manager.unlock("test").ok();

        assert!(!manager.is_locked("test").unwrap());
    }

    #[test]
    fn test_set_locked_preference_fails() {
        let mut manager = PreferenceManager::new();
        manager.set("test".to_string(), PreferenceValue::new_bool(true)).ok();
        manager.lock("test").ok();

        let result = manager.set("test".to_string(), PreferenceValue::new_bool(false));
        assert!(matches!(result, Err(PreferenceError::Locked(_))));
    }

    #[test]
    fn test_unset_locked_preference_fails() {
        let mut manager = PreferenceManager::new();
        manager.set("test".to_string(), PreferenceValue::new_bool(true)).ok();
        manager.lock("test").ok();

        let result = manager.unset("test");
        assert!(matches!(result, Err(PreferenceError::Locked(_))));
    }

    #[test]
    fn test_clear_preferences() {
        let mut manager = PreferenceManager::new();
        manager.set("key1".to_string(), PreferenceValue::new_bool(true)).ok();
        manager.set("key2".to_string(), PreferenceValue::new_int(42)).ok();

        manager.clear();

        assert_eq!(manager.list_keys().len(), 0);
    }

    #[test]
    fn test_get_all_preferences() {
        let mut manager = PreferenceManager::new();
        manager.set("key1".to_string(), PreferenceValue::new_bool(true)).ok();
        manager.set("key2".to_string(), PreferenceValue::new_int(42)).ok();

        let all = manager.get_all();
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn test_get_locked_keys() {
        let mut manager = PreferenceManager::new();
        manager.set("key1".to_string(), PreferenceValue::new_bool(true)).ok();
        manager.set("key2".to_string(), PreferenceValue::new_int(42)).ok();
        manager.set("key3".to_string(), PreferenceValue::new_string("test".to_string())).ok();

        manager.lock("key1").ok();
        manager.lock("key3").ok();

        let locked = manager.get_locked_keys();
        assert_eq!(locked.len(), 2);
    }

    #[test]
    fn test_preference_manager_default() {
        let manager = PreferenceManager::default();
        assert_eq!(manager.list_keys().len(), 0);
    }

    #[test]
    fn test_overwrite_preference() {
        let mut manager = PreferenceManager::new();
        manager.set("test".to_string(), PreferenceValue::new_bool(true)).ok();
        manager.set("test".to_string(), PreferenceValue::new_bool(false)).ok();

        assert_eq!(manager.get_bool("test").unwrap(), false);
    }

    #[test]
    fn test_preference_type_int_to_float_mismatch() {
        let mut manager = PreferenceManager::new();
        manager.set("num".to_string(), PreferenceValue::new_int(42)).ok();

        let result = manager.get_float("num");
        // This should work because i64 can be cast to f64
        assert!(result.is_ok());
    }

    #[test]
    fn test_set_json_preference() {
        let mut manager = PreferenceManager::new();
        let json_obj = json!({"name": "test", "value": 123});
        manager.set("config".to_string(), PreferenceValue::new_json(json_obj.clone())).ok();

        let retrieved = manager.get_json("config").unwrap();
        assert_eq!(retrieved, &json_obj);
    }

    #[test]
    fn test_lock_nonexistent_preference() {
        let mut manager = PreferenceManager::new();
        let result = manager.lock("nonexistent");

        assert!(matches!(result, Err(PreferenceError::NotFound(_))));
    }

    #[test]
    fn test_multiple_preferences_operations() {
        let mut manager = PreferenceManager::new();

        for i in 0..20 {
            let key = format!("key-{}", i);
            let value = PreferenceValue::new_int(i as i64);
            manager.set(key, value).ok();
        }

        assert_eq!(manager.list_keys().len(), 20);

        for i in 0..10 {
            let key = format!("key-{}", i);
            manager.lock(&key).ok();
        }

        let locked = manager.get_locked_keys();
        assert_eq!(locked.len(), 10);
    }

    #[test]
    fn test_preference_value_cloning() {
        let original = PreferenceValue::new_string("test".to_string());
        let cloned = original.clone();

        assert_eq!(original.as_string().unwrap(), cloned.as_string().unwrap());
        assert_eq!(original.locked, cloned.locked);
    }

    #[test]
    fn test_preference_serialization() {
        let pref = PreferenceValue::new_string("test".to_string());
        let json = serde_json::to_string(&pref).unwrap();
        let deserialized: PreferenceValue = serde_json::from_str(&json).unwrap();

        assert_eq!(pref.as_string().unwrap(), deserialized.as_string().unwrap());
    }
}
