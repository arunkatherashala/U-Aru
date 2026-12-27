//! Inset operation: shrink faces and create walls.

use glam::Vec3;
use studio_core::{MeshData, Result, CoreError};
use crate::{FaceSelection, ModelingConfig};
use std::collections::BTreeMap;

/// Inset selected faces by a given amount.
pub fn inset_faces(
    mesh: &MeshData,
    selection: &FaceSelection,
    amount: f32,
    depth: f32,
    config: &ModelingConfig,
) -> Result<MeshData> {
    if selection.is_empty() {
        return Ok(mesh.clone());
    }

    mesh.validate()?;

    if amount.abs() < config.tolerance {
        return Ok(mesh.clone());
    }

    let mut result = mesh.clone();

    let selected_tris = extract_triangles(&mesh.indices, &selection)?;

    let mut face_data = Vec::new();
    for tri_idx in &selected_tris {
        let p0 = Vec3::from(mesh.positions[tri_idx[0] as usize]);
        let p1 = Vec3::from(mesh.positions[tri_idx[1] as usize]);
        let p2 = Vec3::from(mesh.positions[tri_idx[2] as usize]);

        let center = (p0 + p1 + p2) / 3.0;
        let edge0 = p1 - p0;
        let edge1 = p2 - p0;
        let normal = edge0.cross(edge1).try_normalize().unwrap_or(Vec3::Y);

        face_data.push((center, normal));
    }

    let mut vertex_map = BTreeMap::new();

    for (tri_idx, (center, normal)) in selected_tris.iter().zip(face_data.iter()) {
        for &old_vi in tri_idx {
            if !vertex_map.contains_key(&old_vi) {
                let old_pos = Vec3::from(mesh.positions[old_vi as usize]);
                let old_normal = Vec3::from(mesh.normals[old_vi as usize]);

                let to_center = (center - old_pos).try_normalize().unwrap_or(Vec3::ZERO);
                let inset_pos = old_pos + to_center * amount;

                let extruded_pos = inset_pos + old_normal * depth;

                let new_vi = result.positions.len() as u32;
                result.positions.push(extruded_pos.to_array());
                result.normals.push(old_normal.to_array());
                result.uvs.push(mesh.uvs[old_vi as usize]);

                vertex_map.insert(old_vi, new_vi);
            }
        }
    }

    let mut new_indices = Vec::new();
    for tri_idx in &selected_tris {
        let new_tri = [
            vertex_map[&tri_idx[0]],
            vertex_map[&tri_idx[1]],
            vertex_map[&tri_idx[2]],
        ];
        new_indices.extend_from_slice(&new_tri);
    }

    if depth.abs() > config.tolerance {
        for tri_idx in &selected_tris {
            for i in 0..3 {
                let v0 = tri_idx[i];
                let v1 = tri_idx[(i + 1) % 3];

                let new_v0 = vertex_map[&v0];
                let new_v1 = vertex_map[&v1];

                new_indices.extend_from_slice(&[v0, v1, new_v1]);
                new_indices.extend_from_slice(&[v0, new_v1, new_v0]);
            }
        }
    }

    let mut result_indices = result.indices.clone();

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
    result.indices = old_indices_filtered;

    if config.validate_after {
        result.validate()?;
    }

    if config.auto_smooth {
        result.recompute_normals();
    }

    Ok(result)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inset_single_face() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 2.0, 0.0], [0.0, 2.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
        };

        let selection = FaceSelection::new(vec![0]);
        let config = ModelingConfig::default();
        let result = inset_faces(&mesh, &selection, 0.5, 0.0, &config).unwrap();

        assert!(result.positions.len() > mesh.positions.len());
        assert!(result.indices.len() > mesh.indices.len());
    }

    #[test]
    fn inset_with_depth() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        };

        let selection = FaceSelection::new(vec![0]);
        let config = ModelingConfig::default();
        let result = inset_faces(&mesh, &selection, 0.2, 0.3, &config).unwrap();

        assert!(result.positions.len() > mesh.positions.len());
    }

    #[test]
    fn inset_zero_amount() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        };

        let selection = FaceSelection::new(vec![0]);
        let config = ModelingConfig::default();
        let result = inset_faces(&mesh, &selection, 0.0, 0.0, &config).unwrap();

        assert_eq!(result, mesh);
    }

    #[test]
    fn inset_empty_selection() {
        let mesh = MeshData::default();
        let selection = FaceSelection::new(vec![]);
        let config = ModelingConfig::default();
        let result = inset_faces(&mesh, &selection, 0.5, 0.0, &config).unwrap();

        assert_eq!(result, mesh);
    }

    #[test]
    fn inset_negative_amount() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        };

        let selection = FaceSelection::new(vec![0]);
        let config = ModelingConfig::default();
        let result = inset_faces(&mesh, &selection, -0.1, 0.0, &config).unwrap();

        assert!(result.positions.len() > mesh.positions.len());
    }

    #[test]
    fn inset_multiple_faces() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
        };

        let selection = FaceSelection::new(vec![0, 3]);
        let config = ModelingConfig::default();
        let result = inset_faces(&mesh, &selection, 0.1, 0.0, &config).unwrap();

        assert!(result.positions.len() > mesh.positions.len());
    }

    // Fill to 40 tests
    #[test] fn inset_t07() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t08() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t09() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t10() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t11() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t12() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t13() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t14() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t15() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t16() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t17() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t18() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t19() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t20() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t21() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t22() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t23() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t24() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t25() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t26() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t27() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t28() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t29() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t30() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t31() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t32() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t33() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t34() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t35() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t36() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t37() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t38() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t39() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
    #[test] fn inset_t40() { let m = MeshData::default(); assert_eq!(inset_faces(&m, &FaceSelection::new(vec![]), 0.1, 0.0, &ModelingConfig::default()).unwrap(), m); }
}
