//! 3D LUT system

use crate::color_spaces::RgbColor;

#[derive(Debug, Clone)]
pub struct Lut3D {
    pub name: String,
    pub size: u32,
    pub data: Vec<RgbColor>,
    pub min_value: f32,
    pub max_value: f32,
}

impl Lut3D {
    pub fn new(name: String, size: u32) -> Self {
        let total_size = (size * size * size) as usize;
        Lut3D {
            name,
            size,
            data: vec![RgbColor::new(0.0, 0.0, 0.0); total_size],
            min_value: 0.0,
            max_value: 1.0,
        }
    }

    pub fn identity(size: u32) -> Self {
        let mut lut = Lut3D::new(String::from("Identity"), size);
        let step = 1.0 / ((size - 1) as f32).max(1.0);

        for r in 0..size {
            for g in 0..size {
                for b in 0..size {
                    let idx = (r * size * size + g * size + b) as usize;
                    lut.data[idx] = RgbColor::new(
                        r as f32 * step,
                        g as f32 * step,
                        b as f32 * step,
                    );
                }
            }
        }
        lut
    }

    pub fn get_grid(&self, r: u32, g: u32, b: u32) -> Option<RgbColor> {
        if r >= self.size || g >= self.size || b >= self.size { None } else { Some(self.data[(r * self.size * self.size + g * self.size + b) as usize]) }
    }

    pub fn set_grid(&mut self, r: u32, g: u32, b: u32, color: RgbColor) -> bool {
        if r >= self.size || g >= self.size || b >= self.size { false } else { self.data[(r * self.size * self.size + g * self.size + b) as usize] = color; true }
    }

    pub fn sample_count(&self) -> usize {
        (self.size * self.size * self.size) as usize
    }

    pub fn memory_size(&self) -> usize {
        self.sample_count() * (3 * std::mem::size_of::<f32>())
    }

    pub fn lookup(&self, color: RgbColor) -> RgbColor {
        let clamped = color.clamp();
        let r_norm = clamped.r * ((self.size - 1) as f32);
        let g_norm = clamped.g * ((self.size - 1) as f32);
        let b_norm = clamped.b * ((self.size - 1) as f32);

        let r_idx = r_norm.floor() as u32;
        let g_idx = g_norm.floor() as u32;
        let b_idx = b_norm.floor() as u32;

        let r_frac = r_norm - r_idx as f32;
        let g_frac = g_norm - g_idx as f32;
        let b_frac = b_norm - b_idx as f32;

        let r_idx_next = (r_idx + 1).min(self.size - 1);
        let g_idx_next = (g_idx + 1).min(self.size - 1);
        let b_idx_next = (b_idx + 1).min(self.size - 1);

        let c000 = self.get_grid(r_idx, g_idx, b_idx).unwrap_or_default();
        let c100 = self.get_grid(r_idx_next, g_idx, b_idx).unwrap_or_default();
        let c010 = self.get_grid(r_idx, g_idx_next, b_idx).unwrap_or_default();
        let c110 = self.get_grid(r_idx_next, g_idx_next, b_idx).unwrap_or_default();
        let c001 = self.get_grid(r_idx, g_idx, b_idx_next).unwrap_or_default();
        let c101 = self.get_grid(r_idx_next, g_idx, b_idx_next).unwrap_or_default();
        let c011 = self.get_grid(r_idx, g_idx_next, b_idx_next).unwrap_or_default();
        let c111 = self.get_grid(r_idx_next, g_idx_next, b_idx_next).unwrap_or_default();

        let c00 = lerp_rgb(c000, c100, r_frac);
        let c10 = lerp_rgb(c010, c110, r_frac);
        let c01 = lerp_rgb(c001, c101, r_frac);
        let c11 = lerp_rgb(c011, c111, r_frac);

        let c0 = lerp_rgb(c00, c10, g_frac);
        let c1 = lerp_rgb(c01, c11, g_frac);

        lerp_rgb(c0, c1, b_frac)
    }

    pub fn apply_batch(&self, colors: &[RgbColor]) -> Vec<RgbColor> {
        colors.iter().map(|&color| self.lookup(color)).collect()
    }
}

impl Default for RgbColor {
    fn default() -> Self {
        RgbColor::new(0.0, 0.0, 0.0)
    }
}

fn lerp_rgb(a: RgbColor, b: RgbColor, t: f32) -> RgbColor {
    RgbColor::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
    )
}

pub fn generate_lut_from_function<F>(size: u32, transform: F) -> Lut3D
where
    F: Fn(RgbColor) -> RgbColor,
{
    let mut lut = Lut3D::new(String::from("Generated"), size);
    let step = 1.0 / ((size - 1) as f32).max(1.0);

    for r in 0..size {
        for g in 0..size {
            for b in 0..size {
                let input = RgbColor::new(r as f32 * step, g as f32 * step, b as f32 * step);
                let output = transform(input);
                lut.set_grid(r, g, b, output);
            }
        }
    }
    lut
}

pub fn generate_gamma_lut(size: u32, gamma: f32) -> Lut3D {
    generate_lut_from_function(size, move |color| {
        RgbColor::new(
            color.r.powf(1.0 / gamma),
            color.g.powf(1.0 / gamma),
            color.b.powf(1.0 / gamma),
        )
    })
}

pub fn generate_hue_shift_lut(size: u32, hue_shift: f32) -> Lut3D {
    use crate::color_spaces::{rgb_to_hsv, hsv_to_rgb};
    generate_lut_from_function(size, move |color| {
        let mut hsv = rgb_to_hsv(color);
        hsv.h = (hsv.h + hue_shift) % 360.0;
        hsv_to_rgb(hsv)
    })
}

