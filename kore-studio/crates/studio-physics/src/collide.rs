//! Contact points between two bodies.
//!
//! Normals point from the first body to the second. `gap` is negative where the
//! bodies overlap; points up to `margin` apart are reported too, so that fast
//! bodies are stopped before they pass each other.

use crate::body::{Body, Shape};
use crate::hull::Hull;
use crate::terrain::{nearest_on_triangle, HeightField};
use glam::{Mat3, Quat, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Point {
    /// From the centre of the first body (on terrain: of the only one).
    pub at: Vec3,
    pub normal: Vec3,
    pub gap: f32,
}

pub type Points = Vec<Point>;

/// Gives a distance the bodies are apart at least, when that is known and more
/// than `margin`; else 0.
pub fn collide(a: &Body, b: &Body, margin: f32, out: &mut Points) -> f32 {
    let t = (b.x - a.x).as_vec3();
    match (&a.shape, &b.shape) {
        (Shape::Convex(ha), Shape::Convex(hb)) => {
            return SCRATCH.with_borrow_mut(|s| hulls((a, ha), (b, hb), t, margin, s, out));
        }
        (Shape::Convex(h), _) => {
            let (ends, count, r) = core(b, t);
            return round_hull(a.q, h, &ends[..count], r, margin, out);
        }
        (_, Shape::Convex(h)) => {
            let (ends, count, r) = core(a, -t);
            let first = out.len();
            let room = round_hull(b.q, h, &ends[..count], r, margin, out);
            for p in &mut out[first..] {
                (p.at, p.normal) = (p.at + t, -p.normal);
            }
            return room;
        }
        _ => {
            let ((ea, na, ra), (eb, nb, rb)) = (core(a, Vec3::ZERO), core(b, t));
            rounds(&ea[..na], ra, &eb[..nb], rb, margin, out);
        }
    }
    0.0
}

/// Ends of the line inside a round body (one point for a sphere) and its radius.
fn core(b: &Body, x: Vec3) -> ([Vec3; 2], usize, f32) {
    match &b.shape {
        Shape::Capsule { radius, half } => {
            let e = b.q * Vec3::Y * *half;
            ([x - e, x + e], 2, *radius)
        }
        Shape::Sphere { radius } => ([x; 2], 1, *radius),
        Shape::Convex(h) => ([x; 2], 1, h.radius),
    }
}

fn push_round(pa: Vec3, ra: f32, pb: Vec3, rb: f32, margin: f32, out: &mut Points) {
    let d = pb - pa;
    let length = d.length();
    let gap = length - ra - rb;
    if gap <= margin {
        let normal = if length > 1e-9 { d / length } else { Vec3::Y };
        out.push(Point { at: pa + normal * (ra + gap * 0.5), normal, gap });
    }
}

fn nearest_on_segment(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let d = b - a;
    let l = d.length_squared();
    if l < 1e-12 {
        return a;
    }
    a + d * ((p - a).dot(d) / l).clamp(0.0, 1.0)
}

/// Nearest points of two segments.
fn segments(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> (Vec3, Vec3) {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.length_squared(), d2.length_squared(), d2.dot(r));
    if a < 1e-12 {
        return (p1, nearest_on_segment(p1, p2, q2));
    }
    if e < 1e-12 {
        return (nearest_on_segment(p2, p1, q1), p2);
    }
    let (b, c) = (d1.dot(d2), d1.dot(r));
    let denominator = a * e - b * b;
    let mut s = if denominator > 1e-9 * a * e { ((b * f - c * e) / denominator).clamp(0.0, 1.0) } else { 0.5 };
    let mut t = (b * s + f) / e;
    if !(0.0..=1.0).contains(&t) {
        t = t.clamp(0.0, 1.0);
        s = ((b * t - c) / a).clamp(0.0, 1.0);
    }
    (p1 + d1 * s, p2 + d2 * t)
}

fn rounds(a: &[Vec3], ra: f32, b: &[Vec3], rb: f32, margin: f32, out: &mut Points) {
    if let ([a0, a1], [b0, b1]) = (a, b) {
        let (da, db) = (*a1 - *a0, *b1 - *b0);
        if da.cross(db).length_squared() < 1e-4 * da.length_squared() * db.length_squared() {
            // Side by side: a point at both ends of the common part.
            let first = out.len();
            for p in [*a0, *a1] {
                let q = nearest_on_segment(p, *b0, *b1);
                push_round(nearest_on_segment(q, *a0, *a1), ra, q, rb, margin, out);
            }
            if out.len() == first + 2 && out[first].at.distance_squared(out[first + 1].at) < 1e-8 {
                out.pop();
            }
            return;
        }
        let (p, q) = segments(*a0, *a1, *b0, *b1);
        push_round(p, ra, q, rb, margin, out);
        return;
    }
    let (p, q) = segments(a[0], a[a.len() - 1], b[0], b[b.len() - 1]);
    push_round(p, ra, q, rb, margin, out);
}

/// Sphere (one end) or capsule (two ends) against a convex body, normals from the hull outwards.
fn round_hull(q: Quat, h: &Hull, ends: &[Vec3], r: f32, margin: f32, out: &mut Points) -> f32 {
    let rot = Mat3::from_quat(q);
    let inv = rot.transpose();
    let mut local = [Vec3::ZERO; 2];
    for (l, e) in local.iter_mut().zip(ends) {
        *l = inv * *e;
    }
    let local = &local[..ends.len()];
    let first = out.len();
    // The face the round body lies furthest from.
    let apart = |f: &crate::hull::Face| local.iter().map(|p| f.normal.dot(*p)).fold(f32::MAX, f32::min) - f.offset - r;
    let room = h.faces.iter().map(apart).fold(f32::MIN, f32::max);
    if room > margin {
        return room;
    }
    if let [p, q] = local {
        capsule_hull(h, *p, *q, r, margin, out);
    }
    if out.len() == first {
        for p in local {
            sphere_hull(h, *p, r, margin, out);
        }
    }
    for p in &mut out[first..] {
        p.at = rot * p.at;
        p.normal = rot * p.normal;
    }
    0.0
}

fn sphere_hull(h: &Hull, c: Vec3, r: f32, margin: f32, out: &mut Points) {
    let (mut best, mut face) = (f32::MIN, 0);
    for (i, f) in h.faces.iter().enumerate() {
        let s = f.normal.dot(c) - f.offset;
        if s > r + margin {
            return;
        }
        if s > best {
            (best, face) = (s, i);
        }
    }
    if best <= 1e-6 {
        // The middle is inside.
        let n = h.faces[face].normal;
        let gap = best - r;
        out.push(Point { at: c - n * (r + gap * 0.5), normal: n, gap });
        return;
    }
    let mut near = (f32::MAX, Vec3::ZERO);
    for f in h.faces.iter().filter(|f| f.normal.dot(c) - f.offset > 0.0) {
        let p = nearest_on_face(h, f, c);
        let d = p.distance_squared(c);
        if d < near.0 {
            near = (d, p);
        }
    }
    let length = near.0.sqrt();
    let gap = length - r;
    if gap <= margin {
        let n = if length > 1e-7 { (c - near.1) / length } else { h.faces[face].normal };
        out.push(Point { at: near.1 + n * (gap * 0.5), normal: n, gap });
    }
}

fn nearest_on_face(h: &Hull, f: &crate::hull::Face, c: Vec3) -> Vec3 {
    let on_plane = c - f.normal * (f.normal.dot(c) - f.offset);
    let mut outside = false;
    let mut near = (f32::MAX, on_plane);
    for (i, a) in f.corners.iter().enumerate() {
        let (a, b) = (h.vertices[*a as usize], h.vertices[f.corners[(i + 1) % f.corners.len()] as usize]);
        if (b - a).cross(f.normal).dot(on_plane - a) > 0.0 {
            outside = true;
            let p = nearest_on_segment(c, a, b);
            let d = p.distance_squared(c);
            if d < near.0 {
                near = (d, p);
            }
        }
    }
    if outside {
        near.1
    } else {
        on_plane
    }
}

/// Leaves `out` as it is when only the round ends can touch.
fn capsule_hull(h: &Hull, p: Vec3, q: Vec3, r: f32, margin: f32, out: &mut Points) {
    let (mut best, mut face) = (f32::MIN, 0);
    for (i, f) in h.faces.iter().enumerate() {
        let s = f.normal.dot(p).min(f.normal.dot(q)) - f.offset;
        if s > r + margin {
            return;
        }
        if s > best {
            (best, face) = (s, i);
        }
    }
    let d = q - p;
    let mut edge: Option<(f32, Vec3, Vec3, Vec3)> = None;
    for e in &h.edges {
        let (n1, n2) = (h.faces[e.left as usize].normal, h.faces[e.right as usize].normal);
        if n1.dot(d) * n2.dot(d) >= 0.0 {
            continue; // the line does not pass over this edge
        }
        let (a, b) = (h.vertices[e.a as usize], h.vertices[e.b as usize]);
        let Some(mut n) = (b - a).cross(d).try_normalize() else { continue };
        if n.dot(n1 + n2) < 0.0 {
            n = -n;
        }
        let s = n.dot(p - a);
        if edge.is_none_or(|(x, ..)| s > x) {
            edge = Some((s, n, a, b));
        }
    }
    if let Some((s, n, a, b)) = edge.filter(|(s, ..)| *s > best + 0.002) {
        if s > r + margin {
            return;
        }
        let (on_line, on_edge) = segments(p, q, a, b);
        // Only where the inner parts of both are nearest.
        if (on_line - on_edge).normalize_or_zero().dot(n).abs() > 0.99 || s <= 0.0 {
            let gap = s - r;
            out.push(Point { at: on_edge + n * (gap * 0.5), normal: n, gap });
        }
        return;
    }
    // Part of the line above the face.
    let f = &h.faces[face];
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (i, a) in f.corners.iter().enumerate() {
        let (a, b) = (h.vertices[*a as usize], h.vertices[f.corners[(i + 1) % f.corners.len()] as usize]);
        let side = (b - a).cross(f.normal);
        let (s0, slope) = (side.dot(p - a), side.dot(d));
        if slope.abs() < 1e-12 {
            if s0 > 0.0 {
                return;
            }
        } else if slope > 0.0 {
            t1 = t1.min(-s0 / slope);
        } else {
            t0 = t0.max(-s0 / slope);
        }
    }
    if t0 > t1 {
        return;
    }
    for t in [t0, t1] {
        let c = p + d * t;
        let gap = f.normal.dot(c) - f.offset - r;
        if gap <= margin {
            out.push(Point { at: c - f.normal * (r + gap * 0.5), normal: f.normal, gap });
        }
        if t1 - t0 < 1e-3 {
            break;
        }
    }
}

/// A hull as seen from the space of the other one.
#[derive(Default)]
struct Seen {
    vertices: Vec<Vec3>,
    normals: Vec<Vec3>,
}

impl Seen {
    fn fill(&mut self, h: &Hull, r: Mat3, t: Vec3) {
        self.vertices.clear();
        self.vertices.extend(h.vertices.iter().map(|v| r * *v + t));
        self.normals.clear();
        self.normals.extend(h.faces.iter().map(|f| r * f.normal));
    }
}

/// Memory of the last pair, so that not every pair asks for new.
#[derive(Default)]
struct Scratch {
    a: Seen,
    b: Seen,
    edges: Vec<[Vec3; 5]>,
}

thread_local! {
    static SCRATCH: std::cell::RefCell<Scratch> = std::cell::RefCell::default();
}

/// The face of `a` that lies furthest from `b`.
/// The distance alone, when that is more than `margin`.
fn best_face(a: &Hull, b: &[Vec3], margin: f32) -> Result<(f32, usize), f32> {
    let mut best = (f32::MIN, 0);
    for (i, f) in a.faces.iter().enumerate() {
        let s = b.iter().map(|v| f.normal.dot(*v)).fold(f32::MAX, f32::min) - f.offset;
        if s > margin {
            return Err(s);
        }
        if s > best.0 {
            best = (s, i);
        }
    }
    Ok(best)
}

fn hulls(
    (a, ha): (&Body, &Hull),
    (b, hb): (&Body, &Hull),
    apart: Vec3,
    margin: f32,
    scratch: &mut Scratch,
    out: &mut Points,
) -> f32 {
    let (ra, rb) = (Mat3::from_quat(a.q), Mat3::from_quat(b.q));
    let to_a = ra.transpose() * rb;
    let t = ra.transpose() * apart;
    // Balls around both first: most pairs end here.
    let distance = t.length() - ha.radius - hb.radius;
    if distance > margin {
        return distance;
    }
    // Then the faces of one against the ball of the other.
    let back = -(to_a.transpose() * t);
    let ball =
        |h: &Hull, c: Vec3, r: f32| h.faces.iter().map(|f| f.normal.dot(c) - f.offset - r).fold(f32::MIN, f32::max);
    let distance = ball(ha, t, hb.radius).max(ball(hb, back, ha.radius));
    if distance > margin {
        return distance;
    }
    let Scratch { a: sa, b: sb, edges: edges_b } = scratch;
    sb.fill(hb, to_a, t);
    let (fa_gap, fa) = match best_face(ha, &sb.vertices, margin) {
        Ok(f) => f,
        Err(distance) => return distance,
    };
    let to_b = to_a.transpose();
    sa.fill(ha, to_b, back);
    let (fb_gap, fb) = match best_face(hb, &sa.vertices, margin) {
        Ok(f) => f,
        Err(distance) => return distance,
    };

    // Everything about the edges of `b` once, in the space of `a`.
    edges_b.clear();
    edges_b.extend(hb.edges.iter().map(|e| {
        let at = sb.vertices[e.a as usize];
        let (m1, m2) = (-sb.normals[e.left as usize], -sb.normals[e.right as usize]);
        [at, sb.vertices[e.b as usize] - at, m1, m2, m2.cross(m1)]
    }));
    let mut edge: Option<(f32, Vec3, usize, usize)> = None;
    for (i, ea) in ha.edges.iter().enumerate() {
        let (n1, n2) = (ha.faces[ea.left as usize].normal, ha.faces[ea.right as usize].normal);
        let a0 = ha.vertices[ea.a as usize];
        let da = ha.vertices[ea.b as usize] - a0;
        let (out_a, cross_a) = (n1 + n2, n2.cross(n1));
        for (j, [b0, db, m1, m2, cross_b]) in edges_b.iter().enumerate() {
            // Do the arcs of both edges cross on the ball of normals?
            let (c, d) = (m1.dot(cross_a), m2.dot(cross_a));
            let (e, f) = (n1.dot(*cross_b), n2.dot(*cross_b));
            if c * d >= 0.0 || e * f >= 0.0 || c * f <= 0.0 {
                continue;
            }
            let n = da.cross(*db);
            let l = n.length();
            if l < 1e-3 * (da.length() * db.length()) {
                continue;
            }
            let mut n = n / l;
            if n.dot(out_a) < 0.0 {
                n = -n;
            }
            let s = n.dot(*b0 - a0);
            if s > margin {
                return s;
            }
            if edge.is_none_or(|(x, ..)| s > x) {
                edge = Some((s, n, i, j));
            }
        }
    }
    let first = out.len();
    let faces = fa_gap.max(fb_gap);
    if let Some((s, n, i, j)) = edge.filter(|(s, ..)| *s > faces + 0.1 * faces.abs().min(0.05) + 1e-4) {
        let (ea, eb) = (ha.edges[i], hb.edges[j]);
        let v = |k: u16| ha.vertices[k as usize];
        let w = |k: u16| sb.vertices[k as usize];
        let (p, q) = segments(v(ea.a), v(ea.b), w(eb.a), w(eb.b));
        out.push(Point { at: (p + q) * 0.5, normal: n, gap: s });
    } else if fb_gap > fa_gap + 0.1 * fa_gap.abs().min(0.05) + 1e-4 {
        face_points(hb, fb, ha, sa, margin, out);
        for p in &mut out[first..] {
            p.at = apart + rb * p.at;
            p.normal = -(rb * p.normal);
        }
        return 0.0;
    } else {
        face_points(ha, fa, hb, sb, margin, out);
    }
    for p in &mut out[first..] {
        p.at = ra * p.at;
        p.normal = ra * p.normal;
    }
    0.0
}

/// Cuts the face of `h` that looks at the reference face by the sides of that face.
fn face_points(reference: &Hull, face: usize, h: &Hull, s: &Seen, margin: f32, out: &mut Points) {
    let f = &reference.faces[face];
    let against = |n: &Vec3| n.dot(f.normal);
    let (mut incident, mut least) = (0, f32::MAX);
    for (i, n) in s.normals.iter().enumerate() {
        if against(n) < least {
            (incident, least) = (i, against(n));
        }
    }
    let mut polygon: Vec<Vec3> = h.faces[incident].corners.iter().map(|c| s.vertices[*c as usize]).collect();
    let mut next = Vec::with_capacity(polygon.len() + 4);
    for (i, a) in f.corners.iter().enumerate() {
        let a = reference.vertices[*a as usize];
        let b = reference.vertices[f.corners[(i + 1) % f.corners.len()] as usize];
        let side = (b - a).cross(f.normal);
        next.clear();
        for (k, p) in polygon.iter().enumerate() {
            let q = polygon[(k + 1) % polygon.len()];
            let (sp, sq) = (side.dot(*p - a), side.dot(q - a));
            if sp <= 0.0 {
                next.push(*p);
            }
            if (sp > 0.0) != (sq > 0.0) {
                next.push(*p + (q - *p) * (sp / (sp - sq)));
            }
        }
        std::mem::swap(&mut polygon, &mut next);
        if polygon.is_empty() {
            break;
        }
    }
    let point = |p: Vec3| {
        let gap = f.normal.dot(p) - f.offset;
        Point { at: p - f.normal * (gap * 0.5), normal: f.normal, gap }
    };
    let mut all: Points = polygon.iter().map(|p| point(*p)).filter(|p| p.gap <= margin).collect();
    if all.is_empty() {
        // Numerically missed faces: the deepest corner alone.
        let deepest = s.vertices.iter().copied().reduce(|a, b| if f.normal.dot(b) < f.normal.dot(a) { b } else { a });
        all.extend(deepest.map(point).filter(|p| p.gap <= margin));
    }
    reduce(&mut all, f.normal);
    out.append(&mut all);
}

/// Keeps the four points that hold best: the deepest, the one furthest from it
/// and the ones that span the most area on both sides.
fn reduce(all: &mut Points, n: Vec3) {
    if all.len() <= 4 {
        return;
    }
    let pick = |score: &dyn Fn(&Point) -> f32| {
        let mut best = (f32::MIN, 0);
        for (i, p) in all.iter().enumerate() {
            let s = score(p);
            if s > best.0 + 1e-9 {
                best = (s, i);
            }
        }
        best.1
    };
    let a = pick(&|p| -p.gap);
    let pa = all[a].at;
    let b = pick(&|p| p.at.distance_squared(pa));
    let d = all[b].at - pa;
    let area = |p: &Point| d.cross(p.at - pa).dot(n);
    let (c, e) = (pick(&|p| area(p)), pick(&|p| -area(p)));
    let mut keep = vec![a, b, c, e];
    keep.sort_unstable();
    keep.dedup();
    *all = keep.into_iter().map(|i| all[i]).collect();
}

/// A body on terrain; normals point up from the ground.
pub fn on_terrain(ground: &HeightField, b: &Body, margin: f32, out: &mut Points) {
    let (first, x) = (out.len(), b.x.as_vec3());
    match &b.shape {
        Shape::Convex(h) => {
            let r = Mat3::from_quat(b.q);
            for v in &h.vertices {
                let p = x + r * *v;
                let Some((height, normal)) = ground.sample(p.x, p.z) else { continue };
                let gap = (p.y - height) * normal.y;
                if gap <= margin {
                    out.push(Point { at: p - normal * (gap * 0.5), normal, gap });
                }
            }
            if out.len() > first + 4 {
                let mut own = out.split_off(first);
                reduce(&mut own, Vec3::Y);
                out.append(&mut own);
            }
        }
        _ => {
            let (ends, count, r) = core(b, x);
            for c in &ends[..count] {
                let start = out.len();
                ball_on_terrain(ground, *c, r, margin, out);
                // Neighbouring triangles of even ground give the same point.
                let mut own = out.split_off(start);
                own.sort_by(|a, b| a.gap.total_cmp(&b.gap));
                for p in own {
                    if out.len() < start + 3 && out[start..].iter().all(|o| o.normal.dot(p.normal) < 0.985) {
                        out.push(p);
                    }
                }
            }
        }
    }
    out[first..].iter_mut().for_each(|p| p.at -= x);
}

fn ball_on_terrain(ground: &HeightField, c: Vec3, r: f32, margin: f32, out: &mut Points) {
    // The middle below the ground: straight out.
    match ground.sample(c.x, c.z) {
        None => return,
        Some((height, normal)) if c.y <= height => {
            let gap = (c.y - height) * normal.y - r;
            out.push(Point { at: c - normal * (r + gap * 0.5), normal, gap });
            return;
        }
        _ => {}
    }
    ground.triangles(c, r + margin, |t| {
        let p = nearest_on_triangle(c, t);
        let d = c - p;
        let length = d.length();
        if length - r <= margin && length > 1e-7 && d.y > 0.0 {
            let gap = length - r;
            let normal = d / length;
            out.push(Point { at: p + normal * (gap * 0.5), normal, gap });
        }
    });
}
