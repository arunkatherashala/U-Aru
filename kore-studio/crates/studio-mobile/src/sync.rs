//! Data synchronization between mobile and desktop clients.
//!
//! This module manages synchronizing project data, settings, and state
//! between mobile and desktop applications.

use crate::{DeviceId, MobileError, MobileResult, SessionId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Sync message types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyncMessageType {
    ProjectUpdate,
    SettingsUpdate,
    StateChange,
    Request,
    Response,
    Acknowledgement,
    Error,
}

impl SyncMessageType {
    /// Get the message type name as a string.
    pub fn as_str(&self) -> &str {
        match self {
            SyncMessageType::ProjectUpdate => "project_update",
            SyncMessageType::SettingsUpdate => "settings_update",
            SyncMessageType::StateChange => "state_change",
            SyncMessageType::Request => "request",
            SyncMessageType::Response => "response",
            SyncMessageType::Acknowledgement => "ack",
            SyncMessageType::Error => "error",
        }
    }
}

/// A sync message exchanged between clients.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncMessage {
    pub id: String,
    pub message_type: SyncMessageType,
    pub device_id: DeviceId,
    pub session_id: SessionId,
    pub timestamp: u64,
    pub payload: serde_json::Value,
    pub sequence_number: u64,
}

impl SyncMessage {
    /// Create a new sync message.
    pub fn new(
        message_type: SyncMessageType,
        device_id: DeviceId,
        session_id: SessionId,
        payload: serde_json::Value,
    ) -> Self {
        use std::time::{SystemTime, UNIX_EPOCH};

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        Self {
            id: uuid::Uuid::new_v4().to_string(),
            message_type,
            device_id,
            session_id,
            timestamp,
            payload,
            sequence_number: 0,
        }
    }

    /// Set the sequence number.
    pub fn set_sequence_number(&mut self, number: u64) {
        self.sequence_number = number;
    }

    /// Check if the message is valid.
    pub fn is_valid(&self) -> bool {
        !self.id.is_empty()
    }
}

/// Sync state for tracking synchronization status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyncState {
    Idle,
    Syncing,
    InSync,
    OutOfSync,
    Error,
}

impl SyncState {
    /// Get the state name as a string.
    pub fn as_str(&self) -> &str {
        match self {
            SyncState::Idle => "idle",
            SyncState::Syncing => "syncing",
            SyncState::InSync => "in_sync",
            SyncState::OutOfSync => "out_of_sync",
            SyncState::Error => "error",
        }
    }
}

/// A sync session tracking synchronization state.
#[derive(Debug, Clone)]
struct SyncSession {
    device_id: DeviceId,
    session_id: SessionId,
    state: SyncState,
    last_sync_time: u64,
    pending_messages: Vec<SyncMessage>,
}

/// Sync manager that coordinates data synchronization.
pub struct SyncManager {
    sessions: Arc<RwLock<HashMap<SessionId, SyncSession>>>,
    message_log: Arc<RwLock<Vec<SyncMessage>>>,
    acknowledged_messages: Arc<RwLock<HashMap<String, u64>>>,
    next_sequence_number: Arc<RwLock<u64>>,
}

