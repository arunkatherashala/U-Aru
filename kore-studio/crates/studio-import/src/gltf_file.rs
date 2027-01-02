//! glTF 2.0 (`.gltf` and `.glb`): meshes, hierarchy, materials (factors),
//! cameras, punctual lights, skins and animations. A rigged character (a
//! realistic human, say) comes in with its clips: every animation becomes an
//! editable clip on the timeline, and a shot after the project's film plays
//! the walk clip (or the first clip) looped, so the character moves at once.

use crate::rigs::{add_gltf_skin, GltfSkin};
use crate::{linear_to_srgb, stem, Builder, Import, ImportError, Result};
use gltf::animation::util::ReadOutputs;
use gltf::animation::Interpolation;
use gltf::khr_lights_punctual::Kind;
use gltf::mesh::Mode;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use studio_core::animation::free_name;
use studio_core::glam::{Mat4, Quat, Vec3};
use studio_core::skeleton::Influence;
use studio_core::timeline::{Clip, Cut, Ease, Key, Play, Property, Shot, Target, TrackId};
use studio_core::{
    AssetId, CameraData, Command, Light, LightKind, Material, MeshData, NodeId, NodeKind, Project, Transform,
};

pub fn import(project: &Project, path: &Path) -> Result<Import> {
    let fail = |e: gltf::Error| ImportError::Parse(format!("{}: {e}", path.display()));
    let file = gltf::Gltf::open(path).map_err(fail)?;
    let buffers = gltf::import_buffers(&file.document, path.parent(), file.blob.clone()).map_err(fail)?;
    let mut b = Builder::new(project, &stem(path));
    if file.textures().len() > 0 {
        b.skip(format!("{} textures (material factors are used)", file.textures().len()));
    }
    let Some(scene) = file.default_scene().or_else(|| file.scenes().next()) else {
        return Err(ImportError::Parse(format!("{}: the file holds no scene", path.display())));
    };
    // For skins: studio nodes and their parents, and skinned objects by skin.
    let (mut made, mut parents) = (HashMap::new(), HashMap::new());
    let mut skinned: BTreeMap<usize, Vec<(NodeId, Vec<Influence>)>> = BTreeMap::new();
    let mut seen = HashSet::new();
    let mut stack: Vec<(gltf::Node, NodeId)> = scene.nodes().map(|n| (n, b.root)).collect();
    stack.reverse();
    while let Some((node, parent)) = stack.pop() {
        if !seen.insert(node.index()) {
            return Err(ImportError::Parse(format!("{}: node {} is linked twice", path.display(), node.index())));
        }
        let name = node.name().map_or_else(|| format!("Node {}", node.index()), str::to_string);
        let transform = transform(&node);
        let mut kinds: Vec<NodeKind> = Vec::new();
        let mut weights: Vec<Vec<Influence>> = Vec::new();
        for primitive in node.mesh().iter().flat_map(|m| m.primitives()) {
            if let Some((mesh, material)) = mesh(&mut b, &name, &primitive, &buffers)? {
                weights.push(influences(&mut b, &primitive, &buffers));
                kinds.push(NodeKind::Mesh { mesh, material });
            }
        }
        if let Some(l) = node.light() {
            kinds.push(NodeKind::Light(light(&mut b, &l)));
        }
        if let Some(c) = node.camera() {
            match c.projection() {
                gltf::camera::Projection::Perspective(p) => kinds.push(NodeKind::Camera(CameraData {
                    fov_y_degrees: p.yfov().to_degrees(),
                    near: p.znear().max(1e-3),
                    ..CameraData::default()
                })),
                gltf::camera::Projection::Orthographic(_) => b.skip("orthographic cameras"),
            }
        }
        // One thing on a glTF node: the studio node is that thing. More: a
        // group with one child for each.
        let mut objects = Vec::new();
        let id = if kinds.len() == 1 {
            let id = b.node(parent, &name, kinds[0], transform, true);
            objects.push(id);
            id
        } else {
            let group = b.node(parent, &name, NodeKind::Group, transform, true);
            for (i, k) in kinds.iter().enumerate() {
                let id = b.node(group, &format!("{name}.{i}"), *k, Transform::default(), true);
                parents.insert(id, group);
                objects.push(id);
            }
            group
        };
        made.insert(node.index(), id);
        parents.insert(id, parent);
        if let Some(s) = node.skin() {
            // Meshes come first among the things on a node.
            let own = objects.into_iter().zip(weights).filter(|(_, w)| !w.is_empty());
            skinned.entry(s.index()).or_default().extend(own);
        }
        let children: Vec<_> = node.children().collect();
        stack.extend(children.into_iter().rev().map(|c| (c, id)));
    }
    for skin in file.skins() {
        let joints: Vec<_> = skin.joints().collect();
        let r = skin.reader(|buffer| buffers.get(buffer.index()).map(|d| &d.0[..]));
        // Without matrices the joints are bound where the mesh is: identity.
        let mut binds: Vec<Mat4> =
            r.read_inverse_bind_matrices().map_or(Vec::new(), |m| m.map(|m| Mat4::from_cols_array_2d(&m)).collect());
        binds.resize(joints.len(), Mat4::IDENTITY);
        let name = skin.name().unwrap_or("").to_string();
        let mut all = Vec::new();
        for (j, bind) in joints.iter().zip(binds) {
            match made.get(&j.index()) {
                Some(n) => all.push((*n, j.name().unwrap_or("").to_string(), bind)),
                None => b.skip(format!("skin {name:?}: a joint is not in the scene")),
            }
        }
        if all.len() == joints.len() {
            let objects = skinned.remove(&skin.index()).unwrap_or_default();
            add_gltf_skin(&mut b, project, GltfSkin { name, joints: all, objects }, &parents);
        }
    }
    add_animations(&mut b, project, &file, &buffers, &made, &stem(path));
    Ok(b.finish(None))
}

