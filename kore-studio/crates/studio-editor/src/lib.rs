//! Complete video editing system for KORE Studio.
//!
//! Provides comprehensive timeline-based video editing capabilities including:
//! - Multi-track timeline with clip management
//! - Non-destructive trimming and editing operations
//! - Effect chains and keyframing
//! - Real-time playback engine
//! - Professional video export

mod timeline_editor;
mod trimming;
mod transitions;
mod effects_stack;
mod playback;
mod export_video;

pub use timeline_editor::{TimelineEditor, Track, TrackType, Clip, ClipOperation};
pub use trimming::{TrimHandle, TrimMode, Trimmer};
pub use transitions::{Transition, TransitionType, TransitionLibrary};
pub use effects_stack::{Effect, EffectStack, EffectParameter};
pub use playback::{PlaybackEngine, PlaybackControl, PlaybackState};
pub use export_video::{Exporter, ExportFormat, ExportSettings, RenderQueue};

/// Result type for editor operations
pub type Result<T> = std::result::Result<T, EditorError>;

/// Error types for editor operations
#[derive(Debug, Clone)]
pub enum EditorError {
    InvalidTrack,
    InvalidClip,
    InvalidTimeRange,
    EffectNotFound,
    TransitionNotFound,
    ExportFailed(String),
    PlaybackError(String),
    InvalidParameter,
}

impl std::fmt::Display for EditorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditorError::InvalidTrack => write!(f, "Invalid track"),
            EditorError::InvalidClip => write!(f, "Invalid clip"),
            EditorError::InvalidTimeRange => write!(f, "Invalid time range"),
            EditorError::EffectNotFound => write!(f, "Effect not found"),
            EditorError::TransitionNotFound => write!(f, "Transition not found"),
            EditorError::ExportFailed(msg) => write!(f, "Export failed: {}", msg),
            EditorError::PlaybackError(msg) => write!(f, "Playback error: {}", msg),
            EditorError::InvalidParameter => write!(f, "Invalid parameter value"),
        }
    }
}

impl std::error::Error for EditorError {}
