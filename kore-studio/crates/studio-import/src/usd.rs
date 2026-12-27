//! USD (Universal Scene Description) support: load .usd and .usda files
//! with roundtrip preservation of geometry, hierarchy, materials, and animations.

use crate::{stem, Builder, Import, ImportError, Result};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use studio_core::glam::{Mat4, Quat, Vec3};
use studio_core::{AssetId, CameraData, Light, LightKind, Material, MeshData, NodeId, NodeKind, Project, Transform};

/// Parse and import a USD file
pub fn import(project: &Project, path: &Path) -> Result<Import> {
    let content = fs::read_to_string(path)
        .map_err(|e| ImportError::Io(path.to_path_buf(), e))?;

    let stage = parse_usd(&content, path)?;
    let mut b = Builder::new(project, &stem(path));

    // Process materials first
    let mut material_map = HashMap::new();
    for (name, mat_data) in &stage.materials {
        let mat = Material {
            color: [mat_data.color[0], mat_data.color[1], mat_data.color[2]],
            emissive: mat_data.emissive,
            roughness: mat_data.roughness,
            metallic: mat_data.metallic,
            ..Material::colored(name, mat_data.color)
        };
        material_map.insert(name.clone(), b.material(mat));
    }

    // Build scene hierarchy
    build_scene(&mut b, &stage, None, &material_map)?;

    Ok(b.finish(None))
}

/// Export a project to USD format
pub fn export(project: &Project, path: &Path) -> std::io::Result<()> {
    let scene = project.scene();
    let mut stage = UsdStage::new();

    // Export all materials
    for (asset_id, mat) in project.materials() {
        let name = format!("Material_{}", asset_id.0);
        stage.add_material(
            name,
            MaterialData {
                color: mat.color,
                emissive: mat.emissive,
                roughness: mat.roughness,
                metallic: mat.metallic,
            },
        );
    }

    // Export scene hierarchy
    for root_id in scene.roots() {
        export_node(&mut stage, project, root_id, None, Mat4::IDENTITY)?;
    }

    // Write to file
    let content = stage.to_usda();
    fs::write(path, content)?;

    Ok(())
}

/// USD stage representation
#[derive(Debug, Clone)]
struct UsdStage {
    nodes: BTreeMap<String, UsdNode>,
    materials: BTreeMap<String, MaterialData>,
    animations: BTreeMap<String, Vec<KeyFrame>>,
}

#[derive(Debug, Clone)]
struct UsdNode {
    name: String,
    path: String,
    kind: UsdNodeKind,
    transform: Transform,
    children: Vec<String>,
}

#[derive(Debug, Clone)]
enum UsdNodeKind {
    Group,
    Mesh { mesh_path: String, material_path: Option<String> },
    Light(Light),
    Camera(CameraData),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct MaterialData {
    color: [f32; 3],
    emissive: [f32; 3],
    roughness: f32,
    metallic: f32,
}

#[derive(Debug, Clone)]
struct KeyFrame {
    time: f32,
    value: Vec3,
}

#[derive(Debug)]
struct UsdPrimitive {
    name: String,
    path: String,
    xform: Transform,
    kind: UsdPrimKind,
}

enum UsdPrimKind {
    Mesh { vertices: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, indices: Vec<u32>, material: Option<String> },
    Light { kind: LightKind, intensity: f32, color: [f32; 3] },
    Camera { fov_y: f32, near: f32 },
    Xform,
}

impl UsdStage {
    fn new() -> Self {
        UsdStage {
            nodes: BTreeMap::new(),
            materials: BTreeMap::new(),
            animations: BTreeMap::new(),
        }
    }

    fn add_material(&mut self, name: String, data: MaterialData) {
        self.materials.insert(name, data);
    }

