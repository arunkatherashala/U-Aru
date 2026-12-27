//! Move / rotate / scale gizmo maths. No UI types: rays in, transforms out.

use crate::view::Ray;
use crate::{NodeId, Scene, Transform};
use glam::{Mat4, Quat, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Move,
    Rotate,
    Scale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    /// Along (move, scale) or around (rotate) axis 0, 1 or 2.
    Axis(usize),
    /// Move in the plane whose normal is this axis.
    Plane(usize),
    /// Scale all axes together.
    Uniform,
}

/// Grid sizes used while snapping is on.
pub const SNAP_MOVE: f32 = 0.25;
pub const SNAP_DEGREES: f32 = 15.0;
pub const SNAP_SCALE: f32 = 0.1;

/// Position on the line `origin + axis * s` closest to the ray.
pub fn axis_param(ray: Ray, origin: Vec3, axis: Vec3) -> Option<f32> {
    let w = ray.origin - origin;
    let b = ray.dir.dot(axis);
    let denom = 1.0 - b * b;
    (denom > 1e-5).then(|| (w.dot(axis) - b * w.dot(ray.dir)) / denom)
}

pub fn plane_hit(ray: Ray, origin: Vec3, normal: Vec3) -> Option<Vec3> {
    let d = ray.dir.dot(normal);
    if d.abs() < 1e-4 {
        return None;
    }
    let t = (origin - ray.origin).dot(normal) / d;
    (t > 0.0).then(|| ray.at(t))
}

struct Target {
    id: NodeId,
    local: Transform,
    parent: Mat4,
}

/// One drag of a gizmo handle, from pointer-down to pointer-up.
pub struct Drag {
    mode: Mode,
    handle: Handle,
    origin: Vec3,
    axes: [Vec3; 3],
    grab: Vec3,
    grab_param: f32,
    /// Pointer distance that doubles a uniform scale.
    size: f32,
    last_angle: f32,
    turns: f32,
    targets: Vec<Target>,
}

/// Gizmo placement: at the first node, world axes or that node's own axes.
pub fn frame(scene: &Scene, ids: &[NodeId], local: bool) -> Option<(Vec3, [Vec3; 3])> {
    let first = *ids.first()?;
    scene.get(first)?;
    let world = scene.world(first);
    let mut axes = [Vec3::X, Vec3::Y, Vec3::Z];
    if local {
        for (a, col) in axes.iter_mut().zip([world.x_axis, world.y_axis, world.z_axis]) {
            *a = col.truncate().try_normalize().unwrap_or(*a);
        }
    }
    Some((world.w_axis.truncate(), axes))
}

/// Drops nodes that already move with a selected ancestor.
pub fn top_level(scene: &Scene, ids: &[NodeId]) -> Vec<NodeId> {
    ids.iter()
        .copied()
        .filter(|id| scene.contains(*id))
        .filter(|id| !ids.iter().any(|o| o != id && scene.is_under(*id, *o)))
        .collect()
}

impl Drag {
    /// `size` is the gizmo's world size, used by the uniform scale handle.
    pub fn begin(
        scene: &Scene,
        ids: &[NodeId],
        mode: Mode,
        handle: Handle,
        local: bool,
        size: f32,
        ray: Ray,
    ) -> Option<Drag> {
        let ids = top_level(scene, ids);
        // Scale works on each node's own axes, so its gizmo is always local.
        let (origin, axes) = frame(scene, &ids, local || mode == Mode::Scale)?;
        let targets = ids
            .iter()
            .map(|id| Target {
                id: *id,
                local: scene.get(*id).expect("checked by top_level").transform,
                parent: scene.parent_world(*id),
            })
            .collect();
        let mut d = Drag {
            mode,
            handle,
            origin,
            axes,
            grab: Vec3::ZERO,
            grab_param: 0.0,
            size: size.max(1e-6),
            last_angle: 0.0,
            turns: 0.0,
            targets,
        };
        match (mode, handle) {
            (Mode::Move | Mode::Scale, Handle::Axis(i)) => {
                d.grab_param = axis_param(ray, origin, axes[i])?;
                if mode == Mode::Scale && d.grab_param.abs() < size * 1e-3 {
                    return None;
                }
            }
            (_, Handle::Uniform) => {
                // Drag in the plane facing the viewer.
                d.axes = [ray.dir.any_orthonormal_vector(), ray.dir, ray.dir];
                d.grab = plane_hit(ray, origin, ray.dir)?;
            }
            (Mode::Rotate, Handle::Axis(i)) | (_, Handle::Plane(i)) => d.grab = plane_hit(ray, origin, axes[i])?,
        }
        Some(d)
    }

