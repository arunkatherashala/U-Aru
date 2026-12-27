use glam::Vec3;
use std::collections::HashMap;

/// Hair guide curve for styling
#[derive(Clone, Debug)]
pub struct HairGuide {
    pub id: usize,
    pub control_points: Vec<Vec3>,
    pub interpolated_points: Vec<Vec3>,
    pub segments: usize,
}

impl HairGuide {
    pub fn new(id: usize) -> Self {
        Self {
            id,
            control_points: Vec::new(),
            interpolated_points: Vec::new(),
            segments: 10,
        }
    }

    pub fn add_control_point(&mut self, point: Vec3) {
        self.control_points.push(point);
    }

    pub fn set_segments(&mut self, segments: usize) {
        self.segments = segments.max(1);
    }

    pub fn get_control_point_count(&self) -> usize {
        self.control_points.len()
    }

    pub fn get_control_point(&self, index: usize) -> Option<Vec3> {
        self.control_points.get(index).copied()
    }

    pub fn catmull_rom_interpolate(&self) -> Vec<Vec3> {
        if self.control_points.len() < 2 {
            return self.control_points.clone();
        }

        let mut result = Vec::new();
        let n = self.control_points.len();

        for i in 0..n - 1 {
            let p0 = if i == 0 {
                self.control_points[0]
            } else {
                self.control_points[i - 1]
            };
            let p1 = self.control_points[i];
            let p2 = self.control_points[i + 1];
            let p3 = if i + 2 < n {
                self.control_points[i + 2]
            } else {
                self.control_points[n - 1]
            };

            for j in 0..=self.segments {
                let t = j as f32 / self.segments as f32;
                let t2 = t * t;
                let t3 = t2 * t;

                let mt = 1.0 - t;
                let mt2 = mt * mt;
                let mt3 = mt2 * mt;

                let point = 0.5
                    * (2.0 * p1
                        + (-p0 + p2) * t
                        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3);

                result.push(point);
            }
        }

        result
    }

    pub fn linear_interpolate(&self) -> Vec<Vec3> {
        if self.control_points.len() < 2 {
            return self.control_points.clone();
        }

        let mut result = Vec::new();
        let n = self.control_points.len();

        for i in 0..n - 1 {
            let p1 = self.control_points[i];
            let p2 = self.control_points[i + 1];

            for j in 0..=self.segments {
                let t = j as f32 / self.segments as f32;
                let point = p1.lerp(p2, t);
                result.push(point);
            }
        }

        result
    }

    pub fn hermite_interpolate(&self, tangents: &[Vec3]) -> Vec<Vec3> {
        if self.control_points.len() < 2 || tangents.len() < self.control_points.len() {
            return self.control_points.clone();
        }

        let mut result = Vec::new();
        let n = self.control_points.len();

        for i in 0..n - 1 {
            let p1 = self.control_points[i];
            let p2 = self.control_points[i + 1];
            let t1 = tangents[i];
            let t2 = tangents[i + 1];

            for j in 0..=self.segments {
                let t = j as f32 / self.segments as f32;
                let t2 = t * t;
                let t3 = t2 * t;

                let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
                let h10 = t3 - 2.0 * t2 + t;
                let h01 = -2.0 * t3 + 3.0 * t2;
                let h11 = t3 - t2;

                let point = h00 * p1 + h10 * t1 + h01 * p2 + h11 * t2;
                result.push(point);
            }
        }

        result
    }

    pub fn get_curve_length(&self) -> f32 {
        let interpolated = self.catmull_rom_interpolate();
        let mut length = 0.0;
        for i in 0..interpolated.len() - 1 {
            length += (interpolated[i + 1] - interpolated[i]).length();
        }
        length
    }
}

/// Hair interpolation mode
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InterpolationMode {
    Linear,
    CatmullRom,
    Hermite,
}

/// Hair style configuration
#[derive(Clone, Debug)]
pub struct HairStyle {
    pub name: String,
    pub guide_influences: HashMap<usize, f32>,
    pub curl_amount: f32,
    pub volume: f32,
    pub interpolation_mode: InterpolationMode,
    pub segments_per_guide: usize,
}

impl HairStyle {
    pub fn new(name: String) -> Self {
        Self {
            name,
            guide_influences: HashMap::new(),
            curl_amount: 0.0,
            volume: 1.0,
            interpolation_mode: InterpolationMode::CatmullRom,
            segments_per_guide: 10,
        }
    }

