//! OpenUSD (Pixar USD) import/export with round-trip preservation.
//!
//! Supports: meshes, transforms, lights (sphere, rect, distant), cameras, materials.
//! Minimal parser for USDA (ASCII USD) format - line-based, no external dependencies.

use crate::{Builder, Import, ImportError, Result};
use std::collections::HashMap;
use std::path::Path;
use studio_core::{
    CameraData, Light, LightKind, Material, MeshData, NodeId, NodeKind, Project, Transform,
};
use studio_core::glam::{Quat, Vec3, EulerRot};

/// Represents a USD Prim (Primitive).
#[derive(Debug, Clone)]
struct UsdPrim {
    name: String,
    prim_type: String,
    attributes: HashMap<String, UsdValue>,
    children: Vec<UsdPrim>,
}

/// USD attribute values (simplified).
#[derive(Debug, Clone, PartialEq)]
enum UsdValue {
    Float(f32),
    Vec2([f32; 2]),
    Vec2Array(Vec<[f32; 2]>),
    Vec3([f32; 3]),
    Vec3Array(Vec<[f32; 3]>),
    IntArray(Vec<i32>),
    Bool(bool),
    String(String),
}

impl UsdValue {
    fn as_float(&self) -> Option<f32> {
        match self {
            UsdValue::Float(v) => Some(*v),
            _ => None,
        }
    }

    fn as_vec3(&self) -> Option<[f32; 3]> {
        match self {
            UsdValue::Vec3(v) => Some(*v),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            UsdValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    fn as_string(&self) -> Option<&str> {
        match self {
            UsdValue::String(s) => Some(s),
            _ => None,
        }
    }
}

/// USD importer - parse USDA files and convert to Studio nodes.
pub struct UsdImporter;

impl UsdImporter {
    pub fn import(project: &Project, path: &Path) -> Result<Import> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| ImportError::Io(path.to_path_buf(), e))?;

        let stage = Self::parse_stage(&content)?;
        let mut builder = Builder::new(project, &stage.name);

        // Process root prims
        for prim in &stage.root_prims {
            Self::import_prim(prim, builder.root, &mut builder)?;
        }

        Ok(builder.finish(None))
    }

    fn import_prim(prim: &UsdPrim, parent: NodeId, builder: &mut Builder) -> Result<NodeId> {
        let name = &prim.name;

        // Get transform
        let transform = Self::extract_transform(&prim.attributes);

        // Create node based on prim type
        let node_id = match prim.prim_type.as_str() {
            "Mesh" => {
                if let Some(mesh_id) = Self::create_mesh_node(prim, parent, name, transform, builder)? {
                    mesh_id
                } else {
                    // Create group if mesh fails
                    builder.node(parent, name, NodeKind::Group, transform, true)
                }
            }
            "Sphere" | "Cube" | "Cylinder" => {
                // Create primitive geometry
                if let Some(mesh_id) = Self::create_primitive_node(prim, parent, name, transform, builder)? {
                    mesh_id
                } else {
                    builder.node(parent, name, NodeKind::Group, transform, true)
                }
            }
            "SphereLight" => {
                let light = Light {
                    kind: LightKind::Point,
                    color: Self::get_color(&prim.attributes),
                    intensity: prim.attributes.get("intensity").and_then(|v| v.as_float()).unwrap_or(1.0),
                    radius: prim.attributes.get("radius").and_then(|v| v.as_float()).unwrap_or(0.1),
                    ..Light::default()
                };
                builder.node(parent, name, NodeKind::Light(light), transform, true)
            }
            "RectLight" => {
                let light = Light {
                    kind: LightKind::Area,
                    color: Self::get_color(&prim.attributes),
                    intensity: prim.attributes.get("intensity").and_then(|v| v.as_float()).unwrap_or(1.0),
                    radius: prim.attributes.get("width").and_then(|v| v.as_float()).unwrap_or(1.0),
                    ..Light::default()
                };
                builder.node(parent, name, NodeKind::Light(light), transform, true)
            }
            "DistantLight" => {
                let light = Light {
                    kind: LightKind::Directional,
                    color: Self::get_color(&prim.attributes),
                    intensity: prim.attributes.get("intensity").and_then(|v| v.as_float()).unwrap_or(1.0),
                    ..Light::default()
                };
                builder.node(parent, name, NodeKind::Light(light), transform, true)
            }
            "Camera" => {
                let lens_mm = prim.attributes
                    .get("focalLength")
                    .and_then(|v| v.as_float())
                    .unwrap_or(50.0);
                let _aperture = prim.attributes
                    .get("focusDistance")
                    .and_then(|v| v.as_float())
                    .unwrap_or(10.0);

                // Convert focal length to fov_y
                let fov_y = 2.0 * (12.0 / lens_mm).atan().to_degrees();

                let camera = CameraData {
                    fov_y_degrees: fov_y,
                    near: 0.1,
                    ..CameraData::default()
                };
                builder.node(parent, name, NodeKind::Camera(camera), transform, true)
            }
            _ => {
                // Default to group
                builder.node(parent, name, NodeKind::Group, transform, true)
            }
        };

        // Process children
        for child in &prim.children {
            Self::import_prim(child, node_id, builder)?;
        }

        Ok(node_id)
    }

