pub mod asset_management;
pub mod shot_tracking;
pub mod production;
pub mod export;

// Re-export main types
pub use asset_management::{
    AssetManager, AssetMetadata, AssetType, AssetVersion,
};
pub use shot_tracking::{
    ShotTracker, Shot, ShotStatus, Priority, ShotSchedule,
};
pub use production::{
    ProductionManager, CrewMember, CrewRole, Availability,
    Resource, ResourceType, ProductionSchedule, ProductionPhase,
};
pub use export::{
    ExportManager, ExportJob, ExportPackage, ExportFormat,
    ExportStatus, ExportSettings, QualityPreset,
};

/// Version info
pub const VERSION: &str = "0.1.0";
pub const PACKAGE_NAME: &str = "studio-pipeline-advanced";
