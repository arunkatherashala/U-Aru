//! Animation: the project as it is at one moment, and edits of keys.
//!
//! [`frame_at`] never looks at anything but the project and the time, so the
//! viewport, the film renderer and tests see the same picture.

use crate::captions::{self, Shown};
use crate::{
    AssetId, CameraData, Command, CoreError, Lens, Light, Material, NodeId, NodeKind, Project, Result, Transform,
};
use glam::{Quat, Vec3};
use killer_core::optics::{CONE, EXPOSURE, FOCUS, F_STOP, KELVIN};
use killer_core::timeline::{self, Clip, Ease, Effect, Key, NodeType, Play, Property, Shot, Target, Timeline, TrackId};
use std::collections::BTreeMap;

/// A track of a node.
pub fn on_node(id: NodeId, property: Property) -> TrackId {
    TrackId { target: Target::Node(id.0), property }
}

/// A track of a material.
pub fn on_material(id: AssetId, property: Property) -> TrackId {
    TrackId { target: Target::Material(id.0), property }
}

pub fn node_type(kind: &NodeKind) -> NodeType {
    match kind {
        NodeKind::Group => NodeType::Group,
        NodeKind::Mesh { .. } => NodeType::Object,
        NodeKind::Light(_) => NodeType::Light,
        NodeKind::Camera(_) => NodeType::Camera,
    }
}

/// Focal length in mm on a 24 mm high sensor, for places without a camera.
pub fn lens_of_fov(degrees: f32) -> f32 {
    12.0 / (degrees.to_radians() * 0.5).tan()
}

/// Focal length in mm of a camera.
pub fn focal(c: &CameraData) -> f32 {
    c.lens.focal(c.fov_y_degrees)
}

fn read_transform(t: &Transform, p: Property) -> Option<[f32; 4]> {
    Some(match p {
        Property::Position => timeline::vector(t.translation.to_array()),
        Property::Rotation => t.rotation.to_array(),
        Property::Scale => timeline::vector(t.scale.to_array()),
        Property::LookAt => timeline::vector((t.translation + t.rotation * Vec3::NEG_Z).to_array()),
        _ => return None,
    })
}

fn read_material(m: &Material, p: Property) -> Option<[f32; 4]> {
    match p {
        Property::Color => Some(timeline::vector(m.color)),
        Property::Emissive => Some(timeline::vector(m.emissive)),
        Property::Surface(i) => m.scalars().get(i as usize).map(|v| timeline::number(*v)),
        _ => None,
    }
}

/// The value a track would move; `None` when the target does not have it.
pub fn read(p: &Project, id: TrackId) -> Option<[f32; 4]> {
    let node = match id.target {
        Target::Material(m) => return read_material(p.materials.get(&AssetId(m))?, id.property),
        Target::Node(n) => p.scene.get(NodeId(n))?,
    };
    match (id.property, node.kind) {
        (Property::Visible, _) => Some(timeline::number(node.visible as u8 as f32)),
        (Property::Color, NodeKind::Light(l)) => Some(timeline::vector(l.color)),
        (Property::Intensity, NodeKind::Light(l)) => Some(timeline::number(l.intensity)),
        (Property::Radius, NodeKind::Light(l)) => Some(timeline::number(l.radius)),
        (Property::Fov, NodeKind::Camera(c)) => Some(timeline::number(c.fov_y_degrees)),
        (Property::Lens, NodeKind::Camera(c)) => Some(timeline::number(focal(&c))),
        (Property::FStop, NodeKind::Camera(c)) => Some(timeline::number(c.lens.f_stop)),
        (Property::Focus, NodeKind::Camera(c)) => Some(timeline::number(c.lens.focus)),
        (Property::Exposure, NodeKind::Camera(c)) => Some(timeline::number(c.lens.exposure)),
        (Property::Kelvin, NodeKind::Light(l)) => Some(timeline::number(l.lamp.kelvin)),
        (Property::Cone, NodeKind::Light(l)) => Some(timeline::number(l.lamp.cone)),
        (property, _) => read_transform(&node.transform, property),
    }
}

/// Sets one value. Values that the scene cannot hold are brought into range.
pub fn write(p: &mut Project, id: TrackId, v: [f32; 4]) {
    let three = [v[0], v[1], v[2]];
    let node = match id.target {
        Target::Material(m) => {
            let Some(m) = p.materials.get_mut(&AssetId(m)) else { return };
            match id.property {
                Property::Color => m.color = three,
                Property::Emissive => m.emissive = three,
                Property::Surface(i) => {
                    let mut s = m.scalars();
                    if let Some(slot) = s.get_mut(i as usize) {
                        *slot = v[0];
                        *m = Material::from_parts(std::mem::take(&mut m.name), m.color, m.emissive, m.pattern, s);
                    }
                }
                _ => {}
            }
            return;
        }
        Target::Node(n) => match p.scene.nodes.get_mut(&NodeId(n)) {
            Some(n) => n,
            None => return,
        },
    };
    let t = &mut node.transform;
    match (id.property, &mut node.kind) {
        (Property::Position, _) => t.translation = Vec3::from_array(three),
        (Property::Rotation, _) => {
            let q = Quat::from_array(v);
            // Keys may hold any length. Leaves exact unit quaternions bit for bit as they are.
            t.rotation = match q.length_squared() {
                _ if q.is_normalized() => q,
                l if l > 1e-12 => q.normalize(),
                _ => Quat::IDENTITY,
            };
        }
        (Property::Scale, _) => t.scale = Vec3::from_array(three),
        (Property::LookAt, _) => {
            t.rotation = Transform::looking_at(t.translation, Vec3::from_array(three)).rotation;
        }
        (Property::Visible, _) => node.visible = v[0] >= 0.5,
        (Property::Color, NodeKind::Light(l)) => l.color = three,
        (Property::Intensity, NodeKind::Light(l)) => l.intensity = v[0],
        (Property::Radius, NodeKind::Light(l)) => l.radius = v[0],
        (Property::Fov, NodeKind::Camera(c)) => c.fov_y_degrees = v[0].clamp(0.2, 178.0),
        (Property::Lens, NodeKind::Camera(c)) => c.fov_y_degrees = c.lens.fov(v[0].clamp(8.0, 300.0)),
        // 0 switches depth of field and temperature off.
        (Property::FStop, NodeKind::Camera(c)) => c.lens.f_stop = in_range(v[0], F_STOP),
        (Property::Focus, NodeKind::Camera(c)) => c.lens.focus = v[0].clamp(FOCUS.0, FOCUS.1),
        (Property::Exposure, NodeKind::Camera(c)) => c.lens.exposure = v[0].clamp(EXPOSURE.0, EXPOSURE.1),
        (Property::Kelvin, NodeKind::Light(l)) => l.lamp.kelvin = in_range(v[0], KELVIN),
        (Property::Cone, NodeKind::Light(l)) => l.lamp.cone = v[0].clamp(CONE.0, CONE.1),
        _ => {}
    }
}

