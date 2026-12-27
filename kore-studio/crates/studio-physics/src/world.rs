//! The simulation.

use crate::body::{Body, BodyDef, Kind, Shape};
use crate::collide::{collide, on_terrain, Point, Points};
use crate::joint::Joint;
use crate::solver::{Contact, Manifold, Moving, Soft};
use crate::terrain::HeightField;
use glam::{DVec3, Mat3, Quat, Vec3};
use std::collections::BTreeSet;

/// A body that carries this many times its own weight is part of a high stack.
const HEAVY: f32 = 24.0;
/// ...when it does so for this many steps; an impact is shorter.
const HEAVY_STEPS: u32 = 60;
/// Two bodies that moved less against each other than this many metres and (half)
/// radians keep their contact points.
const SAME: (f32, f32) = (0.0005, 0.0005);
const JOINT_SWEEPS: u32 = 4;
/// Fewer pairs are not worth starting threads for.
const PAIRS_PER_THREAD: usize = 1000;
/// Contacts are looked for up to this far apart.
const MARGIN: f32 = 0.02;
/// Slower bodies may fall asleep: metres and radians per second.
const STILL: (f32, f32) = (0.03, 0.06);
const SECONDS_TO_SLEEP: f32 = 0.6;
/// A sleeping body wakes when something faster touches it.
const WAKES: f32 = 0.08;

pub struct World {
    pub gravity: Vec3,
    /// Solver steps inside each step; twice as many with joints or high stacks.
    pub substeps: u32,
    /// Bodies that rest are left out until something touches them.
    pub sleeping: bool,
    /// Number 0 is the fixed world itself: terrain and the other end of joints.
    bodies: Vec<Body>,
    joints: Vec<Joint>,
    /// Tied bodies do not collide with each other.
    tied: BTreeSet<(usize, usize)>,
    terrain: Option<HeightField>,
    /// High stacks and joints need shorter steps; see `is_heavy`.
    careful: bool,
    heavy_steps: u32,
    manifolds: Vec<Manifold>,
    points: Vec<Contact>,
    /// Pairs that did not touch, sorted.
    clear: Vec<Clear>,
}

/// Two bodies with some room between them, and how they lay when it was measured.
#[derive(Clone, Copy)]
struct Clear {
    pair: (usize, usize),
    lay: (Vec3, Quat),
    room: f32,
}

/// What the search for contacts found for one pair.
enum Found {
    Points(Points),
    Clear(Clear),
}

impl Default for World {
    fn default() -> Self {
        World::new(Vec3::new(0.0, -9.81, 0.0))
    }
}

impl World {
    pub fn new(gravity: Vec3) -> World {
        let ground = BodyDef { friction: 1.0, ..BodyDef::new(Kind::Fixed, Shape::Sphere { radius: 1.0 }, Vec3::ZERO) };
        World {
            gravity,
            substeps: 4,
            sleeping: true,
            bodies: vec![Body::new(ground)],
            joints: Vec::new(),
            tied: BTreeSet::new(),
            terrain: None,
            careful: false,
            heavy_steps: 0,
            manifolds: Vec::new(),
            points: Vec::new(),
            clear: Vec::new(),
        }
    }

    pub fn set_terrain(&mut self, field: HeightField, friction: f32) {
        self.bodies[0].friction = friction;
        self.terrain = Some(field);
    }

    pub fn add(&mut self, d: BodyDef) -> usize {
        self.bodies.push(Body::new(d));
        self.bodies.len() - 1
    }

    pub fn body(&self, i: usize) -> &Body {
        &self.bodies[i]
    }

    /// Bodies that were added, with their numbers.
    pub fn bodies(&self) -> impl Iterator<Item = (usize, &Body)> {
        self.bodies.iter().enumerate().skip(1)
    }

    /// Ties two bodies at a place in the world; `None` is the world itself.
    /// With an axis they turn around it like a door, without like a ball.
    pub fn tie(&mut self, a: usize, b: Option<usize>, at: Vec3, axis: Option<Vec3>) -> usize {
        let b = b.unwrap_or(0);
        self.joints.push(Joint::new(b, a, &self.bodies, at, axis));
        self.tied.insert((a.min(b), a.max(b)));
        self.joints.len() - 1
    }

    pub fn joint_gap(&self, joint: usize) -> f32 {
        self.joints[joint].gap(&self.bodies)
    }
    pub fn joint_lean(&self, joint: usize) -> f32 {
        self.joints[joint].lean(&self.bodies)
    }

