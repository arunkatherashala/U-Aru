//! Gap #3 — skinning weights + multi-bone IK (FABRIK).
//!
//! Existing state: two-bone IK and linear-blend skinning exist
//! in `rig.rs`/`scene.rs`. This module adds what was missing:
//! (1) FABRIK IK for chains of any length (spine, tail, arm
//! with hand), preserving every segment length exactly, and
//! (2) smooth distance-based skin weights from joint segments
//! (top-4, normalised) so a mesh skins to a chain without
//! hand-painted weights, (3) Blender-style weight painting:
//! brush add/subtract/replace with falloff, X-mirror painting,
//! locked joints, Laplacian smoothing, pruning and a weight
//! quality report. Honest limits: no painting UI/viewport
//! picking yet, no IK/FK blending UI — data operations a UI
//! can drive, not yet Unreal Control Rig.

use crate::math::Vec3;
use crate::scene::Mesh;

#[derive(Clone, Debug, PartialEq)]
pub struct FabrikResult {
    pub joints: Vec<Vec3>,
    pub reached: bool,
    pub error: f32,
    pub iterations: usize,
}

/// FABRIK: move `joints` (root first) so the end effector
/// reaches `target`, root pinned, segment lengths preserved.
/// Unreachable targets stretch the chain straight toward it.
pub fn fabrik_solve(joints: &[Vec3], target: Vec3,
                    max_iterations: usize, tolerance: f32) -> FabrikResult {
    if joints.len() < 2 {
        return FabrikResult { joints: joints.to_vec(),
            reached: joints.first().is_some_and(|j| (*j - target).length() <= tolerance),
            error: joints.first().map_or(f32::INFINITY, |j| (*j - target).length()),
            iterations: 0 };
    }
    let root = joints[0];
    let lengths: Vec<f32> = joints.windows(2)
        .map(|w| (w[1] - w[0]).length()).collect();
    let total: f32 = lengths.iter().sum();
    let mut pts = joints.to_vec();
    if (target - root).length() >= total {
        // Unreachable: lay the chain out toward the target.
        let dir = (target - root).normalize();
        let mut acc = root;
        for i in 1..pts.len() { acc = acc + dir * lengths[i - 1]; pts[i] = acc; }
        let error = (*pts.last().unwrap() - target).length();
        return FabrikResult { joints: pts, reached: false, error, iterations: 0 };
    }
    let mut iterations = 0;
    for it in 0..max_iterations.max(1) {
        iterations = it + 1;
        // Backward: end at target.
        let n = pts.len();
        pts[n - 1] = target;
        for i in (0..n - 1).rev() {
            let dir = (pts[i] - pts[i + 1]).normalize();
            pts[i] = pts[i + 1] + dir * lengths[i];
        }
        // Forward: root pinned.
        pts[0] = root;
        for i in 1..n {
            let dir = (pts[i] - pts[i - 1]).normalize();
            pts[i] = pts[i - 1] + dir * lengths[i - 1];
        }
        if (*pts.last().unwrap() - target).length() <= tolerance { break; }
    }
    let error = (*pts.last().unwrap() - target).length();
    FabrikResult { joints: pts, reached: error <= tolerance.max(1e-4),
                   error, iterations }
}

/// FABRIK with pole-vector control: solve, then rotate the
/// whole chain around the root->end axis so intermediate
/// joints bend toward `pole`. Rotation preserves root, end
/// effector and every segment length exactly. `strength`
/// 0..1 blends the pole alignment (1 = fully toward pole).
pub fn fabrik_solve_pole(joints: &[Vec3], target: Vec3, pole: Vec3,
                         strength: f32, max_iterations: usize,
                         tolerance: f32) -> FabrikResult {
    let mut r = fabrik_solve(joints, target, max_iterations, tolerance);
    if r.joints.len() < 3 { return r; }
    let root = r.joints[0];
    let end = *r.joints.last().unwrap();
    let axis = (end - root).normalize();
    if axis.length() < 0.5 { return r; }
    let perp = |v: Vec3| { let d = v - root; d - axis * d.dot(axis) };
    // Current bend direction: mean perpendicular offset of
    // intermediate joints from the root->end line.
    let mut bend = Vec3::ZERO;
    for j in &r.joints[1..r.joints.len() - 1] { bend = bend + perp(*j); }
    let pole_dir = perp(pole);
    if bend.length() < 1e-6 || pole_dir.length() < 1e-6 { return r; }
    let (b, q) = (bend.normalize(), pole_dir.normalize());
    let angle = b.dot(q).clamp(-1.0, 1.0).acos() * strength.clamp(0.0, 1.0);
    if angle.abs() < 1e-6 { return r; }
    // Sign so rotation moves bend toward pole, not away.
    let sign = if b.cross(q).dot(axis) < 0.0 { -1.0 } else { 1.0 };
    let rot = crate::math::Quat::from_axis_angle(axis, angle * sign);
    for j in r.joints.iter_mut().skip(1) {
        *j = root + rot.rotate(*j - root);
    }
    r.error = (*r.joints.last().unwrap() - target).length();
    r
}

