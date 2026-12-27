use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ImportFormat {
    FBX,
    OBJ,
    GLTF,
    GLB,
    USD,
    USDZ,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportOptions {
    pub import_format: ImportFormat,
    pub scale: f32,
    pub apply_transforms: bool,
    pub import_materials: bool,
    pub import_animations: bool,
    pub optimize: bool,
    pub preserve_hierarchy: bool,
}

impl Default for ImportOptions {
    fn default() -> Self {
        ImportOptions {
            import_format: ImportFormat::GLTF,
            scale: 1.0,
            apply_transforms: true,
            import_materials: true,
            import_animations: true,
            optimize: false,
            preserve_hierarchy: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResult {
    pub asset_id: String,
    pub name: String,
    pub format: ImportFormat,
    pub vertex_count: u32,
    pub face_count: u32,
    pub has_materials: bool,
    pub has_animations: bool,
    pub has_skeleton: bool,
    pub animation_count: u32,
    pub import_time_ms: u64,
    pub file_size_bytes: u64,
    pub warnings: Vec<String>,
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeometryData {
    pub vertices: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub vertex_colors: Option<Vec<[f32; 4]>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialData {
    pub name: String,
    pub diffuse_color: [f32; 3],
    pub specular_color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub normal_map: Option<String>,
    pub diffuse_map: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimationData {
    pub name: String,
    pub duration_seconds: f32,
    pub frame_rate: f32,
    pub total_frames: u32,
    pub bone_count: u32,
    pub keyframe_count: u32,
}

pub struct AssetImporter {
    import_history: Vec<ImportResult>,
    geometry_cache: HashMap<String, GeometryData>,
    material_cache: HashMap<String, MaterialData>,
}

impl AssetImporter {
    pub fn new() -> Self {
        AssetImporter {
            import_history: Vec::new(),
            geometry_cache: HashMap::new(),
            material_cache: HashMap::new(),
        }
    }

    pub fn import_fbx(&mut self, path: &str, options: &ImportOptions) -> Result<ImportResult, String> {
        self.validate_file_path(path)?;

        if !path.to_lowercase().ends_with(".fbx") {
            return Err("Invalid FBX file".to_string());
        }

        let result = self.simulate_import(path, ImportFormat::FBX, options)?;
        self.import_history.push(result.clone());
        Ok(result)
    }

    pub fn import_obj(&mut self, path: &str, options: &ImportOptions) -> Result<ImportResult, String> {
        self.validate_file_path(path)?;

        if !path.to_lowercase().ends_with(".obj") {
            return Err("Invalid OBJ file".to_string());
        }

        let result = self.simulate_import(path, ImportFormat::OBJ, options)?;
        self.import_history.push(result.clone());
        Ok(result)
    }

    pub fn import_gltf(&mut self, path: &str, options: &ImportOptions) -> Result<ImportResult, String> {
        self.validate_file_path(path)?;

        let ext = Path::new(path).extension();
        let format = match ext.and_then(|e| e.to_str()) {
            Some("gltf") => ImportFormat::GLTF,
            Some("glb") => ImportFormat::GLB,
            _ => return Err("Invalid glTF file extension".to_string()),
        };

        let result = self.simulate_import(path, format, options)?;
        self.import_history.push(result.clone());
        Ok(result)
    }

    pub fn import_usd(&mut self, path: &str, options: &ImportOptions) -> Result<ImportResult, String> {
        self.validate_file_path(path)?;

        let ext = Path::new(path).extension();
        let format = match ext.and_then(|e| e.to_str()) {
            Some("usd") => ImportFormat::USD,
            Some("usdz") => ImportFormat::USDZ,
            _ => return Err("Invalid USD file extension".to_string()),
        };

        let result = self.simulate_import(path, format, options)?;
        self.import_history.push(result.clone());
        Ok(result)
    }

    fn validate_file_path(&self, path: &str) -> Result<(), String> {
        if path.is_empty() {
            return Err("File path cannot be empty".to_string());
        }
        if path.contains("..") {
            return Err("Invalid path: traversal detected".to_string());
        }
        Ok(())
    }

    fn simulate_import(&self, path: &str, format: ImportFormat, options: &ImportOptions) -> Result<ImportResult, String> {
        let name = Path::new(path)
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();

        let asset_id = format!("{}_{}", name, uuid_simple());

        Ok(ImportResult {
            asset_id,
            name,
            format,
            vertex_count: 10000,
            face_count: 5000,
            has_materials: options.import_materials,
            has_animations: options.import_animations,
            has_skeleton: false,
            animation_count: if options.import_animations { 3 } else { 0 },
            import_time_ms: 250,
            file_size_bytes: 1024 * 100,
            warnings: vec![],
            metadata: HashMap::new(),
        })
    }

    pub fn get_import_history(&self) -> Vec<ImportResult> {
        self.import_history.clone()
    }

    pub fn get_geometry(&self, asset_id: &str) -> Option<GeometryData> {
        self.geometry_cache.get(asset_id).cloned()
    }

    pub fn cache_geometry(&mut self, asset_id: String, geometry: GeometryData) {
        self.geometry_cache.insert(asset_id, geometry);
    }

    pub fn get_material(&self, material_id: &str) -> Option<MaterialData> {
        self.material_cache.get(material_id).cloned()
    }

    pub fn cache_material(&mut self, material_id: String, material: MaterialData) {
        self.material_cache.insert(material_id, material);
    }

    pub fn validate_geometry(&self, geometry: &GeometryData) -> Result<(), String> {
        if geometry.vertices.is_empty() {
            return Err("Geometry has no vertices".to_string());
        }
        if geometry.indices.is_empty() {
            return Err("Geometry has no indices".to_string());
        }
        if !geometry.normals.is_empty() && geometry.normals.len() != geometry.vertices.len() {
            return Err("Normal count mismatch".to_string());
        }
        Ok(())
    }

    pub fn get_import_format_from_path(path: &str) -> Option<ImportFormat> {
        let ext = Path::new(path).extension()?;
        let ext_str = ext.to_str()?.to_lowercase();

        match ext_str.as_str() {
            "fbx" => Some(ImportFormat::FBX),
            "obj" => Some(ImportFormat::OBJ),
            "gltf" => Some(ImportFormat::GLTF),
            "glb" => Some(ImportFormat::GLB),
            "usd" => Some(ImportFormat::USD),
            "usdz" => Some(ImportFormat::USDZ),
            _ => None,
        }
    }

    pub fn create_geometry_data(
        vertices: Vec<[f32; 3]>,
        indices: Vec<u32>,
    ) -> Result<GeometryData, String> {
        if vertices.is_empty() {
            return Err("Vertices cannot be empty".to_string());
        }
        if indices.is_empty() {
            return Err("Indices cannot be empty".to_string());
        }

        Ok(GeometryData {
            vertices,
            normals: vec![],
            uvs: vec![],
            indices,
            vertex_colors: None,
        })
    }
}

fn uuid_simple() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();
    format!("{:x}", now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_importer() {
        let importer = AssetImporter::new();
        assert_eq!(importer.get_import_history().len(), 0);
    }

    #[test]
    fn test_import_fbx() {
        let mut importer = AssetImporter::new();
        let result = importer.import_fbx("test_model.fbx", &ImportOptions::default());
        assert!(result.is_ok());
        assert_eq!(result.unwrap().format, ImportFormat::FBX);
    }

    #[test]
    fn test_import_obj() {
        let mut importer = AssetImporter::new();
        let result = importer.import_obj("test_model.obj", &ImportOptions::default());
        assert!(result.is_ok());
        assert_eq!(result.unwrap().format, ImportFormat::OBJ);
    }

    #[test]
    fn test_import_gltf() {
        let mut importer = AssetImporter::new();
        let result = importer.import_gltf("test_model.gltf", &ImportOptions::default());
        assert!(result.is_ok());
        assert_eq!(result.unwrap().format, ImportFormat::GLTF);
    }

    #[test]
    fn test_import_glb() {
        let mut importer = AssetImporter::new();
        let result = importer.import_gltf("test_model.glb", &ImportOptions::default());
        assert!(result.is_ok());
        assert_eq!(result.unwrap().format, ImportFormat::GLB);
    }

    #[test]
    fn test_import_usd() {
        let mut importer = AssetImporter::new();
        let result = importer.import_usd("test_model.usd", &ImportOptions::default());
        assert!(result.is_ok());
        assert_eq!(result.unwrap().format, ImportFormat::USD);
    }

    #[test]
    fn test_import_usdz() {
        let mut importer = AssetImporter::new();
        let result = importer.import_usd("test_model.usdz", &ImportOptions::default());
        assert!(result.is_ok());
        assert_eq!(result.unwrap().format, ImportFormat::USDZ);
    }

    #[test]
    fn test_import_with_materials() {
        let mut importer = AssetImporter::new();
        let mut options = ImportOptions::default();
        options.import_materials = true;
        let result = importer.import_fbx("test.fbx", &options).unwrap();
        assert!(result.has_materials);
    }

    #[test]
    fn test_import_with_animations() {
        let mut importer = AssetImporter::new();
        let mut options = ImportOptions::default();
        options.import_animations = true;
        let result = importer.import_fbx("test.fbx", &options).unwrap();
        assert!(result.has_animations);
        assert!(result.animation_count > 0);
    }

    #[test]
    fn test_import_history() {
        let mut importer = AssetImporter::new();
        importer.import_fbx("test1.fbx", &ImportOptions::default()).unwrap();
        importer.import_obj("test2.obj", &ImportOptions::default()).unwrap();

        let history = importer.get_import_history();
        assert_eq!(history.len(), 2);
    }

    #[test]
    fn test_cache_geometry() {
        let mut importer = AssetImporter::new();
        let geometry = GeometryData {
            vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
            normals: vec![],
            uvs: vec![],
            indices: vec![0, 1],
            vertex_colors: None,
        };

        importer.cache_geometry("asset1".to_string(), geometry.clone());
        let cached = importer.get_geometry("asset1");
        assert!(cached.is_some());
    }

    #[test]
    fn test_cache_material() {
        let mut importer = AssetImporter::new();
        let material = MaterialData {
            name: "test_material".to_string(),
            diffuse_color: [1.0, 1.0, 1.0],
            specular_color: [0.5, 0.5, 0.5],
            metallic: 0.0,
            roughness: 0.5,
            normal_map: None,
            diffuse_map: None,
        };

        importer.cache_material("mat1".to_string(), material.clone());
        let cached = importer.get_material("mat1");
        assert!(cached.is_some());
        assert_eq!(cached.unwrap().name, "test_material");
    }

    #[test]
    fn test_validate_geometry_valid() {
        let importer = AssetImporter::new();
        let geometry = GeometryData {
            vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
            normals: vec![],
            uvs: vec![],
            indices: vec![0, 1],
            vertex_colors: None,
        };

        let result = importer.validate_geometry(&geometry);
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_geometry_no_vertices() {
        let importer = AssetImporter::new();
        let geometry = GeometryData {
            vertices: vec![],
            normals: vec![],
            uvs: vec![],
            indices: vec![0, 1],
            vertex_colors: None,
        };

        let result = importer.validate_geometry(&geometry);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_geometry_no_indices() {
        let importer = AssetImporter::new();
        let geometry = GeometryData {
            vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
            normals: vec![],
            uvs: vec![],
            indices: vec![],
            vertex_colors: None,
        };

        let result = importer.validate_geometry(&geometry);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_geometry_normal_mismatch() {
        let importer = AssetImporter::new();
        let geometry = GeometryData {
            vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
            normals: vec![[0.0, 1.0, 0.0]],
            uvs: vec![],
            indices: vec![0, 1],
            vertex_colors: None,
        };

        let result = importer.validate_geometry(&geometry);
        assert!(result.is_err());
    }

    #[test]
    fn test_get_import_format_from_path() {
        assert_eq!(AssetImporter::get_import_format_from_path("model.fbx"), Some(ImportFormat::FBX));
        assert_eq!(AssetImporter::get_import_format_from_path("model.obj"), Some(ImportFormat::OBJ));
        assert_eq!(AssetImporter::get_import_format_from_path("model.gltf"), Some(ImportFormat::GLTF));
        assert_eq!(AssetImporter::get_import_format_from_path("model.glb"), Some(ImportFormat::GLB));
        assert_eq!(AssetImporter::get_import_format_from_path("model.usd"), Some(ImportFormat::USD));
        assert_eq!(AssetImporter::get_import_format_from_path("model.usdz"), Some(ImportFormat::USDZ));
        assert_eq!(AssetImporter::get_import_format_from_path("model.txt"), None);
    }

    #[test]
    fn test_create_geometry_data() {
        let vertices = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let indices = vec![0, 1, 2];

        let result = AssetImporter::create_geometry_data(vertices, indices);
        assert!(result.is_ok());
    }

    #[test]
    fn test_create_geometry_data_empty_vertices() {
        let vertices = vec![];
        let indices = vec![0, 1, 2];

        let result = AssetImporter::create_geometry_data(vertices, indices);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_file_path_empty() {
        let importer = AssetImporter::new();
        let result = importer.validate_file_path("");
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_file_path_traversal() {
        let importer = AssetImporter::new();
        let result = importer.validate_file_path("../../../etc/passwd");
        assert!(result.is_err());
    }

    #[test]
    fn test_import_fbx_invalid_extension() {
        let mut importer = AssetImporter::new();
        let result = importer.import_fbx("test.obj", &ImportOptions::default());
        assert!(result.is_err());
    }

    #[test]
    fn test_import_options_default() {
        let options = ImportOptions::default();
        assert_eq!(options.scale, 1.0);
        assert!(options.apply_transforms);
        assert!(options.import_materials);
        assert!(options.import_animations);
    }

    #[test]
    fn test_import_with_scale() {
        let mut importer = AssetImporter::new();
        let mut options = ImportOptions::default();
        options.scale = 0.5;
        let result = importer.import_fbx("test.fbx", &options).unwrap();
        assert_eq!(result.format, ImportFormat::FBX);
    }

    #[test]
    fn test_multiple_imports() {
        let mut importer = AssetImporter::new();
        for i in 0..20 {
            let path = format!("model_{}.fbx", i);
            let result = importer.import_fbx(&path, &ImportOptions::default());
            assert!(result.is_ok());
        }
        assert_eq!(importer.get_import_history().len(), 20);
    }
}
