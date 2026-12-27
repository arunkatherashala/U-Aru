//! Project model: scene + assets + render settings.

use crate::shown::Shown;
use crate::{Aabb, AssetId, CameraData, CoreError, Material, MeshAsset, Node, NodeId, NodeKind, Result, Scene};
use killer_core::optics::FilmLook;
use killer_core::timeline::{Backdrop, EffectKind, Target, Timeline, TrackId};
use killer_core::world::WorldDef;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Backdrop colours in sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Background {
    Vertical { top: [f32; 3], bottom: [f32; 3] },
    Radial { center: [f32; 3], edge: [f32; 3] },
}

impl From<Backdrop> for Background {
    fn from(b: Backdrop) -> Self {
        if b.radial {
            Background::Radial { center: b.from, edge: b.to }
        } else {
            Background::Vertical { top: b.from, bottom: b.to }
        }
    }
}

impl From<Background> for Backdrop {
    fn from(b: Background) -> Self {
        match b {
            Background::Vertical { top, bottom } => Backdrop { radial: false, from: top, to: bottom },
            Background::Radial { center, edge } => Backdrop { radial: true, from: center, to: edge },
        }
    }
}

/// Sky and haze of a posed frame. Set by the world recipe, never saved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Atmosphere {
    /// The backdrop is a sky: its first colour overhead, its second at the horizon.
    pub sky: bool,
    /// Haze per metre, and the distance where it starts.
    pub fog: f32,
    pub fog_start: f32,
    pub stars: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderSettings {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub frames: u32,
    pub background: Background,
    pub ambient: f32,
    pub env_top: [f32; 3],
    pub env_horizon: [f32; 3],
    pub env_bottom: [f32; 3],
    pub env_intensity: f32,
    pub look: FilmLook,
    /// Camera used for final renders; the first camera when unset.
    pub active_camera: Option<NodeId>,
    pub atmosphere: Option<Atmosphere>,
}

impl Default for RenderSettings {
    fn default() -> Self {
        RenderSettings {
            width: 1920,
            height: 1080,
            fps: 30,
            frames: 300,
            background: Background::Vertical { top: [0.20, 0.24, 0.31], bottom: [0.46, 0.50, 0.56] },
            ambient: 0.36,
            env_top: [0.45, 0.58, 0.80],
            env_horizon: [0.85, 0.88, 0.92],
            env_bottom: [0.24, 0.23, 0.22],
            env_intensity: 0.55,
            look: FilmLook::default(),
            active_camera: None,
            atmosphere: None,
        }
    }
}

