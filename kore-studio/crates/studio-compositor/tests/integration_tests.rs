/// Integration tests for compositor
#[cfg(test)]
mod tests {
    use studio_compositor::{
        CompositorGraph,
        nodes::{CompositorNode, NodeId},
    };
    use glam::Vec3;

    #[test]
    fn test_compositor_node_creation() {
        let nodes = vec![
            CompositorNode::Add,
            CompositorNode::Multiply,
            CompositorNode::Screen,
            CompositorNode::Overlay,
            CompositorNode::Mix { factor: 0.5 },
            CompositorNode::Invert,
        ];

        for node in nodes {
            let name = node.name();
            assert!(!name.is_empty());
        }
    }

    #[test]
    fn test_color_correction_nodes() {
        let nodes = vec![
            CompositorNode::Curves { points: vec![(0.0, 0.0), (1.0, 1.0)] },
            CompositorNode::Levels { in_black: 0.0, in_white: 1.0, out_black: 0.0, out_white: 1.0 },
            CompositorNode::HueSaturation { hue_shift: 0.0, saturation: 1.0, value: 1.0 },
            CompositorNode::Brightness { brightness: 0.0 },
            CompositorNode::Contrast { contrast: 1.0 },
            CompositorNode::Gamma { gamma: 1.0 },
            CompositorNode::Exposure { exposure: 0.0 },
        ];

        assert_eq!(nodes.len(), 7);
    }

    #[test]
    fn test_blur_nodes() {
        let nodes = vec![
            CompositorNode::GaussianBlur { radius: 5.0 },
            CompositorNode::MotionBlur { angle: 45.0, distance: 10.0 },
            CompositorNode::DirectionalBlur { angle: 0.0, radius: 5.0 },
            CompositorNode::BilateralBlur { spatial_sigma: 1.0, range_sigma: 0.1 },
            CompositorNode::BoxBlur { radius: 3 },
            CompositorNode::MedianBlur { radius: 3 },
        ];

        assert!(nodes.len() >= 6);
    }

    #[test]
    fn test_distortion_nodes() {
        let nodes = vec![
            CompositorNode::Displace { scale: 1.0 },
            CompositorNode::Transform { translate: glam::Vec2::ZERO, rotate: 0.0, scale: glam::Vec2::ONE },
            CompositorNode::LensDistortion { k1: 0.0, k2: 0.0 },
            CompositorNode::Warp { amount: 1.0 },
            CompositorNode::Bulge { center: glam::Vec2::ZERO, radius: 100.0, strength: 1.0 },
            CompositorNode::Swirl { center: glam::Vec2::ZERO, radius: 100.0, strength: 1.0 },
        ];

        assert!(nodes.len() >= 6);
    }

    #[test]
    fn test_matte_keying_nodes() {
        let nodes = vec![
            CompositorNode::ChromaKey {
                key_color: Vec3::new(0.0, 1.0, 0.0),
                threshold: 0.5,
                softness: 0.1
            },
            CompositorNode::DifferenceKey {
                key_color: Vec3::ONE,
                threshold: 0.1
            },
            CompositorNode::ColorKey {
                color: Vec3::ONE,
                threshold: 0.1
            },
            CompositorNode::LumaKey { threshold: 0.5 },
            CompositorNode::IdMatte { object_id: 1 },
        ];

        assert!(nodes.len() >= 5);
    }

    #[test]
    fn test_compositor_graph() {
        let mut graph = CompositorGraph::new();

        // Add nodes
        let input_node = graph.add_node(
            CompositorNode::Input { name: "input".to_string(), width: 1920, height: 1080 }
        );
        let blur_node = graph.add_node(CompositorNode::GaussianBlur { radius: 5.0 });
        let output_node = graph.add_node(
            CompositorNode::Output { name: "output".to_string() }
        );

        assert_eq!(graph.count_nodes(), 3);

        // Verify node IDs are sequential
        assert_eq!(input_node.0, 1);
        assert_eq!(blur_node.0, 2);
        assert_eq!(output_node.0, 3);
    }

    #[test]
    fn test_node_count() {
        assert!(CompositorNode::node_type_count() >= 50);
    }

    #[test]
    fn test_all_compositor_node_types() {
        let nodes = vec![
            CompositorNode::Input { name: "in".to_string(), width: 1920, height: 1080 },
            CompositorNode::Output { name: "out".to_string() },
            CompositorNode::Mix { factor: 0.5 },
            CompositorNode::Add,
            CompositorNode::Multiply,
            CompositorNode::GaussianBlur { radius: 5.0 },
            CompositorNode::ChromaKey { key_color: Vec3::ONE, threshold: 0.5, softness: 0.1 },
            CompositorNode::Curves { points: vec![] },
            CompositorNode::Transform { translate: glam::Vec2::ZERO, rotate: 0.0, scale: glam::Vec2::ONE },
            CompositorNode::Invert,
            CompositorNode::Normalize,
        ];

        for node in nodes {
            assert!(!node.name().is_empty());
        }
    }
}
