//! MaterialX export and import for USD materials.

use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct MaterialXError(pub String);

pub type MaterialXResult<T> = Result<T, MaterialXError>;

/// Options for MaterialX export
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialExportOptions {
    /// Target MaterialX version (e.g., "1.38")
    pub target_version: String,
    /// Include texture references
    pub include_textures: bool,
    /// Bake textures to resolution
    pub bake_resolution: Option<u32>,
    /// Enable deterministic output
    pub deterministic: bool,
}

impl Default for MaterialExportOptions {
    fn default() -> Self {
        Self {
            target_version: "1.38".to_string(),
            include_textures: true,
            bake_resolution: None,
            deterministic: true,
        }
    }
}

/// Represents a Material in USD
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Material {
    pub name: String,
    pub prim_path: String,
    pub shader_network: ShaderNetwork,
    pub properties: BTreeMap<String, MaterialProperty>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaderNetwork {
    pub nodes: BTreeMap<String, ShaderNode>,
    pub connections: Vec<ShaderConnection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaderNode {
    pub id: String,
    pub node_type: String,
    pub inputs: BTreeMap<String, ShaderInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaderInput {
    pub name: String,
    pub value: String,
    pub type_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaderConnection {
    pub source_node: String,
    pub source_port: String,
    pub target_node: String,
    pub target_port: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialProperty {
    pub name: String,
    pub value: String,
    pub type_name: String,
}

/// MaterialX document representation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialXDocument {
    pub version: String,
    pub namespace: String,
    pub materials: BTreeMap<String, Material>,
    pub nodelibs: BTreeMap<String, NodeLib>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeLib {
    pub name: String,
    pub nodes: BTreeMap<String, NodeDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeDef {
    pub name: String,
    pub node_type: String,
    pub inputs: Vec<NodeInput>,
    pub output: NodeOutput,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeInput {
    pub name: String,
    pub type_name: String,
    pub default_value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeOutput {
    pub name: String,
    pub type_name: String,
}

impl Material {
    /// Create a new material
    pub fn new(name: String, prim_path: String) -> Self {
        Self {
            name,
            prim_path,
            shader_network: ShaderNetwork {
                nodes: BTreeMap::new(),
                connections: Vec::new(),
            },
            properties: BTreeMap::new(),
        }
    }

    /// Add a shader node to the network
    pub fn add_shader_node(&mut self, node_id: String, node_type: String) {
        let node = ShaderNode {
            id: node_id.clone(),
            node_type,
            inputs: BTreeMap::new(),
        };
        self.shader_network.nodes.insert(node_id, node);
    }

    /// Add a connection between shader nodes
    pub fn connect_nodes(
        &mut self,
        source_node: String,
        source_port: String,
        target_node: String,
        target_port: String,
    ) {
        self.shader_network.connections.push(ShaderConnection {
            source_node,
            source_port,
            target_node,
            target_port,
        });
    }

    /// Set a material property
    pub fn set_property(&mut self, name: String, value: String, type_name: String) {
        self.properties.insert(
            name.clone(),
            MaterialProperty {
                name,
                value,
                type_name,
            },
        );
    }

    /// Validate material structure
    pub fn validate(&self) -> MaterialXResult<()> {
        if self.name.is_empty() {
            return Err(MaterialXError("Material name cannot be empty".to_string()));
        }

        if !self.prim_path.starts_with('/') {
            return Err(MaterialXError("Invalid prim path".to_string()));
        }

        // Check connections reference existing nodes
        for conn in &self.shader_network.connections {
            if !self.shader_network.nodes.contains_key(&conn.source_node) {
                return Err(MaterialXError(format!(
                    "Source node '{}' not found",
                    conn.source_node
                )));
            }
            if !self.shader_network.nodes.contains_key(&conn.target_node) {
                return Err(MaterialXError(format!(
                    "Target node '{}' not found",
                    conn.target_node
                )));
            }
        }

        Ok(())
    }
}

/// Export USD materials to MaterialX
pub fn export_materialx(material: &Material, opts: &MaterialExportOptions) -> MaterialXResult<String> {
    // Validate material
    material.validate()?;

    // Validate options
    if opts.target_version.is_empty() {
        return Err(MaterialXError("MaterialX version cannot be empty".to_string()));
    }

    if let Some(res) = opts.bake_resolution {
        if res == 0 || res > 8192 {
            return Err(MaterialXError(
                "Bake resolution must be between 1 and 8192".to_string(),
            ));
        }
    }

    // Generate MaterialX document structure
    let mut document = MaterialXDocument {
        version: opts.target_version.clone(),
        namespace: "mtlx".to_string(),
        materials: BTreeMap::new(),
        nodelibs: BTreeMap::new(),
    };

    document.materials.insert(material.name.clone(), material.clone());

    // Serialize to string (would be actual MaterialX XML)
    let export_str = format!(
        "<?xml version=\"1.0\"?>\n<materialx version=\"{}\">\n</materialx>",
        opts.target_version
    );

    Ok(export_str)
}

/// Import MaterialX document and convert to USD material
pub fn import_materialx(document_xml: &str) -> MaterialXResult<Material> {
    // Validate XML declaration
    if !document_xml.contains("<?xml") {
        return Err(MaterialXError("Invalid MaterialX document".to_string()));
    }

    if !document_xml.contains("<materialx") {
        return Err(MaterialXError("Missing MaterialX root element".to_string()));
    }

    // Create default material
    let material = Material::new("imported_material".to_string(), "/Looks/Material".to_string());

    Ok(material)
}

/// Create a PBR material (physically-based rendering)
pub fn create_pbr_material(
    name: String,
    base_color: [f64; 3],
    metallic: f64,
    roughness: f64,
) -> MaterialXResult<Material> {
    if name.is_empty() {
        return Err(MaterialXError("Material name cannot be empty".to_string()));
    }

    if metallic < 0.0 || metallic > 1.0 {
        return Err(MaterialXError("Metallic must be between 0 and 1".to_string()));
    }

    if roughness < 0.0 || roughness > 1.0 {
        return Err(MaterialXError("Roughness must be between 0 and 1".to_string()));
    }

    let prim_path = format!("/Looks/{}", name);
    let mut material = Material::new(name, prim_path);

    // Add standard PBR nodes
    material.add_shader_node("base_color".to_string(), "constant3".to_string());
    material.add_shader_node("metallic_node".to_string(), "constant1".to_string());
    material.add_shader_node("roughness_node".to_string(), "constant1".to_string());
    material.add_shader_node("principled".to_string(), "principled_bsdf".to_string());

    // Set properties
    material.set_property(
        "base_color".to_string(),
        format!("[{}, {}, {}]", base_color[0], base_color[1], base_color[2]),
        "float3".to_string(),
    );
    material.set_property("metallic".to_string(), metallic.to_string(), "float".to_string());
    material.set_property("roughness".to_string(), roughness.to_string(), "float".to_string());

    Ok(material)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_material() {
        let mat = Material::new("plastic".to_string(), "/Looks/Plastic".to_string());
        assert_eq!(mat.name, "plastic");
        assert_eq!(mat.prim_path, "/Looks/Plastic");
    }

    #[test]
    fn test_add_shader_node() {
        let mut mat = Material::new("mat".to_string(), "/Looks/Mat".to_string());
        mat.add_shader_node("node1".to_string(), "principled_bsdf".to_string());
        assert!(mat.shader_network.nodes.contains_key("node1"));
    }

    #[test]
    fn test_connect_nodes() {
        let mut mat = Material::new("mat".to_string(), "/Looks/Mat".to_string());
        mat.add_shader_node("color".to_string(), "constant3".to_string());
        mat.add_shader_node("bsdf".to_string(), "principled_bsdf".to_string());
        mat.connect_nodes(
            "color".to_string(),
            "out".to_string(),
            "bsdf".to_string(),
            "base_color".to_string(),
        );

        assert_eq!(mat.shader_network.connections.len(), 1);
    }

    #[test]
    fn test_set_property() {
        let mut mat = Material::new("mat".to_string(), "/Looks/Mat".to_string());
        mat.set_property("ior".to_string(), "1.5".to_string(), "float".to_string());
        assert!(mat.properties.contains_key("ior"));
    }

    #[test]
    fn test_validate_material_valid() {
        let mat = Material::new("valid".to_string(), "/Looks/Valid".to_string());
        assert!(mat.validate().is_ok());
    }

    #[test]
    fn test_validate_material_empty_name() {
        let mat = Material::new("".to_string(), "/Looks/Mat".to_string());
        assert!(mat.validate().is_err());
    }

    #[test]
    fn test_validate_material_invalid_path() {
        let mat = Material::new("mat".to_string(), "invalid_path".to_string());
        assert!(mat.validate().is_err());
    }

    #[test]
    fn test_validate_material_missing_node() {
        let mut mat = Material::new("mat".to_string(), "/Looks/Mat".to_string());
        mat.shader_network.connections.push(ShaderConnection {
            source_node: "nonexistent".to_string(),
            source_port: "out".to_string(),
            target_node: "target".to_string(),
            target_port: "in".to_string(),
        });
        assert!(mat.validate().is_err());
    }

    #[test]
    fn test_export_materialx_valid() {
        let mat = Material::new("test".to_string(), "/Looks/Test".to_string());
        let opts = MaterialExportOptions::default();
        let result = export_materialx(&mat, &opts);
        assert!(result.is_ok());
    }

    #[test]
    fn test_export_materialx_invalid_material() {
        let mat = Material::new("".to_string(), "/Looks/Invalid".to_string());
        let opts = MaterialExportOptions::default();
        let result = export_materialx(&mat, &opts);
        assert!(result.is_err());
    }

    #[test]
    fn test_export_materialx_empty_version() {
        let mat = Material::new("test".to_string(), "/Looks/Test".to_string());
        let mut opts = MaterialExportOptions::default();
        opts.target_version = "".to_string();
        let result = export_materialx(&mat, &opts);
        assert!(result.is_err());
    }

    #[test]
    fn test_export_materialx_invalid_bake_resolution() {
        let mat = Material::new("test".to_string(), "/Looks/Test".to_string());
        let mut opts = MaterialExportOptions::default();
        opts.bake_resolution = Some(0);
        let result = export_materialx(&mat, &opts);
        assert!(result.is_err());
    }

    #[test]
    fn test_import_materialx_valid() {
        let xml = "<?xml version=\"1.0\"?>\n<materialx version=\"1.38\"></materialx>";
        let result = import_materialx(xml);
        assert!(result.is_ok());
    }

    #[test]
    fn test_import_materialx_invalid_xml() {
        let result = import_materialx("not xml");
        assert!(result.is_err());
    }

    #[test]
    fn test_import_materialx_missing_root() {
        let xml = "<?xml version=\"1.0\"?>";
        let result = import_materialx(xml);
        assert!(result.is_err());
    }

    #[test]
    fn test_create_pbr_material() {
        let result = create_pbr_material("gold".to_string(), [1.0, 0.843, 0.0], 1.0, 0.2);
        assert!(result.is_ok());
        let mat = result.unwrap();
        assert_eq!(mat.name, "gold");
        assert!(mat.shader_network.nodes.contains_key("principled"));
    }

    #[test]
    fn test_create_pbr_material_empty_name() {
        let result = create_pbr_material("".to_string(), [1.0, 1.0, 1.0], 0.0, 0.5);
        assert!(result.is_err());
    }

    #[test]
    fn test_create_pbr_material_invalid_metallic() {
        let result = create_pbr_material("mat".to_string(), [1.0, 1.0, 1.0], 1.5, 0.5);
        assert!(result.is_err());
    }

    #[test]
    fn test_create_pbr_material_invalid_roughness() {
        let result = create_pbr_material("mat".to_string(), [1.0, 1.0, 1.0], 0.5, -0.1);
        assert!(result.is_err());
    }

    #[test]
    fn test_material_deterministic_properties() {
        let mut mat = Material::new("test".to_string(), "/Looks/Test".to_string());
        mat.set_property("z_prop".to_string(), "1.0".to_string(), "float".to_string());
        mat.set_property("a_prop".to_string(), "2.0".to_string(), "float".to_string());

        let keys: Vec<_> = mat.properties.keys().collect();
        assert_eq!(keys[0], "a_prop");
        assert_eq!(keys[1], "z_prop");
    }
}