/// Every animation of the file as a clip of position, rotation and scale
/// tracks on the nodes it moves, plus one shot (after the project's film)
/// that plays the walk clip — the first whose name says walk, else the
/// first clip — looped for one round of it. Morph-target weights have no
/// track to land on and are named in the report, never dropped silently.
fn add_animations(
    b: &mut Builder,
    project: &Project,
    file: &gltf::Gltf,
    buffers: &[gltf::buffer::Data],
    made: &HashMap<usize, NodeId>,
    stem: &str,
) {
    let mut added: Vec<String> = Vec::new();
    // The clip the shot plays: a walk wins over whatever came first.
    let mut play: Option<(String, f32, bool)> = None;
    for animation in file.animations() {
        let base = match animation.name() {
            Some(name) if !name.trim().is_empty() => name.to_string(),
            _ => format!("Animation {}", animation.index() + 1),
        };
        let mut tracks: BTreeMap<TrackId, Vec<Key>> = BTreeMap::new();
        let mut seconds = 0.0f32;
        for channel in animation.channels() {
            let Some(node) = made.get(&channel.target().node().index()) else {
                b.skip(format!("animation {base:?}: a channel moves a node that is not in the scene"));
                continue;
            };
            let reader = channel.reader(|buffer| buffers.get(buffer.index()).map(|d| &d.0[..]));
            let Some(times) = reader.read_inputs().map(|t| t.collect::<Vec<f32>>()) else {
                b.skip(format!("animation {base:?}: a channel has no times"));
                continue;
            };
            let three = |v: [f32; 3]| [v[0], v[1], v[2], 0.0];
            let (property, values): (Property, Vec<[f32; 4]>) = match reader.read_outputs() {
                Some(ReadOutputs::Translations(v)) => (Property::Position, v.map(three).collect()),
                Some(ReadOutputs::Rotations(v)) => (Property::Rotation, v.into_f32().collect()),
                Some(ReadOutputs::Scales(v)) => (Property::Scale, v.map(three).collect()),
                Some(ReadOutputs::MorphTargetWeights(_)) => {
                    b.skip(format!("animation {base:?}: morph target weights"));
                    continue;
                }
                None => {
                    b.skip(format!("animation {base:?}: a channel has no values"));
                    continue;
                }
            };
            let Some(keys) = keys(&times, &values, channel.sampler().interpolation(), property) else {
                b.skip(format!("animation {base:?}: a {} channel holds unusable keys", property.name()));
                continue;
            };
            let id = TrackId { target: Target::Node(node.0), property };
            if tracks.contains_key(&id) {
                b.skip(format!(
                    "animation {base:?}: two {} channels move one node (the first is used)",
                    property.name()
                ));
                continue;
            }
            seconds = seconds.max(keys.last().map_or(0.0, |k| k.time));
            tracks.insert(id, keys);
        }
        if tracks.is_empty() {
            if animation.channels().count() > 0 {
                b.skip(format!("animation {base:?}: no channel could be imported"));
            }
            continue;
        }
        // A clip of one key at 0 still needs a length the timeline accepts.
        let seconds = if seconds > 0.0 { seconds } else { 1.0 };
        let name = free_name(|n| project.timeline().clips.contains_key(n) || added.iter().any(|a| a == n), &base);
        b.report.clips += 1;
        b.report.tracks += tracks.len();
        b.report.keys += tracks.values().map(Vec::len).sum::<usize>();
        b.after.push(Command::PutClip { name: name.clone(), to: Some(Box::new(Clip { seconds, tracks })) });
        let walk = base.to_ascii_lowercase().contains("walk");
        if play.as_ref().is_none_or(|(_, _, was_walk)| walk && !was_walk) {
            play = Some((name.clone(), seconds, walk));
        }
        added.push(name);
    }
    let Some((clip, seconds, _)) = play else { return };
    let shot_name = free_name(|n| project.timeline().shots.contains_key(n), &format!("{stem} {clip}"));
    let mut shot = Shot::new(seconds);
    shot.plays.push(Play { looped: true, ..Play::new(&clip) });
    let mut cuts = project.timeline().cuts.clone();
    cuts.push(Cut { shot: shot_name.clone(), dissolve: 0.0 });
    b.report.shots += 1;
    b.after.push(Command::PutShot { name: shot_name, to: Some(Box::new(shot)) });
    b.after.push(Command::SetCuts(cuts));
}

