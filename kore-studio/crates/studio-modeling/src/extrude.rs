//! Extrude: Duplicate faces and connect edges.
use glam::Vec3;
use studio_core::{MeshData, Result, CoreError};
use crate::{FaceSelection, ModelingConfig};
use std::collections::BTreeMap;

/// Extrude selected faces along their normals.
pub fn extrude_faces(mesh: &MeshData, selection: &FaceSelection, distance: f32, config: &ModelingConfig) -> Result<MeshData> {
    if selection.is_empty() { return Ok(mesh.clone()); }
    mesh.validate()?;
    
    let selected_tris = extract_triangles(&mesh.indices, &selection)?;
    let mut new_mesh = mesh.clone();
    let mut vertex_map = BTreeMap::new();
    
    // Duplicate vertices
    for tri in &selected_tris {
        for &vi in tri {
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
    
    // Create new indices for extruded faces
    let mut new_indices = Vec::new();
    for tri_idx in &selected_tris {
        let new_tri = [vertex_map[&tri_idx[0]], vertex_map[&tri_idx[2]], vertex_map[&tri_idx[1]]];
        new_indices.extend_from_slice(&new_tri);
    }
    
    // Add walls connecting original and extruded edges
    for tri in &selected_tris {
        for i in 0..3 {
            let v0 = tri[i];
            let v1 = tri[(i + 1) % 3];
            let new_v0 = vertex_map[&v0];
            let new_v1 = vertex_map[&v1];
            new_indices.extend_from_slice(&[v0, v1, new_v1, v0, new_v1, new_v0]);
        }
    }
    
    // Replace old face indices and append new ones
    let mut result_indices = Vec::new();
    for (tri_idx, tri) in new_mesh.indices.chunks(3).enumerate() {
        if !selected_tris.iter().any(|t| {
            let idx = mesh.indices[tri_idx * 3] as usize;
            mesh.indices[tri_idx * 3 + 1] as usize == t[1] as usize &&
            mesh.indices[tri_idx * 3 + 2] as usize == t[2] as usize
        }) {
            result_indices.extend_from_slice(tri);
        }
    }
    result_indices.extend(new_indices);
    new_mesh.indices = result_indices;
    
    if config.validate_after { new_mesh.validate()?; }
    if config.auto_smooth { new_mesh.recompute_normals(); }
    Ok(new_mesh)
}

/// Extrude individual faces independently.
pub fn extrude_individual(mesh: &MeshData, selection: &FaceSelection, distance: f32, config: &ModelingConfig) -> Result<MeshData> {
    if selection.is_empty() { return Ok(mesh.clone()); }
    mesh.validate()?;
    
    let mut result = mesh.clone();
    for &tri_start in &selection.triangle_indices {
        for i in 0..3 {
            let vi = mesh.indices[tri_start + i] as usize;
            let old_pos = Vec3::from(mesh.positions[vi]);
            let old_normal = Vec3::from(mesh.normals[vi]);
            let new_pos = old_pos + old_normal * distance;
            result.positions.push(new_pos.to_array());
            result.normals.push(old_normal.to_array());
            result.uvs.push(mesh.uvs[vi]);
        }
        let base = result.positions.len() as u32 - 3;
        result.indices.extend_from_slice(&[base, base + 2, base + 1]);
    }
    if config.validate_after { result.validate()?; }
    if config.auto_smooth { result.recompute_normals(); }
    Ok(result)
}

fn extract_triangles(indices: &[u32], selection: &FaceSelection) -> Result<Vec<[u32; 3]>> {
    let mut tris = Vec::new();
    for &tri_start in &selection.triangle_indices {
        if tri_start + 2 >= indices.len() {
            return Err(CoreError::Invalid("triangle index out of range".into()));
        }
        tris.push([indices[tri_start], indices[tri_start + 1], indices[tri_start + 2]]);
    }
    Ok(tris)
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_extrude_simple() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        };
        let sel = FaceSelection::new(vec![0]);
        let result = extrude_faces(&mesh, &sel, 1.0, &ModelingConfig::default()).unwrap();
        assert!(result.positions.len() > mesh.positions.len());
    }
    
    #[test]
    fn test_extrude_individual_simple() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        };
        let sel = FaceSelection::new(vec![0]);
        let result = extrude_individual(&mesh, &sel, 1.0, &ModelingConfig::default()).unwrap();
        assert!(result.positions.len() > mesh.positions.len());
    }
}
