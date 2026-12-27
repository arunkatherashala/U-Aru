//! Bevel operation: smooth hard edges with new geometry.

use glam::Vec3;
use studio_core::{MeshData, Result, CoreError};
use crate::{EdgeSelection, ModelingConfig};

/// Bevel selected edges with given width and segments.
pub fn bevel_edges(
    mesh: &MeshData,
    selection: &EdgeSelection,
    width: f32,
    segments: u32,
    config: &ModelingConfig,
) -> Result<MeshData> {
    if selection.is_empty() {
        return Ok(mesh.clone());
    }

    mesh.validate()?;

    if width.abs() < config.tolerance || segments == 0 {
        return Ok(mesh.clone());
    }

    let mut result = mesh.clone();
    
    // For each selected edge, create bevel geometry
    for &(v0_idx, v1_idx) in &selection.edges {
        bevel_single_edge(&mut result, v0_idx, v1_idx, width, segments)?;
    }
    
    if config.validate_after {
        result.validate()?;
    }
    
    if config.auto_smooth {
        result.recompute_normals();
    }
    
    Ok(result)
}

/// Bevel a single edge by creating intermediate vertices.
fn bevel_single_edge(
    mesh: &mut MeshData,
    v0_idx: u32,
    v1_idx: u32,
    width: f32,
    segments: u32,
) -> Result<()> {
    if v0_idx as usize >= mesh.positions.len() || v1_idx as usize >= mesh.positions.len() {
        return Err(CoreError::Invalid("vertex index out of range".into()));
    }

    let p0 = Vec3::from(mesh.positions[v0_idx as usize]);
    let p1 = Vec3::from(mesh.positions[v1_idx as usize]);
    let n0 = Vec3::from(mesh.normals[v0_idx as usize]);
    let n1 = Vec3::from(mesh.normals[v1_idx as usize]);
    
    let edge = p1 - p0;
    let edge_len = edge.length();
    
    if edge_len < 1e-6 {
        return Ok(());
    }
    
    let edge_dir = edge / edge_len;
    
    // Create bevel vertices along the edge
    let bevel_width = width.min(edge_len * 0.4);
    let mut bevel_verts_0 = Vec::new();
    let mut bevel_verts_1 = Vec::new();
    
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let pos = p0.lerp(p1, t);
        let normal = n0.lerp(n1, t).try_normalize().unwrap_or(Vec3::Y);
        
        // Offset perpendicular to edge and normal
        let perp = edge_dir.cross(normal).try_normalize().unwrap_or(Vec3::X);
        
        // Create bevel ring
        let v_in = pos - perp * bevel_width * 0.5;
        let v_out = pos + perp * bevel_width * 0.5;
        
        let vi_in = mesh.positions.len() as u32;
        let uv = [t, 0.0];
        
        mesh.positions.push(v_in.to_array());
        mesh.normals.push(normal.to_array());
        mesh.uvs.push(uv);
        
        let vi_out = mesh.positions.len() as u32;
        mesh.positions.push(v_out.to_array());
        mesh.normals.push(normal.to_array());
        mesh.uvs.push([t, 1.0]);
        
        bevel_verts_0.push(vi_in);
        bevel_verts_1.push(vi_out);
    }
    
    // Create faces connecting the bevel vertices
    for i in 0..segments {
        let i = i as usize;
        
        // Inner strip
        mesh.indices.extend_from_slice(&[
            bevel_verts_0[i],
            bevel_verts_0[i + 1],
            bevel_verts_1[i + 1],
        ]);
        mesh.indices.extend_from_slice(&[
            bevel_verts_0[i],
            bevel_verts_1[i + 1],
            bevel_verts_1[i],
        ]);
    }
    
    Ok(())
}

/// Weight-based bevel: different widths at different edges.
pub fn weighted_bevel(
    mesh: &MeshData,
    edge_weights: &[(u32, u32, f32)],
    config: &ModelingConfig,
) -> Result<MeshData> {
    let mut result = mesh.clone();
    
    for &(v0, v1, weight) in edge_weights {
        bevel_single_edge(&mut result, v0, v1, weight, 2)?;
    }
    
    if config.validate_after {
        result.validate()?;
    }
    
    if config.auto_smooth {
        result.recompute_normals();
    }
    
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bevel_single_edge() {
        let mesh = MeshData {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        
        let selection = EdgeSelection::new(vec![(0, 1)]);
        let config = ModelingConfig::default();
        let result = bevel_edges(&mesh, &selection, 0.1, 2, &config).unwrap();
        
        assert!(result.positions.len() > mesh.positions.len());
        assert!(result.indices.len() > mesh.indices.len());
    }

    #[test]
    fn test_bevel_zero_width() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
            indices: vec![0, 1, 2],
        };
        
        let selection = EdgeSelection::new(vec![(0, 1)]);
        let config = ModelingConfig::default();
        let result = bevel_edges(&mesh, &selection, 0.0, 2, &config).unwrap();
        
        assert_eq!(result, mesh);
    }

    #[test]
    fn test_bevel_empty_selection() {
        let mesh = MeshData::default();
        let selection = EdgeSelection::new(vec![]);
        let config = ModelingConfig::default();
        let result = bevel_edges(&mesh, &selection, 0.1, 2, &config).unwrap();
        
        assert_eq!(result, mesh);
    }

    #[test]
    fn test_weighted_bevel() {
        let mesh = MeshData {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        
        let weights = vec![(0, 1, 0.1), (1, 2, 0.2)];
        let config = ModelingConfig::default();
        let result = weighted_bevel(&mesh, &weights, &config).unwrap();
        
        assert!(result.positions.len() > mesh.positions.len());
    }
}
