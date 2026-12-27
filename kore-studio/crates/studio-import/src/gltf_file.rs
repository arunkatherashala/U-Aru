//! glTF 2.0 (`.gltf` and `.glb`): meshes, hierarchy, materials (factors),
//! cameras and punctual lights.

use crate::{linear_to_srgb, stem, Builder, Import, ImportError, Result};
use gltf::khr_lights_punctual::Kind;
use gltf::mesh::Mode;
use std::collections::HashSet;
use std::path::Path;
use studio_core::glam::{Mat4, Quat, Vec3};
use studio_core::{AssetId, CameraData, Light, LightKind, Material, MeshData, NodeId, NodeKind, Project, Transform};

pub fn import(project: &Project, path: &Path) -> Result<Import> {
    let fail = |e: gltf::Error| ImportError::Parse(format!("{}: {e}", path.display()));
    let file = gltf::Gltf::open(path).map_err(fail)?;
    let buffers = gltf::import_buffers(&file.document, path.parent(), file.blob.clone()).map_err(fail)?;
    let mut b = Builder::new(project, &stem(path));
    if file.animations().len() > 0 {
        b.skip(format!("{} animations", file.animations().len()));
    }
    if file.skins().len() > 0 {
        b.skip("skins (meshes stay in their rest pose)");
    }
    if file.textures().len() > 0 {
        b.skip(format!("{} textures (material factors are used)", file.textures().len()));
    }
    let Some(scene) = file.default_scene().or_else(|| file.scenes().next()) else {
        return Err(ImportError::Parse(format!("{}: the file holds no scene", path.display())));
    };
    let mut seen = HashSet::new();
    let mut stack: Vec<(gltf::Node, NodeId)> = scene.nodes().map(|n| (n, b.root)).collect();
    stack.reverse();
    while let Some((node, parent)) = stack.pop() {
        if !seen.insert(node.index()) {
            return Err(ImportError::Parse(format!("{}: node {} is linked twice", path.display(), node.index())));
        }
        let name = node.name().map_or_else(|| format!("Node {}", node.index()), str::to_string);
        let transform = transform(&node);
        let mut kinds: Vec<NodeKind> = Vec::new();
        for primitive in node.mesh().iter().flat_map(|m| m.primitives()) {
            if let Some((mesh, material)) = mesh(&mut b, &name, &primitive, &buffers)? {
                kinds.push(NodeKind::Mesh { mesh, material });
            }
        }
        if let Some(l) = node.light() {
            kinds.push(NodeKind::Light(light(&mut b, &l)));
        }
        if let Some(c) = node.camera() {
            match c.projection() {
                gltf::camera::Projection::Perspective(p) => kinds.push(NodeKind::Camera(CameraData {
                    fov_y_degrees: p.yfov().to_degrees(),
                    near: p.znear().max(1e-3),
                    ..CameraData::default()
                })),
                gltf::camera::Projection::Orthographic(_) => b.skip("orthographic cameras"),
            }
        }
        // One thing on a glTF node: the studio node is that thing. More: a
        // group with one child for each.
        let id = if kinds.len() == 1 {
            b.node(parent, &name, kinds[0], transform, true)
        } else {
            let group = b.node(parent, &name, NodeKind::Group, transform, true);
            for (i, k) in kinds.iter().enumerate() {
                b.node(group, &format!("{name}.{i}"), *k, Transform::default(), true);
            }
            group
        };
        let children: Vec<_> = node.children().collect();
        stack.extend(children.into_iter().rev().map(|c| (c, id)));
    }
    Ok(b.finish(None))
}

fn transform(node: &gltf::Node) -> Transform {
    match node.transform() {
        gltf::scene::Transform::Matrix { matrix } => Transform::from_matrix(&Mat4::from_cols_array_2d(&matrix)),
        gltf::scene::Transform::Decomposed { translation, rotation, scale } => Transform {
            translation: Vec3::from_array(translation),
            rotation: Quat::from_array(rotation).normalize(),
            scale: Vec3::from_array(scale),
        },
    }
}

fn mesh(
    b: &mut Builder,
    name: &str,
    primitive: &gltf::Primitive,
    buffers: &[gltf::buffer::Data],
) -> Result<Option<(AssetId, AssetId)>> {
    if primitive.mode() != Mode::Triangles {
        b.skip("points, lines, triangle strips and fans");
        return Ok(None);
    }
    if primitive.morph_targets().len() > 0 {
        b.skip("morph targets");
    }
    let r = primitive.reader(|buffer| buffers.get(buffer.index()).map(|d| &d.0[..]));
    let Some(positions) = r.read_positions() else {
        return Err(ImportError::Parse(format!("mesh {name:?} has no positions")));
    };
    let positions: Vec<[f32; 3]> = positions.collect();
    let n = positions.len();
    let mut data = MeshData {
        normals: r.read_normals().map(|v| v.collect()).unwrap_or_default(),
        uvs: r.read_tex_coords(0).map(|v| v.into_f32().collect()).unwrap_or_default(),
        indices: r.read_indices().map_or_else(|| (0..n as u32).collect(), |v| v.into_u32().collect()),
        positions,
    };
    data.uvs.resize(n, [0.0; 2]);
    // Check indices before anything walks them.
    let has_normals = data.normals.len() == n;
    data.normals.resize(n, [0.0, 1.0, 0.0]);
    data.validate().map_err(|e| ImportError::Parse(format!("mesh {name:?}: {e}")))?;
    if !has_normals {
        data.recompute_normals();
    }
    let m = primitive.material();
    let pbr = m.pbr_metallic_roughness();
    let [r8, g8, b8, alpha] = pbr.base_color_factor();
    if alpha < 1.0 {
        b.skip("transparency");
    }
    let material = b.material(Material {
        roughness: pbr.roughness_factor(),
        metallic: pbr.metallic_factor(),
        emissive: m.emissive_factor().map(linear_to_srgb),
        ..Material::colored(m.name().unwrap_or("Material"), [r8, g8, b8].map(linear_to_srgb))
    });
    Ok(Some((b.mesh(name, data)?, material)))
}

fn light(b: &mut Builder, l: &gltf::khr_lights_punctual::Light) -> Light {
    let kind = match l.kind() {
        Kind::Directional => LightKind::Directional,
        Kind::Point => LightKind::Point,
        Kind::Spot { .. } => {
            b.skip("spot light cones (imported as point lights)");
            LightKind::Point
        }
    };
    // glTF uses lux and candela; the studio scale is relative. Bring sunlight
    // and lamps into its range.
    let intensity = match kind {
        LightKind::Directional => (l.intensity() / std::f32::consts::PI).clamp(0.0, 10.0),
        _ => (l.intensity() / 50.0).clamp(0.0, 50.0),
    };
    b.skip("physical light units (converted to relative intensity)");
    Light {
        kind,
        intensity,
        color: l.color().map(linear_to_srgb),
        casts_shadow: kind == LightKind::Directional,
        ..Light::default()
    }
}
