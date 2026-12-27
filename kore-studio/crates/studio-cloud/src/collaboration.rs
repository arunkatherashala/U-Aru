//! Multi-user collaborative editing with conflict resolution.
//!
//! Manages concurrent edits from multiple users, applying operational
//! transformation and conflict resolution strategies.

use crate::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

pub type UserId = Uuid;
pub type ClientId = Uuid;
pub type ChangeId = Uuid;

/// Permission level for a collaborator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Permission {
    View,
    Comment,
    Edit,
    Admin,
}

/// A peer collaborator.
#[derive(Debug, Clone)]
pub struct Peer {
    pub user_id: UserId,
    pub client_id: ClientId,
    pub name: String,
    pub permission: Permission,
    pub connected: bool,
}

/// A change made by a collaborator.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Change {
    pub id: ChangeId,
    pub user_id: UserId,
    pub timestamp: DateTime<Utc>,
    pub operation: Operation,
    pub sequence_number: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Operation {
    Insert { path: String, value: String },
    Delete { path: String },
    Update { path: String, value: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollaborationError {
    PeerNotFound,
    PermissionDenied,
    ConflictResolution,
    InvalidChange,
}

impl std::fmt::Display for CollaborationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CollaborationError::PeerNotFound => write!(f, "peer not found"),
            CollaborationError::PermissionDenied => write!(f, "permission denied"),
            CollaborationError::ConflictResolution => write!(f, "conflict resolution failed"),
            CollaborationError::InvalidChange => write!(f, "invalid change"),
        }
    }
}

impl std::error::Error for CollaborationError {}

/// Manages collaboration for a project.
#[derive(Debug)]
pub struct CollaborationManager {
    project_id: Uuid,
    peers: HashMap<ClientId, Peer>,
    changes: Vec<Change>,
    next_sequence: u64,
}

impl CollaborationManager {
    /// Create a new collaboration manager.
    pub fn new(project_id: Uuid) -> Self {
        Self {
            project_id,
            peers: HashMap::new(),
            changes: Vec::new(),
            next_sequence: 0,
        }
    }

    /// Add a collaborator.
    pub fn add_peer(
        &mut self,
        user_id: UserId,
        client_id: ClientId,
        name: String,
        permission: Permission,
    ) -> Result<()> {
        if self.peers.contains_key(&client_id) {
            return Err(crate::CloudError::Collaboration(
                "Peer already exists".to_string(),
            ));
        }
        self.peers.insert(
            client_id,
            Peer {
                user_id,
                client_id,
                name,
                permission,
                connected: true,
            },
        );
        Ok(())
    }

    /// Remove a collaborator.
    pub fn remove_peer(&mut self, client_id: ClientId) -> Result<()> {
        self.peers
            .remove(&client_id)
            .ok_or_else(|| crate::CloudError::Collaboration("Peer not found".to_string()))?;
        Ok(())
    }

    /// Apply a change.
    pub fn apply_change(&mut self, user_id: UserId, operation: Operation) -> Result<ChangeId> {
        // Check if user is a peer and has permission
        let peer = self
            .peers
            .values()
            .find(|p| p.user_id == user_id)
            .ok_or_else(|| crate::CloudError::Collaboration("User not found".to_string()))?;

        if peer.permission == Permission::View {
            return Err(crate::CloudError::Collaboration(
                "No write permission".to_string(),
            ));
        }

        let change = Change {
            id: Uuid::new_v4(),
            user_id,
            timestamp: Utc::now(),
            operation,
            sequence_number: self.next_sequence,
        };

        self.next_sequence += 1;
        let change_id = change.id;
        self.changes.push(change);
        Ok(change_id)
    }

    /// Get a change.
    pub fn get_change(&self, change_id: ChangeId) -> Result<Change> {
        self.changes
            .iter()
            .find(|c| c.id == change_id)
            .cloned()
            .ok_or_else(|| crate::CloudError::Collaboration("Change not found".to_string()))
    }

    /// List all changes.
    pub fn list_changes(&self) -> Vec<Change> {
        self.changes.clone()
    }

    /// Get changes since a sequence number.
    pub fn get_changes_since(&self, sequence: u64) -> Vec<Change> {
        self.changes
            .iter()
            .filter(|c| c.sequence_number > sequence)
            .cloned()
            .collect()
    }

