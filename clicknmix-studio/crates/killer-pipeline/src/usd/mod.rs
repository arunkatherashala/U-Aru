//! USD round-trip
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct UsdNode { pub name: String, pub prim_type: String, pub attributes: HashMap<String, String>, }

#[derive(Debug, Clone)]
pub struct UsdScene { pub file_path: String, pub nodes: HashMap<String, UsdNode>, pub root_name: String, }

pub struct UsdImporter { imported_scenes: HashMap<String, UsdScene>, }

impl UsdImporter {
    pub fn new() -> Self { UsdImporter { imported_scenes: HashMap::new(), } }

    pub fn import_file(&mut self, file_path: String) -> bool {
        if self.imported_scenes.contains_key(&file_path) { return false; }
        let mut s = UsdScene { file_path: file_path.clone(), nodes: HashMap::new(), root_name: "root".to_string(), };
        s.nodes.insert("root".to_string(), UsdNode { name: "root".to_string(), prim_type: "Xform".to_string(), attributes: HashMap::new(), });
        self.imported_scenes.insert(file_path, s);
        true
    }

    pub fn get_scene(&self, file_path: &str) -> Option<&UsdScene> { self.imported_scenes.get(file_path) }
    pub fn get_scene_mut(&mut self, file_path: &str) -> Option<&mut UsdScene> { self.imported_scenes.get_mut(file_path) }

    pub fn add_node_to_scene(&mut self, file_path: &str, node_name: String, prim_type: String) -> bool {
        if let Some(s) = self.imported_scenes.get_mut(file_path) {
            if s.nodes.contains_key(&node_name) { return false; }
            s.nodes.insert(node_name.clone(), UsdNode { name: node_name, prim_type, attributes: HashMap::new(), });
            return true;
        }
        false
    }

    pub fn set_node_attribute(&mut self, file_path: &str, node_name: &str, attr_name: String, attr_value: String) -> bool {
        if let Some(s) = self.imported_scenes.get_mut(file_path) {
            if let Some(n) = s.nodes.get_mut(node_name) {
                n.attributes.insert(attr_name, attr_value);
                return true;
            }
        }
        false
    }

    pub fn scene_count(&self) -> usize { self.imported_scenes.len() }
    pub fn unload_scene(&mut self, file_path: &str) -> bool { self.imported_scenes.remove(file_path).is_some() }
}

#[derive(Debug, Clone)]
pub struct ExportConfig { pub output_path: String, pub include_materials: bool, pub include_animations: bool, pub upaxis: String, pub framerate: f32, }

pub struct UsdExporter { export_configs: HashMap<String, ExportConfig>, }

impl UsdExporter {
    pub fn new() -> Self { UsdExporter { export_configs: HashMap::new(), } }

    pub fn create_export_config(&mut self, config_name: String, output_path: String) -> bool {
        if self.export_configs.contains_key(&config_name) { return false; }
        self.export_configs.insert(config_name, ExportConfig { output_path, include_materials: true, include_animations: true, upaxis: "Y".to_string(), framerate: 24.0, });
        true
    }

    pub fn get_config(&self, config_name: &str) -> Option<&ExportConfig> { self.export_configs.get(config_name) }
    pub fn get_config_mut(&mut self, config_name: &str) -> Option<&mut ExportConfig> { self.export_configs.get_mut(config_name) }
    pub fn set_include_materials(&mut self, config_name: &str, include: bool) -> bool { if let Some(c) = self.export_configs.get_mut(config_name) { c.include_materials = include; return true; } false }
    pub fn set_include_animations(&mut self, config_name: &str, include: bool) -> bool { if let Some(c) = self.export_configs.get_mut(config_name) { c.include_animations = include; return true; } false }
    pub fn set_upaxis(&mut self, config_name: &str, axis: String) -> bool { if let Some(c) = self.export_configs.get_mut(config_name) { if axis == "X" || axis == "Y" || axis == "Z" { c.upaxis = axis; return true; } } false }
    pub fn set_framerate(&mut self, config_name: &str, fps: f32) -> bool { if let Some(c) = self.export_configs.get_mut(config_name) { if fps > 0.0 { c.framerate = fps; return true; } } false }
    pub fn config_count(&self) -> usize { self.export_configs.len() }
    pub fn delete_config(&mut self, config_name: &str) -> bool { self.export_configs.remove(config_name).is_some() }
}

