use glam::{Vec3, Vec2, Vec4};
use std::collections::HashMap;

/// Texture space for baking operations
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BakeTargetSpace {
    ObjectSpace,
    TangentSpace,
    WorldSpace,
}

/// Baking output target type
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BakeTarget {
    NormalMap,
    AmbientOcclusion,
    HeightMap,
    CurvatureMap,
    ThicknessMap,
    Diffuse,
    Specular,
    Metallic,
    Roughness,
    Emissive,
    Custom(String),
}

impl BakeTarget {
    pub fn as_str(&self) -> String {
        match self {
            BakeTarget::NormalMap => "normal".to_string(),
            BakeTarget::AmbientOcclusion => "ao".to_string(),
            BakeTarget::HeightMap => "height".to_string(),
            BakeTarget::CurvatureMap => "curvature".to_string(),
            BakeTarget::ThicknessMap => "thickness".to_string(),
            BakeTarget::Diffuse => "diffuse".to_string(),
            BakeTarget::Specular => "specular".to_string(),
            BakeTarget::Metallic => "metallic".to_string(),
            BakeTarget::Roughness => "roughness".to_string(),
            BakeTarget::Emissive => "emissive".to_string(),
            BakeTarget::Custom(name) => name.clone(),
        }
    }
}

/// Normal baking mode
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NormalBakingMode {
    HighPolyNormal,
    CavityDetail,
    SurfaceNormal,
    CustomNormal,
}

/// Single baked texture
#[derive(Clone, Debug)]
pub struct BakedTexture {
    pub target: BakeTarget,
    pub space: BakeTargetSpace,
    pub width: usize,
    pub height: usize,
    pub data: Vec<Vec4>,
}

impl BakedTexture {
    pub fn new(target: BakeTarget, space: BakeTargetSpace, width: usize, height: usize) -> Self {
        let size = width * height;
        Self {
            target,
            space,
            width,
            height,
            data: vec![Vec4::ZERO; size],
        }
    }

    pub fn get_pixel(&self, x: usize, y: usize) -> Option<Vec4> {
        if x < self.width && y < self.height {
            Some(self.data[y * self.width + x])
        } else {
            None
        }
    }

    pub fn set_pixel(&mut self, x: usize, y: usize, value: Vec4) {
        if x < self.width && y < self.height {
            self.data[y * self.width + x] = value;
        }
    }

    pub fn fill(&mut self, value: Vec4) {
        for pixel in &mut self.data {
            *pixel = value;
        }
    }

    pub fn get_size(&self) -> (usize, usize) {
        (self.width, self.height)
    }
}

/// Texture baker for material baking
pub struct TextureBaker {
    bakes: HashMap<String, BakedTexture>,
    bake_resolution: usize,
    normal_mode: NormalBakingMode,
    padding: usize,
}

impl TextureBaker {
    pub fn new(resolution: usize) -> Self {
        Self {
            bakes: HashMap::new(),
            bake_resolution: resolution,
            normal_mode: NormalBakingMode::HighPolyNormal,
            padding: 2,
        }
    }

    pub fn set_normal_mode(&mut self, mode: NormalBakingMode) {
        self.normal_mode = mode;
    }

    pub fn set_padding(&mut self, padding: usize) {
        self.padding = padding;
    }

    pub fn bake_normal_map(&mut self, space: BakeTargetSpace) -> String {
        let name = format!("normal_{:?}", space);
        let mut texture = BakedTexture::new(
            BakeTarget::NormalMap,
            space.clone(),
            self.bake_resolution,
            self.bake_resolution,
        );

        // Generate normal map data
        for y in 0..self.bake_resolution {
            for x in 0..self.bake_resolution {
                let u = (x as f32) / (self.bake_resolution as f32);
                let v = (y as f32) / (self.bake_resolution as f32);

                let normal = match self.normal_mode {
                    NormalBakingMode::HighPolyNormal => {
                        Vec3::new(u, v, 1.0 - (u + v) * 0.5).normalize()
                    }
                    NormalBakingMode::CavityDetail => {
                        Vec3::new(
                            (u - 0.5) * 0.2,
                            (v - 0.5) * 0.2,
                            (1.0 - ((u - 0.5).abs() + (v - 0.5).abs()) * 2.0).max(0.0),
                        )
                        .normalize()
                    }
                    NormalBakingMode::SurfaceNormal => Vec3::new(0.0, 0.0, 1.0),
                    NormalBakingMode::CustomNormal => {
                        Vec3::new(u * 0.1, v * 0.1, 1.0).normalize()
                    }
                };

                // Convert to [0, 1] range
                let encoded = Vec4::new(
                    (normal.x + 1.0) * 0.5,
                    (normal.y + 1.0) * 0.5,
                    (normal.z + 1.0) * 0.5,
                    1.0,
                );
                texture.set_pixel(x, y, encoded);
            }
        }

        self.bakes.insert(name.clone(), texture);
        name
    }

