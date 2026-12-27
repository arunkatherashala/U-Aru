use glam::Vec4;

/// 14 blending modes for paint layers
#[derive(Clone, Debug, PartialEq)]
pub enum BlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    SoftLight,
    HardLight,
    ColorDodge,
    ColorBurn,
    Lighten,
    Darken,
    Add,
    Subtract,
    Difference,
    Exclusion,
}

impl BlendMode {
    /// Blend a source color over a destination color
    pub fn blend(&self, src: Vec4, dst: Vec4) -> Vec4 {
        let src_rgb = src.xyz();
        let dst_rgb = dst.xyz();
        let src_a = src.w;
        let dst_a = dst.w;

        let blended_rgb = match self {
            BlendMode::Normal => src_rgb,
            BlendMode::Multiply => src_rgb * dst_rgb,
            BlendMode::Screen => {
                let one = Vec4::splat(1.0).xyz();
                one - (one - src_rgb) * (one - dst_rgb)
            }
            BlendMode::Overlay => {
                self.overlay_blend(src_rgb, dst_rgb)
            }
            BlendMode::SoftLight => {
                self.soft_light_blend(src_rgb, dst_rgb)
            }
            BlendMode::HardLight => {
                self.hard_light_blend(src_rgb, dst_rgb)
            }
            BlendMode::ColorDodge => {
                self.color_dodge_blend(src_rgb, dst_rgb)
            }
            BlendMode::ColorBurn => {
                self.color_burn_blend(src_rgb, dst_rgb)
            }
            BlendMode::Lighten => {
                src_rgb.max(dst_rgb)
            }
            BlendMode::Darken => {
                src_rgb.min(dst_rgb)
            }
            BlendMode::Add => {
                (src_rgb + dst_rgb).clamp(Vec4::ZERO.xyz(), Vec4::ONE.xyz())
            }
            BlendMode::Subtract => {
                (dst_rgb - src_rgb).clamp(Vec4::ZERO.xyz(), Vec4::ONE.xyz())
            }
            BlendMode::Difference => {
                (src_rgb - dst_rgb).abs()
            }
            BlendMode::Exclusion => {
                src_rgb + dst_rgb - 2.0 * (src_rgb * dst_rgb)
            }
        };

        // Composite with alpha
        let out_a = src_a + dst_a * (1.0 - src_a);
        if out_a > 0.0 {
            let out_rgb = if src_a == 0.0 {
                dst_rgb
            } else if dst_a == 0.0 {
                src_rgb
            } else {
                (blended_rgb * src_a + dst_rgb * dst_a * (1.0 - src_a)) / out_a
            };
            Vec4::new(out_rgb.x, out_rgb.y, out_rgb.z, out_a)
        } else {
            Vec4::ZERO
        }
    }

    fn overlay_blend(&self, src: glam::Vec3, dst: glam::Vec3) -> glam::Vec3 {
        let mut result = glam::Vec3::ZERO;
        for i in 0..3 {
            result[i] = if dst[i] < 0.5 {
                2.0 * src[i] * dst[i]
            } else {
                1.0 - 2.0 * (1.0 - src[i]) * (1.0 - dst[i])
            };
        }
        result
    }

    fn soft_light_blend(&self, src: glam::Vec3, dst: glam::Vec3) -> glam::Vec3 {
        let mut result = glam::Vec3::ZERO;
        for i in 0..3 {
            let d = dst[i];
            let s = src[i];
            if s < 0.5 {
                result[i] = d - (1.0 - 2.0 * s) * d * (1.0 - d);
            } else {
                let g = if d < 0.25 {
                    ((16.0 * d - 12.0) * d + 4.0) * d
                } else {
                    d.sqrt()
                };
                result[i] = d + (2.0 * s - 1.0) * (g - d);
            }
        }
        result
    }

    fn hard_light_blend(&self, src: glam::Vec3, dst: glam::Vec3) -> glam::Vec3 {
        let mut result = glam::Vec3::ZERO;
        for i in 0..3 {
            result[i] = if src[i] < 0.5 {
                2.0 * src[i] * dst[i]
            } else {
                1.0 - 2.0 * (1.0 - src[i]) * (1.0 - dst[i])
            };
        }
        result
    }