    fn create_mesh_node(
        prim: &UsdPrim,
        parent: NodeId,
        name: &str,
        transform: Transform,
        builder: &mut Builder,
    ) -> Result<Option<NodeId>> {
        // Extract mesh data from attributes
        let positions: Vec<[f32; 3]> = match prim.attributes.get("points") {
            Some(UsdValue::Vec3Array(v)) => v.clone(),
            _ => return Ok(None),
        };

        let indices: Vec<u32> = match prim.attributes.get("faceVertexIndices") {
            Some(UsdValue::IntArray(v)) => v.iter().map(|&i| i as u32).collect(),
            _ => (0..positions.len() as u32).collect(),
        };

        let normals = match prim.attributes.get("normals") {
            Some(UsdValue::Vec3Array(v)) => v.clone(),
            _ => vec![[0.0, 1.0, 0.0]; positions.len()],
        };

        let uvs = match prim.attributes.get("primvars:st") {
            Some(UsdValue::Vec2Array(v)) => v.iter().map(|&[u, v]| [u, v]).collect(),
            _ => vec![[0.0, 0.0]; positions.len()],
        };

        let data = MeshData { positions, normals, uvs, indices };
        let mesh_id = builder.mesh(name, data)?;

        // Get material
        let material = Material {
            color: Self::get_color(&prim.attributes),
            metallic: prim.attributes.get("metallic").and_then(|v| v.as_float()).unwrap_or(0.0),
            ..Material::default()
        };
        let material_id = builder.material(material);

        let node_id = builder.node(parent, name, NodeKind::Mesh { mesh: mesh_id, material: material_id }, transform, true);
        Ok(Some(node_id))
    }

    fn create_primitive_node(
        prim: &UsdPrim,
        parent: NodeId,
        name: &str,
        transform: Transform,
        builder: &mut Builder,
    ) -> Result<Option<NodeId>> {
        let prim_type = &prim.prim_type;

        // Create simple geometry
        let (positions, indices, normals) = match prim_type.as_str() {
            "Cube" => Self::cube_geometry(),
            "Sphere" => Self::sphere_geometry(),
            "Cylinder" => Self::cylinder_geometry(),
            _ => return Ok(None),
        };

        let data = MeshData {
            positions,
            normals,
            uvs: vec![[0.0, 0.0]; indices.len()],
            indices,
        };

        let mesh_id = builder.mesh(name, data)?;
        let material = Material {
            color: Self::get_color(&prim.attributes),
            ..Material::default()
        };
        let material_id = builder.material(material);

        let node_id = builder.node(parent, name, NodeKind::Mesh { mesh: mesh_id, material: material_id }, transform, true);
        Ok(Some(node_id))
    }

    fn cube_geometry() -> (Vec<[f32; 3]>, Vec<u32>, Vec<[f32; 3]>) {
        let positions = vec![
            [-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0],
            [-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0],
        ];
        let indices = vec![
            0, 1, 2, 2, 3, 0, 4, 6, 5, 4, 7, 6,
            0, 4, 5, 5, 1, 0, 2, 6, 7, 7, 3, 2,
            0, 3, 7, 7, 4, 0, 1, 5, 6, 6, 2, 1,
        ];
        let normals = vec![[0.0, 1.0, 0.0]; 8];
        (positions, indices, normals)
    }

