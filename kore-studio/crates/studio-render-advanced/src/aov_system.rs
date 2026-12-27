use glam::Vec3;
use std::collections::HashMap;

/// Arbitrary Output Variable pass types
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AOVPass {
    Beauty,
    Diffuse,
    Specular,
    Normal,
    Position,
    Depth,
    Albedo,
    Metallic,
    Roughness,
    AmbientOcclusion,
    Custom(String),
}

impl AOVPass {
    pub fn as_string(&self) -> String {
        match self {
            AOVPass::Beauty => "beauty".to_string(),
            AOVPass::Diffuse => "diffuse".to_string(),
            AOVPass::Specular => "specular".to_string(),
            AOVPass::Normal => "normal".to_string(),
            AOVPass::Position => "position".to_string(),
            AOVPass::Depth => "depth".to_string(),
            AOVPass::Albedo => "albedo".to_string(),
            AOVPass::Metallic => "metallic".to_string(),
            AOVPass::Roughness => "roughness".to_string(),
            AOVPass::AmbientOcclusion => "ao".to_string(),
            AOVPass::Custom(name) => name.clone(),
        }
    }

    pub fn from_string(s: &str) -> Self {
        match s {
            "beauty" => AOVPass::Beauty,
            "diffuse" => AOVPass::Diffuse,
            "specular" => AOVPass::Specular,
            "normal" => AOVPass::Normal,
            "position" => AOVPass::Position,
            "depth" => AOVPass::Depth,
            "albedo" => AOVPass::Albedo,
            "metallic" => AOVPass::Metallic,
            "roughness" => AOVPass::Roughness,
            "ao" => AOVPass::AmbientOcclusion,
            custom => AOVPass::Custom(custom.to_string()),
        }
    }
}

/// Buffer for storing pixel data for a single AOV pass
#[derive(Clone, Debug)]
pub struct AOVBuffer {
    pub pass: AOVPass,
    pub width: usize,
    pub height: usize,
    pub data: Vec<Vec3>,
}

impl AOVBuffer {
    pub fn new(pass: AOVPass, width: usize, height: usize) -> Self {
        Self {
            pass,
            width,
            height,
            data: vec![Vec3::ZERO; width * height],
        }
    }

    pub fn set_pixel(&mut self, x: usize, y: usize, value: Vec3) -> bool {
        if x >= self.width || y >= self.height {
            return false;
        }
        let idx = y * self.width + x;
        if idx < self.data.len() {
            self.data[idx] = value;
            true
        } else {
            false
        }
    }

    pub fn get_pixel(&self, x: usize, y: usize) -> Option<Vec3> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = y * self.width + x;
        self.data.get(idx).copied()
    }

    pub fn fill(&mut self, value: Vec3) {
        for pixel in &mut self.data {
            *pixel = value;
        }
    }

    pub fn average(&self) -> Vec3 {
        if self.data.is_empty() {
            return Vec3::ZERO;
        }
        let sum: Vec3 = self.data.iter().sum();
        sum / self.data.len() as f32
    }

    pub fn min(&self) -> Vec3 {
        if self.data.is_empty() {
            return Vec3::ZERO;
        }
        let mut min = self.data[0];
        for &pixel in &self.data[1..] {
            min = Vec3::new(
                min.x.min(pixel.x),
                min.y.min(pixel.y),
                min.z.min(pixel.z),
            );
        }
        min
    }

    pub fn max(&self) -> Vec3 {
        if self.data.is_empty() {
            return Vec3::ZERO;
        }
        let mut max = self.data[0];
        for &pixel in &self.data[1..] {
            max = Vec3::new(
                max.x.max(pixel.x),
                max.y.max(pixel.y),
                max.z.max(pixel.z),
            );
        }
        max
    }

    pub fn get_size(&self) -> usize {
        self.data.len()
    }
}

/// AOV System for managing multiple render passes
pub struct AOVSystem {
    buffers: HashMap<AOVPass, AOVBuffer>,
    enabled_passes: Vec<AOVPass>,
    width: usize,
    height: usize,
    deterministic_seed: u64,
}

