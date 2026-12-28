//! Fur + garment patterns (K Studios items 50, 52).
//!
//! Fur: area-weighted strand scattering over a mesh with clumping,
//! curl and gravity droop, emitted as tapered ribbon geometry.
//! Garments: 2D sewing-pattern pieces (polygon outline, area,
//! ear-clipping triangulation) with seam-length validation — the
//! pattern side of cloth; draping/sewing sim is still pending.

use crate::math::Vec3;
use crate::scene::{Color, Material, Mesh, Node};

fn rng_next(state: &mut u64) -> f32 {
    // xorshift64* — deterministic grooms from a seed.
    let mut x = *state;
    x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
    *state = x;
    ((x.wrapping_mul(0x2545F4914F6CDD1D) >> 40) as f32) / (1u64 << 24) as f32
}

#[derive(Clone, Debug, PartialEq)]
pub struct FurStrand { pub root: Vec3, pub points: Vec<Vec3> }

#[derive(Clone, Debug)]
pub struct FurSystem {
    pub strands: Vec<FurStrand>,
    pub length: f32,
}
impl FurSystem {
    /// Scatter `count` strands over `mesh`, area-weighted.
    /// `clump` 0..1 pulls tips toward coarse clump directions,
    /// `curl` bends strands, `droop` sags them under gravity.
    pub fn scatter(mesh: &Mesh, count: usize, length: f32, seed: u64,
                   clump: f32, curl: f32, droop: f32) -> Self {
        let mut state = seed.max(1);
        // Triangle areas for weighted sampling.
        let areas: Vec<f32> = mesh.indices.iter().map(|t| {
            let (a, b, c) = (mesh.positions[t[0] as usize],
                             mesh.positions[t[1] as usize],
                             mesh.positions[t[2] as usize]);
            (b - a).cross(c - a).length() * 0.5
        }).collect();
        let total: f32 = areas.iter().sum();
        let segments = 4usize;
        let mut strands = Vec::with_capacity(count);
        if total <= 0.0 { return Self { strands, length }; }
        for _ in 0..count {
            let mut pick = rng_next(&mut state) * total;
            let mut tri = 0usize;
            while tri + 1 < areas.len() && pick > areas[tri] {
                pick -= areas[tri]; tri += 1;
            }
            let t = mesh.indices[tri];
            let (mut u, mut v) = (rng_next(&mut state), rng_next(&mut state));
            if u + v > 1.0 { u = 1.0 - u; v = 1.0 - v; }
            let w = 1.0 - u - v;
            let root = mesh.positions[t[0] as usize] * w
                + mesh.positions[t[1] as usize] * u
                + mesh.positions[t[2] as usize] * v;
            let normal = (mesh.normals[t[0] as usize] * w
                + mesh.normals[t[1] as usize] * u
                + mesh.normals[t[2] as usize] * v).normalize();
            // Clump direction: quantized root cell -> shared lean.
            let cell = Vec3::new((root.x * 3.0).floor(), (root.y * 3.0).floor(),
                                 (root.z * 3.0).floor());
            let lean = Vec3::new((cell.x * 12.9898).sin(), (cell.y * 78.233).sin(),
                                 (cell.z * 37.719).sin()) * 0.35;
            let dir = (normal + lean * clump.clamp(0.0, 1.0)).normalize();
            let len = length * (0.75 + 0.5 * rng_next(&mut state));
            let side = dir.cross(Vec3::Y).normalize();
            let mut points = Vec::with_capacity(segments + 1);
            for s in 0..=segments {
                let f = s as f32 / segments as f32;
                let bend = side * (curl * (f * std::f32::consts::PI).sin() * len * 0.3);
                let sag = Vec3::new(0.0, -droop * f * f * len, 0.0);
                points.push(root + dir * (len * f) + bend + sag);
            }
            strands.push(FurStrand { root, points });
        }
        Self { strands, length }
    }
    /// Tapered ribbon geometry for every strand.
    pub fn to_node(&self, name: &str, color: Color, width: f32) -> Node {
        let mut mesh = Mesh::default();
        for strand in &self.strands {
            let base = mesh.positions.len() as u32;
            let n = strand.points.len();
            for (i, p) in strand.points.iter().enumerate() {
                let f = i as f32 / (n - 1).max(1) as f32;
                let dir = if i + 1 < n { strand.points[i + 1] - *p }
                          else { *p - strand.points[i - 1] };
                let mut side = dir.cross(Vec3::Y);
                if side.length() < 1e-4 { side = Vec3::new(1.0, 0.0, 0.0); }
                let side = side.normalize() * (width * (1.0 - f * 0.85));
                mesh.positions.push(*p - side);
                mesh.positions.push(*p + side);
                mesh.normals.push(Vec3::Y); mesh.normals.push(Vec3::Y);
                mesh.uvs.push([0.0, f]); mesh.uvs.push([1.0, f]);
            }
            for i in 0..n - 1 {
                let a = base + (i * 2) as u32;
                mesh.indices.push([a, a + 1, a + 2]);
                mesh.indices.push([a + 1, a + 3, a + 2]);
            }
        }
        Node::new(name).with_mesh(mesh, Material::matte(color))
    }
}

