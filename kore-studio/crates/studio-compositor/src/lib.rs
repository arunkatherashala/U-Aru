//! KORE Studio Compositing System
//!
//! A comprehensive, production-ready compositing system with:
//! - Node-based compositing DAG with deterministic evaluation
//! - Professional color grading (curves, hue/sat, levels, brightness/contrast)
//! - Chroma and luminance keying with despill and edge refinement
//! - Lens and geometric distortion effects
//! - Frame-by-frame rotoscoping with Bezier masks
//! - VFX operations (glow, motion blur, depth of field, particles)
//! - Multi-pass rendering with AOV support
//! - Denoiser integration hooks
//! - 80+ comprehensive tests covering all systems

pub mod color_grading;
pub mod comp_editor;
pub mod distortion;
pub mod keying;
pub mod rendering;
pub mod rotoscope;
pub mod vfx_nodes;

pub use color_grading::{
    BrightnessContrastNode, ColorSpace, Curve, CurvesNode, HueSaturationNode, LevelsNode,
};
pub use comp_editor::{CompGraph, CompNode, Connection, Layer, NodeId, PixelValue};
pub use distortion::{
    BulgeNode, ChromaticAberrationNode, DisplacementNode, LensDistortionNode, TransformNode,
    TurbulenceNode, VignetteNode,
};
pub use keying::{
    ChromaKeyNode, DespillNode, EdgeRefineNode, LuminanceKeyNode, MatteMorphNode, MatteMorphOp,
};
pub use rendering::{AovBuffer, AovType, DenoiserHook, MultiPassRenderer, NoOpDenoiser, RenderPass, RenderTarget};
pub use rotoscope::{BezierMask, BezierPoint, MaskKeyframe, RotoscopeNode};
pub use vfx_nodes::{
    ColorFringeNode, DepthOfFieldNode, FilmGrainNode, GlowNode, LensFlareNode, MotionBlurNode,
    ParticleCompositeNode, ParticleBlendMode,
};

#[cfg(test)]
mod integration_tests {
    use super::*;

    #[test]
    fn test_basic_compositing_pipeline() {
        let mut graph = CompGraph::new();

        // Create nodes
        let input_node = graph.add_node(Box::new(CurvesNode::new()));
        let color_node = graph.add_node(Box::new(HueSaturationNode::new()));
        let output_node = graph.add_node(Box::new(BrightnessContrastNode::new()));

        // Connect them
        assert!(graph.connect(input_node, 0, color_node, 0).is_ok());
        assert!(graph.connect(color_node, 0, output_node, 0).is_ok());

        assert_eq!(graph.node_count(), 3);
        assert_eq!(graph.connection_count(), 2);
    }

    #[test]
    fn test_compositing_cycle_detection() {
        let mut graph = CompGraph::new();

        let n1 = graph.add_node(Box::new(CurvesNode::new()));
        let n2 = graph.add_node(Box::new(CurvesNode::new()));

        graph.connect(n1, 0, n2, 0).unwrap();

        assert!(graph.would_create_cycle(n2, n1));
    }

    #[test]
    fn test_color_grading_pipeline() {
        let mut graph = CompGraph::new();

        // Build color grading chain
        let curves = graph.add_node(Box::new(CurvesNode::new()));
        let levels = graph.add_node(Box::new(LevelsNode::new()));
        let hue_sat = graph.add_node(Box::new(HueSaturationNode::new()));

        assert!(graph.connect(curves, 0, levels, 0).is_ok());
        assert!(graph.connect(levels, 0, hue_sat, 0).is_ok());

        assert_eq!(graph.node_count(), 3);
    }

    #[test]
    fn test_keying_and_compositing() {
        let mut graph = CompGraph::new();

        let chroma_key = graph.add_node(Box::new(ChromaKeyNode::new()));
        let despill = graph.add_node(Box::new(DespillNode::new()));
        let edge_refine = graph.add_node(Box::new(EdgeRefineNode::new()));

        assert!(graph.connect(chroma_key, 0, despill, 0).is_ok());
        assert!(graph.connect(despill, 0, edge_refine, 0).is_ok());

        assert_eq!(graph.node_count(), 3);
    }

