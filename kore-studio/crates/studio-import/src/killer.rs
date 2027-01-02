//! Killer scenes (`.killer`), run by killer-vm.
//!
//! [`KillerScene::import`] takes the scene at one moment: characters are posed
//! by their clips, capes and debris are simulated up to it, effects become
//! meshes. `import_movie` (module `movie`) brings the whole movie with its
//! movement.

use crate::movie::{add_lights, backdrop};
use crate::posters::Poster;
use crate::{Builder, Import, ImportError, Result};
use killer_core::animation::capture_rest;
use killer_core::math::Vec3 as KVec3;
use killer_core::physics::{debris_node, spawn_debris, Cloth, World};
use killer_core::scene::{Camera, Node as KNode, Scene as KScene};
use killer_vm::stage::{StageDef, StageShape};
use killer_vm::{color_named, MoviePlan};
use std::collections::HashMap;
use std::path::Path;
use studio_core::{AssetId, CameraData, MeshSource, NodeId, NodeKind, Project, RenderSettings, Transform};
use studio_killer::film::{mesh_data, painted, rgb, vec3};

pub struct KillerScene {
    pub plan: MoviePlan,
    /// Sets by name that are not in the content folder.
    pub(crate) sets: HashMap<String, KScene>,
    /// What the film asks for and this studio cannot show.
    pub(crate) notes: Vec<String>,
    /// A film whose cast does more than play clips: it breathes, blinks, changes
    /// its face. Who stands how then comes from here.
    pub(crate) performance: Option<Box<clicknmix_vm::MoviePlan>>,
    /// Look of the finished picture, if the film brings its own.
    pub(crate) finish: Option<Finish>,
    pub(crate) posters: Vec<Poster>,
    /// A moment of the film that is also a picture.
    pub(crate) poster: Option<f32>,
    /// Camera move and fades of each segment; empty for films that have none.
    pub(crate) moves: Vec<Move>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Move {
    pub shot: Option<killer_core::camera::ShotSpec>,
    /// Seconds out of black and into it.
    pub fades: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Finish {
    pub look: studio_core::FilmLook,
    pub f_stop: f32,
    pub vignette: f32,
    /// Stops.
    pub exposure: f32,
    /// Degrees; 0 = no motion blur.
    pub shutter: f32,
}

impl From<MoviePlan> for KillerScene {
    fn from(plan: MoviePlan) -> Self {
        KillerScene {
            posters: Poster::of_plan(&plan),
            poster: plan.poster.as_ref().map(|(_, t)| *t),
            plan,
            sets: HashMap::new(),
            notes: Vec::new(),
            performance: None,
            finish: None,
            moves: Vec::new(),
        }
    }
}

impl KillerScene {
    pub fn open(path: &Path) -> Result<Self> {
        let source = std::fs::read_to_string(path).map_err(|e| ImportError::Io(path.to_path_buf(), e))?;
        let base = path.parent().unwrap_or(Path::new("."));
        // The language of this studio first: its films never change meaning.
        let error = match killer_vm::run_killer_script_in(&source, base) {
            Ok(plan) => return Ok(plan.into()),
            Err(e) => e,
        };
        crate::clicknmix::run(&source, base).map_err(|other| {
            let other = other.to_string();
            let also =
                if other == error.to_string() { String::new() } else { format!("; as a ClickNMix film: {other}") };
            ImportError::Parse(format!("{}: {error}{also}", path.display()))
        })
    }

    pub fn duration(&self) -> f32 {
        self.plan.total_seconds()
    }

    /// The killer-core scene at time `t`. Follows the frame loop of the
    /// original command-line studio; depends only on the plan and `t`.
    pub fn scene_at(&self, t: f32) -> KScene {
        let mut scene = self.posed_at(t);
        if !self.plan.segments.is_empty() {
            self.add_effects(&mut scene, t);
        }
        scene
    }

    /// Characters without the movie: what `build_scene` puts on the set.
    pub(crate) fn cast_nodes(&self) -> Vec<KNode> {
        let plan = &self.plan;
        if !plan.characters.is_empty() {
            plan.characters.iter().map(|c| c.node.clone()).collect()
        } else if plan.hero == "watermelon" {
            vec![killer_vm::content::watermelon_superhero()]
        } else {
            Vec::new()
        }
    }

    /// The scene without particles, debris and capes.
    pub fn posed_at(&self, t: f32) -> KScene {
        let plan = &self.plan;
        let Some((index, local)) = plan.locate(t) else { return plan.build_scene() };
        let segment = &plan.segments[index];
        let mut scene = match self.sets.get(&segment.background) {
            Some(set) => {
                let mut scene = set.clone();
                scene.root.children.extend(self.cast_nodes());
                scene
            }
            None => plan.build_scene_on(&segment.background),
        };
        if let Some(p) = &self.performance {
            let rest = p.rest_poses(&scene.root);
            p.pose_cast(&mut scene.root, &rest, t);
        }
        let cast: Vec<String> = if plan.characters.is_empty() {
            vec![plan.hero.clone()]
        } else {
            plan.characters.iter().map(|c| c.name.clone()).collect()
        };
        for name in cast.iter().filter(|_| self.performance.is_none()) {
            let Some(node) = scene.root.find_mut(name) else { continue };
            let rest = capture_rest(node);
            let playing = if &segment.hero == name {
                Some(&segment.clip)
            } else {
                segment.also.iter().find(|(h, _)| h == name).map(|(_, c)| c)
            };
            if let Some(clip) = plan.clip_for(name, playing.map_or("idle", |c| c)) {
                let at = if playing.is_some() { local } else { t % clip.duration.max(0.01) };
                clip.apply(node, &rest, at);
            }
            if let Some(c) = plan.character(name) {
                if c.facial.gaze != (0.0, 0.0) || c.facial.weights.values().any(|w| *w > 0.001) {
                    c.facial.apply(node, &rest);
                }
            }
        }
        scene.root.children.retain(|n| !n.name.starts_with("VFX_"));
        scene.camera = self.camera_at(index, t);
        scene
    }

    /// A set without characters.
    pub(crate) fn set(&self, name: &str) -> KScene {
        self.sets.get(name).cloned().unwrap_or_else(|| killer_vm::backdrop_scene(name))
    }

    fn hero_position(&self, hero: &str) -> KVec3 {
        self.plan.character(hero).map_or(KVec3::ZERO, |c| c.node.transform.position)
    }

    fn add_effects(&self, scene: &mut KScene, t: f32) {
        let plan = &self.plan;
        for v in &plan.vfx {
            let local = t - v.start;
            if !(0.0..=v.duration).contains(&local) {
                continue;
            }
            let origin = v.hero.as_ref().map_or(KVec3::ZERO, |h| self.hero_position(h)) + v.origin;
            if let Ok(node) = killer_vm::content::effect_node(&v.preset, v.seed, local, origin) {
                scene.root.children.push(node);
            }
        }
        for c in &plan.cloths {
            let shape = &plan.cape;
            let anchor = self.hero_position(&c.hero) + shape.at;
            let mut cloth = Cloth::cape(anchor, shape.width, shape.height, shape.columns as usize, shape.rows as usize);
            cloth.wind = c.wind;
            cloth.simulate_to(t, |_| anchor);
            if let Some(cape) = scene.root.find_mut(&c.hero).and_then(|h| h.find_mut("Cape")) {
                cape.visible = false;
            }
            let surface = studio_killer::film::cloth_surface(color_named(&c.color));
            scene.root.children.push(cloth.to_node_of(&format!("CapeCloth_{}", c.hero), surface));
        }
        for d in plan.debris.iter().filter(|d| t >= d.start) {
            let mut world = World::new();
            world.gravity = KVec3::new(0.0, -plan.gravity, 0.0);
            for body in spawn_debris(d.origin, d.count, d.seed, d.power) {
                world.add(body);
            }
            world.advance(t - d.start);
            scene.root.children.push(debris_node(&world.bodies, color_named(&d.color)));
        }
    }

    /// Camera path or orbit, without hand-held wander and shakes.
    pub(crate) fn camera_base(&self, index: usize, t: f32) -> Camera {
        let plan = &self.plan;
        let segment = &plan.segments[index];
        if let Some(camera) = plan.camera_path.as_ref().and_then(|p| p.sample(t)) {
            return camera;
        }
        let start: f32 = plan.segments[..index].iter().map(|s| s.seconds).sum();
        let u = ((t - start) / segment.seconds.max(1e-3)).clamp(0.0, 1.0);
        let eased = u * u * (3.0 - 2.0 * u);
        let angle = segment.camera_from + (segment.camera_to - segment.camera_from) * eased;
        let mut camera = Camera::default();
        camera.target.x = segment.camera_target.0;
        camera.target.y = segment.camera_target.1;
        let Some(s) = self.moves.get(index).and_then(|m| m.shot) else {
            camera.orbit(angle, segment.camera_radius, 0.55);
            camera.set_lens(plan.lens_mm);
            return camera;
        };
        let s = s.sample(u, angle, segment.camera_radius, 0.55, camera.target.y);
        camera.target.y = s.target_y;
        camera.orbit(s.angle, s.radius, s.height);
        camera.set_lens((plan.lens_mm * s.lens_scale).clamp(8.0, 300.0));
        // Only what the move adds: a close-up softens what is behind.
        camera.aperture = s.aperture_boost;
        camera
    }

    pub(crate) fn camera_at(&self, index: usize, t: f32) -> Camera {
        let plan = &self.plan;
        let mut camera = self.camera_base(index, t);
        let mut offset = killer_core::camera::handheld_offset(t, plan.handheld.0, plan.handheld.1);
        for s in &plan.shakes {
            offset = offset + killer_core::camera::shake_offset(t, s.time, s.amplitude, s.seed);
        }
        camera.position = camera.position + offset;
        camera.target = camera.target + offset * 0.6;
        camera
    }

    /// Imports the scene at time `t` with its look (backdrop, ambient, probe).
    pub fn import(&self, project: &Project, t: f32) -> Result<Import> {
        let mut b = Builder::new(project, self.plan.stage.title.as_deref().unwrap_or("Killer scene"));
        let mut settings = *project.settings();
        if !self.plan.segments.is_empty() {
            settings = self.add_movie(&mut b, project, settings, t)?;
        }
        let (made, ids) = add_stage(&mut b, &self.plan.stage, project, settings)?;
        settings = made;
        add_film(&mut b, &self.plan.stage, project, &ids);
        crate::stage_film::bake(b.finish(Some(settings)), project)
    }

    /// Imports a script without play segments: its scene, clips, shots, film and world.
    pub(crate) fn import_stage(&self, project: &Project) -> Result<Import> {
        let stage = &self.plan.stage;
        let mut b = Builder::new(project, stage.title.as_deref().unwrap_or("Killer scene"));
        let (mut settings, ids) = add_stage(&mut b, stage, project, *project.settings())?;
        add_film(&mut b, stage, project, &ids);
        if !stage.timeline.cuts.is_empty() {
            let seconds = project.timeline().seconds() + stage.timeline.seconds();
            settings.frames = ((seconds * settings.fps as f32).round() as u32).max(1);
        }
        crate::stage_film::bake(b.finish(Some(settings)), project)
    }

    /// Set, cast, effects, lights and camera of the script's play segments.
    fn add_movie(&self, b: &mut Builder, project: &Project, base: RenderSettings, t: f32) -> Result<RenderSettings> {
        let scene = self.scene_at(t);
        let root = b.root;
        let cast = self.cast_nodes();
        for n in &scene.root.children {
            let mut parts = HashMap::new();
            crate::movie::add_tree(b, root, n, &mut parts)?;
            if let Some(rest) = cast.iter().find(|c| c.name == n.name) {
                crate::rigs::add_part_skins(b, project, rest, &parts);
            }
        }
        add_lights(b, root, &scene);
        let c = &scene.camera;
        let camera = b.node(
            root,
            "Killer camera",
            NodeKind::Camera(CameraData { fov_y_degrees: c.fov_degrees, near: 0.15, ..CameraData::default() }),
            Transform::looking_at(vec3(c.position), vec3(c.target)),
            true,
        );
        b.skip(format!(
            "movement over time: {} play segments are imported as the pose at one moment",
            self.plan.segments.len()
        ));
        if let Some(path) = &self.plan.camera_path {
            b.skip(format!("camera path ({} keys): only the camera at that moment", path.keys.len()));
        }
        if !self.posters.is_empty() {
            b.skip(format!("{} posters: import the whole film to have them", self.posters.len()));
        }
        self.list_skipped(b);
        Ok(RenderSettings {
            background: backdrop(&scene),
            ambient: scene.ambient,
            env_top: rgb(scene.env_top),
            env_horizon: rgb(scene.env_horizon),
            env_bottom: rgb(scene.env_bottom),
            env_intensity: scene.env_intensity,
            active_camera: Some(camera),
            frames: ((self.duration() * base.fps as f32).round() as u32).max(1),
            ..base
        })
    }

    pub(crate) fn list_skipped(&self, b: &mut Builder) {
        self.notes.iter().for_each(|n| b.skip(n));
        let p = &self.plan;
        let rigs = p.characters.iter().filter(|c| !c.rig.bindings.is_empty()).count();
        // In a ClickNMix film these parts are tied to one bone each, as they are here.
        if rigs > 0 && self.finish.is_none() {
            b.skip(format!("skin weights of {rigs} characters: parts move with their bones as solid pieces"));
        }
        let captions = p.segments.iter().filter(|s| s.caption.is_some()).count();
        if captions > 0 && self.finish.is_none() {
            b.skip(format!("{captions} captions as titles in the picture"));
        }
        let c = &p.composite;
        if self.finish.is_none()
            && ([c.bloom, c.glare, c.fog, c.grain, c.temperature].iter().any(|v| *v != 0.0) || c.saturation != 1.0)
        {
            b.skip("compositor (bloom, glare, fog, grain, colour grade)");
        }
        if p.aperture > 0.0 && self.finish.is_none() {
            b.skip("depth of field (aperture)");
        }
    }
}

/// Ids of the script to ids of the project.
pub(crate) struct Ids {
    pub nodes: HashMap<u64, NodeId>,
    pub assets: HashMap<AssetId, AssetId>,
}

/// Adds what the script placed with stage calls (`studio.object`, `light`, ...).
pub(crate) fn add_stage(
    b: &mut Builder,
    stage: &StageDef,
    project: &Project,
    base: RenderSettings,
) -> Result<(RenderSettings, Ids)> {
    let fail = |e: studio_killer::Error| ImportError::Parse(e.0);
    // Script ids to project ids.
    let mut assets: HashMap<AssetId, AssetId> = HashMap::new();
    for m in &stage.meshes {
        let id = AssetId(m.id);
        // A script exported from this project refers to triangles that the
        // project still has.
        let existing = project.meshes().get(&id).filter(|a| a.source == MeshSource::Imported && a.name == m.name);
        let new = match (m.shape, existing) {
            (StageShape::Stored, Some(a)) => b.reuse_mesh(id, a),
            _ => b.mesh_asset(studio_killer::mesh(m, studio_killer::generated(stage, m)).map_err(fail)?),
        };
        assets.insert(id, new);
    }
    for m in &stage.materials {
        assets.insert(AssetId(m.id), b.material(studio_killer::material(m)));
    }
    let mut nodes: HashMap<u64, NodeId> = HashMap::new();
    for n in &stage.nodes {
        let parent = n.parent.map_or(b.root, |p| nodes[&p]);
        let kind = match studio_killer::node_kind(&n.kind) {
            NodeKind::Mesh { mesh, material } => NodeKind::Mesh { mesh: assets[&mesh], material: assets[&material] },
            other => other,
        };
        nodes.insert(n.id, b.node(parent, &n.name, kind, studio_killer::transform(n), n.visible));
    }
    let mut settings = studio_killer::settings(stage, base);
    settings.active_camera = match stage.render_camera {
        Some(c) => nodes.get(&c).copied(),
        None => base.active_camera,
    };
    crate::rigs::add_motion(b, stage, project, &nodes);
    Ok((settings, Ids { nodes, assets }))
}

/// Clips, shots and effects of the script, its sound (not kept) and its world.
fn add_film(b: &mut Builder, stage: &StageDef, project: &Project, ids: &Ids) {
    let clips = crate::stage_timeline::add(b, &stage.timeline, project, ids);
    if !stage.timeline.audio.is_empty() {
        b.skip("its sound: make a new project from this script to have it");
    }
    crate::stage_film::add_world(b, stage, project, ids, &clips);
}

pub(crate) fn mesh_kind(b: &mut Builder, node: &KNode) -> Result<NodeKind> {
    let (Some(mesh), Some(material)) = (&node.mesh, &node.material) else { return Ok(NodeKind::Group) };
    let data = mesh_data(mesh);
    data.validate().map_err(|e| ImportError::Parse(format!("mesh {:?}: {e}", node.name)))?;
    Ok(NodeKind::Mesh { mesh: b.mesh(&node.name, data)?, material: b.material(painted(&node.name, material)) })
}