// ------------------------------------------------------------ garments

#[derive(Clone, Debug, PartialEq)]
pub struct PatternPiece {
    pub name: String,
    /// 2D outline (metres), simple polygon, either winding.
    pub outline: Vec<[f32; 2]>,
}
impl PatternPiece {
    pub fn signed_area(&self) -> f32 {
        let n = self.outline.len();
        (0..n).map(|i| {
            let a = self.outline[i]; let b = self.outline[(i + 1) % n];
            a[0] * b[1] - b[0] * a[1]
        }).sum::<f32>() * 0.5
    }
    pub fn area(&self) -> f32 { self.signed_area().abs() }
    pub fn perimeter(&self) -> f32 {
        let n = self.outline.len();
        (0..n).map(|i| {
            let a = self.outline[i]; let b = self.outline[(i + 1) % n];
            ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
        }).sum()
    }
    pub fn edge_len(&self, edge: usize) -> f32 {
        let n = self.outline.len();
        let a = self.outline[edge % n]; let b = self.outline[(edge + 1) % n];
        ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
    }
    /// Ear-clipping triangulation (simple polygons).
    pub fn triangulate(&self) -> Vec<[usize; 3]> {
        let n = self.outline.len();
        if n < 3 { return Vec::new(); }
        let mut idx: Vec<usize> = (0..n).collect();
        if self.signed_area() < 0.0 { idx.reverse(); } // make CCW
        let cross = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
            (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        };
        let in_tri = |p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
            cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0
        };
        let mut tris = Vec::new();
        let mut guard = 0;
        while idx.len() > 3 && guard < n * n * 4 {
            guard += 1;
            let m = idx.len();
            let mut clipped = false;
            for i in 0..m {
                let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
                let (a, b, c) = (self.outline[ia], self.outline[ib], self.outline[ic]);
                if cross(a, b, c) <= 0.0 { continue; } // reflex
                let blocked = idx.iter().any(|&j| j != ia && j != ib && j != ic
                    && in_tri(self.outline[j], a, b, c));
                if blocked { continue; }
                tris.push([ia, ib, ic]);
                idx.remove(i);
                clipped = true;
                break;
            }
            if !clipped { break; }
        }
        if idx.len() == 3 { tris.push([idx[0], idx[1], idx[2]]); }
        tris
    }
    /// Flat mesh of the piece at height `z` (pattern preview).
    pub fn to_mesh(&self, z: f32) -> Mesh {
        let mut mesh = Mesh::default();
        for p in &self.outline {
            mesh.positions.push(Vec3::new(p[0], p[1], z));
            mesh.normals.push(Vec3::new(0.0, 0.0, 1.0));
            mesh.uvs.push([p[0], p[1]]);
        }
        mesh.indices = self.triangulate().iter()
            .map(|t| [t[0] as u32, t[1] as u32, t[2] as u32]).collect();
        mesh
    }
}