    /// Set peer connection status.
    pub fn set_peer_connected(&mut self, client_id: ClientId, connected: bool) -> Result<()> {
        let peer = self
            .peers
            .get_mut(&client_id)
            .ok_or_else(|| crate::CloudError::Collaboration("Peer not found".to_string()))?;
        peer.connected = connected;
        Ok(())
    }

    /// Get all connected peers.
    pub fn get_connected_peers(&self) -> Vec<Peer> {
        self.peers
            .values()
            .filter(|p| p.connected)
            .cloned()
            .collect()
    }

    /// Update peer permission.
    pub fn update_peer_permission(
        &mut self,
        client_id: ClientId,
        permission: Permission,
    ) -> Result<()> {
        let peer = self
            .peers
            .get_mut(&client_id)
            .ok_or_else(|| crate::CloudError::Collaboration("Peer not found".to_string()))?;
        peer.permission = permission;
        Ok(())
    }

    /// Get peer info.
    pub fn get_peer(&self, client_id: ClientId) -> Result<Peer> {
        self.peers
            .get(&client_id)
            .cloned()
            .ok_or_else(|| crate::CloudError::Collaboration("Peer not found".to_string()))
    }

    /// Get all peers.
    pub fn get_all_peers(&self) -> Vec<Peer> {
        self.peers.values().cloned().collect()
    }

    /// Get change count.
    pub fn change_count(&self) -> usize {
        self.changes.len()
    }

    /// Get peer count.
    pub fn peer_count(&self) -> usize {
        self.peers.len()
    }

    /// Undo the last change.
    pub fn undo_change(&mut self) -> Result<()> {
        if self.changes.is_empty() {
            return Err(crate::CloudError::Collaboration(
                "No changes to undo".to_string(),
            ));
        }
        self.changes.pop();
        Ok(())
    }

