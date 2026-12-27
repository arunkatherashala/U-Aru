//! Real-time project synchronization across multiple clients.
//!
//! The sync module coordinates updates between clients, ensuring consistent
//! state across all connected editors.

use crate::{CloudError, Result};
use std::collections::HashMap;
use uuid::Uuid;

/// Represents the synchronization state of a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncState {
    Idle,
    Syncing,
    Synced,
    OutOfSync,
    Error,
}

/// Manages synchronization of a project across multiple clients.
#[derive(Debug, Clone)]
pub struct SyncManager {
    project_id: Uuid,
    clients: HashMap<Uuid, ClientSyncState>,
    version: u64,
}

#[derive(Debug, Clone)]
struct ClientSyncState {
    client_id: Uuid,
    last_sync_version: u64,
    state: SyncState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncError {
    ClientNotFound,
    VersionConflict,
    InvalidUpdate,
}

impl SyncManager {
    /// Create a new sync manager for a project.
    pub fn new(project_id: Uuid) -> Self {
        Self {
            project_id,
            clients: HashMap::new(),
            version: 0,
        }
    }

    /// Register a client for synchronization.
    pub fn register_client(&mut self, client_id: Uuid) -> Result<()> {
        if self.clients.contains_key(&client_id) {
            return Err(CloudError::InvalidState(
                "Client already registered".to_string(),
            ));
        }
        self.clients.insert(
            client_id,
            ClientSyncState {
                client_id,
                last_sync_version: 0,
                state: SyncState::Idle,
            },
        );
        Ok(())
    }

    /// Unregister a client.
    pub fn unregister_client(&mut self, client_id: Uuid) -> Result<()> {
        self.clients
            .remove(&client_id)
            .ok_or_else(|| CloudError::InvalidState("Client not found".to_string()))?;
        Ok(())
    }

    /// Begin synchronization for a client.
    pub fn start_sync(&mut self, client_id: Uuid) -> Result<()> {
        let client = self
            .clients
            .get_mut(&client_id)
            .ok_or_else(|| CloudError::Sync("Client not found".to_string()))?;
        client.state = SyncState::Syncing;
        Ok(())
    }

    /// Complete synchronization for a client.
    pub fn complete_sync(&mut self, client_id: Uuid, new_version: u64) -> Result<()> {
        let client = self
            .clients
            .get_mut(&client_id)
            .ok_or_else(|| CloudError::Sync("Client not found".to_string()))?;

        if new_version < self.version {
            return Err(CloudError::Sync(
                "Cannot sync to older version".to_string(),
            ));
        }

        client.last_sync_version = new_version;
        client.state = SyncState::Synced;
        self.version = self.version.max(new_version);
        Ok(())
    }

    /// Get the current sync state of a client.
    pub fn get_state(&self, client_id: Uuid) -> Result<SyncState> {
        self.clients
            .get(&client_id)
            .map(|c| c.state)
            .ok_or_else(|| CloudError::Sync("Client not found".to_string()))
    }

    /// Get all connected clients.
    pub fn get_clients(&self) -> Vec<Uuid> {
        self.clients.keys().copied().collect()
    }

    /// Get the current project version.
    pub fn get_version(&self) -> u64 {
        self.version
    }

    /// Get the number of synced clients.
    pub fn synced_client_count(&self) -> usize {
        self.clients
            .values()
            .filter(|c| c.state == SyncState::Synced)
            .count()
    }