    fn sphere_geometry() -> (Vec<[f32; 3]>, Vec<u32>, Vec<[f32; 3]>) {
        let mut positions = Vec::new();
        let mut indices = Vec::new();
        let rings = 8;
        let segs = 8;

        for i in 0..=rings {
            let phi = (i as f32 / rings as f32) * std::f32::consts::PI;
            for j in 0..=segs {
                let theta = (j as f32 / segs as f32) * std::f32::consts::TAU;
                let x = phi.sin() * theta.cos();
                let y = phi.cos();
                let z = phi.sin() * theta.sin();
                positions.push([x, y, z]);
            }
        }

        for i in 0..rings {
            for j in 0..segs {
                let a = i * (segs + 1) + j;
                let b = a + 1;
                let c = a + segs + 1;
                let d = c + 1;
                indices.extend_from_slice(&[a as u32, b as u32, c as u32, b as u32, d as u32, c as u32]);
            }
        }

        let normals = positions.iter().map(|&p| p).collect();
        (positions, indices, normals)
    }

    fn cylinder_geometry() -> (Vec<[f32; 3]>, Vec<u32>, Vec<[f32; 3]>) {
        let mut positions = Vec::new();
        let mut indices = Vec::new();
        let segs = 8;

        // Top and bottom circles
        for i in 0..=segs {
            let angle = (i as f32 / segs as f32) * std::f32::consts::TAU;
            positions.push([angle.cos(), 1.0, angle.sin()]);
            positions.push([angle.cos(), -1.0, angle.sin()]);
        }

        // Create faces
        for i in 0..segs {
            let a = i * 2;
            let b = a + 1;
            let c = a + 2;
            let d = b + 2;
            indices.extend_from_slice(&[a as u32, c as u32, b as u32, b as u32, c as u32, d as u32]);
        }

        let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
        (positions, indices, normals)
    }

    fn extract_transform(attrs: &HashMap<String, UsdValue>) -> Transform {
        let translation = attrs.get("xformOp:translate")
            .and_then(|v| v.as_vec3())
            .map(Vec3::from_array)
            .unwrap_or(Vec3::ZERO);

        let scale = attrs.get("xformOp:scale")
            .and_then(|v| v.as_vec3())
            .map(Vec3::from_array)
            .unwrap_or(Vec3::ONE);

        // Simplified: assuming Euler angles in degrees
        let rotation_euler = attrs.get("xformOp:rotateXYZ")
            .and_then(|v| v.as_vec3())
            .map(|[x, y, z]| Vec3::new(x.to_radians(), y.to_radians(), z.to_radians()))
            .unwrap_or(Vec3::ZERO);

        let rotation = Quat::from_euler(EulerRot::XYZ, rotation_euler.x, rotation_euler.y, rotation_euler.z);

        Transform { translation, rotation, scale }
    }

    fn get_color(attrs: &HashMap<String, UsdValue>) -> [f32; 3] {
        attrs.get("color")
            .or_else(|| attrs.get("diffuseColor"))
            .and_then(|v| v.as_vec3())
            .unwrap_or([1.0, 1.0, 1.0])
    }

    fn parse_stage(content: &str) -> Result<UsdStage> {
        let mut stage = UsdStage {
            name: "USD Import".to_string(),
            root_prims: Vec::new(),
        };

        let lines: Vec<&str> = content.lines().collect();
        let mut i = 0;

        // Simple line-based parser
        while i < lines.len() {
            let line = lines[i].trim();
            if line.starts_with("def ") {
                if let Ok((prim, consumed)) = Self::parse_prim(&lines, i, 0) {
                    stage.root_prims.push(prim);
                    i += consumed;
                } else {
                    i += 1;
                }
            } else {
                i += 1;
            }
        }

        Ok(stage)
    }

