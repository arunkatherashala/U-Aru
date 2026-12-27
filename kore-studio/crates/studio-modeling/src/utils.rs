//! Topology checking and mesh utilities.
use studio_core::{MeshData, Result, CoreError};
use std::collections::{BTreeMap, BTreeSet};
use glam::Vec3;

/// Vertex in mesh topology.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VertexId(pub u32);

/// Edge in mesh topology (normalized).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct EdgeId(pub(crate) (u32, u32));

impl EdgeId {
    pub fn new(v0: u32, v1: u32) -> Self {
        EdgeId(if v0 <= v1 { (v0, v1) } else { (v1, v0) })
    }
}

/// Face (triangle) in mesh topology.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct FaceId(pub u32);

/// Topology checker for validating mesh integrity.
#[derive(Debug)]
pub struct TopologyChecker {
    vertices: BTreeSet<VertexId>,
    edges: BTreeMap<EdgeId, usize>,
    faces: Vec<[u32; 3]>,
}

impl TopologyChecker {
    /// Build topology from a mesh.
    pub fn from_mesh(mesh: &MeshData) -> Result<Self> {
        let mut vertices = BTreeSet::new();
        let mut edges = BTreeMap::new();
        let mut faces = Vec::new();
        
        for i in 0..mesh.positions.len() {
            vertices.insert(VertexId(i as u32));
        }
        
        for tri in mesh.indices.chunks(3) {
            if tri.len() != 3 { return Err(CoreError::Invalid("non-triangular mesh".into())); }
            let tri = [tri[0], tri[1], tri[2]];
            faces.push(tri);
            
            for i in 0..3 {
                let v0 = tri[i];
                let v1 = tri[(i + 1) % 3];
                *edges.entry(EdgeId::new(v0, v1)).or_insert(0) += 1;
            }
        }
        
        Ok(TopologyChecker { vertices, edges, faces })
    }

    pub fn is_manifold(&self) -> bool {
        self.edges.values().all(|&c| c == 2)
    }

    pub fn is_closed(&self) -> bool {
        self.edges.values().all(|&c| c == 2)
    }

    pub fn euler_characteristic(&self) -> i32 {
        self.vertices.len() as i32 - self.edges.len() as i32 + self.faces.len() as i32
    }

    pub fn genus(&self) -> Option<i32> {
        if self.is_closed() {
            Some((2 - self.euler_characteristic()) / 2)
        } else {
            None
        }
    }

    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    pub fn connected_components(&self) -> usize {
        let mut visited = BTreeSet::new();
        let mut count = 0;
        
        for &v in &self.vertices {
            if !visited.contains(&v) {
                count += 1;
                let mut stack = vec![v];
                while let Some(curr) = stack.pop() {
                    if visited.insert(curr) {
                        for &edge in self.edges.keys() {
                            if edge.0.0 == curr.0 {
                                stack.push(VertexId(edge.0.1));
                            } else if edge.0.1 == curr.0 {
                                stack.push(VertexId(edge.0.0));
                            }
                        }
                    }
                }
            }
        }
        count
    }

    pub fn boundary_edges(&self) -> Vec<EdgeId> {
        self.edges.iter().filter(|(_, c)| **c == 1).map(|(e, _)| *e).collect()
    }
}

/// Mesh statistics.
#[derive(Debug, Clone)]
pub struct MeshStats {
    pub vertices: usize,
    pub triangles: usize,
    pub edges: usize,
    pub manifold: bool,
    pub closed: bool,
    pub euler_char: i32,
    pub genus: Option<i32>,
    pub components: usize,
    pub bounds: (Vec3, Vec3),
}

/// Compute mesh statistics.
pub fn mesh_stats(mesh: &MeshData) -> Result<MeshStats> {
    let topology = TopologyChecker::from_mesh(mesh)?;
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    
    for p in &mesh.positions {
        let v = Vec3::from(*p);
        min = min.min(v);
        max = max.max(v);
    }
    
    Ok(MeshStats {
        vertices: mesh.positions.len(),
        triangles: mesh.triangle_count(),
        edges: topology.edge_count(),
        manifold: topology.is_manifold(),
        closed: topology.is_closed(),
        euler_char: topology.euler_characteristic(),
        genus: topology.genus(),
        components: topology.connected_components(),
        bounds: (min, max),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_topology() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        };
        let top = TopologyChecker::from_mesh(&mesh).unwrap();
        assert_eq!(top.vertex_count(), 3);
        assert_eq!(top.face_count(), 1);
    }
}
