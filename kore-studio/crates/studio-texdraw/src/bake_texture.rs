use glam::{Vec2, Vec3, Vec4};

/// Texture format types
#[derive(Clone, Debug, PartialEq)]
pub enum TextureFormat {
    RGBA8,
    RGBA16,
    RGBA32F,
}

/// Bake texture output
pub struct BakedTexture {
    pub width: u32,
    pub height: u32,
    pub format: TextureFormat,
    pub data: Vec<Vec4>,
}

impl BakedTexture {
    pub fn new(width: u32, height: u32, format: TextureFormat) -> Self {
        Self {
            width,
            height,
            format,
            data: vec![Vec4::ZERO; (width * height) as usize],
        }
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, value: Vec4) {
        if x < self.width && y < self.height {
            let idx = (y * self.width + x) as usize;
            self.data[idx] = self.quantize(value);
        }
    }

    pub fn get_pixel(&self, x: u32, y: u32) -> Option<Vec4> {
        if x < self.width && y < self.height {
            let idx = (y * self.width + x) as usize;
            Some(self.data[idx])
        } else {
            None
        }
    }

    /// Quantize value based on format
    fn quantize(&self, value: Vec4) -> Vec4 {
        match self.format {
            TextureFormat::RGBA8 => {
                // Quantize to 8-bit
                let quantized = (value * 255.0).round() / 255.0;
                quantized.clamp(Vec4::ZERO, Vec4::ONE)
            }
            TextureFormat::RGBA16 => {
                // Quantize to 16-bit
                let quantized = (value * 65535.0).round() / 65535.0;
                quantized.clamp(Vec4::ZERO, Vec4::ONE)
            }
            TextureFormat::RGBA32F => {
                // No quantization for float
                value.clamp(Vec4::ZERO, Vec4::ONE)
            }
        }
    }

    /// Fill entire texture with a value
    pub fn fill(&mut self, value: Vec4) {
        let quantized = self.quantize(value);
        for pixel in &mut self.data {
            *pixel = quantized;
        }
    }
}

/// Normal map baker
pub struct NormalBaker {
    pub height_scale: f32,
    pub use_sobel: bool,
}

impl NormalBaker {
    pub fn new() -> Self {
        Self {
            height_scale: 1.0,
            use_sobel: true,
        }
    }

    pub fn with_height_scale(mut self, scale: f32) -> Self {
        self.height_scale = scale.max(0.01);
        self
    }

    pub fn with_sobel(mut self, use_sobel: bool) -> Self {
        self.use_sobel = use_sobel;
        self
    }

    /// Bake normal map from heightmap
    pub fn bake_from_heightmap(
        &self,
        heightmap: &[f32],
        width: u32,
        height: u32,
    ) -> BakedTexture {
        let mut normal_map = BakedTexture::new(width, height, TextureFormat::RGBA32F);

        for y in 0..height {
            for x in 0..width {
                let idx = (y * width + x) as usize;
                let normal = if self.use_sobel {
                    self.compute_sobel_normal(heightmap, x, y, width, height)
                } else {
                    self.compute_basic_normal(heightmap, x, y, width, height)
                };

                // Pack normal into RGBA (0.5-1.0 range maps to -1 to 1)
                let packed = Vec4::new(
                    normal.x * 0.5 + 0.5,
                    normal.y * 0.5 + 0.5,
                    normal.z * 0.5 + 0.5,
                    1.0,
                );
                normal_map.set_pixel(x, y, packed);
            }
        }

        normal_map
    }

