use glam::{Vec3, Vec4};
use std::collections::HashMap;

/// Render pass types for compositing
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RenderPassType {
    Beauty,
    Diffuse,
    Specular,
    Normal,
    Depth,
    ObjectID,
    MaterialID,
    Cryptomatte,
    DirectLighting,
    IndirectLighting,
    ShadowMask,
    AmbientOcclusion,
    Custom(String),
}

/// A single render pass output
#[derive(Clone, Debug)]
pub struct RenderPass {
    pub pass_type: RenderPassType,
    pub data: Vec<Vec4>,
    pub width: u32,
    pub height: u32,
    pub format: String,
}

impl RenderPass {
    pub fn new(pass_type: RenderPassType, width: u32, height: u32) -> Self {
        let size = (width * height) as usize;
        Self {
            pass_type,
            data: vec![Vec4::ZERO; size],
            width,
            height,
            format: "RGBA32F".to_string(),
        }
    }

    pub fn get_pixel(&self, x: u32, y: u32) -> Option<Vec4> {
        if x < self.width && y < self.height {
            let index = (y * self.width + x) as usize;
            self.data.get(index).copied()
        } else {
            None
        }
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, value: Vec4) -> bool {
        if x < self.width && y < self.height {
            let index = (y * self.width + x) as usize;
            if index < self.data.len() {
                self.data[index] = value;
                return true;
            }
        }
        false
    }

    pub fn fill(&mut self, value: Vec4) {
        for pixel in &mut self.data {
            *pixel = value;
        }
    }

    pub fn clear(&mut self) {
        self.fill(Vec4::ZERO);
    }

    pub fn get_luminance(&self) -> f32 {
        let mut total = 0.0;
        for pixel in &self.data {
            let lum = pixel.x * 0.299 + pixel.y * 0.587 + pixel.z * 0.114;
            total += lum;
        }
        if !self.data.is_empty() {
            total / self.data.len() as f32
        } else {
            0.0
        }
    }

    pub fn get_average_color(&self) -> Vec3 {
        let mut total = Vec3::ZERO;
        for pixel in &self.data {
            total += pixel.xyz();
        }
        if !self.data.is_empty() {
            total / self.data.len() as f32
        } else {
            Vec3::ZERO
        }
    }

    pub fn is_valid(&self) -> bool {
        (self.width * self.height) as usize == self.data.len() &&
        self.width > 0 &&
        self.height > 0
    }
}

/// Beauty pass - final composited image
pub struct BeautyPass {
    pub pass: RenderPass,
    pub include_direct: bool,
    pub include_indirect: bool,
    pub include_occlusion: bool,
}

impl BeautyPass {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            pass: RenderPass::new(RenderPassType::Beauty, width, height),
            include_direct: true,
            include_indirect: true,
            include_occlusion: true,
        }
    }

    pub fn composite(&mut self, diffuse: &RenderPass, specular: &RenderPass) {
        if !self.pass.is_valid() || !diffuse.is_valid() || !specular.is_valid() {
            return;
        }

        for (i, pixel) in self.pass.data.iter_mut().enumerate() {
            let diffuse_color = diffuse.data.get(i).unwrap_or(&Vec4::ZERO);
            let specular_color = specular.data.get(i).unwrap_or(&Vec4::ZERO);

            *pixel = *diffuse_color + *specular_color;
            pixel.w = diffuse_color.w;
        }
    }

    pub fn apply_exposure(&mut self, exposure: f32) {
        let scale = (2.0_f32).powf(exposure);
        for pixel in &mut self.pass.data {
            *pixel = *pixel * scale;
        }
    }
}

impl Default for BeautyPass {
    fn default() -> Self {
        Self::new(1920, 1080)
    }
}

/// Diffuse pass - non-specular lighting
pub struct DiffusePass {
    pub pass: RenderPass,
    pub include_indirect: bool,
    pub occlusion_influence: f32,
}

