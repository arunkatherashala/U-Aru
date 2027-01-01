//! Wavefront OBJ + MTL.

use crate::{stem, Builder, Import, ImportError, Result};
use std::path::Path;
use studio_core::{Material, MeshData, NodeKind, Project, Transform};

pub fn import(project: &Project, path: &Path) -> Result<Import> {
    let options = tobj::LoadOptions { single_index: true, triangulate: true, ..Default::default() };
    let (models, materials) =
        tobj::load_obj(path, &options).map_err(|e| ImportError::Parse(format!("{}: {e}", path.display())))?;
    let mut b = Builder::new(project, &stem(path));
    let materials = materials.unwrap_or_else(|e| {
        b.skip(format!("materials ({e})"));
        Vec::new()
    });
    let ids: Vec<_> = materials
        .iter()
        .map(|m| {
            if m.diffuse_texture.is_some() || m.normal_texture.is_some() {
                b.skip("textures");
            }
            // Phong exponent to roughness (Blinn-Phong equivalence).
            let roughness = m.shininess.map_or(0.6, |n| (2.0 / (n.max(0.0) + 2.0)).sqrt().sqrt());
            b.material(Material { roughness, ..Material::colored(&m.name, m.diffuse.unwrap_or([0.8; 3])) })
        })
        .collect();
    let root = b.root;
    for m in models {
        let mesh = m.mesh;
        let n = mesh.positions.len() / 3;
        let triples = |v: &[f32]| v.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>();
        let mut data = MeshData {
            positions: triples(&mesh.positions),
            normals: triples(&mesh.normals),
            uvs: mesh.texcoords.chunks_exact(2).map(|c| [c[0], 1.0 - c[1]]).collect(),
            indices: mesh.indices,
            paint: Vec::new(),
        };
        data.uvs.resize(n, [0.0; 2]);
        if data.indices.is_empty() {
            b.skip("points and lines");
            continue;
        }
        if data.normals.len() != n {
            data.recompute_normals();
        }
        let material =
            mesh.material_id.and_then(|i| ids.get(i).copied()).unwrap_or_else(|| b.material(Material::default()));
        let mesh = b.mesh(&m.name, data)?;
        b.node(root, &m.name, NodeKind::Mesh { mesh, material }, Transform::default(), true);
    }
    Ok(b.finish(None))
}
