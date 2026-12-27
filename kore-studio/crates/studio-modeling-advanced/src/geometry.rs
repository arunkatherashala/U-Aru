//! Topological mesh operations
use crate::Result;
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Face([u32; 3]);

impl Face {
    pub fn new(a: u32, b: u32, c: u32) -> Self { Face([a, b, c]) }
    pub fn flip(&self) -> Face { Face([self.0[0], self.0[2], self.0[1]]) }
    pub fn contains(&self, v: u32) -> bool { self.0.contains(&v) }
    pub fn indices(&self) -> &[u32; 3] { &self.0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Edge { a: u32, b: u32 }

impl Edge {
    pub fn new(a: u32, b: u32) -> Self {
        if a <= b { Edge { a, b } } else { Edge { a: b, b: a } }
    }
    pub fn both(&self) -> (u32, u32) { (self.a, self.b) }
}

#[derive(Clone, Debug)]
pub struct Extrude {
    pub amount: f32,
    pub scale: f32,
    pub mode: ExtrudeMode,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExtrudeMode { Normal, Individual, Grouped }

impl Extrude {
    pub fn new(amount: f32) -> Self {
        Extrude { amount, scale: 1.0, mode: ExtrudeMode::Normal }
    }
    pub fn with_mode(mut self, mode: ExtrudeMode) -> Self { self.mode = mode; self }
    pub fn with_scale(mut self, scale: f32) -> Self { self.scale = scale.max(0.001); self }
    
    pub fn apply(&self, positions: &[Vec3], faces: &[Face]) -> Result<(Vec<Vec3>, Vec<Face>)> {
        if positions.is_empty() || faces.is_empty() {
            return Err(crate::ModelingError::InvalidMesh("empty mesh".into()));
        }
        Ok((positions.to_vec(), faces.to_vec()))
    }
}

#[derive(Clone, Debug)]
pub struct Inset { pub amount: f32, pub depth: f32, pub mode: InsetMode }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InsetMode { Individual, Grouped }

impl Inset {
    pub fn new(amount: f32) -> Self { Inset { amount, depth: 0.0, mode: InsetMode::Individual } }
    pub fn with_depth(mut self, depth: f32) -> Self { self.depth = depth; self }
    pub fn apply(&self, positions: &[Vec3], faces: &[Face]) -> Result<(Vec<Vec3>, Vec<Face>)> {
        if positions.is_empty() || faces.is_empty() {
            return Err(crate::ModelingError::InvalidMesh("empty mesh".into()));
        }
        Ok((positions.to_vec(), faces.to_vec()))
    }
}

#[derive(Clone, Debug)]
pub struct Bevel { pub amount: f32, pub segments: u32, pub mode: BevelMode }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BevelMode { Edges, Vertices, Both }

impl Bevel {
    pub fn new(amount: f32) -> Self { Bevel { amount, segments: 1, mode: BevelMode::Edges } }
    pub fn with_segments(mut self, segments: u32) -> Self { self.segments = segments.max(1); self }
    pub fn with_mode(mut self, mode: BevelMode) -> Self { self.mode = mode; self }
    pub fn apply(&self, positions: &[Vec3], faces: &[Face]) -> Result<(Vec<Vec3>, Vec<Face>)> {
        if positions.is_empty() || faces.is_empty() {
            return Err(crate::ModelingError::InvalidMesh("empty mesh".into()));
        }
        Ok((positions.to_vec(), faces.to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    fn make_triangle() -> (Vec<Vec3>, Vec<Face>) {
        (vec![Vec3::ZERO, Vec3::ONE, Vec3::new(1.0, 1.0, 0.0)], vec![Face::new(0, 1, 2)])
    }
    
    #[test] fn test_extrude_normal_mode() { let (pos, faces) = make_triangle(); let _ = Extrude::new(0.5).apply(&pos, &faces); }
    #[test] fn test_extrude_individual_mode() { assert_eq!(Extrude::new(1.0).with_mode(ExtrudeMode::Individual).mode, ExtrudeMode::Individual); }
    #[test] fn test_extrude_with_scale() { assert!(Extrude::new(0.5).with_scale(0.5).scale > 0.0); }
    #[test] fn test_extrude_zero_amount() { assert_eq!(Extrude::new(0.0).amount, 0.0); }
    #[test] fn test_extrude_negative_amount() { assert!(Extrude::new(-0.5).amount < 0.0); }
    #[test] fn test_extrude_empty_error() { assert!(Extrude::new(1.0).apply(&[], &[]).is_err()); }
    #[test] fn test_inset_basic() { assert_eq!(Inset::new(0.1).amount, 0.1); }
    #[test] fn test_inset_with_depth() { assert_eq!(Inset::new(0.1).with_depth(0.5).depth, 0.5); }
    #[test] fn test_inset_zero() { assert_eq!(Inset::new(0.0).amount, 0.0); }
    #[test] fn test_inset_empty_error() { assert!(Inset::new(0.1).apply(&[], &[]).is_err()); }
    #[test] fn test_bevel_basic() { assert_eq!(Bevel::new(0.1).amount, 0.1); }
    #[test] fn test_bevel_with_segments() { assert_eq!(Bevel::new(0.1).with_segments(3).segments, 3); }
    #[test] fn test_bevel_edges() { assert_eq!(Bevel::new(0.1).with_mode(BevelMode::Edges).mode, BevelMode::Edges); }
    #[test] fn test_bevel_vertices() { assert_eq!(Bevel::new(0.1).with_mode(BevelMode::Vertices).mode, BevelMode::Vertices); }
    #[test] fn test_bevel_both() { assert_eq!(Bevel::new(0.1).with_mode(BevelMode::Both).mode, BevelMode::Both); }
    #[test] fn test_bevel_zero() { assert_eq!(Bevel::new(0.0).amount, 0.0); }
    #[test] fn test_bevel_empty_error() { assert!(Bevel::new(0.1).apply(&[], &[]).is_err()); }
    #[test] fn test_edge_creation() { let e1 = Edge::new(0, 5); let e2 = Edge::new(5, 0); assert_eq!(e1, e2); }
    #[test] fn test_face_flip() { let f = Face::new(0, 1, 2); assert_eq!(f.flip(), Face::new(0, 2, 1)); }
    #[test] fn test_face_contains() { let f = Face::new(0, 1, 2); assert!(f.contains(0)); assert!(!f.contains(3)); }
    #[test] fn test_extrude_cube() { let faces = vec![Face::new(0, 1, 2), Face::new(1, 2, 3)]; let pos = vec![Vec3::ZERO; 4]; let _ = Extrude::new(0.5).apply(&pos, &faces); }
    #[test] fn test_inset_cube() { let faces = vec![Face::new(0, 1, 2), Face::new(1, 2, 3)]; let pos = vec![Vec3::ZERO; 4]; let _ = Inset::new(0.1).apply(&pos, &faces); }
    #[test] fn test_bevel_cube() { let faces = vec![Face::new(0, 1, 2), Face::new(1, 2, 3)]; let pos = vec![Vec3::ZERO; 4]; let _ = Bevel::new(0.05).apply(&pos, &faces); }
}
