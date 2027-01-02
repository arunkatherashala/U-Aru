//! A Killer movie as shots, clips and tracks.
//!
//! * every clip a character plays becomes a timeline clip with its keys,
//! * every `studio.play` becomes a shot, named after its caption,
//! * the camera path becomes keys for place, aim and lens; hand-held wander,
//!   shakes and crane lift lie on top as a clip of offsets,
//! * particles, debris and capes become effects.

use crate::killer::KillerScene;
use crate::posters::Place;
use crate::{Builder, Import, ImportError, Result};
use killer_core::animation::{capture_rest, Clip as KClip};
use killer_core::audio::Audio;
use killer_core::math::{Quat as KQuat, Vec3 as KVec3};
use killer_core::scene::{Camera, Node as KNode, Scene as KScene};
use killer_vm::{color_named, CharacterDef};
use std::collections::{BTreeMap, HashMap, HashSet};
use studio_core::animation::{free_name, on_node};
use studio_core::timeline::{
    number, sample, vector, Caption, Clip, Cut, Ease, Effect, EffectKind, Key, Play, Property, Shot, Still, TrackId,
    WorldLight,
};
use studio_core::{
    Background, CameraData, Command, Light, LightKind, NodeId, NodeKind, Project, RenderSettings, Transform,
};
use studio_killer::film::{placed, rgb, vec3};

/// Nodes of one character by part name (the first one, as clips use them).
pub(crate) type Parts = HashMap<String, NodeId>;

/// A character of the film in the project.
pub(crate) struct Member {
    pub name: String,
    /// Without its facial expression, as clips expect it.
    pub rest: KNode,
    /// As it stands in the project.
    pub shown: KNode,
    pub parts: Parts,
    /// Every part, from the top, also those that share a name.
    pub ids: Vec<NodeId>,
    /// Parts that the facial expression moves.
    pub face: HashSet<String>,
}

/// Values of tracks at moments.
type Samples = BTreeMap<TrackId, Vec<(f32, [f32; 4])>>;

const PATH: &str = "Camera path";
const WANDER: &str = "Camera hand-held";

/// Clips made so far, under names the project does not use yet.
pub(crate) struct Clips<'a> {
    project: &'a Project,
    made: BTreeMap<String, Clip>,
}

impl Clips<'_> {
    pub(crate) fn add(&mut self, name: &str, clip: Clip) -> String {
        let taken = |n: &str| self.project.timeline().clips.contains_key(n) || self.made.contains_key(n);
        let name = free_name(taken, name);
        self.made.insert(name.clone(), clip);
        name
    }
}

/// The sound of the project with the sound of a film that starts at `begin`.
fn join_audio(old: &Audio, new: &Audio, begin: f32, shot_names: &HashMap<String, String>) -> Audio {
    let mut out = old.clone();
    let mut sounds: HashMap<&str, String> = HashMap::new();
    for (name, s) in &new.sounds {
        // The same sound is kept once.
        let to = free_name(|n| out.sounds.get(n).is_some_and(|o| o != s), name);
        out.sounds.insert(to.clone(), s.clone());
        sounds.insert(name, to);
    }
    for (name, t) in &new.tracks {
        let mut t = t.clone();
        for c in &mut t.clips {
            if let Some(to) = sounds.get(c.source.as_str()) {
                c.source = to.clone();
            }
            match &mut c.shot {
                Some(shot) => *shot = shot_names.get(shot).unwrap_or(shot).clone(),
                None => c.at += begin,
            }
        }
        out.tracks.insert(free_name(|n| old.tracks.contains_key(n), name), t);
    }
    if old.is_empty() {
        out.mix = new.mix;
    }
    out
}

