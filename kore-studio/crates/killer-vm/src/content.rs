//! Built-in content: sets, character bodies, clips and effects.

pub use killer_core::framework::{standard_clips, standard_rig};
pub use killer_core::{clip_library, find_clip, watermelon_superhero};
use killer_core::framework::CharacterConfig;
use killer_core::math::Vec3;
use killer_core::rig::Rig;
use killer_core::scene::Node;
use killer_core::vfx::Emitter;

pub fn character(config: &CharacterConfig) -> Result<(Node, Rig), String> {
    killer_core::build_character(config)
}

pub fn emitter(preset: &str) -> Result<Emitter, String> {
    Emitter::preset(preset)
}

pub fn effect_node(preset: &str, seed: u64, t: f32, origin: Vec3) -> Result<Node, String> {
    killer_core::build_vfx_node(preset, seed, t, origin)
}