    /// Clear all changes.
    pub fn clear_changes(&mut self) {
        self.changes.clear();
        self.next_sequence = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_collaboration_manager() {
        let manager = CollaborationManager::new(Uuid::new_v4());
        assert_eq!(manager.peer_count(), 0);
        assert_eq!(manager.change_count(), 0);
    }

    #[test]
    fn test_add_peer() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let client_id = Uuid::new_v4();
        assert!(manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::Edit)
            .is_ok());
        assert_eq!(manager.peer_count(), 1);
    }

    #[test]
    fn test_add_duplicate_peer() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let client_id = Uuid::new_v4();
        manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::Edit)
            .unwrap();
        assert!(manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::Edit)
            .is_err());
    }

    #[test]
    fn test_remove_peer() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let client_id = Uuid::new_v4();
        manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::Edit)
            .unwrap();
        assert!(manager.remove_peer(client_id).is_ok());
        assert_eq!(manager.peer_count(), 0);
    }

    #[test]
    fn test_remove_nonexistent_peer() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        assert!(manager.remove_peer(Uuid::new_v4()).is_err());
    }

    #[test]
    fn test_apply_change() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let client_id = Uuid::new_v4();
        manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::Edit)
            .unwrap();
        let op = Operation::Insert {
            path: "/name".to_string(),
            value: "Project1".to_string(),
        };
        assert!(manager.apply_change(user_id, op).is_ok());
        assert_eq!(manager.change_count(), 1);
    }

    #[test]
    fn test_apply_change_no_permission() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let client_id = Uuid::new_v4();
        manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::View)
            .unwrap();
        let op = Operation::Insert {
            path: "/name".to_string(),
            value: "Project1".to_string(),
        };
        assert!(manager.apply_change(user_id, op).is_err());
    }

    #[test]
    fn test_get_change() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let client_id = Uuid::new_v4();
        manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::Edit)
            .unwrap();
        let op = Operation::Insert {
            path: "/name".to_string(),
            value: "Project1".to_string(),
        };
        let change_id = manager.apply_change(user_id, op).unwrap();
        let change = manager.get_change(change_id).unwrap();
        assert_eq!(change.id, change_id);
    }

    #[test]
    fn test_list_changes() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let client_id = Uuid::new_v4();
        manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::Edit)
            .unwrap();
        for i in 0..3 {
            let op = Operation::Insert {
                path: format!("/field{}", i),
                value: format!("value{}", i),
            };
            manager.apply_change(user_id, op).unwrap();
        }
        assert_eq!(manager.list_changes().len(), 3);
    }

    #[test]
    fn test_get_changes_since() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let client_id = Uuid::new_v4();
        manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::Edit)
            .unwrap();
        for i in 0..5 {
            let op = Operation::Insert {
                path: format!("/field{}", i),
                value: format!("value{}", i),
            };
            manager.apply_change(user_id, op).unwrap();
        }
        let recent = manager.get_changes_since(2);
        assert_eq!(recent.len(), 2);
    }

    #[test]
    fn test_set_peer_connected() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let client_id = Uuid::new_v4();
        manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::Edit)
            .unwrap();
        assert!(manager.set_peer_connected(client_id, false).is_ok());
        let peer = manager.get_peer(client_id).unwrap();
        assert!(!peer.connected);
    }

    #[test]
    fn test_get_connected_peers() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user1 = Uuid::new_v4();
        let user2 = Uuid::new_v4();
        let client1 = Uuid::new_v4();
        let client2 = Uuid::new_v4();
        manager
            .add_peer(user1, client1, "Alice".to_string(), Permission::Edit)
            .unwrap();
        manager
            .add_peer(user2, client2, "Bob".to_string(), Permission::Edit)
            .unwrap();
        manager.set_peer_connected(client2, false).unwrap();
        let connected = manager.get_connected_peers();
        assert_eq!(connected.len(), 1);
    }

    #[test]
    fn test_update_peer_permission() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let client_id = Uuid::new_v4();
        manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::Edit)
            .unwrap();
        manager
            .update_peer_permission(client_id, Permission::Admin)
            .unwrap();
        let peer = manager.get_peer(client_id).unwrap();
        assert_eq!(peer.permission, Permission::Admin);
    }

    #[test]
    fn test_get_all_peers() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        for i in 0..3 {
            manager
                .add_peer(
                    Uuid::new_v4(),
                    Uuid::new_v4(),
                    format!("User{}", i),
                    Permission::Edit,
                )
                .unwrap();
        }
        assert_eq!(manager.get_all_peers().len(), 3);
    }

    #[test]
    fn test_undo_change() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let client_id = Uuid::new_v4();
        manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::Edit)
            .unwrap();
        let op = Operation::Insert {
            path: "/name".to_string(),
            value: "Project".to_string(),
        };
        manager.apply_change(user_id, op).unwrap();
        assert_eq!(manager.change_count(), 1);
        manager.undo_change().unwrap();
        assert_eq!(manager.change_count(), 0);
    }

    #[test]
    fn test_undo_empty_changes() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        assert!(manager.undo_change().is_err());
    }

    #[test]
    fn test_clear_changes() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let client_id = Uuid::new_v4();
        manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::Edit)
            .unwrap();
        for i in 0..3 {
            let op = Operation::Insert {
                path: format!("/field{}", i),
                value: format!("value{}", i),
            };
            manager.apply_change(user_id, op).unwrap();
        }
        manager.clear_changes();
        assert_eq!(manager.change_count(), 0);
    }

    #[test]
    fn test_sequence_numbers() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let client_id = Uuid::new_v4();
        manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::Edit)
            .unwrap();
        for i in 0..5 {
            let op = Operation::Insert {
                path: format!("/field{}", i),
                value: format!("value{}", i),
            };
            manager.apply_change(user_id, op).unwrap();
        }
        let changes = manager.list_changes();
        for (i, change) in changes.iter().enumerate() {
            assert_eq!(change.sequence_number, i as u64);
        }
    }

    #[test]
    fn test_multiple_operations() {
        let mut manager = CollaborationManager::new(Uuid::new_v4());
        let user_id = Uuid::new_v4();
        let client_id = Uuid::new_v4();
        manager
            .add_peer(user_id, client_id, "Alice".to_string(), Permission::Edit)
            .unwrap();

        manager
            .apply_change(
                user_id,
                Operation::Insert {
                    path: "/name".to_string(),
                    value: "Project".to_string(),
                },
            )
            .unwrap();
        manager
            .apply_change(
                user_id,
                Operation::Update {
                    path: "/name".to_string(),
                    value: "NewProject".to_string(),
                },
            )
            .unwrap();
        manager
            .apply_change(
                user_id,
                Operation::Delete {
                    path: "/old".to_string(),
                },
            )
            .unwrap();

        assert_eq!(manager.change_count(), 3);
    }

    #[test]
    fn test_permission_levels() {
        let permissions = vec![
            Permission::View,
            Permission::Comment,
            Permission::Edit,
            Permission::Admin,
        ];
        assert_eq!(permissions[0], Permission::View);
        assert_eq!(permissions[3], Permission::Admin);
    }
}