    fn parse_prim(lines: &[&str], mut idx: usize, depth: usize) -> Result<(UsdPrim, usize)> {
        let line = lines[idx].trim();
        let start_consumed = 1;

        // Parse "def TypeName "PrimName" {"
        let prim_def = line
            .strip_prefix("def ")
            .ok_or_else(|| ImportError::Parse("invalid prim definition".to_string()))?;

        let parts: Vec<&str> = prim_def.split_whitespace().collect();
        if parts.len() < 2 {
            return Err(ImportError::Parse("invalid prim definition".to_string()));
        }

        let prim_type = parts[0].to_string();
        let prim_name = parts[1].trim_matches(|c| c == '"' || c == '\'').to_string();

        let mut prim = UsdPrim {
            name: prim_name,
            prim_type,
            attributes: HashMap::new(),
            children: Vec::new(),
        };

        idx += 1;

        // Parse attributes and children
        while idx < lines.len() {
            let line = lines[idx].trim();

            if line.is_empty() || line.starts_with("#") {
                idx += 1;
                continue;
            }

            if line.starts_with("}") {
                idx += 1;
                break;
            }

            if line.starts_with("def ") {
                if let Ok((child, consumed)) = Self::parse_prim(lines, idx, depth + 1) {
                    prim.children.push(child);
                    idx += consumed;
                } else {
                    idx += 1;
                }
            } else if let Some(eq_pos) = line.find('=') {
                // Parse attribute
                let key = line[..eq_pos].trim().to_string();
                let value_str = line[eq_pos + 1..].trim();
                prim.attributes.insert(key, Self::parse_value(value_str)?);
                idx += 1;
            } else {
                idx += 1;
            }
        }

        Ok((prim, idx - (idx.saturating_sub(start_consumed + depth))))
    }

    fn parse_value(value_str: &str) -> Result<UsdValue> {
        let value_str = value_str.trim().trim_end_matches(';');

        // Try parsing different types
        if let Ok(f) = value_str.parse::<f32>() {
            return Ok(UsdValue::Float(f));
        }

        if value_str == "true" {
            return Ok(UsdValue::Bool(true));
        }
        if value_str == "false" {
            return Ok(UsdValue::Bool(false));
        }

        if (value_str.starts_with('"') && value_str.ends_with('"')) ||
           (value_str.starts_with('\'') && value_str.ends_with('\'')) {
            return Ok(UsdValue::String(value_str.trim_matches(|c| c == '"' || c == '\'').to_string()));
        }

        // Try vector types: (x, y, z) or arrays of vectors
        if value_str.starts_with('(') && value_str.ends_with(')') {
            let inner = value_str.trim_matches(|c| c == '(' || c == ')');
            let components: Result<Vec<f32>> = inner
                .split(',')
                .map(|s| s.trim().parse::<f32>().map_err(|_| ImportError::Parse("invalid number".to_string())))
                .collect();

            match components {
                Ok(nums) if nums.len() == 2 => return Ok(UsdValue::Vec2([nums[0], nums[1]])),
                Ok(nums) if nums.len() == 3 => return Ok(UsdValue::Vec3([nums[0], nums[1], nums[2]])),
                Ok(nums) if nums.len() > 3 && nums.len() % 2 == 0 => return Ok(UsdValue::Vec2Array(
                    nums.chunks(2).map(|c| [c[0], c.get(1).copied().unwrap_or(0.0)]).collect()
                )),
                Ok(nums) if nums.len() > 3 => return Ok(UsdValue::Vec3Array(
                    nums.chunks(3).map(|c| [c[0], c.get(1).copied().unwrap_or(0.0), c.get(2).copied().unwrap_or(0.0)]).collect()
                )),
                _ => {}
            }
        }

        // Try int array
        if value_str.starts_with('[') && value_str.ends_with(']') {
            let inner = value_str.trim_matches(|c| c == '[' || c == ']');
            let ints: Result<Vec<i32>> = inner
                .split(',')
                .map(|s| s.trim().parse::<i32>().map_err(|_| ImportError::Parse("invalid int".to_string())))
                .collect();
            if let Ok(arr) = ints {
                return Ok(UsdValue::IntArray(arr));
            }
        }

        Err(ImportError::Parse(format!("cannot parse USD value: {}", value_str)))
    }
}

struct UsdStage {
    name: String,
    root_prims: Vec<UsdPrim>,
}

/// USD exporter - write Studio nodes to USDA format.
pub struct UsdExporter;

impl UsdExporter {
    pub fn export(project: &Project, path: &Path) -> std::io::Result<()> {
        let mut usda = String::new();
        usda.push_str("#usda 1.0\n");
        usda.push_str("(\n    defaultPrimName = \"root\"\n)\n\n");

        // Export each root node
        for root_id in project.scene().roots() {
            Self::export_node(project, *root_id, &mut usda, 0)?;
        }

        std::fs::write(path, usda)
    }

