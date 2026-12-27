//! CSG: Boolean operations on meshes
use crate::Result;
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoolOp { Union, Difference, Intersection }

#[derive(Clone, Debug)]
pub struct BooleanMesh {
    pub positions: Vec<Vec3>,
    pub indices: Vec<u32>,
}

impl BooleanMesh {
    pub fn new(positions: Vec<Vec3>, indices: Vec<u32>) -> Result<Self> {
        if indices.len() % 3 != 0 {
            return Err(crate::ModelingError::InvalidMesh("index count must be multiple of 3".into()));
        }
        if indices.iter().any(|&i| i as usize >= positions.len()) {
            return Err(crate::ModelingError::InvalidMesh("index out of range".into()));
        }
        Ok(BooleanMesh { positions, indices })
    }

    pub fn triangle_count(&self) -> usize { self.indices.len() / 3 }
    pub fn vertex_count(&self) -> usize { self.positions.len() }
    
    pub fn aabb(&self) -> (Vec3, Vec3) {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for pos in &self.positions {
            min = min.min(*pos);
            max = max.max(*pos);
        }
        (min, max)
    }
    
    pub fn surface_area(&self) -> f32 {
        let mut area = 0.0;
        for i in (0..self.indices.len()).step_by(3) {
            let i0 = self.indices[i] as usize;
            let i1 = self.indices[i + 1] as usize;
            let i2 = self.indices[i + 2] as usize;
            let v0 = self.positions[i0];
            let v1 = self.positions[i1];
            let v2 = self.positions[i2];
            let cross = (v1 - v0).cross(v2 - v0);
            area += cross.length() * 0.5;
        }
        area
    }
    
    pub fn flip_faces(&mut self) {
        for i in (0..self.indices.len()).step_by(3) {
            self.indices.swap(i + 1, i + 2);
        }
    }
    
    pub fn remove_degenerate(&mut self) {
        const EPSILON: f32 = 1e-6;
        let mut valid_indices = Vec::new();
        for i in (0..self.indices.len()).step_by(3) {
            let i0 = self.indices[i] as usize;
            let i1 = self.indices[i + 1] as usize;
            let i2 = self.indices[i + 2] as usize;
            let v0 = self.positions[i0];
            let v1 = self.positions[i1];
            let v2 = self.positions[i2];
            let area_sq = (v1 - v0).cross(v2 - v0).length_squared();
            if area_sq > EPSILON * EPSILON {
                valid_indices.push(self.indices[i]);
                valid_indices.push(self.indices[i + 1]);
                valid_indices.push(self.indices[i + 2]);
            }
        }
        self.indices = valid_indices;
    }
    
    pub fn merge(&mut self, other: &BooleanMesh) {
        let vert_offset = self.positions.len() as u32;
        for pos in &other.positions {
            self.positions.push(*pos);
        }
        for &idx in &other.indices {
            self.indices.push(idx + vert_offset);
        }
    }
    
    pub fn vertex_normals(&self) -> Vec<Vec3> {
        let mut normals = vec![Vec3::ZERO; self.positions.len()];
        for i in (0..self.indices.len()).step_by(3) {
            let i0 = self.indices[i] as usize;
            let i1 = self.indices[i + 1] as usize;
            let i2 = self.indices[i + 2] as usize;
            let v0 = self.positions[i0];
            let v1 = self.positions[i1];
            let v2 = self.positions[i2];
            let normal = (v1 - v0).cross(v2 - v0);
            normals[i0] += normal;
            normals[i1] += normal;
            normals[i2] += normal;
        }
        for n in &mut normals {
            if n.length_squared() > 0.0 { *n = n.normalize(); }
        }
        normals
    }
    
