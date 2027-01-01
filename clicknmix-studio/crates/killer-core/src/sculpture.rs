//! Sculptures: round shapes that melt into one smooth surface, as muscles under
//! a skin. The mesh is made from the distance to that surface (surface nets),
//! every vertex lies on it, and the normals come from it.

use crate::math::{Quat, Vec3};
use crate::sdf::{smooth_min, SdfShape};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum FormKind {
    /// Stretched ball: half sizes, and a turn in degrees.
    Ball { at: [f32; 3], size: [f32; 3], turn: [f32; 3] },
    /// Round limb with a thickness at each end.
    Limb { from: [f32; 3], to: [f32; 3], radius: [f32; 2] },
    /// Box: half sizes, a turn in degrees, and how round its edges are.
    Box { at: [f32; 3], size: [f32; 3], turn: [f32; 3], round: f32 },
    /// Smooth curve through points, with a thickness at each of them.
    Tube { points: Vec<[f32; 3]>, radii: Vec<f32> },
    /// Closed smooth curve in X and Y that reaches through `depth` in Z, `grow`
    /// wider on every side. A point given twice is a sharp corner.
    Outline { points: Vec<[f32; 2]>, depth: [f32; 2], grow: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormWork {
    Add,
    /// Takes its room away.
    Cut,
    /// Takes everything else away.
    Keep,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub kind: FormKind,
    /// Width of the soft change to what is there already.
    pub blend: f32,
    pub work: FormWork,
}

/// Colour on the part of the skin that lies inside some forms.
#[derive(Clone, Debug, PartialEq)]
pub struct Coat {
    /// Linear red, green, blue and how much it covers.
    pub color: [f32; 4],
    /// Width of the soft edge.
    pub soft: f32,
    pub forms: Vec<Form>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sculpture {
    /// Cells along the longest side.
    pub detail: u32,
    pub forms: Vec<Form>,
    /// Later coats lie on top.
    pub paint: Vec<Coat>,
}

pub const DETAIL: (u32, u32) = (8, 320);
pub const MAX_FORMS: usize = 400;
pub const MAX_POINTS: usize = 200;
/// Straight pieces between two points of a curve.
const CURVE: usize = 24;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SculptureMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Around the vertical axis and from bottom to top.
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    /// Colour and cover of every vertex; empty without paint.
    pub paint: Vec<[f32; 4]>,
}

/// From `b` to `c` on the smooth curve through four values.
pub(crate) fn between(a: f32, b: f32, c: f32, d: f32, t: f32) -> f32 {
    b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
}

/// Smooth curve through points (Catmull-Rom), `steps` pieces from one to the next.
pub(crate) fn curve<const N: usize>(points: &[[f32; N]], steps: usize, closed: bool) -> Vec<[f32; N]> {
    let n = points.len();
    let at = |i: isize| if closed { points[i.rem_euclid(n as isize) as usize] } else { points[i.clamp(0, n as isize - 1) as usize] };
    let spans = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(spans * steps + 1);
    for i in 0..spans as isize {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        if b == c {
            continue;
        }
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            out.push(std::array::from_fn(|k| between(a[k], b[k], c[k], d[k], t)));
        }
    }
    if !closed {
        out.push(points[n - 1]);
    }
    out
}

fn vec(v: [f32; 3]) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}

#[derive(Clone)]
enum Body {
    Plain(SdfShape),
    /// A ball with its middle and the turn back into its own space.
    Turned(SdfShape, Vec3, Quat),
    /// Pieces of a curve.
    Chain(Vec<SdfShape>),
    /// Corners of a flat shape, its depth, and how much wider it is.
    Flat(Vec<[f32; 2]>, [f32; 2], f32),
}

#[derive(Clone)]
struct Solid {
    body: Body,
    blend: f32,
    work: FormWork,
}

/// Distance to the edge of a closed flat shape, negative inside.
fn flat(corners: &[[f32; 2]], x: f32, y: f32) -> f32 {
    let (mut near, mut inside) = (f32::INFINITY, false);
    for (i, b) in corners.iter().enumerate() {
        let a = corners[(i + corners.len() - 1) % corners.len()];
        let (ex, ey, wx, wy) = (b[0] - a[0], b[1] - a[1], x - a[0], y - a[1]);
        let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey).max(1e-12)).clamp(0.0, 1.0);
        near = near.min((wx - ex * t).powi(2) + (wy - ey * t).powi(2));
        if (a[1] > y) != (b[1] > y) && x < a[0] + ex * (y - a[1]) / ey {
            inside = !inside;
        }
    }
    if inside { -near.sqrt() } else { near.sqrt() }
}