    /// New local transforms for the pointer ray; `None` when the ray is degenerate.
    pub fn update(&mut self, ray: Ray, snap: bool) -> Option<Vec<(NodeId, Transform)>> {
        let snapped = |v: f32, step: f32| if snap { (v / step).round() * step } else { v };
        match (self.mode, self.handle) {
            (Mode::Move, Handle::Axis(i)) => {
                let s = snapped(axis_param(ray, self.origin, self.axes[i])? - self.grab_param, SNAP_MOVE);
                Some(self.moved(self.axes[i] * s))
            }
            (Mode::Move, Handle::Plane(i)) => {
                let d = plane_hit(ray, self.origin, self.axes[i])? - self.grab;
                let (u, v) = (self.axes[(i + 1) % 3], self.axes[(i + 2) % 3]);
                Some(self.moved(u * snapped(d.dot(u), SNAP_MOVE) + v * snapped(d.dot(v), SNAP_MOVE)))
            }
            (Mode::Rotate, Handle::Axis(i)) => {
                let axis = self.axes[i];
                let from = self.grab - self.origin;
                let to = plane_hit(ray, self.origin, axis)? - self.origin;
                let raw = from.cross(to).dot(axis).atan2(from.dot(to));
                // Keep counting past half a turn.
                let step = raw - self.last_angle;
                self.turns -= (step / std::f32::consts::TAU).round();
                self.last_angle = raw;
                let angle = snapped(raw + self.turns * std::f32::consts::TAU, SNAP_DEGREES.to_radians());
                Some(self.rotated(Quat::from_axis_angle(axis, angle)))
            }
            (Mode::Scale, Handle::Axis(i)) => {
                let f = snapped(axis_param(ray, self.origin, self.axes[i])? / self.grab_param, SNAP_SCALE);
                let mut s = Vec3::ONE;
                s[i] = f;
                Some(self.scaled(s))
            }
            (Mode::Scale, Handle::Uniform) => {
                let d = plane_hit(ray, self.origin, self.axes[1])? - self.grab;
                let right = self.axes[1].cross(Vec3::Y).try_normalize().unwrap_or(self.axes[0]);
                let up = right.cross(self.axes[1]);
                let f = snapped(1.0 + (d.dot(right) + d.dot(up)) / self.size, SNAP_SCALE);
                Some(self.scaled(Vec3::splat(f)))
            }
            _ => None,
        }
    }

    fn map(&self, f: impl Fn(&Target) -> Transform) -> Vec<(NodeId, Transform)> {
        self.targets.iter().map(|t| (t.id, f(t))).collect()
    }

    fn moved(&self, delta: Vec3) -> Vec<(NodeId, Transform)> {
        self.map(|t| Transform {
            translation: t.local.translation + t.parent.inverse().transform_vector3(delta),
            ..t.local
        })
    }

    fn rotated(&self, q: Quat) -> Vec<(NodeId, Transform)> {
        self.map(|t| {
            let world = t.parent.transform_point3(t.local.translation);
            let turned = self.origin + q * (world - self.origin);
            let (_, parent_rot, _) = t.parent.to_scale_rotation_translation();
            Transform {
                translation: t.parent.inverse().transform_point3(turned),
                rotation: (parent_rot.inverse() * q * parent_rot * t.local.rotation).normalize(),
                scale: t.local.scale,
            }
        })
    }