impl KillerScene {
    /// Imports the whole movie with its movement. Its shots go after the shots
    /// the project already has.
    pub fn import_movie(&self, project: &Project) -> Result<Import> {
        let plan = &self.plan;
        if plan.segments.is_empty() {
            return self.import_stage(project);
        }
        let mut b = Builder::new(project, &plan.title);
        let root = b.root;
        let fps = project.settings().fps;
        let begin = project.timeline().seconds();

        // Sets. With more than one, each shot shows its own.
        let mut sets: Vec<Place> = Vec::new();
        for s in &plan.segments {
            if !sets.iter().any(|p| p.name == s.background) {
                sets.push(Place::add(&mut b, root, &s.background, self.set(&s.background), true)?);
            }
        }

        // Cast, in the rest pose with its facial expression.
        let mut clips = Clips { project, made: BTreeMap::new() };
        let mut cast: Vec<Member> = Vec::new();
        for rest in self.cast_nodes() {
            let mut shown = rest.clone();
            let face = plan.character(&rest.name).map(|c| apply_face(c, &mut shown)).unwrap_or_default();
            let mut parts = Parts::new();
            let ids = add_tree(&mut b, root, &shown, &mut parts)?;
            crate::rigs::add_part_skins(&mut b, project, &rest, &parts);
            cast.push(Member { name: rest.name.clone(), rest, shown, parts, ids, face });
        }
        let performed = self.performed(fps, &cast);
        let mut names: HashMap<(String, String), Option<(String, f32)>> = HashMap::new();
        let mut clip_of = |clips: &mut Clips, hero: &str, clip: &str| -> Option<(String, f32)> {
            let made = names.entry((hero.into(), clip.into())).or_insert_with(|| {
                let source = plan.clip_for(hero, clip)?;
                let m = cast.iter().find(|m| m.name == hero)?;
                let seconds = source.duration.max(0.01);
                let made = convert_clip(&source, &m.rest, &m.parts, &m.face);
                Some((clips.add(&format!("{hero} {clip}"), made), seconds))
            });
            made.clone()
        };

        // Camera.
        let first = self.camera_base(0, 0.0);
        let mut data = CameraData { fov_y_degrees: first.fov_degrees, near: 0.15, ..CameraData::default() };
        if let Some(f) = &self.finish {
            data.lens.focus = first.focus_distance().max(0.1);
            (data.lens.f_stop, data.lens.vignette, data.lens.exposure) = (f.f_stop, f.vignette, f.exposure);
            data.lens.shutter = f.shutter;
        }
        let place = Transform::looking_at(vec3(first.position), vec3(first.target));
        let camera = b.node(root, "Killer camera", NodeKind::Camera(data), place, true);
        let whole = (self.duration() * fps as f32).round().max(1.0) as u32;
        let path = plan.camera_path.as_ref().map(|p| {
            let keys = |value: &dyn Fn(&killer_core::camera::CameraKey) -> [f32; 4]| -> Vec<Key> {
                let mut keys: Vec<Key> = Vec::new();
                for k in &p.keys {
                    keys.retain(|o| o.time != k.time);
                    keys.push(Key { time: k.time.max(0.0), value: value(k), ease: Ease::Smoother });
                }
                keys
            };
            let mut tracks = BTreeMap::from([
                (on_node(camera, Property::Position), keys(&|k| vector(vec3(k.position).to_array()))),
                (on_node(camera, Property::LookAt), keys(&|k| vector(vec3(k.target).to_array()))),
                (on_node(camera, Property::Lens), keys(&|k| number(k.lens_mm))),
            ]);
            if self.finish.is_some() {
                // Sharp where the camera looks.
                let focus = keys(&|k| number((k.target - k.position).length().max(0.1)));
                tracks.insert(on_node(camera, Property::Focus), focus);
            }
            Clip { seconds: self.duration(), tracks }
        });
        let path_name = path.as_ref().map(|c| clips.add(PATH, c.clone()));

        // Shots.
        let taken = |n: &str| project.timeline().shots.contains_key(n);
        let mut shots: BTreeMap<String, Shot> = BTreeMap::new();
        let mut cuts = project.timeline().cuts.clone();
        let own_look = sets.len() > 1 || !cuts.is_empty();
        let mut wander: Vec<(f32, KVec3, KVec3)> = Vec::new();
        let mut set_clips: HashMap<&str, String> = HashMap::new();
        let mut start = 0.0f32;
        let mut shot_names: HashMap<String, String> = HashMap::new();
        for (i, s) in plan.segments.iter().enumerate() {
            let mut shot = Shot::new(s.seconds);
            shot.camera = Some(camera.0);
            if let Some(m) = self.moves.get(i) {
                [shot.fade_in, shot.fade_out] = m.fades;
            }
            let scene = &sets.iter().find(|p| p.name == s.background).expect("made above").scene;
            if own_look {
                shot.backdrop = Some(backdrop(scene).into());
                shot.world_light = Some(world_light(scene));
            }
            if sets.len() > 1 {
                let show = |g: &NodeId, on: bool| {
                    let keys = vec![Key { time: 0.0, value: number(f32::from(u8::from(on))), ease: Ease::Step }];
                    (on_node(*g, Property::Visible), keys)
                };
                let name = set_clips.entry(&s.background).or_insert_with(|| {
                    let tracks = sets.iter().map(|p| show(&p.group, p.name == s.background)).collect();
                    clips.add(&format!("Set {}", s.background), Clip { seconds: 1.0, tracks })
                });
                shot.plays.push(Play::new(name.clone()));
            }
            for hero in cast.iter().map(|m| &m.name) {
                if let Some(acts) = &performed {
                    let Some(clip) = acts.get(&(i, hero.clone())).filter(|c| !c.tracks.is_empty()) else { continue };
                    let name = clips.add(&format!("{hero} {}", i + 1), clip.clone());
                    shot.plays.push(Play::new(name));
                    continue;
                }
                let playing = if s.hero == *hero {
                    Some(s.clip.as_str())
                } else {
                    s.also.iter().find(|(h, _)| h == hero).map(|(_, c)| c.as_str())
                };
                let Some((name, seconds)) = clip_of(&mut clips, hero, playing.unwrap_or("idle")) else { continue };
                if clips.made[&name].tracks.is_empty() {
                    continue;
                }
                if playing.is_some() && s.hero != *hero {
                    // In the original the others start again whenever the clip of the lead does.
                    let round = plan.clip_for(&s.hero, &s.clip).map_or(s.seconds, |c| c.duration.max(0.01));
                    let rounds = (s.seconds / round).ceil().max(1.0) as u32;
                    shot.plays.extend((0..rounds).map(|r| Play { at: r as f32 * round, ..Play::new(&name) }));
                } else {
                    // Who has nothing to do breathes on across the cuts.
                    let from = if playing.is_none() { start % seconds } else { 0.0 };
                    shot.plays.push(Play { from, looped: from + s.seconds >= seconds, ..Play::new(name) });
                }
            }
            match (&path_name, &path) {
                (Some(name), Some(_)) => shot.plays.push(Play { from: start, ..Play::new(name) }),
                _ => {
                    let c = self.orbit_clip(i, start, camera, fps);
                    shot.plays.push(Play::new(clips.add(&format!("Camera {}", i + 1), c)));
                }
            }
            shot.plays.push(Play { from: start, add: true, ..Play::new(WANDER) });
            let caption = s.caption.as_deref().map(str::trim).filter(|c| !c.is_empty());
            if let (Some(text), true) = (caption, self.finish.is_some()) {
                shot.captions.push(caption_of(text, project.settings())?);
            }
            let wanted = caption.map_or_else(|| format!("Shot {}", i + 1), str::to_string);
            let name = free_name(|n| taken(n) || shots.contains_key(n), &wanted);
            cuts.push(Cut { shot: name.clone(), dissolve: 0.0 });
            shot_names.entry(wanted).or_insert_with(|| name.clone());
            shots.insert(name, shot);
            start += s.seconds;
        }

        // What the camera does beyond its keys, frame by frame.
        for f in 0..=whole {
            let t = f as f32 / fps as f32;
            let Some((i, _)) = plan.locate(t) else { break };
            let real = self.camera_at(i, t);
            let keyed = match &path {
                Some(c) => {
                    let at = |p| sample(p, &c.tracks[&on_node(camera, p)], t).unwrap_or_default();
                    let v = |a: [f32; 4]| KVec3::new(a[0], a[1], a[2]);
                    (v(at(Property::Position)), v(at(Property::LookAt)))
                }
                None => {
                    let c = self.camera_base(i, t);
                    (c.position, c.target)
                }
            };
            wander.push((t, real.position - keyed.0, real.target - keyed.1));
        }
        let still = wander.iter().all(|(_, p, a)| p.length() < 1e-5 && a.length() < 1e-5);
        if still {
            shots.values_mut().for_each(|s| s.plays.retain(|p| p.clip != WANDER));
        } else {
            let tracks = BTreeMap::from([
                (
                    on_node(camera, Property::Position),
                    thin(Property::Position, wander.iter().map(|(t, p, _)| (*t, vector(vec3(*p).to_array())))),
                ),
                (
                    on_node(camera, Property::LookAt),
                    thin(Property::LookAt, wander.iter().map(|(t, _, a)| (*t, vector(vec3(*a).to_array())))),
                ),
            ]);
            let name = clips.add(WANDER, Clip { seconds: self.duration(), tracks });
            shots
                .values_mut()
                .flat_map(|s| &mut s.plays)
                .filter(|p| p.clip == WANDER)
                .for_each(|p| p.clip = name.clone());
        }

        // A picture of one moment of the film.
        if let Some((i, t)) = self.poster.and_then(|t| Some((plan.locate(t)?.0, t))) {
            let s = project.settings();
            let before: f32 = plan.segments[..i].iter().map(|s| s.seconds).sum();
            if let Some(shot) = shots.get_mut(&cuts[cuts.len() - plan.segments.len() + i].shot) {
                shot.picture = Some(Still { width: s.width, height: s.height, at: (t - before).max(0.0) });
            }
        }
        self.add_posters(&mut b, project, &mut clips, &cast, &mut sets, &mut shots)?;
        b.report.shots = shots.len();
        b.report.clips = clips.made.len();
        b.report.tracks = clips.made.values().map(|c| c.tracks.len()).sum();
        b.report.keys = clips.made.values().flat_map(|c| c.tracks.values()).map(Vec::len).sum();
        let put = clips.made.into_iter().map(|(name, c)| Command::PutClip { name, to: Some(Box::new(c)) });
        b.after.extend(put);
        b.after.extend(shots.into_iter().map(|(name, s)| Command::PutShot { name, to: Some(Box::new(s)) }));
        b.after.push(Command::SetCuts(cuts));
        let effects = self.effects(begin, &cast);
        if !effects.is_empty() {
            b.after.push(Command::SetEffects([project.timeline().effects.clone(), effects].concat()));
        }
        let audio = &plan.stage.timeline.audio;
        if !audio.is_empty() {
            let all = join_audio(&project.timeline().audio, audio, begin, &shot_names);
            b.after.push(Command::SetAudio(Box::new(all)));
        }
        self.list_skipped(&mut b);

        let mut settings = *project.settings();
        settings.frames = (((begin + self.duration()) * fps as f32).round() as u32).max(1);
        settings.active_camera = Some(camera);
        if project.timeline().cuts.is_empty() {
            let w = world_light(&sets[0].scene);
            settings.background = backdrop(&sets[0].scene);
            settings.ambient = w.ambient;
            (settings.env_top, settings.env_horizon, settings.env_bottom) = (w.top, w.horizon, w.bottom);
            settings.env_intensity = w.intensity;
            if let Some(f) = &self.finish {
                settings.look = f.look;
            }
        }
        let film = settings;
        let stage = crate::killer::add_stage(&mut b, &plan.stage, project, settings)?.0;
        if !plan.stage.timeline.is_empty() {
            b.skip("clips and shots written next to studio.play");
        }
        // Cameras and lights placed by the script are kept; the movie has its own camera.
        let settings = RenderSettings { active_camera: film.active_camera, frames: film.frames, ..stage };
        crate::stage_film::bake(b.finish(Some(settings)), project)
    }