impl Solid {
    fn new(f: &Form) -> Solid {
        let limb = |from: [f32; 3], to: [f32; 3], radius: [f32; 2]| SdfShape::Capsule {
            a: vec(from),
            b: vec(to),
            radius_a: radius[0],
            radius_b: radius[1],
        };
        let body = match f.kind {
            FormKind::Limb { from, to, radius } => Body::Plain(limb(from, to, radius)),
            FormKind::Tube { ref points, ref radii } => {
                let all: Vec<[f32; 4]> = points.iter().zip(radii).map(|(p, r)| [p[0], p[1], p[2], *r]).collect();
                let thin = radii.iter().copied().fold(f32::INFINITY, f32::min);
                let piece = |w: &[[f32; 4]]| {
                    let (a, b) = (w[0], w[1]);
                    limb([a[0], a[1], a[2]], [b[0], b[1], b[2]], [a[3].max(thin), b[3].max(thin)])
                };
                Body::Chain(curve(&all, CURVE, false).windows(2).map(piece).collect())
            }
            FormKind::Outline { ref points, depth, grow } => Body::Flat(curve(points, CURVE, true), depth, grow),
            FormKind::Box { at, size, turn, round } => {
                let r = turn.map(f32::to_radians);
                let radius = round.min(size[0]).min(size[1]).min(size[2]);
                let half = vec(size) - Vec3::new(radius, radius, radius);
                let rotation = Quat::from_euler(r[0], r[1], r[2]);
                Body::Plain(SdfShape::RoundedBox { center: vec(at), half, radius, rotation })
            }
            FormKind::Ball { at, size, turn } if turn == [0.0; 3] => {
                Body::Plain(SdfShape::Ellipsoid { center: vec(at), radii: vec(size) })
            }
            FormKind::Ball { at, size, turn } => {
                let r = turn.map(f32::to_radians);
                let turn = Quat::from_euler(r[0], r[1], r[2]).conjugate();
                Body::Turned(SdfShape::Ellipsoid { center: Vec3::ZERO, radii: vec(size) }, vec(at), turn)
            }
        };
        Solid { body, blend: f.blend, work: f.work }
    }

    fn distance(&self, p: Vec3) -> f32 {
        match &self.body {
            Body::Plain(s) => s.distance(p),
            Body::Turned(s, at, turn) => s.distance(turn.rotate(p - *at)),
            Body::Chain(all) => all.iter().map(|s| s.distance(p)).fold(f32::INFINITY, f32::min),
            Body::Flat(corners, depth, grow) => {
                let side = flat(corners, p.x, p.y);
                let end = (depth[0] - p.z).max(p.z - depth[1]);
                side.max(0.0).hypot(end.max(0.0)) + side.max(end).min(0.0) - grow
            }
        }
    }

    /// The same solid for places closer than `reach` to `middle`.
    fn around(&self, middle: Vec3, reach: f32) -> Solid {
        let mut near = self.clone();
        if let Body::Chain(all) = &mut near.body {
            let far = self.distance(middle) + 2.0 * reach;
            all.retain(|s| s.distance(middle) <= far);
        }
        near
    }
}

impl Solid {
    fn join(&self, d: f32, own: f32) -> f32 {
        match self.work {
            FormWork::Cut => -smooth_min(-d, own, self.blend).0,
            FormWork::Keep => -smooth_min(-d, -own, self.blend).0,
            FormWork::Add if d.is_finite() => smooth_min(d, own, self.blend).0,
            FormWork::Add => own,
        }
    }
}

fn field(solids: &[Solid], p: Vec3) -> f32 {
    let mut d = f32::INFINITY;
    for s in solids {
        let own = s.distance(p);
        d = s.join(d, own);
    }
    d
}

fn slope(solids: &[Solid], p: Vec3, e: f32) -> Vec3 {
    let along = |v: Vec3| field(solids, p + v * e) - field(solids, p - v * e);
    Vec3::new(
        along(Vec3::new(1.0, 0.0, 0.0)),
        along(Vec3::new(0.0, 1.0, 0.0)),
        along(Vec3::new(0.0, 0.0, 1.0)),
    ) * (0.5 / e)
}

