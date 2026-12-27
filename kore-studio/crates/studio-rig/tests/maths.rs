//! R1 to R5 of docs/P5_rig.md: skinning, weights and IK.

use studio_core::glam::{DMat4, DQuat, DVec3, Mat4, Quat, Vec3};
use studio_core::skeleton::{Bone, Influence, Place, Rig, Solver};
use studio_core::testkit::Rng;
use studio_rig::ik::{self, Chain, Joint};
use studio_rig::{auto_weights, Bender};

const LENGTH: f32 = 2.0;
const RADIUS: f32 = 0.25;

/// Rings of an upright cylinder with the joint in the middle: place, normal and
/// the weight of the upper bone.
fn cylinder() -> Vec<(Vec3, Vec3, f32)> {
    let mut out = Vec::new();
    for ring in 0..=40 {
        let y = LENGTH * ring as f32 / 40.0;
        let u = ((y - 0.7) / 0.6).clamp(0.0, 1.0);
        for s in 0..24 {
            let (sin, cos) = (s as f32 * std::f32::consts::TAU / 24.0).sin_cos();
            let n = Vec3::new(cos, 0.0, sin);
            out.push((n * RADIUS + Vec3::Y * y, n, u * u * (3.0 - 2.0 * u)));
        }
    }
    out
}

fn two(w: f32) -> Influence {
    Influence::from_any([(0, 1.0 - w), (1, w)], 0)
}

