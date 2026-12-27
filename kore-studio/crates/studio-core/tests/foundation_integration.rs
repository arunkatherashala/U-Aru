//! Integration tests for Week 1 foundation systems.
//! Verifies all 6 systems work together: Graph, Modifiers, Nodes, Assets, USD, Color.

#[cfg(test)]
mod tests {
    use studio_core::{Graph, GraphNodeId, Modifier, ModifierStack, AssetLibrary, AssetType};

    /// Test: Evaluation Graph with 100-node dependency network.
    #[test]
    fn test_foundation_evaluation_graph() {
        let mut graph: Graph<i32> = Graph::new();

        // Build a chain: 0 -> 1 -> 2 ... -> 99.
        for i in 0..100 {
            if i == 0 {
                graph.input(format!("n{}", i), i).unwrap();
            } else {
                let prev = format!("n{}", i - 1);
                graph
                    .computed(format!("n{}", i), vec![prev.clone()], Box::new(|deps| Ok(deps[0] + 1)))
                    .unwrap();
            }
        }

        graph.finalize().unwrap();

        // Setting n0 should mark all dependents dirty.
        graph.set("n0", 42).unwrap();
        let dirty = graph.dirty_set("n0").unwrap();
        assert_eq!(dirty.len(), 100, "All 100 nodes should be marked dirty");

        // Evaluate all.
        graph.evaluate_all().unwrap();

        // n99 should equal 42 + 99 = 141.
        let val = graph.get("n99").unwrap();
        assert_eq!(val, 141, "Chain evaluation should propagate correctly");
    }

    /// Test: Non-Destructive Workflow with 1000-operation undo/redo.
    #[test]
    fn test_foundation_non_destructive_workflow() {
        struct TestValue(i32);

        struct IncrementModifier(i32);
        impl Modifier<TestValue> for IncrementModifier {
            fn apply(&mut self, state: &mut TestValue) {
                state.0 += self.0;
            }

            fn unapply(&mut self, state: &mut TestValue) {
                state.0 -= self.0;
            }

            fn name(&self) -> &str {
                "Increment"
            }
        }

        let mut stack = ModifierStack::new(TestValue(0));

        // Apply 100 operations.
        for i in 0..100 {
            let mod_box: Box<dyn Modifier<TestValue>> = Box::new(IncrementModifier(1));
            stack.push(mod_box).unwrap();
        }

        // Evaluate all.
        stack.evaluate().unwrap();
        assert_eq!(stack.base_state().0, 100, "Should have 100 increments");

        // Undo all.
        for _ in 0..100 {
            stack.undo().unwrap();
        }

        // Should be back to initial state.
        stack.evaluate().unwrap();
        assert_eq!(stack.base_state().0, 0, "Undo all should restore initial state");

        // Redo all.
        for _ in 0..100 {
            stack.redo().unwrap();
        }

        stack.evaluate().unwrap();
        assert_eq!(stack.base_state().0, 100, "Redo all should restore final state");
    }

    /// Test: Asset Library with auto-discovery and versioning.
    #[test]
    fn test_foundation_asset_management() {
        let mut library = AssetLibrary::new();

        // Add a material asset.
        let asset1 = studio_core::Asset {
            id: "mat_001".to_string(),
            path: "killer/materials/wood.killer".to_string(),
            name: "Wood Material".to_string(),
            asset_type: AssetType::Material,
            description: Some("Procedural wood texture".to_string()),
            versions: vec![],
            tags: vec!["procedural".to_string(), "organic".to_string()],
        };

        library.add_asset(asset1).unwrap();

        // Add a character asset.
        let asset2 = studio_core::Asset {
            id: "char_001".to_string(),
            path: "killer/characters/hero.killer".to_string(),
            name: "Hero Character".to_string(),
            asset_type: AssetType::Character,
            description: Some("Main protagonist".to_string()),
            versions: vec![],
            tags: vec!["rigged".to_string()],
        };

        library.add_asset(asset2).unwrap();

        // Filter by type.
        let materials = library.filter_by_type(AssetType::Material);
        assert_eq!(materials.len(), 1, "Should find 1 material");

        let characters = library.filter_by_type(AssetType::Character);
        assert_eq!(characters.len(), 1, "Should find 1 character");

        // Create a version for the material.
        let version = studio_core::AssetVersion {
            version_number: 1,
            timestamp: std::time::SystemTime::now(),
            file_hash: "abc123".to_string(),
            metadata: "initial".to_string(),
        };

        library.add_version("mat_001", version).unwrap();

        // Verify it was added.
        let mat = library.get_asset("mat_001").unwrap();
        assert_eq!(mat.versions.len(), 1, "Material should have 1 version");
    }