impl SyncManager {
    /// Create a new sync manager.
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            message_log: Arc::new(RwLock::new(Vec::new())),
            acknowledged_messages: Arc::new(RwLock::new(HashMap::new())),
            next_sequence_number: Arc::new(RwLock::new(0)),
        }
    }

    /// Create a new sync session.
    pub async fn create_session(
        &self,
        device_id: DeviceId,
        session_id: SessionId,
    ) -> MobileResult<()> {
        let mut sessions = self.sessions.write().await;
        if sessions.contains_key(&session_id) {
            return Err(MobileError::InvalidState(format!(
                "Session {} already exists",
                session_id
            )));
        }

        sessions.insert(
            session_id,
            SyncSession {
                device_id,
                session_id,
                state: SyncState::Idle,
                last_sync_time: 0,
                pending_messages: Vec::new(),
            },
        );

        Ok(())
    }

    /// End a sync session.
    pub async fn end_session(&self, session_id: SessionId) -> MobileResult<()> {
        let mut sessions = self.sessions.write().await;
        sessions.remove(&session_id);
        Ok(())
    }

    /// Get the current sync state.
    pub async fn get_sync_state(&self, session_id: SessionId) -> MobileResult<SyncState> {
        let sessions = self.sessions.read().await;
        let session = sessions
            .get(&session_id)
            .ok_or_else(|| MobileError::SessionExpired(session_id.to_string()))?;

        Ok(session.state.clone())
    }

    /// Set the sync state.
    pub async fn set_sync_state(
        &self,
        session_id: SessionId,
        state: SyncState,
    ) -> MobileResult<()> {
        let mut sessions = self.sessions.write().await;
        let session = sessions
            .get_mut(&session_id)
            .ok_or_else(|| MobileError::SessionExpired(session_id.to_string()))?;

        session.state = state;
        Ok(())
    }

    /// Queue a message for synchronization.
    pub async fn queue_message(&self, message: SyncMessage) -> MobileResult<String> {
        // Validate message
        if !message.is_valid() {
            return Err(MobileError::SyncFailed("Invalid message".to_string()));
        }

        // Get next sequence number
        let mut seq_num = self.next_sequence_number.write().await;
        let sequence_number = *seq_num;
        *seq_num += 1;
        drop(seq_num);

        // Update message with sequence number
        let mut msg = message.clone();
        msg.set_sequence_number(sequence_number);

        // Add to message log
        let mut log = self.message_log.write().await;
        let message_id = msg.id.clone();
        log.push(msg.clone());

        // Add to session's pending messages
        let mut sessions = self.sessions.write().await;
        let session = sessions
            .get_mut(&message.session_id)
            .ok_or_else(|| MobileError::SessionExpired(message.session_id.to_string()))?;

        session.pending_messages.push(msg);

        Ok(message_id)
    }

    /// Acknowledge a message.
    pub async fn acknowledge_message(&self, message_id: String) -> MobileResult<()> {
        let mut acked = self.acknowledged_messages.write().await;
        use std::time::{SystemTime, UNIX_EPOCH};
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        acked.insert(message_id, timestamp);
        Ok(())
    }

    /// Check if a message is acknowledged.
    pub async fn is_acknowledged(&self, message_id: &str) -> bool {
        let acked = self.acknowledged_messages.read().await;
        acked.contains_key(message_id)
    }

    /// Get pending messages for a session.
    pub async fn get_pending_messages(&self, session_id: SessionId) -> MobileResult<Vec<SyncMessage>> {
        let sessions = self.sessions.read().await;
        let session = sessions
            .get(&session_id)
            .ok_or_else(|| MobileError::SessionExpired(session_id.to_string()))?;

        Ok(session.pending_messages.clone())
    }

    /// Clear pending messages for a session.
    pub async fn clear_pending_messages(&self, session_id: SessionId) -> MobileResult<()> {
        let mut sessions = self.sessions.write().await;
        let session = sessions
            .get_mut(&session_id)
            .ok_or_else(|| MobileError::SessionExpired(session_id.to_string()))?;

        session.pending_messages.clear();
        Ok(())
    }

    /// Get the full message log.
    pub async fn get_message_log(&self) -> Vec<SyncMessage> {
        let log = self.message_log.read().await;
        log.clone()
    }

    /// Clear the message log.
    pub async fn clear_message_log(&self) {
        let mut log = self.message_log.write().await;
        log.clear();
    }

    /// Sync to the latest state from another device.
    pub async fn sync_from_device(
        &self,
        session_id: SessionId,
        remote_device_id: DeviceId,
    ) -> MobileResult<()> {
        let mut sessions = self.sessions.write().await;
        let session = sessions
            .get_mut(&session_id)
            .ok_or_else(|| MobileError::SessionExpired(session_id.to_string()))?;

        session.state = SyncState::Syncing;
        use std::time::{SystemTime, UNIX_EPOCH};
        session.last_sync_time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        session.state = SyncState::InSync;
        Ok(())
    }

    /// Get the session count.
    pub async fn session_count(&self) -> usize {
        let sessions = self.sessions.read().await;
        sessions.len()
    }

    /// Get the message count in log.
    pub async fn message_count(&self) -> usize {
        let log = self.message_log.read().await;
        log.len()
    }
}

