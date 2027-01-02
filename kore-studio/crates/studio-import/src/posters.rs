//! Posters of a film as shots that the film itself does not use.
//!
//! Each has its own camera, one clip with a single pose, and the size of its
//! picture (`picture` in a shot). So a poster can be changed in the window like
//! every other shot, and everybody can make one for any project.

use crate::killer::KillerScene;
use crate::movie::{add_lights, add_tree, backdrop, each, world_light, Clips, Member};
use crate::{Builder, Result};
use killer_core::animation::capture_rest;
use killer_core::math::Vec3 as KVec3;
use killer_core::scene::{apply_hero_mode, Camera, Node as KNode, PosterCamera, Scene as KScene};
use std::collections::{BTreeMap, HashMap};
use studio_core::animation::{free_name, on_node};
use studio_core::timeline::{number, vector, Clip, Ease, Key, Play, Property, Shot, Still, TrackId};
use studio_core::{CameraData, NodeId, NodeKind, Project, Transform};
use studio_killer::film::vec3;

/// Part of a clip at which a character holds still for its poster.
const MOMENT: f32 = 0.62;
/// Stays when one hero stands alone.
const FLOOR: &str = "StudioFloor";

#[derive(Clone, Debug)]
pub(crate) struct Poster {
    pub file: String,
    /// The whole cast when there is none.
    pub hero: Option<String>,
    pub clip: String,
    /// Who stands against the hero, and in which clip.
    pub rival: Option<(String, String)>,
    pub background: String,
    pub hidden: Vec<String>,
    pub size: (u32, u32),
    pub camera: Option<PosterCamera>,
    /// Look of a character other than its usual one.
    pub modes: HashMap<String, String>,
}

impl Poster {
    pub(crate) fn of_plan(plan: &killer_vm::MoviePlan) -> Vec<Poster> {
        let of = |p: &killer_vm::PosterDef| Poster {
            file: p.file.clone(),
            hero: p.hero.clone(),
            clip: p.clip.clone(),
            rival: p.also.first().cloned(),
            background: p.background.clone(),
            hidden: p.hidden.clone(),
            size: (p.width, p.height),
            camera: None,
            modes: HashMap::new(),
        };
        plan.posters.iter().map(of).collect()
    }

    /// Name of the file without folder and ending.
    fn name(&self) -> &str {
        let file = self.file.rsplit(['/', '\\']).next().unwrap_or(&self.file);
        file.strip_suffix(".png").unwrap_or(file)
    }

    /// Who is in the picture: name, clip, place and size.
    fn cast<'a>(&'a self, all: &'a [Member]) -> Vec<(&'a Member, &'a str, KVec3, f32)> {
        let find = |name: &str| all.iter().find(|m| m.name == name);
        match (&self.hero, &self.rival) {
            (Some(hero), None) => find(hero).map(|m| (m, self.clip.as_str(), KVec3::ZERO, 1.06)).into_iter().collect(),
            (Some(hero), Some((rival, clip))) => [(hero, &self.clip, -1.45), (rival, clip, 1.45)]
                .into_iter()
                .filter_map(|(name, clip, x)| Some((find(name)?, clip.as_str(), KVec3::new(x, 0.16, 0.0), 1.02)))
                .collect(),
            (None, _) => all
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    let at = m.rest.transform.position;
                    (m, if i < 4 { "poster" } else { "idle" }, KVec3::new(at.x * 0.84, at.y, at.z), 0.84)
                })
                .collect(),
        }
    }

    /// The camera when the film does not say where it stands.
    fn usual_camera(&self) -> Camera {
        let (height, fov, turn, away, up) = match (&self.hero, &self.rival) {
            (Some(_), None) => (1.40, 36.0, -0.04, 6.9, 0.40),
            (Some(_), Some(_)) => (1.95, 42.0, -0.06, 12.6, 0.50),
            (None, _) => (1.55, 38.0, -0.04, 9.4, 0.45),
        };
        let mut c = Camera { target: KVec3::new(0.0, height, 0.0), fov_degrees: fov, ..Camera::default() };
        c.orbit(turn, away, up);
        c
    }
}

/// A set in the project.
pub(crate) struct Place {
    pub name: String,
    pub scene: KScene,
    pub group: NodeId,
    /// Objects directly in the set.
    pub objects: Vec<(String, NodeId)>,
}

impl Place {
    pub(crate) fn add(b: &mut Builder, parent: NodeId, name: &str, scene: KScene, visible: bool) -> Result<Place> {
        let group = b.node(parent, &format!("Set {name}"), NodeKind::Group, Transform::default(), visible);
        let mut objects = Vec::new();
        for n in &scene.root.children {
            objects.extend(add_tree(b, group, n, &mut HashMap::new())?.first().map(|id| (n.name.clone(), *id)));
        }
        add_lights(b, group, &scene);
        Ok(Place { name: name.into(), scene, group, objects })
    }
}

fn key(value: [f32; 4]) -> Vec<Key> {
    vec![Key { time: 0.0, value, ease: Ease::Step }]
}