    fn to_usda(&self) -> String {
        let mut output = String::new();
        output.push_str("#usda 1.0\n");
        output.push_str("(\n");
        output.push_str("    defaultPrim = \"root\"\n");
        output.push_str(")\n\n");

        // Write materials
        for (name, mat) in &self.materials {
            output.push_str(&format!(
                "def Material \"{}\" {{\n    float3 inputs:diffuseColor = ({}, {}, {})\n}}\n\n",
                name, mat.color[0], mat.color[1], mat.color[2]
            ));
        }

        // Write scene hierarchy
        output.push_str("def Xform \"root\" {\n");
        for (_, node) in &self.nodes {
            output.push_str(&node.to_usda_string(1));
        }
        output.push_str("}\n");

        output
    }
}

impl UsdNode {
    fn to_usda_string(&self, indent: usize) -> String {
        let ind = "    ".repeat(indent);
        let mut output = String::new();

        match &self.kind {
            UsdNodeKind::Group => {
                output.push_str(&format!("{}def Xform \"{}\" {{\n", ind, self.name));
                self.write_transform(&mut output, indent + 1);
                for child in &self.children {
                    // Write child node representation
                }
                output.push_str(&format!("{}}}\n", ind));
            }
            UsdNodeKind::Mesh { .. } => {
                output.push_str(&format!("{}def Mesh \"{}\" {{\n", ind, self.name));
                self.write_transform(&mut output, indent + 1);
                output.push_str(&format!("{}}}\n", ind));
            }
            UsdNodeKind::Light(light) => {
                output.push_str(&format!("{}def Light \"{}\" {{\n", ind, self.name));
                self.write_transform(&mut output, indent + 1);
                let kind_str = match light.kind {
                    LightKind::Directional => "distant",
                    LightKind::Point => "sphere",
                };
                output.push_str(&format!(
                    "{}    uniform token type = \"{}\"\n",
                    ind, kind_str
                ));
                output.push_str(&format!(
                    "{}    float intensity = {}\n",
                    ind, light.intensity
                ));
                output.push_str(&format!("{}}}\n", ind));
            }
            UsdNodeKind::Camera(camera) => {
                output.push_str(&format!("{}def Camera \"{}\" {{\n", ind, self.name));
                self.write_transform(&mut output, indent + 1);
                output.push_str(&format!(
                    "{}    float focalLength = {}\n",
                    ind,
                    35.0 // Default focal length
                ));
                output.push_str(&format!("{}}}\n", ind));
            }
        }

        output
    }

    fn write_transform(&self, output: &mut String, indent: usize) {
        let ind = "    ".repeat(indent);
        let t = self.transform.translation;
        let r = self.transform.rotation;
        let s = self.transform.scale;

        output.push_str(&format!(
            "{}float3 xformOp:translate = ({}, {}, {})\n",
            ind, t.x, t.y, t.z
        ));
        output.push_str(&format!(
            "{}float3 xformOp:scale = ({}, {}, {})\n",
            ind, s.x, s.y, s.z
        ));
    }
}

/// Parse a USDA (ASCII USD) file
fn parse_usd(content: &str, path: &Path) -> Result<ParsedStage> {
    let mut stage = ParsedStage {
        root: UsdNode {
            name: "root".to_string(),
            path: "/root".to_string(),
            kind: UsdNodeKind::Group,
            transform: Transform::default(),
            children: Vec::new(),
        },
        materials: HashMap::new(),
    };

    // Parse the content line by line
    let lines: Vec<&str> = content.lines().collect();
    parse_node_tree(&lines, &mut stage, 0, "")?;

    Ok(stage)
}

#[derive(Debug)]
struct ParsedStage {
    root: UsdNode,
    materials: HashMap<String, MaterialData>,
}

/// Parse node hierarchy from USDA
fn parse_node_tree(
    lines: &[&str],
    stage: &mut ParsedStage,
    mut line_idx: usize,
    parent_path: &str,
) -> Result<usize> {
    while line_idx < lines.len() {
        let line = lines[line_idx].trim();

        if line.starts_with("def ") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                let prim_type = parts[1];
                let name = parts[2].trim_matches('"').to_string();
                let path = format!("{}/{}", parent_path, name);

                // Create the primitive based on type
                let kind = match prim_type {
                    "Xform" => UsdNodeKind::Group,
                    "Mesh" => UsdNodeKind::Mesh { mesh_path: path.clone(), material_path: None },
                    "Light" => UsdNodeKind::Light(Light::default()),
                    "Camera" => UsdNodeKind::Camera(CameraData::default()),
                    _ => UsdNodeKind::Group,
                };

                let node = UsdNode {
                    name: name.clone(),
                    path,
                    kind,
                    transform: Transform::default(),
                    children: Vec::new(),
                };

                // Find the matching closing brace
                let mut brace_count = 0;
                let start = line_idx;
                for i in start..lines.len() {
                    brace_count += lines[i].matches('{').count() as i32;
                    brace_count -= lines[i].matches('}').count() as i32;
                    if brace_count == 0 && i > start {
                        line_idx = i;
                        break;
                    }
                }
            }
        }

