//! Ball joints and hinges.

use crate::body::Body;
use crate::solver::{Moving, Soft};
use glam::{DVec3, Mat3, Quat, Vec3};

#[derive(Clone, Debug)]
pub struct Joint {
    pub(crate) a: usize,
    pub(crate) b: usize,
    /// From the centres of mass, in the spaces of the bodies.
    local_a: Vec3,
    local_b: Vec3,
    /// Hinge axis in both spaces.
    axis: Option<(Vec3, Vec3)>,
    impulse: Vec3,
    twist: Vec3,
}

fn skew(v: Vec3) -> Mat3 {
    Mat3::from_cols(Vec3::new(0.0, v.z, -v.y), Vec3::new(-v.z, 0.0, v.x), Vec3::new(v.y, -v.x, 0.0))
}

impl Joint {
    /// `at` and `axis` are in the world, with the bodies where they are now.
    pub(crate) fn new(a: usize, b: usize, bodies: &[Body], at: Vec3, axis: Option<Vec3>) -> Joint {
        let (ba, bb) = (&bodies[a], &bodies[b]);
        let into = |b: &Body, v: Vec3| b.q.inverse() * v;
        Joint {
            a,
            b,
            local_a: into(ba, (at.as_dvec3() - ba.x).as_vec3()),
            local_b: into(bb, (at.as_dvec3() - bb.x).as_vec3()),
            axis: axis.map(|v| v.normalize()).map(|v| (into(ba, v), into(bb, v))),
            impulse: Vec3::ZERO,
            twist: Vec3::ZERO,
        }
    }

    pub(crate) fn scale(&mut self, k: f32) {
        self.impulse *= k;
        self.twist *= k;
    }

    /// Distance between the two halves.
    pub fn gap(&self, bodies: &[Body]) -> f32 {
        let at = |i: usize, l: Vec3| bodies[i].x + (bodies[i].q * l).as_dvec3();
        at(self.a, self.local_a).distance(at(self.b, self.local_b)) as f32
    }

    /// Angle between the two halves of a hinge axis, in radians.
    pub fn lean(&self, bodies: &[Body]) -> f32 {
        self.axis.map_or(0.0, |(a, b)| (bodies[self.a].q * a).cross(bodies[self.b].q * b).length().asin())
    }

    pub(crate) fn warm_start(&self, m: &mut [Moving], q: &[Quat]) {
        let (ra, rb) = (q[self.a] * self.local_a, q[self.b] * self.local_b);
        m[self.a].push(-self.impulse, ra.cross(-self.impulse) - self.twist);
        m[self.b].push(self.impulse, rb.cross(self.impulse) + self.twist);
    }

    pub(crate) fn solve(&mut self, m: &mut [Moving], q: &[Quat], x: &[DVec3], soft: Option<Soft>) {
        let (ia, ib) = (m[self.a].inv_inertia, m[self.b].inv_inertia);
        let s = soft.unwrap_or(Soft::RIGID);
        if let Some((la, lb)) = self.axis {
            let (a, b) = (q[self.a] * la, q[self.b] * lb);
            let (u, v) = a.any_orthonormal_pair();
            let k = ia + ib;
            let error = a.cross(b) * s.bias;
            let w = m[self.b].w - m[self.a].w + error;
            let (ku, kv, kuv) = (u.dot(k * u), v.dot(k * v), u.dot(k * v));
            let det = ku * kv - kuv * kuv;
            if det > 1e-20 {
                let (wu, wv) = (u.dot(w), v.dot(w));
                let (pu, pv) = ((kv * wu - kuv * wv) / det, (ku * wv - kuv * wu) / det);
                let p = -(u * pu + v * pv) * s.mass - self.twist * s.impulse;
                self.twist += p;
                m[self.a].push(Vec3::ZERO, -p);
                m[self.b].push(Vec3::ZERO, p);
            }
        }
        let (ra, rb) = (q[self.a] * self.local_a, q[self.b] * self.local_b);
        let error = ((x[self.b] - x[self.a]).as_vec3() + rb - ra) * s.bias;
        let v = m[self.b].velocity_at(rb) - m[self.a].velocity_at(ra) + error;
        let (sa, sb) = (skew(ra), skew(rb));
        let k = Mat3::from_diagonal(Vec3::splat(m[self.a].inv_mass + m[self.b].inv_mass)) - sa * ia * sa - sb * ib * sb;
        if k.determinant().abs() < 1e-20 {
            return;
        }
        let p = -(k.inverse() * v) * s.mass - self.impulse * s.impulse;
        self.impulse += p;
        m[self.a].push(-p, ra.cross(-p));
        m[self.b].push(p, rb.cross(p));
    }
}
