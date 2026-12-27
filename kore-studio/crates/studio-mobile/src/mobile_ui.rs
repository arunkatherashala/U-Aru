//! Mobile UI state management and rendering.
//!
//! This module provides UI components and layout management for mobile interfaces.

use crate::{MobileError, MobileResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// UI component types that can be rendered on mobile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComponentType {
    Button,
    Slider,
    Text,
    Image,
    Container,
    Toggle,
    Dropdown,
    Input,
}

impl ComponentType {
    /// Get the type name as a string.
    pub fn as_str(&self) -> &str {
        match self {
            ComponentType::Button => "button",
            ComponentType::Slider => "slider",
            ComponentType::Text => "text",
            ComponentType::Image => "image",
            ComponentType::Container => "container",
            ComponentType::Toggle => "toggle",
            ComponentType::Dropdown => "dropdown",
            ComponentType::Input => "input",
        }
    }
}

/// A UI component that can be rendered on mobile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiComponent {
    pub id: String,
    pub component_type: ComponentType,
    pub label: String,
    pub visible: bool,
    pub enabled: bool,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub properties: HashMap<String, String>,
}

impl UiComponent {
    /// Create a new UI component.
    pub fn new(id: String, component_type: ComponentType, label: String) -> Self {
        Self {
            id,
            component_type,
            label,
            visible: true,
            enabled: true,
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
            properties: HashMap::new(),
        }
    }

    /// Set the position of the component.
    pub fn set_position(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y;
    }

    /// Set the size of the component.
    pub fn set_size(&mut self, width: f32, height: f32) {
        self.width = width;
        self.height = height;
    }

    /// Set a property on the component.
    pub fn set_property(&mut self, key: String, value: String) {
        self.properties.insert(key, value);
    }

    /// Get a property from the component.
    pub fn get_property(&self, key: &str) -> Option<String> {
        self.properties.get(key).cloned()
    }

    /// Show the component.
    pub fn show(&mut self) {
        self.visible = true;
    }

    /// Hide the component.
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Enable the component.
    pub fn enable(&mut self) {
        self.enabled = true;
    }

    /// Disable the component.
    pub fn disable(&mut self) {
        self.enabled = false;
    }

    /// Check if component is visible and enabled.
    pub fn is_interactive(&self) -> bool {
        self.visible && self.enabled
    }
}

/// UI layout types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutType {
    Linear,
    Grid,
    Absolute,
    Flex,
}

impl LayoutType {
    /// Get the layout type name as a string.
    pub fn as_str(&self) -> &str {
        match self {
            LayoutType::Linear => "linear",
            LayoutType::Grid => "grid",
            LayoutType::Absolute => "absolute",
            LayoutType::Flex => "flex",
        }
    }
}

/// A UI layout that organizes components.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiLayout {
    pub id: String,
    pub layout_type: LayoutType,
    pub components: HashMap<String, UiComponent>,
    pub width: f32,
    pub height: f32,
}

impl UiLayout {
    /// Create a new UI layout.
    pub fn new(id: String, layout_type: LayoutType) -> Self {
        Self {
            id,
            layout_type,
            components: HashMap::new(),
            width: 100.0,
            height: 100.0,
        }
    }

    /// Add a component to the layout.
    pub fn add_component(&mut self, component: UiComponent) {
        self.components.insert(component.id.clone(), component);
    }

    /// Remove a component from the layout.
    pub fn remove_component(&mut self, component_id: &str) -> Option<UiComponent> {
        self.components.remove(component_id)
    }

    /// Get a component from the layout.
    pub fn get_component(&self, component_id: &str) -> Option<&UiComponent> {
        self.components.get(component_id)
    }

    /// Get a mutable component from the layout.
    pub fn get_component_mut(&mut self, component_id: &str) -> Option<&mut UiComponent> {
        self.components.get_mut(component_id)
    }

    /// Get the number of components in the layout.
    pub fn component_count(&self) -> usize {
        self.components.len()
    }

    /// Set the layout size.
    pub fn set_size(&mut self, width: f32, height: f32) {
        self.width = width;
        self.height = height;
    }

    /// Get all visible components.
    pub fn get_visible_components(&self) -> Vec<&UiComponent> {
        self.components
            .values()
            .filter(|c| c.visible)
            .collect()
    }

    /// Get all interactive (visible and enabled) components.
    pub fn get_interactive_components(&self) -> Vec<&UiComponent> {
        self.components
            .values()
            .filter(|c| c.is_interactive())
            .collect()
    }
}

/// UI manager that manages all UI state.
pub struct UiManager {
    layouts: Arc<RwLock<HashMap<String, UiLayout>>>,
    active_layout: Arc<RwLock<Option<String>>>,
}

