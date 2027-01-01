//! Projects as Killer text.
//!
//! Scene content lives in `.killer`; the scene graph of studio-core is its
//! working copy in memory. [`describe`] writes a project as a Killer stage and
//! [`build`] makes a project from one.

pub mod commands;
pub mod film;
mod particles;
mod shutter;

use killer_vm::stage::{
    StageDef, StageKind, StageLight, StageMaterial, StageMesh, StageNode, StagePicture, StageShape, StageWorldLight,
};
use std::collections::BTreeMap;
use std::sync::Arc;
use studio_core::glam::{Quat, Vec3};
use studio_core::{
    AssetId, CameraData, Light, Material, MeshAsset, MeshData, MeshSource, Node, NodeId, NodeKind, Primitive, Project,
    RenderSettings, Scene, Transform,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<studio_core::CoreError> for Error {
    fn from(e: studio_core::CoreError) -> Self {
        Error(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// A new project, from `killer/studio/starter.killer`.
pub fn starter_project(name: &str) -> Result<Project> {
    let fail = |e: killer_vm::ScriptError| Error(format!("starter.killer: {}", e.0));
    let text = killer_vm::content::text("studio/starter.killer").map_err(fail)?;
    let mut stage = killer_vm::run_killer_stage(&text).map_err(fail)?;
    stage.title = Some(name.into());
    build(&stage, BTreeMap::new())
}

/// A whole project from a script that writes its scene node by node, with its
/// own clips, shots and movie. Not for scripts that use `studio.play`.
pub fn project_from_script(text: &str) -> Result<Project> {
    build(&killer_vm::run_killer_stage(text).map_err(|e| Error(e.0))?, BTreeMap::new())
}

/// The whole project as Killer text. Imported meshes appear as `"stored"`;
/// their triangles are not in the text.
pub fn to_killer(p: &Project) -> String {
    describe(p).to_killer()
}

pub fn describe(p: &Project) -> StageDef {
    let s = p.settings();
    StageDef {
        title: Some(p.name().into()),
        picture: Some(StagePicture { width: s.width, height: s.height, fps: s.fps, frames: s.frames }),
        backdrop: Some(s.background.into()),
        world_light: Some(StageWorldLight {
            ambient: s.ambient,
            top: s.env_top,
            horizon: s.env_horizon,
            bottom: s.env_bottom,
            intensity: s.env_intensity,
        }),
        look: Some(s.look).filter(|l| *l != Default::default()),
        render_camera: s.active_camera.map(|c| c.0),
        meshes: p
            .meshes()
            .iter()
            .map(|(id, m)| StageMesh {
                id: id.0,
                name: m.name.clone(),
                shape: match m.source {
                    MeshSource::Imported => StageShape::Stored,
                    MeshSource::Primitive(Primitive::Cube { size }) => StageShape::Cube { size },
                    MeshSource::Primitive(Primitive::Sphere { radius, segments, rings }) => {
                        StageShape::Sphere { radius, segments, rings }
                    }
                    MeshSource::Primitive(Primitive::Plane { size, subdivisions }) => {
                        StageShape::Plane { size, subdivisions }
                    }
                    MeshSource::Primitive(Primitive::Piece { size, pieces, seed, piece }) => {
                        StageShape::Piece { size, pieces, seed, piece }
                    }
                },
            })
            .collect(),
        materials: p
            .materials()
            .iter()
            .map(|(id, m)| StageMaterial {
                id: id.0,
                name: m.name.clone(),
                color: m.color,
                emissive: m.emissive,
                pattern: m.pattern,
                surface: m.scalars(),
            })
            .collect(),
        timeline: p.timeline().clone(),
        rigs: p.rigs().iter().map(|(name, r)| (name.clone(), (**r).clone())).collect(),
        // Generated bodies have become stored triangles.
        capsules: BTreeMap::new(),
        sculptures: BTreeMap::new(),
        sheets: BTreeMap::new(),
        world: p.world().clone(),
        nodes: p.scene().walk().iter().filter_map(|v| p.scene().get(v.id).map(|n| describe_node(v.id, n))).collect(),
    }
}

fn describe_node(id: NodeId, n: &Node) -> StageNode {
    StageNode {
        id: id.0,
        name: n.name.clone(),
        parent: n.parent.map(|p| p.0),
        position: n.transform.translation.to_array(),
        rotation: n.transform.rotation.to_array(),
        scale: n.transform.scale.to_array(),
        visible: n.visible,
        kind: match n.kind {
            NodeKind::Group => StageKind::Group,
            NodeKind::Mesh { mesh, material } => StageKind::Object { mesh: mesh.0, material: material.0 },
            NodeKind::Light(l) => StageKind::Light(StageLight {
                kind: l.kind,
                color: l.color,
                intensity: l.intensity,
                radius: l.radius,
                specular: l.specular,
                shadow: l.casts_shadow,
                lamp: l.lamp,
            }),
            NodeKind::Camera(c) => StageKind::Camera { fov: c.fov_y_degrees, near: c.near, lens: c.lens },
        },
    }
}

/// Builds a project. `stored` holds the triangles of `"stored"` meshes by id;
/// every one of them must be used.
pub fn build(stage: &StageDef, mut stored: BTreeMap<u64, MeshData>) -> Result<Project> {
    let mut meshes = BTreeMap::new();
    for m in &stage.meshes {
        meshes.insert(AssetId(m.id), Arc::new(mesh(m, stored.remove(&m.id).or_else(|| generated(stage, m)))?));
    }
    if let Some(id) = stored.keys().next() {
        return Err(Error(format!("stored triangles of mesh {id} belong to no mesh in the script")));
    }
    let materials = stage.materials.iter().map(|m| (AssetId(m.id), material(m))).collect();
    let mut nodes: BTreeMap<NodeId, Node> = BTreeMap::new();
    let mut roots = Vec::new();
    for n in &stage.nodes {
        let id = NodeId(n.id);
        let mut node = Node::new(&n.name, node_kind(&n.kind)).with_transform(transform(n));
        node.visible = n.visible;
        node.parent = n.parent.map(NodeId);
        match node.parent {
            None => roots.push(id),
            Some(p) => match nodes.get_mut(&p) {
                Some(parent) => parent.children.push(id),
                None => return Err(Error(format!("node {}: parent {} does not exist", n.id, p.0))),
            },
        }
        nodes.insert(id, node);
    }
    let name = stage.title.clone().unwrap_or_else(|| "Untitled".into());
    let settings = settings(stage, RenderSettings::default());
    let p = Project::from_parts(
        name,
        Scene::from_parts(nodes, roots)?,
        meshes,
        materials,
        settings,
        stage.timeline.clone(),
    )?;
    Ok(p.with_rigs(stage.rigs.iter().map(|(name, r)| (name.clone(), Arc::new(r.clone()))).collect())?
        .with_world(stage.world.clone())?)
}

/// Triangles of a mesh with the shape `"capsules"`, `"sculpture"` or `"sheet"`.
pub fn generated(stage: &StageDef, m: &StageMesh) -> Option<MeshData> {
    let sculpture = || {
        let s = match (stage.sculptures.get(&m.id), stage.sheets.get(&m.id)) {
            (Some(s), _) => s.mesh(),
            (None, s) => s?.mesh(),
        };
        Some(MeshData { positions: s.positions, normals: s.normals, uvs: s.uvs, indices: s.indices, paint: s.paint })
    };
    stage.capsules.get(&m.id).map(studio_rig::body::mesh).or_else(sculpture)
}

/// `base` with everything the stage sets.
pub fn settings(stage: &StageDef, base: RenderSettings) -> RenderSettings {
    let mut s = base;
    if let Some(p) = stage.picture {
        (s.width, s.height, s.fps, s.frames) = (p.width, p.height, p.fps, p.frames);
    }
    if let Some(b) = stage.backdrop {
        s.background = b.into();
    }
    if let Some(w) = stage.world_light {
        s.ambient = w.ambient;
        (s.env_top, s.env_horizon, s.env_bottom) = (w.top, w.horizon, w.bottom);
        s.env_intensity = w.intensity;
    }
    s.look = stage.look.unwrap_or(s.look);
    s.active_camera = stage.render_camera.map(NodeId).or(s.active_camera);
    s
}

pub fn mesh(m: &StageMesh, stored: Option<MeshData>) -> Result<MeshAsset> {
    let primitive = match (m.shape, stored) {
        (StageShape::Stored | StageShape::Capsules | StageShape::Sculpture | StageShape::Sheet, Some(data)) => {
            return Ok(MeshAsset::imported(&m.name, data)?)
        }
        (StageShape::Stored | StageShape::Capsules | StageShape::Sculpture | StageShape::Sheet, None) => {
            return Err(Error(format!("mesh {:?} is \"stored\", but its triangles are not here", m.name)))
        }
        (_, Some(_)) => return Err(Error(format!("mesh {:?} has triangles it does not need", m.name))),
        (StageShape::Cube { size }, None) => Primitive::Cube { size },
        (StageShape::Sphere { radius, segments, rings }, None) => Primitive::Sphere { radius, segments, rings },
        (StageShape::Plane { size, subdivisions }, None) => Primitive::Plane { size, subdivisions },
        (StageShape::Piece { size, pieces, seed, piece }, None) => Primitive::Piece { size, pieces, seed, piece },
    };
    primitive.validate()?;
    Ok(MeshAsset { name: m.name.clone(), ..MeshAsset::primitive(primitive) })
}

pub fn material(m: &StageMaterial) -> Material {
    Material::from_parts(m.name.clone(), m.color, m.emissive, m.pattern, m.surface)
}

pub fn transform(n: &StageNode) -> Transform {
    Transform {
        translation: Vec3::from_array(n.position),
        rotation: Quat::from_array(n.rotation),
        scale: Vec3::from_array(n.scale),
    }
}

/// Mesh and material ids are taken over unchanged.
pub fn node_kind(k: &StageKind) -> NodeKind {
    match *k {
        StageKind::Group => NodeKind::Group,
        StageKind::Object { mesh, material } => NodeKind::Mesh { mesh: AssetId(mesh), material: AssetId(material) },
        StageKind::Light(l) => NodeKind::Light(Light {
            kind: l.kind,
            color: l.color,
            intensity: l.intensity,
            radius: l.radius,
            specular: l.specular,
            casts_shadow: l.shadow,
            lamp: l.lamp,
        }),
        StageKind::Camera { fov, near, lens } => NodeKind::Camera(CameraData { fov_y_degrees: fov, near, lens }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::testkit::random_project;

    #[test]
    fn the_starter_scene_comes_from_killer() {
        let p = starter_project("My \"film\"").unwrap();
        assert_eq!(p.name(), "My \"film\"");
        assert_eq!(p.scene().len(), 5);
        assert!(p.render_camera().is_some());
        assert!(p.scene().find_by_name("Sphere").is_some());
    }

    #[test]
    fn script_and_editor_defaults_agree() {
        let stage = killer_vm::run_killer_stage(
            "studio.picture()\nstudio.world_light()\nstudio.light(\"l\")\nstudio.stage_camera(\"c\")\nstudio.material(\"Material\")",
        )
        .unwrap();
        let p = build(&stage, BTreeMap::new()).unwrap();
        assert_eq!(*p.settings(), RenderSettings::default());
        assert_eq!(p.scene().get(NodeId(1)).unwrap().kind, NodeKind::Light(Light::default()));
        assert_eq!(p.scene().get(NodeId(2)).unwrap().kind, NodeKind::Camera(CameraData::default()));
        assert_eq!(p.materials()[&AssetId(1)], Material::default());
    }

    #[test]
    fn project_to_killer_and_back() {
        let (mut animated, mut with_sound) = (0, 0);
        for seed in 0..200 {
            let p = random_project(seed);
            let stored = p
                .meshes()
                .iter()
                .filter(|(_, m)| m.source == MeshSource::Imported)
                .map(|(id, m)| (id.0, m.data.clone()))
                .collect();
            let text = to_killer(&p);
            let stage = killer_vm::run_killer_stage(&text).unwrap();
            assert_eq!(stage.to_killer(), text, "C2, seed {seed}");
            assert_eq!(build(&stage, stored).unwrap(), p, "seed {seed}");
            animated += usize::from(!p.timeline().cuts.is_empty());
            with_sound += usize::from(!p.timeline().audio.tracks.is_empty());
        }
        assert!(animated > 20 && with_sound > 100, "{animated} {with_sound}");
    }
}