fn in_range(v: f32, (lo, hi): (f32, f32)) -> f32 {
    if v <= 0.0 {
        0.0
    } else {
        v.clamp(lo, hi)
    }
}

/// `below` with a clip's value laid over it (or added to it).
fn layer(property: Property, below: [f32; 4], value: [f32; 4], weight: f32, add: bool) -> [f32; 4] {
    if property == Property::Visible {
        return if weight >= 0.5 { value } else { below };
    }
    if !add {
        return timeline::mix(property, below, value, weight);
    }
    match property {
        Property::Rotation => {
            let turn = timeline::mix(property, Quat::IDENTITY.to_array(), value, weight);
            (Quat::from_array(below) * Quat::from_array(turn)).normalize().to_array()
        }
        Property::Scale => std::array::from_fn(|i| below[i] * (1.0 + (value[i] - 1.0) * weight)),
        _ => std::array::from_fn(|i| below[i] + value[i] * weight),
    }
}

/// The project with a shot's clips, camera and look applied, `local` seconds
/// into the shot. Its timeline is the unchanged one.
pub fn pose(project: &Project, shot: &Shot, local: f32) -> Project {
    let mut p = project.clone();
    // Aims need the final place of the node, so they are applied last.
    let mut aims: BTreeMap<TrackId, [f32; 4]> = BTreeMap::new();
    for play in &shot.plays {
        let Some(clip) = project.timeline.clips.get(&play.clip) else { continue };
        let Some((time, weight)) = play.clip_time(local, shot.seconds, clip.seconds) else { continue };
        if weight <= 0.0 {
            continue;
        }
        for (id, keys) in &clip.tracks {
            let Some(value) = timeline::sample(id.property, keys, time) else { continue };
            if id.property == Property::LookAt {
                let Some(below) = aims.get(id).copied().or_else(|| aim(&p, *id, value, play.add)) else { continue };
                aims.insert(*id, layer(id.property, below, value, weight, play.add));
            } else if weight == 1.0 && !play.add {
                write(&mut p, *id, value);
            } else if let Some(below) = read(&p, *id) {
                write(&mut p, *id, layer(id.property, below, value, weight, play.add));
            }
        }
    }
    for (id, v) in aims {
        write(&mut p, id, v);
    }
    if shot.empty {
        for n in p.scene.nodes.values_mut().filter(|n| matches!(n.kind, NodeKind::Mesh { .. })) {
            n.visible = false;
        }
    }
    let s = &mut p.settings;
    if let Some(c) = shot.camera {
        s.active_camera = Some(NodeId(c));
    }
    if let Some(b) = &shot.backdrop {
        s.background = (*b).into();
    }
    if let Some(w) = &shot.world_light {
        s.ambient = w.ambient;
        (s.env_top, s.env_horizon, s.env_bottom) = (w.top, w.horizon, w.bottom);
        s.env_intensity = w.intensity;
    }
    p.shown.black = 1.0 - shot.light(local);
    p
}

/// Where a node without an aim looks: as far ahead as the new aim is away.
fn aim(p: &Project, id: TrackId, value: [f32; 4], add: bool) -> Option<[f32; 4]> {
    let Target::Node(n) = id.target else { return None };
    let t = p.scene.get(NodeId(n))?.transform;
    let distance = if add { 5.0 } else { (Vec3::new(value[0], value[1], value[2]) - t.translation).length() };
    Some(timeline::vector((t.translation + t.rotation * Vec3::NEG_Z * distance).to_array()))
}

/// What the film shows at a moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub first: Project,
    /// During a dissolve: the coming shot and how much of it is seen.
    pub second: Option<(Project, f32)>,
    /// Text on top of the picture.
    pub captions: Vec<Shown>,
}

/// The film at `t` seconds. Without a movie: the scene as it stands.
pub fn frame_at(project: &Project, t: f32) -> Frame {
    let tl = &project.timeline;
    let shown = |cut: usize, local: f32| {
        tl.cuts
            .get(cut)
            .and_then(|c| tl.shots.get(&c.shot))
            .map_or_else(|| project.clone(), |s| pose(project, s, local))
    };
    match tl.locate(t) {
        None => Frame { first: project.clone(), second: None, captions: Vec::new() },
        Some(m) => Frame {
            first: shown(m.cut, m.local),
            second: m.next.map(|(cut, local, mix)| (shown(cut, local), mix)),
            captions: captions::at(tl, &m),
        },
    }
}

