//! Seeded random projects and commands for property tests in all crates.

use crate::*;
use glam::{Quat, Vec3};
use killer_core::audio::*;
use killer_core::timeline::{
    Caption, Clip, Cut, Ease, Effect, EffectKind, Entrance, Key, Motion, Play, Property, Shot, Still, Target, Timeline,
    TrackId, ALIGNS, EASES, MOTIONS,
};
use killer_core::world::*;
use std::sync::Arc;

/// Shapes for tests. Those of the app are in `killer/libs/primitives.killer`.
impl Primitive {
    pub const DEFAULT_CUBE: Primitive = Primitive::Cube { size: 1.0 };
    pub const DEFAULT_SPHERE: Primitive = Primitive::Sphere { radius: 0.5, segments: 48, rings: 24 };
    pub const DEFAULT_PLANE: Primitive = Primitive::Plane { size: 10.0, subdivisions: 1 };
}

/// SplitMix64.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n.max(1) as u64) as usize
    }
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
    pub fn vec3(&mut self, s: f32) -> Vec3 {
        Vec3::new(self.range(-s, s), self.range(-s, s), self.range(-s, s))
    }
    pub fn color(&mut self) -> [f32; 3] {
        [self.unit(), self.unit(), self.unit()]
    }
}

const NAMES: [&str; 6] = ["Hero", "Castle", "line\nbreak", "", "పండు", "# hash = \"quote\""];

pub fn random_transform(r: &mut Rng) -> Transform {
    let axis = r.vec3(1.0).try_normalize().unwrap_or(Vec3::Y);
    Transform {
        translation: r.vec3(20.0),
        rotation: Quat::from_axis_angle(axis, r.range(-3.0, 3.0)),
        scale: Vec3::new(r.range(0.1, 3.0), r.range(0.1, 3.0), r.range(0.1, 3.0)),
    }
}

fn random_node(p: &Project, r: &mut Rng) -> Option<NodeId> {
    let ids: Vec<NodeId> = p.scene().iter().map(|(id, _)| id).collect();
    (!ids.is_empty()).then(|| ids[r.below(ids.len())])
}

fn random_kind(p: &Project, r: &mut Rng) -> NodeKind {
    let meshes: Vec<_> = p.meshes().keys().copied().collect();
    let mats: Vec<_> = p.materials().keys().copied().collect();
    match r.below(5) {
        0 => NodeKind::Group,
        1 => NodeKind::Light(Light {
            color: r.color(),
            intensity: r.range(0.0, 5.0),
            radius: r.unit(),
            specular: r.below(2) == 0,
            casts_shadow: r.below(2) == 0,
            ..random_lamp(r)
        }),
        2 => NodeKind::Camera(CameraData {
            fov_y_degrees: r.range(10.0, 90.0),
            near: r.range(0.01, 1.0),
            lens: random_lens(r),
        }),
        _ if meshes.is_empty() || mats.is_empty() => NodeKind::Group,
        _ => NodeKind::Mesh { mesh: meshes[r.below(meshes.len())], material: mats[r.below(mats.len())] },
    }
}

/// Kind and lamp settings; now and then one that is refused.
fn random_lamp(r: &mut Rng) -> Light {
    const KINDS: [LightKind; 4] = [LightKind::Directional, LightKind::Point, LightKind::Spot, LightKind::Area];
    let kind = KINDS[r.below(4)];
    let must = matches!(kind, LightKind::Spot | LightKind::Area) && r.below(20) > 0;
    let mut lamp = Lamp { physical: must || r.below(2) == 0, ..Lamp::default() };
    if r.below(2) == 0 {
        lamp.kelvin = r.range(1700.0, 12000.0);
        lamp.range = r.range(0.0, 30.0);
        (lamp.cone, lamp.soft) = (r.range(2.0, 160.0), r.unit());
        lamp.size = [r.range(0.1, 3.0), r.range(0.1, 3.0)];
        lamp.cascades = 1 + r.below(4) as u32;
    }
    Light { kind, lamp, ..Light::default() }
}

