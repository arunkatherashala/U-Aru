//! Gap #2 — sculpted hero geometry detail (measurable).
//!
//! Honest scope: this is procedural muscle/detail displacement
//! over an existing mesh plus a detail metric the reviewer can
//! track. It is NOT a ZBrush/Blender sculpt, does not add
//! topology by itself (subdivide first for density), and does
//! not claim Sai's reference edge density is reached. What it
//! does: break the smooth boxy/pastel read with deterministic
//! form ridges (muscle bellies / creases) along normals, and
//! measure the result so quality work is numbers, not adjectives.

use crate::scene::Mesh;

/// Mean angle (degrees) between adjacent face normals.
/// Smooth sphere = low; sculpted/detail-displaced = higher.
/// This is the geometry-side companion to the reviewer's image
/// edge-density metric (reference art 23.6% vs renders ~7.3%).
pub fn detail_density(mesh: &Mesh) -> f32 {
    use std::collections::HashMap;
    let face_n: Vec<Option<crate::math::Vec3>> = mesh.indices.iter().map(|t| {
        let (a, b, c) = (mesh.positions[t[0] as usize],
                         mesh.positions[t[1] as usize],
                         mesh.positions[t[2] as usize]);
        let n = (b - a).cross(c - a);
        if n.length() > 1e-9 { Some(n.normalize()) } else { None }
    }).collect();
    let mut edge_faces: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (fi, t) in mesh.indices.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edge_faces.entry((a.min(b), a.max(b))).or_default().push(fi);
        }
    }
    let (mut sum, mut count) = (0.0f32, 0usize);
    for faces in edge_faces.values() {
        if faces.len() == 2 {
            if let (Some(n1), Some(n2)) = (face_n[faces[0]], face_n[faces[1]]) {
                sum += n1.dot(n2).clamp(-1.0, 1.0).acos().to_degrees();
                count += 1;
            }
        }
    }
    if count == 0 { 0.0 } else { sum / count as f32 }
}

fn detail_field(p: crate::math::Vec3, scale: f32) -> f32 {
    // Deterministic multi-band form field: broad muscle bellies
    // plus finer creases. Zero-mean-ish so volume is preserved.
    let s = scale.max(0.01);
    let broad = (p.x * 3.1 * s + p.y * 1.7 * s).sin()
        * (p.z * 2.6 * s - p.y * 2.2 * s).sin();
    let crease = ((p.x + p.z) * 7.0 * s).sin().abs().powf(3.0) - 0.45;
    let fine = (p.x * 11.0 * s).sin() * (p.y * 9.0 * s).sin()
        * (p.z * 10.0 * s).sin();
    broad * 0.65 + crease * 0.25 + fine * 0.10
}

/// Displace vertices along their normals by the muscle/detail
/// field. `amount` is in mesh units (try 0.01–0.05 for heroes);
/// `scale` controls ridge frequency. Returns vertices moved.
/// Subdivide the mesh first if it is coarse — displacement on a
/// low-poly mesh only moves the few vertices it has.
pub fn apply_muscle_detail(mesh: &mut Mesh, amount: f32, scale: f32) -> usize {
    if amount == 0.0 || !amount.is_finite() || mesh.positions.is_empty() {
        return 0;
    }
    if mesh.normals.len() != mesh.positions.len() {
        mesh.recompute_smooth_normals();
    }
    let normals = mesh.normals.clone();
    let mut moved = 0;
    for (i, p) in mesh.positions.iter_mut().enumerate() {
        let d = detail_field(*p, scale) * amount;
        if d.abs() > 1e-7 {
            *p = *p + normals[i] * d;
            moved += 1;
        }
    }
    if moved > 0 { mesh.recompute_smooth_normals(); }
    moved
}

/// Convenience hero pipeline: Loop-subdivide `levels`, then
/// muscle-detail displacement. Returns the detailed mesh.
pub fn sculpted_hero_mesh(base: &Mesh, levels: u32, amount: f32, scale: f32) -> Mesh {
    let mut mesh = base.subdivided(levels);
    apply_muscle_detail(&mut mesh, amount, scale);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muscle_detail_raises_detail_density() {
        let base = Mesh::sphere(1.0, 48, 32);
        // Compare at equal topology: subdivision alone lowers
        // mean face angle, detail must raise it back clearly.
        let before = detail_density(&base.subdivided(1));
        let detailed = sculpted_hero_mesh(&base, 1, 0.05, 2.2);
        let after = detail_density(&detailed);
        assert!(after > before * 1.5,
            "detail {before:.2} -> {after:.2} deg should rise clearly");
        assert!(detailed.positions.iter().all(|p|
            p.x.is_finite() && p.y.is_finite() && p.z.is_finite()));
    }

    #[test]
    fn zero_amount_is_noop_and_volume_roughly_kept() {
        let mut m = Mesh::sphere(1.0, 32, 24);
        let orig = m.positions.clone();
        assert_eq!(apply_muscle_detail(&mut m, 0.0, 1.0), 0);
        assert_eq!(m.positions, orig);
        let mut d = Mesh::sphere(1.0, 48, 32);
        apply_muscle_detail(&mut d, 0.03, 1.2);
        let mean_r: f32 = d.positions.iter().map(|p| p.length()).sum::<f32>()
            / d.positions.len() as f32;
        assert!((mean_r - 1.0).abs() < 0.03, "mean radius {mean_r}");
    }
}
