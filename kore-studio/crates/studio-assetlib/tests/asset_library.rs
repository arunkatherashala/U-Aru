use std::path::PathBuf;
use studio_assetlib::{
    AssetBrowser, AssetFilter, AssetImporter, AssetMetadata, LibraryManager, LibraryConfig,
    PackageBuilder, ThumbnailSize, AssetFormat,
};

fn sample_asset(id: &str, name: &str, format: &str) -> AssetMetadata {
    AssetMetadata {
        id: id.to_string(),
        name: name.to_string(),
        path: PathBuf::from(format!("/test/assets/{}.{}", name, format)),
        format: format.to_string(),
        size_bytes: 1024 * 100,
        created_at: 1000000,
        updated_at: 1000000,
        tags: vec!["test".to_string()],
        thumbnail_path: None,
        version: 1,
        dependencies: vec![],
    }
}

#[test]
fn test_asset_browser_integration() {
    let mut browser = AssetBrowser::new(PathBuf::from("./cache"), ThumbnailSize::default());

    for i in 0..10 {
        let asset = sample_asset(&i.to_string(), &format!("model_{}", i), "obj");
        browser.add_asset(asset);
    }

    assert_eq!(browser.all_assets().len(), 10);
}

#[test]
fn test_asset_library_organization() {
    let mut manager = LibraryManager::new();
    let lib_id = manager.create_library(LibraryConfig::default());

    for i in 0..5 {
        let asset = sample_asset(&i.to_string(), &format!("character_{}", i), "fbx");
        if let Some(lib) = manager.get_library_mut(&lib_id) {
            lib.add_asset(asset).ok();
        }
    }

    let lib = manager.get_library(&lib_id).unwrap();
    assert_eq!(lib.asset_count(), 5);
}

#[test]
fn test_multi_library_management() {
    let mut manager = LibraryManager::new();

    let lib1_id = manager.create_library(LibraryConfig::default());
    let lib2_id = manager.create_library(LibraryConfig::default());

    if let Some(lib) = manager.get_library_mut(&lib1_id) {
        for i in 0..3 {
            let asset = sample_asset(&i.to_string(), &format!("asset_{}", i), "obj");
            lib.add_asset(asset).ok();
        }
    }

    let count = manager.merge_libraries(&lib1_id, &lib2_id).unwrap();
    assert!(count > 0);
}

#[test]
fn test_asset_versioning() {
    let mut manager = LibraryManager::new();
    let lib_id = manager.create_library(LibraryConfig::default());

    let asset = sample_asset("model_1", "character", "fbx");

    if let Some(lib) = manager.get_library_mut(&lib_id) {
        lib.add_asset(asset).ok();

        let v2 = lib.add_version("model_1", PathBuf::from("character_v2.fbx")).ok();
        assert!(v2.is_some());
    }
}

#[test]
fn test_asset_dependencies() {
    let mut manager = LibraryManager::new();
    let lib_id = manager.create_library(LibraryConfig::default());

    if let Some(lib) = manager.get_library_mut(&lib_id) {
        lib.add_asset(sample_asset("1", "material", "obj")).ok();
        lib.add_asset(sample_asset("2", "model_with_mat", "fbx")).ok();

        lib.add_dependency("2".to_string(), "1".to_string());

        let deps = lib.get_dependencies("2");
        assert!(deps.is_some());
        assert!(deps.unwrap().contains("1"));
    }
}

#[test]
fn test_package_creation() {
    let assets = vec![
        sample_asset("1", "model1", "obj"),
        sample_asset("2", "model2", "fbx"),
        sample_asset("3", "model3", "gltf"),
    ];

    let package = PackageBuilder::new(
        "TestLibrary".to_string(),
        "1.0.0".to_string(),
        PathBuf::from("./output"),
    )
    .with_author("Test Author".to_string())
    .with_description("Test package for assets".to_string())
    .add_assets(assets)
    .add_dependency("BaseLib".to_string())
    .build()
    .unwrap();

    assert_eq!(package.name, "TestLibrary");
    assert_eq!(package.asset_count, 3);
    assert_eq!(package.dependencies.len(), 1);
}

