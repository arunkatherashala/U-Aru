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

/// Detail report vs a target mean face angle (degrees).
#[derive(Clone, Debug)]
pub struct DetailReport {
    pub density_deg: f32,
    pub target_deg: f32,
    pub ratio: f32,
    pub vertices: usize,
    pub faces: usize,
}

pub fn detail_report(mesh: &Mesh, target_deg: f32) -> DetailReport {
    let d = detail_density(mesh);
    DetailReport { density_deg: d, target_deg,
        ratio: if target_deg > 0.0 { d / target_deg } else { 0.0 },
        vertices: mesh.positions.len(), faces: mesh.indices.len() }
}

/// Stronger hero detail: two displacement passes at
/// different scales (broad muscle + fine crease) with
/// crease sharpening between passes. Raises detail_density
/// further than a single pass at equal topology without
/// blowing up volume (amounts split 60/40).
pub fn apply_hero_detail_v2(mesh: &mut Mesh, amount: f32, scale: f32) -> usize {
    let mut moved = apply_muscle_detail(mesh, amount * 0.6, scale);
    // Sharpen: pull vertices toward local centroid inverse
    // (unsharp mask on positions) to crisp ridges.
    if amount != 0.0 && amount.is_finite() {
        let orig = mesh.positions.clone();
        let mut neigh: Vec<Vec<usize>> = vec![Vec::new(); orig.len()];
        for t in &mesh.indices {
            for k in 0..3 {
                neigh[t[k] as usize].push(t[(k + 1) % 3] as usize);
                neigh[t[k] as usize].push(t[(k + 2) % 3] as usize);
            }
        }
        for (i, p) in mesh.positions.iter_mut().enumerate() {
            if neigh[i].is_empty() { continue; }
            let mut c = crate::math::Vec3::ZERO;
            for &n in &neigh[i] { c = c + orig[n]; }
            c = c * (1.0 / neigh[i].len() as f32);
            *p = orig[i] + (orig[i] - c) * 0.35;
        }
        mesh.recompute_smooth_normals();
    }
    moved += apply_muscle_detail(mesh, amount * 0.4, scale * 2.7);
    moved
}

pub fn sculpted_hero_mesh_v2(base: &Mesh, levels: u32, amount: f32, scale: f32) -> Mesh {
    let mut mesh = base.subdivided(levels);
    apply_hero_detail_v2(&mut mesh, amount, scale);
    mesh
}

#[cfg(test)]
mod v2_tests {
    use super::*;
    #[test]
    fn v2_detail_beats_v1_and_report_tracks() {
        let base = Mesh::sphere(1.0, 48, 32);
        let v1 = sculpted_hero_mesh(&base, 1, 0.05, 2.2);
        let v2 = sculpted_hero_mesh_v2(&base, 1, 0.05, 2.2);
        let (d1, d2) = (detail_density(&v1), detail_density(&v2));
        assert!(d2 > d1, "v2 {d2:.2} should beat v1 {d1:.2} deg");
        let rep = detail_report(&v2, 12.0);
        assert_eq!(rep.vertices, v2.positions.len());
        assert!((rep.ratio - rep.density_deg / 12.0).abs() < 1e-5);
        let mean_r: f32 = v2.positions.iter().map(|p| p.length()).sum::<f32>()
            / v2.positions.len() as f32;
        assert!((mean_r - 1.0).abs() < 0.05, "mean radius {mean_r}");
        assert!(v2.positions.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite()));
    }
}

// ---- Detail v3 + normal detail ----
// Why: v1/v2 used axis-aligned sine products, which read as
// uniform ripples (orange-peel), not muscle form. v3 uses
// domain-warped value-noise FBM so ridges bend organically,
// masked down on downward-facing/crease areas. Normal detail
// gives the same read at zero topology cost (Blender bump-map
// equivalent) for per-frame hero meshes where subdividing
// every frame is too slow.

fn hash3(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6b343)
        ^ (y as u32).wrapping_mul(0xd8163841)
        ^ (z as u32).wrapping_mul(0xcb1ab31f);
    h ^= h >> 13; h = h.wrapping_mul(0x165667b1); h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

fn value_noise(p: crate::math::Vec3) -> f32 {
    let (x0, y0, z0) = (p.x.floor() as i32, p.y.floor() as i32,
                        p.z.floor() as i32);
    let (fx, fy, fz) = (p.x - x0 as f32, p.y - y0 as f32, p.z - z0 as f32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sy, sz) = (s(fx), s(fy), s(fz));
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let c = |dx: i32, dy: i32, dz: i32| hash3(x0 + dx, y0 + dy, z0 + dz);
    lerp(
        lerp(lerp(c(0,0,0), c(1,0,0), sx), lerp(c(0,1,0), c(1,1,0), sx), sy),
        lerp(lerp(c(0,0,1), c(1,0,1), sx), lerp(c(0,1,1), c(1,1,1), sx), sy),
        sz)
}

fn fbm(p: crate::math::Vec3) -> f32 {
    // Domain warp: sample noise at a noise-offset position so
    // ridges curve instead of following the axes.
    let warp = crate::math::Vec3::new(
        value_noise(p * 0.9 + crate::math::Vec3::new(5.2, 1.3, 2.8)),
        value_noise(p * 0.9 + crate::math::Vec3::new(1.7, 9.2, 3.1)),
        value_noise(p * 0.9 + crate::math::Vec3::new(8.3, 2.8, 7.4)));
    let q = p + (warp - crate::math::Vec3::new(0.5, 0.5, 0.5)) * 1.6;
    let mut sum = 0.0f32;
    let (mut amp, mut freq) = (0.55f32, 1.0f32);
    for _ in 0..4 {
        // Ridged: 1-|2n-1| gives crease-like crests.
        sum += amp * (1.0 - (2.0 * value_noise(q * freq) - 1.0).abs());
        amp *= 0.5; freq *= 2.13;
    }
    sum - 0.62 // roughly zero-mean
}