/// Length of the film in seconds.
pub fn film_seconds(p: &Project) -> f32 {
    if p.timeline.cuts.is_empty() {
        p.settings.frames as f32 / p.settings.fps as f32
    } else {
        p.timeline.seconds()
    }
}

pub fn film_frames(p: &Project) -> u32 {
    ((film_seconds(p) * p.settings.fps as f32).round() as u32).max(1)
}

// ------------------------------------------------------------ edits

/// Keys of one clip, by track and time.
pub type KeyRefs = [(TrackId, f32)];

fn clip<'a>(t: &'a Timeline, name: &str) -> Result<&'a Clip> {
    t.clips.get(name).ok_or_else(|| CoreError::Invalid(format!("clip {name:?} does not exist")))
}

/// Changed tracks and the clip length, always in one shape, so that the steps
/// of a drag join into one undo step.
fn put(name: &str, tracks: BTreeMap<TrackId, Vec<Key>>, seconds: f32) -> Command {
    let mut out: Vec<Command> = tracks
        .into_iter()
        .map(|(track, keys)| Command::PutKeys { clip: name.into(), track, to: Some(keys).filter(|k| !k.is_empty()) })
        .collect();
    out.push(Command::SetClipSeconds { clip: name.into(), to: seconds });
    Command::Batch(out)
}

/// Sets keys at one time; a key already there is replaced but keeps its curve.
/// The clip gets longer when the time lies after its end.
pub fn insert_keys(t: &Timeline, name: &str, time: f32, values: &[(TrackId, [f32; 4])], ease: Ease) -> Result<Command> {
    let c = clip(t, name)?;
    let mut tracks = BTreeMap::new();
    for (id, value) in values {
        let mut keys = c.tracks.get(id).cloned().unwrap_or_default();
        match keys.iter_mut().find(|k| (k.time - time).abs() < 1e-4) {
            Some(k) => k.value = *value,
            None => {
                let at = keys.partition_point(|k| k.time < time);
                keys.insert(at, Key { time, value: *value, ease });
            }
        }
        tracks.insert(*id, keys);
    }
    Ok(put(name, tracks, c.seconds.max(time)))
}

/// Applies `change` to the chosen keys; `None` deletes one. A changed key
/// replaces an unchanged one at the same time.
fn change_keys(t: &Timeline, name: &str, chosen: &KeyRefs, change: impl Fn(Key) -> Option<Key>) -> Result<Command> {
    let c = clip(t, name)?;
    let mut tracks = BTreeMap::new();
    for (id, _) in chosen {
        if tracks.contains_key(id) {
            continue;
        }
        let keys = c.tracks.get(id).ok_or_else(|| CoreError::Invalid("the track does not exist".into()))?;
        let picked = |k: &Key| chosen.iter().any(|(i, time)| i == id && *time == k.time);
        let (moving, mut out): (Vec<Key>, Vec<Key>) = keys.iter().partition(|k| picked(k));
        for k in moving.into_iter().filter_map(&change) {
            out.retain(|o| (o.time - k.time).abs() >= 1e-4);
            out.push(k);
        }
        out.sort_by(|a, b| a.time.total_cmp(&b.time));
        tracks.insert(*id, out);
    }
    let end = tracks.values().flatten().map(|k| k.time).fold(c.seconds, f32::max);
    Ok(put(name, tracks, end))
}

/// Time of a key after a move by `by` seconds, on a frame when `fps` is given.
pub fn moved_time(time: f32, by: f32, fps: Option<u32>) -> f32 {
    let t = (time + by).max(0.0);
    fps.map_or(t, |f| (t * f as f32).round() / f as f32)
}

pub fn move_keys(t: &Timeline, name: &str, chosen: &KeyRefs, by: f32, fps: Option<u32>) -> Result<Command> {
    change_keys(t, name, chosen, |k| Some(Key { time: moved_time(k.time, by, fps), ..k }))
}

pub fn delete_keys(t: &Timeline, name: &str, chosen: &KeyRefs) -> Result<Command> {
    change_keys(t, name, chosen, |_| None)
}

pub fn set_ease(t: &Timeline, name: &str, chosen: &KeyRefs, ease: Ease) -> Result<Command> {
    change_keys(t, name, chosen, |k| Some(Key { ease, ..k }))
}

/// Puts another key in the place of one.
pub fn replace_key(t: &Timeline, name: &str, id: TrackId, time: f32, new: Key) -> Result<Command> {
    change_keys(t, name, &[(id, time)], |_| Some(new))
}

/// Stretches a whole clip to a new length.
pub fn retime_clip(t: &Timeline, name: &str, seconds: f32) -> Result<Command> {
    let mut c = clip(t, name)?.clone();
    let factor = seconds / c.seconds;
    if !(factor.is_finite() && factor > 0.0) {
        return Err(CoreError::Invalid("a clip must be longer than 0 s".into()));
    }
    c.tracks.values_mut().flatten().for_each(|k| k.time *= factor);
    c.seconds = seconds;
    Ok(Command::PutClip { name: name.into(), to: Some(Box::new(c)) })
}

/// Plays a whole shot faster or slower: layers, effects and captions keep
/// their place in it. See [`Shot::stretched`].
pub fn stretch_shot(t: &Timeline, name: &str, seconds: f32) -> Result<Command> {
    let shot = shot(t, name)?;
    if !(seconds.is_finite() && seconds > 0.0) {
        return Err(CoreError::Invalid("a shot must be longer than 0 s".into()));
    }
    Ok(Command::PutShot { name: name.into(), to: Some(Box::new(shot.stretched(seconds))) })
}

fn shot<'a>(t: &'a Timeline, name: &str) -> Result<&'a Shot> {
    t.shots.get(name).ok_or_else(|| CoreError::Invalid(format!("shot {name:?} does not exist")))
}