    fn color_dodge_blend(&self, src: glam::Vec3, dst: glam::Vec3) -> glam::Vec3 {
        let mut result = glam::Vec3::ZERO;
        for i in 0..3 {
            if dst[i] == 0.0 {
                result[i] = 0.0;
            } else if src[i] == 1.0 {
                result[i] = 1.0;
            } else {
                result[i] = (dst[i] / (1.0 - src[i])).min(1.0);
            }
        }
        result
    }

    fn color_burn_blend(&self, src: glam::Vec3, dst: glam::Vec3) -> glam::Vec3 {
        let mut result = glam::Vec3::ZERO;
        for i in 0..3 {
            if dst[i] == 1.0 {
                result[i] = 1.0;
            } else if src[i] == 0.0 {
                result[i] = 0.0;
            } else {
                result[i] = (1.0 - (1.0 - dst[i]) / src[i]).max(0.0);
            }
        }
        result
    }
}

/// A paint layer with configurable blending
pub struct PaintLayer {
    pub name: String,
    pub pixels: Vec<Vec4>,
    pub width: u32,
    pub height: u32,
    pub opacity: f32,
    pub blend_mode: BlendMode,
    pub visible: bool,
}

impl PaintLayer {
    pub fn new(name: String, width: u32, height: u32) -> Self {
        let size = (width * height) as usize;
        Self {
            name,
            pixels: vec![Vec4::ZERO; size],
            width,
            height,
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            visible: true,
        }
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, color: Vec4) {
        if x < self.width && y < self.height {
            let idx = (y * self.width + x) as usize;
            self.pixels[idx] = color;
        }
    }

    pub fn get_pixel(&self, x: u32, y: u32) -> Option<Vec4> {
        if x < self.width && y < self.height {
            let idx = (y * self.width + x) as usize;
            Some(self.pixels[idx])
        } else {
            None
        }
    }

    pub fn set_opacity(&mut self, opacity: f32) {
        self.opacity = opacity.clamp(0.0, 1.0);
    }

    pub fn set_blend_mode(&mut self, blend_mode: BlendMode) {
        self.blend_mode = blend_mode;
    }

    pub fn set_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Fill the entire layer with a color
    pub fn fill(&mut self, color: Vec4) {
        for pixel in &mut self.pixels {
            *pixel = color;
        }
    }

    /// Clear the layer
    pub fn clear(&mut self) {
        for pixel in &mut self.pixels {
            *pixel = Vec4::ZERO;
        }
    }
}

/// Layer stack for compositing
pub struct LayerStack {
    layers: Vec<PaintLayer>,
}

impl LayerStack {
    pub fn new() -> Self {
        Self {
            layers: Vec::new(),
        }
    }

    pub fn add_layer(&mut self, layer: PaintLayer) -> usize {
        let index = self.layers.len();
        self.layers.push(layer);
        index
    }

    pub fn remove_layer(&mut self, index: usize) -> Option<PaintLayer> {
        if index < self.layers.len() {
            Some(self.layers.remove(index))
        } else {
            None
        }
    }

    pub fn get_layer(&self, index: usize) -> Option<&PaintLayer> {
        self.layers.get(index)
    }

    pub fn get_layer_mut(&mut self, index: usize) -> Option<&mut PaintLayer> {
        self.layers.get_mut(index)
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    /// Composite all visible layers
    pub fn composite(&self) -> (u32, u32, Vec<Vec4>) {
        if self.layers.is_empty() {
            return (0, 0, Vec::new());
        }

        let (width, height) = (self.layers[0].width, self.layers[0].height);
        let mut result: Vec<Vec4> = vec![Vec4::ZERO; (width * height) as usize];

        for layer in &self.layers {
            if !layer.visible {
                continue;
            }

            for (i, &src_pixel) in layer.pixels.iter().enumerate() {
                let mut src = src_pixel;
                src.w *= layer.opacity; // Apply layer opacity
                let dst = result[i];
                result[i] = layer.blend_mode.blend(src, dst);
            }
        }

        (width, height, result)
    }
}

impl Default for LayerStack {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_blend_mode_normal() {
        let src = Vec4::new(1.0, 0.0, 0.0, 1.0);
        let dst = Vec4::new(0.0, 1.0, 0.0, 1.0);
        let result = BlendMode::Normal.blend(src, dst);
        assert_eq!(result, src);
    }