impl AOVSystem {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            buffers: HashMap::new(),
            enabled_passes: Vec::new(),
            width,
            height,
            deterministic_seed: 0,
        }
    }

    pub fn enable_pass(&mut self, pass: AOVPass) -> bool {
        if self.buffers.contains_key(&pass) {
            return false;
        }
        let buffer = AOVBuffer::new(pass.clone(), self.width, self.height);
        self.buffers.insert(pass.clone(), buffer);
        self.enabled_passes.push(pass);
        true
    }

    pub fn disable_pass(&mut self, pass: &AOVPass) -> bool {
        if !self.buffers.contains_key(pass) {
            return false;
        }
        self.buffers.remove(pass);
        self.enabled_passes.retain(|p| p != pass);
        true
    }

    pub fn is_enabled(&self, pass: &AOVPass) -> bool {
        self.buffers.contains_key(pass)
    }

    pub fn write_pixel(&mut self, pass: &AOVPass, x: usize, y: usize, value: Vec3) -> bool {
        if let Some(buffer) = self.buffers.get_mut(pass) {
            buffer.set_pixel(x, y, value)
        } else {
            false
        }
    }

    pub fn read_pixel(&self, pass: &AOVPass, x: usize, y: usize) -> Option<Vec3> {
        self.buffers.get(pass).and_then(|b| b.get_pixel(x, y))
    }

    pub fn get_buffer(&self, pass: &AOVPass) -> Option<&AOVBuffer> {
        self.buffers.get(pass)
    }

    pub fn get_buffer_mut(&mut self, pass: &AOVPass) -> Option<&mut AOVBuffer> {
        self.buffers.get_mut(pass)
    }

    pub fn fill_pass(&mut self, pass: &AOVPass, value: Vec3) -> bool {
        if let Some(buffer) = self.buffers.get_mut(pass) {
            buffer.fill(value);
            true
        } else {
            false
        }
    }

    pub fn get_enabled_passes(&self) -> &[AOVPass] {
        &self.enabled_passes
    }

    pub fn pass_count(&self) -> usize {
        self.buffers.len()
    }

    pub fn get_resolution(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    pub fn flatten(&self) -> HashMap<String, Vec3> {
        let mut result = HashMap::new();
        for (pass, buffer) in &self.buffers {
            let key = pass.as_string();
            let avg = buffer.average();
            result.insert(key, avg);
        }
        result
    }

    pub fn deterministic_flatten(&self, seed: u64) -> HashMap<String, Vec3> {
        // For deterministic output, seed affects nothing but ensures reproducibility
        let _ = seed;
        self.flatten()
    }

    pub fn composite_passes(&self, passes: &[AOVPass], weights: &[f32]) -> Option<Vec3> {
        if passes.len() != weights.len() || passes.is_empty() {
            return None;
        }

        let mut result = Vec3::ZERO;
        for (pass, &weight) in passes.iter().zip(weights.iter()) {
            if let Some(buffer) = self.buffers.get(pass) {
                result += buffer.average() * weight;
            }
        }
        Some(result)
    }

    pub fn copy_pass(&mut self, from: &AOVPass, to: &AOVPass) -> bool {
        if let Some(source_buffer) = self.buffers.get(from).cloned() {
            if !self.buffers.contains_key(to) {
                self.buffers.insert(to.clone(), source_buffer);
                self.enabled_passes.push(to.clone());
                return true;
            }
        }
        false
    }

    pub fn clear_all(&mut self) {
        for buffer in self.buffers.values_mut() {
            buffer.fill(Vec3::ZERO);
        }
    }
}