/// Gives effect `index` of the film to the shot at `cut`, so that it follows
/// when the shot moves. Its movie time stays, but not before the shot's start.
pub fn effect_to_shot(t: &Timeline, index: usize, cut: usize) -> Result<Command> {
    let missing = || CoreError::Invalid("the effect or the shot does not exist".into());
    let mut effects = t.effects.clone();
    if index >= effects.len() {
        return Err(missing());
    }
    let mut e = effects.remove(index);
    let (name, start) = t.cuts.get(cut).zip(t.starts().get(cut).copied()).ok_or_else(missing)?;
    let mut to = shot(t, &name.shot)?.clone();
    e.start = (e.start - start).max(0.0);
    to.effects.push(e);
    Ok(Command::Batch(vec![
        Command::SetEffects(effects),
        Command::PutShot { name: name.shot.clone(), to: Some(Box::new(to)) },
    ]))
}

/// The way back: the effect stays at its movie time when shots change.
pub fn effect_to_film(t: &Timeline, index: usize, cut: usize) -> Result<Command> {
    let missing = || CoreError::Invalid("the effect or the shot does not exist".into());
    let (name, start) = t.cuts.get(cut).zip(t.starts().get(cut).copied()).ok_or_else(missing)?;
    let mut from = shot(t, &name.shot)?.clone();
    if index >= from.effects.len() {
        return Err(missing());
    }
    let mut e = from.effects.remove(index);
    e.start += start;
    let mut effects = t.effects.clone();
    effects.push(e);
    Ok(Command::Batch(vec![
        Command::PutShot { name: name.shot.clone(), to: Some(Box::new(from)) },
        Command::SetEffects(effects),
    ]))
}

/// Copied keys: tracks with times counted from the first key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyClipboard {
    pub tracks: Vec<(TrackId, Vec<Key>)>,
}

pub fn copy_keys(t: &Timeline, name: &str, chosen: &KeyRefs) -> Result<KeyClipboard> {
    let c = clip(t, name)?;
    let first = chosen.iter().map(|(_, time)| *time).fold(f32::INFINITY, f32::min);
    let mut tracks: BTreeMap<TrackId, Vec<Key>> = BTreeMap::new();
    for (id, time) in chosen {
        let key = c.tracks.get(id).and_then(|keys| keys.iter().find(|k| k.time == *time));
        let key = key.ok_or_else(|| CoreError::Invalid("a chosen key does not exist".into()))?;
        tracks.entry(*id).or_default().push(Key { time: key.time - first, ..*key });
    }
    tracks.values_mut().for_each(|k| k.sort_by(|a, b| a.time.total_cmp(&b.time)));
    Ok(KeyClipboard { tracks: tracks.into_iter().collect() })
}

impl KeyClipboard {
    pub fn count(&self) -> usize {
        self.tracks.iter().map(|(_, k)| k.len()).sum()
    }

    /// The same keys for another item, when they all belong to one.
    pub fn retargeted(&self, to: Target) -> KeyClipboard {
        let one = self.tracks.windows(2).all(|w| w[0].0.target == w[1].0.target);
        let same_kind = self.tracks.first().is_some_and(|(id, _)| {
            matches!((id.target, to), (Target::Node(_), Target::Node(_)) | (Target::Material(_), Target::Material(_)))
        });
        if !(one && same_kind) {
            return self.clone();
        }
        let tracks = self.tracks.iter().map(|(id, k)| (TrackId { target: to, ..*id }, k.clone())).collect();
        KeyClipboard { tracks }
    }
}

/// Sets copied keys, the first one at `time` of the clip, with their curves.
/// Also gives the keys as they are chosen afterwards.
pub fn paste_keys(
    t: &Timeline,
    name: &str,
    time: f32,
    keys: &KeyClipboard,
    fps: Option<u32>,
) -> Result<(Command, Vec<(TrackId, f32)>)> {
    let c = clip(t, name)?;
    let (mut tracks, mut chosen, mut end) = (BTreeMap::new(), Vec::new(), c.seconds);
    for (id, new) in &keys.tracks {
        let mut all = c.tracks.get(id).cloned().unwrap_or_default();
        for k in new {
            let at = moved_time(time, k.time, fps);
            all.retain(|o| (o.time - at).abs() >= 1e-4);
            all.push(Key { time: at, ..*k });
            chosen.push((*id, at));
            end = end.max(at);
        }
        all.sort_by(|a, b| a.time.total_cmp(&b.time));
        tracks.insert(*id, all);
    }
    // Two keys may have met on one frame: the later one stays.
    chosen.dedup();
    Ok((put(name, tracks, end), chosen))
}

/// `wanted`, or that name with a number when it is taken.
pub fn free_name(taken: impl Fn(&str) -> bool, wanted: &str) -> String {
    if !taken(wanted) {
        return wanted.into();
    }
    (2..).map(|i| format!("{wanted} {i}")).find(|n| !taken(n)).expect("some number is free")
}

/// Name of the clip that holds the keys set by hand in a shot.
pub fn keys_clip(shot: &str) -> String {
    format!("{shot} keys")
}

/// Gives a project without a movie one shot with an empty clip.
pub fn first_shot(p: &Project) -> Command {
    let t = &p.timeline;
    let shot_name = free_name(|n| t.shots.contains_key(n), "Shot 1");
    let clip_name = free_name(|n| t.clips.contains_key(n), &keys_clip(&shot_name));
    let seconds = film_seconds(p);
    let mut shot = Shot::new(seconds);
    shot.camera = p.render_camera().map(|(id, _)| id.0);
    shot.plays.push(Play::new(&clip_name));
    let mut cuts = t.cuts.clone();
    cuts.push(timeline::Cut { shot: shot_name.clone(), dissolve: 0.0 });
    Command::Batch(vec![
        Command::PutClip { name: clip_name, to: Some(Box::new(Clip { seconds, ..Clip::default() })) },
        Command::PutShot { name: shot_name, to: Some(Box::new(shot)) },
        Command::SetCuts(cuts),
    ])
}

