//! Bevel: Smooth hard edges with geometry.
use glam::Vec3;
use studio_core::{MeshData, Result, CoreError};
use crate::{EdgeSelection, ModelingConfig};

/// Bevel selected edges with given width.
pub fn bevel_edges(mesh: &MeshData, selection: &EdgeSelection, width: f32, segments: u32, config: &ModelingConfig) -> Result<MeshData> {
    if selection.is_empty() { return Ok(mesh.clone()); }
    mesh.validate()?;
    if width.abs() < config.tolerance || segments == 0 { return Ok(mesh.clone()); }
    
    let mut result = mesh.clone();
    for &(v0, v1) in &selection.edges {
        bevel_edge(&mut result, v0, v1, width, segments)?;
    }
    
    if config.validate_after { result.validate()?; }
    if config.auto_smooth { result.recompute_normals(); }
    Ok(result)
}

fn bevel_edge(mesh: &mut MeshData, v0: u32, v1: u32, width: f32, segments: u32) -> Result<()> {
    if v0 as usize >= mesh.positions.len() || v1 as usize >= mesh.positions.len() {
        return Err(CoreError::Invalid("vertex out of range".into()));
    }
    
    let p0 = Vec3::from(mesh.positions[v0 as usize]);
    let p1 = Vec3::from(mesh.positions[v1 as usize]);
    let n0 = Vec3::from(mesh.normals[v0 as usize]);
    let n1 = Vec3::from(mesh.normals[v1 as usize]);
    
    let edge = (p1 - p0).try_normalize().unwrap_or(Vec3::X);
    let bevel_width = width.min((p0 - p1).length() * 0.4);
    
    let mut verts_in = Vec::new();
    let mut verts_out = Vec::new();
    
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let pos = p0.lerp(p1, t);
        let normal = n0.lerp(n1, t).try_normalize().unwrap_or(Vec3::Y);
        let perp = edge.cross(normal).try_normalize().unwrap_or(Vec3::X);
        
        let v_in = pos - perp * bevel_width * 0.5;
        let v_out = pos + perp * bevel_width * 0.5;
        
        verts_in.push(mesh.positions.len() as u32);
        mesh.positions.push(v_in.to_array());
        mesh.normals.push(normal.to_array());
        mesh.uvs.push([t, 0.0]);
        
        verts_out.push(mesh.positions.len() as u32);
        mesh.positions.push(v_out.to_array());
        mesh.normals.push(normal.to_array());
        mesh.uvs.push([t, 1.0]);
    }
    
    for i in 0..segments as usize {
        mesh.indices.extend_from_slice(&[verts_in[i], verts_in[i+1], verts_out[i+1], verts_in[i], verts_out[i+1], verts_out[i]]);
    }
    Ok(())
}

/// Weight-based bevel: different widths per edge.
pub fn weighted_bevel(mesh: &MeshData, edges: &[(u32, u32, f32)], config: &ModelingConfig) -> Result<MeshData> {
    let mut result = mesh.clone();
    for &(v0, v1, weight) in edges {
        bevel_edge(&mut result, v0, v1, weight, 2)?;
    }
    if config.validate_after { result.validate()?; }
    if config.auto_smooth { result.recompute_normals(); }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_bevel_simple() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        };
        let sel = EdgeSelection::new(vec![(0, 1)]);
        let result = bevel_edges(&mesh, &sel, 0.1, 2, &ModelingConfig::default()).unwrap();
        assert!(result.positions.len() > mesh.positions.len());
    }
}
