//! KORE Studio accessibility (A11y) system.
//!
//! Comprehensive accessibility support for KORE Studio:
//! * [`wcag`] provides WCAG 2.1 compliance checking and guidance
//! * [`screen_reader`] provides screen reader compatibility and announcements
//! * [`keyboard_nav`] provides keyboard navigation and focus management

pub mod keyboard_nav;
pub mod screen_reader;
pub mod wcag;

pub use keyboard_nav::{FocusDirection, FocusManager, KeyboardHandler, NavigationMode};
pub use screen_reader::{Announcement, AnnouncementLevel, ScreenReaderManager};
pub use wcag::{ColorContrastResult, WcagChecker, WcagLevel};

/// Errors from accessibility operations.
#[derive(Debug, Clone, PartialEq)]
pub enum A11yError {
    InvalidColor(String),
    InvalidFontSize(f32),
    InvalidContrast(f32),
    FocusNotFound,
    NoFocusableElements,
    InvalidFocusTarget,
    EmptyAnnouncementQueue,
}

impl std::fmt::Display for A11yError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            A11yError::InvalidColor(c) => write!(f, "invalid color: {}", c),
            A11yError::InvalidFontSize(s) => write!(f, "invalid font size: {}", s),
            A11yError::InvalidContrast(c) => write!(f, "invalid contrast ratio: {}", c),
            A11yError::FocusNotFound => write!(f, "focus element not found"),
            A11yError::NoFocusableElements => write!(f, "no focusable elements available"),
            A11yError::InvalidFocusTarget => write!(f, "invalid focus target"),
            A11yError::EmptyAnnouncementQueue => write!(f, "announcement queue is empty"),
        }
    }
}

impl std::error::Error for A11yError {}

pub type Result<T> = std::result::Result<T, A11yError>;
