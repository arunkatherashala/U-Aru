//! Inverse kinematics on a chain of joints. Free of any project, so that it can
//! be tested alone.

use studio_core::glam::{EulerRot, Mat4, Quat, Vec3};
use studio_core::skeleton::Solver;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    /// What lies between this joint and the one before (usually nothing).
    pub before: Mat4,
    pub at: Vec3,
    pub turn: Quat,
    pub scale: Vec3,
    /// Turn at rest and the smallest and largest turn away from it, in degrees.
    pub limit: Option<(Quat, [[f32; 3]; 2])>,
}

impl Joint {
    pub fn new(at: Vec3) -> Joint {
        Joint { before: Mat4::IDENTITY, at, turn: Quat::IDENTITY, scale: Vec3::ONE, limit: None }
    }

    fn local(&self) -> Mat4 {
        self.before * Mat4::from_scale_rotation_translation(self.scale, self.turn, self.at)
    }

    fn keep_limit(&mut self) {
        if let Some((rest, limit)) = &self.limit {
            self.turn = (*rest * limited(rest.inverse() * self.turn, limit)).normalize();
        }
    }
}

/// Joints that turn, from the top down, and the end that shall meet the target.
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    /// Where the chain hangs.
    pub base: Mat4,
    pub joints: Vec<Joint>,
    pub end: Joint,
}

/// Turn in degrees around X, Y and Z, as limits count them.
pub fn degrees(q: Quat) -> [f32; 3] {
    let (y, x, z) = q.to_euler(EulerRot::YXZ);
    [x, y, z].map(f32::to_degrees)
}

pub fn limited(q: Quat, [lo, hi]: &[[f32; 3]; 2]) -> Quat {
    let d = degrees(q);
    let c: [f32; 3] = std::array::from_fn(|i| d[i].clamp(lo[i], hi[i]));
    if c == d {
        return q;
    }
    Quat::from_euler(EulerRot::YXZ, c[1].to_radians(), c[0].to_radians(), c[2].to_radians())
}

pub fn turn_of(m: &Mat4) -> Quat {
    let q = m.to_scale_rotation_translation().1;
    if q.is_finite() {
        q
    } else {
        Quat::IDENTITY
    }
}

/// How often a chain is improved at most, and when it is good enough
/// (as a part of its length).
const ROUNDS: usize = 256;
const WITHIN: f32 = 2e-4;

impl Chain {
    /// World matrices of the joints and of the end.
    pub fn worlds(&self) -> Vec<Mat4> {
        let mut m = self.base;
        self.joints
            .iter()
            .chain([&self.end])
            .map(|j| {
                m *= j.local();
                m
            })
            .collect()
    }

    pub fn places(&self) -> Vec<Vec3> {
        self.worlds().iter().map(|m| m.w_axis.truncate()).collect()
    }

    pub fn end_place(&self) -> Vec3 {
        self.joints.iter().chain([&self.end]).fold(self.base, |m, j| m * j.local()).w_axis.truncate()
    }

    /// Lengths of the bones.
    pub fn lengths(&self) -> Vec<f32> {
        self.places().windows(2).map(|w| (w[1] - w[0]).length()).collect()
    }

    /// Turns joint `i` by a turn in world space.
    pub fn rotate(&mut self, i: usize, by: Quat) {
        let above = self.joints[..i].iter().fold(self.base, |m, j| m * j.local()) * self.joints[i].before;
        let above = turn_of(&above);
        let j = &mut self.joints[i];
        j.turn = (above.inverse() * by * above * j.turn).normalize();
    }

    /// Turns joint `i` so that `from` comes to lie in the direction of `to`.
    fn point(&mut self, i: usize, origin: Vec3, from: Vec3, to: Vec3) {
        if let (Some(a), Some(b)) = ((from - origin).try_normalize(), (to - origin).try_normalize()) {
            self.rotate(i, arc(a, b));
            self.joints[i].keep_limit();
        }
    }

    /// Moves the end to `target`. Gives back how far it stays away.
    pub fn solve(&mut self, solver: Solver, target: Vec3, pole: Option<Vec3>) -> f32 {
        if self.joints.is_empty() || !target.is_finite() {
            return (self.end_place() - target).length();
        }
        match solver {
            Solver::TwoBone if self.joints.len() == 2 => self.two_bone(target, pole),
            Solver::LookAt => {}
            _ => self.many(solver, target, pole),
        }
        (self.end_place() - target).length()
    }

    fn two_bone(&mut self, target: Vec3, pole: Option<Vec3>) {
        let p = self.places();
        let (upper, lower) = ((p[1] - p[0]).length(), (p[2] - p[1]).length());
        let to = target - p[0];
        let ahead = to.try_normalize().or_else(|| (p[2] - p[0]).try_normalize()).unwrap_or(Vec3::NEG_Y);
        // Sideways part of where the joint shall go: the pole, else where it is.
        let across = |v: Vec3| (v - ahead * v.dot(ahead)).try_normalize();
        let limb = (p[2] - p[0]).try_normalize();
        let bent = limb.map(|l| p[1] - p[0] - l * (p[1] - p[0]).dot(l)).filter(|v| v.length() > 1e-4 * upper);
        // Seen along the new direction, so that a turning leg keeps its knee in front.
        let bent = bent.and_then(|v| across(limb.map_or(v, |l| arc(l, ahead) * v)));
        let side = pole.and_then(|w| across(w - p[0])).or(bent).unwrap_or_else(|| ahead.any_orthonormal_vector());
        let d = to.length().clamp((upper - lower).abs(), upper + lower);
        // Law of cosines, written so that nearly straight limbs stay exact.
        let along = if d > 1e-9 { (upper * upper - lower * lower + d * d) / (2.0 * d) } else { 0.0 };
        let height = ((upper - along) * (upper + along)).max(0.0).sqrt();
        let knee = p[0] + ahead * along + side * height;
        self.point(0, p[0], p[1], knee);
        let p = self.places();
        self.point(1, p[1], p[2], p[0] + ahead * d);
    }

