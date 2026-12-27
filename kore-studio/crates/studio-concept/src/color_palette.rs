use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// RGB color representation
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RGBColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RGBColor {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let hex = hex.trim_start_matches('#');
        if hex.len() != 6 {
            return None;
        }

        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;

        Some(Self { r, g, b })
    }

    pub fn to_hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn to_rgb_normalized(&self) -> (f32, f32, f32) {
        (self.r as f32 / 255.0, self.g as f32 / 255.0, self.b as f32 / 255.0)
    }

    pub fn brightness(&self) -> f32 {
        ((self.r as f32 * 299.0) + (self.g as f32 * 587.0) + (self.b as f32 * 114.0)) / 255000.0
    }

    pub fn distance(&self, other: &RGBColor) -> f32 {
        let dr = (self.r as i32 - other.r as i32) as f32;
        let dg = (self.g as i32 - other.g as i32) as f32;
        let db = (self.b as i32 - other.b as i32) as f32;
        (dr * dr + dg * dg + db * db).sqrt()
    }

    pub fn complement(&self) -> Self {
        let (h, s, v) = self.to_hsv();
        let complement_h = (h + 180.0) % 360.0;
        Self::from_hsv(complement_h, s, v)
    }

    pub fn to_hsv(&self) -> (f32, f32, f32) {
        let (r, g, b) = self.to_rgb_normalized();
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        let h = if delta < 0.0001 {
            0.0
        } else if max == r {
            ((g - b) / delta % 6.0) * 60.0
        } else if max == g {
            ((b - r) / delta + 2.0) * 60.0
        } else {
            ((r - g) / delta + 4.0) * 60.0
        };

        let h = if h < 0.0 { h + 360.0 } else { h };

        let s = if max < 0.0001 { 0.0 } else { delta / max };
        let v = max;

        (h, s, v)
    }

    pub fn from_hsv(h: f32, s: f32, v: f32) -> Self {
        let c = v * s;
        let hp = h / 60.0;
        let x = c * (1.0 - ((hp % 2.0) - 1.0).abs());

        let (r, g, b) = if hp < 1.0 {
            (c, x, 0.0)
        } else if hp < 2.0 {
            (x, c, 0.0)
        } else if hp < 3.0 {
            (0.0, c, x)
        } else if hp < 4.0 {
            (0.0, x, c)
        } else if hp < 5.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };

        let m = v - c;
        Self {
            r: ((r + m) * 255.0) as u8,
            g: ((g + m) * 255.0) as u8,
            b: ((b + m) * 255.0) as u8,
        }
    }
}

impl Default for RGBColor {
    fn default() -> Self {
        Self::new(0, 0, 0)
    }
}

/// Color harmony types
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HarmonyType {
    Monochromatic,
    Analogous,
    Complementary,
    Triadic,
    Tetradic,
    SplitComplementary,
}

/// A color palette containing multiple colors
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Palette {
    pub name: String,
    pub colors: Vec<RGBColor>,
    pub harmony_type: Option<HarmonyType>,
    pub tags: Vec<String>,
}

impl Palette {
    pub fn new(name: String) -> Self {
        Self {
            name,
            colors: Vec::new(),
            harmony_type: None,
            tags: Vec::new(),
        }
    }

    pub fn add_color(&mut self, color: RGBColor) {
        self.colors.push(color);
    }

    pub fn remove_color(&mut self, index: usize) -> Option<RGBColor> {
        if index < self.colors.len() {
            Some(self.colors.remove(index))
        } else {
            None
        }
    }

    pub fn get_color(&self, index: usize) -> Option<&RGBColor> {
        self.colors.get(index)
    }

    pub fn color_count(&self) -> usize {
        self.colors.len()
    }

