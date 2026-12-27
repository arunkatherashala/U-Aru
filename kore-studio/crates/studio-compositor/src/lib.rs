//! Studio Compositor: Node-based compositing and visual effects.

pub mod graph;
pub mod nodes;
pub mod evaluation;
pub mod ui;

pub use graph::{Graph, Node, NodeId, Edge};
pub use evaluation::Evaluator;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug)]
pub enum Error {
    NodeNotFound(NodeId),
    InvalidConnection(String),
    CircularDependency,
    Evaluation(String),
    TypeMismatch(String),
    Io(std::io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NodeNotFound(id) => write!(f, "Node not found: {:?}", id),
            Error::InvalidConnection(e) => write!(f, "Invalid connection: {}", e),
            Error::CircularDependency => write!(f, "Circular dependency detected"),
            Error::Evaluation(e) => write!(f, "Evaluation error: {}", e),
            Error::TypeMismatch(e) => write!(f, "Type mismatch: {}", e),
            Error::Io(e) => write!(f, "I/O error: {}", e),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;
