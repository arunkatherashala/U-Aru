//! K Studios native SDF sculpting layer.
//!
//! Original implementation for our own engine: signed-distance
//! primitives are composed with smooth unions so anatomy masses
//! (deltoids, pecs, cheeks, grape cluster) melt into one sculpted
//! surface instead of reading as separate mesh spheres. The
//! renderer ray-marches this field and shades it with Cook-Torrance
//! PBR, cone-traced soft shadows, AO and ACES (killer-render::sdf).
//! No external shader/repo code is used; only the well-known SDF/PBR
//! concepts, implemented here for Killer characters.

use crate::math::{Quat, Vec3};

fn v(x: f32, y: f32, z: f32) -> Vec3 { Vec3::new(x, y, z) }
fn clamp(x: f32, lo: f32, hi: f32) -> f32 { x.clamp(lo, hi) }
fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn mix3(a: Vec3, b: Vec3, t: f32) -> Vec3 { a.lerp(b, t) }

/// Procedural surface pattern evaluated by the SDF renderer in
/// world space around `pattern_origin` (fruit skin detail without
/// textures: melon rind stripes, strawberry seeds, banana ridges,
/// grape bloom, studio floor/wall).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdfPattern {
    None,
    MelonRind,
    StrawberrySeeds,
    BananaRidges,
    GrapeBloom,
    StudioFloor,
    StudioWall,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SdfMaterial {
    pub albedo: Vec3,       // linear-ish RGB 0..1
    pub roughness: f32,
    pub metallic: f32,
    pub subsurface: f32,    // wrap/transmission amount 0..1
    pub emissive: Vec3,
    pub pattern: SdfPattern,
    pub pattern_origin: Vec3,
    pub pattern_scale: f32,
}

fn linear(c: Vec3) -> Vec3 {
    // Authored colors are display-referred; renderer works linear.
    Vec3::new(c.x.powf(2.2), c.y.powf(2.2), c.z.powf(2.2))
}

