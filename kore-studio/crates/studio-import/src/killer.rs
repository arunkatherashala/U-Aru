//! Killer scenes (`.killer`), run by killer-vm.
//!
//! The scene is taken at one moment: characters are posed by their clips,
//! capes and debris are simulated up to it, effects become meshes. Keyframes
//! are not imported yet; the timeline (P3) will do that.

use crate::{Builder, Import, ImportError, Result};
use killer_core::animation::capture_rest;
use killer_core::math::Vec3 as KVec3;
use killer_core::physics::{debris_node, spawn_debris, Cloth, World};
use killer_core::scene::{Color, Material as KMaterial, Node as KNode, Scene as KScene};
use killer_vm::stage::{StageDef, StageShape};
use killer_vm::{color_named, MoviePlan};
use std::collections::HashMap;
use std::path::Path;
use studio_core::glam::{Quat, Vec3};
use studio_core::{
    AssetId, Background, CameraData, Light, LightKind, Material, MeshData, MeshSource, NodeId, NodeKind, Project,
    RenderSettings, Transform,
};

pub struct KillerScene {
    pub plan: MoviePlan,
}

impl KillerScene {
    pub fn open(path: &Path) -> Result<Self> {
        let source = std::fs::read_to_string(path).map_err(|e| ImportError::Io(path.to_path_buf(), e))?;
        let base = path.parent().unwrap_or(Path::new("."));
        let plan = killer_vm::run_killer_script_in(&source, base)
            .map_err(|e| ImportError::Parse(format!("{}: {e}", path.display())))?;
        Ok(KillerScene { plan })
    }

    pub fn duration(&self) -> f32 {
        self.plan.total_seconds()
    }