    pub fn add_guide_influence(&mut self, guide_id: usize, influence: f32) {
        self.guide_influences.insert(guide_id, influence.clamp(0.0, 1.0));
    }

    pub fn set_curl(&mut self, amount: f32) {
        self.curl_amount = amount.clamp(0.0, 1.0);
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.1, 3.0);
    }

    pub fn set_interpolation(&mut self, mode: InterpolationMode) {
        self.interpolation_mode = mode;
    }

    pub fn get_influence_count(&self) -> usize {
        self.guide_influences.len()
    }

    pub fn apply_curl(&self, points: &mut [Vec3]) {
        if self.curl_amount <= 0.0 {
            return;
        }

        for (i, point) in points.iter_mut().enumerate() {
            let progress = (i as f32) / (points.len() as f32);
            let angle = progress * std::f32::consts::PI * 2.0 * self.curl_amount;
            let offset = Vec3::new(
                angle.cos() * self.curl_amount * 0.1,
                0.0,
                angle.sin() * self.curl_amount * 0.1,
            );
            *point += offset;
        }
    }

    pub fn apply_volume(&self, points: &mut [Vec3], center: Vec3) {
        if (self.volume - 1.0).abs() < 0.001 {
            return;
        }

        for point in points.iter_mut() {
            let direction = (*point - center).normalize();
            *point = center + direction * ((*point - center).length() * self.volume);
        }
    }
}

impl Default for HairStyle {
    fn default() -> Self {
        Self::new("Default".to_string())
    }
}

/// Hair interpolation system
pub struct HairInterpolation {
    pub guides: HashMap<usize, HairGuide>,
    pub styles: HashMap<usize, HairStyle>,
    pub next_guide_id: usize,
    pub next_style_id: usize,
}

impl HairInterpolation {
    pub fn new() -> Self {
        Self {
            guides: HashMap::new(),
            styles: HashMap::new(),
            next_guide_id: 0,
            next_style_id: 0,
        }
    }

    pub fn create_guide(&mut self) -> usize {
        let id = self.next_guide_id;
        self.next_guide_id += 1;
        self.guides.insert(id, HairGuide::new(id));
        id
    }

    pub fn get_guide(&self, id: usize) -> Option<&HairGuide> {
        self.guides.get(&id)
    }

    pub fn get_guide_mut(&mut self, id: usize) -> Option<&mut HairGuide> {
        self.guides.get_mut(&id)
    }

    pub fn remove_guide(&mut self, id: usize) -> bool {
        self.guides.remove(&id).is_some()
    }

    pub fn create_style(&mut self, name: String) -> usize {
        let id = self.next_style_id;
        self.next_style_id += 1;
        self.styles.insert(id, HairStyle::new(name));
        id
    }

    pub fn get_style(&self, id: usize) -> Option<&HairStyle> {
        self.styles.get(&id)
    }

    pub fn get_style_mut(&mut self, id: usize) -> Option<&mut HairStyle> {
        self.styles.get_mut(&id)
    }

    pub fn remove_style(&mut self, id: usize) -> bool {
        self.styles.remove(&id).is_some()
    }

    pub fn interpolate_guide(&self, guide_id: usize) -> Vec<Vec3> {
        if let Some(guide) = self.guides.get(&guide_id) {
            guide.catmull_rom_interpolate()
        } else {
            Vec::new()
        }
    }

    pub fn blend_guides(&self, guide_weights: &HashMap<usize, f32>) -> Vec<Vec3> {
        let mut blended_curves: HashMap<usize, Vec<Vec3>> = HashMap::new();
        let mut max_length = 0;

        for (guide_id, weight) in guide_weights {
            if *weight <= 0.0 {
                continue;
            }
            if let Some(guide) = self.guides.get(guide_id) {
                let curve = guide.catmull_rom_interpolate();
                max_length = max_length.max(curve.len());
                blended_curves.insert(*guide_id, curve);
            }
        }

        if blended_curves.is_empty() {
            return Vec::new();
        }

        let mut result = vec![Vec3::ZERO; max_length];
        let mut weight_sum = 0.0;

        for (guide_id, curve) in blended_curves {
            let weight = guide_weights[&guide_id];
            weight_sum += weight;

            for i in 0..curve.len().min(max_length) {
                result[i] += curve[i] * weight;
            }
        }

        if weight_sum > 0.0 {
            for point in &mut result {
                *point /= weight_sum;
            }
        }

        result
    }

    pub fn guide_count(&self) -> usize {
        self.guides.len()
    }

