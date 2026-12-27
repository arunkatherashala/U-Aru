//! Paint layer system with blending modes and opacity control.

use crate::brush_painting::Color;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendMode {
    Normal, Multiply, Screen, Overlay, SoftLight, HardLight, ColorDodge,
    ColorBurn, Lighten, Darken, Difference, Exclusion, Add, Subtract,
}

impl BlendMode {
    pub fn blend(&self, fg: Color, bg: Color) -> Color {
        match self {
            BlendMode::Normal => self.blend_normal(fg, bg),
            BlendMode::Multiply => Color { r: fg.r * bg.r, g: fg.g * bg.g, b: fg.b * bg.b, a: fg.a + bg.a * (1.0 - fg.a) },
            BlendMode::Screen => Color { r: 1.0 - (1.0 - fg.r) * (1.0 - bg.r), g: 1.0 - (1.0 - fg.g) * (1.0 - bg.g), b: 1.0 - (1.0 - fg.b) * (1.0 - bg.b), a: fg.a + bg.a * (1.0 - fg.a) },
            BlendMode::Lighten => Color { r: fg.r.max(bg.r), g: fg.g.max(bg.g), b: fg.b.max(bg.b), a: fg.a.max(bg.a) },
            BlendMode::Darken => Color { r: fg.r.min(bg.r), g: fg.g.min(bg.g), b: fg.b.min(bg.b), a: fg.a.min(bg.a) },
            BlendMode::Add => Color { r: (fg.r + bg.r).min(1.0), g: (fg.g + bg.g).min(1.0), b: (fg.b + bg.b).min(1.0), a: (fg.a + bg.a).min(1.0) },
            BlendMode::Subtract => Color { r: (fg.r - bg.r).max(0.0), g: (fg.g - bg.g).max(0.0), b: (fg.b - bg.b).max(0.0), a: (fg.a - bg.a).max(0.0) },
            BlendMode::Difference => Color { r: (fg.r - bg.r).abs(), g: (fg.g - bg.g).abs(), b: (fg.b - bg.b).abs(), a: fg.a + bg.a * (1.0 - fg.a) },
            _ => self.blend_normal(fg, bg),
        }
    }

    fn blend_normal(&self, fg: Color, bg: Color) -> Color {
        let alpha = fg.a;
        let inv_alpha = 1.0 - alpha;
        Color {
            r: fg.r * alpha + bg.r * inv_alpha,
            g: fg.g * alpha + bg.g * inv_alpha,
            b: fg.b * alpha + bg.b * inv_alpha,
            a: alpha + bg.a * inv_alpha,
        }
    }
}

impl Default for BlendMode { fn default() -> Self { BlendMode::Normal } }

#[derive(Debug, Clone)]
pub struct PaintLayer {
    pub id: u32, pub name: String, pub visible: bool, pub opacity: f32,
    pub blend_mode: BlendMode, pub data: Vec<Color>, pub width: u32, pub height: u32, pub locked: bool,
}

impl PaintLayer {
    pub fn new(id: u32, name: String, width: u32, height: u32) -> Self {
        let size = (width * height) as usize;
        Self {
            id, name, visible: true, opacity: 1.0, blend_mode: BlendMode::Normal,
            data: vec![Color::new(0.0, 0.0, 0.0, 0.0); size], width, height, locked: false,
        }
    }
    pub fn get_pixel(&self, x: u32, y: u32) -> Option<Color> {
        if x >= self.width || y >= self.height { return None; }
        self.data.get((y * self.width + x) as usize).copied()
    }
    pub fn set_pixel(&mut self, x: u32, y: u32, color: Color) {
        if self.locked || x >= self.width || y >= self.height { return; }
        let idx = (y * self.width + x) as usize;
        if idx < self.data.len() { self.data[idx] = color; }
    }
    pub fn fill(&mut self, color: Color) {
        if self.locked { return; }
        self.data.fill(color);
    }
    pub fn clear(&mut self) {
        if self.locked { return; }
        self.fill(Color::new(0.0, 0.0, 0.0, 0.0));
    }
    pub fn apply_opacity(&self) -> Vec<Color> {
        self.data.iter().map(|c| Color { r: c.r, g: c.g, b: c.b, a: c.a * self.opacity }).collect()
    }
    pub fn pixel_count(&self) -> u32 { self.width * self.height }
}

pub struct LayerStack {
    layers: Vec<u32>,
    layer_data: HashMap<u32, PaintLayer>,
    next_layer_id: u32,
}

impl LayerStack {
    pub fn new() -> Self {
        Self { layers: Vec::new(), layer_data: HashMap::new(), next_layer_id: 1 }
    }

    pub fn create_layer(&mut self, name: String, width: u32, height: u32) -> u32 {
        let id = self.next_layer_id;
        self.next_layer_id += 1;
        let layer = PaintLayer::new(id, name, width, height);
        self.layer_data.insert(id, layer);
        self.layers.push(id);
        id
    }

    pub fn delete_layer(&mut self, id: u32) -> bool {
        if let Some(pos) = self.layers.iter().position(|&lid| lid == id) {
            self.layers.remove(pos);
            self.layer_data.remove(&id);
            return true;
        }
        false
    }