    /// The killer-core scene at time `t`. Follows the frame loop of the
    /// original command-line studio; depends only on the plan and `t`.
    pub fn scene_at(&self, t: f32) -> KScene {
        let plan = &self.plan;
        let Some((index, local)) = plan.locate(t) else { return plan.build_scene() };
        let segment = &plan.segments[index];
        let mut scene = plan.build_scene_on(&segment.background);
        let cast: Vec<String> = if plan.characters.is_empty() {
            vec![plan.hero.clone()]
        } else {
            plan.characters.iter().map(|c| c.name.clone()).collect()
        };
        for name in &cast {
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
        self.add_effects(&mut scene, t);
        self.set_camera(&mut scene, index, t);
        scene
    }

    fn hero_position(&self, hero: &str) -> KVec3 {
        self.plan.character(hero).map_or(KVec3::ZERO, |c| c.node.transform.position)
    }

    fn add_effects(&self, scene: &mut KScene, t: f32) {
        let plan = &self.plan;
        scene.root.children.retain(|n| !n.name.starts_with("VFX_"));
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
            let mut cloth =
                Cloth::cape(anchor, shape.width, shape.height, shape.columns as usize, shape.rows as usize);
            cloth.wind = c.wind;
            cloth.simulate_to(t, |_| anchor);
            if let Some(cape) = scene.root.find_mut(&c.hero).and_then(|h| h.find_mut("Cape")) {
                cape.visible = false;
            }
            scene.root.children.push(cloth.to_node(&format!("CapeCloth_{}", c.hero), color_named(&c.color)));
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

    fn set_camera(&self, scene: &mut KScene, index: usize, t: f32) {
        let plan = &self.plan;
        let segment = &plan.segments[index];
        if let Some(camera) = plan.camera_path.as_ref().and_then(|p| p.sample(t)) {
            scene.camera = camera;
        } else {
            let start: f32 = plan.segments[..index].iter().map(|s| s.seconds).sum();
            let u = ((t - start) / segment.seconds.max(1e-3)).clamp(0.0, 1.0);
            let eased = u * u * (3.0 - 2.0 * u);
            let angle = segment.camera_from + (segment.camera_to - segment.camera_from) * eased;
            scene.camera.target.x = segment.camera_target.0;
            scene.camera.target.y = segment.camera_target.1;
            scene.camera.orbit(angle, segment.camera_radius, 0.55);
            scene.camera.set_lens(plan.lens_mm);
        }
        let mut offset = killer_core::camera::handheld_offset(t, plan.handheld.0, plan.handheld.1);
        for s in &plan.shakes {
            offset = offset + killer_core::camera::shake_offset(t, s.time, s.amplitude, s.seed);
        }
        scene.camera.position = scene.camera.position + offset;
        scene.camera.target = scene.camera.target + offset * 0.6;
    }

    /// Imports the scene at time `t` with its look (backdrop, ambient, probe).
    pub fn import(&self, project: &Project, t: f32) -> Result<Import> {
        let mut b = Builder::new(project, self.plan.stage.title.as_deref().unwrap_or("Killer scene"));
        let mut settings = *project.settings();
        if !self.plan.segments.is_empty() {
            settings = self.add_movie(&mut b, settings, t)?;
        }
        settings = add_stage(&mut b, &self.plan.stage, project, settings)?;
        Ok(b.finish(Some(settings)))
    }

    /// Set, cast, effects, lights and camera of the script's play segments.
    fn add_movie(&self, b: &mut Builder, base: RenderSettings, t: f32) -> Result<RenderSettings> {
        let scene = self.scene_at(t);
        let root = b.root;
        let mut stack: Vec<_> = scene.root.children.iter().rev().map(|n| (n, root)).collect();
        while let Some((node, parent)) = stack.pop() {
            let kind = mesh_kind(b, node)?;
            let t = &node.transform;
            let r = t.rotation;
            let transform = Transform {
                translation: vec3(t.position),
                rotation: Quat::from_xyzw(r.x, r.y, r.z, r.w),
                scale: vec3(t.scale),
            };
            let id = b.node(parent, &node.name, kind, transform, node.visible);
            stack.extend(node.children.iter().rev().map(|c| (c, id)));
        }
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
            };
            let name = ["Key light", "Fill light", "Rim light"].get(i).copied().unwrap_or("Light");
            b.node(root, name, NodeKind::Light(light), Transform::looking_at(eye, eye + direction), true);
        }
        let c = &scene.camera;
        let camera = b.node(
            root,
            "Killer camera",
            NodeKind::Camera(CameraData { fov_y_degrees: c.fov_degrees, near: 0.15 }),
            Transform::looking_at(vec3(c.position), vec3(c.target)),
            true,
        );
        self.list_skipped(b);
        Ok(RenderSettings {
            background: if scene.studio_backdrop {
                Background::Radial { center: rgb(scene.backdrop_center), edge: rgb(scene.backdrop_edge) }
            } else {
                Background::Vertical { top: rgb(scene.sky_top), bottom: rgb(scene.sky_bottom) }
            },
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

    fn list_skipped(&self, b: &mut Builder) {
        let p = &self.plan;
        b.skip(format!(
            "movement over time: {} play segments are imported as the pose at one moment",
            p.segments.len()
        ));
        if let Some(path) = &p.camera_path {
            b.skip(format!("camera path ({} keys): only the camera at that moment", path.keys.len()));
        }
        if !p.characters.is_empty() {
            let clips: usize = p.characters.iter().map(|c| c.clips.len()).sum();
            b.skip(format!("{} rigs and {clips} animation clips as editable data", p.characters.len()));
        }
        if !p.vfx.is_empty() || !p.debris.is_empty() || !p.cloths.is_empty() {
            b.skip(format!(
                "live simulation: {} effects, {} debris bursts, {} capes become fixed meshes when active",
                p.vfx.len(),
                p.debris.len(),
                p.cloths.len()
            ));
        }
        let captions = p.segments.iter().filter(|s| s.caption.is_some()).count();
        if captions > 0 {
            b.skip(format!("{captions} captions"));
        }
        let c = &p.composite;
        if [c.bloom, c.glare, c.fog, c.grain, c.temperature].iter().any(|v| *v != 0.0) || c.saturation != 1.0 {
            b.skip("compositor (bloom, glare, fog, grain, colour grade)");
        }
        if p.aperture > 0.0 {
            b.skip("depth of field (aperture)");
        }
        if !p.posters.is_empty() || p.poster.is_some() {
            b.skip(format!("{} posters", p.posters.len() + usize::from(p.poster.is_some())));
        }
    }
}

/// Adds what the script placed with stage calls (`studio.object`, `light`, ...).
fn add_stage(b: &mut Builder, stage: &StageDef, project: &Project, base: RenderSettings) -> Result<RenderSettings> {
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
            _ => b.mesh_asset(studio_killer::mesh(m, None).map_err(fail)?),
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
    Ok(settings)
}

fn mesh_kind(b: &mut Builder, node: &KNode) -> Result<NodeKind> {
    let (Some(mesh), Some(material)) = (&node.mesh, &node.material) else { return Ok(NodeKind::Group) };
    let data = MeshData {
        positions: mesh.positions.iter().map(|v| [v.x, v.y, v.z]).collect(),
        normals: mesh.normals.iter().map(|v| [v.x, v.y, v.z]).collect(),
        uvs: (0..mesh.positions.len()).map(|i| mesh.uv(i)).collect(),
        indices: mesh.indices.iter().flatten().copied().collect(),
    };
    data.validate().map_err(|e| ImportError::Parse(format!("mesh {:?}: {e}", node.name)))?;
    Ok(NodeKind::Mesh { mesh: b.mesh(&node.name, data)?, material: b.material(convert(&node.name, material)) })
}

fn convert(name: &str, m: &KMaterial) -> Material {
    Material {
        name: name.into(),
        color: rgb(m.color),
        emissive: rgb(m.emissive),
        roughness: m.roughness,
        metallic: m.metallic,
        specular: m.specular,
        clearcoat: m.clearcoat,
        subsurface: m.subsurface,
        ao: m.ao,
        normal_strength: m.normal_strength,
        height: m.height,
        variation: m.variation,
        noise_scale: m.noise_scale,
        seed: m.seed,
    }
}

fn vec3(v: KVec3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

fn rgb(c: Color) -> [f32; 3] {
    [c.r, c.g, c.b]
}
