//! Studio pipeline and asset management system for KORE Studio.
//!
//! This crate provides the core infrastructure for professional production workflows:
//! - Asset browser with metadata, search, and tagging
//! - Shot tracking and status management
//! - Version control and change history
//! - Production tracking and crew scheduling
//!
//! # Week 2-3 Core Implementation
//! - Asset browser with metadata and search
//! - Shot tracker with status dashboard
//! - Version history system
//! - Production tracking basics
//!
//! # Week 4-5 Advanced Features
//! - Version rollback and history browser
//! - USD import/export integration
//! - Advanced production tracking
//!
//! # Week 6 Polish
//! - Performance optimization for 1000+ shot projects
//! - Full integration testing
//! - Production pipeline documentation

pub mod asset;
pub mod shot;
pub mod version;
pub mod production;
pub mod error;

pub use asset::{AssetBrowser, AssetMetadata, AssetTag, AssetSearch};
pub use shot::{ShotTracker, ShotStatus, ShotMetadata, DeliveryStatus};
pub use version::{VersionManager, ChangeLog, VersionEntry};
pub use production::{ProductionTracker, CrewInfo, Schedule};
pub use error::{PipelineError, PipelineResult};

/// Pipeline system version
pub const VERSION: &str = "0.1.0";

/// Initialize the pipeline system for a project
pub fn init_pipeline() -> PipelineResult<()> {
    tracing::info!("Initializing KORE Studio production pipeline v{}", VERSION);
    Ok(())
}