fn check_forms(forms: &[Form]) -> Result<(), String> {
    for (i, f) in forms.iter().enumerate() {
        let (places, sizes): (Vec<f32>, Vec<f32>) = match &f.kind {
            FormKind::Ball { at, size, turn } => (at.iter().chain(turn).copied().collect(), size.to_vec()),
            FormKind::Box { at, size, turn, round } => {
                if !(0.0..=1e3).contains(round) {
                    return Err(format!("form {}: round must be 0 or more", i + 1));
                }
                (at.iter().chain(turn).copied().collect(), size.to_vec())
            }
            FormKind::Limb { from, to, radius } => (from.iter().chain(to).copied().collect(), radius.to_vec()),
            FormKind::Tube { points, radii } => {
                if !(2..=MAX_POINTS).contains(&points.len()) || radii.len() != points.len() {
                    return Err(format!("form {}: a tube needs 2 to {MAX_POINTS} points and a thickness for each", i + 1));
                }
                (points.iter().flatten().copied().collect(), radii.clone())
            }
            FormKind::Outline { points, depth, grow } => {
                let mut own: Vec<[f32; 2]> = points.clone();
                own.dedup();
                if own.len() < 3 || points.len() > MAX_POINTS || depth[0] >= depth[1] || !(0.0..=1e3).contains(grow) {
                    let need = "an outline needs 3 points or more, a depth from low to high, and 0 or more to grow";
                    return Err(format!("form {}: {need}", i + 1));
                }
                (points.iter().flatten().chain(depth).copied().collect(), Vec::new())
            }
        };
        if !places.iter().all(|v| v.is_finite() && v.abs() <= 1e4) {
            return Err(format!("form {}: a place is not a usable number", i + 1));
        }
        if !sizes.iter().all(|v| (1e-3..=1e3).contains(v)) {
            return Err(format!("form {}: sizes must be 0.001 to 1000", i + 1));
        }
        if !(0.0..=1e3).contains(&f.blend) {
            return Err(format!("form {}: blend must be 0 or more", i + 1));
        }
    }
    Ok(())
}

impl Sculpture {
    pub fn check(&self) -> Result<(), String> {
        if !(DETAIL.0..=DETAIL.1).contains(&self.detail) {
            return Err(format!("detail must be {} to {}", DETAIL.0, DETAIL.1));
        }
        if self.forms.len() > MAX_FORMS {
            return Err(format!("at most {MAX_FORMS} forms"));
        }
        if self.forms.first().is_none_or(|f| f.work != FormWork::Add) {
            return Err("the first form must add something".into());
        }
        check_forms(&self.forms)?;
        for (i, c) in self.paint.iter().enumerate() {
            let fail = |m: &str| Err(format!("paint {}: {m}", i + 1));
            if !c.color.iter().all(|v| (0.0..=1.0).contains(v)) {
                return fail("a colour is made of numbers from 0 to 1");
            }
            if !(0.0..=1e3).contains(&c.soft) {
                return fail("soft must be 0 or more");
            }
            if c.forms.len() > MAX_FORMS || c.forms.first().is_none_or(|f| f.work != FormWork::Add) {
                return fail("the first form must add something");
            }
            check_forms(&c.forms).or_else(|m| fail(&m))?;
        }
        Ok(())
    }

    /// Box around everything that is added.
    fn bounds(&self) -> (Vec3, Vec3) {
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for f in self.forms.iter().filter(|f| f.work == FormWork::Add) {
            let (ends, reach): (Vec<[f32; 3]>, [f32; 3]) = match &f.kind {
                FormKind::Ball { at, size, turn: [0.0, 0.0, 0.0] } => (vec![*at], *size),
                FormKind::Ball { at, size, .. } => (vec![*at], [size[0].max(size[1]).max(size[2]); 3]),
                FormKind::Box { at, size, .. } => (vec![*at], [vec(*size).length(); 3]),
                FormKind::Limb { from, to, radius } => (vec![*from, *to], [radius[0].max(radius[1]); 3]),
                FormKind::Tube { points, radii } => {
                    // Thickness can swing over its largest value, as the curve does.
                    let thick = curve(&radii.iter().map(|r| [*r]).collect::<Vec<_>>(), CURVE, false);
                    (curve(points, CURVE, false), [thick.iter().map(|r| r[0]).fold(0.0, f32::max); 3])
                }
                FormKind::Outline { points, depth, grow } => {
                    let ends = curve(points, CURVE, true).iter().flat_map(|p| depth.map(|z| [p[0], p[1], z])).collect();
                    (ends, [*grow; 3])
                }
            };
            for p in ends {
                for i in 0..3 {
                    // A soft joint swells by a quarter of its width.
                    lo[i] = lo[i].min(p[i] - reach[i] - f.blend * 0.25);
                    hi[i] = hi[i].max(p[i] + reach[i] + f.blend * 0.25);
                }
            }
        }
        (vec(lo), vec(hi))
    }

