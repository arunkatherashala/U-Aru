//! Character rigs: skinning, automatic weights, IK, poses and retargeting.
//!
//! The model is `studio_core::skeleton`; a bone is a node of the scene. For a
//! shown frame, tracks set the nodes, then [`solve`] turns the IK chains, then
//! [`bend_meshes`] bends the skins (or [`bends`] describes them for the graphics
//! card). All of it depends on nothing but the posed project.

pub mod body;
pub mod ik;
mod pose;
mod skin;
mod solve;

pub use pose::{bend_scene, capture, retarget, Retargeted};
pub use skin::{auto_weights, bend, Bender, Dual};
pub use solve::{bend_meshes, bends, palette, solve, weights_of, Bent, Solved};