fn random_lens(r: &mut Rng) -> Lens {
    match r.below(3) {
        0 => Lens::default(),
        _ => Lens {
            sensor: r.range(5.0, 40.0),
            f_stop: r.range(0.6, 20.0) * r.below(2) as f32,
            focus: r.range(0.1, 90.0),
            shutter: r.range(0.0, 360.0),
            vignette: r.unit(),
            exposure: r.range(-6.0, 6.0),
        },
    }
}

fn random_layer(name: &str, r: &mut Rng) -> particles::Layer {
    use particles::{Layer, FROM_NAMES, LOOK_NAMES};
    let least = r.range(0.01, 2.0);
    Layer {
        name: name.into(),
        from: FROM_NAMES[r.below(5)].1,
        area: r.color(),
        burst: r.below(50) as u32,
        rate: r.range(0.5, 90.0),
        delay: r.unit() * r.below(2) as f32,
        stream: r.unit() * r.below(2) as f32,
        life: [least, least + r.unit()],
        speed: [r.unit(), r.range(1.0, 4.0)],
        direction: [r.unit(), 1.0, r.range(-1.0, 1.0)],
        spread: r.range(0.0, 180.0),
        gravity: r.range(-3.0, 10.0),
        wind: r.vec3(2.0).to_array(),
        drag: r.unit() * r.below(2) as f32,
        turbulence: r.unit() * r.below(2) as f32,
        swirl: r.range(0.1, 2.0),
        floor: (r.below(2) == 0).then(|| r.range(-2.0, 2.0)),
        bounce: r.unit(),
        size: (0..1 + r.below(4)).map(|_| r.unit()).collect(),
        vary: r.unit(),
        color: (0..1 + r.below(4)).map(|_| r.color()).collect(),
        alpha: (0..1 + r.below(4)).map(|_| r.unit()).collect(),
        glow: r.range(0.0, 9.0),
        add: r.below(2) == 0,
        look: LOOK_NAMES[r.below(4)].1,
        stretch: r.unit() * r.below(2) as f32,
        spin: r.range(-90.0, 90.0),
        lit: r.unit(),
    }
}

fn random_mesh(r: &mut Rng) -> MeshAsset {
    match r.below(4) {
        0 => MeshAsset::primitive(Primitive::Cube { size: r.range(0.1, 4.0) }),
        1 => MeshAsset::primitive(Primitive::Sphere { radius: r.range(0.1, 2.0), segments: 8, rings: 5 }),
        2 => MeshAsset::primitive(Primitive::Plane { size: 3.0, subdivisions: 2 }),
        _ => {
            let mut d = Primitive::DEFAULT_CUBE.build();
            d.positions.iter_mut().for_each(|p| p[1] += r.unit());
            if r.below(2) == 0 {
                d.paint = d.positions.iter().map(|_| [r.unit(), r.unit(), r.unit(), r.unit()]).collect();
            }
            MeshAsset::imported("imported", d).expect("valid mesh")
        }
    }
}

fn random_material(r: &mut Rng) -> Material {
    let mut s = [0.0; crate::asset::SURFACE_SETTINGS];
    s.iter_mut().for_each(|v| *v = r.unit());
    let (name, color, glow) = (NAMES[r.below(NAMES.len())].into(), r.color(), r.color());
    Material::from_parts(name, color, glow, r.below(killer_core::scene::PATTERN_NAMES.len()) as u8, s)
}

