//! Topology checking and mesh utilities for modeling operations.

use studio_core::{MeshData, Result, CoreError};
use std::collections::{BTreeMap, BTreeSet};
use glam::Vec3;

/// A vertex in mesh topology.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VertexId(pub u32);

/// An edge in mesh topology, normalized to (min, max).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct EdgeId(pub(crate) (u32, u32));

impl EdgeId {
    pub fn new(v0: u32, v1: u32) -> Self {
        if v0 <= v1 {
            EdgeId((v0, v1))
        } else {
            EdgeId((v1, v0))
        }
    }

    pub fn v0(&self) -> u32 {
        self.0.0
    }

    pub fn v1(&self) -> u32 {
        self.0.1
    }
}

/// A face (triangle) in mesh topology.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct FaceId(pub u32);

/// Topology checker for validating mesh integrity.
#[derive(Debug)]
pub struct TopologyChecker {
    vertices: BTreeSet<VertexId>,
    edges: BTreeMap<EdgeId, usize>,
    faces: Vec<[u32; 3]>,
    vertex_faces: BTreeMap<VertexId, Vec<FaceId>>,
}

impl TopologyChecker {
    /// Build topology from a mesh.
    pub fn from_mesh(mesh: &MeshData) -> Result<Self> {
        let mut checker = TopologyChecker {
            vertices: BTreeSet::new(),
            edges: BTreeMap::new(),
            faces: Vec::new(),
            vertex_faces: BTreeMap::new(),
        };

        // Add vertices
        for i in 0..mesh.positions.len() {
            checker.vertices.insert(VertexId(i as u32));
        }

        // Add faces and edges
        for (face_idx, tri) in mesh.indices.chunks(3).enumerate() {
            if tri.len() != 3 {
                return Err(CoreError::Invalid("non-triangular face in mesh".into()));
            }

            let tri = [tri[0], tri[1], tri[2]];
            checker.faces.push(tri);

            // Check vertex indices are valid
            for &vi in &tri {
                if vi as usize >= mesh.positions.len() {
                    return Err(CoreError::Invalid(format!("vertex index {} out of range", vi)));
                }
                let vid = VertexId(vi);
                checker
                    .vertex_faces
                    .entry(vid)
                    .or_insert_with(Vec::new)
                    .push(FaceId(face_idx as u32));
            }

            // Add edges
            for i in 0..3 {
                let v0 = tri[i];
                let v1 = tri[(i + 1) % 3];
                let edge = EdgeId::new(v0, v1);
                *checker.edges.entry(edge).or_insert(0) += 1;
            }
        }

        Ok(checker)
    }

    /// Check if the mesh is a valid closed manifold.
    pub fn is_manifold(&self) -> bool {
        self.edges.values().all(|&count| count == 2)
    }

    /// Check for boundary edges (edges with only 1 incident face).
    pub fn boundary_edges(&self) -> Vec<EdgeId> {
        self.edges
            .iter()
            .filter(|(_, count)| **count == 1)
            .map(|(edge, _)| *edge)
            .collect()
    }

    /// Check if mesh is closed (no boundary edges).
    pub fn is_closed(&self) -> bool {
        self.edges.values().all(|&count| count == 2)
    }

    /// Euler characteristic: V - E + F
    pub fn euler_characteristic(&self) -> i32 {
        let v = self.vertices.len() as i32;
        let e = self.edges.len() as i32;
        let f = self.faces.len() as i32;
        v - e + f
    }

    /// Genus: for closed surfaces, (2 - euler_char) / 2
    pub fn genus(&self) -> Option<i32> {
        if self.is_closed() {
            Some((2 - self.euler_characteristic()) / 2)
        } else {
            None
        }
    }

    /// Check if the mesh is a valid genus-0 sphere.
    pub fn is_sphere_topology(&self) -> bool {
        self.is_closed() && self.genus() == Some(0)
    }

    /// Vertex count.
    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    /// Edge count.
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Face (triangle) count.
    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    /// Connected components (islands) in the mesh.
    pub fn connected_components(&self) -> usize {
        let mut visited = BTreeSet::new();
        let mut components = 0;

        for &v in &self.vertices {
            if !visited.contains(&v) {
                components += 1;
                self.dfs_component(v, &mut visited);
            }
        }

        components
    }

    fn dfs_component(&self, start: VertexId, visited: &mut BTreeSet<VertexId>) {
        let mut stack = vec![start];

        while let Some(v) = stack.pop() {
            if visited.insert(v) {
                // Find all adjacent vertices
                for (&edge, _) in &self.edges {
                    if edge.v0() == v.0 {
                        stack.push(VertexId(edge.v1()));
                    } else if edge.v1() == v.0 {
                        stack.push(VertexId(edge.v0()));
                    }
                }
            }
        }
    }

    /// Find non-manifold vertices.
    pub fn non_manifold_vertices(&self) -> Vec<VertexId> {
        let mut vert_edge_count = BTreeMap::new();

        for &edge in self.edges.keys() {
            *vert_edge_count.entry(VertexId(edge.v0())).or_insert(0) += 1;
            *vert_edge_count.entry(VertexId(edge.v1())).or_insert(0) += 1;
        }

        vert_edge_count
            .into_iter()
            .filter(|(_, degree)| *degree < 3)
            .map(|(v, _)| v)
            .collect()
    }
}

/// Compute mesh statistics.
pub fn mesh_stats(mesh: &MeshData) -> Result<MeshStats> {
    let tri_count = mesh.triangle_count();
    let vert_count = mesh.positions.len();

    let topology = TopologyChecker::from_mesh(mesh)?;

    let bounds = compute_bounds(&mesh.positions);

    Ok(MeshStats {
        vertices: vert_count,
        triangles: tri_count,
        edges: topology.edge_count(),
        manifold: topology.is_manifold(),
        closed: topology.is_closed(),
        euler_char: topology.euler_characteristic(),
        genus: topology.genus(),
        components: topology.connected_components(),
        bounds,
    })
}

/// Statistics about a mesh.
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

fn compute_bounds(positions: &[[f32; 3]]) -> (Vec3, Vec3) {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);

    for p in positions {
        let v = Vec3::from(*p);
        min = min.min(v);
        max = max.max(v);
    }

    (min, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_edge_id_normalization() {
        let e1 = EdgeId::new(0, 1);
        let e2 = EdgeId::new(1, 0);
        assert_eq!(e1, e2);
    }

    #[test]
    fn test_mesh_stats_triangle_count() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        };

        let stats = mesh_stats(&mesh).unwrap();
        assert_eq!(stats.vertices, 3);
        assert_eq!(stats.triangles, 1);
    }

    #[test]
    fn test_boundary_detection() {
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

        let topology = TopologyChecker::from_mesh(&mesh).unwrap();
        assert!(!topology.is_closed());
        assert!(!topology.boundary_edges().is_empty());
    }
}