    #[test]
    fn test_blend_mode_multiply() {
        let src = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let dst = Vec4::new(1.0, 1.0, 1.0, 1.0);
        let result = BlendMode::Multiply.blend(src, dst);
        assert!((result.x - 0.5).abs() < 0.0001);
        assert!((result.y - 0.5).abs() < 0.0001);
        assert!((result.z - 0.5).abs() < 0.0001);
    }

    #[test]
    fn test_blend_mode_screen() {
        let src = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let dst = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let result = BlendMode::Screen.blend(src, dst);
        assert!(result.x > 0.5);
        assert!(result.y > 0.5);
        assert!(result.z > 0.5);
    }

    #[test]
    fn test_blend_mode_lighten() {
        let src = Vec4::new(0.3, 0.7, 0.5, 1.0);
        let dst = Vec4::new(0.5, 0.4, 0.6, 1.0);
        let result = BlendMode::Lighten.blend(src, dst);
        assert_eq!(result.x, 0.5);
        assert_eq!(result.y, 0.7);
        assert_eq!(result.z, 0.6);
    }

    #[test]
    fn test_blend_mode_darken() {
        let src = Vec4::new(0.3, 0.7, 0.5, 1.0);
        let dst = Vec4::new(0.5, 0.4, 0.6, 1.0);
        let result = BlendMode::Darken.blend(src, dst);
        assert_eq!(result.x, 0.3);
        assert_eq!(result.y, 0.4);
        assert_eq!(result.z, 0.5);
    }

    #[test]
    fn test_blend_mode_add() {
        let src = Vec4::new(0.5, 0.3, 0.2, 1.0);
        let dst = Vec4::new(0.4, 0.5, 0.6, 1.0);
        let result = BlendMode::Add.blend(src, dst);
        // Should clamp to 1.0
        assert!(result.x <= 1.0);
        assert!(result.y <= 1.0);
        assert!(result.z <= 1.0);
    }

    #[test]
    fn test_blend_mode_subtract() {
        let src = Vec4::new(0.3, 0.3, 0.3, 1.0);
        let dst = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let result = BlendMode::Subtract.blend(src, dst);
        assert!((result.x - 0.2).abs() < 0.0001);
        assert!((result.y - 0.2).abs() < 0.0001);
        assert!((result.z - 0.2).abs() < 0.0001);
    }

    #[test]
    fn test_blend_mode_difference() {
        let src = Vec4::new(0.5, 0.3, 0.7, 1.0);
        let dst = Vec4::new(0.3, 0.5, 0.2, 1.0);
        let result = BlendMode::Difference.blend(src, dst);
        assert!((result.x - 0.2).abs() < 0.0001);
        assert!((result.y - 0.2).abs() < 0.0001);
        assert!((result.z - 0.5).abs() < 0.0001);
    }

    #[test]
    fn test_blend_mode_overlay() {
        let src = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let dst = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let result = BlendMode::Overlay.blend(src, dst);
        assert!(result.x >= 0.0 && result.x <= 1.0);
    }

    #[test]
    fn test_blend_mode_soft_light() {
        let src = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let dst = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let result = BlendMode::SoftLight.blend(src, dst);
        assert!(result.x >= 0.0 && result.x <= 1.0);
    }

    #[test]
    fn test_blend_mode_hard_light() {
        let src = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let dst = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let result = BlendMode::HardLight.blend(src, dst);
        assert!(result.x >= 0.0 && result.x <= 1.0);
    }

    #[test]
    fn test_blend_mode_color_dodge() {
        let src = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let dst = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let result = BlendMode::ColorDodge.blend(src, dst);
        assert!(result.x >= 0.0 && result.x <= 1.0);
    }

    #[test]
    fn test_blend_mode_color_burn() {
        let src = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let dst = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let result = BlendMode::ColorBurn.blend(src, dst);
        assert!(result.x >= 0.0 && result.x <= 1.0);
    }

