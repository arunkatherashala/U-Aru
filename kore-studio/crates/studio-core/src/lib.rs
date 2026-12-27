//! KORE Studio core: the single source of truth for a movie project.
//!
//! * [`Project`] owns the scene graph, assets and render settings.
//! * [`Command`] is the only way editors change a project; every command
//!   yields its exact inverse, which gives [`History`] undo and redo.
//! * [`animation`] gives the project as it is at one moment of the film.
//! * [`view`], [`pick`] and [`gizmo`] hold the viewport maths, free of any UI
//!   or GPU code so they can be unit-tested.

pub mod animation;
pub mod asset;
pub mod assets;
pub mod captions;
pub mod command;
pub mod gizmo;
pub mod graph;
pub mod modifiers;
pub mod pick;
pub mod project;
pub mod rig;
pub mod scene;
pub mod shown;
#[doc(hidden)]
pub mod testkit;
pub mod view;

pub use asset::{Aabb, Material, MeshAsset, MeshData, MeshSource, Primitive};
pub use assets::{Asset, AssetError, AssetFilter, AssetLibrary, AssetType, AssetVersion};
pub use command::{Command, History, Subtree};
pub use graph::Graph;
pub use modifiers::Modifier;
pub use glam;
pub use killer_core::optics::{FilmLook, Lamp, Lens};
pub use killer_core::particles;
pub use killer_core::world;
pub use killer_core::{audio, skeleton, timeline};
pub use project::{Atmosphere, Background, Project, RenderSettings};
pub use scene::{AssetId, CameraData, Light, LightKind, Node, NodeId, NodeKind, Scene, Transform};

/// Errors from editing or validating a project.
#[derive(Debug, Clone, PartialEq)]
pub enum CoreError {
    MissingNode(NodeId),
    MissingAsset(AssetId),
    DuplicateNode(NodeId),
    /// A node cannot become a child of itself or of its own descendant.
    Cycle(NodeId),
    AssetInUse(AssetId),
    Invalid(String),
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CoreError::MissingNode(n) => write!(f, "node {} does not exist", n.0),
            CoreError::MissingAsset(a) => write!(f, "asset {} does not exist", a.0),
            CoreError::DuplicateNode(n) => write!(f, "node {} already exists", n.0),
            CoreError::Cycle(n) => write!(f, "node {} cannot be moved under itself", n.0),
            CoreError::AssetInUse(a) => write!(f, "asset {} is still used by a node", a.0),
            CoreError::Invalid(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for CoreError {}

pub type Result<T> = std::result::Result<T, CoreError>;
