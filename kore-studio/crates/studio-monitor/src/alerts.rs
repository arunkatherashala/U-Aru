//! Alerting system for monitoring thresholds and conditions
//!
//! Manages alert creation, escalation, and notification dispatch.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AlertLevel {
    Info,
    Warning,
    Critical,
    Fatal,
}

impl AlertLevel {
    pub fn priority(&self) -> u8 {
        match self {
            AlertLevel::Info => 1,
            AlertLevel::Warning => 2,
            AlertLevel::Critical => 3,
            AlertLevel::Fatal => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertStatus {
    Active,
    Acknowledged,
    Resolved,
    Silenced,
}

/// An alert notification
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alert {
    pub id: String,
    pub title: String,
    pub description: String,
    pub level: AlertLevel,
    pub status: AlertStatus,
    pub timestamp: DateTime<Utc>,
    pub acknowledged_at: Option<DateTime<Utc>>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub metadata: HashMap<String, String>,
    pub occurrence_count: u32,
}

impl Alert {
    pub fn new(id: String, title: String, description: String, level: AlertLevel) -> Self {
        Alert {
            id,
            title,
            description,
            level,
            status: AlertStatus::Active,
            timestamp: Utc::now(),
            acknowledged_at: None,
            resolved_at: None,
            metadata: HashMap::new(),
            occurrence_count: 1,
        }
    }

    pub fn with_metadata(mut self, key: String, value: String) -> Self {
        self.metadata.insert(key, value);
        self
    }

    pub fn acknowledge(&mut self) {
        self.status = AlertStatus::Acknowledged;
        self.acknowledged_at = Some(Utc::now());
    }

    pub fn resolve(&mut self) {
        self.status = AlertStatus::Resolved;
        self.resolved_at = Some(Utc::now());
    }

    pub fn silence(&mut self) {
        self.status = AlertStatus::Silenced;
    }

    pub fn increment_occurrence(&mut self) {
        self.occurrence_count += 1;
    }
}

/// Alert condition rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertRule {
    pub name: String,
    pub condition: String,
    pub threshold: f64,
    pub enabled: bool,
    pub level: AlertLevel,
}

impl AlertRule {
    pub fn new(name: String, condition: String, threshold: f64, level: AlertLevel) -> Self {
        AlertRule {
            name,
            condition,
            threshold,
            enabled: true,
            level,
        }
    }
}

/// Alert manager
pub struct AlertManager {
    alerts: Arc<Mutex<Vec<Alert>>>,
    rules: Arc<Mutex<Vec<AlertRule>>>,
    alert_history: Arc<Mutex<Vec<Alert>>>,
}

impl AlertManager {
    pub fn new() -> Self {
        AlertManager {
            alerts: Arc::new(Mutex::new(Vec::new())),
            rules: Arc::new(Mutex::new(Vec::new())),
            alert_history: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Create a new alert
    pub fn create_alert(&self, alert: Alert) {
        if let Ok(mut alerts) = self.alerts.lock() {
            alerts.push(alert.clone());
        }
        if let Ok(mut history) = self.alert_history.lock() {
            history.push(alert);
        }
    }

    /// Acknowledge an alert
    pub fn acknowledge_alert(&self, alert_id: &str) -> bool {
        if let Ok(mut alerts) = self.alerts.lock() {
            if let Some(alert) = alerts.iter_mut().find(|a| a.id == alert_id) {
                alert.acknowledge();
                return true;
            }
        }
        false
    }

    /// Resolve an alert
    pub fn resolve_alert(&self, alert_id: &str) -> bool {
        if let Ok(mut alerts) = self.alerts.lock() {
            if let Some(alert) = alerts.iter_mut().find(|a| a.id == alert_id) {
                alert.resolve();
                return true;
            }
        }
        false
    }

    /// Silence an alert
    pub fn silence_alert(&self, alert_id: &str) -> bool {
        if let Ok(mut alerts) = self.alerts.lock() {
            if let Some(alert) = alerts.iter_mut().find(|a| a.id == alert_id) {
                alert.silence();
                return true;
            }
        }
        false
    }

    /// Get all active alerts
    pub fn get_active_alerts(&self) -> Vec<Alert> {
        self.alerts
            .lock()
            .map(|a| {
                a.iter()
                    .filter(|alert| alert.status == AlertStatus::Active)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Get all alerts
    pub fn get_all_alerts(&self) -> Vec<Alert> {
        self.alerts
            .lock()
            .map(|a| a.clone())
            .unwrap_or_default()
    }

    /// Get alerts by level
    pub fn get_alerts_by_level(&self, level: AlertLevel) -> Vec<Alert> {
        self.alerts
            .lock()
            .map(|a| {
                a.iter()
                    .filter(|alert| alert.level == level)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Add an alert rule
    pub fn add_rule(&self, rule: AlertRule) {
        if let Ok(mut rules) = self.rules.lock() {
            rules.push(rule);
        }
    }

    /// Get all rules
    pub fn get_rules(&self) -> Vec<AlertRule> {
        self.rules
            .lock()
            .map(|r| r.clone())
            .unwrap_or_default()
    }

    /// Get enabled rules
    pub fn get_enabled_rules(&self) -> Vec<AlertRule> {
        self.rules
            .lock()
            .map(|r| {
                r.iter()
                    .filter(|rule| rule.enabled)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Disable a rule
    pub fn disable_rule(&self, rule_name: &str) -> bool {
        if let Ok(mut rules) = self.rules.lock() {
            if let Some(rule) = rules.iter_mut().find(|r| r.name == rule_name) {
                rule.enabled = false;
                return true;
            }
        }
        false
    }

    /// Clear all alerts
    pub fn clear_alerts(&self) {
        if let Ok(mut alerts) = self.alerts.lock() {
            alerts.clear();
        }
    }

    /// Alert count
    pub fn alert_count(&self) -> usize {
        self.alerts
            .lock()
            .map(|a| a.len())
            .unwrap_or(0)
    }

    /// Get alert history
    pub fn get_history(&self) -> Vec<Alert> {
        self.alert_history
            .lock()
            .map(|h| h.clone())
            .unwrap_or_default()
    }

    /// Get critical or fatal alerts
    pub fn get_critical_alerts(&self) -> Vec<Alert> {
        self.alerts
            .lock()
            .map(|a| {
                a.iter()
                    .filter(|alert| {
                        alert.level == AlertLevel::Critical || alert.level == AlertLevel::Fatal
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl Default for AlertManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for AlertManager {
    fn clone(&self) -> Self {
        AlertManager {
            alerts: Arc::clone(&self.alerts),
            rules: Arc::clone(&self.rules),
            alert_history: Arc::clone(&self.alert_history),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_alert_level_priority() {
        assert_eq!(AlertLevel::Info.priority(), 1);
        assert_eq!(AlertLevel::Warning.priority(), 2);
        assert_eq!(AlertLevel::Critical.priority(), 3);
        assert_eq!(AlertLevel::Fatal.priority(), 4);
    }

    #[test]
    fn test_alert_creation() {
        let alert = Alert::new(
            "alert_1".to_string(),
            "High CPU Usage".to_string(),
            "CPU exceeds 90%".to_string(),
            AlertLevel::Warning,
        );

        assert_eq!(alert.id, "alert_1");
        assert_eq!(alert.level, AlertLevel::Warning);
        assert_eq!(alert.status, AlertStatus::Active);
        assert_eq!(alert.occurrence_count, 1);
    }

    #[test]
    fn test_alert_with_metadata() {
        let alert = Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Description".to_string(),
            AlertLevel::Critical,
        )
        .with_metadata("service".to_string(), "api".to_string())
        .with_metadata("host".to_string(), "server1".to_string());

        assert_eq!(alert.metadata.len(), 2);
        assert_eq!(alert.metadata.get("service"), Some(&"api".to_string()));
    }

    #[test]
    fn test_alert_acknowledge() {
        let mut alert = Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Warning,
        );

        assert_eq!(alert.status, AlertStatus::Active);
        alert.acknowledge();
        assert_eq!(alert.status, AlertStatus::Acknowledged);
        assert!(alert.acknowledged_at.is_some());
    }

    #[test]
    fn test_alert_resolve() {
        let mut alert = Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Warning,
        );

        alert.resolve();
        assert_eq!(alert.status, AlertStatus::Resolved);
        assert!(alert.resolved_at.is_some());
    }

    #[test]
    fn test_alert_silence() {
        let mut alert = Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Info,
        );

        alert.silence();
        assert_eq!(alert.status, AlertStatus::Silenced);
    }

    #[test]
    fn test_alert_increment_occurrence() {
        let mut alert = Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Warning,
        );

        assert_eq!(alert.occurrence_count, 1);
        alert.increment_occurrence();
        assert_eq!(alert.occurrence_count, 2);
        alert.increment_occurrence();
        assert_eq!(alert.occurrence_count, 3);
    }

    #[test]
    fn test_alert_rule_creation() {
        let rule = AlertRule::new(
            "cpu_rule".to_string(),
            "cpu_usage > 90".to_string(),
            90.0,
            AlertLevel::Critical,
        );

        assert_eq!(rule.name, "cpu_rule");
        assert!(rule.enabled);
    }

    #[test]
    fn test_alert_manager_create_alert() {
        let manager = AlertManager::new();
        let alert = Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Warning,
        );
        manager.create_alert(alert);

        assert_eq!(manager.alert_count(), 1);
    }

    #[test]
    fn test_alert_manager_acknowledge() {
        let manager = AlertManager::new();
        let alert = Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Warning,
        );
        manager.create_alert(alert);

        let result = manager.acknowledge_alert("alert_1");
        assert!(result);

        let alerts = manager.get_all_alerts();
        assert_eq!(alerts[0].status, AlertStatus::Acknowledged);
    }

    #[test]
    fn test_alert_manager_resolve() {
        let manager = AlertManager::new();
        let alert = Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Critical,
        );
        manager.create_alert(alert);

        let result = manager.resolve_alert("alert_1");
        assert!(result);

        let alerts = manager.get_all_alerts();
        assert_eq!(alerts[0].status, AlertStatus::Resolved);
    }

    #[test]
    fn test_alert_manager_silence() {
        let manager = AlertManager::new();
        let alert = Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Info,
        );
        manager.create_alert(alert);

        let result = manager.silence_alert("alert_1");
        assert!(result);

        let alerts = manager.get_all_alerts();
        assert_eq!(alerts[0].status, AlertStatus::Silenced);
    }

    #[test]
    fn test_alert_manager_get_active_alerts() {
        let manager = AlertManager::new();
        manager.create_alert(Alert::new(
            "alert_1".to_string(),
            "Title1".to_string(),
            "Desc1".to_string(),
            AlertLevel::Warning,
        ));
        manager.create_alert(Alert::new(
            "alert_2".to_string(),
            "Title2".to_string(),
            "Desc2".to_string(),
            AlertLevel::Critical,
        ));

        manager.acknowledge_alert("alert_1");

        let active = manager.get_active_alerts();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, "alert_2");
    }

    #[test]
    fn test_alert_manager_get_alerts_by_level() {
        let manager = AlertManager::new();
        manager.create_alert(Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Warning,
        ));
        manager.create_alert(Alert::new(
            "alert_2".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Critical,
        ));
        manager.create_alert(Alert::new(
            "alert_3".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Warning,
        ));

        let warnings = manager.get_alerts_by_level(AlertLevel::Warning);
        assert_eq!(warnings.len(), 2);
    }

    #[test]
    fn test_alert_manager_add_rule() {
        let manager = AlertManager::new();
        let rule = AlertRule::new(
            "rule_1".to_string(),
            "condition".to_string(),
            75.0,
            AlertLevel::Critical,
        );
        manager.add_rule(rule);

        assert_eq!(manager.get_rules().len(), 1);
    }

    #[test]
    fn test_alert_manager_disable_rule() {
        let manager = AlertManager::new();
        let rule = AlertRule::new(
            "rule_1".to_string(),
            "condition".to_string(),
            75.0,
            AlertLevel::Warning,
        );
        manager.add_rule(rule);

        let result = manager.disable_rule("rule_1");
        assert!(result);

        let rules = manager.get_rules();
        assert!(!rules[0].enabled);
    }

    #[test]
    fn test_alert_manager_clear() {
        let manager = AlertManager::new();
        manager.create_alert(Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Info,
        ));

        assert_eq!(manager.alert_count(), 1);
        manager.clear_alerts();
        assert_eq!(manager.alert_count(), 0);
    }

    #[test]
    fn test_alert_manager_history() {
        let manager = AlertManager::new();
        manager.create_alert(Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Warning,
        ));
        manager.clear_alerts();

        let history = manager.get_history();
        assert_eq!(history.len(), 1);
    }

    #[test]
    fn test_alert_manager_critical_alerts() {
        let manager = AlertManager::new();
        manager.create_alert(Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Warning,
        ));
        manager.create_alert(Alert::new(
            "alert_2".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Critical,
        ));
        manager.create_alert(Alert::new(
            "alert_3".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Fatal,
        ));

        let critical = manager.get_critical_alerts();
        assert_eq!(critical.len(), 2);
    }

    #[test]
    fn test_alert_manager_clone() {
        let manager = AlertManager::new();
        manager.create_alert(Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Info,
        ));

        let cloned = manager.clone();
        assert_eq!(cloned.alert_count(), 1);
    }

    #[test]
    fn test_alert_serialization() {
        let alert = Alert::new(
            "alert_1".to_string(),
            "Title".to_string(),
            "Desc".to_string(),
            AlertLevel::Warning,
        );

        let json = serde_json::to_string(&alert).unwrap();
        let deserialized: Alert = serde_json::from_str(&json).unwrap();

        assert_eq!(alert.id, deserialized.id);
    }
}
