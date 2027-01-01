//! Mesh and material assets.

use crate::{CoreError, Result};
use glam::{Mat4, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub const EMPTY: Aabb = Aabb { min: Vec3::splat(f32::INFINITY), max: Vec3::splat(f32::NEG_INFINITY) };

    pub fn is_empty(&self) -> bool {
        self.min.x > self.max.x
    }

    pub fn include(&mut self, p: Vec3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
    }

    pub fn union(&mut self, other: &Aabb) {
        self.min = self.min.min(other.min);
        self.max = self.max.max(other.max);
    }

    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    /// Radius of the sphere around the box centre that holds the box.
    pub fn radius(&self) -> f32 {
        if self.is_empty() {
            0.0
        } else {
            (self.max - self.min).length() * 0.5
        }
    }

    pub fn transformed(&self, m: &Mat4) -> Aabb {
        let mut out = Aabb::EMPTY;
        if self.is_empty() {
            return out;
        }
        for i in 0..8 {
            let pick = |bit: usize, lo: f32, hi: f32| if i & bit == 0 { lo } else { hi };
            out.include(m.transform_point3(Vec3::new(
                pick(1, self.min.x, self.max.x),
                pick(2, self.min.y, self.max.y),
                pick(4, self.min.z, self.max.z),
            )));
        }
        out
    }
}

/// Triangle mesh. Triangles are counter-clockwise when seen from outside.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    /// Painted colour (linear) of every vertex and how much it covers the
    /// material; empty when nothing is painted.
    pub paint: Vec<[f32; 4]>,
}

impl MeshData {
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn aabb(&self) -> Aabb {
        let mut b = Aabb::EMPTY;
        for p in &self.positions {
            b.include(Vec3::from(*p));
        }
        b
    }

    pub fn validate(&self) -> Result<()> {
        let n = self.positions.len();
        if self.normals.len() != n || self.uvs.len() != n || !(self.paint.is_empty() || self.paint.len() == n) {
            return Err(CoreError::Invalid("mesh attribute lengths differ".into()));
        }
        if !self.indices.len().is_multiple_of(3) {
            return Err(CoreError::Invalid("mesh index count is not a multiple of 3".into()));
        }
        if self.indices.iter().any(|i| *i as usize >= n) {
            return Err(CoreError::Invalid("mesh index out of range".into()));
        }
        let finite = self.positions.iter().chain(&self.normals).flatten().all(|v| v.is_finite())
            && self.uvs.iter().flatten().all(|v| v.is_finite());
        if !self.paint.iter().flatten().all(|v| (0.0..=1.0).contains(v)) {
            return Err(CoreError::Invalid("mesh paint must be 0 to 1".into()));
        }
        if !finite {
            return Err(CoreError::Invalid("mesh holds a non-finite number".into()));
        }
        Ok(())
    }

    /// Replaces normals with area-weighted smooth normals.
    pub fn recompute_normals(&mut self) {
        let mut acc = vec![Vec3::ZERO; self.positions.len()];
        for t in self.indices.chunks_exact(3) {
            let n = self.face_normal(t);
            for i in t {
                acc[*i as usize] += n;
            }
        }
        self.normals = acc.iter().map(|n| n.try_normalize().unwrap_or(Vec3::Y).to_array()).collect();
    }

    /// Makes every triangle's winding agree with its vertex normals.
    /// Returns how many triangles were flipped.
    pub fn fix_winding(&mut self) -> usize {
        let mut flipped = 0;
        for i in (0..self.indices.len() / 3).map(|t| t * 3) {
            let t = [self.indices[i], self.indices[i + 1], self.indices[i + 2]];
            let shading: Vec3 = t.iter().map(|v| Vec3::from(self.normals[*v as usize])).sum();
            if self.face_normal(&t).dot(shading) < 0.0 {
                self.indices.swap(i + 1, i + 2);
                flipped += 1;
            }
        }
        flipped
    }