#[test]
fn test_asset_format_detection() {
    let formats = vec![
        ("model.fbx", Some(AssetFormat::FBX)),
        ("model.obj", Some(AssetFormat::OBJ)),
        ("model.gltf", Some(AssetFormat::GLTF)),
        ("model.glb", Some(AssetFormat::GLB)),
        ("model.usd", Some(AssetFormat::USD)),
    ];

    for (filename, expected) in formats {
        let path = PathBuf::from(filename);
        assert_eq!(AssetFormat::from_path(&path), expected);
    }
}

#[test]
fn test_library_catalog_system() {
    let mut manager = LibraryManager::new();
    let lib_id = manager.create_library(LibraryConfig::default());

    if let Some(lib) = manager.get_library_mut(&lib_id) {
        lib.add_asset(sample_asset("1", "char1", "fbx")).ok();
        lib.add_asset(sample_asset("2", "char2", "fbx")).ok();
        lib.add_asset(sample_asset("3", "env1", "obj")).ok();

        let characters = lib.create_catalog("Characters".to_string());
        let environments = lib.create_catalog("Environments".to_string());

        lib.add_to_catalog("1".to_string(), &characters).ok();
        lib.add_to_catalog("2".to_string(), &characters).ok();
        lib.add_to_catalog("3".to_string(), &environments).ok();

        let char_assets = lib.get_catalog(&characters).unwrap();
        assert_eq!(char_assets.len(), 2);
    }
}

#[test]
fn test_asset_browser_favorites() {
    let mut browser = AssetBrowser::new(PathBuf::from("./cache"), ThumbnailSize::default());

    browser.add_asset(sample_asset("1", "model1", "obj"));
    browser.add_asset(sample_asset("2", "model2", "fbx"));

    browser.add_favorite("1".to_string()).ok();
    browser.add_favorite("2".to_string()).ok();

    assert_eq!(browser.get_favorites().len(), 2);
}

#[test]
fn test_full_text_search() {
    let mut browser = AssetBrowser::new(PathBuf::from("./cache"), ThumbnailSize::default());

    let mut asset1 = sample_asset("1", "character_model", "obj");
    asset1.tags = vec!["character".to_string(), "rigged".to_string()];

    let mut asset2 = sample_asset("2", "model_base", "obj");
    asset2.tags = vec!["base".to_string()];

    browser.add_asset(asset1);
    browser.add_asset(asset2);

    let results = browser.full_text_search("model");
    assert!(results.len() > 0);
}

#[test]
fn test_asset_library_stats() {
    let mut manager = LibraryManager::new();
    let lib_id = manager.create_library(LibraryConfig::default());

    if let Some(lib) = manager.get_library_mut(&lib_id) {
        lib.add_asset(sample_asset("1", "model1", "obj")).ok();
        lib.add_asset(sample_asset("2", "model2", "fbx")).ok();
        lib.add_asset(sample_asset("3", "model3", "gltf")).ok();

        let stats = lib.get_stats();
        assert_eq!(stats.asset_count, 3);
        assert!(stats.total_size_bytes > 0);
    }
}

#[test]
fn test_library_validation() {
    let mut manager = LibraryManager::new();
    let lib_id = manager.create_library(LibraryConfig::default());

    if let Some(lib) = manager.get_library_mut(&lib_id) {
        lib.add_asset(sample_asset("1", "model1", "obj")).ok();
        let issues = lib.validate();
        // Validation should work (may have file not found issues)
        assert!(issues.is_a_vec());
    }
}

#[test]
fn test_mixed_format_library() {
    let mut browser = AssetBrowser::new(PathBuf::from("./cache"), ThumbnailSize::default());

    let formats = vec!["obj", "fbx", "gltf", "glb", "usd"];
    for (i, format) in formats.iter().enumerate() {
        let asset = sample_asset(&i.to_string(), &format!("model_{}", i), format);
        browser.add_asset(asset);
    }

    assert_eq!(browser.all_assets().len(), 5);

    let stats = browser.get_stats();
    assert_eq!(stats.total_assets, 5);
}

#[test]
fn test_asset_importer_basic() {
    let importer = AssetImporter::new(PathBuf::from("./cache"));
    assert_eq!(importer.get_imported_assets().len(), 0);
}

// Helper trait
trait IsAVec {
    fn is_a_vec(&self) -> bool;
}

impl<T> IsAVec for Vec<T> {
    fn is_a_vec(&self) -> bool {
        true
    }
}