impl DiffusePass {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            pass: RenderPass::new(RenderPassType::Diffuse, width, height),
            include_indirect: true,
            occlusion_influence: 1.0,
        }
    }

    pub fn with_occlusion_influence(mut self, influence: f32) -> Self {
        self.occlusion_influence = influence.clamp(0.0, 1.0);
        self
    }

    pub fn apply_occlusion(&mut self, occlusion_pass: &RenderPass) {
        if !self.pass.is_valid() || !occlusion_pass.is_valid() {
            return;
        }

        for (i, pixel) in self.pass.data.iter_mut().enumerate() {
            if let Some(occ) = occlusion_pass.data.get(i) {
                let occlusion_factor = occ.x.lerp(1.0, 1.0 - self.occlusion_influence);
                pixel.x *= occlusion_factor;
                pixel.y *= occlusion_factor;
                pixel.z *= occlusion_factor;
            }
        }
    }
}

impl Default for DiffusePass {
    fn default() -> Self {
        Self::new(1920, 1080)
    }
}

/// Cryptomatte pass - object/material tracking
#[derive(Clone, Debug)]
pub struct CryptomatteEntry {
    pub id: u32,
    pub name: String,
    pub coverage: f32,
}

pub struct CryptomattePass {
    pub pass: RenderPass,
    pub id_map: HashMap<u32, String>,
    pub layer_name: String,
}

impl CryptomattePass {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            pass: RenderPass::new(RenderPassType::Cryptomatte, width, height),
            id_map: HashMap::new(),
            layer_name: "Object".to_string(),
        }
    }

    pub fn register_object(&mut self, id: u32, name: String) {
        self.id_map.insert(id, name);
    }

    pub fn get_object_name(&self, id: u32) -> Option<&String> {
        self.id_map.get(&id)
    }

    pub fn set_object_id(&mut self, x: u32, y: u32, id: u32, coverage: f32) {
        let encoded = encode_cryptomatte_id(id, coverage);
        self.pass.set_pixel(x, y, encoded);
    }

    pub fn decode_object(&self, pixel: Vec4) -> Option<(u32, f32)> {
        decode_cryptomatte_id(pixel)
    }

    pub fn get_object_count(&self) -> usize {
        self.id_map.len()
    }

    pub fn list_objects(&self) -> Vec<(u32, &String)> {
        self.id_map.iter().map(|(id, name)| (*id, name)).collect()
    }
}

impl Default for CryptomattePass {
    fn default() -> Self {
        Self::new(1920, 1080)
    }
}

/// Encode ID and coverage into cryptomatte
fn encode_cryptomatte_id(id: u32, coverage: f32) -> Vec4 {
    let bytes = id.to_le_bytes();
    let r = bytes[0] as f32 / 255.0;
    let g = bytes[1] as f32 / 255.0;
    let b = bytes[2] as f32 / 255.0;
    Vec4::new(r, g, b, coverage.clamp(0.0, 1.0))
}

/// Decode cryptomatte pixel
fn decode_cryptomatte_id(pixel: Vec4) -> Option<(u32, f32)> {
    let r = (pixel.x * 255.0) as u32;
    let g = (pixel.y * 255.0) as u32;
    let b = (pixel.z * 255.0) as u32;

    let id = (b << 16) | (g << 8) | r;
    let coverage = pixel.w;

    Some((id, coverage))
}

/// Multi-pass render compositor
pub struct RenderPassCompositor {
    passes: HashMap<RenderPassType, RenderPass>,
    output: RenderPass,
}

