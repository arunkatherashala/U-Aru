//! Gap #3 — skinning weights + multi-bone IK (FABRIK).
//!
//! Existing state: two-bone IK and linear-blend skinning exist
//! in `rig.rs`/`scene.rs`. This module adds what was missing:
//! (1) FABRIK IK for chains of any length (spine, tail, arm
//! with hand), preserving every segment length exactly, and
//! (2) smooth distance-based skin weights from joint segments
//! (top-4, normalised) so a mesh skins to a chain without
//! hand-painted weights. Honest limits: no pole-vector control
//! yet, no IK/FK blending UI, weights are distance falloff —
//! not Blender weight painting or Unreal Control Rig.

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
}