    fn scaled(&self, s: Vec3) -> Vec<(NodeId, Transform)> {
        // Never collapse to zero: a flat node could not be scaled back.
        let keep = |v: f32| if v.abs() < 1e-3 { 1e-3f32.copysign(v) } else { v };
        let s = Vec3::new(keep(s.x), keep(s.y), keep(s.z));
        self.map(|t| Transform { scale: t.local.scale * s, ..t.local })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::sample_project;
    use crate::{Command, Project};

    const EYE: Vec3 = Vec3::new(4.0, 6.0, 9.0);

    fn towards(p: Vec3) -> Ray {
        Ray { origin: EYE, dir: (p - EYE).normalize() }
    }

    /// Node 2 under node 3, which is moved, turned and scaled.
    fn nested() -> Project {
        let mut p = sample_project("t");
        let mut parent = Transform::at(Vec3::new(1.0, 0.5, -2.0));
        parent.set_euler_degrees(Vec3::new(20.0, 50.0, -10.0));
        parent.scale = Vec3::splat(2.5);
        Command::Batch(vec![
            Command::Reparent { node: NodeId(2), parent: Some(NodeId(3)), index: 0 },
            Command::SetTransform { node: NodeId(3), to: parent },
        ])
        .apply(&mut p)
        .unwrap();
        p
    }

    fn apply(p: &mut Project, out: Vec<(NodeId, Transform)>) {
        for (node, to) in out {
            Command::SetTransform { node, to }.apply(p).unwrap();
        }
    }

    fn drag(p: &Project, mode: Mode, handle: Handle, local: bool, from: Vec3) -> Drag {
        Drag::begin(p.scene(), &[NodeId(2)], mode, handle, local, 1.0, towards(from)).unwrap()
    }

    #[test]
    fn move_axis_and_plane_under_a_transformed_parent() {
        for local in [false, true] {
            for i in 0..3 {
                let mut p = nested();
                let (o, axes) = frame(p.scene(), &[NodeId(2)], local).unwrap();
                let mut d = drag(&p, Mode::Move, Handle::Axis(i), local, o + axes[i] * 0.7);
                let out = d.update(towards(o + axes[i] * 2.0), false).unwrap();
                apply(&mut p, out);
                let got = p.scene().world(NodeId(2)).w_axis.truncate();
                assert!((got - (o + axes[i] * 1.3)).length() < 1e-3, "axis {i} local {local}");

                let mut p = nested();
                let (u, v) = (axes[(i + 1) % 3], axes[(i + 2) % 3]);
                let mut d = drag(&p, Mode::Move, Handle::Plane(i), local, o + u * 0.2 + v * 0.2);
                let out = d.update(towards(o + u * 1.2 - v * 0.8), false).unwrap();
                apply(&mut p, out);
                let got = p.scene().world(NodeId(2)).w_axis.truncate();
                assert!((got - (o + u - v)).length() < 1e-3, "plane {i} local {local}");
            }
        }
    }

    #[test]
    fn rotate_turns_around_the_world_axis_and_counts_past_half_a_turn() {
        let mut p = nested();
        let (o, axes) = frame(p.scene(), &[NodeId(2)], false).unwrap();
        let before = p.scene().world(NodeId(2));
        let mut d = drag(&p, Mode::Rotate, Handle::Axis(1), false, o + axes[0]);
        let mut out = Vec::new();
        for deg in (0..=270).step_by(10) {
            let q = Quat::from_rotation_y((deg as f32).to_radians());
            out = d.update(towards(o + q * Vec3::X), false).unwrap();
        }
        assert!((d.turns * std::f32::consts::TAU + d.last_angle - 270f32.to_radians()).abs() < 1e-3);
        apply(&mut p, out);
        let want = Mat4::from_translation(o)
            * Mat4::from_rotation_y(270f32.to_radians())
            * Mat4::from_translation(-o)
            * before;
        let got = p.scene().world(NodeId(2));
        assert!(got.abs_diff_eq(want, 1e-3), "{got}\n{want}");
    }

    #[test]
    fn scale_axis_and_uniform() {
        let mut p = nested();
        let (o, axes) = frame(p.scene(), &[NodeId(2)], true).unwrap();
        let mut d = drag(&p, Mode::Scale, Handle::Axis(2), false, o + axes[2]);
        let out = d.update(towards(o + axes[2] * 1.5), false).unwrap();
        apply(&mut p, out);
        let s = p.scene().get(NodeId(2)).unwrap().transform.scale;
        assert!((s - Vec3::new(1.0, 1.0, 1.5)).length() < 1e-3, "{s}");
        let mut d = drag(&p, Mode::Scale, Handle::Uniform, false, o);
        let same = d.update(towards(o), false).unwrap();
        assert!((same[0].1.scale - s).length() < 1e-3);
    }

    #[test]
    fn snapping_rounds_the_change() {
        let p = sample_project("t");
        let (o, axes) = frame(p.scene(), &[NodeId(2)], false).unwrap();
        let mut d = drag(&p, Mode::Move, Handle::Axis(0), false, o + axes[0]);
        let out = d.update(towards(o + axes[0] * 1.6), true).unwrap();
        assert!((out[0].1.translation.x - (o.x + 0.5)).abs() < 1e-3);
    }

    #[test]
    fn a_child_of_a_selected_parent_is_not_moved_twice() {
        let p = nested();
        assert_eq!(top_level(p.scene(), &[NodeId(2), NodeId(3)]), vec![NodeId(3)]);
        assert_eq!(top_level(p.scene(), &[NodeId(99)]), vec![]);
    }
}
