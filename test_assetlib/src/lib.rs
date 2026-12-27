pub mod asset_browser;
pub mod asset_import;
pub mod library_management;
pub mod asset_packing;

// Re-export main types for convenience
pub use asset_browser::{Asset, AssetType, AssetBrowser, SearchQuery, Thumbnail, AssetStats};
pub use asset_import::{
    AssetImporter, ImportFormat, ImportOptions, ImportResult,
    GeometryData, MaterialData, AnimationData
};
pub use library_management::{
    LibraryManager, Version, AssetVersion, LibraryDependency,
    AssetMetadata, DependencyTree
};
pub use asset_packing::{
    AssetPacker, AssetPackage, CompressionType, PackageManifest,
    PackageEntry, PackageOperation, OperationType
};