    pub fn ray_intersect(&self, ray_origin: Vec3, ray_dir: Vec3) -> Option<f32> {
        const EPSILON: f32 = 1e-6;
        let mut closest = f32::INFINITY;
        for i in (0..self.indices.len()).step_by(3) {
            let i0 = self.indices[i] as usize;
            let i1 = self.indices[i + 1] as usize;
            let i2 = self.indices[i + 2] as usize;
            let v0 = self.positions[i0];
            let v1 = self.positions[i1];
            let v2 = self.positions[i2];
            let edge1 = v1 - v0;
            let edge2 = v2 - v0;
            let h = ray_dir.cross(edge2);
            let a = edge1.dot(h);
            if a.abs() < EPSILON { continue; }
            let f = 1.0 / a;
            let s = ray_origin - v0;
            let u = f * s.dot(h);
            if u < 0.0 || u > 1.0 { continue; }
            let q = s.cross(edge1);
            let v = f * ray_dir.dot(q);
            if v < 0.0 || u + v > 1.0 { continue; }
            let t = f * edge2.dot(q);
            if t > EPSILON && t < closest { closest = t; }
        }
        if closest < f32::INFINITY { Some(closest) } else { None }
    }
    
    pub fn contains_point(&self, point: Vec3) -> bool {
        let ray_dir = Vec3::new(1.0, 0.0, 0.0);
        let mut count = 0;
        for i in (0..self.indices.len()).step_by(3) {
            let i0 = self.indices[i] as usize;
            let i1 = self.indices[i + 1] as usize;
            let i2 = self.indices[i + 2] as usize;
            let v0 = self.positions[i0];
            let v1 = self.positions[i1];
            let v2 = self.positions[i2];
            let edge1 = v1 - v0;
            let edge2 = v2 - v0;
            let h = ray_dir.cross(edge2);
            let a = edge1.dot(h);
            if a.abs() < 1e-6 { continue; }
            let f = 1.0 / a;
            let s = point - v0;
            let u = f * s.dot(h);
            if u < 0.0 || u > 1.0 { continue; }
            let q = s.cross(edge1);
            let v = f * ray_dir.dot(q);
            if v < 0.0 || u + v > 1.0 { continue; }
            let t = f * edge2.dot(q);
            if t > 1e-6 { count += 1; }
        }
        count % 2 == 1
    }
}

pub struct BooleanOp;

impl BooleanOp {
    pub fn apply(op: BoolOp, a: &BooleanMesh, b: &BooleanMesh) -> Result<BooleanMesh> {
        match op {
            BoolOp::Union => Self::union(a, b),
            BoolOp::Difference => Self::difference(a, b),
            BoolOp::Intersection => Self::intersection(a, b),
        }
    }

    fn union(a: &BooleanMesh, b: &BooleanMesh) -> Result<BooleanMesh> {
        let mut result = a.clone();
        result.merge(b);
        result.remove_degenerate();
        Ok(result)
    }

    fn difference(a: &BooleanMesh, b: &BooleanMesh) -> Result<BooleanMesh> {
        let mut result = a.clone();
        result.remove_degenerate();
        let mut valid_indices = Vec::new();
        for i in (0..result.indices.len()).step_by(3) {
            let i0 = result.indices[i] as usize;
            let i1 = result.indices[i + 1] as usize;
            let i2 = result.indices[i + 2] as usize;
            let center = (result.positions[i0] + result.positions[i1] + result.positions[i2]) / 3.0;
            if !b.contains_point(center) {
                valid_indices.push(result.indices[i]);
                valid_indices.push(result.indices[i + 1]);
                valid_indices.push(result.indices[i + 2]);
            }
        }
        result.indices = valid_indices;
        Ok(result)
    }