    pub fn style_count(&self) -> usize {
        self.styles.len()
    }
}

impl Default for HairInterpolation {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hair_guide_creation() {
        let guide = HairGuide::new(0);
        assert_eq!(guide.id, 0);
        assert_eq!(guide.get_control_point_count(), 0);
        assert_eq!(guide.segments, 10);
    }

    #[test]
    fn test_hair_guide_add_control_point() {
        let mut guide = HairGuide::new(0);
        guide.add_control_point(Vec3::ZERO);
        guide.add_control_point(Vec3::ONE);
        assert_eq!(guide.get_control_point_count(), 2);
        assert_eq!(guide.get_control_point(0), Some(Vec3::ZERO));
        assert_eq!(guide.get_control_point(1), Some(Vec3::ONE));
    }

    #[test]
    fn test_hair_guide_set_segments() {
        let mut guide = HairGuide::new(0);
        guide.set_segments(20);
        assert_eq!(guide.segments, 20);
        guide.set_segments(0);
        assert_eq!(guide.segments, 1);
    }

    #[test]
    fn test_hair_guide_catmull_rom_single_point() {
        let mut guide = HairGuide::new(0);
        guide.add_control_point(Vec3::ZERO);
        let interpolated = guide.catmull_rom_interpolate();
        assert_eq!(interpolated.len(), 1);
    }

    #[test]
    fn test_hair_guide_catmull_rom_two_points() {
        let mut guide = HairGuide::new(0);
        guide.add_control_point(Vec3::ZERO);
        guide.add_control_point(Vec3::new(1.0, 0.0, 0.0));
        let interpolated = guide.catmull_rom_interpolate();
        assert!(interpolated.len() > 2);
    }

    #[test]
    fn test_hair_guide_catmull_rom_multiple_points() {
        let mut guide = HairGuide::new(0);
        guide.add_control_point(Vec3::ZERO);
        guide.add_control_point(Vec3::new(1.0, 0.0, 0.0));
        guide.add_control_point(Vec3::new(2.0, 1.0, 0.0));
        guide.add_control_point(Vec3::new(3.0, 1.0, 0.0));
        let interpolated = guide.catmull_rom_interpolate();
        assert!(interpolated.len() > 10);
    }

    #[test]
    fn test_hair_guide_linear_interpolate() {
        let mut guide = HairGuide::new(0);
        guide.add_control_point(Vec3::ZERO);
        guide.add_control_point(Vec3::new(1.0, 0.0, 0.0));
        let interpolated = guide.linear_interpolate();
        assert!(interpolated.len() > 2);
        assert_eq!(interpolated.first().unwrap().x, 0.0);
        assert_eq!(interpolated.last().unwrap().x, 1.0);
    }