impl RenderPassCompositor {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            passes: HashMap::new(),
            output: RenderPass::new(RenderPassType::Custom("composite".to_string()), width, height),
        }
    }

    pub fn add_pass(&mut self, pass_type: RenderPassType, pass: RenderPass) {
        self.passes.insert(pass_type, pass);
    }

    pub fn get_pass(&self, pass_type: &RenderPassType) -> Option<&RenderPass> {
        self.passes.get(pass_type)
    }

    pub fn get_pass_mut(&mut self, pass_type: &RenderPassType) -> Option<&mut RenderPass> {
        self.passes.get_mut(pass_type)
    }

    pub fn pass_count(&self) -> usize {
        self.passes.len()
    }

    pub fn has_pass(&self, pass_type: &RenderPassType) -> bool {
        self.passes.contains_key(pass_type)
    }

    pub fn composite_standard(&mut self) {
        let diffuse = self.passes.get(&RenderPassType::Diffuse).cloned();
        let specular = self.passes.get(&RenderPassType::Specular).cloned();

        if let (Some(diff), Some(spec)) = (diffuse, specular) {
            for (i, pixel) in self.output.data.iter_mut().enumerate() {
                let d = diff.data.get(i).unwrap_or(&Vec4::ZERO);
                let s = spec.data.get(i).unwrap_or(&Vec4::ZERO);
                *pixel = *d + *s;
            }
        }
    }

    pub fn blend_passes(&mut self, pass1_type: RenderPassType, pass2_type: RenderPassType, blend_factor: f32) {
        let p1 = self.passes.get(&pass1_type).cloned();
        let p2 = self.passes.get(&pass2_type).cloned();

        if let (Some(pass1), Some(pass2)) = (p1, p2) {
            for (i, pixel) in self.output.data.iter_mut().enumerate() {
                let p1_col = pass1.data.get(i).unwrap_or(&Vec4::ZERO);
                let p2_col = pass2.data.get(i).unwrap_or(&Vec4::ZERO);
                *pixel = p1_col.lerp(*p2_col, blend_factor);
            }
        }
    }

    pub fn get_output(&self) -> &RenderPass {
        &self.output
    }

    pub fn get_output_mut(&mut self) -> &mut RenderPass {
        &mut self.output
    }

    pub fn list_passes(&self) -> Vec<RenderPassType> {
        self.passes.keys().cloned().collect()
    }
}