    /// Puts a body somewhere else at once, before the first step.
    pub fn place(&mut self, i: usize, position: Vec3, rotation: Quat) {
        let b = &mut self.bodies[i];
        b.q = rotation.normalize();
        b.x = (position + b.q * b.center).as_dvec3();
    }

    /// Where a moved body is after the next step: origin of its shape.
    pub fn move_to(&mut self, i: usize, position: Vec3, rotation: Quat) {
        let b = &mut self.bodies[i];
        let q = rotation.normalize();
        b.target = Some(((position + q * b.center).as_dvec3(), q));
    }

    /// Energy of movement and height of the free bodies.
    pub fn energy(&self) -> f64 {
        let one = |b: &Body| {
            let turning = b.w.dot(b.world_inertia() * b.w);
            f64::from(b.mass * (0.5 * b.v.length_squared() - self.gravity.dot(b.x.as_vec3())) + 0.5 * turning)
        };
        self.bodies.iter().filter(|b| b.kind == Kind::Free).map(one).sum()
    }

    /// Deepest overlap in metres, from the places as they are now.
    pub fn deepest_overlap(&self) -> f32 {
        let mut points = Points::new();
        for (a, b) in self.pairs(0.0) {
            collide(&self.bodies[a], &self.bodies[b], 0.0, &mut points);
        }
        if let Some(t) = &self.terrain {
            self.bodies[1..].iter().filter(|b| b.kind == Kind::Free).for_each(|b| on_terrain(t, b, 0.0, &mut points));
        }
        points.iter().map(|p| -p.gap).fold(0.0, f32::max)
    }

    /// False when a body is at no usable place any more.
    pub fn is_finite(&self) -> bool {
        self.bodies.iter().all(|b| b.x.is_finite() && b.q.is_finite() && b.v.is_finite() && b.w.is_finite())
    }

    pub fn contact_count(&self) -> usize {
        self.points.len()
    }

    /// Pairs of bodies whose boxes touch, sorted along one axis first.
    fn pairs(&self, dt: f32) -> Vec<(usize, usize)> {
        struct Entry {
            lo: Vec3,
            hi: Vec3,
            i: usize,
        }
        let mut all: Vec<Entry> = self
            .bodies()
            .map(|(i, b)| {
                let (lo, hi) = b.bounds();
                let (go, m) = (b.v * dt, Vec3::splat(MARGIN * 0.5));
                Entry { lo: lo + go.min(Vec3::ZERO) - m, hi: hi + go.max(Vec3::ZERO) + m, i }
            })
            .collect();
        all.sort_by(|a, b| a.lo.x.total_cmp(&b.lo.x).then(a.i.cmp(&b.i)));
        let mut out = Vec::new();
        for (k, a) in all.iter().enumerate() {
            for b in all[k + 1..].iter().take_while(|b| b.lo.x <= a.hi.x) {
                if a.lo.y > b.hi.y || b.lo.y > a.hi.y || a.lo.z > b.hi.z || b.lo.z > a.hi.z {
                    continue;
                }
                let pair = (a.i.min(b.i), a.i.max(b.i));
                let free = |i: usize| self.bodies[i].kind == Kind::Free;
                if (free(pair.0) || free(pair.1)) && !self.tied.contains(&pair) {
                    out.push(pair);
                }
            }
        }
        // The order of contacts must not depend on where bodies are.
        out.sort_unstable();
        out
    }

