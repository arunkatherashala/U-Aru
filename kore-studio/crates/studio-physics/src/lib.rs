//! Rigid bodies for KORE Studio.
//!
//! * [`World`] steps boxes, spheres, capsules and convex pieces with gravity,
//!   friction, bounce, ball joints and hinges, on terrain and on each other.
//! * [`Hull`] is a convex solid with its mass properties.
//! * [`fracture`] breaks a box into convex pieces.
//!
//! The same calls in the same order give the same bits: no clock, no random
//! numbers and no hash maps; threads look for contacts, but their results are
//! joined in a fixed order. The solver takes small steps with soft
//! contacts and a relaxing pass ("TGS soft"), which keeps high stacks standing.

mod body;
mod collide;
pub mod fracture;
mod hull;
mod joint;
mod solver;
mod terrain;
mod world;

pub use body::{Body, BodyDef, Kind, Shape};
pub use glam;
pub use hull::Hull;
pub use joint::Joint;
pub use terrain::HeightField;
pub use world::World;
