//! Viewport camera navigation for KORE Studio.
//!
//! Provides smooth, DCC-compatible camera controls:
//! * [`viewport_camera`] - Core camera controls: orbit, pan, dolly, and frame selected
//! * [`navigation_modes`] - Navigation styles: Maya, Blender, Cinema4D

pub mod navigation_modes;
pub mod viewport_camera;

pub use navigation_modes::{NavigationMode, NavigationStyle};
pub use viewport_camera::{Camera, CameraOperation, ViewportCamera};

#[derive(Debug, Clone, PartialEq)]
pub enum ViewportError {
    InvalidDistance(String),
    InvalidFov(String),
    InvalidGimbal(String),
}

impl std::fmt::Display for ViewportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ViewportError::InvalidDistance(msg) => write!(f, "Invalid distance: {}", msg),
            ViewportError::InvalidFov(msg) => write!(f, "Invalid FOV: {}", msg),
            ViewportError::InvalidGimbal(msg) => write!(f, "Invalid gimbal: {}", msg),
        }
    }
}

impl std::error::Error for ViewportError {}

pub type Result<T> = std::result::Result<T, ViewportError>;
