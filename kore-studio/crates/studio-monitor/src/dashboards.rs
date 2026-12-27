//! Dashboard and visualization management
//!
//! Provides dashboard creation, widget management, and layout configuration.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WidgetType {
    Chart,
    Gauge,
    Counter,
    TimeSeries,
    Heatmap,
    Table,
    Alert,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardWidget {
    pub id: String,
    pub title: String,
    pub widget_type: WidgetType,
    pub position: (u32, u32), // row, column
    pub size: (u32, u32),     // width, height
    pub data_source: String,
    pub config: HashMap<String, String>,
    pub enabled: bool,
}

impl DashboardWidget {
    pub fn new(
        id: String,
        title: String,
        widget_type: WidgetType,
        data_source: String,
    ) -> Self {
        DashboardWidget {
            id,
            title,
            widget_type,
            position: (0, 0),
            size: (4, 3),
            data_source,
            config: HashMap::new(),
            enabled: true,
        }
    }

    pub fn with_position(mut self, row: u32, col: u32) -> Self {
        self.position = (row, col);
        self
    }

    pub fn with_size(mut self, width: u32, height: u32) -> Self {
        self.size = (width, height);
        self
    }

    pub fn with_config(mut self, key: String, value: String) -> Self {
        self.config.insert(key, value);
        self
    }

    pub fn disable(&mut self) {
        self.enabled = false;
    }

    pub fn enable(&mut self) {
        self.enabled = true;
    }
}

/// Dashboard layout and configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dashboard {
    pub id: String,
    pub name: String,
    pub description: String,
    pub widgets: Vec<DashboardWidget>,
    pub is_public: bool,
    pub owner: String,
    pub tags: Vec<String>,
    pub refresh_interval_ms: u64,
}

impl Dashboard {
    pub fn new(id: String, name: String, owner: String) -> Self {
        Dashboard {
            id,
            name,
            description: String::new(),
            widgets: Vec::new(),
            is_public: false,
            owner,
            tags: Vec::new(),
            refresh_interval_ms: 30000,
        }
    }

    pub fn with_description(mut self, desc: String) -> Self {
        self.description = desc;
        self
    }

    pub fn add_widget(&mut self, widget: DashboardWidget) {
        self.widgets.push(widget);
    }

    pub fn remove_widget(&mut self, widget_id: &str) {
        self.widgets.retain(|w| w.id != widget_id);
    }

    pub fn get_widget(&self, widget_id: &str) -> Option<&DashboardWidget> {
        self.widgets.iter().find(|w| w.id == widget_id)
    }

    pub fn get_widget_mut(&mut self, widget_id: &str) -> Option<&mut DashboardWidget> {
        self.widgets.iter_mut().find(|w| w.id == widget_id)
    }

    pub fn add_tag(&mut self, tag: String) {
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
        }
    }

    pub fn set_public(&mut self, public: bool) {
        self.is_public = public;
    }

    pub fn widget_count(&self) -> usize {
        self.widgets.len()
    }

    pub fn enabled_widgets(&self) -> Vec<&DashboardWidget> {
        self.widgets.iter().filter(|w| w.enabled).collect()
    }
}

/// Dashboard manager
pub struct DashboardManager {
    dashboards: Arc<Mutex<HashMap<String, Dashboard>>>,
}