/// A random edit. Some are illegal on purpose (cycles, assets in use).
pub fn random_command(p: &Project, r: &mut Rng) -> Command {
    let name = NAMES[r.below(NAMES.len())].to_string();
    let node = random_node(p, r).unwrap_or(NodeId(1));
    let parent = if r.below(3) == 0 { None } else { random_node(p, r) };
    let room = p.scene().siblings(parent).map_or(0, |s| s.len());
    if r.below(3) == 0 {
        return random_timeline_command(p, r);
    }
    match r.below(16) {
        14 | 15 => Command::SetWorld(Box::new(random_world(p, r))),
        0 | 1 => Command::SetTransform { node, to: random_transform(r) },
        2 => Command::SetName { node, to: name },
        3 => Command::SetVisible { node, to: r.below(2) == 0 },
        4 => Command::SetKind { node, to: random_kind(p, r) },
        5..=7 => {
            let id = p.scene().next_id();
            let n = Node::new(name, random_kind(p, r)).with_transform(random_transform(r));
            Command::Insert { parent, index: r.below(room + 1), tree: Subtree::single(id, n) }
        }
        8 => Command::Remove { node },
        9 => Command::Reparent { node, parent, index: r.below(room + 1) },
        10 => {
            let id = if r.below(2) == 0 { p.next_asset_id() } else { AssetId(1 + r.below(6) as u64) };
            Command::PutMesh { id, to: (r.below(4) > 0).then(|| Arc::new(random_mesh(r))) }
        }
        11 => {
            let id = if r.below(2) == 0 { p.next_asset_id() } else { AssetId(1 + r.below(6) as u64) };
            Command::PutMaterial { id, to: (r.below(4) > 0).then(|| random_material(r)) }
        }
        12 => {
            let mut s = *p.settings();
            s.ambient = r.unit();
            s.frames = 1 + r.below(500) as u32;
            s.active_camera = random_node(p, r);
            if r.below(2) == 0 {
                s.look = FilmLook {
                    bloom: r.unit(),
                    threshold: r.range(0.0, 3.0),
                    sky_light: r.below(2) == 0,
                    fine_light: r.below(2) == 0,
                    corners: r.unit(),
                    softness: r.unit(),
                    temperature: r.range(-1.0, 1.0),
                    saturation: r.range(0.0, 3.0),
                    grain: r.unit(),
                    glare: r.unit(),
                    fog: r.unit(),
                    fog_start: r.range(0.0, 50.0),
                    fog_color: r.color(),
                    breach: r.unit(),
                    breach_size: r.range(0.05, 1.5),
                    breach_color: r.color(),
                    breach_dims: 3 + r.below(3) as u32,
                    ascii: r.unit(),
                    ascii_cell: r.range(4.0, 32.0),
                    ascii_color: r.color(),
                    pulse: r.unit(),
                    pulse_color: r.color(),
                    contrast: r.range(0.0, 3.0),
                    letterbox: r.range(0.25, 4.0) * r.below(2) as f32,
                    blur_steps: 1 + r.below(16) as u32,
                };
            }
            s.background = Background::Radial { center: r.color(), edge: r.color() };
            Command::SetSettings(s)
        }
        _ => Command::Batch(vec![
            Command::SetProjectName(name),
            Command::SetTransform { node, to: random_transform(r) },
            Command::Reparent { node, parent, index: 0 },
        ]),
    }
}