/// The keys of one channel, or `None` when its times or values cannot be
/// trusted (not finite, going backwards, the wrong count). Linear and step
/// keys land as they are; a cubic spline is baked to linear keys at about
/// 30 a second, because a studio key holds no tangents. Rotation keys are
/// normalised and kept on one side, so the turn between them is the short
/// way round.
fn keys(times: &[f32], values: &[[f32; 4]], interpolation: Interpolation, property: Property) -> Option<Vec<Key>> {
    let cubic = matches!(interpolation, Interpolation::CubicSpline);
    if times.is_empty() || values.len() != times.len() * if cubic { 3 } else { 1 } {
        return None;
    }
    if !times.iter().chain(values.iter().flatten()).all(|v| v.is_finite()) || times.iter().any(|t| *t < 0.0) {
        return None;
    }
    // One moment, one value: of two keys at a time the later stays.
    let mut at: Vec<(f32, usize)> = Vec::new();
    for (i, t) in times.iter().enumerate() {
        match at.last_mut() {
            Some((last, slot)) if *t == *last => *slot = i,
            Some((last, _)) if *t < *last => return None,
            _ => at.push((*t, i)),
        }
    }
    let value = |i: usize| -> Option<[f32; 4]> {
        let v = values[if cubic { 3 * i + 1 } else { i }];
        if property != Property::Rotation {
            return Some(v);
        }
        let q = Quat::from_array(v);
        (q.length_squared() > 1e-12).then(|| q.normalize().to_array())
    };
    let mut out: Vec<Key> = Vec::new();
    let push = |out: &mut Vec<Key>, time: f32, mut v: [f32; 4]| {
        if property == Property::Rotation {
            if let Some(before) = out.last() {
                if before.value.iter().zip(v).map(|(a, b)| a * b).sum::<f32>() < 0.0 {
                    v = v.map(|x| -x);
                }
            }
        }
        out.push(Key { time, value: v, ease: Ease::Linear });
    };
    if !cubic {
        let ease = if matches!(interpolation, Interpolation::Step) { Ease::Step } else { Ease::Linear };
        for (time, i) in at {
            push(&mut out, time, value(i)?);
            out.last_mut().expect("just pushed").ease = ease;
        }
        return Some(out);
    }
    for pair in at.windows(2) {
        let ((t0, i0), (t1, i1)) = (pair[0], pair[1]);
        let (p0, p1) = (value(i0)?, value(i1)?);
        // Tangents are not values: the out tangent of the first key and the
        // in tangent of the next, in seconds, as the format stores them.
        let (m0, m1) = (values[3 * i0 + 2], values[3 * i1]);
        let dt = t1 - t0;
        let steps = ((dt * 30.0).ceil() as usize).clamp(1, 240);
        for s in 0..steps {
            let u = s as f32 / steps as f32;
            let (u2, u3) = (u * u, u * u * u);
            let h = [2.0 * u3 - 3.0 * u2 + 1.0, u3 - 2.0 * u2 + u, -2.0 * u3 + 3.0 * u2, u3 - u2];
            let mut v = std::array::from_fn(|k| h[0] * p0[k] + h[1] * dt * m0[k] + h[2] * p1[k] + h[3] * dt * m1[k]);
            if property == Property::Rotation {
                let q = Quat::from_array(v);
                if q.length_squared() <= 1e-12 {
                    return None;
                }
                v = q.normalize().to_array();
            }
            push(&mut out, t0 + dt * u, v);
        }
    }
    let (time, i) = *at.last()?;
    push(&mut out, time, value(i)?);
    Some(out)
}

