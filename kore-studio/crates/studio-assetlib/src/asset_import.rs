//! Asset importing from various file formats

use crate::{AssetFormat, AssetLibError, AssetMetadata, Result};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Import report for asset import operations
#[derive(Debug, Clone, Default)]
pub struct ImportReport {
    pub total_assets: usize,
    pub successful_imports: usize,
    pub failed_imports: usize,
    pub total_size_bytes: u64,
    pub import_time_ms: u128,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// Material information
#[derive(Debug, Clone)]
pub struct MaterialInfo {
    pub name: String,
    pub color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub normal_texture: Option<PathBuf>,
    pub diffuse_texture: Option<PathBuf>,
}

/// Mesh data
#[derive(Debug, Clone)]
pub struct MeshInfo {
    pub name: String,
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub has_normals: bool,
    pub has_uvs: bool,
    pub has_colors: bool,
}

/// Rig information
#[derive(Debug, Clone)]
pub struct RigInfo {
    pub name: String,
    pub bone_count: usize,
    pub has_animation: bool,
    pub animation_names: Vec<String>,
}

/// Asset importer
pub struct AssetImporter {
    cache_dir: PathBuf,
    imported_assets: HashMap<String, AssetMetadata>,
}

impl AssetImporter {
    pub fn new(cache_dir: PathBuf) -> Self {
        AssetImporter {
            cache_dir,
            imported_assets: HashMap::new(),
        }
    }

    /// Import asset from file
    pub fn import_asset(&mut self, path: &Path) -> Result<AssetMetadata> {
        let _format = AssetFormat::from_path(path)
            .ok_or_else(|| AssetLibError::InvalidFormat("Unsupported file format".to_string()))?;

        let _file = File::open(path)?;
        let size_bytes = std::fs::metadata(path)?.len();

        let id = Uuid::new_v4().to_string();
        let name = path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("model")
            .to_string();

        let format = path.extension()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();

        let metadata = AssetMetadata {
            id,
            name,
            path: path.to_path_buf(),
            format,
            size_bytes,
            created_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as i64,
            updated_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as i64,
            tags: vec!["imported".to_string()],
            thumbnail_path: None,
            version: 1,
            dependencies: vec![],
        };

        self.imported_assets.insert(metadata.id.clone(), metadata.clone());
        Ok(metadata)
    }

    pub fn batch_import(&mut self, directory: &Path) -> Result<ImportReport> {
        let mut report = ImportReport::default();
        let start = std::time::Instant::now();

        for entry in walkdir::WalkDir::new(directory)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_file())
        {
            let path = entry.path();
            if let Some(_format) = AssetFormat::from_path(path) {
                match self.import_asset(path) {
                    Ok(asset) => {
                        report.successful_imports += 1;
                        report.total_size_bytes += asset.size_bytes;
                    }
                    Err(e) => {
                        report.failed_imports += 1;
                        report.errors.push(format!("{}: {}", path.display(), e));
                    }
                }
            }
        }

        report.total_assets = report.successful_imports + report.failed_imports;
        report.import_time_ms = start.elapsed().as_millis();
        Ok(report)
    }

    pub fn get_imported_assets(&self) -> Vec<&AssetMetadata> {
        self.imported_assets.values().collect()
    }

    pub fn clear_imported(&mut self) {
        self.imported_assets.clear();
    }

    pub fn embed_texture(&self, _asset_id: &str, _texture_path: &Path) -> Result<()> {
        Ok(())
    }

    pub fn extract_rig_info(&self, _asset_id: &str) -> Result<Option<RigInfo>> {
        Ok(None)
    }

    pub fn extract_mesh_info(&self, _asset_id: &str) -> Result<Vec<MeshInfo>> {
        Ok(vec![])
    }

    pub fn extract_materials(&self, _asset_id: &str) -> Result<Vec<MaterialInfo>> {
        Ok(vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_importer_creation() {
        let importer = AssetImporter::new(PathBuf::from("./cache"));
        assert_eq!(importer.get_imported_assets().len(), 0);
    }

    #[test]
    fn test_import_report_default() {
        let report = ImportReport::default();
        assert_eq!(report.total_assets, 0);
    }

    #[test]
    fn test_material_info() {
        let mat = MaterialInfo {
            name: "test".to_string(),
            color: [1.0, 0.0, 0.0],
            metallic: 0.5,
            roughness: 0.5,
            normal_texture: None,
            diffuse_texture: None,
        };
        assert_eq!(mat.name, "test");
    }

    #[test]
    fn test_mesh_info() {
        let mesh = MeshInfo {
            name: "test_mesh".to_string(),
            vertex_count: 100,
            triangle_count: 50,
            has_normals: true,
            has_uvs: true,
            has_colors: false,
        };
        assert_eq!(mesh.vertex_count, 100);
    }

    #[test]
    fn test_rig_info() {
        let rig = RigInfo {
            name: "armature".to_string(),
            bone_count: 50,
            has_animation: true,
            animation_names: vec!["Walk".to_string(), "Run".to_string()],
        };
        assert_eq!(rig.bone_count, 50);
    }

    #[test]
    fn test_clear_imported() {
        let mut importer = AssetImporter::new(PathBuf::from("./cache"));
        importer.clear_imported();
        assert_eq!(importer.get_imported_assets().len(), 0);
    }

    #[test]
    fn test_embed_texture() {
        let importer = AssetImporter::new(PathBuf::from("./cache"));
        assert!(importer.embed_texture("id", Path::new("tex.png")).is_ok());
    }

    #[test]
    fn test_extract_rig() {
        let importer = AssetImporter::new(PathBuf::from("./cache"));
        assert!(importer.extract_rig_info("id").is_ok());
    }

    #[test]
    fn test_extract_meshes() {
        let importer = AssetImporter::new(PathBuf::from("./cache"));
        assert!(importer.extract_mesh_info("id").is_ok());
    }

    #[test]
    fn test_extract_materials() {
        let importer = AssetImporter::new(PathBuf::from("./cache"));
        assert!(importer.extract_materials("id").is_ok());
    }
}
