//! Procedural geometry generation system.
//!
//! Builders for procedural primitives (box, sphere, cylinder, etc.) with
//! configurable segmentation. Each primitive can be customized for different
//! geometry density requirements.

use crate::math::Vec3;
use crate::scene::Mesh;
use std::f32::consts::PI;

/// Procedural mesh primitives, centered on the origin.
/// Triangles wind counter-clockwise seen from outside.
pub struct ProcGeometry;

impl ProcGeometry {
    /// Generate a subdivided box primitive.
    pub fn box_proc(
        width: f32,
        height: f32,
        depth: f32,
        segments_x: u32,
        segments_y: u32,
        segments_z: u32,
    ) -> Mesh {
        let sx = segments_x.max(1);
        let sy = segments_y.max(1);
        let sz = segments_z.max(1);
        let x = Vec3::new(width, 0.0, 0.0);
        let y = Vec3::new(0.0, height, 0.0);
        let z = Vec3::new(0.0, 0.0, depth);

        let mut mesh = Mesh::default();
        // Each face spans (u, v) with u x v pointing outward.
        for (u, v, out, su, sv) in [
            (x, y, z, sx, sy),
            (-x, y, -z, sx, sy),
            (-z, y, x, sz, sy),
            (z, y, -x, sz, sy),
            (x, -z, y, sx, sz),
            (x, z, -y, sx, sz),
        ] {
            let base = mesh.positions.len() as u32;
            let normal = out.normalize();
            for j in 0..=sv {
                for i in 0..=su {
                    let (fu, fv) = (i as f32 / su as f32, j as f32 / sv as f32);
                    mesh.positions.push(out * 0.5 + u * (fu - 0.5) + v * (fv - 0.5));
                    mesh.normals.push(normal);
                }
            }
            for j in 0..sv {
                for i in 0..su {
                    let a = base + j * (su + 1) + i;
                    let d = a + su + 1;
                    mesh.indices.push([a, a + 1, d + 1]);
                    mesh.indices.push([a, d + 1, d]);
                }
            }
        }
        mesh
    }

    /// Generate a subdivided sphere primitive.
    pub fn sphere_proc(radius: f32, segments: u32, rings: u32) -> Mesh {
        let segs = segments.max(3);
        let rs = rings.max(2);

        let mut mesh = Mesh::default();

        // Generate vertices for sphere (latitude/longitude)
        for r in 0..=rs {
            let phi = (r as f32 / rs as f32) * PI;
            let sin_phi = phi.sin();
            let cos_phi = phi.cos();

            for s in 0..=segs {
                let theta = (s as f32 / segs as f32) * 2.0 * PI;
                let sin_theta = theta.sin();
                let cos_theta = theta.cos();

                let x = radius * sin_phi * cos_theta;
                let y = radius * cos_phi;
                let z = radius * sin_phi * sin_theta;

                mesh.positions.push(Vec3::new(x, y, z));
                mesh.normals.push(Vec3::new(x, y, z).normalize());
            }
        }

        // Generate triangles
        for r in 0..rs {
            for s in 0..segs {
                let a = r * (segs + 1) + s;
                let b = r * (segs + 1) + (s + 1);
                let c = (r + 1) * (segs + 1) + (s + 1);
                let d = (r + 1) * (segs + 1) + s;

                if r != 0 {
                    mesh.indices.push([a as u32, b as u32, c as u32]);
                }
                if r != rs - 1 {
                    mesh.indices.push([a as u32, c as u32, d as u32]);
                }
            }
        }

        mesh
    }

