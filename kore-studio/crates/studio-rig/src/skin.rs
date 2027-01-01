//! Linear blend and dual quaternion skinning, and automatic weights.

use studio_core::glam::{Mat4, Quat, Vec3, Vec3Swizzles, Vec4};
use studio_core::skeleton::{Influence, Rig, INFLUENCES};
use studio_core::MeshData;

/// A turn, a move and a size. Turn and move together are a dual quaternion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dual {
    pub turn: Vec4,
    /// Half of (move times turn).
    pub shift: Vec4,
    /// Applied before the turn. Skew is lost.
    pub scale: Vec3,
}

impl Dual {
    pub fn from_matrix(m: &Mat4) -> Dual {
        let (scale, turn, at) = m.to_scale_rotation_translation();
        if !(turn.is_finite() && at.is_finite() && scale.is_finite()) {
            // A bone of size 0 has no turn.
            let at = m.w_axis.truncate();
            return Dual { turn: Vec4::W, shift: (at * 0.5).extend(0.0), scale: Vec3::ZERO };
        }
        let t = Quat::from_xyzw(at.x, at.y, at.z, 0.0);
        let half = Vec4::from(mul(t, turn)) * 0.5;
        Dual { turn: turn.into(), shift: half, scale }
    }
}

/// Product of quaternions of any length.
fn mul(a: Quat, b: Quat) -> Quat {
    let (u, v) = (a.xyz(), b.xyz());
    let xyz = v * a.w + u * b.w + u.cross(v);
    Quat::from_xyzw(xyz.x, xyz.y, xyz.z, a.w * b.w - u.dot(v))
}

/// Bones of one skin, ready to move vertices.
pub enum Bender {
    Linear(Vec<Mat4>),
    Dual(Vec<Dual>),
}

impl Bender {
    pub fn new(palette: &[Mat4], dual: bool) -> Bender {
        if dual {
            Bender::Dual(palette.iter().map(Dual::from_matrix).collect())
        } else {
            Bender::Linear(palette.to_vec())
        }
    }

    /// New place and normal of one vertex.
    #[inline]
    pub fn vertex(&self, v: &Influence, at: Vec3, normal: Vec3) -> (Vec3, Vec3) {
        let (at, n) = match self {
            Bender::Linear(palette) => {
                let mut m = palette[usize::from(v.bones[0])] * v.weights[0];
                for i in 1..INFLUENCES {
                    if v.weights[i] == 0.0 {
                        break;
                    }
                    m += palette[usize::from(v.bones[i])] * v.weights[i];
                }
                (m.transform_point3(at), m.transform_vector3(normal))
            }
            Bender::Dual(palette) => {
                let first = &palette[usize::from(v.bones[0])];
                let (mut turn, mut shift) = (first.turn * v.weights[0], first.shift * v.weights[0]);
                let mut scale = first.scale * v.weights[0];
                for i in 1..INFLUENCES {
                    if v.weights[i] == 0.0 {
                        break;
                    }
                    let d = &palette[usize::from(v.bones[i])];
                    // Two opposite quaternions are the same turn: take the near one.
                    let w = if d.turn.dot(first.turn) < 0.0 { -v.weights[i] } else { v.weights[i] };
                    turn += d.turn * w;
                    shift += d.shift * w;
                    scale += d.scale * v.weights[i];
                }
                let length = turn.length();
                if length < 1e-6 {
                    return (at, normal);
                }
                let (turn, shift) = (turn / length, shift / length);
                let (q, d) = (turn.truncate(), shift.truncate());
                let rotate = |p: Vec3| p + 2.0 * q.cross(q.cross(p) + turn.w * p);
                let moved = 2.0 * (turn.w * d - shift.w * q + q.cross(d));
                (rotate(at * scale) + moved, rotate(normal * scale.yzx() * scale.zxy()))
            }
        };
        (at, n.try_normalize().unwrap_or(normal))
    }
}

/// The mesh moved by its bones.
pub fn bend(rest: &MeshData, weights: &[Influence], bender: &Bender) -> MeshData {
    let n = rest.positions.len();
    let (mut positions, mut normals) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for ((p, n), v) in rest.positions.iter().zip(&rest.normals).zip(weights) {
        let (p, n) = bender.vertex(v, Vec3::from_array(*p), Vec3::from_array(*n));
        positions.push(p.to_array());
        normals.push(n.to_array());
    }
    MeshData { positions, normals, uvs: rest.uvs.clone(), indices: rest.indices.clone(), paint: rest.paint.clone() }
}

/// Weights from the distance to the bones, at rest. Only the nearest bone, the
/// one above it and the nearest one below it count. That one loses what the
/// second nearest would have: in the middle between two legs neither pulls, and
/// the left leg never pulls at the right one. `bind` brings the mesh into the space of the rig.
pub fn auto_weights(rig: &Rig, bind: &Mat4, positions: &[[f32; 3]], falloff: f32) -> Vec<Influence> {
    struct Line {
        from: Vec3,
        along: Vec3,
        /// 1 / length squared; 0 for a point.
        over: f32,
        radius: [f32; 2],
    }
    let places = rig.rest_places();
    let lines: Vec<Line> = rig
        .bones
        .iter()
        .zip(&places)
        .map(|(b, p)| {
            let m = Mat4::from_scale_rotation_translation(p.scale.into(), Quat::from_array(p.turn), p.at.into());
            let (from, to) = (m.w_axis.truncate(), m.transform_point3(b.tail.into()));
            let along = to - from;
            let l = along.length_squared();
            Line { from, along, over: if l > 1e-12 { 1.0 / l } else { 0.0 }, radius: b.radius }
        })
        .collect();
    let mut below: Vec<Vec<usize>> = vec![Vec::new(); rig.bones.len()];
    for (i, b) in rig.bones.iter().enumerate() {
        if let Some(p) = b.parent {
            below[p].push(i);
        }
    }
    // Distance to the skin of the bone, and the thickness there.
    let gap = |l: &Line, p: Vec3| {
        let u = ((p - l.from).dot(l.along) * l.over).clamp(0.0, 1.0);
        let thick = l.radius[0] + (l.radius[1] - l.radius[0]) * u;
        ((p - l.from - l.along * u).length() - thick, thick)
    };
    let size = lines.iter().map(|l| l.along.length()).sum::<f32>() / lines.len().max(1) as f32;
    positions
        .iter()
        .map(|p| {
            let p = bind.transform_point3(Vec3::from_array(*p));
            let gaps = lines.iter().map(|l| gap(l, p));
            let Some((best, (g, thick))) = gaps.enumerate().min_by(|a, b| a.1 .0.total_cmp(&b.1 .0)) else {
                return Influence::from_any([], 0);
            };
            // Distances are compared from the skin of the nearest bone.
            let soft = (0.5 * thick).max(0.02 * size).max(1e-6) + g.max(0.0);
            let pull = |i: usize| (soft / (soft + (gap(&lines[i], p).0 - g).max(0.0))).powf(falloff);
            let (mut first, mut second) = ((0, 0.0), 0.0);
            for i in &below[best] {
                let w = pull(*i);
                if w > first.1 {
                    (first, second) = ((*i, w), first.1);
                } else if w > second {
                    second = w;
                }
            }
            let above = rig.bones[best].parent.map(|i| (i, pull(i)));
            let all = [Some((best, 1.0)), above, Some((first.0, first.1 - second))].into_iter().flatten();
            // Pulls below 1 % only cost time.
            Influence::from_any(all.filter(|(_, w)| *w > 0.01).map(|(i, w)| (i as u16, w)), best as u16)
        })
        .collect()
}