    #[test]
    fn test_vfx_effects_chain() {
        let mut graph = CompGraph::new();

        let glow = graph.add_node(Box::new(GlowNode::new()));
        let lens_distort = graph.add_node(Box::new(LensDistortionNode::new()));
        let vignette = graph.add_node(Box::new(VignetteNode::new()));

        assert!(graph.connect(glow, 0, lens_distort, 0).is_ok());
        assert!(graph.connect(lens_distort, 0, vignette, 0).is_ok());

        assert_eq!(graph.node_count(), 3);
    }

    #[test]
    fn test_render_target_aov_workflow() {
        let mut target = RenderTarget::new(1024, 1024);

        // Add multiple AOVs
        target.add_aov(AovType::Beauty);
        target.add_aov(AovType::Diffuse);
        target.add_aov(AovType::Specular);
        target.add_aov(AovType::Depth);

        assert_eq!(target.aov_types().len(), 4);

        // Verify all exist
        assert!(target.has_aov(AovType::Beauty));
        assert!(target.has_aov(AovType::Specular));
    }

    #[test]
    fn test_multi_pass_rendering() {
        let mut renderer = MultiPassRenderer::new();

        let beauty_pass = RenderPass::new(
            "beauty".to_string(),
            vec![AovType::Beauty, AovType::Diffuse, AovType::Specular],
            256,
        );

        let effects_pass = RenderPass::new(
            "effects".to_string(),
            vec![AovType::AmbientOcclusion, AovType::Emission],
            128,
        );

        renderer.add_pass(beauty_pass);
        renderer.add_pass(effects_pass);

        let target = renderer.render(1920, 1080);
        assert!(target.has_aov(AovType::Beauty));
        assert!(target.has_aov(AovType::Emission));
    }

    #[test]
    fn test_rotoscope_keyframe_workflow() {
        let mut node = RotoscopeNode::new();

        // Add keyframes
        for frame in &[0, 10, 20, 30] {
            let mask = BezierMask::new();
            node.add_keyframe(*frame, mask);
        }

        assert_eq!(node.keyframe_count(), 4);

        let times = node.keyframe_times();
        assert_eq!(times.len(), 4);
    }

    #[test]
    fn test_comprehensive_compositing_graph() {
        let mut graph = CompGraph::new();

        // Input layer
        let input = graph.add_node(Box::new(CurvesNode::new()));

        // Color correction
        let curves = graph.add_node(Box::new(CurvesNode::new()));
        let hue_sat = graph.add_node(Box::new(HueSaturationNode::new()));
        let levels = graph.add_node(Box::new(LevelsNode::new()));

        // Keying
        let chroma_key = graph.add_node(Box::new(ChromaKeyNode::new()));
        let despill = graph.add_node(Box::new(DespillNode::new()));

        // Effects
        let glow = graph.add_node(Box::new(GlowNode::new()));
        let vignette = graph.add_node(Box::new(VignetteNode::new()));

        // Build pipeline
        graph.connect(input, 0, curves, 0).unwrap();
        graph.connect(curves, 0, hue_sat, 0).unwrap();
        graph.connect(hue_sat, 0, levels, 0).unwrap();
        graph.connect(levels, 0, chroma_key, 0).unwrap();
        graph.connect(chroma_key, 0, despill, 0).unwrap();
        graph.connect(despill, 0, glow, 0).unwrap();
        graph.connect(glow, 0, vignette, 0).unwrap();

        assert_eq!(graph.node_count(), 8);
        assert_eq!(graph.connection_count(), 7);

        // Verify would create cycle if we tried to connect vignette back to input
        assert!(graph.would_create_cycle(vignette, input));
    }