fn transform(node: &gltf::Node) -> Transform {
    match node.transform() {
        gltf::scene::Transform::Matrix { matrix } => Transform::from_matrix(&Mat4::from_cols_array_2d(&matrix)),
        gltf::scene::Transform::Decomposed { translation, rotation, scale } => Transform {
            translation: Vec3::from_array(translation),
            rotation: Quat::from_array(rotation).normalize(),
            scale: Vec3::from_array(scale),
        },
    }
}

fn mesh(
    b: &mut Builder,
    name: &str,
    primitive: &gltf::Primitive,
    buffers: &[gltf::buffer::Data],
) -> Result<Option<(AssetId, AssetId)>> {
    if primitive.mode() != Mode::Triangles {
        b.skip("points, lines, triangle strips and fans");
        return Ok(None);
    }
    if primitive.morph_targets().len() > 0 {
        b.skip("morph targets");
    }
    let r = primitive.reader(|buffer| buffers.get(buffer.index()).map(|d| &d.0[..]));
    let Some(positions) = r.read_positions() else {
        return Err(ImportError::Parse(format!("mesh {name:?} has no positions")));
    };
    let positions: Vec<[f32; 3]> = positions.collect();
    let n = positions.len();
    let mut data = MeshData {
        normals: r.read_normals().map(|v| v.collect()).unwrap_or_default(),
        uvs: r.read_tex_coords(0).map(|v| v.into_f32().collect()).unwrap_or_default(),
        indices: r.read_indices().map_or_else(|| (0..n as u32).collect(), |v| v.into_u32().collect()),
        positions,
        paint: Vec::new(),
    };
    data.uvs.resize(n, [0.0; 2]);
    // Check indices before anything walks them.
    let has_normals = data.normals.len() == n;
    data.normals.resize(n, [0.0, 1.0, 0.0]);
    data.validate().map_err(|e| ImportError::Parse(format!("mesh {name:?}: {e}")))?;
    if !has_normals {
        data.recompute_normals();
    }
    let m = primitive.material();
    let pbr = m.pbr_metallic_roughness();
    let [r8, g8, b8, alpha] = pbr.base_color_factor();
    if alpha < 1.0 {
        b.skip("transparency");
    }
    let material = b.material(Material {
        roughness: pbr.roughness_factor(),
        metallic: pbr.metallic_factor(),
        emissive: m.emissive_factor().map(linear_to_srgb),
        ..Material::colored(m.name().unwrap_or("Material"), [r8, g8, b8].map(linear_to_srgb))
    });
    Ok(Some((b.mesh(name, data)?, material)))
}

/// Joints and weights of all vertices; empty when the mesh has none.
fn influences(b: &mut Builder, primitive: &gltf::Primitive, buffers: &[gltf::buffer::Data]) -> Vec<Influence> {
    let r = primitive.reader(|buffer| buffers.get(buffer.index()).map(|d| &d.0[..]));
    let (Some(joints), Some(weights)) = (r.read_joints(0), r.read_weights(0)) else { return Vec::new() };
    if primitive.attributes().any(|(s, _)| s == gltf::Semantic::Joints(1)) {
        b.skip("more than 4 joints on a vertex (the first 4 are used)");
    }
    let pairs = joints.into_u16().zip(weights.into_f32());
    pairs.map(|(j, w)| Influence::from_any(j.into_iter().zip(w), 0)).collect()
}

fn light(b: &mut Builder, l: &gltf::khr_lights_punctual::Light) -> Light {
    let kind = match l.kind() {
        Kind::Directional => LightKind::Directional,
        Kind::Point => LightKind::Point,
        Kind::Spot { .. } => {
            b.skip("spot light cones (imported as point lights)");
            LightKind::Point
        }
    };
    // glTF uses lux and candela; the studio scale is relative. Bring sunlight
    // and lamps into its range.
    let intensity = match kind {
        LightKind::Directional => (l.intensity() / std::f32::consts::PI).clamp(0.0, 10.0),
        _ => (l.intensity() / 50.0).clamp(0.0, 50.0),
    };
    b.skip("physical light units (converted to relative intensity)");
    Light {
        kind,
        intensity,
        color: l.color().map(linear_to_srgb),
        casts_shadow: kind == LightKind::Directional,
        ..Light::default()
    }
}
