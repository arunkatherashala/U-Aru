use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum PluginError {
    #[error("Plugin not found: {0}")]
    NotFound(String),
    #[error("Plugin already registered: {0}")]
    AlreadyRegistered(String),
    #[error("Invalid plugin: {0}")]
    Invalid(String),
    #[error("Plugin dependency not met: {0}")]
    DependencyNotMet(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PluginStatus {
    Enabled,
    Disabled,
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginMetadata {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub dependencies: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginConfig {
    pub metadata: PluginMetadata,
    pub enabled: bool,
    pub priority: i32,
}

pub struct PluginRegistry {
    plugins: HashMap<String, PluginConfig>,
    statuses: HashMap<String, PluginStatus>,
}

impl PluginRegistry {
    pub fn new() -> Self {
        PluginRegistry {
            plugins: HashMap::new(),
            statuses: HashMap::new(),
        }
    }

    pub fn register(&mut self, config: PluginConfig) -> Result<(), PluginError> {
        let id = config.metadata.id.clone();

        if self.plugins.contains_key(&id) {
            return Err(PluginError::AlreadyRegistered(id));
        }

        // Validate dependencies
        for dep in &config.metadata.dependencies {
            if !self.plugins.contains_key(dep) {
                return Err(PluginError::DependencyNotMet(format!(
                    "{} requires {}",
                    id, dep
                )));
            }
        }

        self.plugins.insert(id.clone(), config);
        self.statuses.insert(id, PluginStatus::Disabled);
        Ok(())
    }

    pub fn unregister(&mut self, id: &str) -> Result<(), PluginError> {
        self.plugins.remove(id).ok_or_else(|| PluginError::NotFound(id.to_string()))?;
        self.statuses.remove(id);
        Ok(())
    }

    pub fn enable(&mut self, id: &str) -> Result<(), PluginError> {
        let plugin = self.plugins.get(id).ok_or_else(|| PluginError::NotFound(id.to_string()))?;

        // Check all dependencies are enabled
        for dep in &plugin.metadata.dependencies {
            if let Some(PluginStatus::Disabled) = self.statuses.get(dep) {
                return Err(PluginError::DependencyNotMet(format!(
                    "{} dependency {} is not enabled",
                    id, dep
                )));
            }
        }

        self.statuses.insert(id.to_string(), PluginStatus::Enabled);
        Ok(())
    }

    pub fn disable(&mut self, id: &str) -> Result<(), PluginError> {
        self.statuses.insert(
            id.to_string(),
            PluginStatus::Disabled,
        );
        Ok(())
    }

    pub fn get_status(&self, id: &str) -> Option<PluginStatus> {
        self.statuses.get(id).cloned()
    }

    pub fn list_plugins(&self) -> Vec<PluginConfig> {
        self.plugins.values().cloned().collect()
    }

    pub fn get_enabled_plugins(&self) -> Vec<PluginConfig> {
        self.plugins
            .iter()
            .filter(|(id, _)| {
                self.statuses.get(*id) == Some(&PluginStatus::Enabled)
            })
            .map(|(_, config)| config.clone())
            .collect()
    }

    pub fn sort_by_priority(&self) -> Vec<PluginConfig> {
        let mut plugins = self.get_enabled_plugins();
        plugins.sort_by(|a, b| b.priority.cmp(&a.priority));
        plugins
    }
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_plugin(id: &str, deps: Vec<String>) -> PluginConfig {
        PluginConfig {
            metadata: PluginMetadata {
                id: id.to_string(),
                name: format!("Plugin {}", id),
                version: "1.0.0".to_string(),
                description: format!("Test plugin {}", id),
                author: "Test Author".to_string(),
                dependencies: deps,
            },
            enabled: false,
            priority: 0,
        }
    }

    #[test]
    fn test_registry_creation() {
        let registry = PluginRegistry::new();
        assert_eq!(registry.list_plugins().len(), 0);
    }

    #[test]
    fn test_register_plugin() {
        let mut registry = PluginRegistry::new();
        let plugin = create_plugin("test-plugin", vec![]);
        assert!(registry.register(plugin).is_ok());
    }

    #[test]
    fn test_register_duplicate_plugin() {
        let mut registry = PluginRegistry::new();
        let plugin = create_plugin("test-plugin", vec![]);
        registry.register(plugin.clone()).ok();

        let result = registry.register(plugin);
        assert!(matches!(result, Err(PluginError::AlreadyRegistered(_))));
    }

    #[test]
    fn test_unregister_plugin() {
        let mut registry = PluginRegistry::new();
        let plugin = create_plugin("test-plugin", vec![]);
        registry.register(plugin).ok();

        assert!(registry.unregister("test-plugin").is_ok());
        assert_eq!(registry.list_plugins().len(), 0);
    }

    #[test]
    fn test_unregister_nonexistent_plugin() {
        let mut registry = PluginRegistry::new();
        let result = registry.unregister("nonexistent");
        assert!(matches!(result, Err(PluginError::NotFound(_))));
    }

    #[test]
    fn test_enable_plugin() {
        let mut registry = PluginRegistry::new();
        let plugin = create_plugin("test-plugin", vec![]);
        registry.register(plugin).ok();

        assert!(registry.enable("test-plugin").is_ok());
        assert_eq!(registry.get_status("test-plugin"), Some(PluginStatus::Enabled));
    }

    #[test]
    fn test_disable_plugin() {
        let mut registry = PluginRegistry::new();
        let plugin = create_plugin("test-plugin", vec![]);
        registry.register(plugin).ok();
        registry.enable("test-plugin").ok();

        assert!(registry.disable("test-plugin").is_ok());
        assert_eq!(registry.get_status("test-plugin"), Some(PluginStatus::Disabled));
    }

    #[test]
    fn test_plugin_dependencies() {
        let mut registry = PluginRegistry::new();
        let base = create_plugin("base", vec![]);
        let dependent = create_plugin("dependent", vec!["base".to_string()]);

        registry.register(base).ok();
        let result = registry.register(dependent);
        assert!(result.is_ok());
    }

    #[test]
    fn test_plugin_missing_dependency_on_register() {
        let mut registry = PluginRegistry::new();
        let dependent = create_plugin("dependent", vec!["missing".to_string()]);

        let result = registry.register(dependent);
        assert!(matches!(result, Err(PluginError::DependencyNotMet(_))));
    }

    #[test]
    fn test_enable_plugin_with_missing_dependency() {
        let mut registry = PluginRegistry::new();
        let base = create_plugin("base", vec![]);
        let dependent = create_plugin("dependent", vec!["base".to_string()]);

        registry.register(base).ok();
        registry.register(dependent).ok();

        // Try to enable dependent without enabling base
        let result = registry.enable("dependent");
        assert!(matches!(result, Err(PluginError::DependencyNotMet(_))));
    }

    #[test]
    fn test_enable_plugin_with_satisfied_dependency() {
        let mut registry = PluginRegistry::new();
        let base = create_plugin("base", vec![]);
        let dependent = create_plugin("dependent", vec!["base".to_string()]);

        registry.register(base).ok();
        registry.register(dependent).ok();

        registry.enable("base").ok();
        assert!(registry.enable("dependent").is_ok());
    }

    #[test]
    fn test_list_plugins() {
        let mut registry = PluginRegistry::new();
        registry.register(create_plugin("p1", vec![])).ok();
        registry.register(create_plugin("p2", vec![])).ok();
        registry.register(create_plugin("p3", vec![])).ok();

        assert_eq!(registry.list_plugins().len(), 3);
    }

    #[test]
    fn test_get_enabled_plugins() {
        let mut registry = PluginRegistry::new();
        registry.register(create_plugin("p1", vec![])).ok();
        registry.register(create_plugin("p2", vec![])).ok();
        registry.register(create_plugin("p3", vec![])).ok();

        registry.enable("p1").ok();
        registry.enable("p3").ok();

        let enabled = registry.get_enabled_plugins();
        assert_eq!(enabled.len(), 2);
        assert!(enabled.iter().any(|p| p.metadata.id == "p1"));
        assert!(enabled.iter().any(|p| p.metadata.id == "p3"));
    }

    #[test]
    fn test_sort_by_priority() {
        let mut registry = PluginRegistry::new();

        let mut p1 = create_plugin("p1", vec![]);
        p1.priority = 10;
        let mut p2 = create_plugin("p2", vec![]);
        p2.priority = 20;
        let mut p3 = create_plugin("p3", vec![]);
        p3.priority = 15;

        registry.register(p1).ok();
        registry.register(p2).ok();
        registry.register(p3).ok();

        registry.enable("p1").ok();
        registry.enable("p2").ok();
        registry.enable("p3").ok();

        let sorted = registry.sort_by_priority();
        assert_eq!(sorted[0].metadata.id, "p2");
        assert_eq!(sorted[1].metadata.id, "p3");
        assert_eq!(sorted[2].metadata.id, "p1");
    }

    #[test]
    fn test_get_status_nonexistent() {
        let registry = PluginRegistry::new();
        assert_eq!(registry.get_status("nonexistent"), None);
    }

    #[test]
    fn test_plugin_status_serialization() {
        let enabled = PluginStatus::Enabled;
        let disabled = PluginStatus::Disabled;
        let error = PluginStatus::Error("test error".to_string());

        let enabled_json = serde_json::to_string(&enabled).unwrap();
        let disabled_json = serde_json::to_string(&disabled).unwrap();
        let error_json = serde_json::to_string(&error).unwrap();

        assert_eq!(enabled_json, "\"Enabled\"");
        assert_eq!(disabled_json, "\"Disabled\"");
        assert!(error_json.contains("Error"));
    }

    #[test]
    fn test_plugin_metadata_serialization() {
        let metadata = PluginMetadata {
            id: "test".to_string(),
            name: "Test Plugin".to_string(),
            version: "1.0.0".to_string(),
            description: "A test plugin".to_string(),
            author: "Test Author".to_string(),
            dependencies: vec![],
        };

        let json = serde_json::to_string(&metadata).unwrap();
        let deserialized: PluginMetadata = serde_json::from_str(&json).unwrap();

        assert_eq!(metadata, deserialized);
    }

    #[test]
    fn test_complex_dependency_chain() {
        let mut registry = PluginRegistry::new();

        registry.register(create_plugin("a", vec![])).ok();
        registry.register(create_plugin("b", vec!["a".to_string()])).ok();
        registry.register(create_plugin("c", vec!["b".to_string()])).ok();

        registry.enable("a").ok();
        registry.enable("b").ok();
        assert!(registry.enable("c").is_ok());

        assert_eq!(registry.get_enabled_plugins().len(), 3);
    }

    #[test]
    fn test_circular_dependency_prevention() {
        let mut registry = PluginRegistry::new();

        registry.register(create_plugin("a", vec!["b".to_string()])).ok();
        // This should fail because "b" doesn't exist
        let result = registry.register(create_plugin("b", vec!["a".to_string()]));
        assert!(result.is_err());
    }

    #[test]
    fn test_default_priority_zero() {
        let plugin = create_plugin("test", vec![]);
        assert_eq!(plugin.priority, 0);
    }

    #[test]
    fn test_plugin_registry_default() {
        let registry = PluginRegistry::default();
        assert_eq!(registry.list_plugins().len(), 0);
    }

    #[test]
    fn test_multiple_registrations_and_unregistrations() {
        let mut registry = PluginRegistry::new();

        for i in 0..10 {
            let id = format!("plugin-{}", i);
            registry.register(create_plugin(&id, vec![])).ok();
        }

        assert_eq!(registry.list_plugins().len(), 10);

        for i in 0..5 {
            let id = format!("plugin-{}", i);
            registry.unregister(&id).ok();
        }

        assert_eq!(registry.list_plugins().len(), 5);
    }

    #[test]
    fn test_enable_disable_cycle() {
        let mut registry = PluginRegistry::new();
        let plugin = create_plugin("test", vec![]);
        registry.register(plugin).ok();

        for _ in 0..5 {
            registry.enable("test").ok();
            assert_eq!(registry.get_status("test"), Some(PluginStatus::Enabled));

            registry.disable("test").ok();
            assert_eq!(registry.get_status("test"), Some(PluginStatus::Disabled));
        }
    }
}
