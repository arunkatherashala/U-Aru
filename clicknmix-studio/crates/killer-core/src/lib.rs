//! ClickNMix Studio core engine.
//!
//! Scene graph, math, procedural characters and animation clips.
//! Scripted from Sai's own language, Killer (see `studio-script`).

pub mod animation;
pub mod character;
pub mod facial;
pub mod framework;
pub mod vfx;
pub mod math;
pub mod rig;
pub mod scene;
pub mod validate;

pub use animation::{capture_rest, clip_library, find_clip, foot_slide_metric, world_position, AnimState, Clip, StateMachine};
pub use character::watermelon_superhero;
pub use framework::{build_character, standard_clips, standard_rig, CharacterConfig};
pub use vfx::{build_vfx_node, simulate as simulate_vfx, Emitter, Particle, PRESETS as VFX_PRESETS};
pub use facial::{FacialController, MorphMesh, CHANNELS, EXPRESSIONS};
pub use math::{Mat4, Quat, Vec3};
pub use rig::{ik_pose, limb_fk, two_bone_ik, Bone, Rig, SkinBinding};
pub use validate::{validate_mesh, validate_scene, MeshReport};
pub use scene::{Camera, Color, Light, Material, Mesh, Node, Scene, Transform};