    pub fn mesh(&self) -> SculptureMesh {
        const BLOCK: usize = 8;
        let solids: Vec<Solid> = self.forms.iter().map(Solid::new).collect();
        let (lo, hi) = self.bounds();
        let size = hi - lo;
        let step = size.x.max(size.y).max(size.z) / self.detail as f32;
        // Two cells of air on every side.
        let start = lo - Vec3::new(step, step, step) * 2.0;
        let cells = [size.x, size.y, size.z].map(|s| (s / step).ceil() as usize + 4);
        let blocks = cells.map(|c| c.div_ceil(BLOCK));
        let place = |x: usize, y: usize, z: usize| start + Vec3::new(x as f32, y as f32, z as f32) * step;

        // Only blocks that the surface can pass through are looked at closely.
        let half = BLOCK as f32 * 0.5;
        let reach = half * step * 3f32.sqrt();
        const N: usize = BLOCK + 1;
        let layer = |bz: usize| {
            let mut made = Layer::default();
            let mut values = [0f32; N * N * N];
            for by in 0..blocks[1] {
                for bx in 0..blocks[0] {
                    let corner = [bx * BLOCK, by * BLOCK, bz * BLOCK];
                    let middle = place(corner[0], corner[1], corner[2]) + Vec3::new(half, half, half) * step;
                    let near = nearby(&solids, middle, reach);
                    if near.is_empty() {
                        continue;
                    }
                    for z in 0..N {
                        for y in 0..N {
                            for x in 0..N {
                                values[(z * N + y) * N + x] =
                                    field(&near, place(corner[0] + x, corner[1] + y, corner[2] + z));
                            }
                        }
                    }
                    for z in 0..BLOCK {
                        for y in 0..BLOCK {
                            for x in 0..BLOCK {
                                let at = |i: usize| {
                                    values[((z + (i >> 2)) * N + y + (i >> 1 & 1)) * N + x + (i & 1)]
                                };
                                let cell = [corner[0] + x, corner[1] + y, corner[2] + z];
                                for axis in 0..3 {
                                    if (at(0) < 0.0) != (at(1 << axis) < 0.0) {
                                        made.quads.push((cell, axis, at(0) < 0.0));
                                    }
                                }
                                let inside = (0..8).filter(|i| at(*i) < 0.0).count();
                                if inside == 0 || inside == 8 {
                                    continue;
                                }
                                let (mut sum, mut n) = (Vec3::ZERO, 0.0);
                                for i in 0..8usize {
                                    for axis in 0..3 {
                                        let j = i | 1 << axis;
                                        if j != i && (at(i) < 0.0) != (at(j) < 0.0) {
                                            let t = at(i) / (at(i) - at(j));
                                            let p = |k: usize| place(cell[0] + (k & 1), cell[1] + (k >> 1 & 1), cell[2] + (k >> 2));
                                            sum = sum + p(i).lerp(p(j), t);
                                            n += 1.0;
                                        }
                                    }
                                }
                                let mut p = sum * (1.0 / n);
                                // Onto the surface itself, but not out of the cell's neighbourhood.
                                let first = p;
                                for _ in 0..3 {
                                    let g = slope(&near, p, step * 0.2);
                                    let l = g.dot(g);
                                    if l < 1e-6 {
                                        break;
                                    }
                                    p = p - g * (field(&near, p) / l);
                                }
                                if (p - first).length() > step {
                                    p = first;
                                }
                                let g = slope(&near, p, step * 0.35);
                                let normal = if g.length() > 1e-6 { g.normalize() } else { Vec3::new(0.0, 1.0, 0.0) };
                                made.cells.push(cell);
                                made.positions.push([p.x, p.y, p.z]);
                                made.normals.push([normal.x, normal.y, normal.z]);
                            }
                        }
                    }
                }
            }
            made
        };
        let mut ids: HashMap<[usize; 3], u32> = HashMap::new();
        let mut out = SculptureMesh::default();
        let mut quads = Vec::new();
        // In the order of the layers, so the mesh does not depend on the number of cores.
        for l in on_all_cores(blocks[2], layer) {
            ids.extend(l.cells.iter().enumerate().map(|(i, c)| (*c, (out.positions.len() + i) as u32)));
            out.positions.extend(l.positions);
            out.normals.extend(l.normals);
            quads.extend(l.quads);
        }
        for (cell, axis, inside) in quads {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let around = [(1, 1), (0, 1), (0, 0), (1, 0)].map(|(a, b)| {
                let mut c = cell;
                c[u] = c[u].checked_sub(a)?;
                c[v] = c[v].checked_sub(b)?;
                ids.get(&c).copied()
            });
            let [Some(a), Some(b), Some(c), Some(d)] = around else { continue };
            let [a, b, c, d] = if inside { [a, b, c, d] } else { [a, d, c, b] };
            // The shorter diagonal keeps round shapes round.
            let way = |i: u32, j: u32| (vec(out.positions[i as usize]) - vec(out.positions[j as usize])).length();
            if way(a, c) <= way(b, d) {
                out.indices.extend([a, b, c, a, c, d]);
            } else {
                out.indices.extend([a, b, d, b, c, d]);
            }
        }
        let (middle, along) = self.forms.first().map_or((Vec3::ZERO, Vec3::ZERO), |f| match &f.kind {
            FormKind::Ball { at, .. } | FormKind::Box { at, .. } => (vec(*at), Vec3::ZERO),
            FormKind::Limb { from, to, .. } => (vec(*from).lerp(vec(*to), 0.5), vec(*to) - vec(*from)),
            FormKind::Tube { .. } | FormKind::Outline { .. } => ((lo + hi) * 0.5, Vec3::ZERO),
        });
        let up = Vec3::new(0.0, 1.0, 0.0);
        let along = if along.length() < 1e-6 { up } else { along.normalize() };
        out.wrap(middle, if along.y < 0.0 { along * -1.0 } else { along });
        self.color(&mut out);
        out
    }