    #[test]
    fn test_hair_guide_hermite_interpolate() {
        let mut guide = HairGuide::new(0);
        guide.add_control_point(Vec3::ZERO);
        guide.add_control_point(Vec3::new(1.0, 0.0, 0.0));
        let tangents = vec![Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)];
        let interpolated = guide.hermite_interpolate(&tangents);
        assert!(interpolated.len() > 2);
    }

    #[test]
    fn test_hair_guide_get_curve_length() {
        let mut guide = HairGuide::new(0);
        guide.add_control_point(Vec3::ZERO);
        guide.add_control_point(Vec3::new(1.0, 0.0, 0.0));
        let length = guide.get_curve_length();
        assert!(length > 0.0);
    }

    #[test]
    fn test_hair_style_creation() {
        let style = HairStyle::new("TestStyle".to_string());
        assert_eq!(style.name, "TestStyle");
        assert_eq!(style.curl_amount, 0.0);
        assert_eq!(style.volume, 1.0);
        assert_eq!(style.interpolation_mode, InterpolationMode::CatmullRom);
    }

    #[test]
    fn test_hair_style_add_guide_influence() {
        let mut style = HairStyle::new("Test".to_string());
        style.add_guide_influence(0, 0.5);
        style.add_guide_influence(1, 1.5);
        assert_eq!(style.get_influence_count(), 2);
    }

    #[test]
    fn test_hair_style_set_curl() {
        let mut style = HairStyle::new("Test".to_string());
        style.set_curl(0.5);
        assert!((style.curl_amount - 0.5).abs() < 0.0001);
        style.set_curl(2.0);
        assert_eq!(style.curl_amount, 1.0);
    }

    #[test]
    fn test_hair_style_set_volume() {
        let mut style = HairStyle::new("Test".to_string());
        style.set_volume(2.0);
        assert_eq!(style.volume, 2.0);
        style.set_volume(0.0);
        assert_eq!(style.volume, 0.1);
    }

    #[test]
    fn test_hair_style_set_interpolation() {
        let mut style = HairStyle::new("Test".to_string());
        style.set_interpolation(InterpolationMode::Linear);
        assert_eq!(style.interpolation_mode, InterpolationMode::Linear);
    }

    #[test]
    fn test_hair_style_apply_curl() {
        let style = HairStyle::new("Test".to_string());
        let mut points = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0)];
        let original_points = points.clone();
        let mut style_with_curl = style.clone();
        style_with_curl.set_curl(0.5);
        style_with_curl.apply_curl(&mut points);
        assert_ne!(points, original_points);
    }

    #[test]
    fn test_hair_style_apply_volume() {
        let style = HairStyle::new("Test".to_string());
        let mut points = vec![Vec3::ONE, Vec3::new(2.0, 2.0, 2.0)];
        let original_points = points.clone();
        let mut style_with_volume = style.clone();
        style_with_volume.set_volume(2.0);
        style_with_volume.apply_volume(&mut points, Vec3::ZERO);
        assert_ne!(points, original_points);
    }

    #[test]
    fn test_hair_style_default() {
        let style = HairStyle::default();
        assert_eq!(style.name, "Default");
    }

    #[test]
    fn test_hair_interpolation_creation() {
        let interp = HairInterpolation::new();
        assert_eq!(interp.guide_count(), 0);
        assert_eq!(interp.style_count(), 0);
    }

    #[test]
    fn test_hair_interpolation_create_guide() {
        let mut interp = HairInterpolation::new();
        let id1 = interp.create_guide();
        let id2 = interp.create_guide();
        assert_eq!(interp.guide_count(), 2);
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_hair_interpolation_get_guide() {
        let mut interp = HairInterpolation::new();
        let id = interp.create_guide();
        let guide = interp.get_guide(id).unwrap();
        assert_eq!(guide.id, id);
    }

    #[test]
    fn test_hair_interpolation_get_guide_mut() {
        let mut interp = HairInterpolation::new();
        let id = interp.create_guide();
        {
            let guide = interp.get_guide_mut(id).unwrap();
            guide.add_control_point(Vec3::ZERO);
        }
        let guide = interp.get_guide(id).unwrap();
        assert_eq!(guide.get_control_point_count(), 1);
    }

    #[test]
    fn test_hair_interpolation_remove_guide() {
        let mut interp = HairInterpolation::new();
        let id = interp.create_guide();
        assert!(interp.remove_guide(id));
        assert_eq!(interp.guide_count(), 0);
        assert!(!interp.remove_guide(id));
    }

    #[test]
    fn test_hair_interpolation_create_style() {
        let mut interp = HairInterpolation::new();
        let id = interp.create_style("MyStyle".to_string());
        assert_eq!(interp.style_count(), 1);
        let style = interp.get_style(id).unwrap();
        assert_eq!(style.name, "MyStyle");
    }

    #[test]
    fn test_hair_interpolation_interpolate_guide() {
        let mut interp = HairInterpolation::new();
        let id = interp.create_guide();
        {
            let guide = interp.get_guide_mut(id).unwrap();
            guide.add_control_point(Vec3::ZERO);
            guide.add_control_point(Vec3::ONE);
        }
        let interpolated = interp.interpolate_guide(id);
        assert!(interpolated.len() > 2);
    }

    #[test]
    fn test_hair_interpolation_blend_guides() {
        let mut interp = HairInterpolation::new();
        let id1 = interp.create_guide();
        let id2 = interp.create_guide();

        {
            let guide = interp.get_guide_mut(id1).unwrap();
            guide.add_control_point(Vec3::ZERO);
            guide.add_control_point(Vec3::ONE);
        }
        {
            let guide = interp.get_guide_mut(id2).unwrap();
            guide.add_control_point(Vec3::ZERO);
            guide.add_control_point(Vec3::new(2.0, 0.0, 0.0));
        }

        let mut weights = HashMap::new();
        weights.insert(id1, 0.5);
        weights.insert(id2, 0.5);

        let blended = interp.blend_guides(&weights);
        assert!(blended.len() > 0);
    }

    #[test]
    fn test_hair_interpolation_default() {
        let interp = HairInterpolation::default();
        assert_eq!(interp.guide_count(), 0);
    }
}
