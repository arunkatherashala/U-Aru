//! Importers: OBJ, glTF 2.0 and Killer scenes.
//!
//! An importer never edits the project. It returns one undoable [`Command`]
//! and a report that says what was *not* imported.

mod clicknmix;
mod gltf_file;
pub mod killer;
mod movie;
mod obj_file;
mod posters;
mod rigs;
mod stage_film;
mod stage_timeline;

pub use movie::set_look;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use studio_core::{
    AssetId, Command, Material, MeshAsset, MeshData, Node, NodeId, NodeKind, Project, RenderSettings, Subtree,
    Transform,
};

#[derive(Debug)]
pub enum ImportError {
    Io(PathBuf, std::io::Error),
    Parse(String),
    UnknownType(PathBuf),
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportError::Io(p, e) => write!(f, "{}: {e}", p.display()),
            ImportError::Parse(m) => f.write_str(m),
            ImportError::UnknownType(p) => {
                write!(f, "{}: only .obj, .gltf, .glb and .killer files can be imported", p.display())
            }
        }
    }
}

impl std::error::Error for ImportError {}

pub type Result<T> = std::result::Result<T, ImportError>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub nodes: usize,
    /// Nodes that show a mesh.
    pub mesh_nodes: usize,
    /// Triangles over all mesh nodes (shared meshes count each time).
    pub triangles: usize,
    pub lights: usize,
    pub cameras: usize,
    /// Distinct meshes and materials stored.
    pub meshes: usize,
    pub materials: usize,
    /// Movement on the timeline.
    pub shots: usize,
    pub clips: usize,
    pub tracks: usize,
    pub keys: usize,
    /// Content of the file that the studio cannot hold yet.
    pub skipped: Vec<String>,
}

impl std::fmt::Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} nodes ({} with meshes, {} lights, {} cameras), {} triangles, {} meshes and {} materials stored",
            self.nodes, self.mesh_nodes, self.lights, self.cameras, self.triangles, self.meshes, self.materials
        )?;
        if self.shots > 0 {
            let (shots, clips) = (self.shots, self.clips);
            write!(f, "; {shots} shots, {clips} clips, {} tracks and {} keys", self.tracks, self.keys)?;
        }
        for s in &self.skipped {
            write!(f, "\nnot imported: {s}")?;
        }
        Ok(())
    }
}

pub struct Import {
    pub command: Command,
    /// The new top node.
    pub root: NodeId,
    pub report: Report,
}

/// File extensions `import_file` accepts.
pub const EXTENSIONS: [&str; 4] = ["obj", "gltf", "glb", "killer"];

pub fn import_file(project: &Project, path: &Path) -> Result<Import> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "obj" => obj_file::import(project, path),
        "gltf" | "glb" => gltf_file::import(project, path),
        "killer" => killer::KillerScene::open(path)?.import_movie(project),
        _ => Err(ImportError::UnknownType(path.to_path_buf())),
    }
}

/// Collects new assets and nodes under one group node.
struct Builder {
    commands: Vec<Command>,
    next_asset: u64,
    next_node: u64,
    root: NodeId,
    nodes: Vec<(NodeId, Node)>,
    index: HashMap<NodeId, usize>,
    root_position: usize,
    triangles: HashMap<AssetId, usize>,
    meshes: HashMap<Vec<u32>, AssetId>,
    materials: HashMap<Vec<u32>, AssetId>,
    report: Report,
    /// Commands that need the new nodes.
    after: Vec<Command>,
}

impl Builder {
    fn new(project: &Project, name: &str) -> Self {
        let root = project.scene().next_id();
        Builder {
            commands: Vec::new(),
            next_asset: project.next_asset_id().0,
            next_node: root.0 + 1,
            root,
            nodes: vec![(root, Node::new(name, NodeKind::Group))],
            index: HashMap::from([(root, 0)]),
            root_position: project.scene().roots().len(),
            triangles: HashMap::new(),
            meshes: HashMap::new(),
            materials: HashMap::new(),
            report: Report::default(),
            after: Vec::new(),
        }
    }

    fn asset_id(&mut self) -> AssetId {
        self.next_asset += 1;
        AssetId(self.next_asset - 1)
    }