    /// What each character does in each segment, looked at once per frame of the
    /// project. None if the clips alone say it all.
    fn performed(&self, fps: u32, cast: &[Member]) -> Option<HashMap<(usize, String), Clip>> {
        let p = self.performance.as_deref()?;
        let mut still = KNode::new("cast");
        still.children = cast.iter().map(|m| bare(&m.rest)).collect();
        let rest = p.rest_poses(&still);
        let mut seen: HashMap<(usize, String), Samples> = HashMap::new();
        let mut start = 0.0f32;
        for (i, s) in self.plan.segments.iter().enumerate() {
            let frame = |f: usize| f as f32 / fps as f32;
            let first = (start * fps as f32).floor() as usize;
            let inner = (first..).map(frame).skip_while(|t| *t <= start + 1e-4);
            // The very end already belongs to the next segment.
            let end = (start + s.seconds - 1e-4).max(start);
            let times = std::iter::once(start).chain(inner.take_while(|t| *t < end)).chain([end]);
            for t in times {
                let mut posed = still.clone();
                p.pose_cast(&mut posed, &rest, t);
                for (m, node) in cast.iter().zip(&posed.children) {
                    let tracks = seen.entry((i, m.name.clone())).or_default();
                    let mut done = HashSet::new();
                    each(node, &mut |n| {
                        let Some(id) = m.parts.get(&n.name).filter(|_| done.insert(n.name.clone())) else { return };
                        let (at, r, size) = (n.transform.position, n.transform.rotation, n.transform.scale);
                        for (property, v) in [
                            (Property::Position, vector(vec3(at).to_array())),
                            (Property::Rotation, [r.x, r.y, r.z, r.w]),
                            (Property::Scale, vector(vec3(size).to_array())),
                        ] {
                            tracks.entry(on_node(*id, property)).or_default().push((t - start, v));
                        }
                    });
                }
            }
            start += s.seconds;
        }
        let base: HashMap<TrackId, [f32; 4]> = cast
            .iter()
            .flat_map(|m| {
                let (rest, parts) = (&m.rest, &m.parts);
                let mut shown = bare(rest);
                if let Some(c) = self.plan.character(&rest.name) {
                    apply_face(c, &mut shown);
                }
                let mut out = Vec::new();
                each(&shown, &mut |n| {
                    let Some(id) = parts.get(&n.name) else { return };
                    let r = n.transform.rotation;
                    out.push((on_node(*id, Property::Position), vector(vec3(n.transform.position).to_array())));
                    out.push((on_node(*id, Property::Rotation), [r.x, r.y, r.z, r.w]));
                    out.push((on_node(*id, Property::Scale), vector(vec3(n.transform.scale).to_array())));
                });
                // The first part of a name counts.
                out.reverse();
                out
            })
            .collect();
        let clip = |((i, hero), tracks): ((usize, String), Samples)| {
            let differs = |id: &TrackId, all: &[(f32, [f32; 4])]| {
                let b = base.get(id).copied().unwrap_or_default();
                all.iter().any(|(_, v)| v.iter().zip(b).any(|(x, y)| (x - y).abs() > 1e-6))
            };
            let tracks = tracks.into_iter().filter(|(id, all)| differs(id, all));
            let tracks = tracks.map(|(id, all)| (id, thin(id.property, all.into_iter()))).collect();
            let seconds = self.plan.segments[i].seconds;
            ((i, hero), Clip { seconds: seconds.max(0.01), tracks })
        };
        Some(seen.into_iter().map(clip).collect())
    }

