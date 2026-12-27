//! Physics into keys: runs a simulation once and writes how every body moved
//! into an ordinary clip.

use crate::terrain::ground;
use crate::{props, scatter};
use killer_core::timeline::{self, Clip, Ease, Key, Play, Property, Shot};
use killer_core::world::{Body, BodyKind, Collider};
use std::collections::BTreeMap;
use std::sync::Arc;
use studio_core::animation::{on_node, pose};
use studio_core::glam::{Mat4, Quat, Vec3};
use studio_core::{Aabb, Command, MeshSource, NodeId, NodeKind, Primitive, Project};
use studio_physics::{BodyDef, Hull, Kind, Shape, World};

/// Largest error of a key that is left out: metres and radians.
const FITS: (f32, f32) = (0.0005, 0.0008);
/// Friction of terrain.
const GROUND: f32 = 0.9;

/// A finished simulation.
#[derive(Clone, Debug, PartialEq)]
pub struct Baked {
    pub name: String,
    pub clip: Clip,
    pub bodies: usize,
    pub keys: usize,
    /// Deepest overlap at the end, in metres.
    pub overlap: f32,
}

impl Baked {
    pub fn command(&self) -> Command {
        Command::PutClip { name: self.name.clone(), to: Some(Box::new(self.clip.clone())) }
    }
}

struct Mover {
    node: NodeId,
    body: usize,
    /// Middle of the collider from the node, in the node's turned space.
    offset: Vec3,
    /// From the world into the space of the node's parent.
    into_parent: Mat4,
    parent_turn: Quat,
    places: Vec<(f32, Vec3, Quat)>,
}

/// Runs the simulation `name` of a project. Nothing is changed; the caller runs
/// [`Baked::command`].
pub fn bake(p: &Project, name: &str) -> Result<Baked, String> {
    let mut b = bake_exact(p, name)?;
    b.clip.tracks.iter_mut().for_each(|(id, keys)| *keys = thin(id.property, keys));
    b.keys = b.clip.tracks.values().map(Vec::len).sum();
    Ok(b)
}