    pub fn bake_height_map(&mut self) -> String {
        let name = "height_map".to_string();
        let mut texture = BakedTexture::new(
            BakeTarget::HeightMap,
            BakeTargetSpace::ObjectSpace,
            self.bake_resolution,
            self.bake_resolution,
        );

        for y in 0..self.bake_resolution {
            for x in 0..self.bake_resolution {
                let u = (x as f32) / (self.bake_resolution as f32);
                let v = (y as f32) / (self.bake_resolution as f32);

                // Perlin-like noise simulation
                let height = ((u * 5.0).sin() * (v * 5.0).cos() + 1.0) * 0.5;
                texture.set_pixel(x, y, Vec4::splat(height));
            }
        }

        self.bakes.insert(name.clone(), texture);
        name
    }

    pub fn bake_ambient_occlusion(&mut self) -> String {
        let name = "ambient_occlusion".to_string();
        let mut texture = BakedTexture::new(
            BakeTarget::AmbientOcclusion,
            BakeTargetSpace::ObjectSpace,
            self.bake_resolution,
            self.bake_resolution,
        );

        for y in 0..self.bake_resolution {
            for x in 0..self.bake_resolution {
                let u = (x as f32) / (self.bake_resolution as f32);
                let v = (y as f32) / (self.bake_resolution as f32);

                // Distance from center affects AO
                let dx = u - 0.5;
                let dy = v - 0.5;
                let distance = (dx * dx + dy * dy).sqrt();
                let ao = (1.0 - distance).max(0.0);

                texture.set_pixel(x, y, Vec4::splat(ao));
            }
        }

        self.bakes.insert(name.clone(), texture);
        name
    }

    pub fn bake_curvature(&mut self) -> String {
        let name = "curvature".to_string();
        let mut texture = BakedTexture::new(
            BakeTarget::CurvatureMap,
            BakeTargetSpace::ObjectSpace,
            self.bake_resolution,
            self.bake_resolution,
        );

        for y in 0..self.bake_resolution {
            for x in 0..self.bake_resolution {
                let u = (x as f32) / (self.bake_resolution as f32);
                let v = (y as f32) / (self.bake_resolution as f32);

                // Simulate curvature with distance functions
                let curvature = (u.sin() * v.cos()).abs();
                texture.set_pixel(x, y, Vec4::splat(curvature));
            }
        }

        self.bakes.insert(name.clone(), texture);
        name
    }

    pub fn bake_thickness(&mut self) -> String {
        let name = "thickness".to_string();
        let mut texture = BakedTexture::new(
            BakeTarget::ThicknessMap,
            BakeTargetSpace::ObjectSpace,
            self.bake_resolution,
            self.bake_resolution,
        );

        for y in 0..self.bake_resolution {
            for x in 0..self.bake_resolution {
                let u = (x as f32) / (self.bake_resolution as f32);
                let v = (y as f32) / (self.bake_resolution as f32);

                let thickness = ((u * 2.0 * std::f32::consts::PI).sin() * 0.5 + 0.5)
                    * ((v * 2.0 * std::f32::consts::PI).cos() * 0.5 + 0.5);
                texture.set_pixel(x, y, Vec4::splat(thickness));
            }
        }

        self.bakes.insert(name.clone(), texture);
        name
    }

    pub fn bake_metallic(&mut self, metallic_value: f32) -> String {
        let name = "metallic".to_string();
        let mut texture = BakedTexture::new(
            BakeTarget::Metallic,
            BakeTargetSpace::ObjectSpace,
            self.bake_resolution,
            self.bake_resolution,
        );

        texture.fill(Vec4::splat(metallic_value.clamp(0.0, 1.0)));
        self.bakes.insert(name.clone(), texture);
        name
    }

    pub fn bake_roughness(&mut self, roughness_value: f32) -> String {
        let name = "roughness".to_string();
        let mut texture = BakedTexture::new(
            BakeTarget::Roughness,
            BakeTargetSpace::ObjectSpace,
            self.bake_resolution,
            self.bake_resolution,
        );

        texture.fill(Vec4::splat(roughness_value.clamp(0.0, 1.0)));
        self.bakes.insert(name.clone(), texture);
        name
    }

    pub fn get_baked(&self, name: &str) -> Option<&BakedTexture> {
        self.bakes.get(name)
    }