#[test]
fn r1_a_bent_cylinder_follows_the_formulas() {
    let joint = Vec3::Y * (LENGTH / 2.0);
    let about = |q: Quat| Mat4::from_translation(joint) * Mat4::from_quat(q) * Mat4::from_translation(-joint);
    let djoint = joint.as_dvec3();
    for degrees in [0.0f64, 15.0, 45.0, 90.0, 120.0, 150.0] {
        let angle = degrees.to_radians();
        let palette = [Mat4::IDENTITY, about(Quat::from_rotation_x(angle as f32))];
        let (linear, dual) = (Bender::new(&palette, false), Bender::new(&palette, true));
        let turned = |a: f64, v: DVec3| DVec3::new(v.x, v.y * a.cos() - v.z * a.sin(), v.y * a.sin() + v.z * a.cos());
        for (at, n, w) in cylinder() {
            let v = two(w);
            let (p, dn) = (at.as_dvec3() - djoint, n.as_dvec3());
            // The weights after rounding to 32 bits are what is blended.
            let w: f64 = v.bones.iter().zip(v.weights).filter(|(b, _)| **b == 1).map(|(_, w)| w as f64).sum();
            // Linear: a straight mix of both places.
            let want = djoint + p * (1.0 - w) + turned(angle, p) * w;
            let normal = (dn * (1.0 - w) + turned(angle, dn) * w).normalize();
            let (got, got_n) = linear.vertex(&v, at, n);
            assert!((got.as_dvec3() - want).length() <= 1e-5 * LENGTH as f64, "linear {degrees} {w}");
            assert!((got_n.as_dvec3() - normal).length() <= 1e-3);
            // Dual quaternion: a turn by the angle of the mixed quaternion.
            let part = 2.0 * (w * (angle / 2.0).sin()).atan2(1.0 - w + w * (angle / 2.0).cos());
            let (got, got_n) = dual.vertex(&v, at, n);
            assert!((got.as_dvec3() - djoint - turned(part, p)).length() <= 1e-5 * LENGTH as f64, "dual {degrees} {w}");
            assert!((got_n.as_dvec3() - turned(part, dn)).length() <= 1e-3);
        }
        if degrees == 90.0 {
            // The middle ring, in the plane of the bend.
            let at = joint + Vec3::Z * RADIUS;
            let thick = |b: &Bender| (b.vertex(&two(0.5), at, Vec3::Z).0 - joint).length() / RADIUS;
            assert!((thick(&linear) - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4);
            assert!((thick(&dual) - 1.0).abs() < 1e-3);
        }
    }
}

fn bone(name: &str, node: u64, parent: Option<usize>, at: Vec3, tail: Vec3, radius: f32) -> Bone {
    let rest = Place { at: at.into(), ..Place::default() };
    Bone { name: name.into(), node, parent, rest, tail: tail.into(), radius: [radius; 2], limit: None }
}

#[test]
fn r2_automatic_weights_are_always_usable() {
    for seed in 0..100 {
        let mut r = Rng::new(seed);
        let mut rig = Rig { root: 1000, ..Rig::default() };
        for i in 0..1 + r.below(30) {
            let parent = (i > 0).then(|| r.below(i));
            // Every fifth bone is a point.
            let tail = if r.below(5) == 0 { Vec3::ZERO } else { r.vec3(1.0) };
            let radius = if r.below(2) == 0 { 0.0 } else { r.range(0.0, 0.3) };
            rig.bones.push(bone(&format!("b{i}"), i as u64, parent, r.vec3(1.0), tail, radius));
        }
        rig.check().unwrap();
        let mut places: Vec<[f32; 3]> = (0..300).map(|_| r.vec3(4.0).to_array()).collect();
        places.extend(rig.rest_places().iter().map(|p| p.at));
        let bind = Mat4::from_translation(r.vec3(0.5));
        for falloff in [0.5, 4.0, 32.0] {
            for v in auto_weights(&rig, &bind, &places, falloff) {
                let sum: f32 = v.weights.iter().sum();
                assert!((sum - 1.0).abs() <= 1e-6, "{v:?}");
                assert!(v.weights.iter().all(|w| (0.0..=1.0).contains(w)), "{v:?}");
                studio_core::skeleton::check_influence(&v, rig.bones.len()).unwrap();
            }
        }
    }
}

#[test]
fn r2_one_leg_never_pulls_at_the_other() {
    let down = Vec3::NEG_Y;
    let mut rig = Rig { root: 100, ..Rig::default() };
    rig.bones.push(bone("Hips", 0, None, Vec3::Y, Vec3::Y * 0.1, 0.12));
    for (i, x) in [0.06f32, -0.06].into_iter().enumerate() {
        rig.bones.push(bone(&format!("Thigh{i}"), 1 + 2 * i as u64, Some(0), Vec3::X * x, down * 0.45, 0.055));
        let above = rig.bones.len() - 1;
        rig.bones.push(bone(&format!("Shin{i}"), 2 + 2 * i as u64, Some(above), down * 0.45, down * 0.45, 0.05));
    }
    // Points on the skin of the left leg, also on its inner side.
    let mut r = Rng::new(1);
    let skin: Vec<[f32; 3]> = (0..500)
        .map(|_| {
            let (sin, cos) = r.range(0.0, std::f32::consts::TAU).sin_cos();
            [0.06 + 0.055 * cos, r.range(0.1, 0.9), 0.055 * sin]
        })
        .collect();
    for v in auto_weights(&rig, &Mat4::IDENTITY, &skin, 4.0) {
        assert!(v.bones.iter().zip(v.weights).all(|(b, w)| w == 0.0 || *b < 3), "{v:?}");
    }
}

fn turn(r: &mut Rng) -> Quat {
    Quat::from_axis_angle(r.vec3(1.0).try_normalize().unwrap_or(Vec3::Y), r.range(-3.0, 3.0))
}

fn chain(r: &mut Rng, joints: usize) -> Chain {
    let mut one = |first: bool| {
        let way = r.vec3(1.0).try_normalize().unwrap_or(Vec3::Y) * r.range(0.2, 1.0);
        Joint { turn: turn(r), ..Joint::new(if first { Vec3::ZERO } else { way }) }
    };
    let joints: Vec<Joint> = (0..joints).map(|i| one(i == 0)).collect();
    let end = one(false);
    Chain { base: Mat4::from_rotation_translation(turn(r), r.vec3(2.0)), joints, end }
}

#[test]
fn r3_two_bones_meet_every_target_in_reach() {
    let mut r = Rng::new(3);
    let (mut met, mut far) = (0, 0);
    for i in 0..10_000 {
        let mut c = chain(&mut r, 2);
        let l = c.lengths();
        let (length, start) = (l[0] + l[1], c.places()[0]);
        let away = r.vec3(1.0).try_normalize().unwrap_or(Vec3::X);
        let distance = r.range(0.0, 1.5) * length;
        let target = start + away * distance;
        let pole = (i % 2 == 0).then(|| start + r.vec3(2.0));
        let missing = c.solve(Solver::TwoBone, target, pole);
        let p = c.places();
        assert!(p.iter().all(|p| p.is_finite()));
        let after = c.lengths();
        assert!((after[0] - l[0]).abs() + (after[1] - l[1]).abs() < 1e-4 * length, "bones keep their length");
        let short = (distance - length).max((l[0] - l[1]).abs() - distance).max(0.0);
        if short == 0.0 {
            met += 1;
            assert!((p[2] - target).length() <= 1e-4 * length, "{i}: {} of {length}", (p[2] - target).length());
            if let Some(pole) = pole {
                let side = |v: Vec3| v - away * v.dot(away);
                let (knee, want) = (side(p[1] - start), side(pole - start));
                // A straight leg has no side.
                if knee.length() > 0.01 * length && want.length() > 0.01 {
                    assert!(knee.normalize().dot(want.normalize()) > 0.999, "{i}");
                }
            }
        } else {
            far += 1;
            assert!((missing - short).abs() <= 1e-3 * length, "{i}: said {missing}, is {short}");
            if distance > length {
                assert!((p[2] - start).normalize().dot(away) > 0.9999);
            }
        }
    }
    assert!(met > 3000 && far > 2000, "{met} {far}");
}

#[test]
fn r4_long_chains_meet_targets_and_tell_the_truth() {
    for solver in [Solver::Fabrik, Solver::Ccd] {
        let mut r = Rng::new(4);
        let (mut reachable, mut met) = (0, 0);
        for i in 0..1000 {
            let n = 3 + r.below(6);
            let mut c = chain(&mut r, n);
            let l = c.lengths();
            let (length, longest) = (l.iter().sum::<f32>(), l.iter().copied().fold(0.0, f32::max));
            let start = c.places()[0];
            let distance = r.range(0.0, 1.2) * length;
            let target = start + r.vec3(1.0).try_normalize().unwrap_or(Vec3::X) * distance;
            let pole = (i % 3 == 0).then(|| start + r.vec3(2.0));
            let missing = c.solve(solver, target, pole);
            let end = c.places()[c.joints.len()];
            assert!(end.is_finite() && ((end - target).length() - missing).abs() <= 1e-3 * length, "{solver:?} {i}");
            if distance <= length && distance >= 2.0 * longest - length {
                reachable += 1;
                met += usize::from((end - target).length() <= 1e-3 * length);
            } else {
                assert!(missing > 0.0);
            }
        }
        println!("{solver:?}: {met} of {reachable} targets in reach were met");
        assert!(reachable > 600 && met * 100 >= reachable * 99, "{solver:?}: {met} of {reachable}");
    }
}

#[test]
fn r4_joints_stay_within_their_limits() {
    for solver in [Solver::Fabrik, Solver::Ccd, Solver::TwoBone] {
        let mut r = Rng::new(5);
        for i in 0..1000 {
            let n = if solver == Solver::TwoBone { 2 } else { 3 + r.below(6) };
            let mut c = chain(&mut r, n);
            for j in &mut c.joints {
                let rest = turn(&mut r);
                let lo: [f32; 3] = std::array::from_fn(|_| r.range(-80.0, 0.0));
                let hi: [f32; 3] = std::array::from_fn(|_| r.range(0.0, 80.0));
                (j.limit, j.turn) = (Some((rest, [lo, hi])), rest);
            }
            let length: f32 = c.lengths().iter().sum();
            let missing = c.solve(solver, c.places()[0] + r.vec3(length * 0.6), None);
            assert!(missing.is_finite());
            for j in &c.joints {
                let (rest, [lo, hi]) = j.limit.unwrap();
                let d = ik::degrees(rest.inverse() * j.turn);
                let over = (0..3).map(|a| (lo[a] - d[a]).max(d[a] - hi[a])).fold(0.0, f32::max);
                assert!(over.to_radians() <= 1e-3, "{solver:?} {i}: {over} degrees over");
            }
        }
    }
}

#[test]
fn r5_look_at_points_at_the_target() {
    let mut r = Rng::new(6);
    for _ in 0..2000 {
        let base = Mat4::from_rotation_translation(turn(&mut r), r.vec3(3.0));
        let mut j = Joint { turn: turn(&mut r), ..Joint::new(r.vec3(1.0)) };
        let axis = r.vec3(1.0).try_normalize().unwrap_or(Vec3::Z);
        let target = r.vec3(9.0);
        let missing = ik::look_at(&mut j, &base, axis, target);
        let world = base.as_dmat4() * DMat4::from_rotation_translation(j.turn.as_dquat(), j.at.as_dvec3());
        let ahead: DVec3 = DQuat::from_mat4(&world) * axis.as_dvec3();
        let want = target.as_dvec3() - world.w_axis.truncate();
        assert!(ahead.angle_between(want) <= 1e-3 && missing <= 1e-3, "{} {missing}", ahead.angle_between(want));
    }
}