/// Commands that remove everything on the timeline, in rigs and all bodies that name one of `nodes`.
/// Run them before the nodes are removed.
pub fn forget_nodes(p: &Project, nodes: &[NodeId]) -> Vec<Command> {
    let gone = |id: u64| nodes.contains(&NodeId(id));
    let t = &p.timeline;
    let mut out = Vec::new();
    for (name, c) in &t.clips {
        for id in c.tracks.keys().filter(|id| matches!(id.target, Target::Node(n) if gone(n))) {
            out.push(Command::PutKeys { clip: name.clone(), track: *id, to: None });
        }
    }
    let hidden = |e: &Effect| matches!(e.kind, timeline::EffectKind::Cape { hides: Some(h), .. } if gone(h));
    let stays = |e: &&Effect| !(e.follow.is_some_and(gone) || hidden(e));
    for (name, s) in &t.shots {
        let effects: Vec<_> = s.effects.iter().filter(stays).cloned().collect();
        if s.camera.is_some_and(gone) || effects.len() != s.effects.len() {
            let to = Shot { camera: s.camera.filter(|c| !gone(*c)), effects, ..s.clone() };
            out.push(Command::PutShot { name: name.clone(), to: Some(Box::new(to)) });
        }
    }
    let keep: Vec<_> = t.effects.iter().filter(stays).cloned().collect();
    if keep.len() != t.effects.len() {
        out.push(Command::SetEffects(keep));
    }
    out.extend(crate::rig::forget(p, gone));
    if p.world.nodes().any(gone) {
        out.push(Command::SetWorld(Box::new(p.world.without_nodes(gone))));
    }
    out
}

/// Properties that differ between two states of a light.
pub fn light_changes(a: &Light, b: &Light) -> Vec<(Property, [f32; 4])> {
    let mut out = Vec::new();
    if a.color != b.color {
        out.push((Property::Color, timeline::vector(b.color)));
    }
    if a.intensity != b.intensity {
        out.push((Property::Intensity, timeline::number(b.intensity)));
    }
    if a.radius != b.radius {
        out.push((Property::Radius, timeline::number(b.radius)));
    }
    if a.lamp.kelvin != b.lamp.kelvin {
        out.push((Property::Kelvin, timeline::number(b.lamp.kelvin)));
    }
    if a.lamp.cone != b.lamp.cone {
        out.push((Property::Cone, timeline::number(b.lamp.cone)));
    }
    out
}

/// Animatable properties that differ between two states of a lens.
pub fn lens_changes(a: &Lens, b: &Lens) -> Vec<(Property, [f32; 4])> {
    [
        (Property::FStop, a.f_stop, b.f_stop),
        (Property::Focus, a.focus, b.focus),
        (Property::Exposure, a.exposure, b.exposure),
    ]
    .into_iter()
    .filter(|(_, a, b)| a != b)
    .map(|(p, _, b)| (p, timeline::number(b)))
    .collect()
}

pub fn transform_changes(a: &Transform, b: &Transform) -> Vec<(Property, [f32; 4])> {
    [Property::Position, Property::Rotation, Property::Scale]
        .into_iter()
        .filter_map(|p| read_transform(b, p).filter(|v| read_transform(a, p) != Some(*v)).map(|v| (p, v)))
        .collect()
}