impl Default for RenderPassCompositor {
    fn default() -> Self {
        Self::new(1920, 1080)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_pass_creation() {
        let pass = RenderPass::new(RenderPassType::Beauty, 1920, 1080);
        assert_eq!(pass.width, 1920);
        assert_eq!(pass.height, 1080);
        assert!(pass.is_valid());
    }

    #[test]
    fn test_render_pass_pixel_access() {
        let mut pass = RenderPass::new(RenderPassType::Diffuse, 10, 10);
        let value = Vec4::new(1.0, 0.5, 0.2, 1.0);
        pass.set_pixel(5, 5, value);
        assert_eq!(pass.get_pixel(5, 5), Some(value));
    }

    #[test]
    fn test_render_pass_fill() {
        let mut pass = RenderPass::new(RenderPassType::Beauty, 10, 10);
        let value = Vec4::ONE;
        pass.fill(value);
        for i in 0..100 {
            assert_eq!(pass.data[i], value);
        }
    }

    #[test]
    fn test_render_pass_clear() {
        let mut pass = RenderPass::new(RenderPassType::Beauty, 10, 10);
        pass.fill(Vec4::ONE);
        pass.clear();
        assert_eq!(pass.data[0], Vec4::ZERO);
    }

    #[test]
    fn test_render_pass_average_color() {
        let mut pass = RenderPass::new(RenderPassType::Beauty, 2, 2);
        pass.fill(Vec4::new(0.5, 0.5, 0.5, 1.0));
        let avg = pass.get_average_color();
        assert!((avg.x - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_beauty_pass_creation() {
        let beauty = BeautyPass::new(1920, 1080);
        assert!(beauty.pass.is_valid());
        assert!(beauty.include_direct);
    }

    #[test]
    fn test_beauty_pass_apply_exposure() {
        let mut beauty = BeautyPass::new(10, 10);
        beauty.pass.fill(Vec4::ONE);
        beauty.apply_exposure(1.0);
        assert!(beauty.pass.data[0].x > 1.0);
    }

    #[test]
    fn test_diffuse_pass_creation() {
        let diffuse = DiffusePass::new(1920, 1080);
        assert!(diffuse.pass.is_valid());
    }

    #[test]
    fn test_diffuse_pass_occlusion_influence() {
        let diffuse = DiffusePass::new(10, 10)
            .with_occlusion_influence(0.5);
        assert_eq!(diffuse.occlusion_influence, 0.5);
    }

    #[test]
    fn test_cryptomatte_pass_creation() {
        let crypt = CryptomattePass::new(1920, 1080);
        assert!(crypt.pass.is_valid());
    }

    #[test]
    fn test_cryptomatte_register_object() {
        let mut crypt = CryptomattePass::new(1920, 1080);
        crypt.register_object(1, "Object1".to_string());
        assert_eq!(crypt.get_object_name(1), Some(&"Object1".to_string()));
    }

    #[test]
    fn test_cryptomatte_encode_decode() {
        let encoded = encode_cryptomatte_id(42, 0.75);
        let decoded = decode_cryptomatte_id(encoded);
        assert!(decoded.is_some());
        let (id, coverage) = decoded.unwrap();
        assert_eq!(id, 42);
        assert!((coverage - 0.75).abs() < 0.01);
    }

    #[test]
    fn test_render_pass_compositor_creation() {
        let compositor = RenderPassCompositor::new(1920, 1080);
        assert_eq!(compositor.pass_count(), 0);
    }

    #[test]
    fn test_render_pass_compositor_add_pass() {
        let mut compositor = RenderPassCompositor::new(1920, 1080);
        let pass = RenderPass::new(RenderPassType::Diffuse, 1920, 1080);
        compositor.add_pass(RenderPassType::Diffuse, pass);
        assert!(compositor.has_pass(&RenderPassType::Diffuse));
    }

    #[test]
    fn test_render_pass_compositor_list_passes() {
        let mut compositor = RenderPassCompositor::new(1920, 1080);
        let pass1 = RenderPass::new(RenderPassType::Diffuse, 1920, 1080);
        let pass2 = RenderPass::new(RenderPassType::Specular, 1920, 1080);
        compositor.add_pass(RenderPassType::Diffuse, pass1);
        compositor.add_pass(RenderPassType::Specular, pass2);
        assert_eq!(compositor.pass_count(), 2);
    }

    #[test]
    fn test_render_pass_type_equality() {
        assert_eq!(RenderPassType::Beauty, RenderPassType::Beauty);
        assert_ne!(RenderPassType::Beauty, RenderPassType::Diffuse);
    }

    #[test]
    fn test_render_pass_luminance() {
        let mut pass = RenderPass::new(RenderPassType::Beauty, 2, 2);
        pass.fill(Vec4::new(0.5, 0.5, 0.5, 1.0));
        let lum = pass.get_luminance();
        assert!(lum > 0.0);
    }

    #[test]
    fn test_cryptomatte_set_get_object_id() {
        let mut crypt = CryptomattePass::new(10, 10);
        crypt.register_object(1, "Object1".to_string());
        crypt.set_object_id(5, 5, 1, 1.0);
        let pixel = crypt.pass.get_pixel(5, 5);
        assert!(pixel.is_some());
    }

    #[test]
    fn test_cryptomatte_object_count() {
        let mut crypt = CryptomattePass::new(1920, 1080);
        crypt.register_object(1, "Object1".to_string());
        crypt.register_object(2, "Object2".to_string());
        assert_eq!(crypt.get_object_count(), 2);
    }

    #[test]
    fn test_compositor_blend_passes() {
        let mut compositor = RenderPassCompositor::new(10, 10);
        let mut pass1 = RenderPass::new(RenderPassType::Diffuse, 10, 10);
        let mut pass2 = RenderPass::new(RenderPassType::Specular, 10, 10);
        pass1.fill(Vec4::new(1.0, 0.0, 0.0, 1.0));
        pass2.fill(Vec4::new(0.0, 0.0, 1.0, 1.0));
        compositor.add_pass(RenderPassType::Diffuse, pass1);
        compositor.add_pass(RenderPassType::Specular, pass2);
        compositor.blend_passes(RenderPassType::Diffuse, RenderPassType::Specular, 0.5);
        let output = compositor.get_output();
        assert!(output.data[0].x > 0.0);
    }
}