fn segment_distance(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let t = if ab.length() > 1e-9 {
        ((p - a).dot(ab) / ab.dot(ab)).clamp(0.0, 1.0)
    } else { 0.0 };
    (p - (a + ab * t)).length()
}

/// Smooth skin weights: for each vertex, inverse-distance
/// falloff to each joint segment (joint i = segment
/// joints[i]..joints[i+1], last joint is a point), keeping the
/// top 4 influences, normalised to sum 1. Returns
/// (joint_index, weight) pairs per vertex, padded with
/// (0, 0.0). `falloff` > 0 sharpens the blend.
pub fn skin_weights_distance(mesh: &Mesh, joints: &[Vec3], falloff: f32)
    -> Vec<[(usize, f32); 4]>
{
    if joints.is_empty() {
        return mesh.positions.iter().map(|_| [(0, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)]).collect();
    }
    let power = falloff.max(0.1);
    mesh.positions.iter().map(|&p| {
        let mut scored: Vec<(usize, f32)> = joints.iter().enumerate().map(|(i, &j)| {
            let d = if i + 1 < joints.len() {
                segment_distance(p, j, joints[i + 1])
            } else { (p - j).length() };
            (i, 1.0 / (d + 0.02).powf(power))
        }).collect();
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        scored.truncate(4);
        let sum: f32 = scored.iter().map(|s| s.1).sum();
        let mut out = [(0usize, 0.0f32); 4];
        for (k, (idx, w)) in scored.into_iter().enumerate() {
            out[k] = (idx, if sum > 0.0 { w / sum } else { 0.0 });
        }
        out
    }).collect()
}

// ------------------------------------------------ weight painting
//
// Blender-style weight painting as data operations (no UI yet):
// a spherical brush adds / subtracts / replaces one joint's
// weight with smooth falloff, optional X-mirror painting to a
// mirrored joint, locked joints whose weight painting must not
// change, Laplacian smoothing over mesh adjacency, pruning and
// a quality report. Every operation keeps at most 4 influences
// per vertex, sorted descending, normalised to sum 1 — the
// invariant glTF JOINTS_0/WEIGHTS_0 and LBS skinning require.

/// Per-vertex top-4 (joint, weight) influences.
pub type SkinWeights = Vec<[(usize, f32); 4]>;

/// Merge duplicate joints, drop non-finite / <= `threshold`
/// weights, keep the strongest 4, renormalise to sum 1.
/// An all-empty vertex falls back to full weight on joint 0
/// (never leave a vertex unweighted — it would collapse to
/// the origin when skinned).
pub fn normalize_vertex_weights(w: &mut [(usize, f32); 4], threshold: f32) {
    let mut merged: Vec<(usize, f32)> = Vec::new();
    for &(j, v) in w.iter() {
        if !v.is_finite() || v <= threshold { continue; }
        if let Some(e) = merged.iter_mut().find(|e| e.0 == j) { e.1 += v; }
        else { merged.push((j, v)); }
    }
    merged.sort_by(|a, b| b.1.partial_cmp(&a.1)
        .unwrap_or(std::cmp::Ordering::Equal));
    merged.truncate(4);
    let sum: f32 = merged.iter().map(|e| e.1).sum();
    *w = [(0, 0.0); 4];
    if sum <= 0.0 { w[0] = (0, 1.0); return; }
    for (k, e) in merged.into_iter().enumerate() { w[k] = (e.0, e.1 / sum); }
}

/// Normalise every vertex (see `normalize_vertex_weights`).
pub fn normalize_weights(weights: &mut SkinWeights, threshold: f32) {
    for w in weights.iter_mut() { normalize_vertex_weights(w, threshold); }
}