    pub fn get_layer(&self, id: u32) -> Option<&PaintLayer> { self.layer_data.get(&id) }
    pub fn get_layer_mut(&mut self, id: u32) -> Option<&mut PaintLayer> { self.layer_data.get_mut(&id) }
    pub fn layer_count(&self) -> usize { self.layers.len() }
    pub fn layer_ids(&self) -> &[u32] { &self.layers }

    pub fn flatten(&self, width: u32, height: u32) -> Vec<Color> {
        let size = (width * height) as usize;
        let mut result = vec![Color::new(0.0, 0.0, 0.0, 0.0); size];

        for &layer_id in &self.layers {
            if let Some(layer) = self.layer_data.get(&layer_id) {
                if !layer.visible { continue; }
                let layer_pixels = layer.apply_opacity();
                for i in 0..size {
                    if i < layer_pixels.len() {
                        let fg = layer_pixels[i];
                        let bg = result[i];
                        result[i] = layer.blend_mode.blend(fg, bg);
                    }
                }
            }
        }
        result
    }

    pub fn clear(&mut self) {
        self.layers.clear();
        self.layer_data.clear();
        self.next_layer_id = 1;
    }
}

impl Default for LayerStack { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_paint_layer() {
        let layer = PaintLayer::new(1, "Test".to_string(), 256, 256);
        assert_eq!(layer.width, 256);
    }

    #[test]
    fn test_paint_layer_pixel() {
        let mut layer = PaintLayer::new(1, "Test".to_string(), 256, 256);
        let color = Color::new(1.0, 0.5, 0.25, 1.0);
        layer.set_pixel(10, 10, color);
        let pixel = layer.get_pixel(10, 10).unwrap();
        assert_eq!(pixel.r, 1.0);
    }

    #[test]
    fn test_layer_stack() {
        let mut stack = LayerStack::new();
        let id = stack.create_layer("Test".to_string(), 256, 256);
        assert_eq!(stack.layer_count(), 1);
        stack.delete_layer(id);
        assert_eq!(stack.layer_count(), 0);
    }

    #[test]
    fn test_layer_visibility() {
        let mut stack = LayerStack::new();
        let id = stack.create_layer("Test".to_string(), 10, 10);
        if let Some(l) = stack.get_layer_mut(id) {
            l.fill(Color::new(1.0, 0.0, 0.0, 1.0));
            l.visible = true;
        }
        let r1 = stack.flatten(10, 10);
        if let Some(l) = stack.get_layer_mut(id) { l.visible = false; }
        let r2 = stack.flatten(10, 10);
        assert!(r1[0].a > r2[0].a);
    }

    #[test]
    fn test_blend_mode_normal() {
        let fg = Color::new(1.0, 0.0, 0.0, 1.0);
        let bg = Color::new(0.0, 1.0, 0.0, 1.0);
        let result = BlendMode::Normal.blend(fg, bg);
        assert_eq!(result.r, 1.0);
    }

    #[test]
    fn test_layer_fill() {
        let mut layer = PaintLayer::new(1, "Test".to_string(), 10, 10);
        layer.fill(Color::new(1.0, 1.0, 1.0, 1.0));
        for i in 0..10 {
            for j in 0..10 {
                let p = layer.get_pixel(i, j).unwrap();
                assert_eq!(p.r, 1.0);
            }
        }
    }

    #[test]
    fn test_layer_locked() {
        let mut layer = PaintLayer::new(1, "Test".to_string(), 256, 256);
        layer.locked = true;
        layer.set_pixel(10, 10, Color::new(1.0, 0.0, 0.0, 1.0));
        let pixel = layer.get_pixel(10, 10).unwrap();
        assert_eq!(pixel.a, 0.0);
    }

    #[test]
    fn test_layer_opacity() {
        let mut layer = PaintLayer::new(1, "Test".to_string(), 10, 10);
        layer.opacity = 0.5;
        layer.fill(Color::new(1.0, 1.0, 1.0, 1.0));
        let pixels = layer.apply_opacity();
        assert_eq!(pixels[0].a, 0.5);
    }

    #[test]
    fn test_layer_blend() {
        let mut stack = LayerStack::new();
        let id = stack.create_layer("Test".to_string(), 10, 10);
        if let Some(l) = stack.get_layer_mut(id) {
            l.fill(Color::new(1.0, 0.0, 0.0, 1.0));
            l.blend_mode = BlendMode::Multiply;
        }
        let _result = stack.flatten(10, 10);
    }

    #[test]
    fn test_blend_mode_add() {
        let fg = Color::new(0.6, 0.0, 0.0, 1.0);
        let bg = Color::new(0.6, 0.0, 0.0, 1.0);
        let result = BlendMode::Add.blend(fg, bg);
        assert_eq!(result.r, 1.0);
    }

    #[test]
    fn test_blend_mode_subtract() {
        let fg = Color::new(0.6, 0.0, 0.0, 1.0);
        let bg = Color::new(0.3, 0.0, 0.0, 1.0);
        let result = BlendMode::Subtract.blend(fg, bg);
        assert_eq!(result.r, 0.3);
    }

    #[test]
    fn test_layer_multiple() {
        let mut stack = LayerStack::new();
        for i in 0..5 {
            stack.create_layer(format!("Layer{}", i), 10, 10);
        }
        assert_eq!(stack.layer_count(), 5);
    }
}