    fn many(&mut self, solver: Solver, target: Vec3, pole: Option<Vec3>) {
        let lengths = self.lengths();
        let total: f32 = lengths.iter().sum();
        let good = WITHIN * total;
        let n = self.joints.len();
        let free = self.joints.iter().all(|j| j.limit.is_none());
        let start = self.places()[0];
        if free && (target - start).length() >= total * (1.0 - 1e-6) {
            // Out of reach, or just in reach: a straight line is the answer.
            for i in 0..n {
                let p = self.places();
                self.point(i, p[i], p[i + 1], target);
            }
            return;
        }
        let mut best = (self.miss(target), self.joints.clone());
        let mut slow = 0;
        // CCD creeps when a chain is nearly straight; a few rounds of FABRIK help it on.
        let mut help = 0;
        for round in 0..ROUNDS {
            if best.0 <= good {
                break;
            }
            help = i32::max(help - 1, 0);
            if solver == Solver::Ccd && help == 0 {
                for i in (0..n).rev() {
                    let p = self.places();
                    self.point(i, p[i], p[n], target);
                }
            } else {
                self.reach(&lengths, target);
            }
            let miss = self.miss(target);
            slow = if miss < best.0 * 0.98 { 0 } else { slow + 1 };
            if miss < best.0 {
                best = (miss, self.joints.clone());
            }
            if slow >= 6 && solver == Solver::Ccd && help == 0 {
                (slow, help) = (0, 12);
            } else if slow >= 6 {
                // Stuck, mostly because all bones lie in one line: bend them a little,
                // always in the same way.
                slow = 0;
                let p = self.places();
                let axis = (p[n] - p[0]).try_normalize().unwrap_or(Vec3::Y).any_orthonormal_vector();
                for i in 0..n {
                    let by = if (i + round / 6) % 2 == 0 { 0.35 } else { -0.5 };
                    self.rotate(i, Quat::from_axis_angle(axis, by));
                    self.joints[i].keep_limit();
                }
            }
        }
        self.joints = best.1;
        if let Some(pole) = pole.filter(|_| free) {
            self.turn_to_pole(pole);
        }
    }

    fn miss(&self, target: Vec3) -> f32 {
        let d = (self.end_place() - target).length();
        if d.is_finite() {
            d
        } else {
            f32::INFINITY
        }
    }

    /// One round of FABRIK, brought back to turns.
    fn reach(&mut self, lengths: &[f32], target: Vec3) {
        let mut p = self.places();
        let n = lengths.len();
        let start = p[0];
        let step = |from: Vec3, to: Vec3, l: f32| from + (to - from).try_normalize().unwrap_or(Vec3::Y) * l;
        // Several rounds on the places alone are cheap; limits need the turns each time.
        let rounds = if self.joints.iter().any(|j| j.limit.is_some()) { 1 } else { 4 };
        for _ in 0..rounds {
            p[n] = target;
            for i in (0..n).rev() {
                p[i] = step(p[i + 1], p[i], lengths[i]);
            }
            p[0] = start;
            for i in 0..n {
                p[i + 1] = step(p[i], p[i + 1], lengths[i]);
            }
        }
        for i in 0..n {
            let now = self.places();
            self.point(i, now[i], now[i + 1], p[i + 1]);
        }
    }

    /// Turns the whole chain around the line from start to end.
    fn turn_to_pole(&mut self, pole: Vec3) {
        let p = self.places();
        let n = self.joints.len();
        let Some(line) = (p[n] - p[0]).try_normalize() else { return };
        let across = |v: Vec3| (v - line * v.dot(line)).try_normalize();
        let middle: Vec3 = p[1..n].iter().map(|q| *q - p[0]).map(|v| v - line * v.dot(line)).sum();
        if let (Some(a), Some(b)) = (across(middle), across(pole - p[0])) {
            let angle = a.cross(b).dot(line).atan2(a.dot(b));
            self.rotate(0, Quat::from_axis_angle(line, angle));
        }
    }
}

/// Shortest turn between two directions, exact also for tiny angles.
pub fn arc(a: Vec3, b: Vec3) -> Quat {
    let half = a + b;
    match half.try_normalize().filter(|_| half.length_squared() > 1e-10) {
        Some(h) => {
            let v = a.cross(h);
            Quat::from_xyzw(v.x, v.y, v.z, a.dot(h)).normalize()
        }
        None => Quat::from_axis_angle(a.any_orthonormal_vector(), std::f32::consts::PI),
    }
}

/// Turns a joint so that `axis` (in its own space) points at `target`.
/// Gives back the angle that is still missing.
pub fn look_at(joint: &mut Joint, base: &Mat4, axis: Vec3, target: Vec3) -> f32 {
    let missing = |j: &Joint| {
        let world = *base * j.local();
        let from = world.w_axis.truncate();
        let ahead = (turn_of(&world) * axis).try_normalize()?;
        Some((ahead, (target - from).try_normalize()?))
    };
    let Some((ahead, to)) = missing(joint) else { return 0.0 };
    let above = turn_of(&(*base * joint.before));
    joint.turn = (above.inverse() * arc(ahead, to) * above * joint.turn).normalize();
    joint.keep_limit();
    missing(joint).map_or(0.0, |(a, b)| a.cross(b).length().atan2(a.dot(b)))
}