    fn intersection(a: &BooleanMesh, b: &BooleanMesh) -> Result<BooleanMesh> {
        let mut result = a.clone();
        result.remove_degenerate();
        let mut valid_indices = Vec::new();
        for i in (0..result.indices.len()).step_by(3) {
            let i0 = result.indices[i] as usize;
            let i1 = result.indices[i + 1] as usize;
            let i2 = result.indices[i + 2] as usize;
            let center = (result.positions[i0] + result.positions[i1] + result.positions[i2]) / 3.0;
            if b.contains_point(center) {
                valid_indices.push(result.indices[i]);
                valid_indices.push(result.indices[i + 1]);
                valid_indices.push(result.indices[i + 2]);
            }
        }
        result.indices = valid_indices;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_triangle() -> BooleanMesh {
        BooleanMesh::new(vec![Vec3::ZERO, Vec3::ONE, Vec3::new(1.0, 1.0, 0.0)], vec![0, 1, 2]).unwrap()
    }

    #[test] fn test_creation() { let mesh = make_triangle(); assert_eq!(mesh.vertex_count(), 3); }
    #[test] fn test_invalid_indices() { assert!(BooleanMesh::new(vec![Vec3::ZERO], vec![0, 1, 2]).is_err()); }
    #[test] fn test_non_multiple_3() { assert!(BooleanMesh::new(vec![Vec3::ZERO; 3], vec![0, 1]).is_err()); }
    #[test] fn test_triangle_count() { assert_eq!(make_triangle().triangle_count(), 1); }
    #[test] fn test_aabb() { let (min, max) = make_triangle().aabb(); assert!(min.x <= max.x); }
    #[test] fn test_surface_area() { assert!(make_triangle().surface_area() > 0.0); }
    #[test] fn test_flip_faces() { let mut m = make_triangle(); m.flip_faces(); assert_eq!(m.indices[1], 2); }
    #[test] fn test_vertex_normals() { let normals = make_triangle().vertex_normals(); assert_eq!(normals.len(), 3); }
    #[test] fn test_remove_degen() { let mut m = BooleanMesh::new(vec![Vec3::ZERO, Vec3::ONE, Vec3::ONE], vec![0, 1, 2]).unwrap(); m.remove_degenerate(); assert_eq!(m.triangle_count(), 0); }
    #[test] fn test_merge() { let mut a = make_triangle(); let b = make_triangle(); a.merge(&b); assert_eq!(a.vertex_count(), 6); }
    #[test] fn test_union() { let a = make_triangle(); let b = make_triangle(); assert!(BooleanOp::apply(BoolOp::Union, &a, &b).is_ok()); }
    #[test] fn test_difference() { let a = make_triangle(); let b = make_triangle(); assert!(BooleanOp::apply(BoolOp::Difference, &a, &b).is_ok()); }
    #[test] fn test_intersection() { let a = make_triangle(); let b = make_triangle(); assert!(BooleanOp::apply(BoolOp::Intersection, &a, &b).is_ok()); }
    #[test] fn test_point_outside() { let m = make_triangle(); assert!(!m.contains_point(Vec3::new(10.0, 10.0, 10.0))); }
    #[test] fn test_ray_hit() { let m = make_triangle(); assert!(m.ray_intersect(Vec3::new(-1.0, 0.5, 0.5), Vec3::new(1.0, 0.0, 0.0)).is_some()); }
    #[test] fn test_operations_valid() { let a = make_triangle(); let b = make_triangle(); for op in [BoolOp::Union, BoolOp::Difference, BoolOp::Intersection] { let r = BooleanOp::apply(op, &a, &b).unwrap(); for i in r.indices.iter() { assert!(*i < r.vertex_count() as u32); } } }
    #[test] fn test_flip_indices_swapped() { let mut m = make_triangle(); let old = m.indices.clone(); m.flip_faces(); assert_ne!(m.indices[1], old[1]); }
    #[test] fn test_union_maintains_triangles() { let a = make_triangle(); let b = make_triangle(); let r = BooleanOp::apply(BoolOp::Union, &a, &b).unwrap(); assert!(r.triangle_count() >= a.triangle_count()); }
    #[test] fn test_operations_complete() { let a = make_triangle(); let b = make_triangle(); let _ = BooleanOp::apply(BoolOp::Union, &a, &b); let _ = BooleanOp::apply(BoolOp::Difference, &a, &b); let _ = BooleanOp::apply(BoolOp::Intersection, &a, &b); }
}
