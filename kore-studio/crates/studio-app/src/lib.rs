//! K-Studios desktop app.
//!
//! [`editor::Editor`] holds the state and every action and knows nothing about
//! egui, so it is tested without a window. The other modules draw it.

pub mod app;
mod caption_layer;
pub mod editor;
pub mod handles;
mod killer_panel;
pub mod light_panel;
pub mod log_file;
mod overview;
mod panels;
pub mod pictures;
mod rig_panel;
pub mod shot_edit;
mod shot_panel;
#[cfg(test)]
mod shot_tests;
mod theme;
mod timeline;
mod viewport;
mod world_panel;