/// A world with everything in it now and then; some links are wrong on purpose.
pub fn random_world(p: &Project, r: &mut Rng) -> WorldDef {
    const PROPS: [&str; 4] = ["tree", "rock", "house", "fruit_stand"];
    let mut w = p.world().clone();
    let pair = |r: &mut Rng, lo: f32, hi: f32| {
        let a = r.range(lo, hi);
        [a, a + r.unit()]
    };
    for _ in 0..1 + r.below(3) {
        match r.below(8) {
            0 => {
                w.terrain = (r.below(5) > 0).then(|| Terrain {
                    name: NAMES[r.below(NAMES.len())].into(),
                    seed: r.below(1000) as u32,
                    size: r.range(10.0, 60.0),
                    cells: CHUNK * (1 + r.below(2) as u32),
                    height: r.range(0.0, 9.0),
                    base: r.range(-3.0, 3.0),
                    noise: world::NOISES[r.below(2)].1,
                    octaves: 1 + r.below(5) as u32,
                    hills: vec![Hill { at: pair(r, -9.0, 9.0), radius: r.range(1.0, 9.0), height: r.range(-3.0, 3.0) }],
                    flats: vec![Flat {
                        at: pair(r, -9.0, 9.0),
                        radius: 3.0,
                        blend: r.range(0.1, 4.0),
                        level: r.unit(),
                    }],
                    layers: vec![world::Layer {
                        color: r.color(),
                        slope: pair(r, 0.0, 60.0),
                        ..world::Layer::new(NAMES[r.below(5)])
                    }],
                    water: (r.below(2) == 0).then(|| Water { level: r.unit(), color: r.color(), roughness: r.unit() }),
                    ..Terrain::default()
                });
            }
            1 => {
                let preset = ["day", "sunset", "night"][r.below(3)].into();
                let sun = [r.range(-90.0, 90.0), r.range(0.0, 360.0)];
                let (fog, fog_start) = (r.unit() * 0.1, r.range(0.0, 50.0));
                w.sky = Some(Sky { preset, sun, haze: r.unit(), fog, fog_start, stars: r.unit(), power: r.unit() });
            }
            2 => {
                let mut s = Scatter::new(NAMES[r.below(NAMES.len())], PROPS[r.below(4)]);
                (s.density, s.spacing, s.seed) = (r.unit() * 0.1, r.range(0.0, 3.0), r.below(99) as u32);
                (s.slope, s.scale, s.lean) = (pair(r, 0.0, 40.0), pair(r, 0.1, 2.0), r.unit());
                s.avoid = (0..r.below(3)).map(|_| r.vec3(5.0).to_array()).collect();
                w.scatters.push(s);
            }
            3 => {
                let mut q = PropPlace::new(NAMES[r.below(NAMES.len())], PROPS[r.below(4)], pair(r, -9.0, 9.0));
                (q.variant, q.turn, q.solid) = (r.below(5) as u32, r.range(0.0, 360.0), r.below(2) == 0);
                w.props.push(q);
            }
            4 => {
                w.weather = vec![Weather {
                    preset: ["rain", "snow"][r.below(2)].into(),
                    count: r.below(900) as u32,
                    fall: r.range(0.5, 12.0),
                    wind: pair(r, -2.0, 2.0),
                    sway: r.unit(),
                    size: pair(r, 0.01, 0.1),
                    color: r.color(),
                    area: pair(r, 5.0, 30.0),
                    start: r.unit(),
                    seconds: r.unit() * 4.0,
                    seed: r.below(9) as u32,
                }];
            }
            5 | 6 => {
                let Some(node) = random_node(p, r) else { continue };
                let body = Body {
                    kind: BODY_KINDS[r.below(3)].1,
                    collider: COLLIDERS[r.below(5)].1,
                    density: r.range(1.0, 900.0),
                    bounce: r.unit(),
                    velocity: r.color(),
                    asleep: r.below(2) == 0,
                    ..Body::default()
                };
                if let (Some(first), true) = (w.bodies.keys().next().copied(), r.below(2) == 0) {
                    let axis = (r.below(2) == 0).then(|| r.color());
                    let tie =
                        Constraint { name: "tie".into(), first: node.0, second: Some(first), at: r.color(), axis };
                    w.constraints.push(tie);
                }
                w.bodies.insert(node.0, body);
            }
            _ => {
                let clips: Vec<&String> = p.timeline().clips.keys().collect();
                if !clips.is_empty() {
                    let follow = (r.below(3) == 0).then(|| clips[r.below(clips.len())].clone());
                    let s = Simulation { seconds: r.range(0.1, 4.0), follow, ..Simulation::default() };
                    w.simulations.insert(clips[r.below(clips.len())].clone(), s);
                }
            }
        }
    }
    w
}

