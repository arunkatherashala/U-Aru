//! Project model: scene + assets + render settings.

use crate::{Aabb, AssetId, CameraData, CoreError, Material, MeshAsset, NodeId, NodeKind, Result, Scene};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Backdrop colours in sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Background {
    Vertical { top: [f32; 3], bottom: [f32; 3] },
    Radial { center: [f32; 3], edge: [f32; 3] },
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
    /// Camera used for final renders; the first camera when unset.
    pub active_camera: Option<NodeId>,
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
            active_camera: None,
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
            Ok(())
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
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        Project {
            name: name.into(),
            scene: Scene::default(),
            meshes: BTreeMap::new(),
            materials: BTreeMap::new(),
            settings: RenderSettings::default(),
        }
    }

    /// Builds a project from stored parts; every reference is checked.
    pub fn from_parts(
        name: String,
        scene: Scene,
        meshes: BTreeMap<AssetId, Arc<MeshAsset>>,
        materials: BTreeMap<AssetId, Material>,
        settings: RenderSettings,
    ) -> Result<Self> {
        let p = Project { name, scene, meshes, materials, settings };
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
        Ok(p)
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
            }
            NodeKind::Camera(c) => {
                if !(c.fov_y_degrees > 0.1 && c.fov_y_degrees < 179.0 && c.near > 0.0 && c.near.is_finite()) {
                    return Err(CoreError::Invalid("camera field of view or near plane out of range".into()));
                }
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
        let again =
            Project::from_parts(p.name.clone(), p.scene.clone(), p.meshes.clone(), p.materials.clone(), p.settings)
                .unwrap();
        assert_eq!(p, again);
        assert_eq!(p.render_camera().unwrap().0, NodeId(5));
        assert_eq!(p.visible_triangles(), 2 + 12 + 48 * 2 * 23);
    }

    #[test]
    fn dangling_asset_is_refused() {
        let p = sample_project("s");
        let r = Project::from_parts(p.name, p.scene, p.meshes, BTreeMap::new(), p.settings);
        assert!(r.is_err());
    }
}
