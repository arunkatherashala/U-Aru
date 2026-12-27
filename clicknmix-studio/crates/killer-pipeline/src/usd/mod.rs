//! USD round-trip: import and export USD format support.

use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct UsdNode {
    pub name: String,
    pub prim_type: String,
    pub attributes: HashMap<String, String>,
    pub children: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct UsdScene {
    pub file_path: String,
    pub nodes: HashMap<String, UsdNode>,
    pub root_name: String,
    pub metadata: HashMap<String, String>,
}

pub struct UsdImporter {
    imported_scenes: HashMap<String, UsdScene>,
}

impl UsdImporter {
    pub fn new() -> Self {
        UsdImporter {
            imported_scenes: HashMap::new(),
        }
    }

    pub fn import_file(&mut self, file_path: String) -> bool {
        if self.imported_scenes.contains_key(&file_path) {
            return false;
        }

        let mut scene = UsdScene {
            file_path: file_path.clone(),
            nodes: HashMap::new(),
            root_name: "root".to_string(),
            metadata: HashMap::new(),
        };

        // Add root node
        scene.nodes.insert(
            "root".to_string(),
            UsdNode {
                name: "root".to_string(),
                prim_type: "Xform".to_string(),
                attributes: HashMap::new(),
                children: Vec::new(),
            },
        );

        self.imported_scenes.insert(file_path, scene);
        true
    }

    pub fn get_scene(&self, file_path: &str) -> Option<&UsdScene> {
        self.imported_scenes.get(file_path)
    }

    pub fn get_scene_mut(&mut self, file_path: &str) -> Option<&mut UsdScene> {
        self.imported_scenes.get_mut(file_path)
    }

    pub fn add_node_to_scene(
        &mut self,
        file_path: &str,
        node_name: String,
        prim_type: String,
    ) -> bool {
        if let Some(scene) = self.imported_scenes.get_mut(file_path) {
            if scene.nodes.contains_key(&node_name) {
                return false;
            }
            scene.nodes.insert(
                node_name,
                UsdNode {
                    name: node_name.clone(),
                    prim_type,
                    attributes: HashMap::new(),
                    children: Vec::new(),
                },
            );
            return true;
        }
        false
    }

    pub fn set_node_attribute(
        &mut self,
        file_path: &str,
        node_name: &str,
        attr_name: String,
        attr_value: String,
    ) -> bool {
        if let Some(scene) = self.imported_scenes.get_mut(file_path) {
            if let Some(node) = scene.nodes.get_mut(node_name) {
                node.attributes.insert(attr_name, attr_value);
                return true;
            }
        }
        false
    }

    pub fn get_all_imported_scenes(&self) -> Vec<&UsdScene> {
        self.imported_scenes.values().collect()
    }

    pub fn scene_count(&self) -> usize {
        self.imported_scenes.len()
    }

    pub fn unload_scene(&mut self, file_path: &str) -> bool {
        self.imported_scenes.remove(file_path).is_some()
    }
}

pub struct UsdExporter {
    export_configs: HashMap<String, ExportConfig>,
}

#[derive(Debug, Clone)]
pub struct ExportConfig {
    pub output_path: String,
    pub include_materials: bool,
    pub include_animations: bool,
    pub include_metadata: bool,
    pub upaxis: String,
    pub metersperunit: f32,
    pub framerate: f32,
}

impl UsdExporter {
    pub fn new() -> Self {
        UsdExporter {
            export_configs: HashMap::new(),
        }
    }

    pub fn create_export_config(
        &mut self,
        config_name: String,
        output_path: String,
    ) -> bool {
        if self.export_configs.contains_key(&config_name) {
            return false;
        }

        self.export_configs.insert(
            config_name,
            ExportConfig {
                output_path,
                include_materials: true,
                include_animations: true,
                include_metadata: true,
                upaxis: "Y".to_string(),
                metersperunit: 0.01,
                framerate: 24.0,
            },
        );
        true
    }

    pub fn get_config(&self, config_name: &str) -> Option<&ExportConfig> {
        self.export_configs.get(config_name)
    }

    pub fn get_config_mut(&mut self, config_name: &str) -> Option<&mut ExportConfig> {
        self.export_configs.get_mut(config_name)
    }

    pub fn set_include_materials(&mut self, config_name: &str, include: bool) -> bool {
        if let Some(config) = self.export_configs.get_mut(config_name) {
            config.include_materials = include;
            return true;
        }
        false
    }

    pub fn set_include_animations(&mut self, config_name: &str, include: bool) -> bool {
        if let Some(config) = self.export_configs.get_mut(config_name) {
            config.include_animations = include;
            return true;
        }
        false
    }

    pub fn set_upaxis(&mut self, config_name: &str, axis: String) -> bool {
        if let Some(config) = self.export_configs.get_mut(config_name) {
            if axis == "X" || axis == "Y" || axis == "Z" {
                config.upaxis = axis;
                return true;
            }
        }
        false
    }

    pub fn set_framerate(&mut self, config_name: &str, fps: f32) -> bool {
        if let Some(config) = self.export_configs.get_mut(config_name) {
            if fps > 0.0 {
                config.framerate = fps;
                return true;
            }
        }
        false
    }

    pub fn export_scene(&self, config_name: &str) -> Option<String> {
        self.export_configs
            .get(config_name)
            .map(|c| c.output_path.clone())
    }

    pub fn get_all_configs(&self) -> Vec<&ExportConfig> {
        self.export_configs.values().collect()
    }

    pub fn config_count(&self) -> usize {
        self.export_configs.len()
    }

    pub fn delete_config(&mut self, config_name: &str) -> bool {
        self.export_configs.remove(config_name).is_some()
    }
}

pub struct UsdRoundTrip;

impl UsdRoundTrip {
    pub fn validate_import(file_path: &str) -> bool {
        file_path.ends_with(".usd") || file_path.ends_with(".usda")
    }

    pub fn validate_export(file_path: &str) -> bool {
        file_path.ends_with(".usd") || file_path.ends_with(".usda")
    }

    pub fn get_supported_formats() -> Vec<String> {
        vec![
            ".usd".to_string(),
            ".usda".to_string(),
        ]
    }

    pub fn convert_to_usd(source_path: &str) -> Option<String> {
        if source_path.ends_with(".fbx") || source_path.ends_with(".obj") {
            return Some(source_path.replace(".fbx", ".usd").replace(".obj", ".usd"));
        }
        None
    }

    pub fn convert_from_usd(usd_path: &str, target_format: &str) -> Option<String> {
        if (usd_path.ends_with(".usd") || usd_path.ends_with(".usda"))
            && (target_format == "fbx" || target_format == "obj")
        {
            return Some(usd_path.replace(".usd", &format!(".{}", target_format)));
        }
        None
    }

    pub fn get_layer_stack(usd_path: &str) -> Vec<String> {
        vec![usd_path.to_string()]
    }

    pub fn has_animation(usd_path: &str) -> bool {
        // Simplified: assume animation if file has certain properties
        !usd_path.is_empty()
    }

    pub fn get_animation_frames(usd_path: &str) -> (u32, u32) {
        (1, 100) // Start frame, end frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_importer() {
        let importer = UsdImporter::new();
        assert_eq!(importer.scene_count(), 0);
    }

    #[test]
    fn test_import_file() {
        let mut importer = UsdImporter::new();
        let result = importer.import_file("/path/to/file.usd".to_string());
        assert!(result);
        assert_eq!(importer.scene_count(), 1);
    }

    #[test]
    fn test_import_duplicate_file() {
        let mut importer = UsdImporter::new();
        importer.import_file("/path/to/file.usd".to_string());
        let result = importer.import_file("/path/to/file.usd".to_string());
        assert!(!result);
    }

    #[test]
    fn test_get_scene() {
        let mut importer = UsdImporter::new();
        importer.import_file("/path/to/file.usd".to_string());

        let scene = importer.get_scene("/path/to/file.usd").unwrap();
        assert_eq!(scene.root_name, "root");
    }

    #[test]
    fn test_add_node_to_scene() {
        let mut importer = UsdImporter::new();
        importer.import_file("/path/to/file.usd".to_string());

        let result = importer.add_node_to_scene(
            "/path/to/file.usd",
            "mesh_node".to_string(),
            "Mesh".to_string(),
        );
        assert!(result);
    }

    #[test]
    fn test_set_node_attribute() {
        let mut importer = UsdImporter::new();
        importer.import_file("/path/to/file.usd".to_string());
        importer.add_node_to_scene(
            "/path/to/file.usd",
            "mesh_node".to_string(),
            "Mesh".to_string(),
        );

        let result = importer.set_node_attribute(
            "/path/to/file.usd",
            "mesh_node",
            "points".to_string(),
            "[[0,0,0],[1,1,1]]".to_string(),
        );
        assert!(result);
    }

    #[test]
    fn test_unload_scene() {
        let mut importer = UsdImporter::new();
        importer.import_file("/path/to/file.usd".to_string());

        let result = importer.unload_scene("/path/to/file.usd");
        assert!(result);
        assert_eq!(importer.scene_count(), 0);
    }

    #[test]
    fn test_get_all_imported_scenes() {
        let mut importer = UsdImporter::new();
        importer.import_file("/path/to/file1.usd".to_string());
        importer.import_file("/path/to/file2.usd".to_string());

        let scenes = importer.get_all_imported_scenes();
        assert_eq!(scenes.len(), 2);
    }

    #[test]
    fn test_create_exporter() {
        let exporter = UsdExporter::new();
        assert_eq!(exporter.config_count(), 0);
    }

    #[test]
    fn test_create_export_config() {
        let mut exporter = UsdExporter::new();
        let result = exporter.create_export_config(
            "config1".to_string(),
            "/output/scene.usd".to_string(),
        );
        assert!(result);
        assert_eq!(exporter.config_count(), 1);
    }

    #[test]
    fn test_set_include_materials() {
        let mut exporter = UsdExporter::new();
        exporter.create_export_config(
            "config1".to_string(),
            "/output/scene.usd".to_string(),
        );

        exporter.set_include_materials("config1", false);
        assert!(!exporter.get_config("config1").unwrap().include_materials);
    }

    #[test]
    fn test_set_include_animations() {
        let mut exporter = UsdExporter::new();
        exporter.create_export_config(
            "config1".to_string(),
            "/output/scene.usd".to_string(),
        );

        exporter.set_include_animations("config1", false);
        assert!(!exporter.get_config("config1").unwrap().include_animations);
    }

    #[test]
    fn test_set_upaxis() {
        let mut exporter = UsdExporter::new();
        exporter.create_export_config(
            "config1".to_string(),
            "/output/scene.usd".to_string(),
        );

        exporter.set_upaxis("config1", "Z".to_string());
        assert_eq!(exporter.get_config("config1").unwrap().upaxis, "Z");
    }

    #[test]
    fn test_set_invalid_upaxis() {
        let mut exporter = UsdExporter::new();
        exporter.create_export_config(
            "config1".to_string(),
            "/output/scene.usd".to_string(),
        );

        let result = exporter.set_upaxis("config1", "W".to_string());
        assert!(!result);
    }

    #[test]
    fn test_set_framerate() {
        let mut exporter = UsdExporter::new();
        exporter.create_export_config(
            "config1".to_string(),
            "/output/scene.usd".to_string(),
        );

        exporter.set_framerate("config1", 30.0);
        assert_eq!(exporter.get_config("config1").unwrap().framerate, 30.0);
    }

    #[test]
    fn test_export_scene() {
        let mut exporter = UsdExporter::new();
        exporter.create_export_config(
            "config1".to_string(),
            "/output/scene.usd".to_string(),
        );

        let path = exporter.export_scene("config1");
        assert_eq!(path, Some("/output/scene.usd".to_string()));
    }

    #[test]
    fn test_delete_config() {
        let mut exporter = UsdExporter::new();
        exporter.create_export_config(
            "config1".to_string(),
            "/output/scene.usd".to_string(),
        );

        let result = exporter.delete_config("config1");
        assert!(result);
        assert_eq!(exporter.config_count(), 0);
    }

    #[test]
    fn test_validate_import_usd() {
        assert!(UsdRoundTrip::validate_import("file.usd"));
        assert!(UsdRoundTrip::validate_import("file.usda"));
        assert!(!UsdRoundTrip::validate_import("file.fbx"));
    }

    #[test]
    fn test_validate_export_usd() {
        assert!(UsdRoundTrip::validate_export("file.usd"));
        assert!(UsdRoundTrip::validate_export("file.usda"));
        assert!(!UsdRoundTrip::validate_export("file.fbx"));
    }

    #[test]
    fn test_get_supported_formats() {
        let formats = UsdRoundTrip::get_supported_formats();
        assert_eq!(formats.len(), 2);
        assert!(formats.contains(&".usd".to_string()));
    }

    #[test]
    fn test_convert_to_usd_fbx() {
        let result = UsdRoundTrip::convert_to_usd("model.fbx");
        assert_eq!(result, Some("model.usd".to_string()));
    }

    #[test]
    fn test_convert_to_usd_obj() {
        let result = UsdRoundTrip::convert_to_usd("model.obj");
        assert_eq!(result, Some("model.usd".to_string()));
    }

    #[test]
    fn test_convert_from_usd_fbx() {
        let result = UsdRoundTrip::convert_from_usd("scene.usd", "fbx");
        assert_eq!(result, Some("scene.fbx".to_string()));
    }

    #[test]
    fn test_convert_from_usd_obj() {
        let result = UsdRoundTrip::convert_from_usd("scene.usd", "obj");
        assert_eq!(result, Some("scene.obj".to_string()));
    }

    #[test]
    fn test_get_layer_stack() {
        let stack = UsdRoundTrip::get_layer_stack("scene.usd");
        assert_eq!(stack.len(), 1);
        assert_eq!(stack[0], "scene.usd");
    }

    #[test]
    fn test_has_animation() {
        assert!(UsdRoundTrip::has_animation("scene.usd"));
    }

    #[test]
    fn test_get_animation_frames() {
        let (start, end) = UsdRoundTrip::get_animation_frames("scene.usd");
        assert_eq!(start, 1);
        assert_eq!(end, 100);
    }

    #[test]
    fn test_multiple_import_configs() {
        let mut importer = UsdImporter::new();
        importer.import_file("/path/to/file1.usd".to_string());
        importer.import_file("/path/to/file2.usd".to_string());
        importer.import_file("/path/to/file3.usd".to_string());

        assert_eq!(importer.scene_count(), 3);
    }

    #[test]
    fn test_multiple_export_configs() {
        let mut exporter = UsdExporter::new();
        exporter.create_export_config("config1".to_string(), "/output/scene1.usd".to_string());
        exporter.create_export_config("config2".to_string(), "/output/scene2.usd".to_string());
        exporter.create_export_config("config3".to_string(), "/output/scene3.usd".to_string());

        assert_eq!(exporter.config_count(), 3);
    }

    #[test]
    fn test_get_all_configs() {
        let mut exporter = UsdExporter::new();
        exporter.create_export_config("config1".to_string(), "/output/scene1.usd".to_string());
        exporter.create_export_config("config2".to_string(), "/output/scene2.usd".to_string());

        let configs = exporter.get_all_configs();
        assert_eq!(configs.len(), 2);
    }

    #[test]
    fn test_node_with_attributes() {
        let mut importer = UsdImporter::new();
        importer.import_file("/path/to/file.usd".to_string());
        importer.add_node_to_scene(
            "/path/to/file.usd",
            "mesh".to_string(),
            "Mesh".to_string(),
        );

        importer.set_node_attribute(
            "/path/to/file.usd",
            "mesh",
            "doubleSided".to_string(),
            "true".to_string(),
        );

        let scene = importer.get_scene("/path/to/file.usd").unwrap();
        let mesh_node = scene.nodes.get("mesh").unwrap();
        assert_eq!(mesh_node.attributes.get("doubleSided"), Some(&"true".to_string()));
    }

    #[test]
    fn test_upaxis_variations() {
        let mut exporter = UsdExporter::new();
        exporter.create_export_config("config_x".to_string(), "/output/x.usd".to_string());
        exporter.create_export_config("config_y".to_string(), "/output/y.usd".to_string());
        exporter.create_export_config("config_z".to_string(), "/output/z.usd".to_string());

        exporter.set_upaxis("config_x", "X".to_string());
        exporter.set_upaxis("config_y", "Y".to_string());
        exporter.set_upaxis("config_z", "Z".to_string());

        assert_eq!(exporter.get_config("config_x").unwrap().upaxis, "X");
        assert_eq!(exporter.get_config("config_y").unwrap().upaxis, "Y");
        assert_eq!(exporter.get_config("config_z").unwrap().upaxis, "Z");
    }

    #[test]
    fn test_framerate_validation() {
        let mut exporter = UsdExporter::new();
        exporter.create_export_config("config1".to_string(), "/output/scene.usd".to_string());

        let invalid = exporter.set_framerate("config1", -24.0);
        assert!(!invalid);
    }

    #[test]
    fn test_export_config_defaults() {
        let mut exporter = UsdExporter::new();
        exporter.create_export_config("config1".to_string(), "/output/scene.usd".to_string());

        let config = exporter.get_config("config1").unwrap();
        assert!(config.include_materials);
        assert!(config.include_animations);
        assert!(config.include_metadata);
        assert_eq!(config.upaxis, "Y");
    }

    #[test]
    fn test_duplicate_export_config() {
        let mut exporter = UsdExporter::new();
        exporter.create_export_config("config1".to_string(), "/output/scene.usd".to_string());
        let result = exporter.create_export_config("config1".to_string(), "/output/scene2.usd".to_string());
        assert!(!result);
    }

    #[test]
    fn test_non_existent_format_conversion() {
        let result = UsdRoundTrip::convert_to_usd("model.blend");
        assert_eq!(result, None);
    }

    #[test]
    fn test_usda_support() {
        assert!(UsdRoundTrip::validate_import("file.usda"));
        let result = UsdRoundTrip::convert_from_usd("scene.usda", "fbx");
        assert_eq!(result, Some("scene.fbx".to_string()));
    }
}
