//! Bodies made of capsules.

use studio_core::glam::Vec3;
use studio_core::skeleton::{Capsule, Capsules};
use studio_core::MeshData;

/// Rings on each round end, and between the ends.
const ROUND: u32 = 5;
const STRAIGHT: u32 = 8;

pub fn mesh(c: &Capsules) -> MeshData {
    let mut m = MeshData::default();
    for p in &c.parts {
        add(&mut m, p, c.segments);
    }
    m
}

fn add(m: &mut MeshData, c: &Capsule, segments: u32) {
    let (from, to) = (Vec3::from(c.from), Vec3::from(c.to));
    let length = (to - from).length();
    let axis = (to - from).try_normalize().unwrap_or(Vec3::Y);
    let side = axis.any_orthonormal_vector();
    let other = axis.cross(side);
    // Outline from the start to the end: distance along the axis, thickness, and
    // the slope of the normal.
    let mut outline: Vec<(f32, f32, f32)> = Vec::new();
    let quarter = std::f32::consts::FRAC_PI_2;
    for i in 0..ROUND {
        let (sin, cos) = (quarter * i as f32 / ROUND as f32).sin_cos();
        outline.push((-c.radius[0] * cos, c.radius[0] * sin, -cos));
    }
    for i in 0..=STRAIGHT {
        let u = i as f32 / STRAIGHT as f32;
        outline.push((length * u, c.radius[0] + (c.radius[1] - c.radius[0]) * u, 0.0));
    }
    for i in (0..ROUND).rev() {
        let (sin, cos) = (quarter * i as f32 / ROUND as f32).sin_cos();
        outline.push((length + c.radius[1] * cos, c.radius[1] * sin, cos));
    }
    let first = m.positions.len() as u32;
    for (row, (along, thick, slope)) in outline.iter().enumerate() {
        for s in 0..=segments {
            // The last column closes the ring exactly.
            let (sin, cos) = (std::f32::consts::TAU * (s % segments) as f32 / segments as f32).sin_cos();
            let out = side * cos + other * sin;
            m.positions.push((from + axis * *along + out * *thick).to_array());
            m.normals.push((out * (1.0 - slope * slope).max(0.0).sqrt() + axis * *slope).normalize().to_array());
            m.uvs.push([s as f32 / segments as f32, row as f32 / (outline.len() - 1) as f32]);
        }
    }
    let row = segments + 1;
    let rows = outline.len() as u32;
    for r in 0..rows - 1 {
        for s in 0..segments {
            let a = first + r * row + s;
            // The first and the last ring are points.
            if r > 0 {
                m.indices.extend([a, a + 1, a + row + 1]);
            }
            if r + 2 < rows {
                m.indices.extend([a, a + row + 1, a + row]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capsules_are_closed_and_face_outward() {
        for to in [[0.0, 1.0, 0.0], [1.0, -2.0, 0.5], [0.0, 0.0, 0.0]] {
            let c = Capsule { from: [0.0; 3], to, radius: [0.3, 0.2] };
            let mut m = mesh(&Capsules { segments: 12, parts: vec![c] });
            m.validate().unwrap();
            assert_eq!(m.fix_winding(), 0);
            // Every edge between places belongs to two triangles.
            let mut edges = std::collections::HashMap::new();
            let place = |i: u32| m.positions[i as usize].map(|v| (v * 1e4).round() as i64);
            for t in m.indices.chunks_exact(3) {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    let (a, b) = (place(a), place(b));
                    *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                }
            }
            if to != [0.0; 3] {
                assert!(edges.values().all(|n| *n == 2), "{to:?}");
            }
        }
    }
}