pub fn material_changes(a: &Material, b: &Material) -> Vec<(Property, [f32; 4])> {
    [Property::Color, Property::Emissive]
        .into_iter()
        .chain((0..timeline::SURFACE_NAMES.len()).map(|i| Property::Surface(i as u8)))
        .filter_map(|p| read_material(b, p).filter(|v| read_material(a, p) != Some(*v)).map(|v| (p, v)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{random_project, sample_project, Rng};
    use crate::History;
    use killer_core::timeline::{number, vector, Cut};

    const CUBE: NodeId = NodeId(2);

    fn key(time: f32, value: [f32; 4]) -> Key {
        Key { time, value, ease: Ease::Linear }
    }

    type Tracks = Vec<(TrackId, Vec<Key>)>;

    /// The sample scene with one clip per track list, played by one shot.
    fn film(clips: Vec<(Play, Tracks)>) -> Project {
        let mut p = sample_project("film");
        let mut shot = Shot::new(4.0);
        for (play, tracks) in clips {
            let c = Clip { seconds: 2.0, tracks: tracks.into_iter().collect() };
            Command::PutClip { name: play.clip.clone(), to: Some(Box::new(c)) }.apply(&mut p).unwrap();
            shot.plays.push(play);
        }
        Command::PutShot { name: "s".into(), to: Some(Box::new(shot)) }.apply(&mut p).unwrap();
        Command::SetCuts(vec![Cut { shot: "s".into(), dissolve: 0.0 }]).apply(&mut p).unwrap();
        p
    }

    fn at(p: &Project, id: TrackId, t: f32) -> [f32; 4] {
        read(&frame_at(p, t).first, id).unwrap()
    }

    fn near(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 1e-5)
    }

    #[test]
    fn c6_layers_add_up_as_computed_by_hand() {
        let x = on_node(CUBE, Property::Position);
        let s = on_node(CUBE, Property::Scale);
        let r = on_node(CUBE, Property::Rotation);
        let quarter = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let p = film(vec![
            (
                Play { looped: true, ..Play::new("walk") },
                vec![(x, vec![key(0.0, vector([0.0; 3])), key(2.0, vector([4.0, 0.0, 0.0]))])],
            ),
            (Play { weight: 0.25, ..Play::new("pull") }, vec![(x, vec![key(0.0, vector([8.0, 0.0, 0.0]))])]),
            (
                Play { at: 1.0, weight: 0.5, add: true, ..Play::new("push") },
                vec![
                    (x, vec![key(0.0, vector([0.0, 2.0, 0.0]))]),
                    (s, vec![key(0.0, vector([3.0; 3]))]),
                    (r, vec![key(0.0, quarter.to_array())]),
                ],
            ),
        ]);
        assert!(near(at(&p, x, 0.5), [1.0 * 0.75 + 2.0, 0.0, 0.0, 0.0]));
        assert!(near(at(&p, x, 1.5), [3.0 * 0.75 + 2.0, 1.0, 0.0, 0.0]));
        assert!(near(at(&p, x, 2.5), [1.0 * 0.75 + 2.0, 1.0, 0.0, 0.0]), "looped");
        assert!(near(at(&p, s, 0.5), [1.0, 1.0, 1.0, 0.0]));
        assert!(near(at(&p, s, 1.5), [2.0, 2.0, 2.0, 0.0]));
        assert!(near(at(&p, r, 1.5), Quat::from_rotation_y(std::f32::consts::FRAC_PI_4).to_array()));
    }

    #[test]
    fn c6_a_fade_in_over_another_clip_is_a_crossfade() {
        let x = on_node(CUBE, Property::Position);
        let hold = |v: f32| vec![(x, vec![key(0.0, vector([v, 0.0, 0.0]))])];
        let p = film(vec![(Play::new("a"), hold(2.0)), (Play { at: 1.0, fade_in: 1.0, ..Play::new("b") }, hold(6.0))]);
        for (t, want) in [(1.0, 2.0), (1.5, 4.0), (1.25, 2.0 + 4.0 * 0.15625), (2.0, 6.0), (3.0, 6.0)] {
            assert!(near(at(&p, x, t), [want, 0.0, 0.0, 0.0]), "{t}");
        }
    }

    #[test]
    fn an_aim_follows_the_moving_node_and_lens_sets_the_view_angle() {
        let camera = NodeId(5);
        let p = film(vec![(
            Play::new("c"),
            vec![
                (
                    on_node(camera, Property::Position),
                    vec![key(0.0, vector([0.0, 0.0, 5.0])), key(2.0, vector([5.0, 0.0, 0.0]))],
                ),
                (on_node(camera, Property::LookAt), vec![key(0.0, vector([0.0; 3]))]),
                (on_node(camera, Property::Lens), vec![key(0.0, number(24.0)), key(2.0, number(85.0))]),
            ],
        )]);
        for t in [0.0, 0.7, 1.3, 2.0] {
            let f = frame_at(&p, t).first;
            let (id, c) = f.render_camera().unwrap();
            let w = f.scene().world(id);
            let forward = -w.z_axis.truncate();
            assert!((forward - (-w.w_axis.truncate()).normalize()).length() < 1e-5);
            assert!((lens_of_fov(c.fov_y_degrees) - (24.0 + 61.0 * t / 2.0)).abs() < 1e-3);
        }
    }

    #[test]
    fn every_property_can_be_written_and_read() {
        let mut p = sample_project("t");
        let ids: Vec<(TrackId, [f32; 4])> = Property::names(false)
            .into_iter()
            .filter_map(Property::of_node)
            .flat_map(|q| [2, 4, 5].map(|n| on_node(NodeId(n), q)))
            .chain(
                Property::names(true).into_iter().filter_map(Property::of_material).map(|q| on_material(AssetId(5), q)),
            )
            .filter(|id| read(&p, *id).is_some())
            .map(|id| {
                (
                    id,
                    if id.property == Property::Rotation {
                        Quat::from_rotation_x(0.5).to_array()
                    } else if id.property.width() == 3 {
                        vector([0.5, 0.25, -0.75])
                    } else {
                        number(30.0)
                    },
                )
            })
            .collect();
        assert_eq!(ids.len(), 5 * 3 + 5 + 5 + 21);
        for (id, v) in ids {
            // 30 is no temperature and no exposure.
            let v = match id.property {
                Property::Kelvin => number(3200.0),
                Property::Exposure => number(-2.5),
                _ => v,
            };
            write(&mut p, id, v);
            let got = read(&p, id).unwrap();
            let ok = match id.property {
                Property::Visible => got[0] == 1.0,
                // An aim keeps the direction, not the distance.
                Property::LookAt => (Vec3::new(got[0], got[1], got[2]) - Vec3::new(0.5, 0.25, -0.75)).length() < 9.0,
                _ => got.iter().zip(v).all(|(a, b)| (a - b).abs() < 1e-3),
            };
            assert!(ok, "{id:?} {got:?}");
        }
    }

    #[test]
    fn c4_the_same_time_gives_the_same_bits() {
        for seed in 0..60 {
            let p = random_project(seed);
            let length = film_seconds(&p).min(60.0);
            let mut rng = Rng::new(seed);
            let times: Vec<f32> = (0..12).map(|_| rng.range(0.0, length)).collect();
            let first: Vec<Frame> = times.iter().map(|t| frame_at(&p, *t)).collect();
            for (t, want) in times.iter().zip(&first).rev() {
                assert_eq!(frame_at(&p, *t), *want, "seed {seed}, t {t}");
            }
        }
    }

    #[test]
    fn c5_random_edits_with_keyframes_undo_and_redo_exactly() {
        let (mut timeline_edits, mut refused) = (0, 0);
        for seed in 1000..1200 {
            let mut rng = Rng::new(seed);
            let start = random_project(seed);
            let (mut p, mut h) = (start.clone(), History::default());
            for _ in 0..60 {
                let before = p.clone();
                let c = crate::testkit::random_command(&p, &mut rng);
                if h.run(&mut p, "edit", c).is_err() {
                    assert_eq!(p, before, "a refused command must change nothing");
                    refused += 1;
                }
                p.timeline.check().unwrap();
                p.check_timeline_links().unwrap();
                timeline_edits += usize::from(p.timeline != before.timeline);
            }
            let end = p.clone();
            while h.undo(&mut p).is_some() {}
            assert_eq!(p, start, "seed {seed}");
            while h.redo(&mut p).is_some() {}
            assert_eq!(p, end, "seed {seed}");
        }
        assert!(timeline_edits > 1000 && refused > 500, "{timeline_edits} {refused}");
    }

    #[test]
    fn key_edits_do_what_they_say_and_undo() {
        let x = on_node(CUBE, Property::Position);
        let v = |n: f32| vector([n, 0.0, 0.0]);
        let start = film(vec![(Play::new("c"), vec![(x, vec![key(0.0, v(0.0)), key(1.0, v(1.0)), key(2.0, v(2.0))])])]);
        let (mut p, mut h) = (start.clone(), History::default());
        let keys = |p: &Project| p.timeline().clips["c"].tracks.get(&x).cloned().unwrap_or_default();
        let times = |p: &Project| keys(p).iter().map(|k| k.time).collect::<Vec<_>>();

        let c = insert_keys(p.timeline(), "c", 0.5, &[(x, v(9.0))], Ease::Step).unwrap();
        h.run(&mut p, "insert", c).unwrap();
        assert_eq!(times(&p), [0.0, 0.5, 1.0, 2.0]);
        // A second one at that time replaces the value, not the curve.
        let c = insert_keys(p.timeline(), "c", 0.5, &[(x, v(8.0))], Ease::Linear).unwrap();
        h.run(&mut p, "insert", c).unwrap();
        assert_eq!(keys(&p)[1], Key { time: 0.5, value: v(8.0), ease: Ease::Step });
        // Moved past another key, and off the end of the clip.
        let c = move_keys(p.timeline(), "c", &[(x, 0.5), (x, 2.0)], 1.01, Some(10)).unwrap();
        h.run(&mut p, "move", c).unwrap();
        assert_eq!(times(&p), [0.0, 1.0, 1.5, 3.0]);
        assert_eq!(p.timeline().clips["c"].seconds, 3.0);
        // Onto another key: the moved one stays.
        let c = move_keys(p.timeline(), "c", &[(x, 1.5)], -0.5, None).unwrap();
        h.run(&mut p, "move", c).unwrap();
        assert_eq!((times(&p), keys(&p)[1].value), (vec![0.0, 1.0, 3.0], v(8.0)));
        let c = set_ease(p.timeline(), "c", &[(x, 0.0)], Ease::InOut).unwrap();
        h.run(&mut p, "ease", c).unwrap();
        assert_eq!(keys(&p)[0].ease, Ease::InOut);
        let c = retime_clip(p.timeline(), "c", 6.0).unwrap();
        h.run(&mut p, "retime", c).unwrap();
        assert_eq!(times(&p), [0.0, 2.0, 6.0]);
        let c = delete_keys(p.timeline(), "c", &[(x, 0.0), (x, 2.0), (x, 6.0)]).unwrap();
        h.run(&mut p, "delete", c).unwrap();
        assert!(p.timeline().clips["c"].tracks.is_empty());
        while h.undo(&mut p).is_some() {}
        assert_eq!(p, start);
        assert!(
            retime_clip(p.timeline(), "c", 0.0).is_err()
                && insert_keys(p.timeline(), "no", 0.0, &[], Ease::Linear).is_err()
        );
    }

    #[test]
    fn broken_links_are_refused_until_the_timeline_lets_go() {
        let x = on_node(CUBE, Property::Position);
        let start = film(vec![(Play::new("c"), vec![(x, vec![key(0.0, vector([0.0; 3]))])])]);
        let mut p = start.clone();
        let fov = on_node(CUBE, Property::Fov);
        for bad in [
            Command::Remove { node: CUBE },
            Command::PutClip { name: "c".into(), to: None },
            Command::PutShot { name: "s".into(), to: None },
            Command::SetCuts(vec![Cut { shot: "none".into(), dissolve: 0.0 }]),
            Command::SetCuts(vec![Cut { shot: "s".into(), dissolve: 1.0 }]),
            Command::PutKeys { clip: "c".into(), track: fov, to: Some(vec![key(0.0, number(30.0))]) },
            Command::PutKeys { clip: "c".into(), track: x, to: Some(vec![]) },
            Command::PutShot { name: "s".into(), to: Some(Box::new(Shot { camera: Some(2), ..Shot::new(1.0) })) },
        ] {
            assert!(bad.clone().apply(&mut p).is_err(), "{bad:?}");
            assert_eq!(p, start);
        }
        let mut all = forget_nodes(&p, &[CUBE]);
        all.push(Command::Remove { node: CUBE });
        let undo = Command::Batch(all).apply(&mut p).unwrap();
        assert!(p.timeline().clips["c"].tracks.is_empty());
        undo.apply(&mut p).unwrap();
        assert_eq!(p, start);
    }

    #[test]
    fn a_first_shot_holds_the_whole_film() {
        let mut p = sample_project("t");
        first_shot(&p).apply(&mut p).unwrap();
        assert_eq!((film_seconds(&p), film_frames(&p)), (10.0, 300));
        assert_eq!(frame_at(&p, 3.0).first, p);
    }

    fn effect(name: &str, start: f32) -> Effect {
        let kind = timeline::EffectKind::Particles { preset: "shockwave".into() };
        Effect { name: name.into(), start, seconds: 2.0, seed: 1, at: [0.0; 3], follow: Some(CUBE.0), kind }
    }

    #[test]
    fn d2_stretching_a_shot_moves_everything_in_it() {
        let id = on_node(CUBE, Property::Position);
        let keys = [0.5, 1.0, 2.5].map(|t| key(t, vector([t, 0.0, 0.0]))).to_vec();
        let play = Play { at: 0.75, from: 0.25, speed: 1.5, fade_in: 0.5, seconds: Some(2.0), ..Play::new("") };
        let mut p = film(vec![(play, vec![(id, keys)])]);
        let (name, mut shot) = p.timeline().shots.iter().next().map(|(n, s)| (n.clone(), s.clone())).unwrap();
        shot.effects.push(effect("boom", 1.25));
        shot.captions.push(timeline::Caption { text: "Hi".into(), at: 0.5, seconds: Some(1.5), ..Default::default() });
        Command::PutShot { name: name.clone(), to: Some(Box::new(shot.clone())) }.apply(&mut p).unwrap();
        for factor in [0.4f32, 1.7, 3.0] {
            let mut q = p.clone();
            let seconds = shot.seconds * factor;
            let undo = stretch_shot(q.timeline(), &name, seconds).unwrap().apply(&mut q).unwrap();
            let new = &q.timeline().shots[&name];
            let close = |a: f32, b: f32| assert!((a - b * factor).abs() <= 1e-4, "{a}, {b} times {factor}");
            for t in [0.5, 1.0, 2.5] {
                close(new.plays[0].shot_time(t), shot.plays[0].shot_time(t));
            }
            close(new.effects[0].start, shot.effects[0].start);
            close(new.effects[0].seconds, shot.effects[0].seconds);
            close(new.captions[0].at, 0.5);
            close(new.captions[0].seconds.unwrap(), 1.5);
            // The same picture at the same part of the shot.
            for part in [0.3, 0.45, 0.6] {
                let place = |p: &Project, s: &Shot| pose(p, s, s.seconds * part).scene().get(CUBE).unwrap().transform;
                assert!((place(&q, new).translation - place(&p, &shot).translation).length() < 1e-4);
            }
            undo.apply(&mut q).unwrap();
            assert_eq!(q, p);
        }
        assert!(stretch_shot(p.timeline(), &name, 0.0).is_err());
    }

    #[test]
    fn d2_effects_change_between_film_and_shot() {
        let mut p = film(vec![]);
        let name = p.timeline().cuts[0].shot.clone();
        let second = Shot { effects: vec![effect("own", 0.5)], ..Shot::new(2.0) };
        let cut = |shot: &str| Cut { shot: shot.into(), dissolve: 0.0 };
        Command::Batch(vec![
            Command::PutShot { name: "second".into(), to: Some(Box::new(second)) },
            Command::SetCuts(vec![cut(&name), cut("second")]),
            Command::SetEffects(vec![effect("loose", 4.75)]),
        ])
        .apply(&mut p)
        .unwrap();
        let before = p.clone();
        effect_to_shot(p.timeline(), 0, 1).unwrap().apply(&mut p).unwrap();
        assert!(p.timeline().effects.is_empty());
        let own = &p.timeline().shots["second"].effects;
        assert_eq!((own[1].name.as_str(), own[1].start), ("loose", 0.75), "the first shot takes 4 s");
        effect_to_film(p.timeline(), 1, 1).unwrap().apply(&mut p).unwrap();
        assert_eq!(p, before);
        assert!(effect_to_shot(p.timeline(), 5, 0).is_err() && effect_to_film(p.timeline(), 0, 9).is_err());
        // Without the node they hold on to, they are gone.
        Command::Batch(forget_nodes(&p, &[CUBE])).apply(&mut p).unwrap();
        assert_eq!(p.timeline().all_effects().count(), 0);
    }

    #[test]
    fn d10_keys_are_copied_with_their_curves() {
        let id = on_node(CUBE, Property::Position);
        let other = on_node(CUBE, Property::Scale);
        let a = Key { ease: Ease::Out, ..key(1.0, vector([1.0, 0.0, 0.0])) };
        let b = key(1.5, vector([2.0, 0.0, 0.0]));
        let size = key(1.25, vector([3.0; 3]));
        let mut p = film(vec![(Play::new(""), vec![(id, vec![a, b]), (other, vec![size])])]);
        let clip = p.timeline().clips.keys().next().unwrap().clone();
        let copied = copy_keys(p.timeline(), &clip, &[(id, 1.0), (id, 1.5), (other, 1.25)]).unwrap();
        assert_eq!(copied.count(), 3);
        let (c, chosen) = paste_keys(p.timeline(), &clip, 3.01, &copied, Some(20)).unwrap();
        c.apply(&mut p).unwrap();
        let clip_now = &p.timeline().clips[&clip];
        let times = |id: TrackId| clip_now.tracks[&id].iter().map(|k| k.time).collect::<Vec<_>>();
        assert_eq!((times(id), times(other)), (vec![1.0, 1.5, 3.0, 3.5], vec![1.25, 3.25]), "on frames");
        assert_eq!(clip_now.tracks[&id][2].ease, Ease::Out);
        assert_eq!(chosen, vec![(id, 3.0), (id, 3.5), (other, 3.25)]);
        // For another object.
        let sphere = copied.retargeted(on_node(NodeId(3), Property::Position).target);
        assert!(sphere.tracks.iter().all(|(id, _)| id.target == Target::Node(3)));
        assert_eq!(copied.retargeted(Target::Material(5)), copied, "a material has no place");
        assert!(copy_keys(p.timeline(), &clip, &[(id, 9.0)]).is_err());
    }
}