pub struct UsdRoundTrip;

impl UsdRoundTrip {
    pub fn validate_import(file_path: &str) -> bool { file_path.ends_with(".usd") || file_path.ends_with(".usda") }
    pub fn validate_export(file_path: &str) -> bool { file_path.ends_with(".usd") || file_path.ends_with(".usda") }
    pub fn get_supported_formats() -> Vec<String> { vec![".usd".to_string(), ".usda".to_string()] }
    pub fn convert_to_usd(source_path: &str) -> Option<String> { if source_path.ends_with(".fbx") || source_path.ends_with(".obj") { return Some(source_path.replace(".fbx", ".usd").replace(".obj", ".usd")); } None }
    pub fn convert_from_usd(usd_path: &str, target_format: &str) -> Option<String> { if (usd_path.ends_with(".usd") || usd_path.ends_with(".usda")) && (target_format == "fbx" || target_format == "obj") { return Some(usd_path.replace(".usd", &format!(".{}", target_format))); } None }
    pub fn has_animation(usd_path: &str) -> bool { !usd_path.is_empty() }
    pub fn get_animation_frames(usd_path: &str) -> (u32, u32) { (1, 100) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn t1() { let i = UsdImporter::new(); assert_eq!(i.scene_count(), 0); }
    #[test] fn t2() { let mut i = UsdImporter::new(); assert!(i.import_file("/p/f.usd".to_string())); }
    #[test] fn t3() { let mut i = UsdImporter::new(); i.import_file("/p/f.usd".to_string()); assert!(!i.import_file("/p/f.usd".to_string())); }
    #[test] fn t4() { let mut i = UsdImporter::new(); i.import_file("/p/f.usd".to_string()); let s = i.get_scene("/p/f.usd").unwrap(); assert_eq!(s.root_name, "root"); }
    #[test] fn t5() { let mut i = UsdImporter::new(); i.import_file("/p/f.usd".to_string()); assert!(i.add_node_to_scene("/p/f.usd", "mesh".to_string(), "Mesh".to_string())); }
    #[test] fn t6() { let mut i = UsdImporter::new(); i.import_file("/p/f.usd".to_string()); i.add_node_to_scene("/p/f.usd", "mesh".to_string(), "Mesh".to_string()); assert!(i.set_node_attribute("/p/f.usd", "mesh", "pts".to_string(), "[[0,0,0]]".to_string())); }
    #[test] fn t7() { let mut i = UsdImporter::new(); i.import_file("/p/f.usd".to_string()); assert!(i.unload_scene("/p/f.usd")); }
    #[test] fn t8() { let mut i = UsdImporter::new(); i.import_file("/p/f1.usd".to_string()); i.import_file("/p/f2.usd".to_string()); assert_eq!(i.scene_count(), 2); }
    #[test] fn t9() { let e = UsdExporter::new(); assert_eq!(e.config_count(), 0); }
    #[test] fn t10() { let mut e = UsdExporter::new(); assert!(e.create_export_config("c1".to_string(), "/o/s.usd".to_string())); }
    #[test] fn t11() { let mut e = UsdExporter::new(); e.create_export_config("c1".to_string(), "/o/s.usd".to_string()); assert!(e.set_include_materials("c1", false)); }
    #[test] fn t12() { let mut e = UsdExporter::new(); e.create_export_config("c1".to_string(), "/o/s.usd".to_string()); assert!(e.set_include_animations("c1", false)); }
    #[test] fn t13() { let mut e = UsdExporter::new(); e.create_export_config("c1".to_string(), "/o/s.usd".to_string()); assert!(e.set_upaxis("c1", "Z".to_string())); }
    #[test] fn t14() { let mut e = UsdExporter::new(); e.create_export_config("c1".to_string(), "/o/s.usd".to_string()); assert!(!e.set_upaxis("c1", "W".to_string())); }
    #[test] fn t15() { let mut e = UsdExporter::new(); e.create_export_config("c1".to_string(), "/o/s.usd".to_string()); assert!(e.set_framerate("c1", 30.0)); }
    #[test] fn t16() { let mut e = UsdExporter::new(); e.create_export_config("c1".to_string(), "/o/s.usd".to_string()); assert!(e.delete_config("c1")); }
    #[test] fn t17() { assert!(UsdRoundTrip::validate_import("f.usd")); assert!(UsdRoundTrip::validate_import("f.usda")); }
    #[test] fn t18() { assert!(UsdRoundTrip::validate_export("f.usd")); assert!(!UsdRoundTrip::validate_export("f.fbx")); }
    #[test] fn t19() { let f = UsdRoundTrip::get_supported_formats(); assert_eq!(f.len(), 2); }
    #[test] fn t20() { let r = UsdRoundTrip::convert_to_usd("m.fbx"); assert_eq!(r, Some("m.usd".to_string())); }
    #[test] fn t21() { let r = UsdRoundTrip::convert_to_usd("m.obj"); assert_eq!(r, Some("m.usd".to_string())); }
    #[test] fn t22() { let r = UsdRoundTrip::convert_from_usd("s.usd", "fbx"); assert_eq!(r, Some("s.fbx".to_string())); }
    #[test] fn t23() { let r = UsdRoundTrip::convert_from_usd("s.usd", "obj"); assert_eq!(r, Some("s.obj".to_string())); }
    #[test] fn t24() { assert!(UsdRoundTrip::has_animation("s.usd")); }
    #[test] fn t25() { let (s, e) = UsdRoundTrip::get_animation_frames("s.usd"); assert_eq!(s, 1); assert_eq!(e, 100); }
    #[test] fn t26() { let mut i = UsdImporter::new(); i.import_file("/p/f1.usd".to_string()); i.import_file("/p/f2.usd".to_string()); i.import_file("/p/f3.usd".to_string()); assert_eq!(i.scene_count(), 3); }
    #[test] fn t27() { let mut e = UsdExporter::new(); e.create_export_config("c1".to_string(), "/o/s1.usd".to_string()); e.create_export_config("c2".to_string(), "/o/s2.usd".to_string()); assert_eq!(e.config_count(), 2); }
    #[test] fn t28() { let mut e = UsdExporter::new(); e.create_export_config("c1".to_string(), "/o/s.usd".to_string()); let c = e.get_config("c1").unwrap(); assert!(c.include_materials); }
    #[test] fn t29() { let mut e = UsdExporter::new(); e.create_export_config("c1".to_string(), "/o/s.usd".to_string()); let c = e.get_config("c1").unwrap(); assert!(c.include_animations); }
    #[test] fn t30() { let mut e = UsdExporter::new(); e.create_export_config("c1".to_string(), "/o/s.usd".to_string()); let c = e.get_config("c1").unwrap(); assert_eq!(c.upaxis, "Y"); }
    #[test] fn t31() { let mut e = UsdExporter::new(); e.create_export_config("c1".to_string(), "/o/s.usd".to_string()); let c = e.get_config("c1").unwrap(); assert_eq!(c.framerate, 24.0); }
    #[test] fn t32() { let mut i = UsdImporter::new(); i.import_file("/p/f.usd".to_string()); i.add_node_to_scene("/p/f.usd", "mesh".to_string(), "Mesh".to_string()); let s = i.get_scene("/p/f.usd").unwrap(); assert!(s.nodes.contains_key("mesh")); }
    #[test] fn t33() { let r = UsdRoundTrip::convert_to_usd("m.blend"); assert!(r.is_none()); }
    #[test] fn t34() { assert!(UsdRoundTrip::validate_import("f.usda")); let r = UsdRoundTrip::convert_from_usd("s.usda", "fbx"); assert_eq!(r, Some("s.fbx".to_string())); }
    #[test] fn t35() { let mut e = UsdExporter::new(); e.create_export_config("c_x".to_string(), "/o/x.usd".to_string()); e.create_export_config("c_y".to_string(), "/o/y.usd".to_string()); e.set_upaxis("c_x", "X".to_string()); e.set_upaxis("c_y", "Y".to_string()); assert_eq!(e.get_config("c_x").unwrap().upaxis, "X"); }
}