impl SdfMaterial {
    pub fn new(albedo: Vec3, roughness: f32) -> Self {
        Self { albedo: linear(albedo), roughness, metallic: 0.0, subsurface: 0.0,
               emissive: Vec3::ZERO, pattern: SdfPattern::None,
               pattern_origin: Vec3::ZERO, pattern_scale: 1.0 }
    }
    pub fn fruit(albedo: Vec3, pattern: SdfPattern, origin: Vec3) -> Self {
        Self { albedo: linear(albedo), roughness: 0.38, metallic: 0.0, subsurface: 0.55,
               emissive: Vec3::ZERO, pattern, pattern_origin: origin,
               pattern_scale: 1.0 }
    }
    pub fn metal(albedo: Vec3, roughness: f32) -> Self {
        Self { metallic: 1.0, roughness, ..Self::new(albedo, roughness) }
    }
    pub fn emissive(albedo: Vec3, glow: Vec3) -> Self {
        Self { emissive: glow, ..Self::new(albedo, 0.4) }
    }
    pub fn validate(&self) -> Result<(), String> {
        for (name, x) in [("roughness", self.roughness),
                          ("metallic", self.metallic),
                          ("subsurface", self.subsurface)] {
            if !x.is_finite() || !(0.0..=1.0).contains(&x) {
                return Err(format!("sdf material {name}={x} outside 0..1"));
            }
        }
        for c in [self.albedo.x, self.albedo.y, self.albedo.z,
                  self.emissive.x, self.emissive.y, self.emissive.z] {
            if !c.is_finite() || c < 0.0 {
                return Err("sdf material color must be finite >= 0".into());
            }
        }
        Ok(())
    }
    fn blend(self, other: SdfMaterial, t: f32) -> SdfMaterial {
        SdfMaterial {
            albedo: mix3(self.albedo, other.albedo, t),
            roughness: mix(self.roughness, other.roughness, t),
            metallic: mix(self.metallic, other.metallic, t),
            subsurface: mix(self.subsurface, other.subsurface, t),
            emissive: mix3(self.emissive, other.emissive, t),
            // Patterns do not blend: keep the dominant surface's.
            pattern: if t < 0.5 { self.pattern } else { other.pattern },
            pattern_origin: if t < 0.5 { self.pattern_origin } else { other.pattern_origin },
            pattern_scale: mix(self.pattern_scale, other.pattern_scale, t),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SdfShape {
    Sphere { center: Vec3, radius: f32 },
    Ellipsoid { center: Vec3, radii: Vec3 },
    /// Tapered capsule: muscle bellies, limbs, stems.
    Capsule { a: Vec3, b: Vec3, radius_a: f32, radius_b: f32 },
    RoundedBox { center: Vec3, half: Vec3, radius: f32, rotation: Quat },
    /// Torus in its local XY plane (axis +Z before rotation).
    Torus { center: Vec3, major: f32, minor: f32, rotation: Quat },
    Plane { normal: Vec3, offset: f32 }, // dot(p, n) - offset
}

impl SdfShape {
    pub fn distance(&self, p: Vec3) -> f32 {
        match *self {
            SdfShape::Sphere { center, radius } => (p - center).length() - radius,
            SdfShape::Ellipsoid { center, radii } => {
                // iq-style ellipsoid approximation (own formulation):
                // exact on axes, smooth elsewhere.
                let q = p - center;
                let k0 = v(q.x / radii.x, q.y / radii.y, q.z / radii.z).length();
                let k1 = v(q.x / (radii.x * radii.x),
                           q.y / (radii.y * radii.y),
                           q.z / (radii.z * radii.z)).length();
                if k1 < 1e-8 { -radii.x.min(radii.y).min(radii.z) }
                else { k0 * (k0 - 1.0) / k1 }
            }
            SdfShape::Capsule { a, b, radius_a, radius_b } => {
                let pa = p - a;
                let ba = b - a;
                let h = clamp(pa.dot(ba) / ba.dot(ba).max(1e-8), 0.0, 1.0);
                (pa - ba * h).length() - mix(radius_a, radius_b, h)
            }
            SdfShape::RoundedBox { center, half, radius, rotation } => {
                let q = rotation.conjugate().rotate(p - center);
                let d = v(q.x.abs() - half.x, q.y.abs() - half.y, q.z.abs() - half.z);
                let outside = v(d.x.max(0.0), d.y.max(0.0), d.z.max(0.0)).length();
                outside + d.x.max(d.y).max(d.z).min(0.0) - radius
            }
            SdfShape::Torus { center, major, minor, rotation } => {
                let q = rotation.conjugate().rotate(p - center);
                let ring = (q.x * q.x + q.y * q.y).sqrt() - major;
                (ring * ring + q.z * q.z).sqrt() - minor
            }
            SdfShape::Plane { normal, offset } => p.dot(normal) - offset,
        }
    }
    /// Conservative bounding sphere (center, radius) for culling.
    pub fn bounds(&self) -> (Vec3, f32) {
        match *self {
            SdfShape::Sphere { center, radius } => (center, radius),
            SdfShape::Ellipsoid { center, radii } =>
                (center, radii.x.max(radii.y).max(radii.z)),
            SdfShape::Capsule { a, b, radius_a, radius_b } =>
                (a.lerp(b, 0.5), (b - a).length() * 0.5 + radius_a.max(radius_b)),
            SdfShape::RoundedBox { center, half, radius, .. } =>
                (center, half.length() + radius),
            SdfShape::Torus { center, major, minor, .. } => (center, major + minor),
            SdfShape::Plane { .. } => (Vec3::ZERO, f32::INFINITY),
        }
    }
}

impl Quat {
    pub fn conjugate(self) -> Quat {
        Quat { x: -self.x, y: -self.y, z: -self.z, w: self.w }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdfOp { Union, Subtract, Intersect }

#[derive(Clone, Copy, Debug)]
pub struct SdfPrimitive {
    pub shape: SdfShape,
    pub material: SdfMaterial,
    /// Smooth-union blend radius (0 = hard union). Anatomy masses
    /// use 0.08..0.20; facial features stay near-hard so eyes,
    /// teeth and sunglasses keep crisp silhouettes.
    pub blend: f32,
    pub op: SdfOp,
}

#[derive(Clone, Copy, Debug)]
pub struct SdfHit {
    pub distance: f32,
    pub material: SdfMaterial,
}

/// Polynomial smooth-minimum (standard SDF concept, own code):
/// returns (distance, weight of the second field). The blend dips
/// below both fields near the seam, which is what makes two masses
/// read as one sculpted form.
pub fn smooth_min(a: f32, b: f32, k: f32) -> (f32, f32) {
    if k <= 1e-6 {
        return if a <= b { (a, 0.0) } else { (b, 1.0) };
    }
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    (mix(b, a, h) - k * h * (1.0 - h), h)
}

#[derive(Clone, Debug, Default)]
pub struct SdfScene {
    pub primitives: Vec<SdfPrimitive>,
    bounds: Vec<(Vec3, f32)>,
}

impl SdfScene {
    pub fn new() -> Self { Self::default() }

    pub fn add(&mut self, shape: SdfShape, material: SdfMaterial, blend: f32) {
        self.bounds.push(shape.bounds());
        self.primitives.push(SdfPrimitive {
            shape, material, blend, op: SdfOp::Union });
    }
    pub fn subtract(&mut self, shape: SdfShape) {
        self.bounds.push(shape.bounds());
        self.primitives.push(SdfPrimitive {
            shape, material: SdfMaterial::new(Vec3::ZERO, 1.0),
            blend: 0.0, op: SdfOp::Subtract });
    }
    pub fn ellipsoid(&mut self, c: Vec3, r: Vec3, m: SdfMaterial, blend: f32) {
        self.add(SdfShape::Ellipsoid { center: c, radii: r }, m, blend);
    }
    pub fn sphere(&mut self, c: Vec3, r: f32, m: SdfMaterial, blend: f32) {
        self.add(SdfShape::Sphere { center: c, radius: r }, m, blend);
    }
    pub fn capsule(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32,
                   m: SdfMaterial, blend: f32) {
        self.add(SdfShape::Capsule { a, b, radius_a: ra, radius_b: rb }, m, blend);
    }
    pub fn rounded_box(&mut self, c: Vec3, half: Vec3, r: f32, rot: Quat,
                       m: SdfMaterial, blend: f32) {
        self.add(SdfShape::RoundedBox { center: c, half, radius: r, rotation: rot },
                 m, blend);
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.primitives.is_empty() {
            return Err("sdf scene has no primitives".into());
        }
        for p in &self.primitives {
            p.material.validate()?;
            if !p.blend.is_finite() || p.blend < 0.0 {
                return Err("sdf blend must be finite >= 0".into());
            }
        }
        Ok(())
    }

    /// Evaluate the composed field. Bounding-sphere culling keeps
    /// ray marching affordable on CPU: a primitive whose lower-bound
    /// distance cannot beat the current field (even after its blend
    /// dip) is skipped.
    pub fn eval(&self, p: Vec3) -> SdfHit {
        let mut best = f32::INFINITY;
        let mut material = SdfMaterial::new(v(0.5, 0.5, 0.5), 0.8);
        for (prim, &(c, r)) in self.primitives.iter().zip(&self.bounds) {
            match prim.op {
                SdfOp::Union => {
                    if r.is_finite() && best.is_finite() {
                        // Skip when even the bounding-sphere lower
                        // bound cannot enter the blend band.
                        let reach = best + prim.blend + r;
                        if reach > 0.0 && (p - c).dot(p - c) > reach * reach {
                            continue;
                        }
                    }
                    let d = prim.shape.distance(p);
                    if !best.is_finite() {
                        best = d; material = prim.material;
                    } else {
                        let (nd, w) = smooth_min(best, d, prim.blend);
                        // Blend materials only inside the seam band;
                        // otherwise the nearer surface owns the color
                        // (prevents distant parts washing each other).
                        if (d - best).abs() < prim.blend.max(0.001) {
                            material = material.blend(prim.material, 1.0 - w);
                        } else if d < best {
                            material = prim.material;
                        }
                        best = nd;
                    }
                }
                SdfOp::Subtract => {
                    let d = prim.shape.distance(p);
                    best = best.max(-d);
                }
                SdfOp::Intersect => {
                    let d = prim.shape.distance(p);
                    if d > best { best = d; material = prim.material; }
                }
            }
        }
        SdfHit { distance: best, material }
    }

    pub fn distance(&self, p: Vec3) -> f32 { self.eval(p).distance }

    /// Gradient normal (central differences on the composed field,
    /// so smooth-union seams shade as one surface).
    pub fn normal(&self, p: Vec3) -> Vec3 {
        // Tetrahedral gradient: 4 field taps instead of 6.
        let e = 0.0022;
        let k1 = v(1.0, -1.0, -1.0);
        let k2 = v(-1.0, -1.0, 1.0);
        let k3 = v(-1.0, 1.0, -1.0);
        let k4 = v(1.0, 1.0, 1.0);
        (k1 * self.distance(p + k1 * e)
            + k2 * self.distance(p + k2 * e)
            + k3 * self.distance(p + k3 * e)
            + k4 * self.distance(p + k4 * e)).normalize()
    }
}

// ---------- shared hero construction helpers ----------

fn mat(r: f32, g: f32, b: f32, rough: f32) -> SdfMaterial {
    SdfMaterial::new(v(r, g, b), rough)
}

/// Eyes/brows/nose/mouth shared by heroes. `s` = face scale,
/// face front is +Z. Features use tiny blends to stay crisp.
fn add_face(s: &mut SdfScene, c: Vec3, scale: f32, iris: Vec3, happy: f32) {
    let white = mat(0.96, 0.95, 0.92, 0.18);
    let dark = mat(0.05, 0.03, 0.03, 0.35);
    for side in [-1.0f32, 1.0] {
        let eye = c + v(side * 0.21 * scale, 0.10 * scale, 0.46 * scale);
        s.ellipsoid(eye, v(0.115, 0.145, 0.085) * scale, white, 0.012);
        s.ellipsoid(eye + v(0.0, 0.0, 0.055 * scale),
                    v(0.058, 0.075, 0.045) * scale,
                    SdfMaterial { subsurface: 0.2, ..mat(iris.x, iris.y, iris.z, 0.15) },
                    0.006);
        s.ellipsoid(eye + v(0.0, 0.0, 0.088 * scale),
                    v(0.028, 0.038, 0.03) * scale, dark, 0.004);
        s.sphere(eye + v(0.03 * scale, 0.045 * scale, 0.105 * scale),
                 0.018 * scale,
                 SdfMaterial::emissive(v(1.0, 1.0, 1.0), v(1.4, 1.4, 1.4)), 0.0);
        // Brow: tapered capsule angled for determination.
        let brow_y = c.y + (0.30 + 0.03 * happy) * scale;
        s.capsule(v(c.x + side * 0.07 * scale, brow_y - 0.035 * scale,
                    c.z + 0.50 * scale),
                  v(c.x + side * 0.34 * scale, brow_y + 0.045 * scale,
                    c.z + 0.44 * scale),
                  0.035 * scale, 0.022 * scale, mat(0.10, 0.06, 0.04, 0.7), 0.01);
        // Cheek blush mass.
        s.ellipsoid(c + v(side * 0.34 * scale, -0.10 * scale, 0.40 * scale),
                    v(0.11, 0.07, 0.06) * scale,
                    SdfMaterial { subsurface: 0.8, ..mat(0.95, 0.45, 0.38, 0.55) },
                    0.05);
    }
    // Nose.
    s.ellipsoid(c + v(0.0, -0.045 * scale, 0.54 * scale),
                v(0.055, 0.07, 0.06) * scale,
                SdfMaterial { subsurface: 0.6, ..mat(0.92, 0.55, 0.42, 0.5) }, 0.03);
    // Open smile: dark cavity, teeth band, tongue.
    let mouth = c + v(0.0, -0.24 * scale, 0.47 * scale);
    s.ellipsoid(mouth, v(0.17, 0.10 + 0.03 * happy, 0.07) * scale,
                mat(0.16, 0.03, 0.05, 0.6), 0.008);
    s.rounded_box(mouth + v(0.0, 0.055 * scale, 0.045 * scale),
                  v(0.13, 0.035, 0.03) * scale, 0.02 * scale,
                  Quat::IDENTITY, mat(0.98, 0.97, 0.94, 0.25), 0.004);
    s.ellipsoid(mouth + v(0.0, -0.055 * scale, 0.04 * scale),
                v(0.10, 0.04, 0.035) * scale,
                SdfMaterial { subsurface: 0.7, ..mat(0.85, 0.25, 0.32, 0.45) }, 0.01);
}

fn add_shoe(s: &mut SdfScene, foot: Vec3, main: SdfMaterial, accent: SdfMaterial) {
    // Chunky sneaker: sole, upper, toe cap, heel tab.
    s.rounded_box(foot + v(0.0, 0.055, 0.05), v(0.17, 0.055, 0.27), 0.05,
                  Quat::IDENTITY, mat(0.94, 0.93, 0.90, 0.5), 0.02);
    s.rounded_box(foot + v(0.0, 0.16, 0.02), v(0.155, 0.11, 0.24), 0.09,
                  Quat::IDENTITY, main, 0.05);
    s.ellipsoid(foot + v(0.0, 0.13, 0.24), v(0.15, 0.09, 0.10),
                mat(0.96, 0.95, 0.92, 0.45), 0.03);
    s.rounded_box(foot + v(0.0, 0.24, -0.16), v(0.13, 0.10, 0.07), 0.05,
                  Quat::IDENTITY, accent, 0.03);
    // Lace bars.
    for i in 0..3 {
        let z = 0.16 - i as f32 * 0.09;
        s.capsule(foot + v(-0.09, 0.255 + i as f32 * 0.012, z),
                  foot + v(0.09, 0.255 + i as f32 * 0.012, z),
                  0.018, 0.018, mat(0.97, 0.96, 0.93, 0.6), 0.005);
    }
}

fn add_fist(s: &mut SdfScene, c: Vec3, skin: SdfMaterial, glove: Option<SdfMaterial>) {
    let m = glove.unwrap_or(skin);
    s.ellipsoid(c, v(0.16, 0.15, 0.16), m, 0.06);
    for i in 0..4 {
        let x = -0.105 + i as f32 * 0.07;
        s.capsule(c + v(x, 0.10, 0.10), c + v(x, -0.02, 0.155),
                  0.037, 0.034, m, 0.025);
    }
    s.capsule(c + v(0.15, -0.03, 0.08), c + v(0.10, 0.07, 0.15),
              0.04, 0.036, m, 0.03); // thumb
}

// ---------- the four fruit heroes (smooth-union sculpted) ----------

/// Muscular watermelon fighter at origin x (floor y=0).
pub fn watermelon_hero(s: &mut SdfScene, x: f32) {
    let origin = v(x, 1.72, 0.0);
    let rind = SdfMaterial::fruit(v(0.16, 0.55, 0.20), SdfPattern::MelonRind, origin);
    let skin = SdfMaterial { subsurface: 0.5, ..mat(0.20, 0.62, 0.24, 0.42) };
    // Torso/body: one big melon mass + pecs + abs, all smooth-unioned.
    s.ellipsoid(origin, v(0.62, 0.72, 0.55), rind, 0.10);
    for side in [-1.0f32, 1.0] {
        s.ellipsoid(origin + v(side * 0.27, -0.28, 0.42), v(0.27, 0.20, 0.20),
                    rind, 0.16); // pec
        for row in 0..3 {
            s.ellipsoid(origin + v(side * 0.14, -0.62 - row as f32 * 0.17, 0.40),
                        v(0.13, 0.085, 0.11), rind, 0.12); // abs
        }
        // Arm: deltoid -> bicep -> forearm -> fist (flex pose).
        let shoulder = v(x + side * 0.62, 1.95, 0.0);
        let elbow = v(x + side * 0.98, 1.55, 0.10);
        let wrist = v(x + side * 0.88, 2.05, 0.22);
        s.ellipsoid(shoulder, v(0.27, 0.29, 0.27), skin, 0.18);
        s.capsule(shoulder, elbow, 0.21, 0.16, skin, 0.14);
        s.ellipsoid(shoulder.lerp(elbow, 0.45) + v(side * 0.05, 0.06, 0.05),
                    v(0.20, 0.24, 0.20), skin, 0.16); // bicep belly
        s.capsule(elbow, wrist, 0.17, 0.13, skin, 0.12);
        s.ellipsoid(elbow.lerp(wrist, 0.4), v(0.17, 0.20, 0.17), skin, 0.14);
        add_fist(s, wrist + v(0.0, 0.16, 0.03), skin, None);
        // Wrist cuff.
        s.capsule(wrist + v(0.0, -0.10, 0.0), wrist + v(0.0, 0.02, 0.0),
                  0.155, 0.155, mat(0.75, 0.10, 0.12, 0.55), 0.03);
        // Leg: thigh -> calf -> shoe, wide stance.
        let hip = v(x + side * 0.30, 0.92, 0.0);
        let knee = v(x + side * 0.44, 0.52, 0.06);
        let ankle = v(x + side * 0.50, 0.24, 0.02);
        s.capsule(hip, knee, 0.23, 0.16, skin, 0.15);
        s.ellipsoid(hip.lerp(knee, 0.4) + v(0.0, 0.0, 0.08),
                    v(0.20, 0.26, 0.20), skin, 0.15); // quad
        s.capsule(knee, ankle, 0.16, 0.11, skin, 0.12);
        s.ellipsoid(knee.lerp(ankle, 0.35) + v(0.0, 0.02, -0.06),
                    v(0.15, 0.19, 0.15), skin, 0.13); // calf
        add_shoe(s, v(x + side * 0.50, 0.0, 0.05),
                 mat(0.78, 0.12, 0.14, 0.5), mat(0.15, 0.45, 0.18, 0.5));
    }
    // Red sash: diagonal band + knot + tails.
    let sash = mat(0.78, 0.10, 0.13, 0.6);
    s.add(SdfShape::Torus {
        center: origin + v(0.0, -0.68, 0.02), major: 0.52, minor: 0.095,
        rotation: Quat::from_euler(std::f32::consts::FRAC_PI_2 - 0.18, 0.0, -0.28),
    }, sash, 0.04);
    s.ellipsoid(v(x + 0.52, 1.02, 0.34), v(0.13, 0.11, 0.11), sash, 0.04);
    s.capsule(v(x + 0.56, 0.98, 0.30), v(x + 0.72, 0.55, 0.22),
              0.075, 0.055, sash, 0.04);
    s.capsule(v(x + 0.48, 0.96, 0.32), v(x + 0.52, 0.50, 0.26),
              0.07, 0.05, sash, 0.04);
    // Stem + leaf.
    s.capsule(origin + v(0.0, 0.68, 0.0), origin + v(0.10, 0.92, -0.04),
              0.055, 0.04, mat(0.25, 0.40, 0.15, 0.7), 0.05);
    s.ellipsoid(origin + v(0.30, 0.86, 0.0), v(0.24, 0.07, 0.13),
                SdfMaterial { subsurface: 0.6, ..mat(0.22, 0.68, 0.25, 0.5) }, 0.05);
    add_face(s, origin + v(0.0, 0.28, 0.16), 1.05, v(0.30, 0.16, 0.07), 0.4);
}

pub fn strawberry_hero(s: &mut SdfScene, x: f32) {
    let origin = v(x, 1.66, 0.0);
    let berry = SdfMaterial::fruit(v(0.88, 0.10, 0.16),
                                   SdfPattern::StrawberrySeeds, origin);
    let skin = SdfMaterial { subsurface: 0.5, ..mat(0.90, 0.16, 0.20, 0.42) };
    // Tapered berry body: wide shoulders -> pointed chin/waist.
    s.ellipsoid(origin + v(0.0, 0.18, 0.0), v(0.58, 0.58, 0.52), berry, 0.12);
    s.ellipsoid(origin + v(0.0, -0.42, 0.0), v(0.40, 0.48, 0.38), berry, 0.18);
    s.ellipsoid(origin + v(0.0, -0.82, 0.0), v(0.20, 0.28, 0.20), berry, 0.16);
    // Cape: layered flowing panels behind.
    let cape = SdfMaterial { subsurface: 0.25, ..mat(0.55, 0.05, 0.22, 0.65) };
    for (dx, dy, tilt) in [(-0.42, -0.35, 0.30), (0.0, -0.48, 0.0), (0.42, -0.35, -0.30)] {
        s.rounded_box(v(x + dx, 1.35 + dy, -0.52), v(0.34, 0.85, 0.07), 0.06,
                      Quat::from_euler(0.18, 0.0, tilt), cape, 0.08);
    }
    s.torus_collar(x, 2.18);
    // Leaf crown.
    let leaf = SdfMaterial { subsurface: 0.6, ..mat(0.18, 0.62, 0.22, 0.5) };
    for i in 0..7 {
        let a = (i as f32 / 7.0) * std::f32::consts::TAU;
        let c = origin + v(a.cos() * 0.32, 0.84, a.sin() * 0.28 - 0.06);
        s.ellipsoid(c, v(0.18, 0.055, 0.10), leaf, 0.05);
    }
    s.capsule(origin + v(0.0, 0.74, 0.0), origin + v(-0.06, 1.0, -0.03),
              0.045, 0.032, mat(0.25, 0.45, 0.16, 0.7), 0.04);
    // Gold tiara gem.
    s.sphere(origin + v(0.0, 0.62, 0.48), 0.075,
             SdfMaterial::metal(v(0.95, 0.72, 0.25), 0.18), 0.01);
    let glove = mat(0.95, 0.93, 0.88, 0.5);
    for side in [-1.0f32, 1.0] {
        let shoulder = v(x + side * 0.55, 1.92, 0.05);
        let elbow = v(x + side * 0.88, 1.62, 0.18);
        let wrist = if side < 0.0 { v(x - 0.72, 2.02, 0.38) }  // guard fist up
                    else { v(x + 0.95, 1.30, 0.30) };          // low fist
        s.ellipsoid(shoulder, v(0.22, 0.24, 0.22), skin, 0.16);
        s.capsule(shoulder, elbow, 0.165, 0.13, skin, 0.13);
        s.capsule(elbow, wrist, 0.14, 0.11, skin, 0.11);
        add_fist(s, wrist, skin, Some(glove));
        let hip = v(x + side * 0.24, 0.86, 0.0);
        let knee = v(x + side * 0.38, 0.50, 0.08);
        let ankle = v(x + side * 0.44, 0.24, 0.02);
        s.capsule(hip, knee, 0.19, 0.14, skin, 0.14);
        s.capsule(knee, ankle, 0.14, 0.10, skin, 0.11);
        add_shoe(s, v(x + side * 0.44, 0.0, 0.05),
                 mat(0.85, 0.12, 0.30, 0.5), mat(0.95, 0.75, 0.25, 0.45));
    }
    add_face(s, origin + v(0.0, 0.30, 0.18), 1.0, v(0.35, 0.12, 0.20), 0.8);
}

impl SdfScene {
    fn torus_collar(&mut self, x: f32, y: f32) {
        self.add(SdfShape::Torus {
            center: v(x, y, -0.05), major: 0.42, minor: 0.09,
            rotation: Quat::from_euler(std::f32::consts::FRAC_PI_2 - 0.35, 0.0, 0.0),
        }, mat(0.62, 0.07, 0.25, 0.6), 0.05);
    }
}

pub fn banana_hero(s: &mut SdfScene, x: f32) {
    // Curved banana body: masses along an arc, smooth-unioned.
    let peel = SdfMaterial::fruit(v(0.98, 0.78, 0.16),
                                  SdfPattern::BananaRidges, v(x, 1.7, 0.0));
    let skin = SdfMaterial { subsurface: 0.45, ..mat(0.98, 0.80, 0.22, 0.42) };
    for i in 0..7 {
        let t = i as f32 / 6.0;
        let y = 0.95 + t * 1.55;
        let bend = (t - 0.35) * (t - 0.35) * 0.55 - 0.05;
        let r = 0.40 - (t - 0.45).abs() * 0.22;
        s.ellipsoid(v(x + bend, y, 0.0), v(r, 0.34, r * 0.92), peel, 0.20);
    }
    s.capsule(v(x + 0.20, 2.52, 0.0), v(x + 0.30, 2.78, -0.03),
              0.07, 0.05, mat(0.45, 0.32, 0.14, 0.75), 0.05); // stem
    // Ninja gi: wrap panels + belt + knot tails.
    let gi = mat(0.16, 0.20, 0.46, 0.68);
    s.rounded_box(v(x - 0.28, 1.38, 0.24), v(0.19, 0.38, 0.10), 0.09,
                  Quat::from_euler(0.0, 0.0, 0.42), gi, 0.06);
    s.rounded_box(v(x + 0.30, 1.38, 0.26), v(0.19, 0.38, 0.10), 0.09,
                  Quat::from_euler(0.0, 0.0, -0.42), gi, 0.06);
    s.add(SdfShape::Torus {
        center: v(x, 1.04, 0.0), major: 0.37, minor: 0.085,
        rotation: Quat::from_euler(std::f32::consts::FRAC_PI_2, 0.0, 0.0),
    }, mat(0.80, 0.12, 0.14, 0.6), 0.03); // belt
    s.capsule(v(x + 0.30, 0.98, 0.36), v(x + 0.48, 0.62, 0.30),
              0.06, 0.045, mat(0.80, 0.12, 0.14, 0.6), 0.03);
    // Headband + flying tails.
    let band = mat(0.82, 0.10, 0.16, 0.6);
    s.add(SdfShape::Torus {
        center: v(x + 0.13, 2.34, 0.02), major: 0.34, minor: 0.075,
        rotation: Quat::from_euler(std::f32::consts::FRAC_PI_2 - 0.22, 0.0, 0.18),
    }, band, 0.03);
    s.capsule(v(x - 0.18, 2.36, -0.18), v(x - 0.72, 2.18, -0.34),
              0.055, 0.04, band, 0.03);
    s.capsule(v(x - 0.16, 2.28, -0.20), v(x - 0.66, 1.96, -0.36),
              0.05, 0.035, band, 0.03);
    s.sphere(v(x + 0.13, 2.36, 0.40), 0.065,
             SdfMaterial::metal(v(0.85, 0.87, 0.90), 0.22), 0.01); // plate
    for side in [-1.0f32, 1.0] {
        let shoulder = v(x + side * 0.42, 1.86, 0.05);
        if side < 0.0 {
            // Open palm forward (ninja strike pose).
            let elbow = v(x - 0.78, 1.70, 0.22);
            let wrist = v(x - 0.92, 1.86, 0.55);
            s.ellipsoid(shoulder, v(0.20, 0.22, 0.20), skin, 0.15);
            s.capsule(shoulder, elbow, 0.155, 0.125, skin, 0.12);
            s.capsule(elbow, wrist, 0.135, 0.105, skin, 0.11);
            s.ellipsoid(wrist + v(0.0, 0.05, 0.10), v(0.15, 0.17, 0.07), skin, 0.05);
            for i in 0..4 {
                let fx = -0.09 + i as f32 * 0.06;
                s.capsule(wrist + v(fx, 0.16, 0.14), wrist + v(fx * 1.25, 0.34, 0.16),
                          0.030, 0.026, skin, 0.02);
            }
            s.capsule(wrist + v(0.14, 0.02, 0.12), wrist + v(0.26, 0.12, 0.14),
                      0.034, 0.03, skin, 0.02);
        } else {
            // Chambered fist at hip.
            let elbow = v(x + 0.80, 1.52, 0.10);
            let wrist = v(x + 0.52, 1.18, 0.34);
            s.ellipsoid(shoulder, v(0.20, 0.22, 0.20), skin, 0.15);
            s.capsule(shoulder, elbow, 0.155, 0.125, skin, 0.12);
            s.capsule(elbow, wrist, 0.14, 0.11, skin, 0.11);
            add_fist(s, wrist, skin, None);
        }
        // Wide-stance gi pants legs.
        let hip = v(x + side * 0.22, 0.92, 0.0);
        let knee = v(x + side * 0.52, 0.55, 0.10);
        let ankle = v(x + side * 0.62, 0.24, 0.02);
        s.capsule(hip, knee, 0.21, 0.17, gi, 0.13);
        s.capsule(knee, ankle, 0.17, 0.12, gi, 0.11);
        add_shoe(s, v(x + side * 0.62, 0.0, 0.05),
                 mat(0.12, 0.14, 0.32, 0.55), mat(0.82, 0.12, 0.16, 0.5));
    }
    add_face(s, v(x + 0.10, 2.02, 0.08), 0.92, v(0.25, 0.14, 0.06), 0.2);
}

pub fn grapes_hero(s: &mut SdfScene, x: f32) {
    let origin = v(x, 1.78, 0.0);
    let tones = [v(0.42, 0.16, 0.72), v(0.50, 0.22, 0.80),
                 v(0.36, 0.12, 0.62), v(0.56, 0.28, 0.86)];
    // Cluster: layered spheres, varied tone/size, smooth-unioned
    // into one bunch with a tapered bottom.
    let rows: [(f32, i32, f32); 5] = [
        (0.52, 3, 0.30), (0.22, 4, 0.34), (-0.10, 4, 0.35),
        (-0.42, 3, 0.32), (-0.72, 2, 0.28),
    ];
    let mut n = 0usize;
    for (ry, count, r) in rows {
        for i in 0..count {
            let t = if count > 1 { i as f32 / (count - 1) as f32 } else { 0.5 };
            let gx = (t - 0.5) * (count as f32 - 1.0) * 0.42;
            let gz = ((n * 37) % 5) as f32 * 0.07 - 0.14;
            let tone = tones[n % tones.len()];
            let m = SdfMaterial::fruit(tone, SdfPattern::GrapeBloom, origin);
            s.sphere(origin + v(gx, ry, gz), r * (0.92 + (n % 3) as f32 * 0.06),
                     m, 0.14);
            n += 1;
        }
        // Back layer for volume.
        s.sphere(origin + v(0.0, ry - 0.05, -0.34), r * 0.95,
                 SdfMaterial::fruit(tones[n % 4], SdfPattern::GrapeBloom, origin),
                 0.14);
        n += 1;
    }
    let skin = SdfMaterial { subsurface: 0.5, ..mat(0.48, 0.22, 0.78, 0.42) };
    // Leaf + curly stem.
    let leaf = SdfMaterial { subsurface: 0.6, ..mat(0.20, 0.64, 0.24, 0.5) };
    s.ellipsoid(origin + v(0.34, 0.88, 0.0), v(0.34, 0.08, 0.20), leaf, 0.06);
    s.ellipsoid(origin + v(-0.28, 0.84, -0.06), v(0.26, 0.07, 0.16), leaf, 0.06);
    let mut prev = origin + v(0.0, 0.82, 0.0);
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        let p = origin + v((t * 4.2).sin() * 0.16, 0.82 + t * 0.42,
                           (t * 4.2).cos() * 0.08);
        s.capsule(prev, p, 0.045, 0.034, mat(0.35, 0.42, 0.16, 0.7), 0.04);
        prev = p;
    }
    // Sunglasses: chunky frames, glossy lenses, shine streaks.
    let frame = mat(0.06, 0.06, 0.09, 0.35);
    let lens = SdfMaterial::metal(v(0.22, 0.34, 0.62), 0.10);
    for side in [-1.0f32, 1.0] {
        let c = origin + v(side * 0.29, 0.32, 0.54);
        s.rounded_box(c, v(0.215, 0.145, 0.05), 0.045, Quat::IDENTITY, frame, 0.015);
        s.rounded_box(c + v(0.0, 0.0, 0.04), v(0.18, 0.11, 0.028), 0.035,
                      Quat::IDENTITY, lens, 0.01);
        s.capsule(c + v(-0.12, 0.08, 0.085), c + v(0.02, -0.06, 0.085),
                  0.022, 0.022,
                  SdfMaterial::emissive(v(0.9, 0.95, 1.0), v(0.7, 0.8, 0.9)), 0.0);
        s.capsule(c + v(side * 0.24, 0.08, -0.02),
                  origin + v(side * 0.72, 0.42, -0.30),
                  0.035, 0.03, frame, 0.01); // temple arm
    }
    s.rounded_box(origin + v(0.0, 0.40, 0.55), v(0.10, 0.035, 0.04), 0.03,
                  Quat::IDENTITY, frame, 0.01); // bridge
    // Smile under the glasses (mouth only; eyes hidden by design).
    let mouth = origin + v(0.0, -0.28, 0.50);
    s.ellipsoid(mouth, v(0.20, 0.11, 0.08), mat(0.18, 0.04, 0.10, 0.6), 0.01);
    s.rounded_box(mouth + v(0.0, 0.06, 0.05), v(0.15, 0.04, 0.03), 0.02,
                  Quat::IDENTITY, mat(0.98, 0.97, 0.94, 0.25), 0.005);
    s.ellipsoid(mouth + v(0.0, -0.06, 0.045), v(0.11, 0.045, 0.04),
                SdfMaterial { subsurface: 0.7, ..mat(0.85, 0.30, 0.45, 0.45) }, 0.01);
    for side in [-1.0f32, 1.0] {
        let shoulder = v(x + side * 0.68, 1.80, 0.05);
        let elbow = v(x + side * 1.0, 1.52, 0.16);
        let wrist = v(x + side * 0.92, 1.92, 0.36);
        s.ellipsoid(shoulder, v(0.21, 0.23, 0.21), skin, 0.16);
        s.capsule(shoulder, elbow, 0.16, 0.13, skin, 0.13);
        s.capsule(elbow, wrist, 0.14, 0.11, skin, 0.11);
        // Thumbs-up fist.
        s.ellipsoid(wrist, v(0.155, 0.145, 0.155), skin, 0.06);
        for i in 0..4 {
            let fx = -0.10 + i as f32 * 0.067;
            s.capsule(wrist + v(fx, 0.09, 0.10), wrist + v(fx, -0.03, 0.15),
                      0.036, 0.033, skin, 0.025);
        }
        s.capsule(wrist + v(-side * 0.13, 0.02, 0.10),
                  wrist + v(-side * 0.16, 0.30, 0.13),
                  0.045, 0.04, skin, 0.03); // thumb up
        let hip = v(x + side * 0.26, 0.88, 0.0);
        let knee = v(x + side * 0.42, 0.52, 0.07);
        let ankle = v(x + side * 0.48, 0.24, 0.02);
        s.capsule(hip, knee, 0.20, 0.15, skin, 0.14);
        s.capsule(knee, ankle, 0.15, 0.11, skin, 0.12);
        add_shoe(s, v(x + side * 0.48, 0.0, 0.05),
                 mat(0.45, 0.18, 0.75, 0.5), mat(0.95, 0.80, 0.25, 0.45));
    }
}

/// Studio set + all four heroes: the SDF/PBR benchmark scene.
pub fn fruit_heroes_sdf_scene() -> SdfScene {
    let mut s = SdfScene::new();
    // Reflective studio floor + backdrop wall (pattern-shaded).
    let mut floor = mat(0.30, 0.28, 0.40, 0.32);
    floor.metallic = 0.05;
    floor.pattern = SdfPattern::StudioFloor;
    s.add(SdfShape::Plane { normal: Vec3::Y, offset: 0.0 }, floor, 0.0);
    let mut wall = mat(0.44, 0.40, 0.64, 0.85);
    wall.pattern = SdfPattern::StudioWall;
    s.add(SdfShape::Plane { normal: v(0.0, 0.0, 1.0), offset: -2.6 }, wall, 0.0);
    watermelon_hero(&mut s, -3.45);
    strawberry_hero(&mut s, -1.15);
    banana_hero(&mut s, 1.15);
    grapes_hero(&mut s, 3.45);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooth_union_melts_seam() {
        // Midpoint between two spheres: hard union distance is the
        // gap; smooth union dips below it (the sculpted melt).
        let (hard, _) = smooth_min(0.10, 0.10, 0.0);
        let (smooth, w) = smooth_min(0.10, 0.10, 0.20);
        assert!((hard - 0.10).abs() < 1e-6);
        assert!(smooth < hard - 0.04, "smooth {smooth} vs hard {hard}");
        assert!((w - 0.5).abs() < 1e-6);
        // Far from the seam the nearer field wins untouched.
        let (d, w) = smooth_min(-0.5, 0.4, 0.2);
        assert!((d + 0.5).abs() < 1e-6 && (w - 1.0).abs() < 1e-6);
    }

    #[test]
    fn primitive_distances() {
        let sphere = SdfShape::Sphere { center: Vec3::ZERO, radius: 1.0 };
        assert!((sphere.distance(v(2.0, 0.0, 0.0)) - 1.0).abs() < 1e-6);
        assert!(sphere.distance(Vec3::ZERO) < 0.0);
        let cap = SdfShape::Capsule { a: v(0.0, 0.0, 0.0), b: v(0.0, 2.0, 0.0),
                                      radius_a: 0.5, radius_b: 0.25 };
        assert!((cap.distance(v(0.5, 0.0, 0.0))).abs() < 1e-6);
        assert!((cap.distance(v(0.25, 2.0, 0.0))).abs() < 1e-6);
        let ell = SdfShape::Ellipsoid { center: Vec3::ZERO, radii: v(2.0, 1.0, 1.0) };
        assert!(ell.distance(v(2.0, 0.0, 0.0)).abs() < 1e-5);
        assert!(ell.distance(v(0.0, 1.0, 0.0)).abs() < 1e-5);
        let bx = SdfShape::RoundedBox { center: Vec3::ZERO, half: v(0.5, 0.5, 0.5),
                                        radius: 0.1, rotation: Quat::IDENTITY };
        assert!((bx.distance(v(0.6, 0.0, 0.0))).abs() < 1e-6);
    }

    #[test]
    fn heroes_scene_valid_and_solid() {
        let scene = fruit_heroes_sdf_scene();
        scene.validate().unwrap();
        assert!(scene.primitives.len() > 220,
                "primitives {}", scene.primitives.len());
        // Hero centres are inside the field; empty space is outside.
        for x in [-3.45, -1.15, 1.15, 3.45] {
            assert!(scene.distance(v(x, 1.7, 0.0)) < 0.0, "hero at {x} hollow");
        }
        assert!(scene.distance(v(0.0, 3.4, 0.0)) > 0.2);
        // Normals point outward on the watermelon belly.
        let p = v(-3.45, 1.72, 0.55);
        let n = scene.normal(p);
        assert!(n.z > 0.7 && n.length() > 0.99, "normal {n:?}");
    }

    #[test]
    fn material_validation_names_bad_field() {
        let mut m = SdfMaterial::new(v(1.0, 0.0, 0.0), 1.4);
        assert!(m.validate().unwrap_err().contains("roughness"));
        m.roughness = 0.4; m.metallic = -0.1;
        assert!(m.validate().unwrap_err().contains("metallic"));
    }
}