fn random_track(p: &Project, r: &mut Rng) -> Option<TrackId> {
    let materials: Vec<_> = p.materials().keys().copied().collect();
    let on_material = !materials.is_empty() && r.below(4) == 0;
    let names = Property::names(on_material);
    let name = names[r.below(names.len())];
    if on_material {
        let target = Target::Material(materials[r.below(materials.len())].0);
        return Some(TrackId { target, property: Property::of_material(name)? });
    }
    let node = random_node(p, r)?;
    let property = Property::of_node(name)?;
    let fits = property.fits(animation::node_type(&p.scene().get(node)?.kind));
    // Now and then one that does not fit, to see it refused.
    (fits || r.below(20) == 0).then_some(TrackId { target: Target::Node(node.0), property })
}

fn random_value(property: Property, r: &mut Rng) -> [f32; 4] {
    match property.width() {
        4 => random_transform(r).rotation.to_array(),
        3 => killer_core::timeline::vector(r.vec3(3.0).to_array()),
        _ => killer_core::timeline::number(r.range(0.0, 60.0)),
    }
}

fn random_ease(r: &mut Rng) -> Ease {
    match r.below(EASES.len() + 1) {
        i if i < EASES.len() => EASES[i].1,
        _ => Ease::Bezier([r.unit(), r.range(-1.0, 2.0), r.unit(), r.range(-1.0, 2.0)]),
    }
}

fn random_clip(p: &Project, r: &mut Rng) -> Clip {
    let mut c = Clip { seconds: r.range(0.5, 5.0), ..Clip::default() };
    for _ in 0..r.below(6) {
        let Some(id) = random_track(p, r) else { continue };
        let mut time = 0.0;
        let keys = (0..1 + r.below(5)).map(|_| {
            time += r.range(0.01, 1.0);
            Key { time, value: random_value(id.property, r), ease: random_ease(r) }
        });
        let keys = keys.collect();
        c.tracks.insert(id, keys);
    }
    c
}

fn pick<T: Clone>(items: impl Iterator<Item = T>, r: &mut Rng) -> Option<T> {
    let all: Vec<T> = items.collect();
    (!all.is_empty()).then(|| all[r.below(all.len())].clone())
}

