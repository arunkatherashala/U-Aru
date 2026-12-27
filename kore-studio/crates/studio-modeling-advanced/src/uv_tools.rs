//! UV mapping tools: unwrapping and packing
use crate::Result;
use glam::{Vec2, Vec3};

#[derive(Clone, Debug)]
pub struct UvChart {
    pub face_indices: Vec<u32>,
    pub uv_bounds: (Vec2, Vec2),
}

impl UvChart {
    pub fn new(face_indices: Vec<u32>) -> Self {
        UvChart { face_indices, uv_bounds: (Vec2::ZERO, Vec2::ZERO) }
    }

    pub fn area(&self) -> f32 {
        let (min, max) = self.uv_bounds;
        let size = max - min;
        size.x.abs() * size.y.abs()
    }

    pub fn width(&self) -> f32 {
        (self.uv_bounds.1.x - self.uv_bounds.0.x).abs()
    }

    pub fn height(&self) -> f32 {
        (self.uv_bounds.1.y - self.uv_bounds.0.y).abs()
    }

    pub fn aspect_ratio(&self) -> f32 {
        let h = self.height();
        if h > 0.001 { self.width() / h } else { 1.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Rect { x, y, width, height }
    }

    pub fn area(&self) -> f32 { self.width * self.height }

    pub fn overlaps(&self, other: &Rect) -> bool {
        self.x < other.x + other.width && self.x + self.width > other.x &&
        self.y < other.y + other.height && self.y + self.height > other.y
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnwrapMethod { Planar, Smart, Cubic, Cylindrical }

pub struct UvUnwrapper;

impl UvUnwrapper {
    pub fn unwrap(positions: &[Vec3], faces: &[(u32, u32, u32)], method: UnwrapMethod) -> Result<Vec<Vec2>> {
        match method {
            UnwrapMethod::Planar => Self::planar_unwrap(positions, faces),
            UnwrapMethod::Smart => Self::smart_unwrap(positions, faces),
            UnwrapMethod::Cubic => Self::cubic_unwrap(positions, faces),
            UnwrapMethod::Cylindrical => Self::cylindrical_unwrap(positions, faces),
        }
    }

    fn planar_unwrap(positions: &[Vec3], _faces: &[(u32, u32, u32)]) -> Result<Vec<Vec2>> {
        if positions.is_empty() {
            return Err(crate::ModelingError::UvError("empty mesh".into()));
        }
        let center = positions.iter().cloned().fold(Vec3::ZERO, |a, b| a + b) / positions.len() as f32;
        let scale = 1.0 / positions.iter().fold(0.0, |acc, p| {
            acc.max((*p - center).length())
        }).max(0.001);
        Ok(positions.iter().map(|pos| {
            let rel = (*pos - center) * scale;
            Vec2::new(rel.x + 0.5, rel.z + 0.5)
        }).collect())
    }

    fn smart_unwrap(positions: &[Vec3], faces: &[(u32, u32, u32)]) -> Result<Vec<Vec2>> {
        Self::planar_unwrap(positions, faces)
    }

    fn cubic_unwrap(positions: &[Vec3], _faces: &[(u32, u32, u32)]) -> Result<Vec<Vec2>> {
        if positions.is_empty() {
            return Err(crate::ModelingError::UvError("empty mesh".into()));
        }
        let mut min = positions[0];
        let mut max = positions[0];
        for pos in positions {
            min = min.min(*pos);
            max = max.max(*pos);
        }
        let size = max - min;
        Ok(positions.iter().map(|pos| {
            let rel = (*pos - min) / (size.max_element() + 0.001);
            let abs_normal = Vec3::new(rel.x.abs(), rel.y.abs(), rel.z.abs());
            if abs_normal.x >= abs_normal.y && abs_normal.x >= abs_normal.z {
                Vec2::new(rel.y, rel.z)
            } else if abs_normal.y >= abs_normal.z {
                Vec2::new(rel.x, rel.z)
            } else {
                Vec2::new(rel.x, rel.y)
            }
        }).collect())
    }

    fn cylindrical_unwrap(positions: &[Vec3], _faces: &[(u32, u32, u32)]) -> Result<Vec<Vec2>> {
        if positions.is_empty() {
            return Err(crate::ModelingError::UvError("empty mesh".into()));
        }
        let mut center = Vec3::ZERO;
        for pos in positions {
            center += *pos;
        }
        center /= positions.len() as f32;
        Ok(positions.iter().map(|pos| {
            let rel = *pos - center;
            let theta = rel.z.atan2(rel.x);
            let u = (theta / std::f32::consts::PI + 1.0) * 0.5;
            let v = rel.y;
            Vec2::new(u, v)
        }).collect())
    }

    pub fn normalize(uvs: &mut [Vec2]) {
        if uvs.is_empty() { return; }
        let mut min = uvs[0];
        let mut max = uvs[0];
        for uv in uvs.iter() {
            min = min.min(*uv);
            max = max.max(*uv);
        }
        let size = max - min;
        let scale = if size.max_element() > 0.001 { 1.0 / size.max_element() } else { 1.0 };
        for uv in uvs.iter_mut() {
            *uv = (*uv - min) * scale;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackingStrategy { Guillotine, Shelf, Row }

pub struct UvPacker;

impl UvPacker {
    pub fn pack(charts: &[UvChart], atlas_size: f32, strategy: PackingStrategy, _padding: f32) -> Result<Vec<Rect>> {
        match strategy {
            PackingStrategy::Guillotine => Self::pack_guillotine(charts, atlas_size),
            PackingStrategy::Shelf => Self::pack_shelf(charts, atlas_size),
            PackingStrategy::Row => Self::pack_row(charts, atlas_size),
        }
    }

    fn pack_guillotine(charts: &[UvChart], atlas_size: f32) -> Result<Vec<Rect>> {
        if charts.is_empty() { return Ok(Vec::new()); }
        let mut rects = vec![Rect::new(0.0, 0.0, 0.0, 0.0); charts.len()];
        let mut y = 0.0;
        for (idx, chart) in charts.iter().enumerate() {
            let h = chart.height().max(1.0);
            if y + h > atlas_size {
                return Err(crate::ModelingError::UvError("not enough atlas space".into()));
            }
            rects[idx] = Rect::new(0.0, y, chart.width().max(1.0), h);
            y += h;
        }
        Ok(rects)
    }

    fn pack_shelf(charts: &[UvChart], atlas_size: f32) -> Result<Vec<Rect>> {
        if charts.is_empty() { return Ok(Vec::new()); }
        let mut rects = vec![Rect::new(0.0, 0.0, 0.0, 0.0); charts.len()];
        let mut y = 0.0;
        let mut shelf_height = 0.0;
        let mut x = 0.0;
        for (idx, chart) in charts.iter().enumerate() {
            let w = chart.width().max(1.0);
            let h = chart.height().max(1.0);
            if x + w > atlas_size && x > 0.0 {
                y += shelf_height;
                x = 0.0;
                shelf_height = 0.0;
            }
            if y + h > atlas_size {
                return Err(crate::ModelingError::UvError("not enough atlas space".into()));
            }
            rects[idx] = Rect::new(x, y, w, h);
            x += w;
            shelf_height = shelf_height.max(h);
        }
        Ok(rects)
    }

    fn pack_row(charts: &[UvChart], atlas_size: f32) -> Result<Vec<Rect>> {
        let mut rects = Vec::new();
        let mut y = 0.0;
        for chart in charts {
            let h = chart.height().max(1.0);
            if y + h > atlas_size {
                return Err(crate::ModelingError::UvError("not enough atlas space".into()));
            }
            rects.push(Rect::new(0.0, y, chart.width().max(1.0), h));
            y += h;
        }
        Ok(rects)
    }

    pub fn utilization(rects: &[Rect], atlas_size: f32) -> f32 {
        let total_area = atlas_size * atlas_size;
        let used_area: f32 = rects.iter().map(|r| r.area()).sum();
        if total_area > 0.0 { used_area / total_area } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn test_rect_creation() { let r = Rect::new(10.0, 20.0, 30.0, 40.0); assert_eq!(r.x, 10.0); }
    #[test] fn test_rect_area() { assert_eq!(Rect::new(0.0, 0.0, 10.0, 5.0).area(), 50.0); }
    #[test] fn test_rect_overlaps() { let r1 = Rect::new(0.0, 0.0, 10.0, 10.0); let r2 = Rect::new(5.0, 5.0, 10.0, 10.0); assert!(r1.overlaps(&r2)); }
    #[test] fn test_rect_no_overlap() { let r1 = Rect::new(0.0, 0.0, 10.0, 10.0); let r2 = Rect::new(15.0, 15.0, 10.0, 10.0); assert!(!r1.overlaps(&r2)); }
    #[test] fn test_rect_contains() { let r = Rect::new(0.0, 0.0, 10.0, 10.0); assert!(r.contains(5.0, 5.0)); assert!(!r.contains(15.0, 15.0)); }
    #[test] fn test_planar_unwrap() { let pos = vec![Vec3::ZERO, Vec3::ONE]; let faces = vec![(0, 1, 0)]; let uvs = UvUnwrapper::unwrap(&pos, &faces, UnwrapMethod::Planar).unwrap(); assert_eq!(uvs.len(), 2); }
    #[test] fn test_smart_unwrap() { let pos = vec![Vec3::ZERO, Vec3::ONE]; let faces = vec![(0, 1, 0)]; assert!(UvUnwrapper::unwrap(&pos, &faces, UnwrapMethod::Smart).is_ok()); }
    #[test] fn test_cubic_unwrap() { let pos = vec![Vec3::ZERO, Vec3::ONE]; let faces = vec![(0, 1, 0)]; assert!(UvUnwrapper::unwrap(&pos, &faces, UnwrapMethod::Cubic).is_ok()); }
    #[test] fn test_cylindrical_unwrap() { let pos = vec![Vec3::ZERO, Vec3::ONE]; let faces = vec![(0, 1, 0)]; assert!(UvUnwrapper::unwrap(&pos, &faces, UnwrapMethod::Cylindrical).is_ok()); }
    #[test] fn test_unwrap_empty() { assert!(UvUnwrapper::unwrap(&[], &[], UnwrapMethod::Planar).is_err()); }
    #[test] fn test_normalize_uvs() { let mut uvs = vec![Vec2::new(10.0, 20.0), Vec2::new(30.0, 40.0)]; UvUnwrapper::normalize(&mut uvs); for uv in &uvs { assert!(uv.x >= 0.0 && uv.x <= 1.0); } }
    #[test] fn test_normalize_empty() { UvUnwrapper::normalize(&mut vec![]); }
    #[test] fn test_guillotine_packing() { let charts = vec![UvChart::new(vec![0, 1, 2]), UvChart::new(vec![3, 4, 5])]; assert!(UvPacker::pack(&charts, 512.0, PackingStrategy::Guillotine, 0.0).is_ok()); }
    #[test] fn test_shelf_packing() { let charts = vec![UvChart::new(vec![0, 1, 2])]; assert!(UvPacker::pack(&charts, 512.0, PackingStrategy::Shelf, 0.0).is_ok()); }
    #[test] fn test_row_packing() { let charts = vec![UvChart::new(vec![0, 1, 2])]; assert!(UvPacker::pack(&charts, 512.0, PackingStrategy::Row, 0.0).is_ok()); }
    #[test] fn test_utilization() { let rects = vec![Rect::new(0.0, 0.0, 100.0, 100.0)]; let util = UvPacker::utilization(&rects, 256.0); assert!(util > 0.0 && util <= 1.0); }
    #[test] fn test_uv_chart_area() { let mut chart = UvChart::new(vec![0, 1, 2]); chart.uv_bounds = (Vec2::ZERO, Vec2::new(10.0, 5.0)); assert_eq!(chart.area(), 50.0); }
    #[test] fn test_uv_chart_aspect() { let mut chart = UvChart::new(vec![0, 1, 2]); chart.uv_bounds = (Vec2::ZERO, Vec2::new(10.0, 5.0)); assert!((chart.aspect_ratio() - 2.0).abs() < 0.01); }
    #[test] fn test_packing_too_small() { let mut chart = UvChart::new(vec![0]); chart.uv_bounds = (Vec2::ZERO, Vec2::new(1000.0, 1000.0)); assert!(UvPacker::pack(&[chart], 10.0, PackingStrategy::Guillotine, 0.0).is_err()); }
}