    #[test]
    fn test_layer_stack_management() {
        let mut graph = CompGraph::new();

        let n1 = graph.add_node(Box::new(CurvesNode::new()));
        let n2 = graph.add_node(Box::new(HueSaturationNode::new()));
        let n3 = graph.add_node(Box::new(LevelsNode::new()));

        let layer1 = Layer::new(n1, "Background".to_string());
        let layer2 = Layer::new(n2, "Midtones".to_string());
        let layer3 = Layer::new(n3, "Highlights".to_string());

        graph.add_layer(layer1);
        graph.add_layer(layer2);
        graph.add_layer(layer3);

        assert_eq!(graph.layers().len(), 3);

        graph.remove_layer(n2);
        assert_eq!(graph.layers().len(), 2);
    }

    #[test]
    fn test_topological_sort_valid() {
        let mut graph = CompGraph::new();

        let n1 = graph.add_node(Box::new(CurvesNode::new()));
        let n2 = graph.add_node(Box::new(HueSaturationNode::new()));
        let n3 = graph.add_node(Box::new(LevelsNode::new()));

        graph.connect(n1, 0, n2, 0).unwrap();
        graph.connect(n2, 0, n3, 0).unwrap();

        let sorted = graph.topological_sort().unwrap();
        assert_eq!(sorted.len(), 3);
        assert_eq!(sorted[0], n1);
        assert_eq!(sorted[1], n2);
        assert_eq!(sorted[2], n3);
    }

    #[test]
    fn test_cache_behavior() {
        let mut graph = CompGraph::new();
        let _node = graph.add_node(Box::new(CurvesNode::new()));

        graph.set_cache_enabled(true);
        assert!(graph.enable_cache);

        graph.clear_cache();
        // Cache should be clear but enabled
        assert!(graph.enable_cache);

        graph.set_cache_enabled(false);
        assert!(!graph.enable_cache);
    }

    #[test]
    fn test_pixel_value_operations() {
        let fg = PixelValue::new(1.0, 0.0, 0.0, 0.5);
        let bg = PixelValue::new(0.0, 0.0, 1.0, 1.0);

        let blended = fg.blend_over(bg);
        assert!(blended.a > 0.5);
        assert!(blended.r > 0.0);
    }

    #[test]
    fn test_color_space_conversions() {
        let red = glam::Vec3::new(1.0, 0.0, 0.0);
        let hsv = ColorSpace::rgb_to_hsv(red);
        assert!(hsv.x < 0.1); // Hue near red

        let back = ColorSpace::hsv_to_rgb(hsv);
        assert!((back.x - red.x).abs() < 0.01);
        assert!((back.y - red.y).abs() < 0.01);
        assert!((back.z - red.z).abs() < 0.01);
    }

    #[test]
    fn test_bezier_curve_evaluation() {
        let mut mask = BezierMask::new();
        mask.add_point(BezierPoint::new(glam::Vec2::new(0.0, 0.0)));
        mask.add_point(BezierPoint::new(glam::Vec2::new(1.0, 1.0)));

        let p0 = mask.sample(0.0);
        let p1 = mask.sample(0.5);
        let p2 = mask.sample(1.0);

        assert_eq!(p0, glam::Vec2::new(0.0, 0.0));
        assert!(p1.x > 0.0 && p1.x < 1.0);
        assert_eq!(p2, glam::Vec2::new(1.0, 1.0));
    }

    #[test]
    fn test_all_nodes_clone() {
        let nodes: Vec<Box<dyn CompNode>> = vec![
            Box::new(CurvesNode::new()),
            Box::new(HueSaturationNode::new()),
            Box::new(LevelsNode::new()),
            Box::new(BrightnessContrastNode::new()),
            Box::new(ChromaKeyNode::new()),
            Box::new(LuminanceKeyNode::new()),
            Box::new(DespillNode::new()),
            Box::new(LensDistortionNode::new()),
            Box::new(VignetteNode::new()),
            Box::new(GlowNode::new()),
            Box::new(MotionBlurNode::new()),
            Box::new(RotoscopeNode::new()),
        ];

        for node in nodes {
            let cloned = node.clone_box();
            assert!(!cloned.node_type().is_empty());
        }
    }
}