#[derive(Clone, Debug, Default)]
pub struct GarmentPattern {
    pub pieces: Vec<PatternPiece>,
    /// (piece_a, edge_a, piece_b, edge_b) sewn together.
    pub seams: Vec<(usize, usize, usize, usize)>,
}
impl GarmentPattern {
    pub fn total_area(&self) -> f32 { self.pieces.iter().map(|p| p.area()).sum() }
    /// Seam errors: sewn edges whose lengths differ beyond `tol`.
    pub fn seam_errors(&self, tol: f32) -> Vec<String> {
        let mut errors = Vec::new();
        for &(pa, ea, pb, eb) in &self.seams {
            let (Some(a), Some(b)) = (self.pieces.get(pa), self.pieces.get(pb))
            else { errors.push(format!("seam piece index out of range ({pa},{pb})")); continue };
            let (la, lb) = (a.edge_len(ea), b.edge_len(eb));
            if (la - lb).abs() > tol {
                errors.push(format!("seam {}#{} ({la:.3}m) != {}#{} ({lb:.3}m)",
                                    a.name, ea, b.name, eb));
            }
        }
        errors
    }
    /// Hero cape: trapezoid back panel + hood arc piece, sewn at neck.
    pub fn cape(width: f32, length: f32) -> Self {
        let back = PatternPiece { name: "cape_back".into(), outline: vec![
            [-width * 0.3, 0.0], [width * 0.3, 0.0],
            [width * 0.5, -length], [-width * 0.5, -length]] };
        let hood = PatternPiece { name: "hood".into(), outline: vec![
            [-width * 0.3, 0.0], [width * 0.3, 0.0],
            [width * 0.22, width * 0.35], [-width * 0.22, width * 0.35]] };
        Self { pieces: vec![back, hood], seams: vec![(0, 0, 1, 0)] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fur_scatter_deterministic_on_surface() {
        let ball = Mesh::sphere(1.0, 20, 14);
        let fur = FurSystem::scatter(&ball, 300, 0.35, 42, 0.5, 0.4, 0.3);
        assert_eq!(fur.strands.len(), 300);
        for s in &fur.strands {
            assert!((s.root.length() - 1.0).abs() < 0.06, "root {}", s.root.length());
            assert!(s.points.last().unwrap().length() > 1.05);
        }
        let again = FurSystem::scatter(&ball, 300, 0.35, 42, 0.5, 0.4, 0.3);
        assert_eq!(fur.strands[0].points, again.strands[0].points);
        let node = fur.to_node("Fur", Color::rgb(0.6, 0.4, 0.2), 0.01);
        let mesh = node.mesh.unwrap();
        assert_eq!(mesh.indices.len(), 300 * 4 * 2);
        assert_eq!(mesh.positions.len(), mesh.normals.len());
    }
    #[test]
    fn pattern_area_triangulation_seams() {
        // L-shaped piece: area 3 (2x2 minus 1x1).
        let l = PatternPiece { name: "L".into(), outline: vec![
            [0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0], [1.0, 2.0], [0.0, 2.0]] };
        assert!((l.area() - 3.0).abs() < 1e-6);
        let tris = l.triangulate();
        assert_eq!(tris.len(), 4);
        let tri_area: f32 = tris.iter().map(|t| {
            let (a, b, c) = (l.outline[t[0]], l.outline[t[1]], l.outline[t[2]]);
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() * 0.5
        }).sum();
        assert!((tri_area - 3.0).abs() < 1e-5, "tri_area {tri_area}");
        let cape = GarmentPattern::cape(1.2, 1.6);
        assert!(cape.total_area() > 1.0);
        assert!(cape.seam_errors(0.01).is_empty(), "{:?}", cape.seam_errors(0.01));
        let mut bad = GarmentPattern::cape(1.2, 1.6);
        bad.seams = vec![(0, 1, 1, 0)]; // long edge vs neck edge
        assert_eq!(bad.seam_errors(0.01).len(), 1);
        assert_eq!(cape.pieces[0].to_mesh(0.0).indices.len(), 2);
    }
}
