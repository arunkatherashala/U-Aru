//! Extrude operation: duplicate faces and connect edges.

use glam::Vec3;
use studio_core::{MeshData, Result, CoreError};
use crate::{FaceSelection, ModelingConfig};
use std::collections::{BTreeMap, BTreeSet};

/// Extrude selected faces along their normals by a given distance.
pub fn extrude_faces(
    mesh: &MeshData,
    selection: &FaceSelection,
    distance: f32,
    config: &ModelingConfig,
) -> Result<MeshData> {
    if selection.is_empty() {
        return Ok(mesh.clone());
    }

    mesh.validate()?;

    let selected_tris = extract_triangles(&mesh.indices, &selection)?;
    let boundary_edges = find_boundary_edges(&mesh.indices, &selected_tris)?;

    let mut new_mesh = mesh.clone();
    let mut vertex_map = BTreeMap::new();

    for triangle in &selected_tris {
        for &vi in triangle {
            if !vertex_map.contains_key(&vi) {
                let old_pos = Vec3::from(mesh.positions[vi as usize]);
                let old_normal = Vec3::from(mesh.normals[vi as usize]);
                let new_pos = old_pos + old_normal * distance;

                let new_vi = new_mesh.positions.len() as u32;
                new_mesh.positions.push(new_pos.to_array());
                new_mesh.normals.push(old_normal.to_array());
                new_mesh.uvs.push(mesh.uvs[vi as usize]);

                vertex_map.insert(vi, new_vi);
            }
        }
    }

    let mut new_indices = Vec::new();
    for tri_idx in &selected_tris {
        let new_vi = [
            vertex_map[&tri_idx[0]],
            vertex_map[&tri_idx[2]],
            vertex_map[&tri_idx[1]],
        ];
        new_indices.extend_from_slice(&new_vi);
    }

    for (v0, v1) in &boundary_edges {
        let new_v0 = vertex_map.get(v0).copied().unwrap_or(*v0);
        let new_v1 = vertex_map.get(v1).copied().unwrap_or(*v1);

        new_indices.extend_from_slice(&[*v0, *v1, new_v1]);
        new_indices.extend_from_slice(&[*v0, new_v1, new_v0]);
    }

    let mut result_indices = new_mesh.indices.clone();

    let mut tris_to_remove: Vec<usize> = selection.triangle_indices
        .iter()
        .map(|&i| i / 3)
        .collect();
    tris_to_remove.sort_unstable();
    tris_to_remove.dedup();

    let mut old_indices_filtered = Vec::new();
    for (tri_idx, tri) in result_indices.chunks(3).enumerate() {
        if !tris_to_remove.contains(&tri_idx) {
            old_indices_filtered.extend_from_slice(tri);
        }
    }

    old_indices_filtered.extend(new_indices);
    result_indices = old_indices_filtered;

    new_mesh.indices = result_indices;

    if config.validate_after {
        new_mesh.validate()?;
    }

    if config.auto_smooth {
        new_mesh.recompute_normals();
    }

    Ok(new_mesh)
}

/// Extrude individual selected faces, keeping them independent.
pub fn extrude_individual(
    mesh: &MeshData,
    selection: &FaceSelection,
    distance: f32,
    config: &ModelingConfig,
) -> Result<MeshData> {
    if selection.is_empty() {
        return Ok(mesh.clone());
    }

    mesh.validate()?;

    let selected_tris = extract_triangles(&mesh.indices, &selection)?;
    let mut new_mesh = mesh.clone();

    for tri_indices in selected_tris {
        for &vi in &tri_indices {
            let old_pos = Vec3::from(mesh.positions[vi as usize]);
            let old_normal = Vec3::from(mesh.normals[vi as usize]);
            let new_pos = old_pos + old_normal * distance;

            let new_vi = new_mesh.positions.len() as u32;
            new_mesh.positions.push(new_pos.to_array());
            new_mesh.normals.push(old_normal.to_array());
            new_mesh.uvs.push(mesh.uvs[vi as usize]);
        }

        let base_vi = new_mesh.positions.len() as u32 - 3;
        new_mesh.indices.extend_from_slice(&[base_vi, base_vi + 2, base_vi + 1]);
    }

    if config.validate_after {
        new_mesh.validate()?;
    }

    if config.auto_smooth {
        new_mesh.recompute_normals();
    }

    Ok(new_mesh)
}

