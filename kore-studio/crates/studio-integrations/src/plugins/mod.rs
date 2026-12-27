use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::error::{Error, Result};
use parking_lot::RwLock;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PluginStatus {
    Inactive,
    Active,
    Disabled,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginMetadata {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub status: PluginStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl PluginMetadata {
    pub fn new(name: impl Into<String>, version: impl Into<String>, author: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            version: version.into(),
            author: author.into(),
            description: String::new(),
            status: PluginStatus::Inactive,
            created_at: now,
            updated_at: now,
        }
    }

    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = desc.into();
        self
    }
}

#[async_trait]
pub trait Plugin: Send + Sync {
    async fn initialize(&mut self) -> Result<()>;
    async fn execute(&self, input: &str) -> Result<String>;
    async fn shutdown(&mut self) -> Result<()>;
    fn metadata(&self) -> &PluginMetadata;
}

pub struct PluginManager {
    plugins: Arc<RwLock<HashMap<String, Arc<RwLock<Box<dyn Plugin>>>>>>,
    metadata: Arc<RwLock<HashMap<String, PluginMetadata>>>,
}

impl PluginManager {
    pub fn new() -> Self {
        Self {
            plugins: Arc::new(RwLock::new(HashMap::new())),
            metadata: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn register(&self, metadata: PluginMetadata, plugin: Box<dyn Plugin>) -> Result<String> {
        let mut plugins = self.plugins.write();
        let mut meta = self.metadata.write();

        if plugins.contains_key(&metadata.id) {
            return Err(Error::AlreadyExists(format!("Plugin {}", metadata.id)));
        }

        let id = metadata.id.clone();
        plugins.insert(id.clone(), Arc::new(RwLock::new(plugin)));
        meta.insert(id.clone(), metadata);

        Ok(id)
    }

    pub fn unregister(&self, id: &str) -> Result<()> {
        let mut plugins = self.plugins.write();
        let mut meta = self.metadata.write();

        plugins.remove(id).ok_or_else(|| Error::NotFound(format!("Plugin {}", id)))?;
        meta.remove(id);

        Ok(())
    }

    pub async fn enable(&self, id: &str) -> Result<()> {
        let plugins = self.plugins.read();
        let plugin = plugins.get(id).ok_or_else(|| Error::NotFound(format!("Plugin {}", id)))?;

        let mut p = plugin.write();
        p.initialize().await?;

        let mut meta = self.metadata.write();
        if let Some(m) = meta.get_mut(id) {
            m.status = PluginStatus::Active;
            m.updated_at = Utc::now();
        }

        Ok(())
    }

    pub async fn disable(&self, id: &str) -> Result<()> {
        let plugins = self.plugins.read();
        let plugin = plugins.get(id).ok_or_else(|| Error::NotFound(format!("Plugin {}", id)))?;

        let mut p = plugin.write();
        p.shutdown().await?;

        let mut meta = self.metadata.write();
        if let Some(m) = meta.get_mut(id) {
            m.status = PluginStatus::Disabled;
            m.updated_at = Utc::now();
        }

        Ok(())
    }

    pub async fn execute(&self, id: &str, input: &str) -> Result<String> {
        let plugins = self.plugins.read();
        let plugin = plugins.get(id).ok_or_else(|| Error::NotFound(format!("Plugin {}", id)))?;

        let p = plugin.read();
        p.execute(input).await
    }

    pub fn get_metadata(&self, id: &str) -> Result<PluginMetadata> {
        self.metadata
            .read()
            .get(id)
            .cloned()
            .ok_or_else(|| Error::NotFound(format!("Plugin {}", id)))
    }

    pub fn list_plugins(&self) -> Vec<PluginMetadata> {
        self.metadata.read().values().cloned().collect()
    }

    pub fn count(&self) -> usize {
        self.plugins.read().len()
    }
}

impl Default for PluginManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for PluginManager {
    fn clone(&self) -> Self {
        Self {
            plugins: Arc::clone(&self.plugins),
            metadata: Arc::clone(&self.metadata),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestPlugin {
        metadata: PluginMetadata,
        initialized: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }

    impl TestPlugin {
        fn new() -> Self {
            Self {
                metadata: PluginMetadata::new("test", "1.0.0", "test-author"),
                initialized: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            }
        }
    }

    #[async_trait]
    impl Plugin for TestPlugin {
        async fn initialize(&mut self) -> Result<()> {
            self.initialized.store(true, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        }

        async fn execute(&self, input: &str) -> Result<String> {
            Ok(format!("Executed: {}", input))
        }

        async fn shutdown(&mut self) -> Result<()> {
            self.initialized.store(false, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        }

        fn metadata(&self) -> &PluginMetadata {
            &self.metadata
        }
    }

    #[test]
    fn test_plugin_metadata_creation() {
        let meta = PluginMetadata::new("test", "1.0.0", "author");
        assert_eq!(meta.name, "test");
        assert_eq!(meta.version, "1.0.0");
        assert_eq!(meta.author, "author");
        assert_eq!(meta.status, PluginStatus::Inactive);
    }

    #[test]
    fn test_plugin_metadata_with_description() {
        let meta = PluginMetadata::new("test", "1.0.0", "author")
            .with_description("Test plugin");
        assert_eq!(meta.description, "Test plugin");
    }

    #[tokio::test]
    async fn test_plugin_manager_register() {
        let manager = PluginManager::new();
        let meta = PluginMetadata::new("test", "1.0.0", "author");
        let plugin = TestPlugin::new();

        let id = manager.register(meta, Box::new(plugin)).unwrap();
        assert_eq!(manager.count(), 1);

        let retrieved = manager.get_metadata(&id).unwrap();
        assert_eq!(retrieved.name, "test");
    }

    #[tokio::test]
    async fn test_plugin_manager_duplicate_registration() {
        let manager = PluginManager::new();
        let meta = PluginMetadata::new("test", "1.0.0", "author");
        let id = meta.id.clone();

        let plugin1 = TestPlugin::new();
        manager.register(meta.clone(), Box::new(plugin1)).unwrap();

        let plugin2 = TestPlugin::new();
        let result = manager.register(meta, Box::new(plugin2));
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_plugin_manager_enable() {
        let manager = PluginManager::new();
        let meta = PluginMetadata::new("test", "1.0.0", "author");
        let id = meta.id.clone();
        let plugin = TestPlugin::new();

        manager.register(meta, Box::new(plugin)).unwrap();
        manager.enable(&id).await.unwrap();

        let meta = manager.get_metadata(&id).unwrap();
        assert_eq!(meta.status, PluginStatus::Active);
    }

    #[tokio::test]
    async fn test_plugin_manager_disable() {
        let manager = PluginManager::new();
        let meta = PluginMetadata::new("test", "1.0.0", "author");
        let id = meta.id.clone();
        let plugin = TestPlugin::new();

        manager.register(meta, Box::new(plugin)).unwrap();
        manager.enable(&id).await.unwrap();
        manager.disable(&id).await.unwrap();

        let meta = manager.get_metadata(&id).unwrap();
        assert_eq!(meta.status, PluginStatus::Disabled);
    }

    #[tokio::test]
    async fn test_plugin_manager_execute() {
        let manager = PluginManager::new();
        let meta = PluginMetadata::new("test", "1.0.0", "author");
        let id = meta.id.clone();
        let plugin = TestPlugin::new();

        manager.register(meta, Box::new(plugin)).unwrap();

        let result = manager.execute(&id, "test input").await.unwrap();
        assert_eq!(result, "Executed: test input");
    }

    #[tokio::test]
    async fn test_plugin_manager_unregister() {
        let manager = PluginManager::new();
        let meta = PluginMetadata::new("test", "1.0.0", "author");
        let id = meta.id.clone();
        let plugin = TestPlugin::new();

        manager.register(meta, Box::new(plugin)).unwrap();
        assert_eq!(manager.count(), 1);

        manager.unregister(&id).unwrap();
        assert_eq!(manager.count(), 0);
    }

    #[tokio::test]
    async fn test_plugin_manager_unregister_nonexistent() {
        let manager = PluginManager::new();
        let result = manager.unregister("nonexistent");
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_plugin_manager_list() {
        let manager = PluginManager::new();
        let meta1 = PluginMetadata::new("test1", "1.0.0", "author");
        let meta2 = PluginMetadata::new("test2", "1.0.0", "author");

        manager.register(meta1, Box::new(TestPlugin::new())).unwrap();
        manager.register(meta2, Box::new(TestPlugin::new())).unwrap();

        let list = manager.list_plugins();
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn test_plugin_status_equality() {
        assert_eq!(PluginStatus::Active, PluginStatus::Active);
        assert_ne!(PluginStatus::Active, PluginStatus::Inactive);
    }

    #[test]
    fn test_plugin_manager_clone() {
        let manager = PluginManager::new();
        let meta = PluginMetadata::new("test", "1.0.0", "author");
        let id = meta.id.clone();

        manager.register(meta, Box::new(TestPlugin::new())).unwrap();

        let cloned = manager.clone();
        assert!(cloned.get_metadata(&id).is_ok());
        assert_eq!(cloned.count(), 1);
    }
}