    fn face_normal(&self, t: &[u32]) -> Vec3 {
        let p = |i: u32| Vec3::from(self.positions[i as usize]);
        (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]))
    }

    fn push(&mut self, p: Vec3, n: Vec3, uv: [f32; 2]) -> u32 {
        self.positions.push(p.to_array());
        self.normals.push(n.to_array());
        self.uvs.push(uv);
        self.positions.len() as u32 - 1
    }
}

/// Parametric shapes. They are saved as parameters and rebuilt on load.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Primitive {
    Cube {
        size: f32,
    },
    Sphere {
        radius: f32,
        segments: u32,
        rings: u32,
    },
    Plane {
        size: f32,
        subdivisions: u32,
    },
    /// Piece number `piece` of a box broken into `pieces`, where it was in the box.
    Piece {
        size: [f32; 3],
        pieces: u32,
        seed: u32,
        piece: u32,
    },
}

impl Primitive {
    pub fn name(&self) -> &'static str {
        match self {
            Primitive::Cube { .. } => "Cube",
            Primitive::Sphere { .. } => "Sphere",
            Primitive::Plane { .. } => "Plane",
            Primitive::Piece { .. } => "Piece",
        }
    }

    pub fn validate(&self) -> Result<()> {
        let (size, ok) = match *self {
            Primitive::Cube { size } => (size, true),
            Primitive::Sphere { radius, segments, rings } => {
                (radius, (3..=1024).contains(&segments) && (2..=1024).contains(&rings))
            }
            Primitive::Plane { size, subdivisions } => (size, (1..=1024).contains(&subdivisions)),
            Primitive::Piece { size, pieces, piece, .. } => {
                let least = size.iter().fold(f32::INFINITY, |a, b| if b.is_nan() { *b } else { a.min(*b) });
                let finite = size.iter().all(|v| v.is_finite());
                (least, finite && (2..=500).contains(&pieces) && piece < pieces)
            }
        };
        if ok && size.is_finite() && size > 0.0 {
            Ok(())
        } else {
            Err(CoreError::Invalid(format!("bad {} parameters", self.name())))
        }
    }

    pub fn build(&self) -> MeshData {
        let mut m = MeshData::default();
        match *self {
            Primitive::Piece { size, pieces, seed, piece } => {
                let hull = studio_physics::fracture::piece(Vec3::from(size), pieces, seed, piece);
                for (h, f) in hull.iter().flat_map(|h| h.faces.iter().map(move |f| (h, f))) {
                    let (u, v) = f.normal.any_orthonormal_pair();
                    let first = m.positions.len() as u32;
                    for c in &f.corners {
                        let p = h.vertices[*c as usize] + h.center;
                        m.push(p, f.normal, [p.dot(u), p.dot(v)]);
                    }
                    for k in 1..f.corners.len() as u32 - 1 {
                        m.indices.extend([first, first + k, first + k + 1]);
                    }
                }
            }
            Primitive::Cube { size } => {
                let h = size * 0.5;
                for (n, u) in [
                    (Vec3::X, Vec3::NEG_Z),
                    (Vec3::NEG_X, Vec3::Z),
                    (Vec3::Y, Vec3::X),
                    (Vec3::NEG_Y, Vec3::X),
                    (Vec3::Z, Vec3::X),
                    (Vec3::NEG_Z, Vec3::NEG_X),
                ] {
                    let v = n.cross(u);
                    let corner = |a: f32, b: f32| (n + u * a + v * b) * h;
                    let a = m.push(corner(-1.0, -1.0), n, [0.0, 1.0]);
                    m.push(corner(1.0, -1.0), n, [1.0, 1.0]);
                    m.push(corner(1.0, 1.0), n, [1.0, 0.0]);
                    m.push(corner(-1.0, 1.0), n, [0.0, 0.0]);
                    m.indices.extend([a, a + 1, a + 2, a, a + 2, a + 3]);
                }
            }
            Primitive::Sphere { radius, segments, rings } => {
                for r in 0..=rings {
                    let v = r as f32 / rings as f32;
                    let (sin_t, cos_t) = (v * std::f32::consts::PI).sin_cos();
                    for s in 0..=segments {
                        let u = s as f32 / segments as f32;
                        let (sin_p, cos_p) = (u * std::f32::consts::TAU).sin_cos();
                        let n = Vec3::new(sin_t * cos_p, cos_t, -sin_t * sin_p);
                        m.push(n * radius, n, [u, v]);
                    }
                }
                let row = segments + 1;
                for r in 0..rings {
                    for s in 0..segments {
                        let a = r * row + s;
                        // The pole rows collapse to one triangle per segment.
                        if r > 0 {
                            m.indices.extend([a, a + row + 1, a + 1]);
                        }
                        if r + 1 < rings {
                            m.indices.extend([a, a + row, a + row + 1]);
                        }
                    }
                }
            }
            Primitive::Plane { size, subdivisions } => {
                let n = subdivisions;
                for z in 0..=n {
                    for x in 0..=n {
                        let (u, v) = (x as f32 / n as f32, z as f32 / n as f32);
                        m.push(Vec3::new((u - 0.5) * size, 0.0, (v - 0.5) * size), Vec3::Y, [u, v]);
                    }
                }
                let row = n + 1;
                for z in 0..n {
                    for x in 0..n {
                        let a = z * row + x;
                        m.indices.extend([a, a + row, a + row + 1, a, a + row + 1, a + 1]);
                    }
                }
            }
        }
        m
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MeshSource {
    Primitive(Primitive),
    /// Imported geometry; the triangles themselves are stored.
    Imported,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeshAsset {
    pub name: String,
    pub source: MeshSource,
    pub data: MeshData,
    pub aabb: Aabb,
}

impl MeshAsset {
    pub fn primitive(p: Primitive) -> Self {
        let data = p.build();
        MeshAsset { name: p.name().into(), source: MeshSource::Primitive(p), aabb: data.aabb(), data }
    }

    pub fn imported(name: impl Into<String>, data: MeshData) -> Result<Self> {
        data.validate()?;
        Ok(MeshAsset { name: name.into(), source: MeshSource::Imported, aabb: data.aabb(), data })
    }
}

pub use killer_core::scene::PATTERN_NAMES;

/// Number of surface settings that are plain numbers.
pub const SURFACE_SETTINGS: usize = killer_core::timeline::SURFACE_NAMES.len();

/// Surface parameters. Colours are authored in sRGB (0..1).
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub name: String,
    pub color: [f32; 3],
    pub emissive: [f32; 3],
    /// Number of a pattern in `killer_core::scene::PATTERN_NAMES`; 0 is none.
    pub pattern: u8,
    pub roughness: f32,
    pub metallic: f32,
    pub specular: f32,
    pub clearcoat: f32,
    pub subsurface: f32,
    pub ao: f32,
    pub normal_strength: f32,
    pub height: f32,
    pub variation: f32,
    pub noise_scale: f32,
    pub seed: f32,
    /// 1 is solid, 0 cannot be seen.
    pub opacity: f32,
    /// How strong the fine detail of the pattern is.
    pub detail: f32,
    /// Depth of the pattern.
    pub pore: f32,
    /// Paint worn off down to bare metal.
    pub wear: f32,
    /// Soft light at the edges, as on cloth and hair.
    pub sheen: f32,
    /// Darkness of the valleys between cloth folds, `fold_freq` of them around.
    pub fold_shade: f32,
    pub fold_freq: f32,
    /// Darkness between the windings of a curl.
    pub curl_shade: f32,
}

impl Default for Material {
    fn default() -> Self {
        Material {
            name: "Material".into(),
            color: [0.72, 0.72, 0.74],
            emissive: [0.0; 3],
            pattern: 0,
            roughness: 0.5,
            metallic: 0.0,
            specular: 0.5,
            clearcoat: 0.0,
            subsurface: 0.0,
            ao: 0.2,
            normal_strength: 0.0,
            height: 0.0,
            variation: 0.0,
            noise_scale: 6.0,
            seed: 0.0,
            opacity: 1.0,
            detail: 0.0,
            pore: 0.0,
            wear: 0.0,
            sheen: 0.0,
            fold_shade: 0.0,
            fold_freq: 6.0,
            curl_shade: 0.0,
        }
    }
}

impl Material {
    pub fn colored(name: impl Into<String>, color: [f32; 3]) -> Self {
        Material { name: name.into(), color, ..Default::default() }
    }

    /// The scalar parameters in their storage order.
    pub fn scalars(&self) -> [f32; SURFACE_SETTINGS] {
        [
            self.roughness,
            self.metallic,
            self.specular,
            self.clearcoat,
            self.subsurface,
            self.ao,
            self.normal_strength,
            self.height,
            self.variation,
            self.noise_scale,
            self.seed,
            self.opacity,
            self.detail,
            self.pore,
            self.wear,
            self.sheen,
            self.fold_shade,
            self.fold_freq,
            self.curl_shade,
        ]
    }

    pub fn from_parts(
        name: String,
        color: [f32; 3],
        emissive: [f32; 3],
        pattern: u8,
        s: [f32; SURFACE_SETTINGS],
    ) -> Self {
        Material {
            name,
            color,
            emissive,
            pattern,
            roughness: s[0],
            metallic: s[1],
            specular: s[2],
            clearcoat: s[3],
            subsurface: s[4],
            ao: s[5],
            normal_strength: s[6],
            height: s[7],
            variation: s[8],
            noise_scale: s[9],
            seed: s[10],
            opacity: s[11],
            detail: s[12],
            pore: s[13],
            wear: s[14],
            sheen: s[15],
            fold_shade: s[16],
            fold_freq: s[17],
            curl_shade: s[18],
        }
    }

    pub fn is_finite(&self) -> bool {
        self.color.iter().chain(&self.emissive).chain(&self.scalars()).all(|v| v.is_finite())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitives_are_closed_outward_and_valid() {
        for (p, tris) in [
            (Primitive::DEFAULT_CUBE, 12),
            (Primitive::Sphere { radius: 2.0, segments: 16, rings: 8 }, 16 * 2 * 7),
            (Primitive::Plane { size: 4.0, subdivisions: 3 }, 18),
        ] {
            let mut m = p.build();
            m.validate().unwrap();
            assert_eq!(m.triangle_count(), tris, "{}", p.name());
            assert_eq!(m.fix_winding(), 0, "{} winding", p.name());
        }
        let b = Primitive::Sphere { radius: 2.0, segments: 16, rings: 8 }.build().aabb();
        assert!((b.max.y - 2.0).abs() < 1e-5 && (b.min.y + 2.0).abs() < 1e-5);
    }

    #[test]
    fn winding_fix_flips_only_wrong_triangles() {
        let mut m = Primitive::DEFAULT_CUBE.build();
        m.indices.swap(0, 1);
        assert_eq!(m.fix_winding(), 1);
        assert_eq!(m.fix_winding(), 0);
    }

    #[test]
    fn bad_meshes_and_parameters_are_refused() {
        let mut m = Primitive::DEFAULT_CUBE.build();
        m.indices[0] = 999;
        assert!(m.validate().is_err());
        assert!(Primitive::Cube { size: f32::NAN }.validate().is_err());
        assert!(Primitive::Sphere { radius: 1.0, segments: 2, rings: 8 }.validate().is_err());
    }

    #[test]
    fn material_scalars_round_trip() {
        let m = Material {
            roughness: 0.1,
            seed: 9.0,
            pattern: 10,
            curl_shade: 0.3,
            ..Material::colored("m", [0.1, 0.2, 0.3])
        };
        assert_eq!(Material::from_parts(m.name.clone(), m.color, m.emissive, m.pattern, m.scalars()), m);
    }
}