    /// Camera orbit of one play segment.
    fn orbit_clip(&self, index: usize, start: f32, camera: NodeId, fps: u32) -> Clip {
        let seconds = self.plan.segments[index].seconds;
        let frames = (seconds * fps as f32).ceil().max(1.0) as u32;
        let steps: Vec<(f32, Camera)> = (0..=frames)
            .map(|f| (f as f32 / fps as f32).min(seconds))
            .map(|t| (t, self.camera_base(index, start + t)))
            .collect();
        let mut tracks = BTreeMap::from([
            (
                on_node(camera, Property::Position),
                thin(Property::Position, steps.iter().map(|(t, c)| (*t, vector(vec3(c.position).to_array())))),
            ),
            (
                on_node(camera, Property::LookAt),
                thin(Property::LookAt, steps.iter().map(|(t, c)| (*t, vector(vec3(c.target).to_array())))),
            ),
            (on_node(camera, Property::Lens), thin(Property::Lens, steps.iter().map(|(t, c)| (*t, number(c.lens_mm))))),
        ]);
        if self.finish.is_some() {
            let focus = steps.iter().map(|(t, c)| (*t, number(c.focus_distance().max(0.1))));
            tracks.insert(on_node(camera, Property::Focus), thin(Property::Focus, focus));
            // A close-up opens the lens wider.
            let moved = self.moves.get(index).is_some_and(|m| m.shot.is_some());
            if let Some(f) = self.finish.filter(|_| moved && steps.iter().any(|(_, c)| c.aperture > 0.0)) {
                let usual = if f.f_stop > 0.0 { 1.4 / f.f_stop } else { 0.0 };
                let stop = |c: &Camera| (1.4 / (usual + c.aperture).max(0.001)).clamp(1.0, 64.0);
                let stops = steps.iter().map(|(t, c)| (*t, number(stop(c))));
                tracks.insert(on_node(camera, Property::FStop), thin(Property::FStop, stops));
            }
        }
        Clip { seconds, tracks }
    }