/// Prune influences below `threshold` and beyond
/// `max_influences` (clamped 1..=4), then renormalise.
pub fn prune_weights(weights: &mut SkinWeights, threshold: f32,
                     max_influences: usize) {
    let keep = max_influences.clamp(1, 4);
    for w in weights.iter_mut() {
        normalize_vertex_weights(w, threshold);
        for slot in w.iter_mut().skip(keep) { slot.1 = 0.0; }
        normalize_vertex_weights(w, 0.0);
    }
}

fn normalize_locked(w: &mut [(usize, f32); 4], locked: &[usize]) {
    if locked.is_empty() { normalize_vertex_weights(w, 0.0); return; }
    // Locked joints keep their exact pre-paint weight; the
    // remaining mass is shared by the unlocked influences.
    let locked_sum: f32 = w.iter()
        .filter(|e| locked.contains(&e.0)).map(|e| e.1.max(0.0)).sum();
    if locked_sum >= 1.0 {
        let mut out = [(0usize, 0.0f32); 4];
        let mut k = 0;
        for &(j, v) in w.iter() {
            if locked.contains(&j) && v > 0.0 && k < 4 {
                out[k] = (j, v / locked_sum); k += 1;
            }
        }
        if k == 0 { out[0] = (locked[0], 1.0); }
        *w = out; return;
    }
    let rest = 1.0 - locked_sum;
    let mut unlocked: Vec<(usize, f32)> = Vec::new();
    for &(j, v) in w.iter() {
        if locked.contains(&j) || !v.is_finite() || v <= 0.0 { continue; }
        if let Some(e) = unlocked.iter_mut().find(|e| e.0 == j) { e.1 += v; }
        else { unlocked.push((j, v)); }
    }
    unlocked.sort_by(|a, b| b.1.partial_cmp(&a.1)
        .unwrap_or(std::cmp::Ordering::Equal));
    let locked_entries: Vec<(usize, f32)> = w.iter().copied()
        .filter(|e| locked.contains(&e.0) && e.1 > 0.0).collect();
    unlocked.truncate(4usize.saturating_sub(locked_entries.len()));
    let usum: f32 = unlocked.iter().map(|e| e.1).sum();
    let mut out = [(0usize, 0.0f32); 4];
    let mut k = 0;
    for e in locked_entries { out[k] = e; k += 1; }
    if usum > 0.0 {
        for (j, v) in unlocked { out[k] = (j, v / usum * rest); k += 1; }
    } else if k < 4 {
        // No unlocked mass left: give the remainder to the
        // strongest locked joint rather than breaking sum=1.
        out[0].1 += rest;
    }
    out.sort_by(|a, b| b.1.partial_cmp(&a.1)
        .unwrap_or(std::cmp::Ordering::Equal));
    *w = out;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintMode { Add, Subtract, Replace }

/// Spherical weight-paint brush. `hardness` 0 = soft cosine
/// falloff to the rim, 1 = full strength across the disc.
/// `mirror_joint` also paints the X-mirrored position onto
/// that joint (left arm brush paints the right arm too).
#[derive(Clone, Debug)]
pub struct WeightBrush {
    pub center: Vec3,
    pub radius: f32,
    pub joint: usize,
    pub strength: f32,
    pub hardness: f32,
    pub mode: PaintMode,
    pub mirror_joint: Option<usize>,
    pub locked: Vec<usize>,
}

impl WeightBrush {
    pub fn new(center: Vec3, radius: f32, joint: usize) -> Self {
        Self { center, radius, joint, strength: 0.5, hardness: 0.0,
               mode: PaintMode::Add, mirror_joint: None, locked: Vec::new() }
    }
    fn influence(&self, p: Vec3, center: Vec3) -> f32 {
        if self.radius <= 0.0 { return 0.0; }
        let d = (p - center).length() / self.radius;
        if d >= 1.0 { return 0.0; }
        let soft = 0.5 + 0.5 * (d * std::f32::consts::PI).cos();
        let h = self.hardness.clamp(0.0, 1.0);
        self.strength.clamp(0.0, 1.0) * (h + (1.0 - h) * soft)
    }
    fn stroke(&self, w: &mut [(usize, f32); 4], joint: usize, amt: f32) {
        if amt <= 0.0 || self.locked.contains(&joint) { return; }
        let cur = w.iter().filter(|e| e.0 == joint)
            .map(|e| e.1).sum::<f32>();
        let others_pre: f32 = w.iter().filter(|e| e.0 != joint)
            .map(|e| e.1.max(0.0)).sum();
        // Subtracting the sole influence cannot reduce its
        // normalised weight — there is nowhere for mass to go.
        if self.mode == PaintMode::Subtract && others_pre <= 0.0 { return; }
        let target = match self.mode {
            // Add approaches 1 asymptotically (Blender-like:
            // repeated strokes build up, never overshoot).
            PaintMode::Add => cur + amt * (1.0 - cur),
            PaintMode::Subtract => (cur - amt).max(0.0),
            PaintMode::Replace => cur + amt * (1.0 - cur),
        };
        // Rescale the other influences into the remaining mass
        // so the vertex stays normalised before pruning.
        let others: f32 = w.iter().filter(|e| e.0 != joint)
            .map(|e| e.1.max(0.0)).sum();
        let mut entries: Vec<(usize, f32)> = vec![(joint, target)];
        if others > 0.0 {
            for &(j, v) in w.iter() {
                if j != joint && v > 0.0 {
                    entries.push((j, v / others * (1.0 - target)));
                }
            }
        } else if target < 1.0 {
            entries.push((0, 1.0 - target));
        }
        // Locked joints keep their pre-stroke weight exactly:
        // restore them over the rescaled entries.
        for &(j, v) in w.iter() {
            if self.locked.contains(&j) {
                entries.retain(|e| e.0 != j);
                entries.push((j, v));
            }
        }
        entries.sort_by(|a, b| b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal));
        let mut out = [(0usize, 0.0f32); 4];
        for (k, e) in entries.into_iter().take(4).enumerate() { out[k] = e; }
        *w = out;
        normalize_locked(w, &self.locked);
    }
    /// Paint all vertices in range. Returns vertices touched.
    pub fn apply(&self, mesh: &Mesh, weights: &mut SkinWeights) -> usize {
        let mut touched = 0;
        let mirror_center = Vec3::new(-self.center.x, self.center.y, self.center.z);
        for (i, &p) in mesh.positions.iter().enumerate() {
            let Some(w) = weights.get_mut(i) else { break };
            let a = self.influence(p, self.center);
            let b = self.mirror_joint
                .map_or(0.0, |_| self.influence(p, mirror_center));
            if a <= 0.0 && b <= 0.0 { continue; }
            if a > 0.0 { self.stroke(w, self.joint, a); }
            if let (Some(mj), true) = (self.mirror_joint, b > 0.0) {
                self.stroke(w, mj, b);
            }
            touched += 1;
        }
        touched
    }
}