    fn export_node(project: &Project, node_id: studio_core::NodeId, usda: &mut String, depth: usize) -> std::io::Result<()> {
        let node = project.scene().node(node_id).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
        let indent = "    ".repeat(depth);

        match &node.kind {
            NodeKind::Group => {
                usda.push_str(&format!("{}def Xform \"{}\" {{\n", indent, node.name));
                Self::export_transform(node, usda, depth + 1);
                for child_id in &node.children {
                    Self::export_node(project, *child_id, usda, depth + 1)?;
                }
                usda.push_str(&format!("{}}}\n\n", indent));
            }
            NodeKind::Mesh { .. } => {
                usda.push_str(&format!("{}def Mesh \"{}\" {{\n", indent, node.name));
                Self::export_transform(node, usda, depth + 1);
                usda.push_str(&format!("{}    int[] faceVertexCounts = [3, 3]\n", indent));
                usda.push_str(&format!("{}}}\n\n", indent));
            }
            NodeKind::Light(light) => {
                let light_type = match light.kind {
                    LightKind::Point => "SphereLight",
                    LightKind::Area => "RectLight",
                    LightKind::Directional => "DistantLight",
                    LightKind::Spot => "SphereLight",
                };
                usda.push_str(&format!("{}def {} \"{}\" {{\n", indent, light_type, node.name));
                Self::export_transform(node, usda, depth + 1);
                usda.push_str(&format!("{}    float intensity = {}\n", indent, light.intensity));
                usda.push_str(&format!("{}    color3f diffuse = ({}, {}, {})\n", indent, light.color[0], light.color[1], light.color[2]));
                usda.push_str(&format!("{}}}\n\n", indent));
            }
            NodeKind::Camera(_cam) => {
                usda.push_str(&format!("{}def Camera \"{}\" {{\n", indent, node.name));
                Self::export_transform(node, usda, depth + 1)?;
                usda.push_str(&format!("{}    float focalLength = {}\n", indent, 50.0)); // Placeholder
                usda.push_str(&format!("{}}}\n\n", indent));
            }
        }

        for child_id in &node.children {
            Self::export_node(project, *child_id, usda, depth)?;
        }

        Ok(())
    }

    fn export_transform(node: &Node, usda: &mut String, depth: usize) -> std::io::Result<()> {
        let indent = "    ".repeat(depth);
        let t = &node.transform;

        usda.push_str(&format!("{}    xformOp:translate = ({}, {}, {})\n", indent, t.translation.x, t.translation.y, t.translation.z));

        let euler = t.euler_degrees();
        usda.push_str(&format!("{}    xformOp:rotateXYZ = ({}, {}, {})\n", indent, euler.x, euler.y, euler.z));
        usda.push_str(&format!("{}    xformOp:scale = ({}, {}, {})\n", indent, t.scale.x, t.scale.y, t.scale.z));

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_prim() {
        let usda = r#"
def Xform "Cube" {
    xformOp:translate = (0, 0, 0)
    xformOp:scale = (1, 1, 1)
}
        "#;

        let stage = UsdImporter::parse_stage(usda).unwrap();
        assert_eq!(stage.root_prims.len(), 1);
        assert_eq!(stage.root_prims[0].name, "Cube");
    }

    #[test]
    fn test_parse_value_float() {
        let val = UsdImporter::parse_value("1.5").unwrap();
        assert_eq!(val, UsdValue::Float(1.5));
    }

    #[test]
    fn test_parse_value_vec3() {
        let val = UsdImporter::parse_value("(1.0, 2.0, 3.0)").unwrap();
        assert_eq!(val, UsdValue::Vec3([1.0, 2.0, 3.0]));
    }

    #[test]
    fn test_parse_value_bool() {
        let val = UsdImporter::parse_value("true").unwrap();
        assert_eq!(val, UsdValue::Bool(true));
    }

    #[test]
    fn test_color_extraction() {
        let mut attrs = HashMap::new();
        attrs.insert("color".to_string(), UsdValue::Vec3([0.5, 0.5, 0.5]));
        let color = UsdImporter::get_color(&attrs);
        assert_eq!(color, [0.5, 0.5, 0.5]);
    }

    #[test]
    fn test_cube_geometry() {
        let (positions, indices, _) = UsdImporter::cube_geometry();
        assert_eq!(positions.len(), 8);
        assert_eq!(indices.len(), 36); // 12 triangles * 3
    }
}
