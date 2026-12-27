use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::error::{Error, Result};
use parking_lot::RwLock;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Extension {
    pub id: String,
    pub name: String,
    pub version: String,
    pub enabled: bool,
    pub hooks: Vec<HookType>,
    pub config: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum HookType {
    PreProcess,
    PostProcess,
    OnError,
    OnSuccess,
    OnCustom(String),
}

impl Extension {
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            version: version.into(),
            enabled: true,
            hooks: Vec::new(),
            config: serde_json::json!({}),
            created_at: now,
            updated_at: now,
        }
    }

    pub fn with_hook(mut self, hook: HookType) -> Self {
        self.hooks.push(hook);
        self
    }

    pub fn with_config(mut self, config: serde_json::Value) -> Self {
        self.config = config;
        self
    }

    pub fn has_hook(&self, hook: &HookType) -> bool {
        self.hooks.contains(hook)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookContext {
    pub hook_type: HookType,
    pub data: serde_json::Value,
    pub metadata: HashMap<String, String>,
}

impl HookContext {
    pub fn new(hook_type: HookType, data: serde_json::Value) -> Self {
        Self {
            hook_type,
            data,
            metadata: HashMap::new(),
        }
    }

    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }
}

#[async_trait]
pub trait ExtensionHook: Send + Sync {
    async fn execute(&self, context: &HookContext) -> Result<serde_json::Value>;
}

pub struct ExtensionManager {
    extensions: Arc<RwLock<HashMap<String, Extension>>>,
    hooks: Arc<RwLock<HashMap<String, Vec<Arc<dyn ExtensionHook>>>>>,
}