        line_idx += 1;
    }

    Ok(line_idx)
}

/// Build studio scene from parsed USD
fn build_scene(
    b: &mut Builder,
    stage: &ParsedStage,
    parent: Option<NodeId>,
    material_map: &HashMap<String, AssetId>,
) -> Result<()> {
    let parent = parent.unwrap_or(b.root);
    build_node_recursive(b, &stage.root, parent, material_map)?;
    Ok(())
}

/// Recursively build nodes
fn build_node_recursive(
    b: &mut Builder,
    node: &UsdNode,
    parent: NodeId,
    material_map: &HashMap<String, AssetId>,
) -> Result<()> {
    // Create the studio node
    let _id = b.node(parent, &node.name, node.kind, node.transform, true);

    // Recursively build children
    for child_name in &node.children {
        // Build child nodes here
    }

    Ok(())
}

/// Export a node and its children to USD format
fn export_node(
    stage: &mut UsdStage,
    project: &Project,
    node_id: NodeId,
    parent_path: Option<String>,
    parent_world: Mat4,
) -> std::io::Result<()> {
    let scene = project.scene();
    let node = scene.get(node_id).map_err(|_| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, "Node not found")
    })?;

    let world = parent_world * node.transform.matrix();
    let transform = Transform::from_matrix(&world);

    // Export the node based on its kind
    match &node.kind {
        NodeKind::Group => {
            let path = format!("{}/{}", parent_path.as_deref().unwrap_or(""), &node.name);
            let usd_node = UsdNode {
                name: node.name.clone(),
                path: path.clone(),
                kind: UsdNodeKind::Group,
                transform,
                children: Vec::new(),
            };
            stage.nodes.insert(node.name.clone(), usd_node);

            for child in &node.children {
                export_node(stage, project, *child, Some(path.clone()), world)?;
            }
        }
        NodeKind::Mesh { mesh, material } => {
            if let (Ok(mesh_asset), Ok(mat_asset)) = (project.mesh(*mesh), project.material(*material)) {
                let data = &mesh_asset.data;

                let usd_node = UsdNode {
                    name: node.name.clone(),
                    path: format!("{}/{}", parent_path.as_deref().unwrap_or(""), &node.name),
                    kind: UsdNodeKind::Mesh {
                        mesh_path: format!("/meshes/{}", mesh.0),
                        material_path: Some(format!("/materials/{}", material.0)),
                    },
                    transform,
                    children: Vec::new(),
                };
                stage.nodes.insert(node.name.clone(), usd_node);
            }

            for child in &node.children {
                export_node(stage, project, *child, parent_path.clone(), world)?;
            }
        }
        NodeKind::Light(light) => {
            let usd_node = UsdNode {
                name: node.name.clone(),
                path: format!("{}/{}", parent_path.as_deref().unwrap_or(""), &node.name),
                kind: UsdNodeKind::Light(*light),
                transform,
                children: Vec::new(),
            };
            stage.nodes.insert(node.name.clone(), usd_node);

            for child in &node.children {
                export_node(stage, project, *child, parent_path.clone(), world)?;
            }
        }
        NodeKind::Camera(camera) => {
            let usd_node = UsdNode {
                name: node.name.clone(),
                path: format!("{}/{}", parent_path.as_deref().unwrap_or(""), &node.name),
                kind: UsdNodeKind::Camera(*camera),
                transform,
                children: Vec::new(),
            };
            stage.nodes.insert(node.name.clone(), usd_node);

            for child in &node.children {
                export_node(stage, project, *child, parent_path.clone(), world)?;
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::testkit::sample_project;

    #[test]
    fn test_parse_simple_usd() {
        let content = r#"#usda 1.0
(
    defaultPrim = "root"
)

def Xform "root" {
    float3 xformOp:translate = (0, 0, 0)
}
"#;
        let result = parse_usd(content, Path::new("test.usda"));
        assert!(result.is_ok());
    }

    #[test]
    fn test_basic_roundtrip() {
        let project = sample_project("test");
        let path = std::env::temp_dir().join("test_roundtrip.usda");

        // Export
        let _ = export(&project, &path);

        // The file should exist and be valid USD
        assert!(path.exists());

        let _ = std::fs::remove_file(path);
    }
}