    /// Moves everything on by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        for b in &mut self.bodies {
            if let (Kind::Moved, Some((x, q))) = (b.kind, b.target.take()) {
                b.v = (x - b.x).as_vec3() / dt;
                let mut d = q * b.q.inverse();
                if d.w < 0.0 {
                    d = -d;
                }
                b.w = d.to_scaled_axis() / dt;
            } else if b.kind == Kind::Moved {
                (b.v, b.w) = (Vec3::ZERO, Vec3::ZERO);
            }
        }
        let mut touching = self.pairs(dt);
        self.wake(&touching, dt);
        // Two bodies that both stand still have nothing to solve.
        let awake = |i: usize| self.bodies[i].kind == Kind::Free && !self.bodies[i].asleep;
        touching.retain(|(a, b)| awake(*a) || awake(*b));
        let (manifolds, points, clear) = self.find_contacts(&touching, dt);
        self.clear = clear;
        let old = (std::mem::replace(&mut self.manifolds, manifolds), std::mem::replace(&mut self.points, points));
        self.warm_from(&old.0, &old.1);
        self.solve(dt);
        if self.sleeping {
            self.sleep(dt);
        }
    }

    fn moving(&self) -> Vec<Moving> {
        self.bodies
            .iter()
            .map(|b| {
                // Sleeping bodies stand like fixed ones.
                let held = b.asleep || b.kind != Kind::Free;
                Moving {
                    v: b.v,
                    w: b.w,
                    moved: Vec3::ZERO,
                    turned: Vec3::ZERO,
                    inv_mass: if held { 0.0 } else { b.inv_mass },
                    inv_inertia: if held { Mat3::ZERO } else { b.world_inv_inertia() },
                }
            })
            .collect()
    }

    fn find_contacts(&self, touching: &[(usize, usize)], dt: f32) -> (Vec<Manifold>, Vec<Contact>, Vec<Clear>) {
        let m = self.moving();
        let mut manifolds = Vec::with_capacity(self.manifolds.len() + 64);
        let mut contacts = Vec::with_capacity(self.points.len() + 256);
        let mut found = Points::new();
        let mut add = |a: usize, b: usize, found: &[Point], seen: Option<(Vec3, Quat)>| {
            if found.is_empty() {
                return;
            }
            let (ba, bb) = (&self.bodies[a], &self.bodies[b]);
            // Rolling resistance acts at the radius of the round body.
            let rolling = (ba.rolling * ba.shape.radius()).max(bb.rolling * bb.shape.radius());
            let surface = ((ba.friction * bb.friction).sqrt(), ba.bounce.max(bb.bounce), rolling);
            let (first, back_a, back_b) = (contacts.len(), ba.q.inverse(), bb.q.inverse());
            let seen = seen.unwrap_or_else(|| lies(ba, bb));
            for p in found {
                // On terrain the point is given from the centre of the body.
                let arms = if a == 0 { [p.at + bb.x.as_vec3(), p.at] } else { [p.at, p.at - (bb.x - ba.x).as_vec3()] };
                let half = p.normal * (p.gap * 0.5);
                let places = [back_a * (arms[0] - half), back_b * (arms[1] + half)];
                contacts.push(Contact::new(p, &m[a], &m[b], arms, places));
            }
            manifolds.push(Manifold::new((a, b), &m, [ba.q, bb.q], first, &contacts[first..], seen, surface));
        };
        if let Some(t) = &self.terrain {
            for (i, b) in self.bodies().filter(|(_, b)| b.is_awake() && b.kind == Kind::Free) {
                found.clear();
                on_terrain(t, b, MARGIN + b.v.length() * dt, &mut found);
                add(0, i, &found, None);
            }
        }
        // Pairs that hardly moved keep their points; only the gaps are measured
        // again. Pairs with room between them are left out until it can be used up.
        let mut clear = Vec::new();
        let mut kept = Vec::with_capacity(touching.len());
        let mut changed = Vec::new();
        // All three lists are sorted by pair, so one walk finds what belongs together.
        let (mut olds, mut clears) = (self.manifolds.iter().peekable(), self.clear.iter().peekable());
        for pair in touching {
            while clears.next_if(|c| c.pair < *pair).is_some() {}
            while olds.next_if(|o| (o.a, o.b) < *pair).is_some() {}
            let was_clear = clears.next_if(|c| c.pair == *pair);
            let old = olds.next_if(|o| (o.a, o.b) == *pair);
            if let Some(c) = was_clear.filter(|c| self.still_clear(c, dt)) {
                clear.push(*c);
                continue;
            }
            let old = old.filter(|o| self.unmoved(o));
            kept.push((*pair, old));
            if old.is_none() {
                changed.push(*pair);
            }
        }
        let mut fresh = self.collide_all(&changed, dt).into_iter();
        for ((a, b), old) in kept {
            if let Some(old) = old {
                found.clear();
                self.measure(old, &mut found);
                add(a, b, &found, Some(old.seen));
                continue;
            }
            match fresh.next().expect("one answer for each changed pair") {
                Found::Points(points) => add(a, b, &points, None),
                Found::Clear(c) => clear.push(c),
            }
        }
        clear.sort_unstable_by_key(|c| c.pair);
        (manifolds, contacts, clear)
    }

    fn still_clear(&self, c: &Clear, dt: f32) -> bool {
        let (a, b) = (&self.bodies[c.pair.0], &self.bodies[c.pair.1]);
        let (at, turn) = lies(a, b);
        // Twice the sine of half the angle: the way of a point at distance 1.
        let turned = (turn * c.lay.1.inverse()).xyz().length() * 2.0;
        let used = at.distance(c.lay.0) + turned * b.shape.radius();
        c.room - used > MARGIN + (a.v - b.v).length() * dt
    }

    /// Both bodies still lie almost as they did when the points were found.
    fn unmoved(&self, old: &Manifold) -> bool {
        let (a, b) = (&self.bodies[old.a], &self.bodies[old.b]);
        let flat = |b: &Body| matches!(b.shape, Shape::Convex(_));
        // Only where all points share one normal.
        if old.count > 1 && !(flat(a) && flat(b)) {
            return false;
        }
        let (at, turn) = lies(a, b);
        at.distance_squared(old.seen.0) < SAME.0 * SAME.0
            && (turn * old.seen.1.inverse()).xyz().length_squared() < SAME.1 * SAME.1
    }

    fn measure(&self, old: &Manifold, out: &mut Points) {
        let (a, b) = (&self.bodies[old.a], &self.bodies[old.b]);
        let (t, normal) = ((b.x - a.x).as_vec3(), a.q * old.normal);
        for c in &self.points[old.first..old.first + old.count] {
            let (pa, pb) = (a.q * c.place[0], t + b.q * c.place[1]);
            out.push(Point { at: (pa + pb) * 0.5, normal, gap: normal.dot(pb - pa) });
        }
    }

    /// Points of all pairs in the order of the pairs. The threads only look; what
    /// they find is put together in the same order every time.
    fn collide_all(&self, touching: &[(usize, usize)], dt: f32) -> Vec<Found> {
        let find = |pairs: &[(usize, usize)]| {
            let mut out = Vec::with_capacity(pairs.len());
            for pair in pairs {
                let (a, b) = (&self.bodies[pair.0], &self.bodies[pair.1]);
                let mut points = Points::new();
                let room = collide(a, b, MARGIN + (a.v - b.v).length() * dt, &mut points);
                out.push(if points.is_empty() && room > 0.0 {
                    Found::Clear(Clear { pair: *pair, lay: lies(a, b), room })
                } else {
                    Found::Points(points)
                });
            }
            out
        };
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
        let threads = (touching.len() / PAIRS_PER_THREAD).min(cores);
        if threads < 2 {
            return find(touching);
        }
        std::thread::scope(|s| {
            let find = &find;
            let parts = touching.chunks(touching.len().div_ceil(threads));
            let running: Vec<_> = parts.map(|part| s.spawn(move || find(part))).collect();
            running.into_iter().flat_map(|t| t.join().expect("contact search does not panic")).collect()
        })
    }

    /// Contacts that were there in the last step start with their old forces.
    fn warm_from(&mut self, manifolds: &[Manifold], points: &[Contact]) {
        let mut olds = manifolds.iter().peekable();
        for m in &mut self.manifolds {
            while olds.next_if(|o| (o.a, o.b) < (m.a, m.b)).is_some() {}
            let Some(old) = olds.next_if(|o| (o.a, o.b) == (m.a, m.b)) else { continue };
            let (a, b) = (&self.bodies[m.a], &self.bodies[m.b]);
            m.continue_from(old, |[ga, gb]| (b.x - a.x).as_vec3() + b.q * gb - a.q * ga);
            let near = (b.shape.radius() * 0.15).powi(2);
            let before = &points[old.first..old.first + old.count];
            // Bit k: point k was taken over already.
            let mut taken = 0u32;
            for c in &mut self.points[m.first..m.first + m.count] {
                let mut best = (near, None);
                for (k, o) in before.iter().enumerate().filter(|(k, _)| taken & 1 << k == 0) {
                    let d = o.place[0].distance_squared(c.place[0]);
                    if d < best.0 {
                        best = (d, Some(k));
                    }
                }
                if let Some(k) = best.1 {
                    taken |= 1 << k;
                    c.push = before[k].push;
                }
            }
        }
    }

    /// From one end to the other and back, so that both ends of a chain agree.
    fn solve_joints(&mut self, m: &mut [Moving], q: &[Quat], x: &[DVec3], soft: Option<Soft>) {
        for _ in 0..JOINT_SWEEPS {
            self.joints.iter_mut().for_each(|j| j.solve(m, q, x, soft));
            self.joints.iter_mut().rev().for_each(|j| j.solve(m, q, x, soft));
        }
    }

    /// True once high stacks or joints made the steps shorter.
    pub fn is_careful(&self) -> bool {
        self.careful
    }

    /// Something carries many times its own weight.
    fn is_heavy(&self, h: f32) -> bool {
        let g = self.gravity.length() * h;
        let free = || self.bodies.iter().filter(|b| b.kind == Kind::Free).map(|b| b.mass);
        // Small stones under large ones are no high stack.
        let mean = free().sum::<f32>() / free().count().max(1) as f32;
        let mass = |i: usize| if self.bodies[i].kind == Kind::Free { self.bodies[i].mass.max(mean) } else { mean };
        // Nor is a heap that is still falling down.
        let slow = |i: usize| self.bodies[i].v.length_squared() < 0.25;
        self.manifolds
            .iter()
            .any(|m| m.pressed(&self.points) > HEAVY * g * mass(m.a).max(mass(m.b)) && slow(m.a) && slow(m.b))
    }

    fn solve(&mut self, dt: f32) {
        let mut n = self.substeps.max(1) * if self.careful { 2 } else { 1 };
        // Impacts press hard too, but not for long.
        self.heavy_steps = if !self.careful && self.is_heavy(dt / n as f32) { self.heavy_steps + 1 } else { 0 };
        if !self.careful && (!self.joints.is_empty() || self.heavy_steps >= HEAVY_STEPS) {
            // Stays on: changing back and forth would shake the stack.
            self.careful = true;
            n *= 2;
            self.manifolds.iter_mut().for_each(|m| m.scale(&mut self.points, 0.5));
            self.joints.iter_mut().for_each(|j| j.scale(0.5));
        }
        let (h, sweeps) = (dt / n as f32, if self.careful { 4 } else { 1 });
        let mut m = self.moving();
        // As stiff as the small steps allow: a soft stack bends under its weight.
        let (soft, against_fixed) = (Soft::new(0.25 / h, 10.0, h), Soft::new(0.5 / h, 10.0, h));
        let joint_soft = Soft::new(0.25 / h, 2.0, h);
        for c in &mut self.manifolds {
            c.prepare(&m, soft, against_fixed);
        }
        let mut q: Vec<Quat> = self.bodies.iter().map(|b| b.q).collect();
        let mut x: Vec<DVec3> = self.bodies.iter().map(|b| b.x).collect();
        for _ in 0..n {
            for m in m.iter_mut().filter(|m| m.inv_mass > 0.0) {
                m.v += self.gravity * h;
            }
            for (m, (b, q)) in m.iter_mut().zip(self.bodies.iter().zip(&q)).filter(|(m, _)| m.inv_mass > 0.0) {
                m.w = tumble(m.w, *q, b.inertia, h);
            }
            self.joints.iter().for_each(|j| j.warm_start(&mut m, &q));
            self.manifolds.iter().for_each(|c| c.warm_start(&mut m, &self.points));
            self.solve_joints(&mut m, &q, &x, Some(joint_soft));
            self.manifolds.iter_mut().for_each(|c| c.solve(&mut m, &mut self.points, h, true, sweeps));
            for (i, m) in m.iter_mut().enumerate() {
                m.moved += m.v * h;
                m.turned += m.w * h;
                x[i] += (m.v * h).as_dvec3();
                q[i] = (Quat::from_scaled_axis(m.w * h) * q[i]).normalize();
            }
            self.solve_joints(&mut m, &q, &x, None);
            self.manifolds.iter_mut().for_each(|c| c.solve(&mut m, &mut self.points, h, false, sweeps));
        }
        self.manifolds.iter().for_each(|c| c.bounce(&mut m, &mut self.points));
        for (i, b) in self.bodies.iter_mut().enumerate().filter(|(_, b)| b.is_awake()) {
            (b.x, b.q, b.v, b.w) = (x[i], q[i], m[i].v, m[i].w);
        }
    }

    /// Wakes sleeping bodies that something moving touches, and all that rest on them.
    fn wake(&mut self, touching: &[(usize, usize)], dt: f32) {
        if !self.bodies.iter().any(|b| b.asleep) {
            return;
        }
        let mut points = Points::new();
        let mut ties: Vec<(usize, usize)> = self.tied.iter().copied().collect();
        ties.extend(touching);
        loop {
            let mut woken = false;
            for (a, b) in &ties {
                for (sleeper, other) in [(*a, *b), (*b, *a)] {
                    let (s, o) = (&self.bodies[sleeper], &self.bodies[other]);
                    let fast = o.v.length() + o.w.length() * o.shape.radius() > WAKES;
                    // Bodies woken in this step pass it on (`still` below 0).
                    if !s.asleep || !o.is_awake() || !(fast || o.still < 0.0) {
                        continue;
                    }
                    points.clear();
                    // As far as contacts are looked for: a sleeping body stops others like a rock.
                    collide(s, o, MARGIN + o.v.length() * dt, &mut points);
                    if !points.is_empty() || self.tied.contains(&(*a, *b)) {
                        let s = &mut self.bodies[sleeper];
                        s.asleep = false;
                        s.still = -1.0;
                        woken = true;
                    }
                }
            }
            if !woken {
                break;
            }
        }
        self.bodies.iter_mut().for_each(|b| b.still = b.still.max(0.0));
    }

    /// Groups of touching bodies fall asleep together.
    fn sleep(&mut self, dt: f32) {
        fn top(group: &mut [usize], mut i: usize) -> usize {
            while group[i] != i {
                group[i] = group[group[i]];
                i = group[i];
            }
            i
        }
        let mut group: Vec<usize> = (0..self.bodies.len()).collect();
        let ties = self.manifolds.iter().map(|m| (m.a, m.b)).chain(self.joints.iter().map(|j| (j.a, j.b)));
        let mut moved = vec![false; self.bodies.len()];
        for (a, b) in ties {
            let kinds = (self.bodies[a].kind, self.bodies[b].kind);
            match kinds {
                (Kind::Free, Kind::Free) => {
                    let (a, b) = (top(&mut group, a), top(&mut group, b));
                    group[a.max(b)] = a.min(b);
                }
                // Next to a moving machine nothing sleeps.
                (Kind::Moved, _) if self.bodies[a].v != Vec3::ZERO || self.bodies[a].w != Vec3::ZERO => moved[b] = true,
                (_, Kind::Moved) if self.bodies[b].v != Vec3::ZERO || self.bodies[b].w != Vec3::ZERO => moved[a] = true,
                _ => {}
            }
        }
        let mut shortest = vec![f32::MAX; self.bodies.len()];
        for (i, b) in self.bodies.iter_mut().enumerate().skip(1) {
            if b.kind != Kind::Free || b.asleep {
                continue;
            }
            let still = b.v.length() < STILL.0 && b.w.length() < STILL.1 && !moved[i];
            b.still = if still { b.still + dt } else { 0.0 };
            let (still, t) = (b.still, top(&mut group, i));
            shortest[t] = shortest[t].min(still);
        }
        // A body in the air is not at rest, however slow it is.
        let mut held = vec![false; self.bodies.len()];
        self.manifolds.iter().for_each(|m| (held[m.a], held[m.b]) = (true, true));
        self.joints.iter().for_each(|j| (held[j.a], held[j.b]) = (true, true));
        for (i, b) in self.bodies.iter_mut().enumerate().skip(1) {
            let t = top(&mut group, i);
            if b.kind == Kind::Free && !b.asleep && held[i] && shortest[t] >= SECONDS_TO_SLEEP && shortest[t] < f32::MAX
            {
                b.asleep = true;
                (b.v, b.w) = (Vec3::ZERO, Vec3::ZERO);
            }
        }
    }
}

/// Place and turn of `b` in the space of `a`.
fn lies(a: &Body, b: &Body) -> (Vec3, Quat) {
    let back = a.q.inverse();
    (back * (b.x - a.x).as_vec3(), back * b.q)
}

/// A turning body keeps its angular momentum, not its spin. Solved backwards in
/// time (one Newton step): the forward formula makes thin bodies spin up.
fn tumble(w: Vec3, q: Quat, inertia: Mat3, h: f32) -> Vec3 {
    let own = q.inverse() * w;
    let momentum = inertia * own;
    let force = own.cross(momentum) * h;
    let skew =
        |v: Vec3| Mat3::from_cols(Vec3::new(0.0, v.z, -v.y), Vec3::new(-v.z, 0.0, v.x), Vec3::new(v.y, -v.x, 0.0));
    let slope = inertia + (skew(own) * inertia - skew(momentum)) * h;
    if force == Vec3::ZERO || slope.determinant().abs() < 1e-30 {
        return w;
    }
    q * (own - slope.inverse() * force)
}