impl DashboardManager {
    pub fn new() -> Self {
        DashboardManager {
            dashboards: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Create or update a dashboard
    pub fn save_dashboard(&self, dashboard: Dashboard) -> bool {
        if let Ok(mut dashboards) = self.dashboards.lock() {
            dashboards.insert(dashboard.id.clone(), dashboard);
            true
        } else {
            false
        }
    }

    /// Get a dashboard by ID
    pub fn get_dashboard(&self, id: &str) -> Option<Dashboard> {
        self.dashboards
            .lock()
            .ok()
            .and_then(|d| d.get(id).cloned())
    }

    /// Get all dashboards
    pub fn get_all_dashboards(&self) -> Vec<Dashboard> {
        self.dashboards
            .lock()
            .map(|d| d.values().cloned().collect())
            .unwrap_or_default()
    }

    /// Get public dashboards
    pub fn get_public_dashboards(&self) -> Vec<Dashboard> {
        self.dashboards
            .lock()
            .map(|d| {
                d.values()
                    .filter(|dashboard| dashboard.is_public)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Get dashboards by owner
    pub fn get_dashboards_by_owner(&self, owner: &str) -> Vec<Dashboard> {
        self.dashboards
            .lock()
            .map(|d| {
                d.values()
                    .filter(|dashboard| dashboard.owner == owner)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Delete a dashboard
    pub fn delete_dashboard(&self, id: &str) -> bool {
        if let Ok(mut dashboards) = self.dashboards.lock() {
            dashboards.remove(id).is_some()
        } else {
            false
        }
    }

    /// Add widget to dashboard
    pub fn add_widget_to_dashboard(&self, dashboard_id: &str, widget: DashboardWidget) -> bool {
        if let Ok(mut dashboards) = self.dashboards.lock() {
            if let Some(dashboard) = dashboards.get_mut(dashboard_id) {
                dashboard.add_widget(widget);
                return true;
            }
        }
        false
    }

    /// Remove widget from dashboard
    pub fn remove_widget_from_dashboard(&self, dashboard_id: &str, widget_id: &str) -> bool {
        if let Ok(mut dashboards) = self.dashboards.lock() {
            if let Some(dashboard) = dashboards.get_mut(dashboard_id) {
                dashboard.remove_widget(widget_id);
                return true;
            }
        }
        false
    }

    /// Get dashboard count
    pub fn count(&self) -> usize {
        self.dashboards
            .lock()
            .map(|d| d.len())
            .unwrap_or(0)
    }

    /// Get dashboards by tag
    pub fn get_dashboards_by_tag(&self, tag: &str) -> Vec<Dashboard> {
        self.dashboards
            .lock()
            .map(|d| {
                d.values()
                    .filter(|dashboard| dashboard.tags.contains(&tag.to_string()))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Clear all dashboards
    pub fn clear(&self) {
        if let Ok(mut dashboards) = self.dashboards.lock() {
            dashboards.clear();
        }
    }
}

impl Default for DashboardManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for DashboardManager {
    fn clone(&self) -> Self {
        DashboardManager {
            dashboards: Arc::clone(&self.dashboards),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dashboard_widget_creation() {
        let widget = DashboardWidget::new(
            "widget_1".to_string(),
            "CPU Usage".to_string(),
            WidgetType::Chart,
            "cpu_metric".to_string(),
        );

        assert_eq!(widget.id, "widget_1");
        assert_eq!(widget.title, "CPU Usage");
        assert_eq!(widget.widget_type, WidgetType::Chart);
        assert!(widget.enabled);
    }

    #[test]
    fn test_dashboard_widget_position() {
        let widget = DashboardWidget::new(
            "widget_1".to_string(),
            "Title".to_string(),
            WidgetType::Gauge,
            "source".to_string(),
        )
        .with_position(2, 3);

        assert_eq!(widget.position, (2, 3));
    }

    #[test]
    fn test_dashboard_widget_size() {
        let widget = DashboardWidget::new(
            "widget_1".to_string(),
            "Title".to_string(),
            WidgetType::Counter,
            "source".to_string(),
        )
        .with_size(6, 4);

        assert_eq!(widget.size, (6, 4));
    }

    #[test]
    fn test_dashboard_widget_config() {
        let widget = DashboardWidget::new(
            "widget_1".to_string(),
            "Title".to_string(),
            WidgetType::TimeSeries,
            "source".to_string(),
        )
        .with_config("color".to_string(), "blue".to_string())
        .with_config("threshold".to_string(), "75".to_string());

        assert_eq!(widget.config.len(), 2);
        assert_eq!(widget.config.get("color"), Some(&"blue".to_string()));
    }

    #[test]
    fn test_dashboard_widget_disable_enable() {
        let mut widget = DashboardWidget::new(
            "widget_1".to_string(),
            "Title".to_string(),
            WidgetType::Chart,
            "source".to_string(),
        );

        assert!(widget.enabled);
        widget.disable();
        assert!(!widget.enabled);
        widget.enable();
        assert!(widget.enabled);
    }

    #[test]
    fn test_dashboard_creation() {
        let dashboard = Dashboard::new(
            "dash_1".to_string(),
            "System Dashboard".to_string(),
            "admin".to_string(),
        );

        assert_eq!(dashboard.id, "dash_1");
        assert_eq!(dashboard.name, "System Dashboard");
        assert_eq!(dashboard.owner, "admin");
        assert!(!dashboard.is_public);
        assert_eq!(dashboard.widget_count(), 0);
    }

    #[test]
    fn test_dashboard_add_widget() {
        let mut dashboard = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        let widget = DashboardWidget::new(
            "widget_1".to_string(),
            "Title".to_string(),
            WidgetType::Chart,
            "source".to_string(),
        );

        dashboard.add_widget(widget);
        assert_eq!(dashboard.widget_count(), 1);
    }

    #[test]
    fn test_dashboard_remove_widget() {
        let mut dashboard = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        dashboard.add_widget(DashboardWidget::new(
            "widget_1".to_string(),
            "Title".to_string(),
            WidgetType::Chart,
            "source".to_string(),
        ));

        assert_eq!(dashboard.widget_count(), 1);
        dashboard.remove_widget("widget_1");
        assert_eq!(dashboard.widget_count(), 0);
    }

    #[test]
    fn test_dashboard_get_widget() {
        let mut dashboard = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        let widget = DashboardWidget::new(
            "widget_1".to_string(),
            "Title".to_string(),
            WidgetType::Chart,
            "source".to_string(),
        );

        dashboard.add_widget(widget);
        let retrieved = dashboard.get_widget("widget_1");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().id, "widget_1");
    }

    #[test]
    fn test_dashboard_get_widget_mut() {
        let mut dashboard = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        dashboard.add_widget(DashboardWidget::new(
            "widget_1".to_string(),
            "Title".to_string(),
            WidgetType::Chart,
            "source".to_string(),
        ));

        if let Some(widget) = dashboard.get_widget_mut("widget_1") {
            widget.disable();
        }

        let widget = dashboard.get_widget("widget_1").unwrap();
        assert!(!widget.enabled);
    }

    #[test]
    fn test_dashboard_add_tag() {
        let mut dashboard = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        dashboard.add_tag("production".to_string());
        dashboard.add_tag("monitoring".to_string());

        assert_eq!(dashboard.tags.len(), 2);
        assert!(dashboard.tags.contains(&"production".to_string()));
    }

    #[test]
    fn test_dashboard_duplicate_tag() {
        let mut dashboard = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        dashboard.add_tag("tag".to_string());
        dashboard.add_tag("tag".to_string());

        assert_eq!(dashboard.tags.len(), 1);
    }

    #[test]
    fn test_dashboard_set_public() {
        let mut dashboard = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        assert!(!dashboard.is_public);
        dashboard.set_public(true);
        assert!(dashboard.is_public);
    }

    #[test]
    fn test_dashboard_enabled_widgets() {
        let mut dashboard = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        let mut widget1 = DashboardWidget::new(
            "widget_1".to_string(),
            "Title".to_string(),
            WidgetType::Chart,
            "source".to_string(),
        );
        let mut widget2 = DashboardWidget::new(
            "widget_2".to_string(),
            "Title".to_string(),
            WidgetType::Gauge,
            "source".to_string(),
        );

        widget1.disable();
        dashboard.add_widget(widget1);
        dashboard.add_widget(widget2);

        let enabled = dashboard.enabled_widgets();
        assert_eq!(enabled.len(), 1);
    }

    #[test]
    fn test_dashboard_manager_save() {
        let manager = DashboardManager::new();
        let dashboard = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        let result = manager.save_dashboard(dashboard);
        assert!(result);
        assert_eq!(manager.count(), 1);
    }

    #[test]
    fn test_dashboard_manager_get() {
        let manager = DashboardManager::new();
        let dashboard = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        manager.save_dashboard(dashboard);
        let retrieved = manager.get_dashboard("dash_1");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name, "Dashboard");
    }

    #[test]
    fn test_dashboard_manager_get_all() {
        let manager = DashboardManager::new();
        for i in 0..3 {
            let dashboard = Dashboard::new(
                format!("dash_{}", i),
                format!("Dashboard {}", i),
                "owner".to_string(),
            );
            manager.save_dashboard(dashboard);
        }

        let all = manager.get_all_dashboards();
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn test_dashboard_manager_delete() {
        let manager = DashboardManager::new();
        let dashboard = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        manager.save_dashboard(dashboard);
        assert_eq!(manager.count(), 1);

        let result = manager.delete_dashboard("dash_1");
        assert!(result);
        assert_eq!(manager.count(), 0);
    }

    #[test]
    fn test_dashboard_manager_public_dashboards() {
        let manager = DashboardManager::new();
        let mut dashboard1 = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );
        dashboard1.set_public(true);

        let dashboard2 = Dashboard::new(
            "dash_2".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        manager.save_dashboard(dashboard1);
        manager.save_dashboard(dashboard2);

        let public = manager.get_public_dashboards();
        assert_eq!(public.len(), 1);
    }

    #[test]
    fn test_dashboard_manager_by_owner() {
        let manager = DashboardManager::new();
        let dashboard1 = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "alice".to_string(),
        );
        let dashboard2 = Dashboard::new(
            "dash_2".to_string(),
            "Dashboard".to_string(),
            "bob".to_string(),
        );

        manager.save_dashboard(dashboard1);
        manager.save_dashboard(dashboard2);

        let alice_dashboards = manager.get_dashboards_by_owner("alice");
        assert_eq!(alice_dashboards.len(), 1);
    }

    #[test]
    fn test_dashboard_manager_add_widget() {
        let manager = DashboardManager::new();
        let dashboard = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );
        manager.save_dashboard(dashboard);

        let widget = DashboardWidget::new(
            "widget_1".to_string(),
            "Title".to_string(),
            WidgetType::Chart,
            "source".to_string(),
        );

        let result = manager.add_widget_to_dashboard("dash_1", widget);
        assert!(result);

        let dashboard = manager.get_dashboard("dash_1").unwrap();
        assert_eq!(dashboard.widget_count(), 1);
    }

    #[test]
    fn test_dashboard_manager_remove_widget() {
        let manager = DashboardManager::new();
        let mut dashboard = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        dashboard.add_widget(DashboardWidget::new(
            "widget_1".to_string(),
            "Title".to_string(),
            WidgetType::Chart,
            "source".to_string(),
        ));

        manager.save_dashboard(dashboard);

        let result = manager.remove_widget_from_dashboard("dash_1", "widget_1");
        assert!(result);

        let dashboard = manager.get_dashboard("dash_1").unwrap();
        assert_eq!(dashboard.widget_count(), 0);
    }

    #[test]
    fn test_dashboard_manager_by_tag() {
        let manager = DashboardManager::new();
        let mut dashboard1 = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );
        dashboard1.add_tag("monitoring".to_string());

        let dashboard2 = Dashboard::new(
            "dash_2".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        manager.save_dashboard(dashboard1);
        manager.save_dashboard(dashboard2);

        let tagged = manager.get_dashboards_by_tag("monitoring");
        assert_eq!(tagged.len(), 1);
    }

    #[test]
    fn test_dashboard_manager_clear() {
        let manager = DashboardManager::new();
        for i in 0..3 {
            manager.save_dashboard(Dashboard::new(
                format!("dash_{}", i),
                "Dashboard".to_string(),
                "owner".to_string(),
            ));
        }

        assert_eq!(manager.count(), 3);
        manager.clear();
        assert_eq!(manager.count(), 0);
    }

    #[test]
    fn test_dashboard_manager_clone() {
        let manager = DashboardManager::new();
        manager.save_dashboard(Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        ));

        let cloned = manager.clone();
        assert_eq!(cloned.count(), 1);
    }

    #[test]
    fn test_widget_type_enum() {
        let types = vec![
            WidgetType::Chart,
            WidgetType::Gauge,
            WidgetType::Counter,
            WidgetType::TimeSeries,
            WidgetType::Heatmap,
            WidgetType::Table,
            WidgetType::Alert,
            WidgetType::Custom,
        ];

        assert_eq!(types.len(), 8);
    }

    #[test]
    fn test_dashboard_serialization() {
        let dashboard = Dashboard::new(
            "dash_1".to_string(),
            "Dashboard".to_string(),
            "owner".to_string(),
        );

        let json = serde_json::to_string(&dashboard).unwrap();
        let deserialized: Dashboard = serde_json::from_str(&json).unwrap();

        assert_eq!(dashboard.id, deserialized.id);
    }
}
