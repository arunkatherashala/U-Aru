//! Cache invalidation strategies and event propagation

use crate::CacheKey;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::broadcast;

/// Cache invalidation event
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum InvalidationEvent {
    /// Single key invalidation
    Single(CacheKey),
    /// Namespace invalidation - all keys in a namespace
    Namespace(String),
    /// Pattern-based invalidation
    Pattern(String),
    /// Complete cache clear
    Clear,
}

/// Invalidation trigger types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InvalidationTrigger {
    /// Time-based expiration
    TimeExpired,
    /// Manual invalidation
    Manual,
    /// LRU eviction
    EvictionLRU,
    /// Size limit exceeded
    SizeLimit,
    /// External invalidation signal
    External,
}

/// Cache invalidation strategy
#[derive(Debug, Clone)]
pub enum InvalidationStrategy {
    /// Never invalidate
    NoEviction,
    /// TTL-based invalidation (seconds)
    TTL(u64),
    /// LRU with max size
    LRU { max_items: usize, max_bytes: usize },
    /// Time-based with max age
    TimeWindow { duration_secs: u64, check_interval_secs: u64 },
}

impl Default for InvalidationStrategy {
    fn default() -> Self {
        Self::TTL(3600) // 1 hour default TTL
    }
}

/// Manages cache invalidation with event broadcasting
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

/// Invalidation event handler
pub trait InvalidationHandler: Send + Sync {
    fn on_event(&self, event: &InvalidationEvent);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_invalidation_event_single() {
        let key = CacheKey::new("test", "key1");
        let event = InvalidationEvent::Single(key.clone());

        match event {
            InvalidationEvent::Single(k) => assert_eq!(k, key),
            _ => panic!("Expected Single variant"),
        }
    }

    #[test]
    fn test_invalidation_event_namespace() {
        let event = InvalidationEvent::Namespace("assets".to_string());

        match event {
            InvalidationEvent::Namespace(ns) => assert_eq!(ns, "assets"),
            _ => panic!("Expected Namespace variant"),
        }
    }

    #[test]
    fn test_invalidation_event_pattern() {
        let event = InvalidationEvent::Pattern("*.fbx".to_string());

        match event {
            InvalidationEvent::Pattern(p) => assert_eq!(p, "*.fbx"),
            _ => panic!("Expected Pattern variant"),
        }
    }

    #[test]
    fn test_invalidation_event_clear() {
        let event = InvalidationEvent::Clear;
        assert_eq!(event, InvalidationEvent::Clear);
    }

    #[test]
    fn test_invalidation_trigger_equality() {
        assert_eq!(InvalidationTrigger::Manual, InvalidationTrigger::Manual);
        assert_ne!(InvalidationTrigger::Manual, InvalidationTrigger::TimeExpired);
    }

    #[test]
    fn test_invalidation_strategy_ttl() {
        let strategy = InvalidationStrategy::TTL(3600);
        match strategy {
            InvalidationStrategy::TTL(secs) => assert_eq!(secs, 3600),
            _ => panic!("Expected TTL variant"),
        }
    }

    #[test]
    fn test_invalidation_strategy_lru() {
        let strategy = InvalidationStrategy::LRU {
            max_items: 1000,
            max_bytes: 100 * 1024 * 1024,
        };
        match strategy {
            InvalidationStrategy::LRU { max_items, max_bytes } => {
                assert_eq!(max_items, 1000);
                assert_eq!(max_bytes, 100 * 1024 * 1024);
            }
            _ => panic!("Expected LRU variant"),
        }
    }

    #[test]
    fn test_invalidation_strategy_time_window() {
        let strategy = InvalidationStrategy::TimeWindow {
            duration_secs: 3600,
            check_interval_secs: 300,
        };
        match strategy {
            InvalidationStrategy::TimeWindow { duration_secs, check_interval_secs } => {
                assert_eq!(duration_secs, 3600);
                assert_eq!(check_interval_secs, 300);
            }
            _ => panic!("Expected TimeWindow variant"),
        }
    }

    #[test]
    fn test_invalidation_strategy_default() {
        let strategy = InvalidationStrategy::default();
        match strategy {
            InvalidationStrategy::TTL(secs) => assert_eq!(secs, 3600),
            _ => panic!("Expected TTL variant"),
        }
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

        match cloned {
            InvalidationStrategy::TTL(secs) => assert_eq!(secs, 3600),
            _ => panic!("Expected TTL variant"),
        }
    }
}
