//! Killer-defined editor commands, turned into Studio commands.
//!
//! The Killer side (`killer_vm::commands`) only describes meshes and scene operations. This module is the
//! execution infrastructure: it stores the meshes, makes one [`studio_core::Command::Batch`] and runs it
//! through the existing undo stack. Nothing here changes the project file format: a generated mesh is an
//! ordinary imported mesh.

use crate::Error;
use killer_vm::commands::{
    parse_library, run_command, CancelToken, CommandDef, Context, Library, Limits, Op, PanelDef, ParamValue,
};
use std::collections::BTreeMap;
use std::sync::Arc;
use studio_core::glam::{Quat, Vec3};
use studio_core::{
    AssetId, Command, History, Material, MeshAsset, MeshData, Node, NodeId, NodeKind, Project, Subtree, Transform,
};

/// Commands and panels shipped with the Studio (Killer text, read at compile time).
pub const BUILTIN: &str = include_str!("../../../killer/studio/commands.killer");

/// The registry: what the menu and the panels list.
#[derive(Clone, Debug, Default)]
pub struct KillerCommands {
    lib: Library,
}

/// A finished run, not yet applied.
#[derive(Clone, Debug)]
pub struct Planned {
    pub label: String,
    pub command: Command,
    pub digest: u64,
    pub log: Vec<String>,
    pub steps: u64,
    pub vertices: usize,
}

impl KillerCommands {
    pub fn builtin() -> Self {
        let mut r = KillerCommands::default();
        r.add_source(BUILTIN, "studio/commands.killer").expect("the built-in commands parse");
        r
    }

    /// Adds the commands and panels of a Killer file. Names must be new.
    pub fn add_source(&mut self, source: &str, file: &str) -> Result<(), Error> {
        let lib = parse_library(source, file).map_err(|e| Error(e.0))?;
        for c in &lib.commands {
            if self.command(&c.name).is_some() {
                return Err(Error(format!("{file}: command '{}' already exists", c.name)));
            }
        }
        self.lib.commands.extend(lib.commands);
        self.lib.panels.extend(lib.panels);
        Ok(())
    }

    pub fn commands(&self) -> &[CommandDef] {
        &self.lib.commands
    }
    pub fn panels(&self) -> &[PanelDef] {
        &self.lib.panels
    }
    pub fn command(&self, name: &str) -> Option<&CommandDef> {
        self.lib.commands.iter().find(|c| c.name == name)
    }

    /// Runs a command against `project` without changing it. Errors (with line numbers), cancellation
    /// and timeouts return `Err`; the project is only read.
    pub fn plan(
        &self,
        name: &str,
        args: &BTreeMap<String, ParamValue>,
        project: &Project,
        cancel: &CancelToken,
        limits: Limits,
    ) -> Result<Planned, Error> {
        let def = self.command(name).ok_or_else(|| Error(format!("no Killer command named '{name}'")))?;
        let ctx = Context {
            nodes: project.scene().iter().map(|(_, n)| (n.name.clone(), n.transform.translation.to_array())).collect(),
        };
        let out = run_command(def, args, &ctx, cancel, limits).map_err(|e| Error(format!("{}: {}", def.label, e.0)))?;
        let vertices = out.meshes.iter().map(|m| m.positions.len()).sum();
        let command = to_command(&out, project)?;
        Ok(Planned {
            label: def.label.clone(),
            command,
            digest: out.digest(),
            log: out.log,
            steps: out.steps,
            vertices,
        })
    }

    /// `plan` and apply as one undo step labelled with the command's label.
    pub fn run(
        &self,
        name: &str,
        args: &BTreeMap<String, ParamValue>,
        history: &mut History,
        project: &mut Project,
        cancel: &CancelToken,
        limits: Limits,
    ) -> Result<Planned, Error> {
        let planned = self.plan(name, args, project, cancel, limits)?;
        history
            .run(project, planned.label.clone(), planned.command.clone())
            .map_err(|e| Error(format!("{}: {e}", planned.label)))?;
        Ok(planned)
    }
}

