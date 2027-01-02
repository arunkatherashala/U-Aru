//! What a picture shows besides the scene: simulated particles and where the
//! camera was a moment before. Made by `studio_killer::film` for one frame.

use crate::CameraData;
use glam::Mat4;
use killer_core::particles::Sprite;
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub sprites: Arc<Vec<Sprite>>,
    /// The film camera when the shutter opened, if the picture gets motion blur.
    pub camera_before: Option<(Mat4, CameraData)>,
    /// Number of the picture, if it gets film grain.
    pub frame: u32,
    /// How much the shot is faded to black, 0 to 1.
    pub black: f32,
}