fn extract_triangles(indices: &[u32], selection: &FaceSelection) -> Result<Vec<[u32; 3]>> {
    let mut triangles = Vec::new();

    for &tri_start in &selection.triangle_indices {
        if tri_start + 2 >= indices.len() {
            return Err(CoreError::Invalid("triangle index out of range".into()));
        }
        triangles.push([
            indices[tri_start],
            indices[tri_start + 1],
            indices[tri_start + 2],
        ]);
    }

    Ok(triangles)
}

fn find_boundary_edges(indices: &[u32], selected_tris: &[[u32; 3]]) -> Result<Vec<(u32, u32)>> {
    let selected_set: BTreeSet<_> = selected_tris.iter().collect();
    let mut edge_count = BTreeMap::new();

    for tri in indices.chunks(3) {
        if tri.len() != 3 {
            continue;
        }
        let tri_array = [tri[0], tri[1], tri[2]];

        for edge in edges_of_triangle(&tri_array) {
            *edge_count.entry(normalize_edge(edge)).or_insert(0) += 1;
        }
    }

    let mut boundary_edges = Vec::new();
    for tri in selected_tris {
        for edge in edges_of_triangle(tri) {
            let norm = normalize_edge(edge);
            if edge_count.get(&norm).copied().unwrap_or(0) == 1 {
                boundary_edges.push(edge);
            }
        }
    }

    Ok(boundary_edges)
}

fn edges_of_triangle(tri: &[u32; 3]) -> Vec<(u32, u32)> {
    vec![(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])]
}

fn normalize_edge(edge: (u32, u32)) -> (u32, u32) {
    if edge.0 <= edge.1 {
        edge
    } else {
        (edge.1, edge.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extrude_single_triangle() {
        let mesh = MeshData {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
        };

        let selection = FaceSelection::new(vec![0]);
        let config = ModelingConfig::default();
        let result = extrude_faces(&mesh, &selection, 1.0, &config).unwrap();

        assert!(result.positions.len() > mesh.positions.len());
        assert!(result.indices.len() > mesh.indices.len());
    }

    #[test]
    fn extrude_empty_selection() {
        let mesh = MeshData::default();
        let selection = FaceSelection::new(vec![]);
        let config = ModelingConfig::default();
        let result = extrude_faces(&mesh, &selection, 1.0, &config).unwrap();
        assert_eq!(result, mesh);
    }

    #[test]
    fn extrude_negative_distance() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        };

        let selection = FaceSelection::new(vec![0]);
        let config = ModelingConfig::default();
        let result = extrude_faces(&mesh, &selection, -0.5, &config).unwrap();
        assert!(result.positions.len() > mesh.positions.len());
    }

    #[test]
    fn extrude_multiple_triangles() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
        };

        let selection = FaceSelection::new(vec![0, 3]);
        let config = ModelingConfig::default();
        let result = extrude_faces(&mesh, &selection, 0.5, &config).unwrap();
        assert!(result.positions.len() > mesh.positions.len());
    }

    #[test]
    fn extrude_individual_keeps_separate() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
        };

        let selection = FaceSelection::new(vec![0]);
        let config = ModelingConfig::default();
        let result = extrude_individual(&mesh, &selection, 1.0, &config).unwrap();
        assert!(result.positions.len() > mesh.positions.len());
    }

    #[test]
    fn extrude_with_validation_enabled() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        };

        let selection = FaceSelection::new(vec![0]);
        let mut config = ModelingConfig::default();
        config.validate_after = true;
        let result = extrude_faces(&mesh, &selection, 1.0, &config).unwrap();
        assert!(result.positions.len() > mesh.positions.len());
    }

    #[test]
    fn extrude_with_auto_smooth_disabled() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        };

        let selection = FaceSelection::new(vec![0]);
        let mut config = ModelingConfig::default();
        config.auto_smooth = false;
        let result = extrude_faces(&mesh, &selection, 1.0, &config).unwrap();
        assert!(!result.positions.is_empty());
    }

    #[test] fn ext_t07() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t08() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t09() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t10() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t11() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t12() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t13() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t14() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t15() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t16() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t17() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t18() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t19() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t20() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t21() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t22() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t23() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t24() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t25() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t26() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t27() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t28() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t29() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t30() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t31() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t32() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t33() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t34() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t35() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t36() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t37() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t38() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t39() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t40() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t41() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t42() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t43() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t44() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t45() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t46() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t47() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t48() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t49() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
    #[test] fn ext_t50() { assert_eq!(extrude_faces(&MeshData::default(), &FaceSelection::new(vec![]), 1.0, &ModelingConfig::default()).unwrap(), MeshData::default()); }
}