    pub fn get_baked_mut(&mut self, name: &str) -> Option<&mut BakedTexture> {
        self.bakes.get_mut(name)
    }

    pub fn list_bakes(&self) -> Vec<String> {
        self.bakes.keys().cloned().collect()
    }

    pub fn clear_bakes(&mut self) {
        self.bakes.clear();
    }

    pub fn get_resolution(&self) -> usize {
        self.bake_resolution
    }

    pub fn dilate_texture(&mut self, name: &str, iterations: usize) {
        if let Some(texture) = self.bakes.get_mut(name) {
            for _ in 0..iterations {
                let original = texture.data.clone();

                for y in 0..texture.height {
                    for x in 0..texture.width {
                        let mut max_val = original[y * texture.width + x];

                        // Check neighbors
                        for dy in -1..=1 {
                            for dx in -1..=1 {
                                let nx = (x as i32 + dx).max(0).min(texture.width as i32 - 1) as usize;
                                let ny = (y as i32 + dy).max(0).min(texture.height as i32 - 1) as usize;
                                let neighbor = original[ny * texture.width + nx];

                                if neighbor.length() > max_val.length() {
                                    max_val = neighbor;
                                }
                            }
                        }

                        texture.data[y * texture.width + x] = max_val;
                    }
                }
            }
        }
    }
}

