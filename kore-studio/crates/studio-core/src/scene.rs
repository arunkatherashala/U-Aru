//! Scene graph: named nodes with local transforms in a hierarchy.

use crate::{Aabb, CoreError, Result};
use glam::{EulerRot, Mat4, Quat, Vec3};
pub use killer_core::optics::LightKind;
use killer_core::optics::{Lamp, Lens};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssetId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Transform { translation: Vec3::ZERO, rotation: Quat::IDENTITY, scale: Vec3::ONE }
    }
}

impl Transform {
    pub fn at(translation: Vec3) -> Self {
        Transform { translation, ..Default::default() }
    }

    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }

    /// Closest transform to a matrix (shear is lost).
    pub fn from_matrix(m: &Mat4) -> Self {
        let (scale, rotation, translation) = m.to_scale_rotation_translation();
        Transform { translation, rotation, scale }
    }

    /// Places a node at `eye` with its -Z axis towards `target`.
    pub fn looking_at(eye: Vec3, target: Vec3) -> Self {
        let forward = (target - eye).try_normalize().unwrap_or(Vec3::NEG_Z);
        Transform { translation: eye, rotation: rotation_from_forward(forward), scale: Vec3::ONE }
    }

    pub fn euler_degrees(&self) -> Vec3 {
        let (y, x, z) = self.rotation.to_euler(EulerRot::YXZ);
        // Adding zero turns -0 into 0.
        Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees()) + Vec3::ZERO
    }

    pub fn set_euler_degrees(&mut self, e: Vec3) {
        self.rotation = Quat::from_euler(EulerRot::YXZ, e.y.to_radians(), e.x.to_radians(), e.z.to_radians());
    }

    pub fn is_finite(&self) -> bool {
        self.translation.is_finite() && self.rotation.is_finite() && self.scale.is_finite()
    }
}

/// Rotation that turns -Z into `forward`, keeping +Y up where possible.
pub fn rotation_from_forward(forward: Vec3) -> Quat {
    let back = -forward.normalize();
    let up = if back.y.abs() > 0.9999 { Vec3::NEG_Z * back.y.signum() } else { Vec3::Y };
    let right = up.cross(back).normalize();
    Quat::from_mat3(&glam::Mat3::from_cols(right, back.cross(right), back)).normalize()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub kind: LightKind,
    pub color: [f32; 3],
    pub intensity: f32,
    /// Emitter size; widens highlights.
    pub radius: f32,
    /// False for a fill light that adds only diffuse light.
    pub specular: bool,
    pub casts_shadow: bool,
    /// Physical units, temperature, cone and size.
    pub lamp: Lamp,
}

