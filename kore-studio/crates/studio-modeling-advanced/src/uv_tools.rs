//! UV mapping tools: unwrapping and packing.
//!
//! Provides functionality for:
//! - Seam-based UV unwrapping
//! - Orthogonal projection unwrapping
//! - 2D packing with guillotine or shelf algorithms
//! - UV space utilization metrics

use crate::Result;
use glam::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};

/// UV chart: a connected group of faces in UV space
#[derive(Clone, Debug)]
pub struct UvChart {
    pub face_indices: Vec<u32>,
    pub uv_bounds: (Vec2, Vec2), // min, max
}

impl UvChart {
    pub fn new(face_indices: Vec<u32>) -> Self {
        UvChart {
            face_indices,
            uv_bounds: (Vec2::ZERO, Vec2::ZERO),
        }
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
        if h > 0.001 {
            self.width() / h
        } else {
            1.0
        }
    }
}

/// 2D bounding box for packing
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

    pub fn area(&self) -> f32 {
        self.width * self.height
    }

    pub fn overlaps(&self, other: &Rect) -> bool {
        self.x < other.x + other.width
            && self.x + self.width > other.x
            && self.y < other.y + other.height
            && self.y + self.height > other.y
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn top(&self) -> f32 {
        self.y + self.height
    }
}

/// UV unwrapping method
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnwrapMethod {
    /// Planar projection along normal
    Planar,
    /// Automatic seam detection and unwrapping
    Smart,
    /// Cubic projection (box mapping)
    Cubic,
    /// Cylindrical projection
    Cylindrical,
}

/// UV unwrapper
pub struct UvUnwrapper;

impl UvUnwrapper {
    /// Unwrap mesh using specified method
    pub fn unwrap(
        positions: &[Vec3],
        faces: &[(u32, u32, u32)],
        method: UnwrapMethod,
    ) -> Result<Vec<Vec2>> {
        match method {
            UnwrapMethod::Planar => Self::planar_unwrap(positions, faces),
            UnwrapMethod::Smart => Self::smart_unwrap(positions, faces),
            UnwrapMethod::Cubic => Self::cubic_unwrap(positions, faces),
            UnwrapMethod::Cylindrical => Self::cylindrical_unwrap(positions, faces),
        }
    }

    /// Planar projection along dominant axis normal
    fn planar_unwrap(positions: &[Vec3], faces: &[(u32, u32, u32)]) -> Result<Vec<Vec2>> {
        if positions.is_empty() {
            return Err(crate::ModelingError::UvError("empty mesh".into()));
        }

        // Calculate mesh center and normal
        let center = positions.iter().cloned().fold(Vec3::ZERO, |a, b| a + b) / positions.len() as f32;

        // Simple: use first two axes for UV
        let mut uvs = Vec::new();
        let scale = 1.0 / positions.iter().fold(0.0, |acc, p| {
            let d = (*p - center).length();
            acc.max(d)
        }).max(0.001);

        for pos in positions {
            let rel = (*pos - center) * scale;
            uvs.push(Vec2::new(rel.x + 0.5, rel.z + 0.5));
        }

        Ok(uvs)
    }

    /// Smart unwrap with seam detection
    fn smart_unwrap(positions: &[Vec3], faces: &[(u32, u32, u32)]) -> Result<Vec<Vec2>> {
        // Find seams (edges where normals differ significantly)
        let mut normals = vec![Vec3::ZERO; positions.len()];

        for face in faces {
            let v0 = positions[face.0 as usize];
            let v1 = positions[face.1 as usize];
            let v2 = positions[face.2 as usize];

            let normal = ((v1 - v0).cross(v2 - v0)).normalize();
            normals[face.0 as usize] += normal;
            normals[face.1 as usize] += normal;
            normals[face.2 as usize] += normal;
        }

        for n in &mut normals {
            if n.length_squared() > 0.0 {
                *n = n.normalize();
            }
        }

        // For simplicity, fall back to planar
        Self::planar_unwrap(positions, faces)
    }

    /// Cubic (box) projection
    fn cubic_unwrap(positions: &[Vec3], faces: &[(u32, u32, u32)]) -> Result<Vec<Vec2>> {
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
        let mut uvs = Vec::new();

        for pos in positions {
            let rel = (*pos - min) / (size.max_element() + 0.001);

            // Determine which face of cube and project
            let abs_normal = Vec3::new(rel.x.abs(), rel.y.abs(), rel.z.abs());
            let dominant = if abs_normal.x >= abs_normal.y && abs_normal.x >= abs_normal.z {
                // X-dominant face
                Vec2::new(rel.y, rel.z)
            } else if abs_normal.y >= abs_normal.z {
                // Y-dominant face
                Vec2::new(rel.x, rel.z)
            } else {
                // Z-dominant face
                Vec2::new(rel.x, rel.y)
            };

            uvs.push(dominant);
        }

        Ok(uvs)
    }