    fn compute_basic_normal(&self, heightmap: &[f32], x: u32, y: u32, width: u32, height: u32) -> Vec3 {
        let get_height = |xi: i32, yi: i32| -> f32 {
            if xi < 0 || yi < 0 || xi >= width as i32 || yi >= height as i32 {
                0.0
            } else {
                heightmap[(yi as u32 * width + xi as u32) as usize]
            }
        };

        let h = get_height(x as i32, y as i32);
        let hx = get_height(x as i32 + 1, y as i32) - get_height(x as i32 - 1, y as i32);
        let hy = get_height(x as i32, y as i32 + 1) - get_height(x as i32, y as i32 - 1);

        let normal = Vec3::new(-hx * self.height_scale, -hy * self.height_scale, 1.0);
        normal.normalize()
    }

    fn compute_sobel_normal(&self, heightmap: &[f32], x: u32, y: u32, width: u32, height: u32) -> Vec3 {
        let get_height = |xi: i32, yi: i32| -> f32 {
            if xi < 0 || yi < 0 || xi >= width as i32 || yi >= height as i32 {
                0.0
            } else {
                heightmap[(yi as u32 * width + xi as u32) as usize]
            }
        };

        let x = x as i32;
        let y = y as i32;

        // Sobel operator
        let gx = -1.0 * get_height(x - 1, y - 1)
            + 1.0 * get_height(x + 1, y - 1)
            - 2.0 * get_height(x - 1, y)
            + 2.0 * get_height(x + 1, y)
            - 1.0 * get_height(x - 1, y + 1)
            + 1.0 * get_height(x + 1, y + 1);

        let gy = -1.0 * get_height(x - 1, y - 1)
            - 2.0 * get_height(x, y - 1)
            - 1.0 * get_height(x + 1, y - 1)
            + 1.0 * get_height(x - 1, y + 1)
            + 2.0 * get_height(x, y + 1)
            + 1.0 * get_height(x + 1, y + 1);

        let normal = Vec3::new(-gx * self.height_scale, -gy * self.height_scale, 1.0);
        normal.normalize()
    }
}

impl Default for NormalBaker {
    fn default() -> Self {
        Self::new()
    }
}

/// Ambient Occlusion baker
pub struct AOBaker {
    pub samples: u32,
    pub radius: f32,
    pub intensity: f32,
}

impl AOBaker {
    pub fn new() -> Self {
        Self {
            samples: 16,
            radius: 1.0,
            intensity: 1.0,
        }
    }

    pub fn with_samples(mut self, samples: u32) -> Self {
        self.samples = samples.max(1);
        self
    }

    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius.max(0.01);
        self
    }

    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.max(0.0);
        self
    }

    /// Bake ambient occlusion
    pub fn bake(&self, width: u32, height: u32) -> BakedTexture {
        let mut ao_map = BakedTexture::new(width, height, TextureFormat::RGBA32F);

        for y in 0..height {
            for x in 0..width {
                let ao = self.sample_ao(x as f32, y as f32, width as f32, height as f32);
                let value = Vec4::splat(ao);
                ao_map.set_pixel(x, y, value);
            }
        }

        ao_map
    }

    fn sample_ao(&self, x: f32, y: f32, width: f32, height: f32) -> f32 {
        let mut occlusion = 0.0;

        for i in 0..self.samples {
            let angle = (i as f32 / self.samples as f32) * std::f32::consts::TAU;
            let distance = self.radius * ((i as f32 + 1.0) / self.samples as f32);

            let sample_x = x + angle.cos() * distance;
            let sample_y = y + angle.sin() * distance;

            // Check if sample is within bounds
            if sample_x >= 0.0 && sample_x < width && sample_y >= 0.0 && sample_y < height {
                occlusion += 1.0;
            }
        }

        1.0 - ((occlusion / self.samples as f32) * self.intensity).min(1.0)
    }
}

impl Default for AOBaker {
    fn default() -> Self {
        Self::new()
    }
}

/// Curvature baker
pub struct CurvatureBaker {
    pub scale: f32,
    pub use_ridge: bool,
}

