use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::error::{Error, Result};
use parking_lot::RwLock;
use std::sync::Arc;
use async_trait::async_trait;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Webhook {
    pub id: String,
    pub url: String,
    pub events: Vec<String>,
    pub headers: HashMap<String, String>,
    pub active: bool,
    pub retry_policy: RetryPolicy,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetryPolicy {
    pub max_attempts: u32,
    pub backoff_ms: u64,
    pub timeout_ms: u64,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            backoff_ms: 1000,
            timeout_ms: 30000,
        }
    }
}

impl Webhook {
    pub fn new(url: impl Into<String>, events: Vec<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4().to_string(),
            url: url.into(),
            events,
            headers: HashMap::new(),
            active: true,
            retry_policy: RetryPolicy::default(),
            created_at: now,
            updated_at: now,
        }
    }

    pub fn with_header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(key.into(), value.into());
        self
    }

    pub fn with_retry_policy(mut self, policy: RetryPolicy) -> Self {
        self.retry_policy = policy;
        self
    }

    pub fn should_trigger(&self, event: &str) -> bool {
        self.active && self.events.contains(&event.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookEvent {
    pub id: String,
    pub event_type: String,
    pub payload: serde_json::Value,
    pub timestamp: DateTime<Utc>,
}

impl WebhookEvent {
    pub fn new(event_type: impl Into<String>, payload: serde_json::Value) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            event_type: event_type.into(),
            payload,
            timestamp: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookDelivery {
    pub id: String,
    pub webhook_id: String,
    pub event_id: String,
    pub status: DeliveryStatus,
    pub attempts: u32,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum DeliveryStatus {
    Pending,
    Delivered,
    Failed,
    Retry,
}

impl WebhookDelivery {
    pub fn new(webhook_id: String, event_id: String) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4().to_string(),
            webhook_id,
            event_id,
            status: DeliveryStatus::Pending,
            attempts: 0,
            last_error: None,
            created_at: now,
            updated_at: now,
        }
    }
}

#[async_trait]
pub trait WebhookHandler: Send + Sync {
    async fn deliver(&self, webhook: &Webhook, event: &WebhookEvent) -> Result<()>;
}

pub struct WebhookManager {
    webhooks: Arc<RwLock<HashMap<String, Webhook>>>,
    events: Arc<RwLock<Vec<WebhookEvent>>>,
    deliveries: Arc<RwLock<Vec<WebhookDelivery>>>,
}

impl WebhookManager {
    pub fn new() -> Self {
        Self {
            webhooks: Arc::new(RwLock::new(HashMap::new())),
            events: Arc::new(RwLock::new(Vec::new())),
            deliveries: Arc::new(RwLock::new(Vec::new())),
        }
    }

    pub fn register(&self, webhook: Webhook) -> Result<String> {
        let mut webhooks = self.webhooks.write();
        if webhooks.contains_key(&webhook.id) {
            return Err(Error::AlreadyExists(format!("Webhook {}", webhook.id)));
        }
        let id = webhook.id.clone();
        webhooks.insert(id.clone(), webhook);
        Ok(id)
    }

    pub fn unregister(&self, id: &str) -> Result<()> {
        let mut webhooks = self.webhooks.write();
        webhooks.remove(id).ok_or_else(|| Error::NotFound(format!("Webhook {}", id)))?;
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<Webhook> {
        self.webhooks
            .read()
            .get(id)
            .cloned()
            .ok_or_else(|| Error::NotFound(format!("Webhook {}", id)))
    }

    pub fn update(&self, id: &str, webhook: Webhook) -> Result<()> {
        let mut webhooks = self.webhooks.write();
        webhooks.insert(id.to_string(), webhook);
        Ok(())
    }

    pub fn list(&self) -> Vec<Webhook> {
        self.webhooks.read().values().cloned().collect()
    }

    pub fn list_for_event(&self, event: &str) -> Vec<Webhook> {
        self.webhooks
            .read()
            .values()
            .filter(|w| w.should_trigger(event))
            .cloned()
            .collect()
    }

    pub fn emit_event(&self, event: WebhookEvent) -> Result<()> {
        self.events.write().push(event);
        Ok(())
    }

    pub fn get_events(&self) -> Vec<WebhookEvent> {
        self.events.read().clone()
    }

    pub fn create_delivery(&self, webhook_id: String, event_id: String) -> Result<String> {
        let delivery = WebhookDelivery::new(webhook_id, event_id);
        let id = delivery.id.clone();
        self.deliveries.write().push(delivery);
        Ok(id)
    }

    pub fn get_delivery(&self, id: &str) -> Result<WebhookDelivery> {
        self.deliveries
            .read()
            .iter()
            .find(|d| d.id == id)
            .cloned()
            .ok_or_else(|| Error::NotFound(format!("Delivery {}", id)))
    }

    pub fn list_deliveries(&self) -> Vec<WebhookDelivery> {
        self.deliveries.read().clone()
    }

    pub fn count(&self) -> usize {
        self.webhooks.read().len()
    }
}

impl Default for WebhookManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for WebhookManager {
    fn clone(&self) -> Self {
        Self {
            webhooks: Arc::clone(&self.webhooks),
            events: Arc::clone(&self.events),
            deliveries: Arc::clone(&self.deliveries),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_webhook_creation() {
        let webhook = Webhook::new("http://example.com/webhook", vec!["user.created".to_string()]);
        assert_eq!(webhook.url, "http://example.com/webhook");
        assert_eq!(webhook.events.len(), 1);
        assert!(webhook.active);
    }

    #[test]
    fn test_webhook_with_headers() {
        let webhook = Webhook::new("http://example.com/webhook", vec!["user.created".to_string()])
            .with_header("Authorization", "Bearer token");

        assert_eq!(webhook.headers.len(), 1);
        assert_eq!(webhook.headers.get("Authorization"), Some(&"Bearer token".to_string()));
    }

    #[test]
    fn test_webhook_with_retry_policy() {
        let policy = RetryPolicy {
            max_attempts: 5,
            backoff_ms: 2000,
            timeout_ms: 60000,
        };
        let webhook = Webhook::new("http://example.com/webhook", vec!["user.created".to_string()])
            .with_retry_policy(policy);

        assert_eq!(webhook.retry_policy.max_attempts, 5);
    }

    #[test]
    fn test_webhook_should_trigger() {
        let webhook = Webhook::new("http://example.com/webhook", vec!["user.created".to_string()]);
        assert!(webhook.should_trigger("user.created"));
        assert!(!webhook.should_trigger("user.deleted"));
    }

    #[test]
    fn test_webhook_should_not_trigger_inactive() {
        let mut webhook = Webhook::new("http://example.com/webhook", vec!["user.created".to_string()]);
        webhook.active = false;
        assert!(!webhook.should_trigger("user.created"));
    }

    #[test]
    fn test_webhook_event_creation() {
        let event = WebhookEvent::new("user.created", serde_json::json!({"user_id": "123"}));
        assert_eq!(event.event_type, "user.created");
    }

    #[test]
    fn test_webhook_delivery_creation() {
        let delivery = WebhookDelivery::new("webhook_1".to_string(), "event_1".to_string());
        assert_eq!(delivery.webhook_id, "webhook_1");
        assert_eq!(delivery.event_id, "event_1");
        assert_eq!(delivery.status, DeliveryStatus::Pending);
        assert_eq!(delivery.attempts, 0);
    }

    #[test]
    fn test_retry_policy_default() {
        let policy = RetryPolicy::default();
        assert_eq!(policy.max_attempts, 3);
        assert_eq!(policy.backoff_ms, 1000);
    }

    #[test]
    fn test_webhook_manager_register() {
        let manager = WebhookManager::new();
        let webhook = Webhook::new("http://example.com/webhook", vec!["user.created".to_string()]);
        let id = webhook.id.clone();

        manager.register(webhook).unwrap();
        assert_eq!(manager.count(), 1);

        let retrieved = manager.get(&id).unwrap();
        assert_eq!(retrieved.url, "http://example.com/webhook");
    }

    #[test]
    fn test_webhook_manager_duplicate_registration() {
        let manager = WebhookManager::new();
        let webhook = Webhook::new("http://example.com/webhook", vec!["user.created".to_string()]);

        manager.register(webhook.clone()).unwrap();
        let result = manager.register(webhook);
        assert!(result.is_err());
    }

    #[test]
    fn test_webhook_manager_unregister() {
        let manager = WebhookManager::new();
        let webhook = Webhook::new("http://example.com/webhook", vec!["user.created".to_string()]);
        let id = webhook.id.clone();

        manager.register(webhook).unwrap();
        manager.unregister(&id).unwrap();
        assert_eq!(manager.count(), 0);
    }

    #[test]
    fn test_webhook_manager_list() {
        let manager = WebhookManager::new();
        let w1 = Webhook::new("http://example.com/1", vec!["user.created".to_string()]);
        let w2 = Webhook::new("http://example.com/2", vec!["user.deleted".to_string()]);

        manager.register(w1).unwrap();
        manager.register(w2).unwrap();

        let list = manager.list();
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn test_webhook_manager_list_for_event() {
        let manager = WebhookManager::new();
        let w1 = Webhook::new("http://example.com/1", vec!["user.created".to_string()]);
        let w2 = Webhook::new("http://example.com/2", vec!["user.deleted".to_string()]);

        manager.register(w1).unwrap();
        manager.register(w2).unwrap();

        let list = manager.list_for_event("user.created");
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn test_webhook_manager_emit_event() {
        let manager = WebhookManager::new();
        let event = WebhookEvent::new("user.created", serde_json::json!({"user_id": "123"}));

        manager.emit_event(event).unwrap();
        let events = manager.get_events();
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn test_webhook_manager_create_delivery() {
        let manager = WebhookManager::new();
        let id = manager.create_delivery("webhook_1".to_string(), "event_1".to_string()).unwrap();

        let delivery = manager.get_delivery(&id).unwrap();
        assert_eq!(delivery.webhook_id, "webhook_1");
    }

    #[test]
    fn test_webhook_manager_clone() {
        let manager = WebhookManager::new();
        let webhook = Webhook::new("http://example.com/webhook", vec!["user.created".to_string()]);
        let id = webhook.id.clone();

        manager.register(webhook).unwrap();

        let cloned = manager.clone();
        assert!(cloned.get(&id).is_ok());
        assert_eq!(cloned.count(), 1);
    }

    #[test]
    fn test_webhook_serialization() {
        let webhook = Webhook::new("http://example.com/webhook", vec!["user.created".to_string()]);
        let json = serde_json::to_string(&webhook).unwrap();
        let deserialized: Webhook = serde_json::from_str(&json).unwrap();
        assert_eq!(webhook.id, deserialized.id);
    }

    #[test]
    fn test_webhook_manager_update() {
        let manager = WebhookManager::new();
        let mut webhook = Webhook::new("http://example.com/webhook", vec!["user.created".to_string()]);
        let id = webhook.id.clone();

        manager.register(webhook.clone()).unwrap();
        webhook.url = "http://example.com/updated".to_string();
        manager.update(&id, webhook).unwrap();

        let updated = manager.get(&id).unwrap();
        assert_eq!(updated.url, "http://example.com/updated");
    }
}