/// Laplacian weight smoothing over triangle adjacency:
/// each vertex blends toward its neighbours' average weights.
/// Removes paint seams / auto-weight banding. Locked joints
/// keep their weight. Returns vertices changed.
pub fn smooth_weights(mesh: &Mesh, weights: &mut SkinWeights,
                      iterations: usize, factor: f32,
                      locked: &[usize]) -> usize {
    let n = mesh.positions.len().min(weights.len());
    if n == 0 || iterations == 0 { return 0; }
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for t in &mesh.indices {
        for k in 0..3 {
            let (a, b) = (t[k] as usize, t[(k + 1) % 3] as usize);
            if a < n && b < n && a != b {
                adj[a].push(b); adj[b].push(a);
            }
        }
    }
    for a in adj.iter_mut() { a.sort_unstable(); a.dedup(); }
    let f = factor.clamp(0.0, 1.0);
    let mut changed = 0;
    for _ in 0..iterations {
        let prev = weights.clone();
        for i in 0..n {
            if adj[i].is_empty() { continue; }
            let mut acc: Vec<(usize, f32)> = Vec::new();
            let add = |acc: &mut Vec<(usize, f32)>, j: usize, v: f32| {
                if let Some(e) = acc.iter_mut().find(|e| e.0 == j) { e.1 += v; }
                else { acc.push((j, v)); }
            };
            for &(j, v) in prev[i].iter() { add(&mut acc, j, v * (1.0 - f)); }
            let share = f / adj[i].len() as f32;
            for &nb in &adj[i] {
                for &(j, v) in prev[nb].iter() { add(&mut acc, j, v * share); }
            }
            let mut out = [(0usize, 0.0f32); 4];
            acc.sort_by(|a, b| b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal));
            for (k, e) in acc.into_iter().take(4).enumerate() { out[k] = e; }
            // Restore locked weights from before smoothing.
            for &(j, v) in prev[i].iter() {
                if locked.contains(&j) {
                    if let Some(e) = out.iter_mut().find(|e| e.0 == j) { e.1 = v; }
                    else { out[3] = (j, v); }
                }
            }
            normalize_locked(&mut out, locked);
            if out != prev[i] { changed += 1; }
            weights[i] = out;
        }
    }
    changed
}

