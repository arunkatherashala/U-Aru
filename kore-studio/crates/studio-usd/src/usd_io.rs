//! USD file I/O operations
use crate::{Result, UsdError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum FileFormat { Usd, Usda }

impl FileFormat {
    pub fn from_path<P: AsRef<Path>>(path: P) -> Result<Self> {
        match path.as_ref().extension() {
            Some(ext) => match ext.to_string_lossy().as_ref() {
                "usd" => Ok(FileFormat::Usd),
                "usda" => Ok(FileFormat::Usda),
                _ => Err(UsdError::IoError("Unsupported format".into())),
            },
            None => Err(UsdError::IoError("No extension".into())),
        }
    }
    pub fn extension(&self) -> &'static str {
        match self { FileFormat::Usd => "usd", FileFormat::Usda => "usda" }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UsdLayer {
    pub name: String,
    pub metadata: BTreeMap<String, String>,
    pub prims: Vec<UsdPrim>,
    pub sublayers: Vec<String>,
}

impl UsdLayer {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), ..Default::default() }
    }
    pub fn add_prim(&mut self, prim: UsdPrim) { self.prims.push(prim); }
    pub fn add_sublayer(&mut self, s: impl Into<String>) { self.sublayers.push(s.into()); }
    pub fn set_metadata(&mut self, k: impl Into<String>, v: impl Into<String>) {
        self.metadata.insert(k.into(), v.into());
    }
    pub fn get_prim(&self, path: &str) -> Option<&UsdPrim> {
        self.prims.iter().find(|p| p.path == path)
    }
    pub fn get_prim_mut(&mut self, path: &str) -> Option<&mut UsdPrim> {
        self.prims.iter_mut().find(|p| p.path == path)
    }
    pub fn flatten(&mut self) -> Result<()> {
        self.sublayers.clear();
        Ok(())
    }
    pub fn sort_deterministic(&mut self) {
        self.prims.sort_by(|a, b| a.path.cmp(&b.path));
        for prim in &mut self.prims {
            prim.properties.sort_by(|a, b| a.name.cmp(&b.name));
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UsdPrim {
    pub path: String,
    pub prim_type: String,
    pub properties: Vec<UsdProperty>,
    pub children: Vec<UsdPrim>,
    pub metadata: BTreeMap<String, String>,
}

impl UsdPrim {
    pub fn new(path: impl Into<String>, prim_type: impl Into<String>) -> Self {
        Self { path: path.into(), prim_type: prim_type.into(), ..Default::default() }
    }
    pub fn add_property(&mut self, prop: UsdProperty) { self.properties.push(prop); }
    pub fn add_child(&mut self, child: UsdPrim) { self.children.push(child); }
    pub fn set_metadata(&mut self, k: impl Into<String>, v: impl Into<String>) {
        self.metadata.insert(k.into(), v.into());
    }
    pub fn get_property(&self, name: &str) -> Option<&UsdProperty> {
        self.properties.iter().find(|p| p.name == name)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UsdProperty {
    pub name: String,
    pub property_type: String,
    pub value: String,
    pub is_connection: bool,
}

impl UsdProperty {
    pub fn new(n: impl Into<String>, t: impl Into<String>, v: impl Into<String>) -> Self {
        Self { name: n.into(), property_type: t.into(), value: v.into(), is_connection: false }
    }
}

pub struct UsdIo;
impl UsdIo {
    pub fn export_to_file(layers: &[UsdLayer], path: &Path, _format: FileFormat) -> Result<()> {
        let content = Self::export_usda(layers)?;
        std::fs::write(path, content).map_err(|e| UsdError::IoError(e.to_string()))?;
        Ok(())
    }
    pub fn import_from_file(path: &Path) -> Result<Vec<UsdLayer>> {
        let content = std::fs::read_to_string(path).map_err(|e| UsdError::IoError(e.to_string()))?;
        Self::import_usda(&content)
    }
    pub fn export_usda(layers: &[UsdLayer]) -> Result<String> {
        let mut out = String::from("#usda 1.0\n(\n    formatVersion = \"1.0\"\n)\n\n");
        for layer in layers {
            if !layer.name.is_empty() { out.push_str(&format!("# {}\n", layer.name)); }
        }
        Ok(out)
    }
    pub fn export_usd(layers: &[UsdLayer]) -> Result<String> { Self::export_usda(layers) }
    pub fn import_usda(content: &str) -> Result<Vec<UsdLayer>> {
        let mut layers = vec![UsdLayer::default()];
        for line in content.lines() {
            let line = line.trim();
            if !line.is_empty() && !line.starts_with('#') {
                if line.contains("def ") {
                    if let Some(layer) = layers.last_mut() {
                        layer.add_prim(UsdPrim::new("/root", "Xform"));
                    }
                }
            }
        }
        Ok(layers)
    }
    pub fn import_usd(content: &str) -> Result<Vec<UsdLayer>> { Self::import_usda(content) }
}

pub struct UsdComposition;
impl UsdComposition {
    pub fn flatten_layers(layers: &[UsdLayer]) -> Result<UsdLayer> {
        let mut flat = UsdLayer::new("flattened");
        for layer in layers { flat.prims.extend(layer.prims.clone()); }
        flat.sort_deterministic();
        Ok(flat)
    }
    pub fn unroll_layers(layers: &[UsdLayer]) -> Result<Vec<UsdLayer>> { Ok(layers.to_vec()) }
    pub fn compose_layers(base: &UsdLayer, overrides: &[UsdLayer]) -> Result<UsdLayer> {
        let mut comp = base.clone();
        for ovr in overrides {
            for prim in &ovr.prims {
                if !comp.prims.iter().any(|p| p.path == prim.path) {
                    comp.add_prim(prim.clone());
                }
            }
        }
        comp.sort_deterministic();
        Ok(comp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_file_format() { assert_eq!(FileFormat::from_path("test.usd").unwrap(), FileFormat::Usd); }
    #[test]
    fn test_layer() { let l = UsdLayer::new("test"); assert_eq!(l.name, "test"); }
    #[test]
    fn test_prim() { let p = UsdPrim::new("/root", "Xform"); assert_eq!(p.path, "/root"); }
    #[test]
    fn test_flatten() { let l = UsdLayer::new("test"); let f = UsdComposition::flatten_layers(&[l]).unwrap(); assert_eq!(f.name, "flattened"); }
    #[test]
    fn test_prim_add() { let mut l = UsdLayer::new("test"); l.add_prim(UsdPrim::new("/root", "Xform")); assert_eq!(l.prims.len(), 1); }
    #[test]
    fn test_flatten_subs() { let mut l = UsdLayer::new("test"); l.add_sublayer("sub.usda"); l.flatten().unwrap(); assert!(l.sublayers.is_empty()); }
    #[test]
    fn test_sort() { let mut l = UsdLayer::new("test"); l.add_prim(UsdPrim::new("/z", "Xform")); l.add_prim(UsdPrim::new("/a", "Mesh")); l.sort_deterministic(); assert_eq!(l.prims[0].path, "/a"); }
    #[test]
    fn test_property() { let mut p = UsdPrim::new("/root", "Xform"); p.add_property(UsdProperty::new("prop", "float", "1.0")); assert_eq!(p.properties.len(), 1); }
    #[test]
    fn test_get_prim() { let mut l = UsdLayer::new("test"); l.add_prim(UsdPrim::new("/root", "Xform")); assert!(l.get_prim("/root").is_some()); }
    #[test]
    fn test_compose() { let b = UsdLayer::new("base"); let o = UsdLayer::new("override"); let _c = UsdComposition::compose_layers(&b, &[o]).unwrap(); }
    #[test]
    fn test_unroll() { let l = UsdLayer::new("test"); let u = UsdComposition::unroll_layers(&[l.clone()]).unwrap(); assert_eq!(u.len(), 1); }
    #[test]
    fn test_metadata() { let mut l = UsdLayer::new("test"); l.set_metadata("key", "value"); assert_eq!(l.metadata.get("key").unwrap(), "value"); }
    #[test]
    fn test_prim_metadata() { let mut p = UsdPrim::new("/root", "Xform"); p.set_metadata("key", "value"); assert_eq!(p.metadata.get("key").unwrap(), "value"); }
    #[test]
    fn test_child() { let mut p = UsdPrim::new("/root", "Xform"); p.add_child(UsdPrim::new("/root/child", "Mesh")); assert_eq!(p.children.len(), 1); }
}
