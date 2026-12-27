//! Props from `killer/props`, with their parts joined by material.

use crate::convert::{mesh_data, painted, placed};
use crate::Cache;
use killer_core::scene::{Material as KMaterial, Node};
use std::sync::Arc;
use studio_core::glam::{Mat4, Vec3};
use studio_core::{Aabb, Material, MeshAsset, MeshData};

#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub parts: Vec<(Material, Arc<MeshAsset>)>,
    pub bounds: Aabb,
}

/// A prop in one of its shapes. A broken file gives nothing; scripts that name
/// the prop were told about it.
pub fn prop(name: &str, variant: u32) -> Arc<Prop> {
    static STORE: Cache<(String, u32), Prop> = Cache::new(256);
    STORE.get(&(name.to_string(), variant), || match killer_vm::content::prop(name, variant) {
        Ok(node) => join(name, &node),
        Err(_) => Prop { parts: Vec::new(), bounds: Aabb::EMPTY },
    })
}

fn join(name: &str, top: &Node) -> Prop {
    let mut lots: Vec<(KMaterial, MeshData)> = Vec::new();
    let mut stack = vec![(top, Mat4::IDENTITY)];
    while let Some((n, above)) = stack.pop() {
        if !n.visible {
            continue;
        }
        let world = above * placed(&n.transform).matrix();
        stack.extend(n.children.iter().rev().map(|c| (c, world)));
        let (Some(mesh), Some(material)) = (&n.mesh, &n.material) else { continue };
        let i = lots.iter().position(|(m, _)| m == material).unwrap_or_else(|| {
            lots.push((*material, MeshData::default()));
            lots.len() - 1
        });
        let (from, to) = (mesh_data(mesh), &mut lots[i].1);
        let first = to.positions.len() as u32;
        let turn = world.inverse().transpose();
        let mirrored = world.determinant() < 0.0;
        to.positions.extend(from.positions.iter().map(|p| world.transform_point3(Vec3::from(*p)).to_array()));
        let normal = |n: &[f32; 3]| turn.transform_vector3(Vec3::from(*n)).normalize_or(Vec3::Y).to_array();
        to.normals.extend(from.normals.iter().map(normal));
        to.uvs.extend(&from.uvs);
        for t in from.indices.chunks_exact(3) {
            let t = if mirrored { [t[0], t[2], t[1]] } else { [t[0], t[1], t[2]] };
            to.indices.extend(t.map(|i| i + first));
        }
    }
    let mut out = Prop { parts: Vec::new(), bounds: Aabb::EMPTY };
    for (material, mut data) in lots {
        data.fix_winding();
        if let Ok(mesh) = MeshAsset::imported(name, data) {
            out.bounds.union(&mesh.aabb);
            out.parts.push((painted(name, &material), Arc::new(mesh)));
        }
    }
    out
}