    /// Generate a capped cylinder primitive along Y.
    pub fn cylinder_proc(
        radius: f32,
        height: f32,
        segments: u32,
        subdivisions: u32,
    ) -> Mesh {
        let segs = segments.max(3);
        let subs = subdivisions.max(1);
        let hh = height * 0.5;

        let mut mesh = Mesh::default();
        for sub in 0..=subs {
            let y = -hh + (sub as f32 / subs as f32) * height;
            for seg in 0..=segs {
                let theta = (seg as f32 / segs as f32) * 2.0 * PI;
                let dir = Vec3::new(theta.cos(), 0.0, theta.sin());
                mesh.positions.push(dir * radius + Vec3::Y * y);
                mesh.normals.push(dir);
            }
        }
        for sub in 0..subs {
            for seg in 0..segs {
                let a = sub * (segs + 1) + seg;
                let d = a + segs + 1;
                mesh.indices.push([a, d + 1, a + 1]);
                mesh.indices.push([a, d, d + 1]);
            }
        }
        Self::push_cap(&mut mesh, radius, hh, segs, true);
        Self::push_cap(&mut mesh, radius, -hh, segs, false);
        mesh
    }

    /// Flat disc with its own vertices, so the rim keeps a hard edge.
    fn push_cap(mesh: &mut Mesh, radius: f32, y: f32, segs: u32, up: bool) {
        let normal = if up { Vec3::Y } else { -Vec3::Y };
        let center = mesh.positions.len() as u32;
        mesh.positions.push(Vec3::Y * y);
        mesh.normals.push(normal);
        for seg in 0..segs {
            let theta = (seg as f32 / segs as f32) * 2.0 * PI;
            mesh.positions.push(Vec3::new(radius * theta.cos(), y, radius * theta.sin()));
            mesh.normals.push(normal);
        }
        for seg in 0..segs {
            let v0 = center + 1 + seg;
            let v1 = center + 1 + (seg + 1) % segs;
            mesh.indices.push(if up { [center, v1, v0] } else { [center, v0, v1] });
        }
    }

    /// Generate a torus (donut) primitive.
    pub fn torus_proc(
        major_radius: f32,
        minor_radius: f32,
        major_segments: u32,
        minor_segments: u32,
    ) -> Mesh {
        let major = major_segments.max(3);
        let minor = minor_segments.max(2);

        let mut mesh = Mesh::default();

        // Generate vertices
        for maj in 0..major {
            let theta = (maj as f32 / major as f32) * 2.0 * PI;
            let cos_theta = theta.cos();
            let sin_theta = theta.sin();

            for min in 0..minor {
                let phi = (min as f32 / minor as f32) * 2.0 * PI;
                let cos_phi = phi.cos();
                let sin_phi = phi.sin();

                let x = (major_radius + minor_radius * cos_phi) * cos_theta;
                let y = minor_radius * sin_phi;
                let z = (major_radius + minor_radius * cos_phi) * sin_theta;

                mesh.positions.push(Vec3::new(x, y, z));

                let nx = cos_phi * cos_theta;
                let ny = sin_phi;
                let nz = cos_phi * sin_theta;
                mesh.normals.push(Vec3::new(nx, ny, nz).normalize());
            }
        }

        // Generate faces
        for maj in 0..major {
            let maj_next = (maj + 1) % major;
            for min in 0..minor {
                let min_next = (min + 1) % minor;

                let a = maj * minor + min;
                let b = maj * minor + min_next;
                let c = maj_next * minor + min_next;
                let d = maj_next * minor + min;

                mesh.indices.push([a as u32, b as u32, c as u32]);
                mesh.indices.push([a as u32, c as u32, d as u32]);
            }
        }

        mesh
    }