impl RenderSettings {
    pub fn validate(&self) -> Result<()> {
        let ok = (1..=16384).contains(&self.width)
            && (1..=16384).contains(&self.height)
            && (1..=1000).contains(&self.fps)
            && self.frames >= 1;
        let (a, b) = match self.background {
            Background::Vertical { top, bottom } => (top, bottom),
            Background::Radial { center, edge } => (center, edge),
        };
        let finite = [a, b, self.env_top, self.env_horizon, self.env_bottom].iter().flatten().all(|v| v.is_finite())
            && self.ambient.is_finite()
            && self.env_intensity.is_finite();
        if ok && finite {
            self.look.check().map_err(CoreError::Invalid)
        } else {
            Err(CoreError::Invalid("render settings out of range".into()))
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub(crate) name: String,
    pub(crate) scene: Scene,
    /// Shared so that history entries and the renderer hold them cheaply.
    pub(crate) meshes: BTreeMap<AssetId, Arc<MeshAsset>>,
    pub(crate) materials: BTreeMap<AssetId, Material>,
    pub(crate) settings: RenderSettings,
    /// Shared, because every shown frame is a posed copy of the project.
    pub(crate) timeline: Arc<Timeline>,
    pub(crate) rigs: crate::rig::Rigs,
    /// Only in copies made for one picture; never saved.
    pub shown: Shown,
    /// Terrain, sky, props, weather and physics as recipes. Shared too.
    pub(crate) world: Arc<WorldDef>,
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        Project {
            name: name.into(),
            scene: Scene::default(),
            meshes: BTreeMap::new(),
            materials: BTreeMap::new(),
            settings: RenderSettings::default(),
            timeline: Arc::default(),
            rigs: Default::default(),
            shown: Shown::default(),
            world: Arc::default(),
        }
    }

    /// Builds a project from stored parts; every reference is checked.
    pub fn from_parts(
        name: String,
        scene: Scene,
        meshes: BTreeMap<AssetId, Arc<MeshAsset>>,
        materials: BTreeMap<AssetId, Material>,
        settings: RenderSettings,
        timeline: Timeline,
    ) -> Result<Self> {
        let shown = Shown::default();
        let world = Arc::default();
        let p = Project {
            name,
            scene,
            meshes,
            materials,
            settings,
            timeline: Arc::new(timeline),
            rigs: Default::default(),
            shown,
            world,
        };
        p.settings.validate()?;
        for (id, n) in p.scene.iter() {
            p.check_kind(&n.kind).map_err(|e| CoreError::Invalid(format!("node {}: {e}", id.0)))?;
        }
        if p.materials.values().any(|m| !m.is_finite()) {
            return Err(CoreError::Invalid("material holds a non-finite number".into()));
        }
        if let Some(id) = p.materials.keys().find(|id| p.meshes.contains_key(id)) {
            return Err(CoreError::Invalid(format!("asset id {} is used twice", id.0)));
        }
        p.timeline.check().map_err(CoreError::Invalid)?;
        p.check_timeline_links()?;
        Ok(p)
    }

    /// The project with another world; its links are checked.
    pub fn with_world(mut self, world: WorldDef) -> Result<Self> {
        self.check_world(&world)?;
        self.world = Arc::new(world);
        Ok(self)
    }

    pub(crate) fn check_world(&self, w: &WorldDef) -> Result<()> {
        w.check().map_err(CoreError::Invalid)?;
        for id in w.nodes() {
            if !matches!(self.scene.node(NodeId(id))?.kind, NodeKind::Mesh { .. } | NodeKind::Group) {
                return Err(CoreError::Invalid(format!("node {id} cannot have a body")));
            }
        }
        let clips = &self.timeline.clips;
        for (name, s) in &w.simulations {
            if let Some(c) = [Some(name), s.follow.as_ref()].into_iter().flatten().find(|c| !clips.contains_key(*c)) {
                return Err(CoreError::Invalid(format!("simulate {name:?}: clip {c:?} does not exist")));
            }
        }
        Ok(())
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn scene(&self) -> &Scene {
        &self.scene
    }
    pub fn meshes(&self) -> &BTreeMap<AssetId, Arc<MeshAsset>> {
        &self.meshes
    }
    pub fn materials(&self) -> &BTreeMap<AssetId, Material> {
        &self.materials
    }
    pub fn settings(&self) -> &RenderSettings {
        &self.settings
    }
    pub fn timeline(&self) -> &Timeline {
        &self.timeline
    }
    pub fn world(&self) -> &WorldDef {
        &self.world
    }
    pub fn shared_world(&self) -> Arc<WorldDef> {
        self.world.clone()
    }
    /// For drags that need the timeline as it was at their start.
    pub fn shared_timeline(&self) -> Arc<Timeline> {
        self.timeline.clone()
    }

    /// The track's target exists and has the property.
    pub(crate) fn check_track(&self, id: &TrackId) -> Result<()> {
        let fits = match id.target {
            Target::Node(n) => id.property.fits(crate::animation::node_type(&self.scene.node(NodeId(n))?.kind)),
            Target::Material(m) => {
                if !self.materials.contains_key(&AssetId(m)) {
                    return Err(CoreError::MissingAsset(AssetId(m)));
                }
                crate::animation::read(self, *id).is_some()
            }
        };
        if fits {
            Ok(())
        } else {
            Err(CoreError::Invalid(format!("{:?} has no {}", id.target, id.property.name())))
        }
    }

    /// Everything the timeline names is in the project.
    pub(crate) fn check_timeline_links(&self) -> Result<()> {
        let t = &self.timeline;
        t.clips.values().flat_map(|c| c.tracks.keys()).try_for_each(|id| self.check_track(id))?;
        self.check_shot_links()
    }

    pub(crate) fn check_shot_links(&self) -> Result<()> {
        for c in self.timeline.shots.values().filter_map(|s| s.camera) {
            if !matches!(self.scene.node(NodeId(c))?.kind, NodeKind::Camera(_)) {
                return Err(CoreError::Invalid(format!("node {c} is not a camera")));
            }
        }
        for e in self.timeline.all_effects() {
            let hides = if let EffectKind::Cape { hides, .. } = e.kind { hides } else { None };
            [e.follow, hides].into_iter().flatten().try_for_each(|n| self.scene.node(NodeId(n)).map(drop))?;
        }
        Ok(())
    }

    /// Next unused id for a mesh or material (they share one id space).
    pub fn next_asset_id(&self) -> AssetId {
        let last = |k: Option<&AssetId>| k.map_or(0, |id| id.0);
        AssetId(last(self.meshes.keys().next_back()).max(last(self.materials.keys().next_back())) + 1)
    }

    pub(crate) fn check_kind(&self, kind: &NodeKind) -> Result<()> {
        match kind {
            NodeKind::Mesh { mesh, material } => {
                if !self.meshes.contains_key(mesh) {
                    return Err(CoreError::MissingAsset(*mesh));
                }
                if !self.materials.contains_key(material) {
                    return Err(CoreError::MissingAsset(*material));
                }
            }
            NodeKind::Light(l) => {
                if !(l.color.iter().all(|c| c.is_finite()) && l.intensity.is_finite() && l.radius.is_finite()) {
                    return Err(CoreError::Invalid("light holds a non-finite number".into()));
                }
                l.lamp.check(l.kind).map_err(|m| CoreError::Invalid(format!("light: {m}")))?;
            }
            NodeKind::Camera(c) => {
                if !(c.fov_y_degrees > 0.1 && c.fov_y_degrees < 179.0 && c.near > 0.0 && c.near.is_finite()) {
                    return Err(CoreError::Invalid("camera field of view or near plane out of range".into()));
                }
                c.lens.check().map_err(|m| CoreError::Invalid(format!("camera: {m}")))?;
            }
            NodeKind::Group => {}
        }
        Ok(())
    }

    pub fn is_asset_used(&self, id: AssetId) -> bool {
        self.scene
            .iter()
            .any(|(_, n)| matches!(n.kind, NodeKind::Mesh { mesh, material } if mesh == id || material == id))
    }

    /// Adds a mesh to a copy made for one picture, without undo and checks.
    pub fn show_mesh(&mut self, mesh: Arc<MeshAsset>) -> AssetId {
        let id = self.next_asset_id();
        self.meshes.insert(id, mesh);
        id
    }

    /// Shows a mesh under a fixed id, so that the graphics card keeps it from
    /// frame to frame although other shown meshes come and go.
    pub fn show_mesh_at(&mut self, id: AssetId, mesh: Arc<MeshAsset>) {
        self.meshes.insert(id, mesh);
    }

    /// Changes the look of a copy made for one picture.
    pub fn show_settings(&mut self, to: RenderSettings) {
        self.settings = to;
    }

    /// Changes a light of a copy made for one picture.
    pub fn show_light(&mut self, id: NodeId, light: crate::Light, transform: crate::Transform) {
        if let Some(n) = self.scene.nodes.get_mut(&id) {
            (n.kind, n.transform) = (NodeKind::Light(light), transform);
        }
    }

    /// See [`Project::show_mesh`].
    pub fn show_material(&mut self, m: Material) -> AssetId {
        let id = self.next_asset_id();
        self.materials.insert(id, m);
        id
    }

    /// Adds a node at the end of its parent. See [`Project::show_mesh`].
    pub fn show_node(&mut self, parent: Option<NodeId>, mut node: Node) -> NodeId {
        let id = self.scene.next_id();
        node.parent = parent.filter(|p| self.scene.contains(*p));
        if let Ok(siblings) = self.scene.siblings_mut(node.parent) {
            siblings.push(id);
        }
        self.scene.nodes.insert(id, node);
        id
    }

    /// Triangles of all visible mesh nodes.
    pub fn visible_triangles(&self) -> usize {
        let count = |id: NodeId| match self.scene.nodes[&id].kind {
            NodeKind::Mesh { mesh, .. } => self.meshes[&mesh].data.triangle_count(),
            _ => 0,
        };
        self.scene.walk().iter().filter(|v| v.visible).map(|v| count(v.id)).sum()
    }

    pub fn bounds(&self, ids: &[NodeId]) -> Aabb {
        self.scene.bounds(ids, |m| self.meshes.get(&m).map(|a| a.aabb))
    }

    /// Camera for final renders.
    pub fn render_camera(&self) -> Option<(NodeId, CameraData)> {
        let camera = |id: NodeId| match self.scene.get(id)?.kind {
            NodeKind::Camera(c) => Some((id, c)),
            _ => None,
        };
        self.settings
            .active_camera
            .and_then(camera)
            .or_else(|| self.scene.walk().into_iter().find_map(|v| camera(v.id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::sample_project;

    #[test]
    fn sample_is_valid_and_has_a_camera() {
        let p = sample_project("s");
        let again = Project::from_parts(
            p.name.clone(),
            p.scene.clone(),
            p.meshes.clone(),
            p.materials.clone(),
            p.settings,
            Timeline::default(),
        )
        .unwrap();
        assert_eq!(p, again);
        assert_eq!(p.render_camera().unwrap().0, NodeId(5));
        assert_eq!(p.visible_triangles(), 2 + 12 + 48 * 2 * 23);
    }

    #[test]
    fn dangling_asset_is_refused() {
        let p = sample_project("s");
        let r = Project::from_parts(p.name, p.scene, p.meshes, BTreeMap::new(), p.settings, Timeline::default());
        assert!(r.is_err());
    }
}