impl UiManager {
    /// Create a new UI manager.
    pub fn new() -> Self {
        Self {
            layouts: Arc::new(RwLock::new(HashMap::new())),
            active_layout: Arc::new(RwLock::new(None)),
        }
    }

    /// Create a new layout.
    pub async fn create_layout(&self, id: String, layout_type: LayoutType) -> MobileResult<()> {
        let mut layouts = self.layouts.write().await;
        if layouts.contains_key(&id) {
            return Err(MobileError::InvalidState(format!(
                "Layout {} already exists",
                id
            )));
        }
        layouts.insert(id, UiLayout::new(id.clone(), layout_type));
        Ok(())
    }

    /// Remove a layout.
    pub async fn remove_layout(&self, layout_id: &str) -> MobileResult<()> {
        let mut layouts = self.layouts.write().await;
        layouts.remove(layout_id);
        Ok(())
    }

    /// Add a component to a layout.
    pub async fn add_component(
        &self,
        layout_id: &str,
        component: UiComponent,
    ) -> MobileResult<()> {
        let mut layouts = self.layouts.write().await;
        let layout = layouts
            .get_mut(layout_id)
            .ok_or_else(|| MobileError::UiError(format!("Layout {} not found", layout_id)))?;

        if layout.components.contains_key(&component.id) {
            return Err(MobileError::InvalidState(format!(
                "Component {} already exists",
                component.id
            )));
        }

        layout.add_component(component);
        Ok(())
    }

    /// Remove a component from a layout.
    pub async fn remove_component(
        &self,
        layout_id: &str,
        component_id: &str,
    ) -> MobileResult<()> {
        let mut layouts = self.layouts.write().await;
        let layout = layouts
            .get_mut(layout_id)
            .ok_or_else(|| MobileError::UiError(format!("Layout {} not found", layout_id)))?;

        layout.remove_component(component_id);
        Ok(())
    }

    /// Get a component from a layout.
    pub async fn get_component(
        &self,
        layout_id: &str,
        component_id: &str,
    ) -> MobileResult<UiComponent> {
        let layouts = self.layouts.read().await;
        let layout = layouts
            .get(layout_id)
            .ok_or_else(|| MobileError::UiError(format!("Layout {} not found", layout_id)))?;

        layout
            .get_component(component_id)
            .cloned()
            .ok_or_else(|| MobileError::UiError(format!("Component {} not found", component_id)))
    }

    /// Update a component's property.
    pub async fn set_component_property(
        &self,
        layout_id: &str,
        component_id: &str,
        key: String,
        value: String,
    ) -> MobileResult<()> {
        let mut layouts = self.layouts.write().await;
        let layout = layouts
            .get_mut(layout_id)
            .ok_or_else(|| MobileError::UiError(format!("Layout {} not found", layout_id)))?;

        let component = layout
            .get_component_mut(component_id)
            .ok_or_else(|| MobileError::UiError(format!("Component {} not found", component_id)))?;

        component.set_property(key, value);
        Ok(())
    }

    /// Set the active layout.
    pub async fn set_active_layout(&self, layout_id: String) -> MobileResult<()> {
        let layouts = self.layouts.read().await;
        if !layouts.contains_key(&layout_id) {
            return Err(MobileError::UiError(format!("Layout {} not found", layout_id)));
        }
        drop(layouts);

        let mut active_layout = self.active_layout.write().await;
        *active_layout = Some(layout_id);
        Ok(())
    }

    /// Get the active layout ID.
    pub async fn get_active_layout(&self) -> Option<String> {
        let active_layout = self.active_layout.read().await;
        active_layout.clone()
    }

    /// Get the layout count.
    pub async fn layout_count(&self) -> usize {
        let layouts = self.layouts.read().await;
        layouts.len()
    }

    /// Get all layouts.
    pub async fn get_all_layouts(&self) -> Vec<String> {
        let layouts = self.layouts.read().await;
        layouts.keys().cloned().collect()
    }

    /// Get visible components from the active layout.
    pub async fn get_visible_components(&self) -> MobileResult<Vec<UiComponent>> {
        let active_layout = self.active_layout.read().await;
        let layout_id = active_layout
            .clone()
            .ok_or_else(|| MobileError::InvalidState("No active layout".to_string()))?;

        drop(active_layout);

        let layouts = self.layouts.read().await;
        let layout = layouts
            .get(&layout_id)
            .ok_or_else(|| MobileError::UiError("Active layout not found".to_string()))?;

        Ok(layout.get_visible_components().into_iter().cloned().collect())
    }
}