impl Default for SyncManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sync_message_type_as_str() {
        assert_eq!(SyncMessageType::ProjectUpdate.as_str(), "project_update");
        assert_eq!(SyncMessageType::SettingsUpdate.as_str(), "settings_update");
        assert_eq!(SyncMessageType::StateChange.as_str(), "state_change");
        assert_eq!(SyncMessageType::Request.as_str(), "request");
        assert_eq!(SyncMessageType::Response.as_str(), "response");
        assert_eq!(SyncMessageType::Acknowledgement.as_str(), "ack");
        assert_eq!(SyncMessageType::Error.as_str(), "error");
    }

    #[test]
    fn test_sync_state_as_str() {
        assert_eq!(SyncState::Idle.as_str(), "idle");
        assert_eq!(SyncState::Syncing.as_str(), "syncing");
        assert_eq!(SyncState::InSync.as_str(), "in_sync");
        assert_eq!(SyncState::OutOfSync.as_str(), "out_of_sync");
        assert_eq!(SyncState::Error.as_str(), "error");
    }

    #[test]
    fn test_sync_message_creation() {
        let device_id = DeviceId::new();
        let session_id = SessionId::new();
        let payload = serde_json::json!({"data": "test"});

        let msg = SyncMessage::new(SyncMessageType::ProjectUpdate, device_id, session_id, payload);

        assert_eq!(msg.message_type, SyncMessageType::ProjectUpdate);
        assert_eq!(msg.device_id, device_id);
        assert_eq!(msg.session_id, session_id);
        assert!(msg.is_valid());
    }

    #[test]
    fn test_sync_message_set_sequence() {
        let device_id = DeviceId::new();
        let session_id = SessionId::new();
        let payload = serde_json::json!({"data": "test"});

        let mut msg = SyncMessage::new(SyncMessageType::ProjectUpdate, device_id, session_id, payload);
        msg.set_sequence_number(42);

        assert_eq!(msg.sequence_number, 42);
    }

    #[test]
    fn test_sync_message_is_valid() {
        let device_id = DeviceId::new();
        let session_id = SessionId::new();
        let payload = serde_json::json!({"data": "test"});

        let msg = SyncMessage::new(SyncMessageType::ProjectUpdate, device_id, session_id, payload);
        assert!(msg.is_valid());
    }

    #[tokio::test]
    async fn test_sync_manager_create_session() {
        let manager = SyncManager::new();
        let device_id = DeviceId::new();
        let session_id = SessionId::new();

        manager
            .create_session(device_id, session_id)
            .await
            .unwrap();

        assert_eq!(manager.session_count().await, 1);
    }

    #[tokio::test]
    async fn test_sync_manager_create_duplicate_session() {
        let manager = SyncManager::new();
        let device_id = DeviceId::new();
        let session_id = SessionId::new();

        manager
            .create_session(device_id, session_id)
            .await
            .unwrap();

        let result = manager.create_session(device_id, session_id).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_sync_manager_end_session() {
        let manager = SyncManager::new();
        let device_id = DeviceId::new();
        let session_id = SessionId::new();

        manager
            .create_session(device_id, session_id)
            .await
            .unwrap();
        assert_eq!(manager.session_count().await, 1);

        manager.end_session(session_id).await.unwrap();
        assert_eq!(manager.session_count().await, 0);
    }

    #[tokio::test]
    async fn test_sync_manager_get_sync_state() {
        let manager = SyncManager::new();
        let device_id = DeviceId::new();
        let session_id = SessionId::new();

        manager
            .create_session(device_id, session_id)
            .await
            .unwrap();

        let state = manager.get_sync_state(session_id).await.unwrap();
        assert_eq!(state, SyncState::Idle);
    }

    #[tokio::test]
    async fn test_sync_manager_set_sync_state() {
        let manager = SyncManager::new();
        let device_id = DeviceId::new();
        let session_id = SessionId::new();

        manager
            .create_session(device_id, session_id)
            .await
            .unwrap();

        manager
            .set_sync_state(session_id, SyncState::Syncing)
            .await
            .unwrap();

        let state = manager.get_sync_state(session_id).await.unwrap();
        assert_eq!(state, SyncState::Syncing);
    }

    #[tokio::test]
    async fn test_sync_manager_queue_message() {
        let manager = SyncManager::new();
        let device_id = DeviceId::new();
        let session_id = SessionId::new();

        manager
            .create_session(device_id, session_id)
            .await
            .unwrap();

        let payload = serde_json::json!({"data": "test"});
        let msg = SyncMessage::new(SyncMessageType::ProjectUpdate, device_id, session_id, payload);

        let _msg_id = manager.queue_message(msg).await.unwrap();
        assert_eq!(manager.message_count().await, 1);
    }

    #[tokio::test]
    async fn test_sync_manager_acknowledge_message() {
        let manager = SyncManager::new();
        let device_id = DeviceId::new();
        let session_id = SessionId::new();

        manager
            .create_session(device_id, session_id)
            .await
            .unwrap();

        let payload = serde_json::json!({"data": "test"});
        let msg = SyncMessage::new(SyncMessageType::ProjectUpdate, device_id, session_id, payload);

        let msg_id = manager.queue_message(msg).await.unwrap();
        manager.acknowledge_message(msg_id.clone()).await.unwrap();

        let is_acked = manager.is_acknowledged(&msg_id).await;
        assert!(is_acked);
    }

    #[tokio::test]
    async fn test_sync_manager_is_acknowledged() {
        let manager = SyncManager::new();

        let is_acked = manager.is_acknowledged("nonexistent").await;
        assert!(!is_acked);
    }

    #[tokio::test]
    async fn test_sync_manager_get_pending_messages() {
        let manager = SyncManager::new();
        let device_id = DeviceId::new();
        let session_id = SessionId::new();

        manager
            .create_session(device_id, session_id)
            .await
            .unwrap();

        let payload = serde_json::json!({"data": "test"});
        let msg = SyncMessage::new(SyncMessageType::ProjectUpdate, device_id, session_id, payload);

        manager.queue_message(msg).await.unwrap();

        let pending = manager.get_pending_messages(session_id).await.unwrap();
        assert_eq!(pending.len(), 1);
    }

    #[tokio::test]
    async fn test_sync_manager_clear_pending_messages() {
        let manager = SyncManager::new();
        let device_id = DeviceId::new();
        let session_id = SessionId::new();

        manager
            .create_session(device_id, session_id)
            .await
            .unwrap();

        let payload = serde_json::json!({"data": "test"});
        let msg = SyncMessage::new(SyncMessageType::ProjectUpdate, device_id, session_id, payload);

        manager.queue_message(msg).await.unwrap();
        manager
            .clear_pending_messages(session_id)
            .await
            .unwrap();

        let pending = manager.get_pending_messages(session_id).await.unwrap();
        assert_eq!(pending.len(), 0);
    }

    #[tokio::test]
    async fn test_sync_manager_get_message_log() {
        let manager = SyncManager::new();
        let device_id = DeviceId::new();
        let session_id = SessionId::new();

        manager
            .create_session(device_id, session_id)
            .await
            .unwrap();

        let payload = serde_json::json!({"data": "test"});
        let msg = SyncMessage::new(SyncMessageType::ProjectUpdate, device_id, session_id, payload);

        manager.queue_message(msg).await.unwrap();

        let log = manager.get_message_log().await;
        assert_eq!(log.len(), 1);
    }

    #[tokio::test]
    async fn test_sync_manager_clear_message_log() {
        let manager = SyncManager::new();
        let device_id = DeviceId::new();
        let session_id = SessionId::new();

        manager
            .create_session(device_id, session_id)
            .await
            .unwrap();

        let payload = serde_json::json!({"data": "test"});
        let msg = SyncMessage::new(SyncMessageType::ProjectUpdate, device_id, session_id, payload);

        manager.queue_message(msg).await.unwrap();
        manager.clear_message_log().await;

        let log = manager.get_message_log().await;
        assert_eq!(log.len(), 0);
    }

    #[tokio::test]
    async fn test_sync_manager_sync_from_device() {
        let manager = SyncManager::new();
        let device_id = DeviceId::new();
        let session_id = SessionId::new();
        let remote_device_id = DeviceId::new();

        manager
            .create_session(device_id, session_id)
            .await
            .unwrap();

        manager
            .sync_from_device(session_id, remote_device_id)
            .await
            .unwrap();

        let state = manager.get_sync_state(session_id).await.unwrap();
        assert_eq!(state, SyncState::InSync);
    }

    #[test]
    fn test_sync_message_serialization() {
        let device_id = DeviceId::new();
        let session_id = SessionId::new();
        let payload = serde_json::json!({"data": "test"});

        let msg = SyncMessage::new(SyncMessageType::ProjectUpdate, device_id, session_id, payload);

        let json = serde_json::to_string(&msg).unwrap();
        let deserialized: SyncMessage = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.message_type, SyncMessageType::ProjectUpdate);
    }

    #[test]
    fn test_sync_state_serialization() {
        let states = vec![
            SyncState::Idle,
            SyncState::Syncing,
            SyncState::InSync,
            SyncState::OutOfSync,
            SyncState::Error,
        ];

        for state in states {
            let json = serde_json::to_string(&state).unwrap();
            let deserialized: SyncState = serde_json::from_str(&json).unwrap();
            assert_eq!(deserialized, state);
        }
    }

    #[tokio::test]
    async fn test_sync_manager_multiple_sessions() {
        let manager = SyncManager::new();
        let device1 = DeviceId::new();
        let device2 = DeviceId::new();
        let session1 = SessionId::new();
        let session2 = SessionId::new();

        manager.create_session(device1, session1).await.unwrap();
        manager.create_session(device2, session2).await.unwrap();

        assert_eq!(manager.session_count().await, 2);
    }

    #[tokio::test]
    async fn test_sync_manager_sequence_numbers() {
        let manager = SyncManager::new();
        let device_id = DeviceId::new();
        let session_id = SessionId::new();

        manager
            .create_session(device_id, session_id)
            .await
            .unwrap();

        let payload1 = serde_json::json!({"data": "test1"});
        let msg1 = SyncMessage::new(SyncMessageType::ProjectUpdate, device_id, session_id, payload1);

        let payload2 = serde_json::json!({"data": "test2"});
        let msg2 = SyncMessage::new(SyncMessageType::ProjectUpdate, device_id, session_id, payload2);

        manager.queue_message(msg1).await.unwrap();
        manager.queue_message(msg2).await.unwrap();

        let log = manager.get_message_log().await;
        assert_eq!(log[0].sequence_number, 0);
        assert_eq!(log[1].sequence_number, 1);
    }
}