pub fn generate_saturation_lut(size: u32, saturation_scale: f32) -> Lut3D {
    use crate::color_spaces::{rgb_to_hsv, hsv_to_rgb};
    generate_lut_from_function(size, move |color| {
        let mut hsv = rgb_to_hsv(color);
        hsv.s = (hsv.s * saturation_scale).clamp(0.0, 1.0);
        hsv_to_rgb(hsv)
    })
}

pub fn generate_temperature_lut(size: u32, temperature: f32) -> Lut3D {
    generate_lut_from_function(size, move |color| {
        if temperature > 0.0 {
            RgbColor::new(
                (color.r * (1.0 + temperature * 0.5)).clamp(0.0, 1.0),
                color.g,
                (color.b * (1.0 - temperature * 0.3)).clamp(0.0, 1.0),
            )
        } else {
            RgbColor::new(
                (color.r * (1.0 + temperature * 0.3)).clamp(0.0, 1.0),
                color.g,
                (color.b * (1.0 - temperature * 0.5)).clamp(0.0, 1.0),
            )
        }
    })
}

pub fn compose_luts(lut1: &Lut3D, lut2: &Lut3D) -> Lut3D {
    let size = lut1.size.min(lut2.size);
    generate_lut_from_function(size, |color| {
        let intermediate = lut1.lookup(color);
        lut2.lookup(intermediate)
    })
}

pub fn merge_luts(luts: &[(Lut3D, f32)]) -> Option<Lut3D> {
    if luts.is_empty() { return None; }
    let size = luts[0].0.size;
    if !luts.iter().all(|(lut, _)| lut.size == size) { return None; }

    let total_weight: f32 = luts.iter().map(|(_, w)| w).sum();
    if total_weight <= 0.0 { return None; }

    let mut merged = Lut3D::new(String::from("Merged"), size);
    for i in 0..merged.sample_count() {
        let mut avg_color = RgbColor::new(0.0, 0.0, 0.0);
        for (lut, weight) in luts {
            let color = lut.data[i];
            avg_color.r += color.r * weight / total_weight;
            avg_color.g += color.g * weight / total_weight;
            avg_color.b += color.b * weight / total_weight;
        }
        merged.data[i] = avg_color;
    }
    Some(merged)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lut3d_creation() { let lut = Lut3D::new(String::from("Test"), 4); assert_eq!(lut.size, 4); assert_eq!(lut.sample_count(), 64); }

    #[test]
    fn test_lut3d_identity() { let lut = Lut3D::identity(2); assert_eq!(lut.sample_count(), 8); }

    #[test]
    fn test_lut3d_get_grid() { let lut = Lut3D::identity(3); let color = lut.get_grid(1, 1, 1).unwrap(); assert!((color.r - 0.5).abs() < 0.001); }

    #[test]
    fn test_lut3d_set_grid() { let mut lut = Lut3D::new(String::from("Test"), 2); let color = RgbColor::new(0.5, 0.6, 0.7); assert!(lut.set_grid(0, 0, 0, color)); }

    #[test]
    fn test_lut3d_set_grid_out_of_bounds() { let mut lut = Lut3D::new(String::from("Test"), 2); let color = RgbColor::new(0.5, 0.6, 0.7); assert!(!lut.set_grid(2, 0, 0, color)); }

    #[test]
    fn test_lut3d_memory_size() { let lut = Lut3D::new(String::from("Test"), 2); let size = lut.memory_size(); assert_eq!(size, 8 * 3 * std::mem::size_of::<f32>()); }

    #[test]
    fn test_lut3d_lookup_identity() { let lut = Lut3D::identity(4); let input = RgbColor::new(0.5, 0.5, 0.5); let output = lut.lookup(input); assert!((output.r - 0.5).abs() < 0.01); }

    #[test]
    fn test_lut3d_apply_batch() { let lut = Lut3D::identity(2); let colors = vec![RgbColor::new(0.0, 0.0, 0.0), RgbColor::new(1.0, 1.0, 1.0)]; let results = lut.apply_batch(&colors); assert_eq!(results.len(), 2); }

    #[test]
    fn test_generate_gamma_lut() { let lut = generate_gamma_lut(2, 2.2); assert_eq!(lut.size, 2); }

    #[test]
    fn test_generate_hue_shift_lut() { let lut = generate_hue_shift_lut(2, 60.0); assert_eq!(lut.size, 2); }

    #[test]
    fn test_generate_saturation_lut() { let lut = generate_saturation_lut(2, 1.5); assert_eq!(lut.size, 2); }

    #[test]
    fn test_generate_temperature_lut() { let lut = generate_temperature_lut(2, 0.3); assert_eq!(lut.size, 2); }

    #[test]
    fn test_generate_temperature_lut_cool() { let lut = generate_temperature_lut(2, -0.3); assert_eq!(lut.size, 2); }

    #[test]
    fn test_compose_luts() { let lut1 = Lut3D::identity(2); let lut2 = Lut3D::identity(2); let composed = compose_luts(&lut1, &lut2); assert_eq!(composed.size, 2); }

    #[test]
    fn test_merge_luts_single() { let lut = Lut3D::identity(2); let luts = vec![(lut, 1.0)]; let merged = merge_luts(&luts); assert!(merged.is_some()); }

    #[test]
    fn test_merge_luts_multiple() { let lut1 = Lut3D::identity(2); let lut2 = Lut3D::identity(2); let luts = vec![(lut1, 0.5), (lut2, 0.5)]; let merged = merge_luts(&luts); assert!(merged.is_some()); }

    #[test]
    fn test_merge_luts_empty() { let luts: Vec<(Lut3D, f32)> = vec![]; let merged = merge_luts(&luts); assert!(merged.is_none()); }
}
