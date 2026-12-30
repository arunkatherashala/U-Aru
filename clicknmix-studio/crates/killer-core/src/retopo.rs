//! Retopology: quadric-error edge-collapse simplification (Garland-Heckbert
//! lite), vertex welding, target face count, error reporting.
use crate::math::Vec3;
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct SimpleMesh { pub positions: Vec<Vec3>, pub faces: Vec<[u32; 3]> }

pub fn weld(mesh: &SimpleMesh, eps: f32) -> SimpleMesh {
    let mut map: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut positions = Vec::new();
    let mut remap = vec![0u32; mesh.positions.len()];
    for (i, p) in mesh.positions.iter().enumerate() {
        let key = ((p.x / eps).round() as i64, (p.y / eps).round() as i64, (p.z / eps).round() as i64);
        remap[i] = *map.entry(key).or_insert_with(|| { positions.push(*p); positions.len() as u32 - 1 });
    }
    let faces = mesh.faces.iter().map(|f| [remap[f[0] as usize], remap[f[1] as usize], remap[f[2] as usize]])
        .filter(|f| f[0] != f[1] && f[1] != f[2] && f[0] != f[2]).collect();
    SimpleMesh { positions, faces }
}

fn face_plane(p: [Vec3; 3]) -> ([f32; 4], f32) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let area = n.length() * 0.5;
    let n = n.normalize();
    ([n.x, n.y, n.z, -n.dot(p[0])], area)
}

/// Quadric per vertex: sum of area-weighted plane outer products (sym 4x4, 10 coeffs).
fn quadrics(mesh: &SimpleMesh) -> Vec<[f32; 10]> {
    let mut q = vec![[0.0f32; 10]; mesh.positions.len()];
    for f in &mesh.faces {
        let (pl, area) = face_plane([mesh.positions[f[0] as usize], mesh.positions[f[1] as usize], mesh.positions[f[2] as usize]]);
        for &v in f {
            let qq = &mut q[v as usize];
            let idx = [(0,0),(0,1),(0,2),(0,3),(1,1),(1,2),(1,3),(2,2),(2,3),(3,3)];
            for (k, (i, j)) in idx.iter().enumerate() { qq[k] += pl[*i] * pl[*j] * area; }
        }
    }
    q
}

fn quadric_error(q: &[f32; 10], p: Vec3) -> f32 {
    let v = [p.x, p.y, p.z, 1.0];
    let idx = [(0,0),(0,1),(0,2),(0,3),(1,1),(1,2),(1,3),(2,2),(2,3),(3,3)];
    idx.iter().enumerate().map(|(k, (i, j))| {
        let w = if i == j { 1.0 } else { 2.0 };
        w * q[k] * v[*i] * v[*j]
    }).sum::<f32>().abs()
}

#[derive(Clone, Debug)]
pub struct RetopoReport { pub mesh: SimpleMesh, pub collapses: usize, pub max_error: f32 }

/// Collapse cheapest edges until `target_faces` reached (or no edges left).
/// Collapsed vertex = midpoint (robust; optimal point needs matrix inverse).
pub fn simplify(mesh: &SimpleMesh, target_faces: usize) -> RetopoReport {
    let mut m = weld(mesh, 1e-5);
    let mut collapses = 0;
    let mut max_error = 0.0f32;
    while m.faces.len() > target_faces {
        let q = quadrics(&m);
        // candidate edges
        let mut edges: Vec<(f32, u32, u32)> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for f in &m.faces {
            for e in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
                let key = (e.0.min(e.1), e.0.max(e.1));
                if seen.insert(key) {
                    let mid = (m.positions[key.0 as usize] + m.positions[key.1 as usize]) * 0.5;
                    let mut qq = q[key.0 as usize];
                    for k in 0..10 { qq[k] += q[key.1 as usize][k]; }
                    edges.push((quadric_error(&qq, mid), key.0, key.1));
                }
            }
        }
        if edges.is_empty() { break; }
        edges.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let (err, keep, drop) = edges[0];
        max_error = max_error.max(err);
        m.positions[keep as usize] = (m.positions[keep as usize] + m.positions[drop as usize]) * 0.5;
        for f in &mut m.faces { for v in f.iter_mut() { if *v == drop { *v = keep; } } }
        m.faces.retain(|f| f[0] != f[1] && f[1] != f[2] && f[0] != f[2]);
        collapses += 1;
        if collapses > 100_000 { break; }
    }
    // compact unused vertices
    let mut used = vec![false; m.positions.len()];
    for f in &m.faces { for &v in f { used[v as usize] = true; } }
    let mut remap = vec![0u32; m.positions.len()];
    let mut positions = Vec::new();
    for (i, p) in m.positions.iter().enumerate() {
        if used[i] { remap[i] = positions.len() as u32; positions.push(*p); }
    }
    let faces = m.faces.iter().map(|f| [remap[f[0] as usize], remap[f[1] as usize], remap[f[2] as usize]]).collect();
    RetopoReport { mesh: SimpleMesh { positions, faces }, collapses, max_error }
}

pub fn uv_sphere(rings: usize, segs: usize, radius: f32) -> SimpleMesh {
    let mut positions = Vec::new();
    for r in 0..=rings {
        let phi = r as f32 / rings as f32 * std::f32::consts::PI;
        for s in 0..segs {
            let th = s as f32 / segs as f32 * std::f32::consts::TAU;
            positions.push(Vec3::new(radius * phi.sin() * th.cos(), radius * phi.cos(), radius * phi.sin() * th.sin()));
        }
    }
    let mut faces = Vec::new();
    for r in 0..rings { for s in 0..segs {
        let a = (r * segs + s) as u32; let b = (r * segs + (s + 1) % segs) as u32;
        let c = ((r + 1) * segs + s) as u32; let d = ((r + 1) * segs + (s + 1) % segs) as u32;
        faces.push([a, c, b]); faces.push([b, c, d]);
    }}
    SimpleMesh { positions, faces }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sphere_simplifies_to_target() {
        let s = uv_sphere(16, 24, 1.0);
        assert!(s.faces.len() > 700);
        let r = simplify(&s, 200);
        assert!(r.mesh.faces.len() <= 220, "faces {}", r.mesh.faces.len());
        assert!(r.collapses > 50);
        // shape preserved: vertices still near unit sphere
        for p in &r.mesh.positions {
            assert!((p.length() - 1.0).abs() < 0.25, "r {}", p.length());
        }
        assert!(r.mesh.faces.iter().all(|f| f.iter().all(|&v| (v as usize) < r.mesh.positions.len())));
    }
    #[test]
    fn weld_merges_duplicates() {
        let m = SimpleMesh { positions: vec![Vec3::ZERO, Vec3::new(1.0,0.0,0.0), Vec3::new(0.0,1.0,0.0), Vec3::ZERO],
            faces: vec![[0,1,2]] };
        assert_eq!(weld(&m, 1e-4).positions.len(), 3);
    }
}