    fn color(&self, m: &mut SculptureMesh) {
        if self.paint.is_empty() {
            return;
        }
        m.paint = vec![[0.0; 4]; m.positions.len()];
        for c in &self.paint {
            let solids: Vec<Solid> = c.forms.iter().map(Solid::new).collect();
            const STRIP: usize = 4096;
            let strip = |i: usize| {
                let end = m.positions.len().min((i + 1) * STRIP);
                m.positions[i * STRIP..end].iter().map(|p| field(&solids, vec(*p))).collect::<Vec<_>>()
            };
            let away = on_all_cores(m.positions.len().div_ceil(STRIP), strip);
            for (away, under) in away.iter().flatten().zip(&mut m.paint) {
                let t = (0.5 - away / c.soft.max(1e-5)).clamp(0.0, 1.0);
                let cover = c.color[3] * t * t * (3.0 - 2.0 * t);
                let all = cover + under[3] * (1.0 - cover);
                if all > 0.0 {
                    for (under, new) in under.iter_mut().zip(&c.color[..3]) {
                        *under += (new - *under) * (cover / all);
                    }
                    under[3] = all;
                }
            }
        }
    }
}

/// What one slice of the grid adds to the mesh.
#[derive(Default)]
struct Layer {
    cells: Vec<[usize; 3]>,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    /// Edges of the grid that the surface crosses: cell, direction, start inside.
    quads: Vec<([usize; 3], usize, bool)>,
}

/// `work(0)`, `work(1)`, ... done side by side, in order.
fn on_all_cores<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()).min(count);
    let mut all: Vec<(usize, T)> = std::thread::scope(|s| {
        let take = || {
            let mut own = Vec::new();
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= count {
                    return own;
                }
                own.push((i, work(i)));
            }
        };
        let threads: Vec<_> = (0..cores).map(|_| s.spawn(take)).collect();
        threads.into_iter().flat_map(|t| t.join().expect("the work does not panic")).collect()
    });
    all.sort_by_key(|(i, _)| *i);
    all.into_iter().map(|(_, t)| t).collect()
}