/// Timeline edits; some are refused.
fn random_timeline_command(p: &Project, r: &mut Rng) -> Command {
    const CLIPS: [&str; 3] = ["Walk", "wave \"2\"\n", "దూకు"];
    const SHOTS: [&str; 3] = ["Opening", "Close", ""];
    let t: &Timeline = p.timeline();
    let name = CLIPS[r.below(3)].to_string();
    let keys: Vec<(TrackId, f32)> = t.clips.get(&name).map_or(Vec::new(), |c| {
        c.tracks.iter().flat_map(|(id, k)| k.iter().map(|k| (*id, k.time))).filter(|_| r.below(3) == 0).collect()
    });
    let by = r.range(-1.0, 1.0);
    let edit = match r.below(14) {
        0 | 1 => Ok(Command::PutClip { name, to: Some(Box::new(random_clip(p, r))) }),
        2 => Ok(Command::PutClip { name, to: None }),
        3 | 4 => {
            let mut s = Shot::new(r.range(0.5, 6.0));
            let cameras = p.scene().iter().filter(|(_, n)| matches!(n.kind, NodeKind::Camera(_))).map(|(id, _)| id.0);
            s.camera = pick(cameras, r).filter(|_| r.below(2) == 0);
            s.backdrop = (r.below(3) == 0).then(|| Background::Radial { center: r.color(), edge: r.color() }.into());
            for _ in 0..r.below(4) {
                let Some(clip) = pick(t.clips.keys(), r) else { break };
                s.plays.push(Play {
                    at: r.unit(),
                    from: r.unit(),
                    seconds: (r.below(2) == 0).then(|| r.range(0.1, 3.0)),
                    speed: r.range(0.2, 3.0),
                    looped: r.below(2) == 0,
                    weight: r.unit(),
                    fade_in: r.unit() * r.below(2) as f32,
                    fade_out: r.unit() * r.below(2) as f32,
                    add: r.below(3) == 0,
                    ..Play::new(clip)
                });
            }
            s.empty = r.below(8) == 0;
            (s.fade_in, s.fade_out) = (r.unit() * r.below(2) as f32, r.unit() * r.below(2) as f32);
            s.picture = (r.below(4) == 0).then(|| Still {
                width: 16 + r.below(2000) as u32,
                height: 16 + r.below(2000) as u32,
                at: r.unit(),
            });
            s.effects = (0..r.below(3)).map(|_| random_effect(p, r)).collect();
            s.captions = (0..r.below(3)).map(|_| random_caption(r)).collect();
            Ok(Command::PutShot { name: SHOTS[r.below(3)].into(), to: Some(Box::new(s)) })
        }
        5 => Ok(Command::PutShot { name: SHOTS[r.below(3)].into(), to: None }),
        6 => Ok(Command::SetCuts(
            (0..r.below(4))
                .filter_map(|i| {
                    let dissolve = if i > 0 && r.below(2) == 0 { r.range(0.0, 0.8) } else { 0.0 };
                    Some(Cut { shot: pick(t.shots.keys(), r)?.clone(), dissolve })
                })
                .collect(),
        )),
        7 => {
            let values: Vec<_> =
                (0..3).filter_map(|_| random_track(p, r).map(|id| (id, random_value(id.property, r)))).collect();
            animation::insert_keys(t, &name, r.range(0.0, 6.0), &values, random_ease(r))
        }
        8 => animation::move_keys(t, &name, &keys, by, (r.below(2) == 0).then_some(30)),
        9 => animation::delete_keys(t, &name, &keys),
        10 => match r.below(6) {
            0 => animation::set_ease(t, &name, &keys, random_ease(r)),
            1 => animation::retime_clip(t, &name, r.range(0.2, 8.0)),
            2 => animation::stretch_shot(t, SHOTS[r.below(3)], r.range(0.2, 8.0)),
            3 => animation::effect_to_shot(t, r.below(2), r.below(3)),
            4 => animation::effect_to_film(t, r.below(2), r.below(3)),
            _ => animation::copy_keys(t, &name, &keys)
                .and_then(|k| animation::paste_keys(t, &name, r.range(0.0, 4.0), &k, (r.below(2) == 0).then_some(30)))
                .map(|(c, _)| c),
        },
        12 | 13 => Ok(Command::SetAudio(Box::new(random_audio(t, r)))),
        _ => {
            if r.below(3) == 0 {
                // Under 3 names, with 1 to 3 layers; now and then with a name twice.
                let layers = ["a", "b \"2\"", "a"].iter().take(1 + r.below(3)).map(|n| random_layer(n, r)).collect();
                return Command::PutRecipe {
                    name: CLIPS[r.below(3)].into(),
                    to: Some(layers).filter(|_| r.below(5) > 0),
                };
            }
            let e = random_effect(p, r);
            Ok(Command::SetEffects(vec![e; r.below(3)]))
        }
    };
    edit.unwrap_or(Command::SetCuts(t.cuts.clone()))
}