impl Default for UiManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_component_type_as_str() {
        assert_eq!(ComponentType::Button.as_str(), "button");
        assert_eq!(ComponentType::Slider.as_str(), "slider");
        assert_eq!(ComponentType::Text.as_str(), "text");
        assert_eq!(ComponentType::Image.as_str(), "image");
        assert_eq!(ComponentType::Container.as_str(), "container");
        assert_eq!(ComponentType::Toggle.as_str(), "toggle");
        assert_eq!(ComponentType::Dropdown.as_str(), "dropdown");
        assert_eq!(ComponentType::Input.as_str(), "input");
    }

    #[test]
    fn test_ui_component_creation() {
        let component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        assert_eq!(component.id, "btn1");
        assert_eq!(component.component_type, ComponentType::Button);
        assert_eq!(component.label, "Play");
        assert!(component.visible);
        assert!(component.enabled);
    }

    #[test]
    fn test_ui_component_set_position() {
        let mut component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        component.set_position(10.0, 20.0);
        assert_eq!(component.x, 10.0);
        assert_eq!(component.y, 20.0);
    }

    #[test]
    fn test_ui_component_set_size() {
        let mut component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        component.set_size(200.0, 50.0);
        assert_eq!(component.width, 200.0);
        assert_eq!(component.height, 50.0);
    }

    #[test]
    fn test_ui_component_properties() {
        let mut component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        component.set_property("color".to_string(), "blue".to_string());
        assert_eq!(component.get_property("color"), Some("blue".to_string()));
        assert_eq!(component.get_property("unknown"), None);
    }

    #[test]
    fn test_ui_component_visibility() {
        let mut component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        assert!(component.visible);
        component.hide();
        assert!(!component.visible);
        component.show();
        assert!(component.visible);
    }

    #[test]
    fn test_ui_component_enabled() {
        let mut component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        assert!(component.enabled);
        component.disable();
        assert!(!component.enabled);
        component.enable();
        assert!(component.enabled);
    }

    #[test]
    fn test_ui_component_is_interactive() {
        let mut component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        assert!(component.is_interactive());

        component.disable();
        assert!(!component.is_interactive());

        component.enable();
        component.hide();
        assert!(!component.is_interactive());

        component.show();
        assert!(component.is_interactive());
    }

    #[test]
    fn test_layout_type_as_str() {
        assert_eq!(LayoutType::Linear.as_str(), "linear");
        assert_eq!(LayoutType::Grid.as_str(), "grid");
        assert_eq!(LayoutType::Absolute.as_str(), "absolute");
        assert_eq!(LayoutType::Flex.as_str(), "flex");
    }

    #[test]
    fn test_ui_layout_creation() {
        let layout = UiLayout::new("main".to_string(), LayoutType::Linear);

        assert_eq!(layout.id, "main");
        assert_eq!(layout.layout_type, LayoutType::Linear);
        assert_eq!(layout.component_count(), 0);
    }

    #[test]
    fn test_ui_layout_add_component() {
        let mut layout = UiLayout::new("main".to_string(), LayoutType::Linear);
        let component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        layout.add_component(component);
        assert_eq!(layout.component_count(), 1);
    }

    #[test]
    fn test_ui_layout_remove_component() {
        let mut layout = UiLayout::new("main".to_string(), LayoutType::Linear);
        let component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        layout.add_component(component);
        assert_eq!(layout.component_count(), 1);

        layout.remove_component("btn1");
        assert_eq!(layout.component_count(), 0);
    }

    #[test]
    fn test_ui_layout_get_component() {
        let mut layout = UiLayout::new("main".to_string(), LayoutType::Linear);
        let component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        layout.add_component(component.clone());
        let retrieved = layout.get_component("btn1").unwrap();
        assert_eq!(retrieved.id, "btn1");
    }

    #[test]
    fn test_ui_layout_get_component_mut() {
        let mut layout = UiLayout::new("main".to_string(), LayoutType::Linear);
        let component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        layout.add_component(component);
        let retrieved = layout.get_component_mut("btn1").unwrap();
        retrieved.set_position(10.0, 20.0);

        let verified = layout.get_component("btn1").unwrap();
        assert_eq!(verified.x, 10.0);
    }

    #[test]
    fn test_ui_layout_set_size() {
        let mut layout = UiLayout::new("main".to_string(), LayoutType::Linear);
        layout.set_size(300.0, 600.0);

        assert_eq!(layout.width, 300.0);
        assert_eq!(layout.height, 600.0);
    }

    #[test]
    fn test_ui_layout_visible_components() {
        let mut layout = UiLayout::new("main".to_string(), LayoutType::Linear);

        let mut component1 = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );
        let mut component2 = UiComponent::new(
            "btn2".to_string(),
            ComponentType::Button,
            "Pause".to_string(),
        );

        component2.hide();

        layout.add_component(component1);
        layout.add_component(component2);

        let visible = layout.get_visible_components();
        assert_eq!(visible.len(), 1);
    }

    #[test]
    fn test_ui_layout_interactive_components() {
        let mut layout = UiLayout::new("main".to_string(), LayoutType::Linear);

        let component1 = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );
        let mut component2 = UiComponent::new(
            "btn2".to_string(),
            ComponentType::Button,
            "Pause".to_string(),
        );

        component2.disable();

        layout.add_component(component1);
        layout.add_component(component2);

        let interactive = layout.get_interactive_components();
        assert_eq!(interactive.len(), 1);
    }

    #[tokio::test]
    async fn test_ui_manager_create_layout() {
        let manager = UiManager::new();
        manager
            .create_layout("main".to_string(), LayoutType::Linear)
            .await
            .unwrap();

        assert_eq!(manager.layout_count().await, 1);
    }

    #[tokio::test]
    async fn test_ui_manager_remove_layout() {
        let manager = UiManager::new();
        manager
            .create_layout("main".to_string(), LayoutType::Linear)
            .await
            .unwrap();
        assert_eq!(manager.layout_count().await, 1);

        manager.remove_layout("main").await.unwrap();
        assert_eq!(manager.layout_count().await, 0);
    }

    #[tokio::test]
    async fn test_ui_manager_add_component() {
        let manager = UiManager::new();
        manager
            .create_layout("main".to_string(), LayoutType::Linear)
            .await
            .unwrap();

        let component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        manager
            .add_component("main", component)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_ui_manager_remove_component() {
        let manager = UiManager::new();
        manager
            .create_layout("main".to_string(), LayoutType::Linear)
            .await
            .unwrap();

        let component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        manager
            .add_component("main", component)
            .await
            .unwrap();

        manager
            .remove_component("main", "btn1")
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_ui_manager_get_component() {
        let manager = UiManager::new();
        manager
            .create_layout("main".to_string(), LayoutType::Linear)
            .await
            .unwrap();

        let component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        manager
            .add_component("main", component)
            .await
            .unwrap();

        let retrieved = manager.get_component("main", "btn1").await.unwrap();
        assert_eq!(retrieved.id, "btn1");
    }

    #[tokio::test]
    async fn test_ui_manager_set_component_property() {
        let manager = UiManager::new();
        manager
            .create_layout("main".to_string(), LayoutType::Linear)
            .await
            .unwrap();

        let component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        manager
            .add_component("main", component)
            .await
            .unwrap();

        manager
            .set_component_property(
                "main",
                "btn1",
                "color".to_string(),
                "red".to_string(),
            )
            .await
            .unwrap();

        let retrieved = manager.get_component("main", "btn1").await.unwrap();
        assert_eq!(retrieved.get_property("color"), Some("red".to_string()));
    }

    #[tokio::test]
    async fn test_ui_manager_set_active_layout() {
        let manager = UiManager::new();
        manager
            .create_layout("main".to_string(), LayoutType::Linear)
            .await
            .unwrap();

        manager.set_active_layout("main".to_string()).await.unwrap();
        let active = manager.get_active_layout().await;
        assert_eq!(active, Some("main".to_string()));
    }

    #[tokio::test]
    async fn test_ui_manager_get_all_layouts() {
        let manager = UiManager::new();
        manager
            .create_layout("main".to_string(), LayoutType::Linear)
            .await
            .unwrap();
        manager
            .create_layout("settings".to_string(), LayoutType::Grid)
            .await
            .unwrap();

        let layouts = manager.get_all_layouts().await;
        assert_eq!(layouts.len(), 2);
    }

    #[tokio::test]
    async fn test_ui_manager_get_visible_components() {
        let manager = UiManager::new();
        manager
            .create_layout("main".to_string(), LayoutType::Linear)
            .await
            .unwrap();
        manager.set_active_layout("main".to_string()).await.unwrap();

        let component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        manager
            .add_component("main", component)
            .await
            .unwrap();

        let visible = manager.get_visible_components().await.unwrap();
        assert_eq!(visible.len(), 1);
    }

    #[test]
    fn test_ui_component_serialization() {
        let component = UiComponent::new(
            "btn1".to_string(),
            ComponentType::Button,
            "Play".to_string(),
        );

        let json = serde_json::to_string(&component).unwrap();
        let deserialized: UiComponent = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.id, "btn1");
        assert_eq!(deserialized.component_type, ComponentType::Button);
    }

    #[test]
    fn test_ui_layout_serialization() {
        let layout = UiLayout::new("main".to_string(), LayoutType::Linear);

        let json = serde_json::to_string(&layout).unwrap();
        let deserialized: UiLayout = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.id, "main");
        assert_eq!(deserialized.layout_type, LayoutType::Linear);
    }
}