/// One batch: assets first, then nodes in the order Killer made them. Applying it is all-or-nothing.
fn to_command(out: &killer_vm::commands::Output, project: &Project) -> Result<Command, Error> {
    let scene = project.scene();
    let mut next_asset = project.next_asset_id().0;
    let mut next_node = scene.next_id().0;
    let mut cmds: Vec<Command> = Vec::new();

    let used: Vec<bool> = (0..out.meshes.len())
        .map(|i| out.ops.iter().any(|o| matches!(o, Op::AddNode { mesh: Some(m), .. } if *m == i)))
        .collect();
    let mut mesh_ids: BTreeMap<usize, AssetId> = BTreeMap::new();
    for (i, m) in out.meshes.iter().enumerate().filter(|(i, _)| used[*i]) {
        let mut data = MeshData {
            positions: m.positions.clone(),
            normals: vec![[0.0; 3]; m.positions.len()],
            uvs: m.positions.iter().map(|p| [p[0], p[2]]).collect(),
            indices: m.indices.clone(),
            paint: Vec::new(),
        };
        data.recompute_normals();
        let asset = MeshAsset::imported(m.name.clone(), data).map_err(|e| Error(format!("mesh '{}': {e}", m.name)))?;
        let id = AssetId(next_asset);
        next_asset += 1;
        cmds.push(Command::PutMesh { id, to: Some(Arc::new(asset)) });
        mesh_ids.insert(i, id);
    }

    let mut materials: BTreeMap<[u32; 3], AssetId> = BTreeMap::new();
    let mut added: Vec<NodeId> = Vec::new();
    let mut children: BTreeMap<Option<NodeId>, usize> = BTreeMap::new();
    let mut moved: BTreeMap<String, Transform> = BTreeMap::new();
    for op in &out.ops {
        match op {
            Op::AddNode { name, mesh, parent, position, rotate_y_degrees, scale, color } => {
                let kind = match mesh {
                    None => NodeKind::Group,
                    Some(m) => {
                        let key = color.map(f32::to_bits);
                        let material = *materials.entry(key).or_insert_with(|| {
                            let id = AssetId(next_asset);
                            next_asset += 1;
                            cmds.push(Command::PutMaterial {
                                id,
                                to: Some(Material {
                                    name: format!("Killer {}", id.0),
                                    color: *color,
                                    ..Material::default()
                                }),
                            });
                            id
                        });
                        NodeKind::Mesh { mesh: mesh_ids[m], material }
                    }
                };
                let t = Transform {
                    translation: Vec3::from_array(*position),
                    rotation: Quat::from_rotation_y(rotate_y_degrees.to_radians()),
                    scale: Vec3::from_array(*scale),
                };
                let id = NodeId(next_node);
                next_node += 1;
                let parent = parent.map(|p| added[p]);
                let index = *children.entry(parent).or_insert_with(|| match parent {
                    None => scene.roots().len(),
                    Some(_) => 0,
                });
                *children.get_mut(&parent).expect("just inserted") += 1;
                cmds.push(Command::Insert {
                    parent,
                    index,
                    tree: Subtree::single(id, Node::new(name.clone(), kind).with_transform(t)),
                });
                added.push(id);
            }
            Op::SetPosition { name, position } => {
                let node = scene.find_by_name(name).ok_or_else(|| Error(format!("no node named '{name}'")))?;
                let mut t = moved
                    .get(name)
                    .copied()
                    .unwrap_or_else(|| scene.get(node).map(|n| n.transform).unwrap_or_default());
                t.translation = Vec3::from_array(*position);
                moved.insert(name.clone(), t);
                cmds.push(Command::SetTransform { node, to: t });
            }
            Op::Remove { name } => {
                let node = scene.find_by_name(name).ok_or_else(|| Error(format!("no node named '{name}'")))?;
                cmds.push(Command::Remove { node });
            }
        }
    }
    Ok(Command::Batch(cmds))
}