fn random_audio(t: &Timeline, r: &mut Rng) -> Audio {
    let mut a = Audio::default();
    for name in &["Boom", "high \"hum\""][..r.below(3)] {
        let mut s = Sound { seconds: r.range(0.1, 2.0), layers: Vec::new() };
        for _ in 0..r.below(3) {
            let source = match r.below(2) {
                0 => Source::Tone { wave: WAVES[r.below(4)].1, from: r.range(20.0, 9000.0), to: r.range(20.0, 9000.0) },
                _ => Source::Noise {
                    color: audio::NOISES[r.below(3)].1,
                    seed: r.below(1000) as u32,
                    above: (r.below(2) == 0).then(|| r.range(20.0, 900.0)),
                    below: Some(r.range(900.0, 9000.0)),
                    below_to: (r.below(2) == 0).then(|| r.range(900.0, 9000.0)),
                },
            };
            s.layers.push(audio::Layer {
                source,
                at: r.unit(),
                seconds: (r.below(2) == 0).then(|| r.range(0.1, 1.0)),
                gain: r.range(-30.0, 0.0),
                attack: r.unit() * r.below(2) as f32,
                decay: r.unit() * r.below(2) as f32,
                sustain: r.unit(),
                release: r.unit() * r.below(2) as f32,
            });
        }
        a.sounds.insert((*name).into(), s);
    }
    for name in &["Score", "Voices"][..r.below(3)] {
        let mut track = AudioTrack { bus: BUSES[r.below(3)].1, gain: r.range(-20.0, 6.0), ..AudioTrack::default() };
        for _ in 0..r.below(4) {
            let file = "sound/theme 1.ogg".to_string();
            track.clips.push(AudioClip {
                shot: pick(t.shots.keys(), r).filter(|_| r.below(2) == 0).cloned(),
                at: r.unit() * 3.0,
                from: r.unit() * r.below(2) as f32,
                seconds: (r.below(2) == 0).then(|| r.range(0.1, 3.0)),
                looped: r.below(2) == 0,
                gain: r.range(-20.0, 6.0),
                pan: r.range(-1.0, 1.0),
                fade_in: r.unit() * r.below(2) as f32,
                fade_out: r.unit() * r.below(2) as f32,
                ..AudioClip::new(pick(a.sounds.keys(), r).cloned().unwrap_or(file))
            });
        }
        a.tracks.insert((*name).into(), track);
    }
    if r.below(2) == 0 {
        a.mix = Mix { music: r.range(-20.0, 0.0), master: r.range(-6.0, 0.0), ..Mix::default() };
    }
    a
}

fn random_effect(p: &Project, r: &mut Rng) -> Effect {
    let follow = random_node(p, r).map(|n| n.0);
    let kind = match r.below(4) {
        0 => EffectKind::Particles { preset: "shockwave".into() },
        3 => EffectKind::Emitter { recipe: "fire".into(), scale: r.range(0.2, 3.0), strength: r.unit() },
        1 => EffectKind::Debris { count: 1 + r.below(9) as u32, power: r.unit(), gravity: 9.8, color: r.color() },
        _ => EffectKind::Cape { size: [1.0, 2.0], grid: [3, 4], wind: r.color(), color: r.color(), hides: follow },
    };
    let at = r.color();
    Effect { name: "fx \"1\"".into(), start: r.unit(), seconds: 1.0, seed: 7, at, follow, kind }
}

fn random_caption(r: &mut Rng) -> Caption {
    const TEXTS: [&str; 4] = ["Hello", "two\nlines \"!\"", "దూకు ☃ é", "\\ \t"];
    let entrance = |r: &mut Rng| match MOTIONS[r.below(MOTIONS.len())].1 {
        Motion::Cut => Entrance::default(),
        motion => Entrance { motion, seconds: r.unit() },
    };
    Caption {
        text: TEXTS[r.below(4)].into(),
        at: r.range(0.0, 3.0),
        seconds: (r.below(2) == 0).then(|| r.range(0.0, 3.0)),
        font: ["sans", "mono", "no such font"][r.below(3)].into(),
        size: r.range(0.01, 0.3),
        position: [r.range(-0.5, 1.5), r.unit()],
        align: ALIGNS[r.below(3)].1,
        color: r.color(),
        plate: r.unit() * r.below(2) as f32,
        enter: entrance(r),
        leave: entrance(r),
        ..Caption::default()
    }
}