    #[test]
    fn test_blend_mode_exclusion() {
        let src = Vec4::new(0.3, 0.3, 0.3, 1.0);
        let dst = Vec4::new(0.5, 0.5, 0.5, 1.0);
        let result = BlendMode::Exclusion.blend(src, dst);
        assert!(result.x >= 0.0 && result.x <= 1.0);
    }

    #[test]
    fn test_paint_layer_creation() {
        let layer = PaintLayer::new("base".to_string(), 256, 256);
        assert_eq!(layer.name, "base");
        assert_eq!(layer.width, 256);
        assert_eq!(layer.height, 256);
        assert_eq!(layer.pixels.len(), 256 * 256);
    }

    #[test]
    fn test_paint_layer_set_pixel() {
        let mut layer = PaintLayer::new("test".to_string(), 10, 10);
        let color = Vec4::new(1.0, 0.0, 0.0, 1.0);
        layer.set_pixel(5, 5, color);
        assert_eq!(layer.get_pixel(5, 5), Some(color));
    }

    #[test]
    fn test_paint_layer_out_of_bounds() {
        let layer = PaintLayer::new("test".to_string(), 10, 10);
        assert_eq!(layer.get_pixel(100, 100), None);
    }

    #[test]
    fn test_paint_layer_opacity() {
        let mut layer = PaintLayer::new("test".to_string(), 10, 10);
        layer.set_opacity(0.5);
        assert_eq!(layer.opacity, 0.5);
    }

    #[test]
    fn test_paint_layer_opacity_clamping() {
        let mut layer = PaintLayer::new("test".to_string(), 10, 10);
        layer.set_opacity(1.5);
        assert_eq!(layer.opacity, 1.0);
        layer.set_opacity(-0.5);
        assert_eq!(layer.opacity, 0.0);
    }

    #[test]
    fn test_paint_layer_blend_mode() {
        let mut layer = PaintLayer::new("test".to_string(), 10, 10);
        layer.set_blend_mode(BlendMode::Multiply);
        assert_eq!(layer.blend_mode, BlendMode::Multiply);
    }

    #[test]
    fn test_paint_layer_visibility() {
        let mut layer = PaintLayer::new("test".to_string(), 10, 10);
        assert!(layer.visible);
        layer.set_visibility(false);
        assert!(!layer.visible);
    }

    #[test]
    fn test_paint_layer_fill() {
        let mut layer = PaintLayer::new("test".to_string(), 10, 10);
        let color = Vec4::new(0.5, 0.5, 0.5, 1.0);
        layer.fill(color);
        for pixel in &layer.pixels {
            assert_eq!(*pixel, color);
        }
    }

    #[test]
    fn test_paint_layer_clear() {
        let mut layer = PaintLayer::new("test".to_string(), 10, 10);
        layer.fill(Vec4::ONE);
        layer.clear();
        for pixel in &layer.pixels {
            assert_eq!(*pixel, Vec4::ZERO);
        }
    }

    #[test]
    fn test_layer_stack_creation() {
        let stack = LayerStack::new();
        assert_eq!(stack.layer_count(), 0);
    }

    #[test]
    fn test_layer_stack_add_layer() {
        let mut stack = LayerStack::new();
        let layer = PaintLayer::new("test".to_string(), 256, 256);
        let idx = stack.add_layer(layer);
        assert_eq!(idx, 0);
        assert_eq!(stack.layer_count(), 1);
    }

    #[test]
    fn test_layer_stack_remove_layer() {
        let mut stack = LayerStack::new();
        stack.add_layer(PaintLayer::new("test".to_string(), 256, 256));
        let removed = stack.remove_layer(0);
        assert!(removed.is_some());
        assert_eq!(stack.layer_count(), 0);
    }

    #[test]
    fn test_layer_stack_composite() {
        let mut stack = LayerStack::new();
        let mut layer = PaintLayer::new("base".to_string(), 10, 10);
        layer.fill(Vec4::new(0.5, 0.5, 0.5, 1.0));
        stack.add_layer(layer);

        let (w, h, _) = stack.composite();
        assert_eq!(w, 10);
        assert_eq!(h, 10);
    }
}
