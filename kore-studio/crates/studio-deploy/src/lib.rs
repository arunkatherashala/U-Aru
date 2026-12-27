//! Studio Deploy - Deployment System for KORE Studio
//!
//! Provides comprehensive deployment management including releases, versioning,
//! updates, and rollback capabilities.

pub mod error;
pub mod releases;
pub mod versioning;
pub mod updates;
pub mod rollback;

pub use error::{DeployError, Result};
pub use releases::{Release, ReleaseManager};
pub use versioning::{Version, VersionManager};
pub use updates::{UpdateManager, UpdateStrategy};
pub use rollback::{RollbackManager, RollbackPoint};

#[cfg(test)]
mod tests;