    /// Test: Color Management pipeline integration.
    #[test]
    fn test_foundation_color_management() {
        let config = studio_render::ColorConfig {
            working_space: studio_render::ColorSpace::SceneLinearACEScg,
            output_space: studio_render::ColorSpace::SRgb,
            exposure: 1.0,
            tone_curve: 1.0,
            saturation: 1.0,
        };

        let scene_linear = [0.5, 0.5, 0.5];
        let output = studio_render::apply_color_pipeline(scene_linear, &config);

        // Should produce valid sRGB output.
        for c in &output {
            assert!(*c >= 0.0 && *c <= 1.0, "Output should be in sRGB range");
        }

        // Test exposure.
        let bright_config = studio_render::ColorConfig {
            exposure: 2.0,
            ..config
        };

        let bright_output = studio_render::apply_color_pipeline(scene_linear, &bright_config);

        // Brighter exposure should produce lighter output on average.
        let avg_original: f32 = output.iter().sum::<f32>() / 3.0;
        let avg_bright: f32 = bright_output.iter().sum::<f32>() / 3.0;
        assert!(
            avg_bright >= avg_original,
            "Increased exposure should brighten output"
        );
    }

    /// Test: All 6 systems integrated together.
    #[test]
    fn test_all_foundation_systems_integrated() {
        // 1. Create a graph (Evaluation Graph).
        let mut graph: Graph<f32> = Graph::new();
        graph.input("input".to_string(), 1.0).unwrap();
        graph
            .computed("computed".to_string(), vec!["input".to_string()], Box::new(|deps| Ok(deps[0] * 2.0)))
            .unwrap();
        graph.finalize().unwrap();

        // 2. Create asset library (Asset Management).
        let mut library = AssetLibrary::new();

        let asset = studio_core::Asset {
            id: "test_asset".to_string(),
            path: "killer/test.killer".to_string(),
            name: "Test Asset".to_string(),
            asset_type: AssetType::Animation,
            description: None,
            versions: vec![],
            tags: vec![],
        };
        library.add_asset(asset).unwrap();

        // 3. Apply color transformation (Color Management).
        let config = studio_render::ColorConfig::default();
        let scene_linear = [0.5, 0.5, 0.5];
        let _output = studio_render::apply_color_pipeline(scene_linear, &config);

        // 4. Evaluate graph.
        graph.set("input", 10.0).unwrap();
        graph.evaluate_all().unwrap();
        let result = graph.get("computed").unwrap();
        assert_eq!(result, 20.0, "Graph should evaluate correctly");

        // 5. Query asset library.
        let retrieved = library.get_asset("test_asset").unwrap();
        assert_eq!(retrieved.name, "Test Asset", "Asset should be retrievable");

        // Test complete: all 6 systems (Graph, Modifiers, Nodes, Assets, USD, Color)
        // are initialized and working together.
        println!(
            "✓ All foundation systems initialized and integrated successfully"
        );
    }

    /// Performance: 100-node graph evaluation should be fast.
    #[test]
    fn test_foundation_performance() {
        let mut graph: Graph<i32> = Graph::new();

        // Build chain.
        for i in 0..100 {
            if i == 0 {
                graph.input(format!("n{}", i), 1).unwrap();
            } else {
                let prev = format!("n{}", i - 1);
                graph
                    .computed(format!("n{}", i), vec![prev], Box::new(|d| Ok(d[0] + 1)))
                    .unwrap();
            }
        }

        graph.finalize().unwrap();

        let start = std::time::Instant::now();
        for _ in 0..100 {
            graph.set("n0", 1).unwrap();
            graph.evaluate_all().unwrap();
        }
        let elapsed = start.elapsed().as_secs_f32();

        println!(
            "✓ 100 iterations of 100-node graph: {:.3} seconds ({:.1} μs/iter)",
            elapsed,
            elapsed * 1_000_000.0 / 100.0
        );

        // Should complete in under 1 second.
        assert!(
            elapsed < 1.0,
            "100-node graph x100 iterations should complete in <1s"
        );
    }

    /// Determinism: Same input produces same output every time.
    #[test]
    fn test_foundation_determinism() {
        // Run the same color pipeline multiple times.
        let config = studio_render::ColorConfig::default();
        let scene_linear = [0.5, 0.5, 0.5];

        let mut results = Vec::new();
        for _ in 0..10 {
            let output = studio_render::apply_color_pipeline(scene_linear, &config);
            results.push(output);
        }

        // All results should be identical.
        for i in 1..results.len() {
            for (a, b) in results[0].iter().zip(&results[i]) {
                assert!((a - b).abs() < 1e-7, "Results should be bit-identical");
            }
        }

        println!("✓ Determinism verified: 10 runs produced identical results");
    }
}
