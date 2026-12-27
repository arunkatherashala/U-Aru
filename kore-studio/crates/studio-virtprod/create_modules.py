import os

# Create lib.rs
lib_rs = '''//! Virtual Production & AI-powered Studio Helpers
//!
//! Provides real-time virtual production capabilities, AI-powered suggestions,
//! performance optimization, mocap processing, and interactive preview systems.
//!
//! **Features:**
//! - LED volume/stage camera integration with frustum culling
//! - AI-powered assistant for animations, lighting, and layouts
//! - Real-time rendering optimization with LOD management
//! - Live mocap streaming, cleanup, IK solving, and retargeting
//! - Multi-mode viewport shading and VR preview

pub mod stagecam;
pub mod ai_assistant;
pub mod performance_opt;
pub mod motion_capture;
pub mod realtime_preview;

pub use stagecam::{
    VirtualCamera, CameraTracker, LensProfile, ViewportSyncConfig,
    frustum_culling, viewport_sync,
};

pub use ai_assistant::{
    AIAssistant, AnimationSuggestion, LightingSetup, LayoutRecommendation,
    suggest_keyframe_interpolation, suggest_lighting, recommend_layout,
    estimate_render_time,
};

pub use performance_opt::{
    LODManager, TextureOptimizer, ShaderComplexity, PerformanceMetrics,
    optimize_lod, optimize_textures, reduce_shader_complexity, report_memory,
};

pub use motion_capture::{
    MocapStream, MocapFrame, MocapCleaner, IKSolver, Retargeter,
    process_mocap_stream, cleanup_mocap_data, solve_ik, retarget_animation,
};

pub use realtime_preview::{
    ViewportShader, InteractivePreview, StereoMode, ProgressiveRenderer,
    create_preview, render_progressive, render_stereo,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_exports() {
        // Verify all modules are accessible
        let _cam = stagecam::VirtualCamera::default();
        let _assist = ai_assistant::AIAssistant::default();
        let _lod = performance_opt::LODManager::default();
        let _mocap = motion_capture::MocapCleaner::default();
        let _preview = realtime_preview::InteractivePreview::default();
    }
}
'''

with open('src/lib.rs', 'w') as f:
    f.write(lib_rs)

print("Created lib.rs")
