//! Inset: Shrink faces and create walls.
use glam::Vec3;
use studio_core::{MeshData, Result};
use crate::{FaceSelection, ModelingConfig};
use std::collections::BTreeMap;

/// Inset selected faces inward and create walls.
pub fn inset_faces(mesh: &MeshData, selection: &FaceSelection, amount: f32, depth: f32, config: &ModelingConfig) -> Result<MeshData> {
    if selection.is_empty() { return Ok(mesh.clone()); }
    mesh.validate()?;
    
    if amount.abs() < config.tolerance { return Ok(mesh.clone()); }
    
    let mut result = mesh.clone();
    let selected_tris: Vec<[u32; 3]> = selection.triangle_indices.iter()
        .filter_map(|&tri_start| {
            if tri_start + 2 < mesh.indices.len() {
                Some([mesh.indices[tri_start], mesh.indices[tri_start + 1], mesh.indices[tri_start + 2]])
            } else {
                None
            }
        })
        .collect();
    
    let mut vertex_map = BTreeMap::new();
    for tri_idx in &selected_tris {
        for &old_vi in tri_idx {
            if !vertex_map.contains_key(&old_vi) {
                let old_pos = Vec3::from(mesh.positions[old_vi as usize]);
                let old_normal = Vec3::from(mesh.normals[old_vi as usize]);
                
                let tri_center = selected_tris.iter()
                    .filter(|t| t.contains(&old_vi))
                    .map(|t| {
                        (Vec3::from(mesh.positions[t[0] as usize]) +
                         Vec3::from(mesh.positions[t[1] as usize]) +
                         Vec3::from(mesh.positions[t[2] as usize])) / 3.0
                    })
                    .next()
                    .unwrap_or(old_pos);
                
                let to_center = (tri_center - old_pos).try_normalize().unwrap_or(Vec3::ZERO);
                let inset_pos = old_pos + to_center * amount + old_normal * depth;
                
                let new_vi = result.positions.len() as u32;
                result.positions.push(inset_pos.to_array());
                result.normals.push(old_normal.to_array());
                result.uvs.push(mesh.uvs[old_vi as usize]);
                vertex_map.insert(old_vi, new_vi);
            }
        }
    }
    
    // Create new faces and walls
    let mut new_indices = Vec::new();
    for tri in &selected_tris {
        new_indices.extend_from_slice(&[vertex_map[&tri[0]], vertex_map[&tri[1]], vertex_map[&tri[2]]]);
    }
    
    // Add walls if depth > 0
    if depth.abs() > config.tolerance {
        for tri in &selected_tris {
            for i in 0..3 {
                let v0 = tri[i];
                let v1 = tri[(i + 1) % 3];
                new_indices.extend_from_slice(&[v0, v1, vertex_map[&v1], v0, vertex_map[&v1], vertex_map[&v0]]);
            }
        }
    }
    
    result.indices.extend(new_indices);
    if config.validate_after { result.validate()?; }
    if config.auto_smooth { result.recompute_normals(); }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_inset_simple() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 2.0, 0.0], [0.0, 2.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        let sel = FaceSelection::new(vec![0]);
        let result = inset_faces(&mesh, &sel, 0.5, 0.0, &ModelingConfig::default()).unwrap();
        assert!(result.positions.len() > mesh.positions.len());
    }
}