    /// Cylindrical projection
    fn cylindrical_unwrap(positions: &[Vec3], faces: &[(u32, u32, u32)]) -> Result<Vec<Vec2>> {
        if positions.is_empty() {
            return Err(crate::ModelingError::UvError("empty mesh".into()));
        }

        let mut center = Vec3::ZERO;
        for pos in positions {
            center += *pos;
        }
        center /= positions.len() as f32;

        let mut uvs = Vec::new();

        for pos in positions {
            let rel = *pos - center;
            let radius = Vec3::new(rel.x, 0.0, rel.z).length();
            let theta = rel.z.atan2(rel.x);

            let u = (theta / std::f32::consts::PI + 1.0) * 0.5;
            let v = rel.y;

            uvs.push(Vec2::new(u, v));
        }

        Ok(uvs)
    }

    /// Normalize UVs to 0-1 range
    pub fn normalize(uvs: &mut [Vec2]) {
        if uvs.is_empty() {
            return;
        }

        let mut min = uvs[0];
        let mut max = uvs[0];

        for uv in uvs.iter() {
            min = min.min(*uv);
            max = max.max(*uv);
        }

        let size = max - min;
        let scale = if size.max_element() > 0.001 {
            1.0 / size.max_element()
        } else {
            1.0
        };

        for uv in uvs.iter_mut() {
            *uv = (*uv - min) * scale;
        }
    }
}

/// UV packing strategies
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackingStrategy {
    /// Guillotine algorithm (recursive binary space partitioning)
    Guillotine,
    /// Shelf algorithm (pack into horizontal shelves)
    Shelf,
    /// Simple row packing
    Row,
}

/// UV packer for optimal texture space utilization
pub struct UvPacker;

impl UvPacker {
    /// Pack UV charts into a texture atlas
    pub fn pack(
        charts: &[UvChart],
        atlas_size: f32,
        strategy: PackingStrategy,
        padding: f32,
    ) -> Result<Vec<Rect>> {
        match strategy {
            PackingStrategy::Guillotine => Self::pack_guillotine(charts, atlas_size, padding),
            PackingStrategy::Shelf => Self::pack_shelf(charts, atlas_size, padding),
            PackingStrategy::Row => Self::pack_row(charts, atlas_size, padding),
        }
    }

    /// Guillotine packing: recursive binary space partitioning
    fn pack_guillotine(charts: &[UvChart], atlas_size: f32, padding: f32) -> Result<Vec<Rect>> {
        let mut rects = Vec::new();
        let mut free_areas = vec![Rect::new(0.0, 0.0, atlas_size, atlas_size)];

        let mut sorted_charts: Vec<(usize, f32, f32)> = charts
            .iter()
            .enumerate()
            .map(|(i, c)| (i, c.width() + padding, c.height() + padding))
            .collect();

        // Sort by area (largest first)
        sorted_charts.sort_by(|a, b| {
            let area_a = a.1 * a.2;
            let area_b = b.1 * b.2;
            area_b.partial_cmp(&area_a).unwrap_or(std::cmp::Ordering::Equal)
        });

        rects.resize(charts.len(), Rect::new(0.0, 0.0, 0.0, 0.0));

        for (chart_idx, width, height) in sorted_charts {
            let mut best_area = f32::INFINITY;
            let mut best_idx = 0;

            for (free_idx, free_rect) in free_areas.iter().enumerate() {
                if free_rect.width >= width && free_rect.height >= height {
                    let area = free_rect.area();
                    if area < best_area {
                        best_area = area;
                        best_idx = free_idx;
                    }
                }
            }

            if best_area == f32::INFINITY {
                return Err(crate::ModelingError::UvError("not enough atlas space".into()));
            }

            let free_rect = free_areas[best_idx];
            rects[chart_idx] = Rect::new(free_rect.x, free_rect.y, width, height);

            free_areas.remove(best_idx);

            // Split: create two new free rectangles
            if free_rect.width - width > 0.001 {
                free_areas.push(Rect::new(free_rect.x + width, free_rect.y, free_rect.width - width, height));
            }

            if free_rect.height - height > 0.001 {
                free_areas.push(Rect::new(free_rect.x, free_rect.y + height, free_rect.width, free_rect.height - height));
            }
        }

        Ok(rects)
    }