    /// Mark a client as out of sync.
    pub fn mark_out_of_sync(&mut self, client_id: Uuid) -> Result<()> {
        let client = self
            .clients
            .get_mut(&client_id)
            .ok_or_else(|| CloudError::Sync("Client not found".to_string()))?;
        client.state = SyncState::OutOfSync;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_sync_manager() {
        let project_id = Uuid::new_v4();
        let manager = SyncManager::new(project_id);
        assert_eq!(manager.project_id, project_id);
        assert_eq!(manager.get_version(), 0);
        assert_eq!(manager.get_clients().len(), 0);
    }

    #[test]
    fn test_register_client() {
        let mut manager = SyncManager::new(Uuid::new_v4());
        let client_id = Uuid::new_v4();
        assert!(manager.register_client(client_id).is_ok());
        assert_eq!(manager.get_clients().len(), 1);
    }

    #[test]
    fn test_register_duplicate_client() {
        let mut manager = SyncManager::new(Uuid::new_v4());
        let client_id = Uuid::new_v4();
        assert!(manager.register_client(client_id).is_ok());
        assert!(manager.register_client(client_id).is_err());
    }

    #[test]
    fn test_unregister_client() {
        let mut manager = SyncManager::new(Uuid::new_v4());
        let client_id = Uuid::new_v4();
        manager.register_client(client_id).unwrap();
        assert!(manager.unregister_client(client_id).is_ok());
        assert_eq!(manager.get_clients().len(), 0);
    }

    #[test]
    fn test_unregister_nonexistent_client() {
        let mut manager = SyncManager::new(Uuid::new_v4());
        assert!(manager.unregister_client(Uuid::new_v4()).is_err());
    }

    #[test]
    fn test_start_sync() {
        let mut manager = SyncManager::new(Uuid::new_v4());
        let client_id = Uuid::new_v4();
        manager.register_client(client_id).unwrap();
        assert!(manager.start_sync(client_id).is_ok());
        assert_eq!(manager.get_state(client_id).unwrap(), SyncState::Syncing);
    }

    #[test]
    fn test_complete_sync() {
        let mut manager = SyncManager::new(Uuid::new_v4());
        let client_id = Uuid::new_v4();
        manager.register_client(client_id).unwrap();
        manager.start_sync(client_id).unwrap();
        assert!(manager.complete_sync(client_id, 1).is_ok());
        assert_eq!(manager.get_state(client_id).unwrap(), SyncState::Synced);
        assert_eq!(manager.get_version(), 1);
    }

    #[test]
    fn test_complete_sync_older_version() {
        let mut manager = SyncManager::new(Uuid::new_v4());
        let client_id = Uuid::new_v4();
        manager.register_client(client_id).unwrap();
        manager.complete_sync(client_id, 5).unwrap();
        assert!(manager.complete_sync(client_id, 3).is_err());
    }

    #[test]
    fn test_synced_client_count() {
        let mut manager = SyncManager::new(Uuid::new_v4());
        let c1 = Uuid::new_v4();
        let c2 = Uuid::new_v4();
        manager.register_client(c1).unwrap();
        manager.register_client(c2).unwrap();
        manager.complete_sync(c1, 1).unwrap();
        assert_eq!(manager.synced_client_count(), 1);
        manager.complete_sync(c2, 1).unwrap();
        assert_eq!(manager.synced_client_count(), 2);
    }

    #[test]
    fn test_mark_out_of_sync() {
        let mut manager = SyncManager::new(Uuid::new_v4());
        let client_id = Uuid::new_v4();
        manager.register_client(client_id).unwrap();
        manager.complete_sync(client_id, 1).unwrap();
        assert!(manager.mark_out_of_sync(client_id).is_ok());
        assert_eq!(
            manager.get_state(client_id).unwrap(),
            SyncState::OutOfSync
        );
    }

    #[test]
    fn test_multiple_clients_sync() {
        let mut manager = SyncManager::new(Uuid::new_v4());
        let clients: Vec<_> = (0..5).map(|_| Uuid::new_v4()).collect();
        for client in &clients {
            manager.register_client(*client).unwrap();
        }
        assert_eq!(manager.get_clients().len(), 5);
        for (i, client) in clients.iter().enumerate() {
            manager.start_sync(*client).unwrap();
            manager.complete_sync(*client, (i + 1) as u64).unwrap();
        }
        assert_eq!(manager.synced_client_count(), 5);
        assert_eq!(manager.get_version(), 5);
    }

    #[test]
    fn test_sync_nonexistent_client() {
        let mut manager = SyncManager::new(Uuid::new_v4());
        assert!(manager.start_sync(Uuid::new_v4()).is_err());
    }

    #[test]
    fn test_complete_sync_nonexistent_client() {
        let mut manager = SyncManager::new(Uuid::new_v4());
        assert!(manager.complete_sync(Uuid::new_v4(), 1).is_err());
    }

    #[test]
    fn test_get_state_nonexistent_client() {
        let manager = SyncManager::new(Uuid::new_v4());
        assert!(manager.get_state(Uuid::new_v4()).is_err());
    }

    #[test]
    fn test_version_monotonic_increase() {
        let mut manager = SyncManager::new(Uuid::new_v4());
        let client_id = Uuid::new_v4();
        manager.register_client(client_id).unwrap();
        for i in 1..=10 {
            manager.complete_sync(client_id, i).unwrap();
            assert_eq!(manager.get_version(), i);
        }
    }
}