    /// Stores a mesh; equal meshes are stored once.
    fn mesh(&mut self, name: &str, mut data: MeshData) -> Result<AssetId> {
        data.fix_winding();
        let bits = |v: &f32| v.to_bits();
        let mut key: Vec<u32> = vec![data.positions.len() as u32];
        key.extend(data.positions.iter().flatten().map(bits));
        key.extend(data.normals.iter().flatten().map(bits));
        key.extend(data.uvs.iter().flatten().map(bits));
        key.extend(&data.indices);
        key.extend(data.paint.iter().flatten().map(bits));
        if let Some(id) = self.meshes.get(&key) {
            return Ok(*id);
        }
        let triangles = data.triangle_count();
        let asset = MeshAsset::imported(name, data).map_err(|e| ImportError::Parse(format!("mesh {name:?}: {e}")))?;
        let id = self.asset_id();
        self.commands.push(Command::PutMesh { id, to: Some(Arc::new(asset)) });
        self.triangles.insert(id, triangles);
        self.meshes.insert(key, id);
        Ok(id)
    }

    /// Stores a finished mesh asset as it is.
    fn mesh_asset(&mut self, asset: MeshAsset) -> AssetId {
        let id = self.asset_id();
        self.triangles.insert(id, asset.data.triangle_count());
        self.report.meshes += 1;
        self.commands.push(Command::PutMesh { id, to: Some(Arc::new(asset)) });
        id
    }

    /// Uses a mesh the project already has.
    fn reuse_mesh(&mut self, id: AssetId, asset: &MeshAsset) -> AssetId {
        self.triangles.insert(id, asset.data.triangle_count());
        id
    }

    /// Stores a material; materials with equal parameters are stored once.
    fn material(&mut self, m: Material) -> AssetId {
        let numbers = m.color.iter().chain(&m.emissive).chain(&m.scalars()).map(|v| v.to_bits()).collect::<Vec<_>>();
        let key = [numbers, vec![m.pattern.into()]].concat();
        if let Some(id) = self.materials.get(&key) {
            return *id;
        }
        let id = self.asset_id();
        self.commands.push(Command::PutMaterial { id, to: Some(m) });
        self.materials.insert(key, id);
        id
    }

    fn node(&mut self, parent: NodeId, name: &str, kind: NodeKind, transform: Transform, visible: bool) -> NodeId {
        let id = NodeId(self.next_node);
        self.next_node += 1;
        self.report.nodes += 1;
        match kind {
            NodeKind::Mesh { mesh, .. } => {
                self.report.mesh_nodes += 1;
                self.report.triangles += self.triangles[&mesh];
            }
            NodeKind::Light(_) => self.report.lights += 1,
            NodeKind::Camera(_) => self.report.cameras += 1,
            NodeKind::Group => {}
        }
        // Such a part was never drawn; keep it, hidden, so that the tree stays complete.
        let placed = transform.is_finite();
        if !placed {
            self.skip(format!("place of part {name:?}: the script gives no usable number (hidden)"));
        }
        let mut n = Node::new(name, kind).with_transform(if placed { transform } else { Transform::default() });
        n.visible = visible && placed;
        n.parent = Some(parent);
        self.index.insert(id, self.nodes.len());
        self.nodes.push((id, n));
        self.nodes[self.index[&parent]].1.children.push(id);
        id
    }

    fn skip(&mut self, what: impl Into<String>) {
        let what = what.into();
        if !self.report.skipped.contains(&what) {
            self.report.skipped.push(what);
        }
    }

    fn finish(mut self, settings: Option<RenderSettings>) -> Import {
        self.report.meshes += self.meshes.len();
        self.report.materials = self.materials.len();
        self.commands.push(Command::Insert {
            parent: None,
            index: self.root_position,
            tree: Subtree { root: self.root, nodes: self.nodes },
        });
        self.commands.append(&mut self.after);
        self.commands.extend(settings.map(Command::SetSettings));
        Import { command: Command::Batch(self.commands), root: self.root, report: self.report }
    }
}

fn stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Import".into())
}

fn linear_to_srgb(v: f32) -> f32 {
    let v = v.max(0.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}