pub fn random_project(seed: u64) -> Project {
    let mut r = Rng::new(seed);
    let mut p = sample_project("random");
    for _ in 0..40 {
        let c = random_command(&p, &mut r);
        let _ = c.apply(&mut p);
    }
    p
}

/// A grid of spheres with about `triangles` unique (not instanced) triangles.
pub fn heavy_project(triangles: usize) -> Project {
    let mut p = sample_project("heavy");
    let (segments, rings) = (50u32, 26u32);
    let each = (segments * 2 * (rings - 1)) as usize;
    let count = triangles.div_ceil(each);
    let side = (count as f32).sqrt().ceil() as usize;
    for i in 0..count {
        let (mesh, node) = (p.next_asset_id(), p.scene().next_id());
        let mut d = Primitive::Sphere { radius: 0.4, segments, rings }.build();
        d.positions.iter_mut().for_each(|v| v[1] *= 1.0 + i as f32 * 0.01);
        let at = Vec3::new((i % side) as f32 - side as f32 / 2.0, 0.6, (i / side) as f32 - side as f32 / 2.0);
        let kind = NodeKind::Mesh { mesh, material: AssetId(5 + (i % 2) as u64) };
        let index = p.scene().roots().len();
        Command::Batch(vec![
            Command::PutMesh { id: mesh, to: Some(Arc::new(MeshAsset::imported("s", d).expect("valid mesh"))) },
            Command::Insert {
                parent: None,
                index,
                tree: Subtree::single(node, Node::new(format!("S{i}"), kind).with_transform(Transform::at(at))),
            },
        ])
        .apply(&mut p)
        .expect("heavy project");
    }
    p
}

/// Small fixed scene for tests: floor, cube, sphere, sun and camera. New projects
/// start from `killer/studio/starter.killer`, not from this.
pub fn sample_project(name: impl Into<String>) -> Project {
    let mut p = Project::new(name);
    let mut add = |node: Node| {
        let id = p.scene.next_id();
        p.scene.nodes.insert(id, node);
        p.scene.roots.push(id);
    };
    let mesh = |m, mat| NodeKind::Mesh { mesh: AssetId(m), material: AssetId(mat) };
    add(Node::new("Floor", mesh(1, 4)));
    add(Node::new("Cube", mesh(2, 5)).with_transform(Transform::at(Vec3::new(-0.9, 0.5, 0.0))));
    add(Node::new("Sphere", mesh(3, 6)).with_transform(Transform::at(Vec3::new(0.7, 0.5, 0.3))));
    add(Node::new("Sun", NodeKind::Light(Light::default()))
        .with_transform(Transform::looking_at(Vec3::new(3.0, 6.0, 2.5), Vec3::ZERO)));
    add(Node::new("Camera", NodeKind::Camera(CameraData::default()))
        .with_transform(Transform::looking_at(Vec3::new(3.4, 2.4, 5.2), Vec3::new(0.0, 0.4, 0.0))));
    p.settings.active_camera = Some(NodeId(5));
    for (id, prim) in [(1, Primitive::DEFAULT_PLANE), (2, Primitive::DEFAULT_CUBE), (3, Primitive::DEFAULT_SPHERE)] {
        p.meshes.insert(AssetId(id), Arc::new(MeshAsset::primitive(prim)));
    }
    let floor = Material { roughness: 0.85, ..Material::colored("Floor", [0.42, 0.43, 0.46]) };
    let cube = Material { roughness: 0.35, ..Material::colored("Cube", [0.86, 0.38, 0.16]) };
    let sphere = Material { roughness: 0.22, clearcoat: 0.8, ..Material::colored("Sphere", [0.12, 0.42, 0.82]) };
    for (id, m) in [(4, floor), (5, cube), (6, sphere)] {
        p.materials.insert(AssetId(id), m);
    }
    p
}