    fn effects(&self, begin: f32, cast: &[Member]) -> Vec<Effect> {
        let plan = &self.plan;
        let parts = |hero: &str| cast.iter().find(|m| m.name == hero).map(|m| &m.parts);
        let color = |name: &str| rgb(color_named(name));
        let mut out = Vec::new();
        for c in &plan.cloths {
            let Some(parts) = parts(&c.hero) else { continue };
            let s = &plan.cape;
            out.push(Effect {
                name: format!("{} cape", c.hero),
                start: begin,
                seconds: self.duration(),
                seed: 1,
                at: vec3(s.at).to_array(),
                follow: parts.get(&c.hero).map(|n| n.0),
                kind: EffectKind::Cape {
                    size: [s.width, s.height],
                    grid: [s.columns, s.rows],
                    wind: vec3(c.wind).to_array(),
                    color: color(&c.color),
                    hides: parts.get("Cape").map(|n| n.0),
                },
            });
        }
        for d in &plan.debris {
            out.push(Effect {
                name: format!("{} debris", d.color),
                start: begin + d.start,
                seconds: (self.duration() - d.start).max(0.0),
                seed: d.seed,
                at: vec3(d.origin).to_array(),
                follow: None,
                kind: EffectKind::Debris {
                    count: d.count as u32,
                    power: d.power,
                    gravity: plan.gravity,
                    color: color(&d.color),
                },
            });
        }
        for v in &plan.vfx {
            out.push(Effect {
                name: v.preset.clone(),
                start: begin + v.start,
                seconds: v.duration,
                seed: v.seed,
                at: vec3(v.origin).to_array(),
                follow: v.hero.as_deref().and_then(|h| parts(h)?.get(h)).map(|n| n.0),
                kind: EffectKind::Particles { preset: v.preset.clone() },
            });
        }
        out
    }
}