    /// Generate a cone primitive along Y, apex up.
    pub fn cone_proc(radius: f32, height: f32, segments: u32) -> Mesh {
        let segs = segments.max(3);
        let hh = height * 0.5;

        let mut mesh = Mesh::default();
        mesh.positions.push(Vec3::Y * hh);
        mesh.normals.push(Vec3::Y);
        for seg in 0..segs {
            let theta = (seg as f32 / segs as f32) * 2.0 * PI;
            let (sin, cos) = theta.sin_cos();
            mesh.positions.push(Vec3::new(radius * cos, -hh, radius * sin));
            mesh.normals.push(Vec3::new(height * cos, radius, height * sin).normalize());
        }
        for seg in 0..segs {
            mesh.indices.push([1 + seg, 0, 1 + (seg + 1) % segs]);
        }
        Self::push_cap(&mut mesh, radius, -hh, segs, false);
        mesh
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_box_proc_creation() {
        let mesh = ProcGeometry::box_proc(2.0, 2.0, 2.0, 2, 2, 2);
        assert!(!mesh.positions.is_empty());
        assert!(!mesh.normals.is_empty());
        assert!(!mesh.indices.is_empty());
    }

    #[test]
    fn test_sphere_proc_creation() {
        let mesh = ProcGeometry::sphere_proc(1.0, 8, 4);
        assert!(!mesh.positions.is_empty());
        assert_eq!(mesh.positions.len(), mesh.normals.len());
    }

    #[test]
    fn test_cylinder_proc_creation() {
        let mesh = ProcGeometry::cylinder_proc(1.0, 2.0, 8, 2);
        assert!(!mesh.positions.is_empty());
        assert!(!mesh.indices.is_empty());
    }

    #[test]
    fn test_torus_proc_creation() {
        let mesh = ProcGeometry::torus_proc(2.0, 0.5, 8, 6);
        assert!(!mesh.positions.is_empty());
        assert!(!mesh.indices.is_empty());
    }

    #[test]
    fn test_cone_proc_creation() {
        let mesh = ProcGeometry::cone_proc(1.0, 2.0, 8);
        assert!(!mesh.positions.is_empty());
        assert!(!mesh.indices.is_empty());
    }

    #[test]
    fn test_sphere_subdivisions() {
        let mesh_lo = ProcGeometry::sphere_proc(1.0, 4, 2);
        let mesh_hi = ProcGeometry::sphere_proc(1.0, 16, 8);

        // Higher subdivision should have more vertices
        assert!(mesh_hi.positions.len() > mesh_lo.positions.len());
    }

    #[test]
    fn test_box_dimensions() {
        let mesh = ProcGeometry::box_proc(4.0, 2.0, 1.0, 1, 1, 1);

        // Check some basic properties
        let (min, max) = mesh.bounds();
        assert!(min.x < 0.0 && max.x > 0.0);
        assert!(min.y < 0.0 && max.y > 0.0);
        assert!(min.z < 0.0 && max.z > 0.0);
    }

    /// Checks buffers, then returns the signed volume: only a closed mesh
    /// with outward winding gives the right positive value.
    fn checked_volume(mesh: &Mesh) -> f32 {
        assert_eq!(mesh.positions.len(), mesh.normals.len());
        mesh.indices.iter().map(|t| {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
            let face = (b - a).cross(c - a);
            for i in t {
                let n = mesh.normals[*i as usize];
                assert!((n.length() - 1.0).abs() < 1e-4);
                assert!(face.dot(n) > 0.0, "normal disagrees with winding");
            }
            a.dot(b.cross(c)) / 6.0
        }).sum()
    }

    fn assert_volume(mesh: Mesh, expected: f32) {
        let v = checked_volume(&mesh);
        assert!((v - expected).abs() < expected * 0.02, "volume {v}, expected {expected}");
    }

    #[test]
    fn primitives_are_closed_and_face_outward() {
        assert_volume(ProcGeometry::box_proc(4.0, 2.0, 1.0, 3, 2, 1), 8.0);
        assert_volume(ProcGeometry::sphere_proc(1.0, 64, 32), 4.0 / 3.0 * PI);
        assert_volume(ProcGeometry::cylinder_proc(1.0, 2.0, 64, 3), 2.0 * PI);
        assert_volume(ProcGeometry::torus_proc(2.0, 0.5, 64, 48), 2.0 * PI * PI * 2.0 * 0.25);
        assert_volume(ProcGeometry::cone_proc(1.0, 3.0, 64), PI);
    }
}