/// Solids that count in a ball of this size; none if the surface is not there.
fn nearby(solids: &[Solid], middle: Vec3, reach: f32) -> Vec<Solid> {
    // Stretched balls give their distance too small or too large by their
    // proportions, so the check is generous.
    let d = field(solids, middle);
    if d.abs() > reach * 4.0 {
        return Vec::new();
    }
    let counts = |s: &Solid| s.work == FormWork::Keep || s.distance(middle) < reach * 4.0 + s.blend + d.abs();
    solids.iter().filter(|s| counts(s)).map(|s| s.around(middle, reach * 2.0)).collect()
}

impl SculptureMesh {
    /// Gives every vertex its place around the axis `up` through `middle` and its
    /// height along it. Triangles across the back get vertices of their own, so
    /// that a pattern does not run backwards there.
    fn wrap(&mut self, middle: Vec3, up: Vec3) {
        use std::f32::consts::TAU;
        // The shortest turn that stands `up` upright.
        let turn = Quat { x: -up.z, y: 0.0, z: up.x, w: 1.0 + up.y };
        let l = (turn.x * turn.x + turn.z * turn.z + turn.w * turn.w).sqrt();
        let turn = Quat { x: turn.x / l, y: 0.0, z: turn.z / l, w: turn.w / l };
        let own: Vec<Vec3> = self.positions.iter().map(|p| turn.rotate(vec(*p) - middle)).collect();
        let (low, high) = own.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| (a.min(p.y), b.max(p.y)));
        for p in own {
            // 0 is at the back, 0.5 in front (+Z).
            let u = p.x.atan2(p.z) / TAU + 0.5;
            self.uvs.push([u.clamp(0.0, 1.0), ((p.y - low) / (high - low).max(1e-6)).clamp(0.0, 1.0)]);
        }
        let mut twins: HashMap<u32, u32> = HashMap::new();
        for t in self.indices.chunks_exact_mut(3) {
            let u = [t[0], t[1], t[2]].map(|i| self.uvs[i as usize][0]);
            let (lo, hi) = (u[0].min(u[1]).min(u[2]), u[0].max(u[1]).max(u[2]));
            if hi - lo <= 0.5 {
                continue;
            }
            for (i, u) in t.iter_mut().zip(u) {
                if u < 0.5 {
                    *i = *twins.entry(*i).or_insert_with(|| {
                        let old = *i as usize;
                        self.positions.push(self.positions[old]);
                        self.normals.push(self.normals[old]);
                        self.uvs.push([u + 1.0, self.uvs[old][1]]);
                        self.positions.len() as u32 - 1
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ball(at: [f32; 3], size: [f32; 3], blend: f32) -> Form {
        Form { kind: FormKind::Ball { at, size, turn: [0.0; 3] }, blend, work: FormWork::Add }
    }

    fn limb(from: [f32; 3], to: [f32; 3], radius: [f32; 2], blend: f32) -> Form {
        Form { kind: FormKind::Limb { from, to, radius }, blend, work: FormWork::Add }
    }

    fn arm(detail: u32) -> Sculpture {
        let forms = vec![
            limb([0.0, 0.0, 0.0], [0.6, -0.3, 0.0], [0.16, 0.12], 0.0),
            Form { kind: FormKind::Ball { at: [0.3, -0.06, 0.05], size: [0.2, 0.13, 0.13], turn: [0.0, 0.0, -27.0] }, blend: 0.08, work: FormWork::Add },
            limb([0.6, -0.3, 0.0], [0.9, 0.1, 0.1], [0.12, 0.08], 0.06),
            Form { kind: FormKind::Ball { at: [0.95, 0.17, 0.1], size: [0.05; 3], turn: [0.0; 3] }, blend: 0.02, work: FormWork::Cut },
        ];
        Sculpture { detail, forms, paint: Vec::new() }
    }

    /// Every edge, by place, belongs to two triangles that run through it in
    /// opposite directions: no hole, no fold, outside is outside.
    fn closed(m: &SculptureMesh) {
        let place = |i: u32| m.positions[i as usize].map(|v| v.to_bits());
        let mut edges: HashMap<([u32; 3], [u32; 3]), i32> = HashMap::new();
        for t in m.indices.chunks_exact(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (a, b) = (place(a), place(b));
                *edges.entry(if a < b { (a, b) } else { (b, a) }).or_default() += if a < b { 1 } else { -1 };
            }
        }
        let open = edges.values().filter(|n| **n != 0).count();
        assert!(open == 0, "{open} of {} edges are open", edges.len());
    }

    fn volume(m: &SculptureMesh) -> f32 {
        let p = |i: u32| vec(m.positions[i as usize]);
        m.indices.chunks_exact(3).map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2]))) / 6.0).sum()
    }

    #[test]
    fn a_ball_is_a_ball() {
        let s = Sculpture { detail: 48, forms: vec![ball([1.0, 2.0, 3.0], [0.5; 3], 0.0)], paint: Vec::new() };
        s.check().unwrap();
        let m = s.mesh();
        closed(&m);
        for (p, n) in m.positions.iter().zip(&m.normals) {
            let out = vec(*p) - Vec3::new(1.0, 2.0, 3.0);
            assert!((out.length() - 0.5).abs() < 1e-3, "{}", out.length());
            assert!(out.normalize().dot(vec(*n)) > 0.999);
        }
        let want = 4.0 / 3.0 * std::f32::consts::PI * 0.125;
        assert!((volume(&m) / want - 1.0).abs() < 0.01, "{} of {want}", volume(&m));
    }

    #[test]
    fn muscles_melt_into_one_closed_skin() {
        for detail in [24, 60, 120] {
            let m = arm(detail).mesh();
            closed(&m);
            assert!(volume(&m) > 0.05);
            // One piece: from any vertex all others are reached.
            let mut root: Vec<usize> = (0..m.positions.len()).collect();
            fn find(r: &mut [usize], mut i: usize) -> usize {
                while r[i] != i {
                    r[i] = r[r[i]];
                    i = r[i];
                }
                i
            }
            let mut first: HashMap<[u32; 3], usize> = HashMap::new();
            for (i, p) in m.positions.iter().enumerate() {
                let twin = *first.entry(p.map(f32::to_bits)).or_insert(i);
                let (a, b) = (find(&mut root, i), find(&mut root, twin));
                root[a] = b;
            }
            for t in m.indices.chunks_exact(3) {
                for j in 1..3 {
                    let (a, b) = (find(&mut root, t[0] as usize), find(&mut root, t[j] as usize));
                    root[a] = b;
                }
            }
            let one = find(&mut root, 0);
            assert!((0..root.len()).all(|i| find(&mut root, i) == one), "more than one piece at {detail}");
        }
    }

    #[test]
    fn a_soft_joint_is_smoother_than_a_hard_one() {
        let sharpest = |blend: f32| {
            let forms = vec![ball([-0.3, 0.0, 0.0], [0.4; 3], 0.0), ball([0.3, 0.0, 0.0], [0.4; 3], blend)];
            let m = Sculpture { detail: 64, forms, paint: Vec::new() }.mesh();
            m.indices.chunks_exact(3).map(|t| vec(m.normals[t[0] as usize]).dot(vec(m.normals[t[1] as usize]))).fold(1.0, f32::min)
        };
        let (hard, soft) = (sharpest(0.0), sharpest(0.3));
        assert!(hard < 0.5 && soft > 0.95, "hard {hard}, soft {soft}");
    }

    #[test]
    fn cut_and_keep_do_what_they_say() {
        let body = ball([0.0; 3], [0.5; 3], 0.0);
        let front = FormKind::Box { at: [0.0, 0.0, 0.5], size: [1.0, 1.0, 0.5], turn: [0.0; 3], round: 0.0 };
        for (work, want) in [(FormWork::Cut, -1.0), (FormWork::Keep, 1.0)] {
            let m = Sculpture { detail: 40, forms: vec![body.clone(), Form { kind: front.clone(), blend: 0.0, work }], paint: Vec::new() }.mesh();
            closed(&m);
            assert!(m.positions.iter().all(|p| p[2] * want > -0.02));
            let half = 2.0 / 3.0 * std::f32::consts::PI * 0.125;
            assert!((volume(&m) / half - 1.0).abs() < 0.03, "{work:?}: {} of {half}", volume(&m));
        }
    }

    #[test]
    fn tubes_run_through_their_points() {
        let points = vec![[0.0, 0.0, 0.0], [0.3, 0.4, 0.0], [0.8, 0.3, 0.2], [0.9, -0.2, 0.1]];
        let tube = FormKind::Tube { points: points.clone(), radii: vec![0.08, 0.05, 0.05, 0.03] };
        let s = Sculpture { detail: 90, forms: vec![Form { kind: tube, blend: 0.0, work: FormWork::Add }], paint: Vec::new() };
        s.check().unwrap();
        let m = s.mesh();
        closed(&m);
        for (p, r) in points[1..3].iter().zip([0.05, 0.05]) {
            let near = m.positions.iter().map(|q| (vec(*q) - vec(*p)).length()).fold(f32::INFINITY, f32::min);
            assert!((near - r).abs() < 0.006, "{near} at {p:?}");
        }
    }

    #[test]
    fn paint_lies_where_its_forms_are() {
        let square = vec![[-0.2, -0.2], [-0.2, -0.2], [0.2, -0.2], [0.2, -0.2], [0.2, 0.2], [0.2, 0.2], [-0.2, 0.2], [-0.2, 0.2]];
        let front = Form { kind: FormKind::Outline { points: square, depth: [0.0, 2.0], grow: 0.0 }, blend: 0.0, work: FormWork::Add };
        let coat = Coat { color: [0.8, 0.1, 0.1, 1.0], soft: 0.02, forms: vec![front] };
        let s = Sculpture { detail: 60, forms: vec![ball([0.0; 3], [0.5; 3], 0.0)], paint: vec![coat] };
        s.check().unwrap();
        let m = s.mesh();
        assert_eq!(m.paint.len(), m.positions.len());
        for (p, c) in m.positions.iter().zip(&m.paint) {
            let out = (p[0].abs() - 0.2).max(p[1].abs() - 0.2).max(-p[2]);
            if out < -0.011 {
                assert_eq!(*c, [0.8, 0.1, 0.1, 1.0]);
            } else if out > 0.011 {
                assert_eq!(c[3], 0.0, "{p:?}");
            }
        }
        assert!(m.paint.iter().any(|c| c[3] > 0.1 && c[3] < 0.9));
    }

    #[test]
    fn patterns_do_not_run_backwards_behind() {
        let m = arm(50).mesh();
        let m2 = Sculpture { detail: 40, forms: vec![ball([0.0; 3], [0.5; 3], 0.0)], paint: Vec::new() }.mesh();
        let limb = Vec3::new(0.6, -0.3, 0.0).normalize();
        for (m, x, z, along) in [(m, 0.0, 0.0, limb), (m2, 0.0, 0.0, Vec3::new(0.0, 1.0, 0.0))] {
            for t in m.indices.chunks_exact(3) {
                // Right at the axis a triangle can lie around it.
                let axis = vec([x, 0.0, z]);
                if t.iter().any(|i| (vec(m.positions[*i as usize]) - axis).cross(along).length() < 0.08) {
                    continue;
                }
                let u = [t[0], t[1], t[2]].map(|i| m.uvs[i as usize][0]);
                let wide = u[0].max(u[1]).max(u[2]) - u[0].min(u[1]).min(u[2]);
                assert!(wide <= 0.5, "{u:?}");
            }
        }
    }

    #[test]
    fn mistakes_are_explained() {
        let ok = ball([0.0; 3], [1.0; 3], 0.0);
        let e = |detail, forms| Sculpture { detail, forms, paint: Vec::new() }.check().unwrap_err();
        assert!(e(2, vec![ok.clone()]).contains("detail"));
        assert!(e(50, vec![]).contains("first form"));
        assert!(e(50, vec![Form { work: FormWork::Cut, ..ok.clone() }]).contains("first form"));
        assert!(e(50, vec![ok.clone(), ball([0.0; 3], [1.0, 0.0, 1.0], 0.0)]).contains("form 2: sizes"));
        assert!(e(50, vec![ok.clone(), ball([f32::NAN, 0.0, 0.0], [1.0; 3], 0.0)]).contains("form 2: a place"));
        assert!(e(50, vec![ok, ball([0.0; 3], [1.0; 3], -1.0)]).contains("form 2: blend"));
    }
}