/// The ids of all nodes, from the top.
pub(crate) fn add_tree(b: &mut Builder, parent: NodeId, top: &KNode, parts: &mut Parts) -> Result<Vec<NodeId>> {
    let mut ids = Vec::new();
    let mut stack = vec![(top, parent)];
    while let Some((node, parent)) = stack.pop() {
        let kind = crate::killer::mesh_kind(b, node)?;
        let id = b.node(parent, &node.name, kind, placed(&node.transform), node.visible);
        parts.entry(node.name.clone()).or_insert(id);
        ids.push(id);
        stack.extend(node.children.iter().rev().map(|c| (c, id)));
    }
    Ok(ids)
}

pub(crate) fn add_lights(b: &mut Builder, parent: NodeId, scene: &KScene) {
    for (i, l) in scene.lights.iter().enumerate() {
        let direction = vec3(l.direction);
        // Directional lights have no place; put the node where it is easy to find.
        let eye = l.position.map_or(-direction * 12.0, vec3);
        let light = Light {
            kind: if l.position.is_some() { LightKind::Point } else { LightKind::Directional },
            color: rgb(l.color),
            intensity: l.intensity,
            radius: l.area_radius,
            // The original renderer treats light 1 as fill and shadows light 0 only.
            specular: i != 1,
            casts_shadow: i == 0,
            ..Light::default()
        };
        let name = ["Key light", "Fill light", "Rim light"].get(i).copied().unwrap_or("Light");
        b.node(parent, name, NodeKind::Light(light), Transform::looking_at(eye, eye + direction), true);
    }
}

pub(crate) fn backdrop(scene: &KScene) -> Background {
    if scene.studio_backdrop {
        Background::Radial { center: rgb(scene.backdrop_center), edge: rgb(scene.backdrop_edge) }
    } else {
        Background::Vertical { top: rgb(scene.sky_top), bottom: rgb(scene.sky_bottom) }
    }
}

/// What a ClickNMix film says at the bottom of the picture. Letters are smaller
/// in upright pictures, where a line has less room.
fn caption_of(text: &str, s: &RenderSettings) -> Result<Caption> {
    let style = killer_vm::content::caption_style("speech").map_err(|e| ImportError::Parse(e.0))?;
    let room = (s.width as f32 / s.height.max(1) as f32).clamp(0.6, 1.0);
    Ok(Caption {
        text: text.split_whitespace().collect::<Vec<_>>().join(" "),
        size: style.size * room,
        ..style.clone()
    })
}

