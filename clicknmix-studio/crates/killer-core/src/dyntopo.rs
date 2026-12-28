//! Dynamic topology sculpting (K Studios item 20).
//!
//! Real conforming refinement/decimation for sculpt brushes: long
//! edges inside the brush sphere are bisected (both triangles that
//! share the edge split together, so no cracks), and short edges can
//! be collapsed back. This is the core of Blender-style Dyntopo;
//! the sculpt UI / detail-size brush wiring is still pending.

use crate::math::Vec3;
use crate::scene::Mesh;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DynTopoStats {
    pub splits: usize,
    pub collapses: usize,
    pub before_tris: usize,
    pub after_tris: usize,
    pub max_edge_after: f32,
}

/// (min, max, mean) over unique mesh edges.
pub fn edge_length_stats(mesh: &Mesh) -> (f32, f32, f32) {
    let mut seen: HashMap<(u32, u32), f32> = HashMap::new();
    for t in &mesh.indices {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let key = if a < b { (a, b) } else { (b, a) };
            seen.entry(key).or_insert_with(|| {
                (mesh.positions[a as usize] - mesh.positions[b as usize]).length()
            });
        }
    }
    if seen.is_empty() { return (0.0, 0.0, 0.0); }
    let (mut mn, mut mx, mut sum) = (f32::MAX, 0.0f32, 0.0f32);
    for l in seen.values() { mn = mn.min(*l); mx = mx.max(*l); sum += l; }
    (mn, mx, sum / seen.len() as f32)
}

/// Bisect the longest brush-local edge until every edge whose
/// midpoint lies in the brush sphere is <= `max_edge` (or the split
/// budget runs out). Returns splits performed.
pub fn dyntopo_refine(mesh: &mut Mesh, center: Vec3, radius: f32,
                      max_edge: f32, max_splits: usize) -> usize {
    if max_edge <= 0.0 || radius <= 0.0 { return 0; }
    let mut splits = 0;
    while splits < max_splits {
        // Find longest edge with midpoint inside the brush.
        let mut best: Option<(u32, u32, f32)> = None;
        for t in &mesh.indices {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let (pa, pb) = (mesh.positions[a as usize], mesh.positions[b as usize]);
                let len = (pa - pb).length();
                if len <= max_edge { continue; }
                if ((pa + pb) * 0.5 - center).length() > radius { continue; }
                if best.map_or(true, |(_, _, l)| len > l) { best = Some((a, b, len)); }
            }
        }
        let Some((a, b, _)) = best else { break };
        // Midpoint vertex (interpolated normal/uv).
        let mid = mesh.positions.len() as u32;
        mesh.positions.push((mesh.positions[a as usize] + mesh.positions[b as usize]) * 0.5);
        let n = (mesh.normals[a as usize] + mesh.normals[b as usize]).normalize();
        mesh.normals.push(if n.length() > 0.5 { n } else { Vec3::Y });
        let (ua, ub) = (mesh.uv(a as usize), mesh.uv(b as usize));
        mesh.uvs.push([(ua[0] + ub[0]) * 0.5, (ua[1] + ub[1]) * 0.5]);
        // Split every triangle sharing edge (a,b), preserving winding.
        let mut out: Vec<[u32; 3]> = Vec::with_capacity(mesh.indices.len() + 2);
        for t in &mesh.indices {
            if t.contains(&a) && t.contains(&b) {
                let c = *t.iter().find(|&&v| v != a && v != b).unwrap();
                // Winding: if (a,b,c) order appears cyclically, keep it.
                let cyclic_ab = (0..3).any(|k| t[k] == a && t[(k + 1) % 3] == b);
                if cyclic_ab {
                    out.push([a, mid, c]); out.push([mid, b, c]);
                } else {
                    out.push([b, mid, c]); out.push([mid, a, c]);
                }
            } else {
                out.push(*t);
            }
        }
        mesh.indices = out;
        splits += 1;
    }
    if splits > 0 { mesh.recompute_smooth_normals(); }
    splits
}