/// The same with a key at every frame.
pub fn bake_exact(p: &Project, name: &str) -> Result<Baked, String> {
    let w = p.world();
    let s = w.simulations.get(name).ok_or_else(|| format!("there is no simulation {name:?}"))?;
    let mut world = World::new(Vec3::NEG_Y * s.gravity);
    world.substeps = s.substeps;
    if let Some(t) = &w.terrain {
        world.set_terrain(ground(t).field.clone(), GROUND);
    }
    for q in w.props.iter().filter(|q| q.solid) {
        let (b, t) = (props::prop(&q.prop, q.variant).bounds, scatter::stand(w.terrain.as_ref(), q));
        if !b.is_empty() {
            let shape = Shape::cuboid((b.max - b.min) * 0.5 * t.scale);
            let at = t.translation + t.rotation * (b.center() * t.scale);
            world.add(BodyDef { rotation: t.rotation, ..BodyDef::new(Kind::Fixed, shape, at) });
        }
    }
    let mut movers = Vec::new();
    let mut numbers = BTreeMap::new();
    for (id, b) in &w.bodies {
        let node = NodeId(*id);
        let mut above = p.scene().get(node).and_then(|n| n.parent);
        while let Some(a) = above {
            if w.bodies.contains_key(&a.0) {
                return Err(format!("node {id} and node {} above it both have a body", a.0));
            }
            above = p.scene().get(a).and_then(|n| n.parent);
        }
        let (scale, turn, at) = p.scene().world(node).to_scale_rotation_translation();
        let (shape, offset) = collider(p, node, b.collider, scale)?;
        let parent = p.scene().parent_world(node);
        let body = world.add(definition(b, shape, at + turn * offset, turn));
        numbers.insert(*id, body);
        movers.push(Mover {
            node,
            body,
            offset,
            into_parent: parent.inverse(),
            parent_turn: parent.to_scale_rotation_translation().1,
            places: vec![(0.0, at, turn)],
        });
    }
    for c in &w.constraints {
        let second = c.second.map(|s| numbers[&s]);
        world.tie(numbers[&c.first], second, Vec3::from(c.at), c.axis.map(Vec3::from));
    }

    let fps = p.settings().fps;
    let frames = ((s.seconds * fps as f32).round() as u32).max(1);
    let steps = s.rate.div_ceil(fps).max(1);
    let dt = 1.0 / (fps * steps) as f32;
    let follow = s.follow.as_ref().map(|clip| Shot { plays: vec![Play::new(clip.clone())], ..Shot::new(s.seconds) });
    let moved: Vec<(NodeId, usize, Vec3)> = movers
        .iter()
        .filter(|m| w.bodies[&m.node.0].kind == BodyKind::Moved)
        .map(|m| (m.node, m.body, m.offset))
        .collect();
    if let Some(shot) = follow.as_ref().filter(|_| !moved.is_empty()) {
        // They start where the clip has them, not where they stand in the scene.
        let start = pose(p, shot, 0.0);
        for (node, body, offset) in &moved {
            let (_, turn, at) = start.scene().world(*node).to_scale_rotation_translation();
            world.place(*body, at + turn * *offset, turn);
        }
    }
    for frame in 1..=frames {
        for step in 1..=steps {
            if let Some(shot) = follow.as_ref().filter(|_| !moved.is_empty()) {
                let t = ((frame - 1) * steps + step) as f32 * dt;
                let posed = pose(p, shot, t);
                for (node, body, offset) in &moved {
                    let (_, turn, at) = posed.scene().world(*node).to_scale_rotation_translation();
                    world.move_to(*body, at + turn * *offset, turn);
                }
            }
            world.step(dt);
        }
        if !world.is_finite() {
            return Err(format!("simulate {name:?}: a body flew away to no usable place"));
        }
        for m in &mut movers {
            let b = world.body(m.body);
            m.places.push((frame as f32 / fps as f32, b.position() - b.rotation() * m.offset, b.rotation()));
        }
    }

    let mut clip = Clip { seconds: s.seconds, ..Clip::default() };
    for m in movers.iter().filter(|m| w.bodies[&m.node.0].kind == BodyKind::Free) {
        let mut last = Quat::IDENTITY;
        let (mut at, mut turned) = (Vec::new(), Vec::new());
        for (time, place, turn) in &m.places {
            let local = m.into_parent.transform_point3(*place);
            let mut turn = (m.parent_turn.inverse() * *turn).normalize();
            // Of the two ways to write a turn the one near the last key.
            if turn.dot(last) < 0.0 {
                turn = -turn;
            }
            last = turn;
            let key = |value| Key { time: *time, value, ease: Ease::Linear };
            at.push(key(timeline::vector(local.to_array())));
            turned.push(key(turn.to_array()));
        }
        clip.tracks.insert(on_node(m.node, Property::Position), at);
        clip.tracks.insert(on_node(m.node, Property::Rotation), turned);
    }
    let keys = clip.tracks.values().map(Vec::len).sum();
    Ok(Baked { name: name.into(), clip, bodies: movers.len(), keys, overlap: world.deepest_overlap() })
}

/// Runs every simulation whose clip is still empty; one that follows another
/// comes after it.
pub fn bake_missing(p: &Project) -> Result<Vec<Baked>, String> {
    let mut p = p.clone();
    let mut out = Vec::new();
    loop {
        let empty = |p: &Project, n: &str| p.timeline().clips.get(n).is_some_and(|c| c.tracks.is_empty());
        let open: Vec<String> = p.world().simulations.keys().filter(|n| empty(&p, n)).cloned().collect();
        let done = |b: &Vec<Baked>, n: &String| b.iter().any(|b| b.name == *n);
        let mut left = open.iter().filter(|n| !done(&out, n)).peekable();
        if left.peek().is_none() {
            return Ok(out);
        }
        let ready = |n: &&String| {
            let follow = p.world().simulations[*n].follow.as_ref();
            !follow.is_some_and(|f| open.contains(f) && !done(&out, f))
        };
        let Some(name) = left.find(ready) else { return Err("simulations follow each other in a circle".into()) };
        let baked = bake(&p, name)?;
        baked.command().apply(&mut p).map_err(|e| e.to_string())?;
        out.push(baked);
    }
}

fn definition(b: &Body, shape: Shape, position: Vec3, rotation: Quat) -> BodyDef {
    BodyDef {
        kind: match b.kind {
            BodyKind::Free => Kind::Free,
            BodyKind::Fixed => Kind::Fixed,
            BodyKind::Moved => Kind::Moved,
        },
        shape,
        position,
        rotation,
        velocity: Vec3::from(b.velocity),
        spin: Vec3::from(b.spin),
        density: b.density,
        friction: b.friction,
        bounce: b.bounce,
        rolling: b.rolling,
        asleep: b.asleep,
    }
}