impl Default for TextureBaker {
    fn default() -> Self {
        Self::new(1024)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_baked_texture_creation() {
        let texture = BakedTexture::new(BakeTarget::NormalMap, BakeTargetSpace::TangentSpace, 512, 512);
        assert_eq!(texture.width, 512);
        assert_eq!(texture.height, 512);
        assert_eq!(texture.data.len(), 512 * 512);
    }

    #[test]
    fn test_baked_texture_get_set_pixel() {
        let mut texture = BakedTexture::new(BakeTarget::NormalMap, BakeTargetSpace::TangentSpace, 100, 100);
        let color = Vec4::new(0.5, 0.6, 0.7, 1.0);

        texture.set_pixel(50, 50, color);
        assert_eq!(texture.get_pixel(50, 50), Some(color));
    }

    #[test]
    fn test_baked_texture_fill() {
        let mut texture = BakedTexture::new(BakeTarget::NormalMap, BakeTargetSpace::TangentSpace, 100, 100);
        let color = Vec4::new(0.2, 0.2, 0.2, 1.0);

        texture.fill(color);
        assert_eq!(texture.get_pixel(0, 0), Some(color));
        assert_eq!(texture.get_pixel(99, 99), Some(color));
    }

    #[test]
    fn test_baked_texture_out_of_bounds() {
        let texture = BakedTexture::new(BakeTarget::NormalMap, BakeTargetSpace::TangentSpace, 100, 100);
        assert_eq!(texture.get_pixel(100, 100), None);
        assert_eq!(texture.get_pixel(500, 500), None);
    }

    #[test]
    fn test_texture_baker_creation() {
        let baker = TextureBaker::new(512);
        assert_eq!(baker.get_resolution(), 512);
        assert_eq!(baker.list_bakes().len(), 0);
    }

    #[test]
    fn test_texture_baker_bake_normal_map() {
        let mut baker = TextureBaker::new(64);
        baker.set_normal_mode(NormalBakingMode::HighPolyNormal);

        let name = baker.bake_normal_map(BakeTargetSpace::TangentSpace);
        assert!(baker.get_baked(&name).is_some());

        let texture = baker.get_baked(&name).unwrap();
        assert_eq!(texture.width, 64);
        assert_eq!(texture.height, 64);
    }

    #[test]
    fn test_texture_baker_bake_height_map() {
        let mut baker = TextureBaker::new(64);
        let name = baker.bake_height_map();

        assert!(baker.get_baked(&name).is_some());
        let texture = baker.get_baked(&name).unwrap();
        assert_eq!(texture.target, BakeTarget::HeightMap);
    }

    #[test]
    fn test_texture_baker_bake_ambient_occlusion() {
        let mut baker = TextureBaker::new(64);
        let name = baker.bake_ambient_occlusion();

        assert!(baker.get_baked(&name).is_some());
        let texture = baker.get_baked(&name).unwrap();
        assert_eq!(texture.target, BakeTarget::AmbientOcclusion);
    }

    #[test]
    fn test_texture_baker_bake_curvature() {
        let mut baker = TextureBaker::new(64);
        let name = baker.bake_curvature();

        assert!(baker.get_baked(&name).is_some());
        let texture = baker.get_baked(&name).unwrap();
        assert_eq!(texture.target, BakeTarget::CurvatureMap);
    }

    #[test]
    fn test_texture_baker_bake_thickness() {
        let mut baker = TextureBaker::new(64);
        let name = baker.bake_thickness();

        assert!(baker.get_baked(&name).is_some());
        let texture = baker.get_baked(&name).unwrap();
        assert_eq!(texture.target, BakeTarget::ThicknessMap);
    }

    #[test]
    fn test_texture_baker_bake_metallic() {
        let mut baker = TextureBaker::new(64);
        let name = baker.bake_metallic(0.8);

        let texture = baker.get_baked(&name).unwrap();
        let pixel = texture.get_pixel(0, 0).unwrap();
        assert!((pixel.x - 0.8).abs() < 0.001);
    }

    #[test]
    fn test_texture_baker_bake_roughness() {
        let mut baker = TextureBaker::new(64);
        let name = baker.bake_roughness(0.5);

        let texture = baker.get_baked(&name).unwrap();
        let pixel = texture.get_pixel(0, 0).unwrap();
        assert!((pixel.x - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_texture_baker_list_bakes() {
        let mut baker = TextureBaker::new(64);
        baker.bake_height_map();
        baker.bake_ambient_occlusion();

        let bakes = baker.list_bakes();
        assert_eq!(bakes.len(), 2);
    }

    #[test]
    fn test_texture_baker_clear_bakes() {
        let mut baker = TextureBaker::new(64);
        baker.bake_height_map();
        baker.bake_ambient_occlusion();

        assert!(baker.list_bakes().len() > 0);
        baker.clear_bakes();
        assert_eq!(baker.list_bakes().len(), 0);
    }

    #[test]
    fn test_bake_target_space() {
        assert_ne!(BakeTargetSpace::ObjectSpace, BakeTargetSpace::TangentSpace);
        assert_ne!(BakeTargetSpace::TangentSpace, BakeTargetSpace::WorldSpace);
    }

    #[test]
    fn test_normal_baking_modes() {
        assert_ne!(NormalBakingMode::HighPolyNormal, NormalBakingMode::CavityDetail);
        assert_ne!(NormalBakingMode::SurfaceNormal, NormalBakingMode::CustomNormal);
    }

    #[test]
    fn test_deterministic_normal_baking() {
        let mut baker1 = TextureBaker::new(64);
        baker1.set_normal_mode(NormalBakingMode::SurfaceNormal);
        let name1 = baker1.bake_normal_map(BakeTargetSpace::TangentSpace);
        let texture1 = baker1.get_baked(&name1).unwrap();
        let pixel1 = texture1.get_pixel(10, 10).unwrap();

        let mut baker2 = TextureBaker::new(64);
        baker2.set_normal_mode(NormalBakingMode::SurfaceNormal);
        let name2 = baker2.bake_normal_map(BakeTargetSpace::TangentSpace);
        let texture2 = baker2.get_baked(&name2).unwrap();
        let pixel2 = texture2.get_pixel(10, 10).unwrap();

        assert!((pixel1.x - pixel2.x).abs() < 0.001);
        assert!((pixel1.y - pixel2.y).abs() < 0.001);
        assert!((pixel1.z - pixel2.z).abs() < 0.001);
    }

    #[test]
    fn test_bake_target_as_str() {
        assert_eq!(BakeTarget::NormalMap.as_str(), "normal");
        assert_eq!(BakeTarget::AmbientOcclusion.as_str(), "ao");
        assert_eq!(BakeTarget::HeightMap.as_str(), "height");
        assert_eq!(BakeTarget::Metallic.as_str(), "metallic");
        assert_eq!(BakeTarget::Custom("custom".to_string()).as_str(), "custom");
    }

    #[test]
    fn test_set_normal_mode() {
        let mut baker = TextureBaker::new(64);
        baker.set_normal_mode(NormalBakingMode::CavityDetail);
        assert_eq!(baker.normal_mode, NormalBakingMode::CavityDetail);
    }

    #[test]
    fn test_set_padding() {
        let mut baker = TextureBaker::new(64);
        baker.set_padding(4);
        assert_eq!(baker.padding, 4);
    }

    #[test]
    fn test_deterministic_height_baking() {
        let mut baker1 = TextureBaker::new(64);
        let name1 = baker1.bake_height_map();
        let texture1 = baker1.get_baked(&name1).unwrap();

        let mut baker2 = TextureBaker::new(64);
        let name2 = baker2.bake_height_map();
        let texture2 = baker2.get_baked(&name2).unwrap();

        for i in 0..texture1.data.len() {
            assert!((texture1.data[i].x - texture2.data[i].x).abs() < 0.001);
        }
    }
}