impl Default for Light {
    fn default() -> Self {
        Light {
            kind: LightKind::Directional,
            color: [1.0, 0.96, 0.88],
            intensity: 1.15,
            radius: 0.06,
            specular: true,
            casts_shadow: true,
            lamp: Lamp::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraData {
    pub fov_y_degrees: f32,
    pub near: f32,
    pub lens: Lens,
}

impl Default for CameraData {
    fn default() -> Self {
        CameraData { fov_y_degrees: 37.8, near: 0.1, lens: Lens::default() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NodeKind {
    Group,
    Mesh { mesh: AssetId, material: AssetId },
    Light(Light),
    Camera(CameraData),
}

impl NodeKind {
    pub fn label(&self) -> &'static str {
        match self {
            NodeKind::Group => "Group",
            NodeKind::Mesh { .. } => "Mesh",
            NodeKind::Light(_) => "Light",
            NodeKind::Camera(_) => "Camera",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub name: String,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub transform: Transform,
    pub visible: bool,
    pub kind: NodeKind,
}

impl Node {
    pub fn new(name: impl Into<String>, kind: NodeKind) -> Self {
        Node {
            name: name.into(),
            parent: None,
            children: Vec::new(),
            transform: Transform::default(),
            visible: true,
            kind,
        }
    }

    pub fn with_transform(mut self, t: Transform) -> Self {
        self.transform = t;
        self
    }
}

/// A node seen by a depth-first walk, with inherited state resolved.
#[derive(Clone, Copy, Debug)]
pub struct Visit {
    pub id: NodeId,
    pub depth: usize,
    pub world: Mat4,
    /// True when the node and all its ancestors are visible.
    pub visible: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub(crate) nodes: BTreeMap<NodeId, Node>,
    pub(crate) roots: Vec<NodeId>,
}

impl Scene {
    /// Builds a scene from stored parts and checks every link.
    pub fn from_parts(nodes: BTreeMap<NodeId, Node>, roots: Vec<NodeId>) -> Result<Scene> {
        let scene = Scene { nodes, roots };
        scene.validate()?;
        Ok(scene)
    }

    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(&id)
    }

    pub fn node(&self, id: NodeId) -> Result<&Node> {
        self.nodes.get(&id).ok_or(CoreError::MissingNode(id))
    }

    pub(crate) fn node_mut(&mut self, id: NodeId) -> Result<&mut Node> {
        self.nodes.get_mut(&id).ok_or(CoreError::MissingNode(id))
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.nodes.contains_key(&id)
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn roots(&self) -> &[NodeId] {
        &self.roots
    }

    pub fn iter(&self) -> impl Iterator<Item = (NodeId, &Node)> {
        self.nodes.iter().map(|(id, n)| (*id, n))
    }

    /// Next unused id. Ids come from the content alone, so undo leaves no trace.
    pub fn next_id(&self) -> NodeId {
        NodeId(self.nodes.keys().next_back().map_or(1, |id| id.0 + 1))
    }

    pub fn find_by_name(&self, name: &str) -> Option<NodeId> {
        self.walk().into_iter().map(|v| v.id).find(|id| self.nodes[id].name == name)
    }

    pub fn siblings(&self, parent: Option<NodeId>) -> Result<&[NodeId]> {
        match parent {
            None => Ok(&self.roots),
            Some(p) => Ok(&self.node(p)?.children),
        }
    }

    pub(crate) fn siblings_mut(&mut self, parent: Option<NodeId>) -> Result<&mut Vec<NodeId>> {
        match parent {
            None => Ok(&mut self.roots),
            Some(p) => Ok(&mut self.node_mut(p)?.children),
        }
    }

    /// Depth-first walk in outliner order. Iterative: deep chains are safe.
    pub fn walk(&self) -> Vec<Visit> {
        let mut out = Vec::with_capacity(self.nodes.len());
        let mut stack: Vec<(NodeId, usize, Mat4, bool)> =
            self.roots.iter().rev().map(|r| (*r, 0, Mat4::IDENTITY, true)).collect();
        while let Some((id, depth, parent, parent_visible)) = stack.pop() {
            let Some(n) = self.nodes.get(&id) else { continue };
            let world = parent * n.transform.matrix();
            let visible = parent_visible && n.visible;
            out.push(Visit { id, depth, world, visible });
            stack.extend(n.children.iter().rev().map(|c| (*c, depth + 1, world, visible)));
        }
        out
    }

    /// World matrix of the node's parent (identity for a root).
    pub fn parent_world(&self, id: NodeId) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        let mut at = self.get(id).and_then(|n| n.parent);
        while let Some(n) = at.and_then(|p| self.get(p)) {
            m = n.transform.matrix() * m;
            at = n.parent;
        }
        m
    }

    pub fn world(&self, id: NodeId) -> Mat4 {
        self.get(id).map_or(Mat4::IDENTITY, |n| self.parent_world(id) * n.transform.matrix())
    }

    /// True when `id` is `ancestor` or lies below it.
    pub fn is_under(&self, id: NodeId, ancestor: NodeId) -> bool {
        let mut at = Some(id);
        while let Some(i) = at {
            if i == ancestor {
                return true;
            }
            at = self.get(i).and_then(|n| n.parent);
        }
        false
    }

    /// The node and everything below it, parents first.
    pub fn descendants(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![id];
        while let Some(i) = stack.pop() {
            if let Some(n) = self.get(i) {
                out.push(i);
                stack.extend(n.children.iter().rev());
            }
        }
        out
    }

    /// Checks links, reachability and numbers. Used on data read from disk.
    pub fn validate(&self) -> Result<()> {
        let bad = |m: String| Err(CoreError::Invalid(m));
        let mut seen = BTreeSet::new();
        let mut stack: Vec<(NodeId, Option<NodeId>)> = self.roots.iter().map(|r| (*r, None)).collect();
        while let Some((id, parent)) = stack.pop() {
            let n = self.node(id)?;
            if !seen.insert(id) {
                return bad(format!("node {} appears twice in the hierarchy", id.0));
            }
            if n.parent != parent {
                return bad(format!("node {} has a wrong parent link", id.0));
            }
            if !n.transform.is_finite() {
                return bad(format!("node {} has a non-finite transform", id.0));
            }
            stack.extend(n.children.iter().map(|c| (*c, Some(id))));
        }
        if seen.len() != self.nodes.len() {
            return bad(format!("{} nodes are not reachable", self.nodes.len() - seen.len()));
        }
        Ok(())
    }

    /// World-space bounds of the visible meshes under `ids` (all when empty).
    pub fn bounds(&self, ids: &[NodeId], mesh_aabb: impl Fn(AssetId) -> Option<Aabb>) -> Aabb {
        let mut out = Aabb::EMPTY;
        for v in self.walk().iter().filter(|v| v.visible) {
            if !ids.is_empty() && !ids.iter().any(|i| self.is_under(v.id, *i)) {
                continue;
            }
            if let NodeKind::Mesh { mesh, .. } = self.nodes[&v.id].kind {
                if let Some(b) = mesh_aabb(mesh) {
                    out.union(&b.transformed(&v.world));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_at_points_minus_z() {
        for target in [Vec3::new(3.0, -2.0, 1.0), Vec3::Y * 5.0, Vec3::NEG_Y * 5.0] {
            let t = Transform::looking_at(Vec3::ZERO, target);
            let f = t.rotation * Vec3::NEG_Z;
            assert!((f - target.normalize()).length() < 1e-4, "{target} -> {f}");
        }
    }

    #[test]
    fn euler_round_trip() {
        let mut t = Transform::default();
        t.set_euler_degrees(Vec3::new(20.0, -130.0, 45.0));
        assert!((t.euler_degrees() - Vec3::new(20.0, -130.0, 45.0)).length() < 1e-2);
    }

    #[test]
    fn validate_catches_broken_links() {
        let mut nodes = BTreeMap::new();
        nodes.insert(NodeId(1), Node::new("a", NodeKind::Group));
        nodes.insert(NodeId(2), Node::new("b", NodeKind::Group));
        assert!(Scene::from_parts(nodes.clone(), vec![NodeId(1)]).is_err(), "unreachable");
        assert!(Scene::from_parts(nodes.clone(), vec![NodeId(1), NodeId(1)]).is_err(), "twice");
        assert!(Scene::from_parts(nodes.clone(), vec![NodeId(1), NodeId(3)]).is_err(), "missing");
        assert!(Scene::from_parts(nodes, vec![NodeId(1), NodeId(2)]).is_ok());
    }

    #[test]
    fn a_very_deep_chain_does_not_overflow_the_stack() {
        let n = 50_000u64;
        let nodes = (1..=n)
            .map(|i| {
                let mut node = Node::new("n", NodeKind::Group);
                node.parent = (i > 1).then(|| NodeId(i - 1));
                node.children = if i < n { vec![NodeId(i + 1)] } else { vec![] };
                (NodeId(i), node)
            })
            .collect();
        let s = Scene::from_parts(nodes, vec![NodeId(1)]).unwrap();
        assert_eq!(s.walk().len(), n as usize);
        assert_eq!(s.descendants(NodeId(1)).len(), n as usize);
    }
}
