//! Cache invalidation strategies and event propagation

use crate::CacheKey;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum InvalidationEvent {
    Single(CacheKey),
    Namespace(String),
    Pattern(String),
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InvalidationTrigger {
    TimeExpired,
    Manual,
    EvictionLRU,
    SizeLimit,
    External,
}

#[derive(Debug, Clone)]
pub enum InvalidationStrategy {
    NoEviction,
    TTL(u64),
    LRU { max_items: usize, max_bytes: usize },
    TimeWindow { duration_secs: u64, check_interval_secs: u64 },
}

impl Default for InvalidationStrategy {
    fn default() -> Self {
        Self::TTL(3600)
    }
}

pub struct InvalidationManager {
    tx: broadcast::Sender<InvalidationEvent>,
}

impl InvalidationManager {
    pub fn new(channel_capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(channel_capacity);
        Self { tx }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<InvalidationEvent> {
        self.tx.subscribe()
    }

    pub fn invalidate(&self, event: InvalidationEvent) -> Result<(), broadcast::error::SendError<InvalidationEvent>> {
        self.tx.send(event).map(|_| ())
    }

    pub fn receiver_count(&self) -> usize {
        self.tx.receiver_count()
    }
}

impl Clone for InvalidationManager {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_invalidation_event_single() {
        let key = CacheKey::new("test", "key1");
        let event = InvalidationEvent::Single(key.clone());
        assert!(matches!(event, InvalidationEvent::Single(_)));
    }

    #[test]
    fn test_invalidation_event_namespace() {
        let event = InvalidationEvent::Namespace("assets".to_string());
        assert!(matches!(event, InvalidationEvent::Namespace(_)));
    }

    #[test]
    fn test_invalidation_event_pattern() {
        let event = InvalidationEvent::Pattern("*.fbx".to_string());
        assert!(matches!(event, InvalidationEvent::Pattern(_)));
    }

    #[test]
    fn test_invalidation_event_clear() {
        let event = InvalidationEvent::Clear;
        assert_eq!(event, InvalidationEvent::Clear);
    }

    #[test]
    fn test_invalidation_trigger_manual() {
        let t1 = InvalidationTrigger::Manual;
        let t2 = InvalidationTrigger::Manual;
        assert_eq!(t1, t2);
    }

    #[test]
    fn test_invalidation_trigger_time_expired() {
        assert_ne!(InvalidationTrigger::Manual, InvalidationTrigger::TimeExpired);
    }

    #[test]
    fn test_invalidation_trigger_eviction_lru() {
        let t = InvalidationTrigger::EvictionLRU;
        assert!(matches!(t, InvalidationTrigger::EvictionLRU));
    }

    #[test]
    fn test_invalidation_trigger_size_limit() {
        let t = InvalidationTrigger::SizeLimit;
        assert!(matches!(t, InvalidationTrigger::SizeLimit));
    }

    #[test]
    fn test_invalidation_trigger_external() {
        let t = InvalidationTrigger::External;
        assert!(matches!(t, InvalidationTrigger::External));
    }

    #[test]
    fn test_invalidation_strategy_ttl() {
        let strategy = InvalidationStrategy::TTL(3600);
        assert!(matches!(strategy, InvalidationStrategy::TTL(_)));
    }

    #[test]
    fn test_invalidation_strategy_lru() {
        let strategy = InvalidationStrategy::LRU {
            max_items: 1000,
            max_bytes: 100 * 1024 * 1024,
        };
        assert!(matches!(strategy, InvalidationStrategy::LRU { .. }));
    }

    #[test]
    fn test_invalidation_strategy_time_window() {
        let strategy = InvalidationStrategy::TimeWindow {
            duration_secs: 3600,
            check_interval_secs: 300,
        };
        assert!(matches!(strategy, InvalidationStrategy::TimeWindow { .. }));
    }

    #[test]
    fn test_invalidation_strategy_no_eviction() {
        let strategy = InvalidationStrategy::NoEviction;
        assert!(matches!(strategy, InvalidationStrategy::NoEviction));
    }

    #[test]
    fn test_invalidation_strategy_default() {
        let strategy = InvalidationStrategy::default();
        assert!(matches!(strategy, InvalidationStrategy::TTL(3600)));
    }

    #[tokio::test]
    async fn test_invalidation_manager_creation() {
        let manager = InvalidationManager::new(100);
        assert_eq!(manager.receiver_count(), 0);
    }

    #[tokio::test]
    async fn test_invalidation_manager_subscribe() {
        let manager = InvalidationManager::new(100);
        let _rx = manager.subscribe();
        assert_eq!(manager.receiver_count(), 1);
    }

    #[tokio::test]
    async fn test_invalidation_manager_clone() {
        let manager = InvalidationManager::new(100);
        let _rx = manager.subscribe();
        let cloned = manager.clone();
        assert_eq!(cloned.receiver_count(), 1);
    }

    #[tokio::test]
    async fn test_invalidation_manager_invalidate() {
        let manager = InvalidationManager::new(100);
        let mut rx = manager.subscribe();
        let key = CacheKey::new("test", "key1");
        let event = InvalidationEvent::Single(key);
        manager.invalidate(event.clone()).unwrap();
        let received = rx.recv().await.unwrap();
        assert_eq!(received, event);
    }

    #[tokio::test]
    async fn test_invalidation_manager_multiple_subscribers() {
        let manager = InvalidationManager::new(100);
        let mut rx1 = manager.subscribe();
        let mut rx2 = manager.subscribe();
        let key = CacheKey::new("test", "key1");
        let event = InvalidationEvent::Single(key);
        manager.invalidate(event.clone()).unwrap();
        let received1 = rx1.recv().await.unwrap();
        let received2 = rx2.recv().await.unwrap();
        assert_eq!(received1, event);
        assert_eq!(received2, event);
    }

    #[tokio::test]
    async fn test_invalidation_manager_namespace_event() {
        let manager = InvalidationManager::new(100);
        let mut rx = manager.subscribe();
        let event = InvalidationEvent::Namespace("assets".to_string());
        manager.invalidate(event.clone()).unwrap();
        let received = rx.recv().await.unwrap();
        assert_eq!(received, event);
    }

    #[test]
    fn test_invalidation_event_serialization() {
        let key = CacheKey::new("test", "key1");
        let event = InvalidationEvent::Single(key);
        let json = serde_json::to_string(&event).unwrap();
        let deserialized: InvalidationEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(event, deserialized);
    }

    #[test]
    fn test_invalidation_trigger_serialization() {
        let trigger = InvalidationTrigger::TimeExpired;
        let json = serde_json::to_string(&trigger).unwrap();
        let deserialized: InvalidationTrigger = serde_json::from_str(&json).unwrap();
        assert_eq!(trigger, deserialized);
    }

    #[test]
    fn test_invalidation_strategy_clone() {
        let strategy = InvalidationStrategy::TTL(3600);
        let cloned = strategy.clone();
        assert!(matches!(cloned, InvalidationStrategy::TTL(3600)));
    }
}