impl CurvatureBaker {
    pub fn new() -> Self {
        Self {
            scale: 1.0,
            use_ridge: false,
        }
    }

    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale.max(0.01);
        self
    }

    pub fn with_ridge_detection(mut self, use_ridge: bool) -> Self {
        self.use_ridge = use_ridge;
        self
    }

    /// Bake curvature map
    pub fn bake(&self, heightmap: &[f32], width: u32, height: u32) -> BakedTexture {
        let mut curvature_map = BakedTexture::new(width, height, TextureFormat::RGBA32F);

        for y in 0..height {
            for x in 0..width {
                let curvature = self.compute_curvature(heightmap, x, y, width, height);
                let value = Vec4::splat((curvature * self.scale * 0.5 + 0.5).clamp(0.0, 1.0));
                curvature_map.set_pixel(x, y, value);
            }
        }

        curvature_map
    }

    fn compute_curvature(&self, heightmap: &[f32], x: u32, y: u32, width: u32, height: u32) -> f32 {
        let get_height = |xi: i32, yi: i32| -> f32 {
            if xi < 0 || yi < 0 || xi >= width as i32 || yi >= height as i32 {
                0.0
            } else {
                heightmap[(yi as u32 * width + xi as u32) as usize]
            }
        };

        let x = x as i32;
        let y = y as i32;

        let h_center = get_height(x, y);
        let h_up = get_height(x, y - 1);
        let h_down = get_height(x, y + 1);
        let h_left = get_height(x - 1, y);
        let h_right = get_height(x + 1, y);

        // Mean curvature approximation
        let laplacian = h_up + h_down + h_left + h_right - 4.0 * h_center;

        if self.use_ridge {
            laplacian.abs()
        } else {
            laplacian
        }
    }
}

