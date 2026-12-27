//! KORE Studio desktop app.
//!
//! [`editor::Editor`] holds the state and every action and knows nothing about
//! egui, so it is tested without a window. The other modules draw it.

pub mod app;
pub mod editor;
pub mod handles;
pub mod light_panel;
pub mod log_file;
mod panels;
mod theme;
mod timeline;
mod viewport;