    pub fn add_tag(&mut self, tag: String) {
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
        }
    }

    pub fn remove_tag(&mut self, tag: &str) {
        self.tags.retain(|t| t != tag);
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.contains(&tag.to_string())
    }

    pub fn sort_by_brightness(&mut self) {
        self.colors.sort_by(|a, b| {
            a.brightness()
                .partial_cmp(&b.brightness())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    pub fn get_dominant_color(&self) -> Option<&RGBColor> {
        self.colors.first()
    }
}

impl Default for Palette {
    fn default() -> Self {
        Self::new("Default".to_string())
    }
}

/// Palette manager for handling multiple palettes
pub struct PaletteManager {
    palettes: HashMap<String, Palette>,
    current_palette: Option<String>,
}

impl PaletteManager {
    pub fn new() -> Self {
        Self {
            palettes: HashMap::new(),
            current_palette: None,
        }
    }

    pub fn create_palette(&mut self, name: String) -> Palette {
        let palette = Palette::new(name.clone());
        self.palettes.insert(name.clone(), palette.clone());
        if self.current_palette.is_none() {
            self.current_palette = Some(name);
        }
        palette
    }

    pub fn get_palette(&self, name: &str) -> Option<&Palette> {
        self.palettes.get(name)
    }

    pub fn get_palette_mut(&mut self, name: &str) -> Option<&mut Palette> {
        self.palettes.get_mut(name)
    }

    pub fn delete_palette(&mut self, name: &str) -> bool {
        if self.palettes.remove(name).is_some() {
            if self.current_palette.as_deref() == Some(name) {
                self.current_palette = self.palettes.keys().next().cloned();
            }
            true
        } else {
            false
        }
    }

    pub fn set_current_palette(&mut self, name: String) -> bool {
        if self.palettes.contains_key(&name) {
            self.current_palette = Some(name);
            true
        } else {
            false
        }
    }

    pub fn get_current_palette(&self) -> Option<&Palette> {
        self.current_palette
            .as_ref()
            .and_then(|name| self.palettes.get(name))
    }

    pub fn get_current_palette_mut(&mut self) -> Option<&mut Palette> {
        let name = self.current_palette.clone()?;
        self.palettes.get_mut(&name)
    }

    pub fn palette_count(&self) -> usize {
        self.palettes.len()
    }

    pub fn list_palettes(&self) -> Vec<&str> {
        self.palettes.keys().map(|k| k.as_str()).collect()
    }
}

impl Default for PaletteManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Color harmony generator
pub struct HarmonyGenerator;

impl HarmonyGenerator {
    pub fn generate_monochromatic(base: RGBColor, count: usize) -> Vec<RGBColor> {
        let (h, s, _) = base.to_hsv();
        (0..count)
            .map(|i| {
                let v = (i as f32 + 1.0) / (count as f32 + 1.0);
                RGBColor::from_hsv(h, s, v)
            })
            .collect()
    }

    pub fn generate_analogous(base: RGBColor, _count: usize) -> Vec<RGBColor> {
        let (h, s, v) = base.to_hsv();
        vec![
            RGBColor::from_hsv((h - 30.0 + 360.0) % 360.0, s, v),
            base,
            RGBColor::from_hsv((h + 30.0) % 360.0, s, v),
        ]
    }

    pub fn generate_complementary(base: RGBColor) -> Vec<RGBColor> {
        vec![base, base.complement()]
    }

    pub fn generate_triadic(base: RGBColor) -> Vec<RGBColor> {
        let (h, s, v) = base.to_hsv();
        vec![
            base,
            RGBColor::from_hsv((h + 120.0) % 360.0, s, v),
            RGBColor::from_hsv((h + 240.0) % 360.0, s, v),
        ]
    }

    pub fn generate_tetradic(base: RGBColor) -> Vec<RGBColor> {
        let (h, s, v) = base.to_hsv();
        vec![
            base,
            RGBColor::from_hsv((h + 90.0) % 360.0, s, v),
            RGBColor::from_hsv((h + 180.0) % 360.0, s, v),
            RGBColor::from_hsv((h + 270.0) % 360.0, s, v),
        ]
    }

    pub fn generate_split_complementary(base: RGBColor) -> Vec<RGBColor> {
        let (h, s, v) = base.to_hsv();
        vec![
            base,
            RGBColor::from_hsv((h + 150.0) % 360.0, s, v),
            RGBColor::from_hsv((h + 210.0) % 360.0, s, v),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rgb_color_creation() {
        let color = RGBColor::new(255, 128, 0);
        assert_eq!(color.r, 255);
        assert_eq!(color.g, 128);
        assert_eq!(color.b, 0);
    }

    #[test]
    fn test_rgb_color_from_hex() {
        let color = RGBColor::from_hex("#FF8000").unwrap();
        assert_eq!(color.r, 255);
        assert_eq!(color.g, 128);
        assert_eq!(color.b, 0);
    }

    #[test]
    fn test_rgb_color_to_hex() {
        let color = RGBColor::new(255, 128, 0);
        assert_eq!(color.to_hex(), "#ff8000");
    }

    #[test]
    fn test_rgb_color_brightness() {
        let white = RGBColor::new(255, 255, 255);
        let black = RGBColor::new(0, 0, 0);

        assert!(white.brightness() > black.brightness());
    }

    #[test]
    fn test_rgb_color_distance() {
        let color1 = RGBColor::new(0, 0, 0);
        let color2 = RGBColor::new(255, 0, 0);

        let distance = color1.distance(&color2);
        assert!((distance - 255.0).abs() < 0.1);
    }

    #[test]
    fn test_rgb_color_complement() {
        let color = RGBColor::new(255, 0, 0);
        let complement = color.complement();

        let orig_hsv = color.to_hsv();
        let comp_hsv = complement.to_hsv();

        let hue_diff = (orig_hsv.0 - comp_hsv.0).abs();
        assert!((hue_diff - 180.0).abs() < 1.0);
    }

    #[test]
    fn test_rgb_color_hsv_conversion() {
        let color = RGBColor::new(255, 0, 0);
        let (h, s, v) = color.to_hsv();

        assert!((h - 0.0).abs() < 1.0);
        assert!((s - 1.0).abs() < 0.01);
        assert!((v - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_rgb_color_hsv_roundtrip() {
        let color = RGBColor::new(100, 150, 200);
        let (h, s, v) = color.to_hsv();
        let converted = RGBColor::from_hsv(h, s, v);

        assert_eq!(color.r, converted.r);
        assert_eq!(color.g, converted.g);
        assert_eq!(color.b, converted.b);
    }

    #[test]
    fn test_palette_creation() {
        let palette = Palette::new("Test".to_string());
        assert_eq!(palette.name, "Test");
        assert_eq!(palette.color_count(), 0);
    }

    #[test]
    fn test_palette_add_color() {
        let mut palette = Palette::new("Test".to_string());
        let color = RGBColor::new(255, 0, 0);

        palette.add_color(color);
        assert_eq!(palette.color_count(), 1);
        assert_eq!(*palette.get_color(0).unwrap(), color);
    }

    #[test]
    fn test_palette_remove_color() {
        let mut palette = Palette::new("Test".to_string());
        palette.add_color(RGBColor::new(255, 0, 0));
        palette.add_color(RGBColor::new(0, 255, 0));

        let removed = palette.remove_color(0);
        assert!(removed.is_some());
        assert_eq!(palette.color_count(), 1);
    }

    #[test]
    fn test_palette_add_tag() {
        let mut palette = Palette::new("Test".to_string());
        palette.add_tag("warm".to_string());

        assert!(palette.has_tag("warm"));
        assert_eq!(palette.tags.len(), 1);
    }

    #[test]
    fn test_palette_remove_tag() {
        let mut palette = Palette::new("Test".to_string());
        palette.add_tag("warm".to_string());
        palette.remove_tag("warm");

        assert!(!palette.has_tag("warm"));
    }

    #[test]
    fn test_palette_manager_creation() {
        let manager = PaletteManager::new();
        assert_eq!(manager.palette_count(), 0);
    }

    #[test]
    fn test_palette_manager_create_palette() {
        let mut manager = PaletteManager::new();
        manager.create_palette("Test".to_string());

        assert_eq!(manager.palette_count(), 1);
        assert!(manager.get_palette("Test").is_some());
    }

    #[test]
    fn test_palette_manager_set_current() {
        let mut manager = PaletteManager::new();
        manager.create_palette("Test1".to_string());
        manager.create_palette("Test2".to_string());

        assert!(manager.set_current_palette("Test2".to_string()));
        assert_eq!(manager.get_current_palette().unwrap().name, "Test2");
    }

    #[test]
    fn test_harmony_generator_monochromatic() {
        let base = RGBColor::new(255, 0, 0);
        let harmony = HarmonyGenerator::generate_monochromatic(base, 5);

        assert_eq!(harmony.len(), 5);
    }

    #[test]
    fn test_harmony_generator_complementary() {
        let base = RGBColor::new(255, 0, 0);
        let harmony = HarmonyGenerator::generate_complementary(base);

        assert_eq!(harmony.len(), 2);
        assert_eq!(harmony[0], base);
    }

    #[test]
    fn test_harmony_generator_triadic() {
        let base = RGBColor::new(255, 0, 0);
        let harmony = HarmonyGenerator::generate_triadic(base);

        assert_eq!(harmony.len(), 3);
    }

    #[test]
    fn test_harmony_generator_tetradic() {
        let base = RGBColor::new(255, 0, 0);
        let harmony = HarmonyGenerator::generate_tetradic(base);

        assert_eq!(harmony.len(), 4);
    }

    #[test]
    fn test_harmony_generator_split_complementary() {
        let base = RGBColor::new(255, 0, 0);
        let harmony = HarmonyGenerator::generate_split_complementary(base);

        assert_eq!(harmony.len(), 3);
    }
}