/// Collapse edges shorter than `min_edge` (shortest first), merging
/// to the midpoint and compacting orphan vertices. Returns collapses.
pub fn dyntopo_collapse(mesh: &mut Mesh, min_edge: f32, max_collapses: usize) -> usize {
    if min_edge <= 0.0 { return 0; }
    let mut collapses = 0;
    while collapses < max_collapses {
        let mut best: Option<(u32, u32, f32)> = None;
        for t in &mesh.indices {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let len = (mesh.positions[a as usize] - mesh.positions[b as usize]).length();
                if len < min_edge && best.map_or(true, |(_, _, l)| len < l) {
                    best = Some((a, b, len));
                }
            }
        }
        let Some((a, b, _)) = best else { break };
        mesh.positions[a as usize] =
            (mesh.positions[a as usize] + mesh.positions[b as usize]) * 0.5;
        let n = (mesh.normals[a as usize] + mesh.normals[b as usize]).normalize();
        if n.length() > 0.5 { mesh.normals[a as usize] = n; }
        let (ua, ub) = (mesh.uv(a as usize), mesh.uv(b as usize));
        if (a as usize) < mesh.uvs.len() {
            mesh.uvs[a as usize] = [(ua[0] + ub[0]) * 0.5, (ua[1] + ub[1]) * 0.5];
        }
        mesh.indices.retain_mut(|t| {
            for v in t.iter_mut() { if *v == b { *v = a; } }
            t[0] != t[1] && t[1] != t[2] && t[0] != t[2]
        });
        collapses += 1;
    }
    if collapses > 0 {
        // Compact orphan vertices.
        let mut remap: HashMap<u32, u32> = HashMap::new();
        let (mut pos, mut nor, mut uv) = (Vec::new(), Vec::new(), Vec::new());
        let (old_pos, old_nor, old_uv) =
            (mesh.positions.clone(), mesh.normals.clone(), mesh.uvs.clone());
        for t in mesh.indices.iter_mut() {
            for v in t.iter_mut() {
                let old = *v;
                *v = *remap.entry(old).or_insert_with(|| {
                    pos.push(old_pos[old as usize]);
                    nor.push(old_nor[old as usize]);
                    uv.push(old_uv.get(old as usize).copied().unwrap_or([0.5, 0.5]));
                    pos.len() as u32 - 1
                });
            }
        }
        mesh.positions = pos; mesh.normals = nor; mesh.uvs = uv;
        mesh.recompute_smooth_normals();
    }
    collapses
}

/// One Dyntopo dab: refine long edges, collapse short ones, report.
pub fn dyntopo_dab(mesh: &mut Mesh, center: Vec3, radius: f32,
                   detail_edge: f32) -> DynTopoStats {
    let before = mesh.indices.len();
    let splits = dyntopo_refine(mesh, center, radius, detail_edge, 512);
    let collapses = dyntopo_collapse(mesh, detail_edge * 0.35, 128);
    DynTopoStats {
        splits, collapses, before_tris: before,
        after_tris: mesh.indices.len(),
        max_edge_after: edge_length_stats(mesh).1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn valid(m: &Mesh) -> bool {
        m.indices.iter().all(|t| t.iter().all(|&i| (i as usize) < m.positions.len())
            && t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
            && m.positions.len() == m.normals.len()
            && m.positions.len() == m.uvs.len()
    }
    #[test]
    fn refine_adds_local_detail_no_cracks() {
        let mut m = Mesh::sphere(1.0, 10, 8);
        let before = m.indices.len();
        let splits = dyntopo_refine(&mut m, Vec3::Y, 1.1, 0.30, 400);
        assert!(splits > 5, "splits {splits}");
        assert!(m.indices.len() > before);
        assert!(valid(&m));
        // Every edge with midpoint near the brush top is now short.
        for t in &m.indices { for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let (pa, pb) = (m.positions[a as usize], m.positions[b as usize]);
            if ((pa + pb) * 0.5 - Vec3::Y).length() < 0.6 {
                assert!((pa - pb).length() <= 0.31, "long edge {}", (pa - pb).length());
            }
        }}
    }
    #[test]
    fn collapse_decimates_and_stays_valid() {
        let mut m = Mesh::sphere(1.0, 16, 12);
        let before = m.indices.len();
        let n = dyntopo_collapse(&mut m, 0.45, 24);
        assert!(n > 0);
        assert!(m.indices.len() < before, "{} !< {before}", m.indices.len());
        assert!(valid(&m));
    }
    #[test]
    fn dab_stats_and_noop_guards() {
        let mut m = Mesh::sphere(1.0, 10, 8);
        let s = dyntopo_dab(&mut m, Vec3::Y, 1.2, 0.35);
        assert!(s.after_tris >= s.before_tris && s.splits > 0);
        assert_eq!(dyntopo_refine(&mut m, Vec3::Y, 1.0, 0.0, 10), 0);
        assert_eq!(dyntopo_collapse(&mut m, 0.0, 10), 0);
        let (mn, mx, mean) = edge_length_stats(&m);
        assert!(mn <= mean && mean <= mx && mx > 0.0);
    }
}
