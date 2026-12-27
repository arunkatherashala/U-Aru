//! Contact solver: small steps, soft contacts, then a pass that takes the
//! speed of the correction out again.

use crate::collide::Point;
use glam::{Mat3, Quat, Vec3};
use std::f32::consts::TAU;

/// Speeds of one body while a step is solved.
#[derive(Clone, Copy, Debug)]
pub struct Moving {
    pub v: Vec3,
    pub w: Vec3,
    /// Moved and turned since the start of the step.
    pub moved: Vec3,
    pub turned: Vec3,
    pub inv_mass: f32,
    pub inv_inertia: Mat3,
}

impl Moving {
    pub fn push(&mut self, p: Vec3, l: Vec3) {
        self.v += p * self.inv_mass;
        self.w += self.inv_inertia * l;
    }
    pub fn velocity_at(&self, r: Vec3) -> Vec3 {
        self.v + self.w.cross(r)
    }
}

/// A spring that is as stiff as the step allows.
#[derive(Clone, Copy, Debug)]
pub struct Soft {
    pub bias: f32,
    pub mass: f32,
    pub impulse: f32,
}

impl Soft {
    pub const RIGID: Soft = Soft { bias: 0.0, mass: 1.0, impulse: 0.0 };

    pub fn new(hertz: f32, damping: f32, h: f32) -> Soft {
        let omega = TAU * hertz;
        let a1 = 2.0 * damping + h * omega;
        let a2 = h * omega * a1;
        let a3 = 1.0 / (1.0 + a2);
        Soft { bias: omega / a1, mass: a2 * a3, impulse: a3 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Contact {
    normal: Vec3,
    ra: Vec3,
    rb: Vec3,
    gap: f32,
    /// Speed along the normal before the step; negative when coming together.
    approach: f32,
    mass: f32,
    pub push: f32,
    most: f32,
    /// The touching places of both surfaces, in the space of each body.
    pub place: [Vec3; 2],
}

/// Friction of all contact points of two bodies together, at their middle.
/// Friction for each point lets high stacks creep sideways, one corner at a time.
#[derive(Clone, Copy, Debug)]
struct Patch {
    normal: Vec3,
    tangents: [Vec3; 2],
    ra: Vec3,
    rb: Vec3,
    mass: [f32; 2],
    twist_mass: f32,
    /// Mean distance of the points from the middle.
    reach: f32,
    drag: [f32; 2],
    twist: f32,
    /// Where the bodies first held each other, in the space of each.
    grip: [Vec3; 2],
    /// How far the two halves of the grip have come apart.
    slip: Vec3,
    slides: bool,
}

/// All contact points of two bodies.
#[derive(Clone, Debug)]
pub struct Manifold {
    pub a: usize,
    pub b: usize,
    pub friction: f32,
    pub bounce: f32,
    /// Rolling resistance as a length.
    pub rolling: f32,
    pub first: usize,
    pub count: usize,
    /// How the second body lay in the space of the first when the points were
    /// looked for, and the normal there.
    pub seen: (Vec3, Quat),
    pub normal: Vec3,
    patch: Patch,
    roll: Vec3,
    roll_mass: Mat3,
    soft: Soft,
}

/// Fastest correction of an overlap in metres per second.
const PUSH_OUT: f32 = 3.0;
/// A grip pulled further apart than this is given up, in metres.
const GRIP: f32 = 0.02;
/// Slower impacts do not bounce.
const BOUNCE_FROM: f32 = 0.5;

fn mass_along(d: Vec3, a: &Moving, ra: Vec3, b: &Moving, rb: Vec3) -> f32 {
    let (ca, cb) = (ra.cross(d), rb.cross(d));
    1.0 / (a.inv_mass + b.inv_mass + ca.dot(a.inv_inertia * ca) + cb.dot(b.inv_inertia * cb))
}

impl Contact {
    /// `ra` and `rb` lead from the centres of the bodies to the point.
    pub fn new(p: &Point, a: &Moving, b: &Moving, [ra, rb]: [Vec3; 2], place: [Vec3; 2]) -> Contact {
        let n = p.normal;
        Contact {
            normal: n,
            ra,
            rb,
            gap: p.gap,
            approach: n.dot(b.velocity_at(rb) - a.velocity_at(ra)),
            mass: mass_along(n, a, ra, b, rb),
            push: 0.0,
            most: 0.0,
            place,
        }
    }
}

impl Manifold {
    /// `points` are the contacts of these two bodies, number `first` and on;
    /// `turn` are the rotations of the bodies.
    pub fn new(
        (a, b): (usize, usize),
        m: &[Moving],
        turn: [Quat; 2],
        first: usize,
        points: &[Contact],
        seen: (Vec3, Quat),
        (friction, bounce, rolling): (f32, f32, f32),
    ) -> Self {
        let count = points.len();
        let part = 1.0 / count as f32;
        let mean = |f: &dyn Fn(&Contact) -> Vec3| points.iter().map(f).sum::<Vec3>() * part;
        let normal = mean(&|c| c.normal).try_normalize().unwrap_or(points[0].normal);
        let (ra, rb) = (mean(&|c| c.ra), mean(&|c| c.rb));
        let (t0, t1) = normal.any_orthonormal_pair();
        let (ma, mb) = (&m[a], &m[b]);
        let patch = Patch {
            normal,
            tangents: [t0, t1],
            ra,
            rb,
            mass: [mass_along(t0, ma, ra, mb, rb), mass_along(t1, ma, ra, mb, rb)],
            twist_mass: 1.0 / normal.dot((ma.inv_inertia + mb.inv_inertia) * normal).max(1e-12),
            reach: points.iter().map(|c| c.ra.distance(ra)).sum::<f32>() * part,
            drag: [0.0; 2],
            twist: 0.0,
            grip: [turn[0].inverse() * ra, turn[1].inverse() * rb],
            slip: Vec3::ZERO,
            slides: false,
        };
        let (roll, roll_mass, soft) = (Vec3::ZERO, Mat3::ZERO, Soft::RIGID);
        Manifold {
            a,
            b,
            friction,
            bounce,
            rolling,
            first,
            count,
            seen,
            normal: turn[0].inverse() * points[0].normal,
            patch,
            roll,
            roll_mass,
            soft,
        }
    }

    /// Starts with the forces of the step before. `apart` gives the distance
    /// between the halves of a grip.
    pub fn continue_from(&mut self, old: &Manifold, apart: impl Fn([Vec3; 2]) -> Vec3) {
        let (p, o) = (&mut self.patch, &old.patch);
        self.roll = old.roll;
        let drag = o.tangents[0] * o.drag[0] + o.tangents[1] * o.drag[1];
        p.drag = p.tangents.map(|t| drag.dot(t));
        p.twist = o.twist;
        // Round bodies roll: their grip would hold them back.
        let slip = apart(o.grip);
        if self.count >= 3 && old.count >= 3 && !o.slides && slip.length_squared() < GRIP * GRIP {
            (p.grip, p.slip) = (o.grip, slip);
        }
    }

    pub fn prepare(&mut self, m: &[Moving], soft: Soft, against_fixed: Soft) {
        let (a, b) = (&m[self.a], &m[self.b]);
        self.soft = if a.inv_mass == 0.0 || b.inv_mass == 0.0 { against_fixed } else { soft };
        if self.rolling > 0.0 {
            self.roll_mass = (a.inv_inertia + b.inv_inertia).inverse();
        }
    }

    pub fn warm_start(&self, m: &mut [Moving], points: &[Contact]) {
        let f = &self.patch;
        let drag = f.tangents[0] * f.drag[0] + f.tangents[1] * f.drag[1];
        let turn = self.roll + f.normal * f.twist;
        let (mut all, mut la, mut lb) = (drag, f.ra.cross(drag) + turn, f.rb.cross(drag) + turn);
        for c in &points[self.first..self.first + self.count] {
            let p = c.normal * c.push;
            all += p;
            la += c.ra.cross(p);
            lb += c.rb.cross(p);
        }
        m[self.a].push(-all, -la);
        m[self.b].push(all, lb);
    }

    /// `h` is the length of the small step; with `correct` overlaps are pushed out.
    /// More `sweeps` over the points spread the load evenly over a face.
    pub fn solve(&mut self, m: &mut [Moving], points: &mut [Contact], h: f32, correct: bool, sweeps: u32) {
        let points = &mut points[self.first..self.first + self.count];
        let (mut a, mut b) = (m[self.a], m[self.b]);
        let pressed = points.iter().map(|c| c.push).sum::<f32>();
        if self.rolling > 0.0 {
            let old = self.roll;
            self.roll = (old - self.roll_mass * (b.w - a.w)).clamp_length_max(self.rolling * pressed);
            let l = self.roll - old;
            a.w -= a.inv_inertia * l;
            b.w += b.inv_inertia * l;
        }
        let f = &mut self.patch;
        let most = self.friction * pressed;
        if f.reach > 0.0 {
            let old = f.twist;
            let most = most * f.reach;
            f.twist = (old - f.twist_mass * (b.w - a.w).dot(f.normal)).clamp(-most, most);
            let l = f.normal * (f.twist - old);
            a.w -= a.inv_inertia * l;
            b.w += b.inv_inertia * l;
        }
        let mut v = b.velocity_at(f.rb) - a.velocity_at(f.ra);
        if correct {
            v += (f.slip + b.moved + b.turned.cross(f.rb) - a.moved - a.turned.cross(f.ra)) * self.soft.bias;
        }
        let mut drag = [0, 1].map(|i| f.drag[i] - f.mass[i] * v.dot(f.tangents[i]));
        let length = drag[0].hypot(drag[1]);
        f.slides = length > most;
        if f.slides {
            drag = drag.map(|d| d * (most / length));
        }
        let p = f.tangents[0] * (drag[0] - f.drag[0]) + f.tangents[1] * (drag[1] - f.drag[1]);
        f.drag = drag;
        a.push(-p, -f.ra.cross(p));
        b.push(p, f.rb.cross(p));

        for _ in 0..sweeps {
            for c in points.iter_mut() {
                let moved = b.moved + b.turned.cross(c.rb) - a.moved - a.turned.cross(c.ra);
                let gap = c.gap + moved.dot(c.normal);
                let (bias, soft) = if gap > 0.0 {
                    (gap / h, Soft::RIGID)
                } else if correct {
                    ((self.soft.bias * gap).max(-PUSH_OUT), self.soft)
                } else {
                    (0.0, Soft::RIGID)
                };
                let speed = (b.velocity_at(c.rb) - a.velocity_at(c.ra)).dot(c.normal);
                let change = -c.mass * soft.mass * (speed + bias) - soft.impulse * c.push;
                let new = (c.push + change).max(0.0);
                let p = c.normal * (new - c.push);
                c.push = new;
                c.most = c.most.max(new);
                a.push(-p, -c.ra.cross(p));
                b.push(p, c.rb.cross(p));
            }
        }
        m[self.a] = a;
        m[self.b] = b;
    }

    /// Takes over forces of a step that was longer by the factor `k`.
    pub fn scale(&mut self, points: &mut [Contact], k: f32) {
        points[self.first..self.first + self.count].iter_mut().for_each(|c| c.push *= k);
        self.patch.drag = self.patch.drag.map(|d| d * k);
        self.patch.twist *= k;
        self.roll *= k;
    }

    /// Force along the normal, as impulse of one small step.
    pub fn pressed(&self, points: &[Contact]) -> f32 {
        points[self.first..self.first + self.count].iter().map(|c| c.push).sum()
    }

    pub fn bounce(&self, m: &mut [Moving], points: &mut [Contact]) {
        if self.bounce <= 0.0 {
            return;
        }
        for c in &mut points[self.first..self.first + self.count] {
            if c.approach > -BOUNCE_FROM || c.most <= 0.0 {
                continue;
            }
            let speed = (m[self.b].velocity_at(c.rb) - m[self.a].velocity_at(c.ra)).dot(c.normal);
            let new = (c.push - c.mass * (speed + self.bounce * c.approach)).max(0.0);
            let p = c.normal * (new - c.push);
            c.push = new;
            m[self.a].push(-p, -c.ra.cross(p));
            m[self.b].push(p, c.rb.cross(p));
        }
    }
}