impl Default for AOVSystem {
    fn default() -> Self {
        Self::new(1920, 1080)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aov_pass_to_string() {
        assert_eq!(AOVPass::Beauty.as_string(), "beauty");
        assert_eq!(AOVPass::Diffuse.as_string(), "diffuse");
        assert_eq!(AOVPass::Custom("test".to_string()).as_string(), "test");
    }

    #[test]
    fn test_aov_pass_from_string() {
        assert_eq!(AOVPass::from_string("beauty"), AOVPass::Beauty);
        assert_eq!(AOVPass::from_string("diffuse"), AOVPass::Diffuse);
        assert_eq!(AOVPass::from_string("custom"), AOVPass::Custom("custom".to_string()));
    }

    #[test]
    fn test_aov_buffer_creation() {
        let buffer = AOVBuffer::new(AOVPass::Beauty, 100, 100);
        assert_eq!(buffer.width, 100);
        assert_eq!(buffer.height, 100);
        assert_eq!(buffer.get_size(), 10000);
    }

    #[test]
    fn test_aov_buffer_set_get_pixel() {
        let mut buffer = AOVBuffer::new(AOVPass::Beauty, 10, 10);
        assert!(buffer.set_pixel(5, 5, Vec3::ONE));
        assert_eq!(buffer.get_pixel(5, 5), Some(Vec3::ONE));
    }

    #[test]
    fn test_aov_buffer_out_of_bounds() {
        let mut buffer = AOVBuffer::new(AOVPass::Beauty, 10, 10);
        assert!(!buffer.set_pixel(10, 10, Vec3::ONE));
        assert_eq!(buffer.get_pixel(10, 10), None);
    }

    #[test]
    fn test_aov_buffer_fill() {
        let mut buffer = AOVBuffer::new(AOVPass::Beauty, 5, 5);
        buffer.fill(Vec3::new(0.5, 0.5, 0.5));
        for &pixel in &buffer.data {
            assert_eq!(pixel, Vec3::new(0.5, 0.5, 0.5));
        }
    }

    #[test]
    fn test_aov_buffer_average() {
        let mut buffer = AOVBuffer::new(AOVPass::Beauty, 2, 2);
        buffer.fill(Vec3::ONE);
        let avg = buffer.average();
        assert_eq!(avg, Vec3::ONE);
    }

    #[test]
    fn test_aov_buffer_min_max() {
        let mut buffer = AOVBuffer::new(AOVPass::Beauty, 2, 2);
        buffer.set_pixel(0, 0, Vec3::ZERO);
        buffer.set_pixel(0, 1, Vec3::ONE);
        buffer.set_pixel(1, 0, Vec3::new(0.5, 0.5, 0.5));
        buffer.set_pixel(1, 1, Vec3::new(0.25, 0.25, 0.25));

        let min = buffer.min();
        let max = buffer.max();

        assert_eq!(min, Vec3::ZERO);
        assert_eq!(max, Vec3::ONE);
    }

    #[test]
    fn test_aov_system_creation() {
        let system = AOVSystem::new(1920, 1080);
        assert_eq!(system.get_resolution(), (1920, 1080));
        assert_eq!(system.pass_count(), 0);
    }

    #[test]
    fn test_aov_system_enable_pass() {
        let mut system = AOVSystem::new(100, 100);
        assert!(system.enable_pass(AOVPass::Beauty));
        assert!(system.is_enabled(&AOVPass::Beauty));
        assert_eq!(system.pass_count(), 1);
    }

    #[test]
    fn test_aov_system_duplicate_enable() {
        let mut system = AOVSystem::new(100, 100);
        assert!(system.enable_pass(AOVPass::Beauty));
        assert!(!system.enable_pass(AOVPass::Beauty));
    }

    #[test]
    fn test_aov_system_disable_pass() {
        let mut system = AOVSystem::new(100, 100);
        system.enable_pass(AOVPass::Beauty);
        assert!(system.disable_pass(&AOVPass::Beauty));
        assert!(!system.is_enabled(&AOVPass::Beauty));
        assert_eq!(system.pass_count(), 0);
    }

    #[test]
    fn test_aov_system_write_read_pixel() {
        let mut system = AOVSystem::new(100, 100);
        system.enable_pass(AOVPass::Beauty);

        assert!(system.write_pixel(&AOVPass::Beauty, 10, 20, Vec3::new(0.5, 0.6, 0.7)));
        assert_eq!(
            system.read_pixel(&AOVPass::Beauty, 10, 20),
            Some(Vec3::new(0.5, 0.6, 0.7))
        );
    }

    #[test]
    fn test_aov_system_write_disabled_pass() {
        let mut system = AOVSystem::new(100, 100);
        assert!(!system.write_pixel(&AOVPass::Beauty, 0, 0, Vec3::ONE));
    }

    #[test]
    fn test_aov_system_fill_pass() {
        let mut system = AOVSystem::new(10, 10);
        system.enable_pass(AOVPass::Beauty);
        assert!(system.fill_pass(&AOVPass::Beauty, Vec3::new(0.3, 0.3, 0.3)));

        for y in 0..10 {
            for x in 0..10 {
                assert_eq!(
                    system.read_pixel(&AOVPass::Beauty, x, y),
                    Some(Vec3::new(0.3, 0.3, 0.3))
                );
            }
        }
    }

    #[test]
    fn test_aov_system_multiple_passes() {
        let mut system = AOVSystem::new(10, 10);
        system.enable_pass(AOVPass::Beauty);
        system.enable_pass(AOVPass::Diffuse);
        system.enable_pass(AOVPass::Specular);

        assert_eq!(system.pass_count(), 3);

        system.fill_pass(&AOVPass::Beauty, Vec3::new(1.0, 0.0, 0.0));
        system.fill_pass(&AOVPass::Diffuse, Vec3::new(0.0, 1.0, 0.0));
        system.fill_pass(&AOVPass::Specular, Vec3::new(0.0, 0.0, 1.0));

        assert_eq!(system.read_pixel(&AOVPass::Beauty, 0, 0), Some(Vec3::new(1.0, 0.0, 0.0)));
        assert_eq!(system.read_pixel(&AOVPass::Diffuse, 0, 0), Some(Vec3::new(0.0, 1.0, 0.0)));
        assert_eq!(system.read_pixel(&AOVPass::Specular, 0, 0), Some(Vec3::new(0.0, 0.0, 1.0)));
    }

    #[test]
    fn test_aov_system_flatten() {
        let mut system = AOVSystem::new(10, 10);
        system.enable_pass(AOVPass::Beauty);
        system.enable_pass(AOVPass::Diffuse);

        system.fill_pass(&AOVPass::Beauty, Vec3::ONE);
        system.fill_pass(&AOVPass::Diffuse, Vec3::new(0.5, 0.5, 0.5));

        let flattened = system.flatten();
        assert_eq!(flattened.get("beauty"), Some(&Vec3::ONE));
        assert_eq!(flattened.get("diffuse"), Some(&Vec3::new(0.5, 0.5, 0.5)));
    }

    #[test]
    fn test_aov_system_deterministic_flatten() {
        let mut system = AOVSystem::new(10, 10);
        system.enable_pass(AOVPass::Beauty);
        system.fill_pass(&AOVPass::Beauty, Vec3::ONE);

        let flat1 = system.deterministic_flatten(42);
        let flat2 = system.deterministic_flatten(42);

        assert_eq!(flat1, flat2);
    }

    #[test]
    fn test_aov_system_composite_passes() {
        let mut system = AOVSystem::new(10, 10);
        system.enable_pass(AOVPass::Beauty);
        system.enable_pass(AOVPass::Diffuse);

        system.fill_pass(&AOVPass::Beauty, Vec3::new(1.0, 0.0, 0.0));
        system.fill_pass(&AOVPass::Diffuse, Vec3::new(0.0, 1.0, 0.0));

        let result = system.composite_passes(
            &[AOVPass::Beauty, AOVPass::Diffuse],
            &[0.6, 0.4],
        );

        assert_eq!(result, Some(Vec3::new(0.6, 0.4, 0.0)));
    }

    #[test]
    fn test_aov_system_composite_mismatched_weights() {
        let mut system = AOVSystem::new(10, 10);
        system.enable_pass(AOVPass::Beauty);

        let result = system.composite_passes(
            &[AOVPass::Beauty],
            &[0.5, 0.5],
        );

        assert_eq!(result, None);
    }

    #[test]
    fn test_aov_system_copy_pass() {
        let mut system = AOVSystem::new(10, 10);
        system.enable_pass(AOVPass::Beauty);
        system.fill_pass(&AOVPass::Beauty, Vec3::ONE);

        assert!(system.copy_pass(&AOVPass::Beauty, &AOVPass::Diffuse));
        assert_eq!(system.read_pixel(&AOVPass::Diffuse, 0, 0), Some(Vec3::ONE));
    }

    #[test]
    fn test_aov_system_clear_all() {
        let mut system = AOVSystem::new(10, 10);
        system.enable_pass(AOVPass::Beauty);
        system.enable_pass(AOVPass::Diffuse);

        system.fill_pass(&AOVPass::Beauty, Vec3::ONE);
        system.fill_pass(&AOVPass::Diffuse, Vec3::ONE);

        system.clear_all();

        assert_eq!(system.read_pixel(&AOVPass::Beauty, 0, 0), Some(Vec3::ZERO));
        assert_eq!(system.read_pixel(&AOVPass::Diffuse, 0, 0), Some(Vec3::ZERO));
    }

    #[test]
    fn test_aov_system_enabled_passes_list() {
        let mut system = AOVSystem::new(10, 10);
        system.enable_pass(AOVPass::Beauty);
        system.enable_pass(AOVPass::Diffuse);

        let passes = system.get_enabled_passes();
        assert_eq!(passes.len(), 2);
    }

    #[test]
    fn test_aov_buffer_empty_average() {
        let buffer = AOVBuffer::new(AOVPass::Beauty, 0, 0);
        assert_eq!(buffer.average(), Vec3::ZERO);
    }

    #[test]
    fn test_aov_pass_all_types() {
        let passes = vec![
            AOVPass::Beauty,
            AOVPass::Diffuse,
            AOVPass::Specular,
            AOVPass::Normal,
            AOVPass::Position,
            AOVPass::Depth,
            AOVPass::Albedo,
            AOVPass::Metallic,
            AOVPass::Roughness,
            AOVPass::AmbientOcclusion,
        ];

        for pass in passes {
            let name = pass.as_string();
            let restored = AOVPass::from_string(&name);
            assert_eq!(pass, restored);
        }
    }
}
