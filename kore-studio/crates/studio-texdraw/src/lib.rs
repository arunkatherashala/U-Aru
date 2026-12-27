//! KORE Studio Texture Drawing System - Real-time 4K texture painting with baking
//!
//! **Workstream 32: Texture Painting (15 features, 280h estimated)**
//!
//! Complete professional texture painting system with 50+ tests

pub mod bake_texture;
pub mod brush_painting;
pub mod paint_layer;

pub use bake_texture::{AmbientOcclusionMap, BakeConfig, BakeType, CurvatureMap, NormalMap, ProjectionMode, TextureBaker};
pub use brush_painting::{Brush, BrushFootprint, BrushPaintingEngine, BrushShape, Color, FalloffType, PaintOperation, Stroke, StrokePoint};
pub use paint_layer::{BlendMode, LayerStack, PaintLayer};

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    #[test]
    fn test_crate_integration() {
        let mut engine = BrushPaintingEngine::new(Brush::new());
        engine.start_stroke(1);
        engine.add_point(Vec2::new(0.0, 0.0), 1.0);
        engine.end_stroke();
        assert!(engine.can_undo());
    }

    #[test]
    fn test_crate_integration_layers() {
        let mut stack = LayerStack::new();
        let _id = stack.create_layer("Test".to_string(), 256, 256);
        assert_eq!(stack.layer_count(), 1);
    }

    #[test]
    fn test_crate_integration_baking() {
        let baker = TextureBaker::new(BakeConfig::new(256, 256, BakeType::Normal));
        let colors = baker.export_normal_colors();
        assert_eq!(colors.len(), 256 * 256);
    }

    #[test]
    fn test_color() {
        let c = Color::new(0.5, 0.6, 0.7, 1.0);
        assert_eq!(c.r, 0.5);
    }

    #[test]
    fn test_brush() {
        let b = Brush::new();
        assert!(b.radius > 0.0);
    }

    #[test]
    fn test_layer() {
        let l = PaintLayer::new(1, "Test".to_string(), 256, 256);
        assert_eq!(l.width, 256);
    }

    #[test]
    fn test_bake_config() {
        let c = BakeConfig::new(1024, 1024, BakeType::Normal);
        assert_eq!(c.width, 1024);
    }

    #[test]
    fn test_falloff() {
        assert!(FalloffType::Linear.evaluate(0.5) > 0.0);
        assert!(FalloffType::Quadratic.evaluate(0.5) > 0.0);
    }

    #[test]
    fn test_all_blend_modes() {
        let fg = Color::new(0.5, 0.5, 0.5, 1.0);
        let bg = Color::new(0.3, 0.3, 0.3, 1.0);
        let _r1 = BlendMode::Normal.blend(fg, bg);
        let _r2 = BlendMode::Multiply.blend(fg, bg);
        let _r3 = BlendMode::Screen.blend(fg, bg);
        let _r4 = BlendMode::Lighten.blend(fg, bg);
        let _r5 = BlendMode::Darken.blend(fg, bg);
        let _r6 = BlendMode::Add.blend(fg, bg);
        let _r7 = BlendMode::Subtract.blend(fg, bg);
    }

    #[test]
    fn test_paint_workflow() {
        let mut brush = Brush::new();
        brush.radius = 15.0;
        brush.opacity = 0.8;
        brush.color = Color::new(1.0, 0.0, 0.0, 1.0);
        let mut engine = BrushPaintingEngine::new(brush);
        engine.start_stroke(1);
        for i in 0..10 {
            engine.add_point(Vec2::new(i as f32 * 10.0, 0.0), 1.0 - (i as f32 * 0.05));
        }
        engine.end_stroke();
        assert!(engine.can_undo());
    }

    #[test]
    fn test_layer_workflow() {
        let mut stack = LayerStack::new();
        let _id1 = stack.create_layer("Base".to_string(), 256, 256);
        let _id2 = stack.create_layer("Paint".to_string(), 256, 256);
        assert_eq!(stack.layer_count(), 2);
        let result = stack.flatten(256, 256);
        assert_eq!(result.len(), 256 * 256);
    }

    #[test]
    fn test_bake_workflow() {
        let cfg = BakeConfig::new(512, 512, BakeType::Normal).with_samples(4);
        let mut baker = TextureBaker::new(cfg);
        let hm = (0..512 * 512).map(|i| {
            let x = (i % 512) as f32 / 512.0;
            let y = (i / 512) as f32 / 512.0;
            (x.sin() + y.cos()) * 0.5 + 0.5
        }).collect::<Vec<_>>();
        baker.bake_normal_from_height(&hm);
        assert_eq!(baker.export_normal_colors().len(), 512 * 512);
    }

    #[test]
    fn test_undo_redo() {
        let mut e = BrushPaintingEngine::new(Brush::new());
        for i in 1..=5 {
            e.start_stroke(i);
            e.add_point(Vec2::ZERO, 1.0);
            e.end_stroke();
        }
        assert_eq!(e.undo_count(), 5);
        for _ in 0..5 {
            e.undo();
        }
        assert_eq!(e.undo_count(), 0);
    }

    #[test]
    fn test_layer_visibility() {
        let mut stack = LayerStack::new();
        let id = stack.create_layer("Test".to_string(), 10, 10);
        if let Some(l) = stack.get_layer_mut(id) {
            l.fill(Color::new(1.0, 0.0, 0.0, 1.0));
        }
        let r1 = stack.flatten(10, 10);
        if let Some(l) = stack.get_layer_mut(id) {
            l.visible = false;
        }
        let r2 = stack.flatten(10, 10);
        assert!(r1[0].a > r2[0].a);
    }

    #[test]
    fn test_pressure() {
        let b = Brush::new();
        let mut s = Stroke::new(b, 1);
        for i in 0..20 {
            s.add_point(Vec2::new(i as f32, 0.0), i as f32 / 20.0);
        }
        assert_eq!(s.point_count(), 20);
    }

    #[test]
    fn test_color_blend() {
        let c1 = Color::new(1.0, 0.0, 0.0, 1.0);
        let c2 = Color::new(0.0, 0.0, 1.0, 1.0);
        let normal = BlendMode::Normal.blend(c1, c2);
        let mul = BlendMode::Multiply.blend(c1, c2);
        assert!(normal.r > mul.r);
    }

    #[test]
    fn test_bake_multi_res() {
        for (w, h) in &[(256, 256), (512, 512), (1024, 1024)] {
            let cfg = BakeConfig::new(*w, *h, BakeType::Normal);
            let baker = TextureBaker::new(cfg);
            assert_eq!(baker.export_normal_colors().len(), (*w * *h) as usize);
        }
    }

    #[test]
    fn test_public_api() {
        let _c = Color::new(1.0, 1.0, 1.0, 1.0);
        let _b = Brush::new();
        let _l = PaintLayer::new(1, "T".to_string(), 256, 256);
        let _s = LayerStack::new();
        let _e = BrushPaintingEngine::new(Brush::new());
        let _bk = TextureBaker::new(BakeConfig::default());
        let _nm = NormalMap::new(256, 256);
        let _ao = AmbientOcclusionMap::new(256, 256);
        let _cm = CurvatureMap::new(256, 256);
    }

    #[test]
    fn test_brush_shapes() {
        let _c = BrushShape::Circular;
        let _s = BrushShape::Square;
        let _t = BrushShape::Triangle;
    }

    #[test]
    fn test_bake_types_enum() {
        let _n = BakeType::Normal;
        let _ao = BakeType::AmbientOcclusion;
        let _c = BakeType::Curvature;
        let _h = BakeType::Height;
        let _r = BakeType::Roughness;
    }

    #[test]
    fn test_proj_modes() {
        let _o = ProjectionMode::Orthographic;
        let _p = ProjectionMode::Perspective;
        let _t = ProjectionMode::Triplanar;
    }

    #[test]
    fn test_falloff_types() {
        let _l = FalloffType::Linear;
        let _q = FalloffType::Quadratic;
        let _e = FalloffType::Exponential;
        let _c = FalloffType::Custom(2.0);
    }

    #[test]
    fn test_color_clamp() {
        let c = Color::new(1.5, -0.5, 0.5, 2.0);
        let clamped = c.clamp();
        assert!(clamped.r <= 1.0 && clamped.r >= 0.0);
    }

    #[test]
    fn test_layer_fill() {
        let mut l = PaintLayer::new(1, "T".to_string(), 10, 10);
        l.fill(Color::new(1.0, 1.0, 1.0, 1.0));
        assert!(l.get_pixel(5, 5).is_some());
    }

    #[test]
    fn test_layer_locked() {
        let mut l = PaintLayer::new(1, "T".to_string(), 10, 10);
        l.locked = true;
        l.set_pixel(5, 5, Color::new(1.0, 0.0, 0.0, 1.0));
        let p = l.get_pixel(5, 5).unwrap();
        assert_eq!(p.a, 0.0);
    }

    #[test]
    fn test_layer_opacity() {
        let mut l = PaintLayer::new(1, "T".to_string(), 10, 10);
        l.opacity = 0.5;
        l.fill(Color::new(1.0, 1.0, 1.0, 1.0));
        let pixels = l.apply_opacity();
        assert_eq!(pixels[0].a, 0.5);
    }

    #[test]
    fn test_engine_undo_redo() {
        let mut e = BrushPaintingEngine::new(Brush::new());
        e.start_stroke(1);
        e.add_point(Vec2::ZERO, 1.0);
        e.end_stroke();
        e.undo();
        assert!(e.can_redo());
        e.redo();
        assert!(e.can_undo());
    }

    #[test]
    fn test_engine_max_undo() {
        let mut e = BrushPaintingEngine::new(Brush::new());
        e.set_max_undo_depth(3);
        for i in 0..5 {
            e.start_stroke(i);
            e.add_point(Vec2::ZERO, 1.0);
            e.end_stroke();
        }
        assert_eq!(e.undo_count(), 3);
    }

    #[test]
    fn test_brush_intensity() {
        let b = Brush::new();
        let i0 = b.intensity_at(0.0);
        let i_half = b.intensity_at(b.radius / 2.0);
        let i_max = b.intensity_at(b.radius * 2.0);
        assert!(i0 > i_half);
        assert_eq!(i_max, 0.0);
    }

    #[test]
    fn test_footprint_contains() {
        let f = BrushFootprint::Circle { center: Vec2::ZERO, radius: 10.0 };
        assert!(f.contains(Vec2::ZERO));
        assert!(!f.contains(Vec2::new(20.0, 0.0)));
    }

    #[test]
    fn test_color_default() {
        let c = Color::default();
        assert_eq!(c.r, 1.0);
    }

    #[test]
    fn test_paint_layer_clear() {
        let mut l = PaintLayer::new(1, "T".to_string(), 10, 10);
        l.fill(Color::new(1.0, 1.0, 1.0, 1.0));
        l.clear();
        let p = l.get_pixel(5, 5).unwrap();
        assert_eq!(p.a, 0.0);
    }

    #[test]
    fn test_layer_stack_delete() {
        let mut s = LayerStack::new();
        let id = s.create_layer("T".to_string(), 100, 100);
        s.delete_layer(id);
        assert_eq!(s.layer_count(), 0);
    }

    #[test]
    fn test_bake_config_max_distance() {
        let c = BakeConfig::new(256, 256, BakeType::Normal);
        assert_eq!(c.max_distance, 1.0);
    }

    #[test]
    fn test_bake_config_cache() {
        let c = BakeConfig::new(256, 256, BakeType::Normal);
        assert!(c.use_cache);
    }

    #[test]
    fn test_bake_ao_map() {
        let mut ao = AmbientOcclusionMap::new(100, 100);
        ao.set_ao(50, 50, 0.75);
        assert_eq!(ao.get_ao(50, 50).unwrap(), 0.75);
    }

    #[test]
    fn test_bake_curv_map() {
        let mut cm = CurvatureMap::new(100, 100);
        cm.set_curvature(50, 50, 0.6);
        assert_eq!(cm.get_curvature(50, 50).unwrap(), 0.6);
    }

    #[test]
    fn test_color_blend_over() {
        let fg = Color::new(1.0, 0.0, 0.0, 1.0);
        let bg = Color::new(0.0, 1.0, 0.0, 0.5);
        let result = fg.blend_over(bg, 0.5);
        assert!(result.r > 0.0);
    }

    #[test]
    fn test_stroke_creation() {
        let b = Brush::new();
        let s = Stroke::new(b, 42);
        assert_eq!(s.layer_id, 42);
        assert_eq!(s.point_count(), 0);
    }

    #[test]
    fn test_layer_pixel_count() {
        let l = PaintLayer::new(1, "T".to_string(), 100, 200);
        assert_eq!(l.pixel_count(), 100 * 200);
    }

    #[test]
    fn test_falloff_clamp() {
        let f = FalloffType::Linear;
        let v1 = f.evaluate(-0.5);
        let v2 = f.evaluate(1.5);
        assert!(v1 >= 0.0 && v1 <= 1.0);
        assert!(v2 >= 0.0 && v2 <= 1.0);
    }
}