/// Points and box of everything the node shows, in the node's own space.
fn points(p: &Project, node: NodeId) -> (Vec<Vec3>, Aabb) {
    let back = p.scene().world(node).inverse();
    let (mut out, mut bounds) = (Vec::new(), Aabb::EMPTY);
    for id in p.scene().descendants(node) {
        let Some(NodeKind::Mesh { mesh, .. }) = p.scene().get(id).map(|n| n.kind) else { continue };
        let into = back * p.scene().world(id);
        for v in &p.meshes()[&mesh].data.positions {
            let v = into.transform_point3(Vec3::from(*v));
            bounds.include(v);
            out.push(v);
        }
    }
    (out, bounds)
}

/// Shape of a body and where its origin lies from the node.
fn collider(p: &Project, node: NodeId, wanted: Collider, scale: Vec3) -> Result<(Shape, Vec3), String> {
    let scale = scale.abs();
    let own = p.scene().get(node).and_then(|n| match n.kind {
        NodeKind::Mesh { mesh, .. } if n.children.is_empty() => p.meshes().get(&mesh),
        _ => None,
    });
    let source = own.and_then(|m| if let MeshSource::Primitive(s) = m.source { Some(s) } else { None });
    let even = scale.max_element() - scale.min_element() < 1e-3 * scale.max_element();
    match (wanted, source) {
        (Collider::Auto, Some(Primitive::Sphere { radius, .. })) if even => {
            return Ok((Shape::Sphere { radius: radius * scale.x }, Vec3::ZERO));
        }
        // Thick below, so that nothing falls through a floor.
        (Collider::Auto | Collider::Box, Some(Primitive::Plane { size, .. })) => {
            let half = Vec3::new(size * 0.5 * scale.x, 0.5, size * 0.5 * scale.z);
            return Ok((Shape::cuboid(half), Vec3::NEG_Y * 0.5));
        }
        (Collider::Auto | Collider::Convex, Some(Primitive::Piece { size, pieces, seed, piece })) => {
            let hull = studio_physics::fracture::piece(Vec3::from(size), pieces, seed, piece);
            let hull = hull.ok_or_else(|| format!("node {}: this piece does not exist", node.0))?;
            return Ok((Shape::Convex(Arc::new(hull.scaled(scale))), Vec3::ZERO));
        }
        _ => {}
    }
    let (points, b) = points(p, node);
    if b.is_empty() {
        return Err(format!("node {} has a body but shows nothing", node.0));
    }
    let (half, middle) = ((b.max - b.min) * 0.5 * scale, b.center() * scale);
    let is_box = matches!(source, Some(Primitive::Cube { .. }));
    Ok(match wanted {
        Collider::Sphere => (Shape::Sphere { radius: half.max_element() }, middle),
        Collider::Capsule => {
            let radius = half.x.max(half.z).min(half.y);
            (Shape::Capsule { radius, half: half.y - radius }, middle)
        }
        Collider::Convex => {
            let scaled: Vec<Vec3> = points.iter().map(|v| *v * scale).collect();
            (Shape::Convex(Arc::new(Hull::of_points(&scaled))), Vec3::ZERO)
        }
        Collider::Auto if !is_box => {
            let scaled: Vec<Vec3> = points.iter().map(|v| *v * scale).collect();
            (Shape::Convex(Arc::new(Hull::of_points(&scaled))), Vec3::ZERO)
        }
        _ => (Shape::cuboid(half), middle),
    })
}

/// Leaves out the keys that lie on the way between others.
fn thin(property: Property, all: &[Key]) -> Vec<Key> {
    let off = |a: &[f32; 4], b: &[f32; 4]| match property {
        Property::Rotation => 2.0 * (Quat::from_array(*a) * Quat::from_array(*b).inverse()).xyz().length(),
        _ => Vec3::new(a[0] - b[0], a[1] - b[1], a[2] - b[2]).length(),
    };
    let most = if property == Property::Rotation { FITS.1 } else { FITS.0 };
    let fits = |a: usize, b: usize| {
        all[a + 1..b].iter().all(|k| {
            let v = timeline::sample(property, &[all[a], all[b]], k.time).unwrap_or(k.value);
            off(&v, &k.value) <= most
        })
    };
    let mut out: Vec<Key> = all.first().copied().into_iter().collect();
    let mut a = 0;
    while a + 1 < all.len() {
        let mut b = a + 1;
        while b + 1 < all.len() && fits(a, b + 1) {
            b += 1;
        }
        out.push(all[b]);
        a = b;
    }
    if out.len() == 2 && off(&out[0].value, &out[1].value) <= most {
        out.pop();
    }
    out
}