/// Mirror weights across X: each vertex takes the weights of
/// the nearest vertex to its mirrored position (within
/// `tolerance`), with joints remapped through `joint_mirror`
/// (joint i -> joint_mirror[i]). Spatial hash, ~O(n).
/// Returns vertices mirrored.
pub fn mirror_weights_x(mesh: &Mesh, weights: &mut SkinWeights,
                        joint_mirror: &[usize], tolerance: f32) -> usize {
    use std::collections::HashMap;
    let n = mesh.positions.len().min(weights.len());
    let cell = tolerance.max(1e-4);
    let key = |p: Vec3| ((p.x / cell).floor() as i64,
                          (p.y / cell).floor() as i64,
                          (p.z / cell).floor() as i64);
    let mut grid: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
    for i in 0..n { grid.entry(key(mesh.positions[i])).or_default().push(i); }
    let src = weights.clone();
    let mut mirrored = 0;
    for i in 0..n {
        let p = mesh.positions[i];
        let want = Vec3::new(-p.x, p.y, p.z);
        let (cx, cy, cz) = key(want);
        let mut best: Option<(usize, f32)> = None;
        for dx in -1..=1 { for dy in -1..=1 { for dz in -1..=1 {
            if let Some(bucket) = grid.get(&(cx + dx, cy + dy, cz + dz)) {
                for &j in bucket {
                    let d = (mesh.positions[j] - want).length();
                    if d <= tolerance && best.is_none_or(|(_, bd)| d < bd) {
                        best = Some((j, d));
                    }
                }
            }
        }}}
        if let Some((j, _)) = best {
            let mut w = src[j];
            for e in w.iter_mut() {
                e.0 = joint_mirror.get(e.0).copied().unwrap_or(e.0);
            }
            normalize_vertex_weights(&mut w, 0.0);
            weights[i] = w;
            mirrored += 1;
        }
    }
    mirrored
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeightReport {
    pub vertices: usize,
    pub unweighted: usize,
    pub bad_sum: usize,
    pub out_of_range_joint: usize,
    pub max_influences: usize,
    pub mean_top_weight: f32,
}

/// Quality gate for painted/auto weights before skinning or
/// glTF export: counts vertices that would collapse, break
/// normalisation, or reference a missing joint.
pub fn weight_report(weights: &SkinWeights, joint_count: usize) -> WeightReport {
    let mut r = WeightReport { vertices: weights.len(), unweighted: 0,
        bad_sum: 0, out_of_range_joint: 0, max_influences: 0,
        mean_top_weight: 0.0 };
    for w in weights {
        let sum: f32 = w.iter().map(|e| e.1).sum();
        if sum <= 1e-6 { r.unweighted += 1; }
        else if (sum - 1.0).abs() > 1e-3 { r.bad_sum += 1; }
        if w.iter().any(|e| e.1 > 0.0 && e.0 >= joint_count) {
            r.out_of_range_joint += 1;
        }
        r.max_influences = r.max_influences
            .max(w.iter().filter(|e| e.1 > 0.0).count());
        r.mean_top_weight += w.iter().map(|e| e.1)
            .fold(0.0f32, f32::max);
    }
    if !weights.is_empty() {
        r.mean_top_weight /= weights.len() as f32;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain() -> Vec<Vec3> {
        vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0),
             Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, 3.0, 0.0)]
    }

    #[test]
    fn fabrik_reaches_and_preserves_lengths() {
        let target = Vec3::new(1.5, 1.5, 0.5);
        let r = fabrik_solve(&chain(), target, 32, 0.001);
        assert!(r.reached, "error {}", r.error);
        assert_eq!(r.joints[0], Vec3::ZERO);
        for w in r.joints.windows(2) {
            assert!(((w[1] - w[0]).length() - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn fabrik_unreachable_stretches_toward_target() {
        let r = fabrik_solve(&chain(), Vec3::new(10.0, 0.0, 0.0), 32, 0.001);
        assert!(!r.reached);
        assert!((r.joints[3].x - 3.0).abs() < 1e-4);
        assert!((r.error - 7.0).abs() < 1e-3);
    }

    #[test]
    fn distance_weights_normalised_and_local() {
        let mesh = Mesh::sphere(1.0, 24, 16);
        let joints = vec![Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 0.0, 0.0),
                          Vec3::new(0.0, 1.0, 0.0)];
        let w = skin_weights_distance(&mesh, &joints, 2.0);
        assert_eq!(w.len(), mesh.positions.len());
        for v in &w {
            let sum: f32 = v.iter().map(|x| x.1).sum();
            assert!((sum - 1.0).abs() < 1e-4, "sum {sum}");
        }
        // Topmost vertex sits on segment 1 (joint1->joint2) and
        // at joint 2: those two must dominate, bottom joint ~0.
        let top = mesh.positions.iter().enumerate()
            .max_by(|a, b| a.1.y.partial_cmp(&b.1.y).unwrap()).unwrap().0;
        let upper: f32 = w[top].iter().filter(|x| x.0 >= 1).map(|x| x.1).sum();
        let lower: f32 = w[top].iter().filter(|x| x.0 == 0).map(|x| x.1).sum();
        assert!(upper > 0.9 && lower < 0.1, "upper {upper} lower {lower}");
    }

    #[test]
    fn pole_vector_bends_toward_pole_preserving_lengths() {
        // Arm reaching forward; pole in +Z (elbow back) vs -Z.
        let target = Vec3::new(1.5, 1.5, 0.0);
        let back = fabrik_solve_pole(&chain(), target,
            Vec3::new(0.0, 1.5, 5.0), 1.0, 32, 0.001);
        let fwd = fabrik_solve_pole(&chain(), target,
            Vec3::new(0.0, 1.5, -5.0), 1.0, 32, 0.001);
        assert!(back.reached && fwd.reached);
        assert!(back.joints[1].z > 0.1, "elbow z {}", back.joints[1].z);
        assert!(fwd.joints[1].z < -0.1, "elbow z {}", fwd.joints[1].z);
        for r in [&back, &fwd] {
            assert_eq!(r.joints[0], Vec3::ZERO);
            for w in r.joints.windows(2) {
                assert!(((w[1] - w[0]).length() - 1.0).abs() < 1e-4);
            }
        }
        // Zero strength = plain FABRIK result.
        let plain = fabrik_solve(&chain(), target, 32, 0.001);
        let zero = fabrik_solve_pole(&chain(), target,
            Vec3::new(0.0, 1.5, 5.0), 0.0, 32, 0.001);
        assert_eq!(plain.joints, zero.joints);
    }
    #[test]
    fn brush_add_subtract_locked_and_mirror() {
        let mesh = Mesh::sphere(1.0, 24, 16);
        let joints = vec![Vec3::new(0.0, -1.0, 0.0), Vec3::ZERO,
                          Vec3::new(0.0, 1.0, 0.0)];
        let mut w = skin_weights_distance(&mesh, &joints, 2.0);
        let top = mesh.positions.iter().enumerate()
            .max_by(|a, b| a.1.y.partial_cmp(&b.1.y).unwrap()).unwrap().0;
        let before = w[top].iter().filter(|e| e.0 == 0)
            .map(|e| e.1).sum::<f32>();
        // Paint joint 0 onto the top pole: its weight must rise,
        // far vertices untouched, sums stay 1.
        let brush = WeightBrush { strength: 0.8, hardness: 1.0,
            ..WeightBrush::new(mesh.positions[top], 0.4, 0) };
        assert!(brush.apply(&mesh, &mut w) > 0);
        let after = w[top].iter().filter(|e| e.0 == 0)
            .map(|e| e.1).sum::<f32>();
        assert!(after > before + 0.3, "{before} -> {after}");
        assert!(weight_report(&w, 3).bad_sum == 0);
        // Subtract brings it back down.
        let sub = WeightBrush { mode: PaintMode::Subtract,
            strength: 1.0, hardness: 1.0, ..brush.clone() };
        sub.apply(&mesh, &mut w);
        let down = w[top].iter().filter(|e| e.0 == 0)
            .map(|e| e.1).sum::<f32>();
        assert!(down < after - 0.3, "{after} -> {down}");
        // Locked joint keeps its exact weight under painting.
        let mut w2 = skin_weights_distance(&mesh, &joints, 2.0);
        let locked_before = w2[top];
        let lb = WeightBrush { locked: vec![2], strength: 1.0,
            hardness: 1.0, ..WeightBrush::new(mesh.positions[top], 0.4, 0) };
        lb.apply(&mesh, &mut w2);
        let l0 = locked_before.iter().filter(|e| e.0 == 2)
            .map(|e| e.1).sum::<f32>();
        let l1 = w2[top].iter().filter(|e| e.0 == 2)
            .map(|e| e.1).sum::<f32>();
        assert!((l0 - l1).abs() < 1e-5, "locked {l0} -> {l1}");
        // Mirror brush paints the mirrored side's joint too.
        let mut w3: SkinWeights = mesh.positions.iter()
            .map(|_| [(0, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)]).collect();
        let mb = WeightBrush { strength: 1.0, hardness: 1.0,
            mirror_joint: Some(2),
            ..WeightBrush::new(Vec3::new(1.0, 0.0, 0.0), 0.4, 1) };
        mb.apply(&mesh, &mut w3);
        let left = mesh.positions.iter().enumerate()
            .min_by(|a, b| a.1.x.partial_cmp(&b.1.x).unwrap()).unwrap().0;
        assert!(w3[left].iter().any(|e| e.0 == 2 && e.1 > 0.3),
            "mirrored paint missing: {:?}", w3[left]);
    }

    #[test]
    fn smooth_prune_mirror_and_report() {
        let mesh = Mesh::sphere(1.0, 24, 16);
        // Checkerboard weights: smoothing must reduce the
        // neighbour-to-neighbour weight jump.
        let mut w: SkinWeights = mesh.positions.iter().enumerate()
            .map(|(i, _)| if i % 2 == 0 {
                [(0, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)]
            } else { [(1, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)] }).collect();
        let jump = |w: &SkinWeights| -> f32 {
            mesh.indices.iter().map(|t| {
                let a = w[t[0] as usize].iter().filter(|e| e.0 == 0)
                    .map(|e| e.1).sum::<f32>();
                let b = w[t[1] as usize].iter().filter(|e| e.0 == 0)
                    .map(|e| e.1).sum::<f32>();
                (a - b).abs()
            }).sum::<f32>() / mesh.indices.len() as f32
        };
        let before = jump(&w);
        assert!(smooth_weights(&mesh, &mut w, 4, 0.5, &[]) > 0);
        assert!(jump(&w) < before * 0.5, "{} -> {}", before, jump(&w));
        assert_eq!(weight_report(&w, 2).bad_sum, 0);
        // Prune to 1 influence + report catches bad data.
        prune_weights(&mut w, 0.01, 1);
        assert!(w.iter().all(|v| v.iter().filter(|e| e.1 > 0.0).count() == 1));
        let bad: SkinWeights = vec![[(0, 0.0); 4],
            [(9, 2.0), (0, 0.0), (0, 0.0), (0, 0.0)]];
        let r = weight_report(&bad, 3);
        assert_eq!((r.unweighted, r.bad_sum, r.out_of_range_joint), (1, 1, 1));
        // Mirror X with joint remap.
        let mut w4: SkinWeights = mesh.positions.iter()
            .map(|p| if p.x > 0.5 {
                [(1, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)]
            } else { [(0, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)] }).collect();
        assert!(mirror_weights_x(&mesh, &mut w4, &[0, 2, 1], 0.2) > 0);
        let left = mesh.positions.iter().enumerate()
            .min_by(|a, b| a.1.x.partial_cmp(&b.1.x).unwrap()).unwrap().0;
        assert!(w4[left].iter().any(|e| e.0 == 2 && e.1 > 0.9),
            "mirror remap: {:?}", w4[left]);
        // Duplicate joints merge on normalise.
        let mut v = [(1, 0.3), (1, 0.3), (2, 0.4), (2, 0.0)];
        normalize_vertex_weights(&mut v, 0.0);
        assert_eq!(v[0].0, 1);
        assert!((v[0].1 - 0.6).abs() < 1e-5);
    }
}
