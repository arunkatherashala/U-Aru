//! Studio Virtual Production Module
//!
//! Comprehensive virtual production toolkit for KORE Studio, providing:
//! - LED volume and stage camera integration with frustum culling
//! - AI-powered production assistant for animations and lighting
//! - Rendering performance optimization with LOD and texture management
//! - Motion capture processing with IK solving and retargeting
//! - Real-time viewport previews with progressive rendering and stereo support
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

// Re-export commonly used types from stagecam
pub use stagecam::{
    VirtualCamera, CameraTracker, LensProfile, Frustum, Plane,
    frustum_culling, viewport_sync, ViewportSync,
};

// Re-export commonly used types from ai_assistant
pub use ai_assistant::{
    AIAssistant, AnimationSuggestion, LightingSetup, LayoutRecommendation,
    Light, LightType, ObjectPlacement, RenderTimeEstimate,
    suggest_animations,
};

// Re-export commonly used types from performance_opt
pub use performance_opt::{
    LODManager, LODModel, LODLevel, TextureOptimizer, TextureFormat,
    CompressionType, ShaderComplexity, PerformanceMetrics,
    optimize, predict_render_time, OptimizationResult,
};

// Re-export commonly used types from motion_capture
pub use motion_capture::{
    MocapStream, MocapFrame, MocapCleaner, IKSolver, Retargeter,
    process,
};

// Re-export commonly used types from realtime_preview
pub use realtime_preview::{
    InteractivePreview, ViewportShader, ProgressiveRenderer,
    StereoMode, render, RenderResult,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stagecam_module_loads() {
        let camera = VirtualCamera::new([0.0, 0.0, 10.0], [0.0, 0.0, 0.0], 60.0, 1.78);
        assert_eq!(camera.position, [0.0, 0.0, 10.0]);
    }

    #[test]
    fn test_ai_assistant_module_loads() {
        let mut assistant = AIAssistant::new("ai".to_string(), "test".to_string());
        let suggestions = assistant.suggest_animations("test", 1);
        assert_eq!(suggestions.len(), 1);
    }

    #[test]
    fn test_performance_opt_module_loads() {
        let lod_manager = LODManager::new(16.67);
        assert_eq!(lod_manager.target_frame_time_ms, 16.67);
    }

    #[test]
    fn test_motion_capture_module_loads() {
        let frame = MocapFrame::new(0, 0.0, 10);
        assert_eq!(frame.frame_id, 0);
    }

    #[test]
    fn test_realtime_preview_module_loads() {
        let preview = InteractivePreview::new("test".to_string(), 1920, 1080);
        assert_eq!(preview.viewport_width, 1920);
    }

    #[test]
    fn test_all_modules_integration() {
        // Create camera
        let mut camera_tracker = CameraTracker::new(
            "cam_1".to_string(),
            VirtualCamera::new([0.0, 0.0, 10.0], [0.0, 0.0, 0.0], 60.0, 1.78),
            LensProfile::new("50mm".to_string(), 50.0, 36.0, 24.0),
        );
        camera_tracker.update_position([1.0, 0.0, 10.0]);

        // Create AI assistant
        let mut ai = AIAssistant::new("ai_1".to_string(), "GPT-4".to_string());
        let _suggestions = ai.suggest_animations("humanoid", 3);

        // Create LOD manager
        let mut lod_manager = LODManager::new(16.67);
        let model = LODModel::new("model_1".to_string(), "Mesh".to_string(), 10000, 5000);
        lod_manager.add_model(model);

        // Create mocap stream
        let mut stream = MocapStream::new(
            "stream_1".to_string(),
            60.0,
            vec!["hip".to_string()],
        );
        stream.start_recording();

        // Create preview
        let mut preview = InteractivePreview::new("preview_1".to_string(), 1920, 1080);
        let shader = ViewportShader::new("bloom".to_string(), "Bloom".to_string());
        preview.add_shader(shader);

        assert!(camera_tracker.position_history.len() > 0);
        assert_eq!(lod_manager.models.len(), 1);
        assert_eq!(preview.shader_count(), 1);
    }
}