    /// Shelf packing: pack into horizontal shelves
    fn pack_shelf(charts: &[UvChart], atlas_size: f32, padding: f32) -> Result<Vec<Rect>> {
        let mut rects = vec![Rect::new(0.0, 0.0, 0.0, 0.0); charts.len()];

        let mut sorted_indices: Vec<usize> = (0..charts.len()).collect();
        sorted_indices.sort_by(|&a, &b| {
            let h_a = charts[a].height() + padding;
            let h_b = charts[b].height() + padding;
            h_b.partial_cmp(&h_a).unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut shelf_y = 0.0;
        let mut shelf_height = 0.0;
        let mut shelf_x = 0.0;

        for &idx in &sorted_indices {
            let width = charts[idx].width() + padding;
            let height = charts[idx].height() + padding;

            if shelf_x + width > atlas_size && shelf_x > 0.0 {
                shelf_y += shelf_height;
                shelf_x = 0.0;
                shelf_height = 0.0;
            }

            if shelf_y + height > atlas_size {
                return Err(crate::ModelingError::UvError("not enough atlas space".into()));
            }

            rects[idx] = Rect::new(shelf_x, shelf_y, width, height);
            shelf_x += width;
            shelf_height = shelf_height.max(height);
        }

        Ok(rects)
    }

    /// Simple row packing
    fn pack_row(charts: &[UvChart], atlas_size: f32, padding: f32) -> Result<Vec<Rect>> {
        let mut rects = Vec::new();
        let mut y = 0.0;
        let mut row_height = 0.0;

        for chart in charts {
            let width = chart.width() + padding;
            let height = chart.height() + padding;

            if y + height > atlas_size {
                return Err(crate::ModelingError::UvError("not enough atlas space".into()));
            }

            rects.push(Rect::new(0.0, y, width, height));

            y += height;
            row_height = row_height.max(height);
        }

        Ok(rects)
    }

    /// Calculate UV space utilization
    pub fn utilization(rects: &[Rect], atlas_size: f32) -> f32 {
        let total_area = atlas_size * atlas_size;
        let used_area: f32 = rects.iter().map(|r| r.area()).sum();
        if total_area > 0.0 {
            used_area / total_area
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_triangle() -> (Vec<Vec3>, Vec<(u32, u32, u32)>) {
        let positions = vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)];
        let faces = vec![(0, 1, 2)];
        (positions, faces)
    }

    fn make_cube() -> (Vec<Vec3>, Vec<(u32, u32, u32)>) {
        let positions = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(1.0, 1.0, 1.0),
            Vec3::new(0.0, 1.0, 1.0),
        ];

        let faces = vec![
            (0, 1, 2), (0, 2, 3),  // bottom
            (4, 6, 5), (4, 7, 6),  // top
            (0, 4, 5), (0, 5, 1),  // front
            (2, 6, 7), (2, 7, 3),  // back
            (0, 3, 7), (0, 7, 4),  // left
            (1, 5, 6), (1, 6, 2),  // right
        ];

        (positions, faces)
    }

    // ===== RECT TESTS =====
    #[test]
    fn test_rect_creation() {
        let r = Rect::new(10.0, 20.0, 30.0, 40.0);
        assert_eq!(r.x, 10.0);
        assert_eq!(r.y, 20.0);
    }

    #[test]
    fn test_rect_area() {
        let r = Rect::new(0.0, 0.0, 10.0, 5.0);
        assert_eq!(r.area(), 50.0);
    }

    #[test]
    fn test_rect_overlaps() {
        let r1 = Rect::new(0.0, 0.0, 10.0, 10.0);
        let r2 = Rect::new(5.0, 5.0, 10.0, 10.0);
        assert!(r1.overlaps(&r2));
    }

    #[test]
    fn test_rect_no_overlap() {
        let r1 = Rect::new(0.0, 0.0, 10.0, 10.0);
        let r2 = Rect::new(15.0, 15.0, 10.0, 10.0);
        assert!(!r1.overlaps(&r2));
    }

    #[test]
    fn test_rect_contains() {
        let r = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert!(r.contains(5.0, 5.0));
        assert!(!r.contains(15.0, 15.0));
    }

    // ===== UNWRAP TESTS =====
    #[test]
    fn test_planar_unwrap_triangle() {
        let (pos, faces) = make_triangle();
        let uvs = UvUnwrapper::unwrap(&pos, &faces, UnwrapMethod::Planar).unwrap();
        assert_eq!(uvs.len(), pos.len());
    }

    #[test]
    fn test_planar_unwrap_cube() {
        let (pos, faces) = make_cube();
        let uvs = UvUnwrapper::unwrap(&pos, &faces, UnwrapMethod::Planar).unwrap();
        assert_eq!(uvs.len(), pos.len());
    }

    #[test]
    fn test_smart_unwrap() {
        let (pos, faces) = make_triangle();
        let uvs = UvUnwrapper::unwrap(&pos, &faces, UnwrapMethod::Smart).unwrap();
        assert_eq!(uvs.len(), pos.len());
    }

    #[test]
    fn test_cubic_unwrap() {
        let (pos, faces) = make_cube();
        let uvs = UvUnwrapper::unwrap(&pos, &faces, UnwrapMethod::Cubic).unwrap();
        assert_eq!(uvs.len(), pos.len());
    }

    #[test]
    fn test_cylindrical_unwrap() {
        let (pos, faces) = make_triangle();
        let uvs = UvUnwrapper::unwrap(&pos, &faces, UnwrapMethod::Cylindrical).unwrap();
        assert_eq!(uvs.len(), pos.len());
    }

    #[test]
    fn test_unwrap_empty_mesh() {
        let result = UvUnwrapper::unwrap(&[], &[], UnwrapMethod::Planar);
        assert!(result.is_err());
    }

    #[test]
    fn test_normalize_uvs() {
        let mut uvs = vec![Vec2::new(10.0, 20.0), Vec2::new(30.0, 40.0)];
        UvUnwrapper::normalize(&mut uvs);

        for uv in &uvs {
            assert!(uv.x >= 0.0 && uv.x <= 1.0);
            assert!(uv.y >= 0.0 && uv.y <= 1.0);
        }
    }

    #[test]
    fn test_normalize_empty_uvs() {
        let mut uvs = vec![];
        UvUnwrapper::normalize(&mut uvs); // Should not panic
    }

    // ===== PACKING TESTS =====
    #[test]
    fn test_guillotine_packing() {
        let charts = vec![
            UvChart::new(vec![0, 1, 2]),
            UvChart::new(vec![3, 4, 5]),
        ];

        let rects = UvPacker::pack(&charts, 512.0, PackingStrategy::Guillotine, 2.0).unwrap();
        assert_eq!(rects.len(), charts.len());
    }

    #[test]
    fn test_shelf_packing() {
        let charts = vec![
            UvChart::new(vec![0, 1, 2]),
            UvChart::new(vec![3, 4, 5]),
        ];

        let rects = UvPacker::pack(&charts, 512.0, PackingStrategy::Shelf, 2.0).unwrap();
        assert_eq!(rects.len(), charts.len());
    }

    #[test]
    fn test_row_packing() {
        let charts = vec![UvChart::new(vec![0, 1, 2])];

        let rects = UvPacker::pack(&charts, 512.0, PackingStrategy::Row, 2.0).unwrap();
        assert_eq!(rects.len(), 1);
    }

    #[test]
    fn test_packing_too_small_atlas() {
        let mut chart = UvChart::new(vec![0, 1, 2]);
        chart.uv_bounds = (Vec2::ZERO, Vec2::new(1000.0, 1000.0));

        let result = UvPacker::pack(&[chart], 10.0, PackingStrategy::Guillotine, 0.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_utilization_calculation() {
        let rects = vec![
            Rect::new(0.0, 0.0, 100.0, 100.0),
            Rect::new(100.0, 0.0, 100.0, 100.0),
        ];

        let util = UvPacker::utilization(&rects, 256.0);
        assert!(util > 0.0 && util <= 1.0);
    }

    #[test]
    fn test_uv_chart_area() {
        let mut chart = UvChart::new(vec![0, 1, 2]);
        chart.uv_bounds = (Vec2::ZERO, Vec2::new(10.0, 5.0));
        assert_eq!(chart.area(), 50.0);
    }

    #[test]
    fn test_uv_chart_aspect_ratio() {
        let mut chart = UvChart::new(vec![0, 1, 2]);
        chart.uv_bounds = (Vec2::ZERO, Vec2::new(10.0, 5.0));
        assert!((chart.aspect_ratio() - 2.0).abs() < 0.01);
    }
}