/// Backdrop and light of a set, for shots that show it without its objects.
pub fn set_look(set: &KScene) -> (studio_core::timeline::Backdrop, WorldLight) {
    (backdrop(set).into(), world_light(set))
}

pub(crate) fn world_light(scene: &KScene) -> WorldLight {
    WorldLight {
        ambient: scene.ambient,
        top: rgb(scene.env_top),
        horizon: rgb(scene.env_horizon),
        bottom: rgb(scene.env_bottom),
        intensity: scene.env_intensity,
    }
}

/// The tree without its shapes: quick to copy.
fn bare(n: &KNode) -> KNode {
    let mut out = KNode::new(&n.name);
    out.transform = n.transform;
    out.children = n.children.iter().map(bare).collect();
    out
}

pub(crate) fn each(n: &KNode, f: &mut impl FnMut(&KNode)) {
    f(n);
    n.children.iter().for_each(|c| each(c, f));
}

/// Applies the facial expression and names the parts it moves. The expression
/// wins over clips on those parts.
fn apply_face(c: &CharacterDef, node: &mut KNode) -> HashSet<String> {
    let rest = capture_rest(node);
    c.facial.apply(node, &rest);
    let moved = capture_rest(node);
    rest.iter().zip(&moved).filter(|(a, b)| (a.1, a.2, a.3) != (b.1, b.2, b.3)).map(|(a, _)| a.0.clone()).collect()
}

/// Offsets from the rest pose become places, turns and sizes of the nodes.
fn convert_clip(clip: &KClip, rest: &KNode, parts: &Parts, face: &HashSet<String>) -> Clip {
    let mut tracks: BTreeMap<TrackId, Vec<Key>> = BTreeMap::new();
    for t in clip.tracks.iter().filter(|t| !face.contains(&t.node)) {
        let (Some(node), Some(id)) = (rest.find(&t.node), parts.get(&t.node)) else { continue };
        let base = &node.transform;
        let mut keys: [Vec<Key>; 3] = Default::default();
        for k in &t.keys {
            let turn = KQuat::from_euler(k.rotation.x, k.rotation.y, k.rotation.z) * base.rotation;
            let values = [
                vector(vec3(base.position + k.position).to_array()),
                [turn.x, turn.y, turn.z, turn.w],
                vector([base.scale.x * k.scale.x, base.scale.y * k.scale.y, base.scale.z * k.scale.z]),
            ];
            for (keys, value) in keys.iter_mut().zip(values) {
                // Of two keys at one time the later one counts.
                keys.retain(|o| o.time != k.time);
                keys.push(Key { time: k.time.max(0.0), value, ease: Ease::InOut });
            }
        }
        let [position, rotation, scale] = keys;
        let r = base.rotation;
        for (property, keys, still) in [
            (Property::Position, position, vector(vec3(base.position).to_array())),
            (Property::Rotation, rotation, [r.x, r.y, r.z, r.w]),
            (Property::Scale, scale, vector(vec3(base.scale).to_array())),
        ] {
            // A track that never leaves the rest pose says nothing.
            if keys.iter().any(|k| k.value.iter().zip(still).any(|(a, b)| (a - b).abs() > 1e-6)) {
                tracks.insert(on_node(*id, property), keys);
            }
        }
    }
    Clip { seconds: clip.duration.max(0.01), tracks }
}

/// Linear keys through a sampled curve, without those that the others already
/// give to within 0.1 mm.
fn thin(property: Property, samples: impl Iterator<Item = (f32, [f32; 4])>) -> Vec<Key> {
    let all: Vec<Key> = samples.map(|(time, value)| Key { time, value, ease: Ease::Linear }).collect();
    let fits = |a: usize, b: usize| {
        all[a + 1..b].iter().all(|k| {
            let v = sample(property, &[all[a], all[b]], k.time).unwrap_or_default();
            v.iter().zip(k.value).all(|(x, y)| (x - y).abs() <= 1e-4)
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
    // A flat end needs one key only.
    while out.len() > 1 && out[out.len() - 2].value == out[out.len() - 1].value && out.len() == 2 {
        out.pop();
    }
    out
}
