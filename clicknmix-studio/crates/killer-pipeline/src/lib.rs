//! ClickNMix Studio pipeline: editing, export, and asset management.
//!
//! Provides multicam editing, proxy workflows, export formats,
//! asset browsing, shot tracking, and USD round-trip capabilities.

pub mod multicam;
pub mod proxy;
pub mod export;
pub mod asset_browser;
pub mod shot_tracking;
pub mod usd;

pub use multicam::{Camera as CameraTrack, MulticamEditor, CameraSwitch};
pub use proxy::{ProxyCodec, ProxyWorkflow, ResolutionTier};
pub use export::{ExportFormat, ExportJob, Exporter};
pub use asset_browser::{AssetBrowser, AssetTag, SearchQuery};
pub use shot_tracking::{ShotDashboard, ShotStatus, Shot};
pub use usd::{UsdRoundTrip, UsdExporter, UsdImporter};