impl Default for CurvatureBaker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_baked_texture_creation() {
        let tex = BakedTexture::new(256, 256, TextureFormat::RGBA8);
        assert_eq!(tex.width, 256);
        assert_eq!(tex.height, 256);
        assert_eq!(tex.data.len(), 256 * 256);
    }

    #[test]
    fn test_baked_texture_set_pixel() {
        let mut tex = BakedTexture::new(10, 10, TextureFormat::RGBA32F);
        let color = Vec4::new(1.0, 0.5, 0.25, 1.0);
        tex.set_pixel(5, 5, color);
        assert_eq!(tex.get_pixel(5, 5), Some(color));
    }

    #[test]
    fn test_baked_texture_out_of_bounds() {
        let tex = BakedTexture::new(10, 10, TextureFormat::RGBA32F);
        assert_eq!(tex.get_pixel(100, 100), None);
    }

    #[test]
    fn test_baked_texture_quantize_8bit() {
        let mut tex = BakedTexture::new(10, 10, TextureFormat::RGBA8);
        let color = Vec4::new(0.5019607843137255, 0.5, 0.5, 1.0);
        tex.set_pixel(0, 0, color);
        let result = tex.get_pixel(0, 0).unwrap();
        // Should be quantized to 8-bit
        assert!(result.x >= 0.49 && result.x <= 0.51);
    }

    #[test]
    fn test_normal_baker_creation() {
        let baker = NormalBaker::new();
        assert_eq!(baker.height_scale, 1.0);
        assert!(baker.use_sobel);
    }

    #[test]
    fn test_normal_baker_with_height_scale() {
        let baker = NormalBaker::new().with_height_scale(2.0);
        assert_eq!(baker.height_scale, 2.0);
    }

    #[test]
    fn test_normal_baker_with_sobel() {
        let baker = NormalBaker::new().with_sobel(false);
        assert!(!baker.use_sobel);
    }

    #[test]
    fn test_normal_baker_bake() {
        let heightmap = vec![0.0; 100];
        let baker = NormalBaker::new();
        let normal_map = baker.bake_from_heightmap(&heightmap, 10, 10);
        assert_eq!(normal_map.width, 10);
        assert_eq!(normal_map.height, 10);
        assert_eq!(normal_map.format, TextureFormat::RGBA32F);
    }

    #[test]
    fn test_normal_baker_flat_surface() {
        let heightmap = vec![0.5; 100];
        let baker = NormalBaker::new();
        let normal_map = baker.bake_from_heightmap(&heightmap, 10, 10);

        // Flat surface should have mostly Z-up normals
        let center = normal_map.get_pixel(5, 5).unwrap();
        // Unpacked normal: (0.5, 0.5, 1.0) -> mapped to texture space
        assert!(center.z > 0.4); // Z should be significant
    }

    #[test]
    fn test_ao_baker_creation() {
        let baker = AOBaker::new();
        assert_eq!(baker.samples, 16);
        assert_eq!(baker.radius, 1.0);
        assert_eq!(baker.intensity, 1.0);
    }

    #[test]
    fn test_ao_baker_with_samples() {
        let baker = AOBaker::new().with_samples(32);
        assert_eq!(baker.samples, 32);
    }

    #[test]
    fn test_ao_baker_with_radius() {
        let baker = AOBaker::new().with_radius(2.0);
        assert_eq!(baker.radius, 2.0);
    }

    #[test]
    fn test_ao_baker_with_intensity() {
        let baker = AOBaker::new().with_intensity(1.5);
        assert_eq!(baker.intensity, 1.5);
    }

    #[test]
    fn test_ao_baker_bake() {
        let baker = AOBaker::new();
        let ao_map = baker.bake(64, 64);
        assert_eq!(ao_map.width, 64);
        assert_eq!(ao_map.height, 64);

        // All pixels should have valid AO values
        for pixel in &ao_map.data {
            assert!(pixel.x >= 0.0 && pixel.x <= 1.0);
        }
    }

    #[test]
    fn test_curvature_baker_creation() {
        let baker = CurvatureBaker::new();
        assert_eq!(baker.scale, 1.0);
        assert!(!baker.use_ridge);
    }

    #[test]
    fn test_curvature_baker_with_scale() {
        let baker = CurvatureBaker::new().with_scale(2.0);
        assert_eq!(baker.scale, 2.0);
    }

    #[test]
    fn test_curvature_baker_with_ridge() {
        let baker = CurvatureBaker::new().with_ridge_detection(true);
        assert!(baker.use_ridge);
    }

    #[test]
    fn test_curvature_baker_bake() {
        let heightmap = vec![0.5; 100];
        let baker = CurvatureBaker::new();
        let curvature_map = baker.bake(&heightmap, 10, 10);
        assert_eq!(curvature_map.width, 10);
        assert_eq!(curvature_map.height, 10);
    }

    #[test]
    fn test_baked_texture_fill() {
        let mut tex = BakedTexture::new(10, 10, TextureFormat::RGBA32F);
        let color = Vec4::new(0.5, 0.5, 0.5, 1.0);
        tex.fill(color);

        for pixel in &tex.data {
            assert_eq!(*pixel, color);
        }
    }

    #[test]
    fn test_texture_format_rgba32f() {
        let mut tex = BakedTexture::new(10, 10, TextureFormat::RGBA32F);
        let color = Vec4::new(1.5, -0.5, 2.0, 0.5);
        tex.set_pixel(0, 0, color);
        let result = tex.get_pixel(0, 0).unwrap();
        // RGBA32F should clamp to [0, 1]
        assert!(result.x <= 1.0);
        assert!(result.y >= 0.0);
    }

    #[test]
    fn test_normal_baker_height_scale_minimum() {
        let baker = NormalBaker::new().with_height_scale(0.001);
        assert_eq!(baker.height_scale, 0.01);
    }

    #[test]
    fn test_ao_baker_samples_minimum() {
        let baker = AOBaker::new().with_samples(0);
        assert_eq!(baker.samples, 1);
    }

    #[test]
    fn test_curvature_baker_scale_minimum() {
        let baker = CurvatureBaker::new().with_scale(0.001);
        assert_eq!(baker.scale, 0.01);
    }
}