impl ExtensionManager {
    pub fn new() -> Self {
        Self {
            extensions: Arc::new(RwLock::new(HashMap::new())),
            hooks: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn register(&self, extension: Extension) -> Result<String> {
        let mut extensions = self.extensions.write();
        if extensions.contains_key(&extension.id) {
            return Err(Error::AlreadyExists(format!("Extension {}", extension.id)));
        }
        let id = extension.id.clone();
        extensions.insert(id.clone(), extension);
        Ok(id)
    }

    pub fn unregister(&self, id: &str) -> Result<()> {
        let mut extensions = self.extensions.write();
        extensions.remove(id).ok_or_else(|| Error::NotFound(format!("Extension {}", id)))?;

        let mut hooks = self.hooks.write();
        hooks.remove(id);

        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<Extension> {
        self.extensions
            .read()
            .get(id)
            .cloned()
            .ok_or_else(|| Error::NotFound(format!("Extension {}", id)))
    }

    pub fn enable(&self, id: &str) -> Result<()> {
        let mut extensions = self.extensions.write();
        if let Some(ext) = extensions.get_mut(id) {
            ext.enabled = true;
            ext.updated_at = Utc::now();
            Ok(())
        } else {
            Err(Error::NotFound(format!("Extension {}", id)))
        }
    }

    pub fn disable(&self, id: &str) -> Result<()> {
        let mut extensions = self.extensions.write();
        if let Some(ext) = extensions.get_mut(id) {
            ext.enabled = false;
            ext.updated_at = Utc::now();
            Ok(())
        } else {
            Err(Error::NotFound(format!("Extension {}", id)))
        }
    }

    pub fn list(&self) -> Vec<Extension> {
        self.extensions.read().values().cloned().collect()
    }

    pub fn list_enabled(&self) -> Vec<Extension> {
        self.extensions
            .read()
            .values()
            .filter(|e| e.enabled)
            .cloned()
            .collect()
    }

    pub fn count(&self) -> usize {
        self.extensions.read().len()
    }

    pub async fn execute_hook(&self, hook_type: &HookType, context: &HookContext) -> Result<serde_json::Value> {
        let hooks = self.hooks.read();
        let hook_key = format!("{:?}", hook_type);

        if let Some(hook_list) = hooks.get(&hook_key) {
            if !hook_list.is_empty() {
                return hook_list[0].execute(context).await;
            }
        }

        Ok(context.data.clone())
    }

    pub fn register_hook(&self, extension_id: String, hook: Arc<dyn ExtensionHook>, hook_type: HookType) {
        let mut hooks = self.hooks.write();
        let key = format!("{:?}", hook_type);
        hooks.entry(key).or_insert_with(Vec::new).push(hook);
    }
}

impl Default for ExtensionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for ExtensionManager {
    fn clone(&self) -> Self {
        Self {
            extensions: Arc::clone(&self.extensions),
            hooks: Arc::clone(&self.hooks),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extension_creation() {
        let ext = Extension::new("test-ext", "1.0.0");
        assert_eq!(ext.name, "test-ext");
        assert_eq!(ext.version, "1.0.0");
        assert!(ext.enabled);
    }

    #[test]
    fn test_extension_with_hooks() {
        let ext = Extension::new("test-ext", "1.0.0")
            .with_hook(HookType::PreProcess)
            .with_hook(HookType::PostProcess);

        assert_eq!(ext.hooks.len(), 2);
        assert!(ext.has_hook(&HookType::PreProcess));
    }

    #[test]
    fn test_extension_with_config() {
        let config = serde_json::json!({"key": "value"});
        let ext = Extension::new("test-ext", "1.0.0")
            .with_config(config);

        assert_eq!(ext.config.get("key").and_then(|v| v.as_str()), Some("value"));
    }

    #[test]
    fn test_hook_context_creation() {
        let context = HookContext::new(HookType::PreProcess, serde_json::json!({"data": "test"}));
        assert_eq!(context.hook_type, HookType::PreProcess);
    }

    #[test]
    fn test_hook_context_with_metadata() {
        let context = HookContext::new(HookType::PreProcess, serde_json::json!({}))
            .with_metadata("key", "value");

        assert_eq!(context.metadata.len(), 1);
        assert_eq!(context.metadata.get("key"), Some(&"value".to_string()));
    }

    #[test]
    fn test_hook_type_custom() {
        let hook = HookType::OnCustom("my_hook".to_string());
        assert_eq!(hook, HookType::OnCustom("my_hook".to_string()));
    }

    #[test]
    fn test_extension_manager_register() {
        let manager = ExtensionManager::new();
        let ext = Extension::new("test-ext", "1.0.0");
        let id = ext.id.clone();

        manager.register(ext).unwrap();
        assert_eq!(manager.count(), 1);

        let retrieved = manager.get(&id).unwrap();
        assert_eq!(retrieved.name, "test-ext");
    }

    #[test]
    fn test_extension_manager_duplicate_registration() {
        let manager = ExtensionManager::new();
        let ext = Extension::new("test-ext", "1.0.0");

        manager.register(ext.clone()).unwrap();
        let result = manager.register(ext);
        assert!(result.is_err());
    }

    #[test]
    fn test_extension_manager_unregister() {
        let manager = ExtensionManager::new();
        let ext = Extension::new("test-ext", "1.0.0");
        let id = ext.id.clone();

        manager.register(ext).unwrap();
        manager.unregister(&id).unwrap();
        assert_eq!(manager.count(), 0);
    }

    #[test]
    fn test_extension_manager_enable() {
        let manager = ExtensionManager::new();
        let mut ext = Extension::new("test-ext", "1.0.0");
        let id = ext.id.clone();
        ext.enabled = false;

        manager.register(ext).unwrap();
        manager.enable(&id).unwrap();

        let retrieved = manager.get(&id).unwrap();
        assert!(retrieved.enabled);
    }

    #[test]
    fn test_extension_manager_disable() {
        let manager = ExtensionManager::new();
        let ext = Extension::new("test-ext", "1.0.0");
        let id = ext.id.clone();

        manager.register(ext).unwrap();
        manager.disable(&id).unwrap();

        let retrieved = manager.get(&id).unwrap();
        assert!(!retrieved.enabled);
    }

    #[test]
    fn test_extension_manager_list() {
        let manager = ExtensionManager::new();
        let e1 = Extension::new("ext1", "1.0.0");
        let e2 = Extension::new("ext2", "1.0.0");

        manager.register(e1).unwrap();
        manager.register(e2).unwrap();

        let list = manager.list();
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn test_extension_manager_list_enabled() {
        let manager = ExtensionManager::new();
        let e1 = Extension::new("ext1", "1.0.0");
        let mut e2 = Extension::new("ext2", "1.0.0");
        e2.enabled = false;

        manager.register(e1).unwrap();
        manager.register(e2).unwrap();

        let list = manager.list_enabled();
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn test_extension_manager_clone() {
        let manager = ExtensionManager::new();
        let ext = Extension::new("test-ext", "1.0.0");
        let id = ext.id.clone();

        manager.register(ext).unwrap();

        let cloned = manager.clone();
        assert!(cloned.get(&id).is_ok());
        assert_eq!(cloned.count(), 1);
    }

    #[test]
    fn test_extension_serialization() {
        let ext = Extension::new("test-ext", "1.0.0")
            .with_hook(HookType::PreProcess);

        let json = serde_json::to_string(&ext).unwrap();
        let deserialized: Extension = serde_json::from_str(&json).unwrap();
        assert_eq!(ext.id, deserialized.id);
        assert_eq!(ext.hooks.len(), deserialized.hooks.len());
    }

    #[test]
    fn test_extension_manager_unregister_nonexistent() {
        let manager = ExtensionManager::new();
        let result = manager.unregister("nonexistent");
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_extension_manager_execute_hook() {
        let manager = ExtensionManager::new();
        let context = HookContext::new(HookType::PreProcess, serde_json::json!({"test": true}));

        let result = manager.execute_hook(&HookType::PreProcess, &context).await.unwrap();
        assert!(result.get("test").is_some());
    }
}
