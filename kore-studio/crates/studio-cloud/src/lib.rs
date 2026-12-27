//! KORE Studio Cloud: Distributed collaboration, sync, backup, and streaming.
//!
//! This crate provides cloud infrastructure for KORE Studio projects:
//! * [`sync`] - Real-time project synchronization across clients
//! * [`backup`] - Automatic backup and versioning of project data
//! * [`collaboration`] - Multi-user collaborative editing with conflict resolution
//! * [`streaming`] - Efficient streaming of large assets and updates

pub mod backup;
pub mod collaboration;
pub mod streaming;
pub mod sync;

pub use backup::{BackupError, BackupManager, BackupPolicy, BackupStrategy};
pub use collaboration::{
    Change, ChangeId, ClientId, CollaborationError, CollaborationManager, Peer, Permission,
    UserId,
};
pub use streaming::{StreamChunk, StreamError, StreamManager, StreamStats};
pub use sync::{SyncError, SyncManager, SyncState};

/// Errors that can occur in cloud operations.
#[derive(Debug, Clone, PartialEq)]
pub enum CloudError {
    Sync(String),
    Backup(String),
    Collaboration(String),
    Streaming(String),
    InvalidState(String),
    NetworkError(String),
}

impl std::fmt::Display for CloudError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CloudError::Sync(msg) => write!(f, "sync error: {}", msg),
            CloudError::Backup(msg) => write!(f, "backup error: {}", msg),
            CloudError::Collaboration(msg) => write!(f, "collaboration error: {}", msg),
            CloudError::Streaming(msg) => write!(f, "streaming error: {}", msg),
            CloudError::InvalidState(msg) => write!(f, "invalid state: {}", msg),
            CloudError::NetworkError(msg) => write!(f, "network error: {}", msg),
        }
    }
}

impl std::error::Error for CloudError {}

pub type Result<T> = std::result::Result<T, CloudError>;