impl KillerScene {
    /// A shot for every poster, in the order of the film. Sets that only posters
    /// use are added, out of sight.
    pub(crate) fn add_posters(
        &self,
        b: &mut Builder,
        project: &Project,
        clips: &mut Clips,
        cast: &[Member],
        places: &mut Vec<Place>,
        shots: &mut BTreeMap<String, Shot>,
    ) -> Result<()> {
        if self.posters.is_empty() {
            return Ok(());
        }
        let root = b.root;
        for p in &self.posters {
            if !places.iter().any(|s| s.name == p.background) {
                places.push(Place::add(b, root, &p.background, self.set(&p.background), false)?);
            }
        }
        let cameras = b.node(root, "Poster cameras", NodeKind::Group, Transform::default(), true);
        for p in &self.posters {
            let place = places.iter().find(|s| s.name == p.background).expect("made above");
            let shown = p.cast(cast);
            if shown.is_empty() {
                b.skip(format!("poster {}: its character is not in the film", p.file));
                continue;
            }
            let mut tracks: BTreeMap<TrackId, Vec<Key>> = BTreeMap::new();
            let mut see = |id: NodeId, on: bool| {
                tracks.insert(on_node(id, Property::Visible), key(number(f32::from(u8::from(on)))));
            };
            if places.len() > 1 {
                places.iter().for_each(|s| see(s.group, s.group == place.group));
            }
            let alone = p.hero.is_some() && p.rival.is_none();
            if alone {
                place.objects.iter().filter(|(n, _)| n != FLOOR).for_each(|(_, id)| see(*id, false));
            }
            cast.iter().filter(|m| !shown.iter().any(|s| s.0.name == m.name)).for_each(|m| see(m.ids[0], false));
            for (m, ..) in &shown {
                p.hidden.iter().filter_map(|n| m.parts.get(n)).for_each(|id| see(*id, false));
            }

            let mut stand = KNode::new("poster");
            let objects = place.scene.root.children.iter().filter(|n| !alone || n.name == FLOOR);
            stand.children = objects.cloned().collect();
            for (m, clip, at, size) in shown {
                let posed = self.pose_for_poster(p, m, clip, at, size);
                tracks.extend(moved(m, &posed));
                stand.children.push(posed);
            }
            for name in &p.hidden {
                if let Some(n) = stand.find_mut(name) {
                    n.visible = false;
                }
            }

            let mut camera = p.usual_camera();
            if let Some(c) = &p.camera {
                c.apply(&mut camera, stand.world_bounds(), p.size.0 as f32 / p.size.1.max(1) as f32);
            }
            let mut data = CameraData { fov_y_degrees: camera.fov_degrees, near: 0.15, ..CameraData::default() };
            if let Some(f) = &self.finish {
                data.lens.focus = camera.focus_distance().max(0.1);
                data.lens.f_stop = f.f_stop;
                (data.lens.vignette, data.lens.exposure) = crate::clicknmix::lens_for(&place.scene);
            }
            let aim = Transform::looking_at(vec3(camera.position), vec3(camera.target));
            let camera = b.node(cameras, &format!("{} camera", p.name()), NodeKind::Camera(data), aim, true);

            let pose = clips.add(&format!("{} pose", p.name()), Clip { seconds: 1.0, tracks });
            let mut shot = Shot::new(1.0);
            shot.camera = Some(camera.0);
            shot.backdrop = Some(backdrop(&place.scene).into());
            shot.world_light = Some(world_light(&place.scene));
            shot.plays.push(Play::new(pose));
            shot.picture = Some(Still { width: p.size.0, height: p.size.1, at: 0.0 });
            let taken = |n: &str| project.timeline().shots.contains_key(n) || shots.contains_key(n);
            let name = free_name(taken, p.name());
            shots.insert(name, shot);
        }
        Ok(())
    }

    fn pose_for_poster(&self, p: &Poster, m: &Member, clip: &str, at: KVec3, size: f32) -> KNode {
        let rest = capture_rest(&m.rest);
        let mut node = m.rest.clone();
        node.transform.position = at;
        node.transform.scale = KVec3::new(size, size, size);
        if let Some(clip) = self.plan.clip_for(&m.name, clip) {
            clip.apply(&mut node, &rest, clip.duration * MOMENT);
        }
        if let Some(mode) = p.modes.get(&m.name) {
            // The film was read, so the mode exists.
            let _ = apply_hero_mode(&mut node, mode);
        }
        if let Some(c) = self.plan.character(&m.name) {
            if c.facial.gaze != (0.0, 0.0) || c.facial.weights.values().any(|w| *w > 0.001) {
                c.facial.apply(&mut node, &rest);
            }
        }
        node
    }
}

/// Keys for what stands differently than in the project.
fn moved(m: &Member, posed: &KNode) -> BTreeMap<TrackId, Vec<Key>> {
    let values = |n: &KNode| {
        let (t, r) = (&n.transform, n.transform.rotation);
        [
            (Property::Position, vector(vec3(t.position).to_array())),
            (Property::Rotation, [r.x, r.y, r.z, r.w]),
            (Property::Scale, vector(vec3(t.scale).to_array())),
        ]
    };
    let all = |n: &KNode| {
        let mut out = Vec::new();
        each(n, &mut |n| out.push(values(n)));
        out
    };
    let mut out = BTreeMap::new();
    for ((id, was), is) in m.ids.iter().zip(all(&m.shown)).zip(all(posed)) {
        for ((property, a), (_, b)) in was.into_iter().zip(is) {
            if a.iter().zip(b).any(|(x, y)| (x - y).abs() > 1e-6) {
                out.insert(on_node(*id, property), key(b));
            }
        }
    }
    out
}