/// v3 displacement: warped-FBM ridges, masked by normal so
/// undersides/creases stay calmer than muscle bellies.
pub fn apply_hero_detail_v3(mesh: &mut Mesh, amount: f32, scale: f32) -> usize {
    if amount == 0.0 || !amount.is_finite() || mesh.positions.is_empty() {
        return 0;
    }
    if mesh.normals.len() != mesh.positions.len() {
        mesh.recompute_smooth_normals();
    }
    let normals = mesh.normals.clone();
    let s = scale.max(0.01);
    let mut moved = 0;
    for (i, p) in mesh.positions.iter_mut().enumerate() {
        let mask = 0.45 + 0.55 * (normals[i].y * 0.5 + 0.5);
        let d = fbm(*p * (5.0 * s)) * amount * 1.6 * mask;
        if d.abs() > 1e-7 { *p = *p + normals[i] * d; moved += 1; }
    }
    if moved > 0 { mesh.recompute_smooth_normals(); }
    moved
}

pub fn sculpted_hero_mesh_v3(base: &Mesh, levels: u32, amount: f32,
                             scale: f32) -> Mesh {
    let mut mesh = base.subdivided(levels);
    apply_hero_detail_v3(&mut mesh, amount, scale);
    mesh
}

/// Bump-equivalent: perturb vertex normals by the detail-field
/// gradient. Positions/topology unchanged, so it is cheap
/// enough per frame; shading reads the detail. Returns count.
pub fn apply_normal_detail(mesh: &mut Mesh, strength: f32, scale: f32) -> usize {
    if strength == 0.0 || !strength.is_finite() || mesh.positions.is_empty() {
        return 0;
    }
    if mesh.normals.len() != mesh.positions.len() {
        mesh.recompute_smooth_normals();
    }
    let s = scale.max(0.01) * 5.0;
    let eps = 0.02f32;
    let mut changed = 0;
    for i in 0..mesh.positions.len() {
        let p = mesh.positions[i] * s;
        let grad = crate::math::Vec3::new(
            fbm(p + crate::math::Vec3::new(eps, 0.0, 0.0))
                - fbm(p - crate::math::Vec3::new(eps, 0.0, 0.0)),
            fbm(p + crate::math::Vec3::new(0.0, eps, 0.0))
                - fbm(p - crate::math::Vec3::new(0.0, eps, 0.0)),
            fbm(p + crate::math::Vec3::new(0.0, 0.0, eps))
                - fbm(p - crate::math::Vec3::new(0.0, 0.0, eps)));
        let n = mesh.normals[i];
        // Tangent component only: bump must not flip the normal.
        let tangent = grad - n * grad.dot(n);
        let perturbed = (n - tangent * strength * 12.5).normalize();
        if perturbed.length() > 0.5 {
            mesh.normals[i] = perturbed;
            changed += 1;
        }
    }
    changed
}

/// Mean angle between vertex normals and face normals (deg):
/// normal-detail raises this without touching geometry.
pub fn normal_detail_density(mesh: &Mesh) -> f32 {
    if mesh.normals.len() != mesh.positions.len() || mesh.indices.is_empty() {
        return 0.0;
    }
    let (mut sum, mut count) = (0.0f32, 0usize);
    for t in &mesh.indices {
        let (a, b, c) = (mesh.positions[t[0] as usize],
                         mesh.positions[t[1] as usize],
                         mesh.positions[t[2] as usize]);
        let fn_ = (b - a).cross(c - a);
        if fn_.length() < 1e-9 { continue; }
        let fn_ = fn_.normalize();
        for &vi in t {
            sum += mesh.normals[vi as usize].dot(fn_)
                .clamp(-1.0, 1.0).acos().to_degrees();
            count += 1;
        }
    }
    if count == 0 { 0.0 } else { sum / count as f32 }
}

#[cfg(test)]
mod v3_tests {
    use super::*;
    #[test]
    fn v3_beats_v2_density_and_keeps_volume() {
        let base = Mesh::sphere(1.0, 48, 32);
        let v2 = sculpted_hero_mesh_v2(&base, 1, 0.05, 2.2);
        let v3 = sculpted_hero_mesh_v3(&base, 1, 0.05, 2.2);
        let (d2, d3) = (detail_density(&v2), detail_density(&v3));
        assert!(d3 > d2, "v3 {d3:.2} should beat v2 {d2:.2} deg");
        let mean_r: f32 = v3.positions.iter().map(|p| p.length())
            .sum::<f32>() / v3.positions.len() as f32;
        assert!((mean_r - 1.0).abs() < 0.05, "mean radius {mean_r}");
        assert!(v3.positions.iter().all(|p|
            p.x.is_finite() && p.y.is_finite() && p.z.is_finite()));
    }
    #[test]
    fn normal_detail_changes_shading_not_geometry() {
        let mut m = Mesh::sphere(1.0, 48, 32);
        m.recompute_smooth_normals();
        let pos_before = m.positions.clone();
        let before = normal_detail_density(&m);
        let changed = apply_normal_detail(&mut m, 0.8, 2.2);
        assert!(changed > 0);
        assert_eq!(m.positions, pos_before, "geometry untouched");
        let after = normal_detail_density(&m);
        assert!(after > before + 1.0,
            "normal detail {before:.2} -> {after:.2} deg");
        assert!(m.normals.iter().all(|n|
            (n.length() - 1.0).abs() < 0.01));
        assert_eq!(apply_normal_detail(&mut m, 0.0, 2.2), 0);
    }
}
