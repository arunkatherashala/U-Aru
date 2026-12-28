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
        Self { albedo: linear(albedo), roughness: 0.46, metallic: 0.0, subsurface: 0.55,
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
                        if prim.blend > 0.015 && (d - best).abs() < prim.blend.min(0.05) {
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
// Quality push v2 (Sai: "1000% improve"): reference proportions are
// a HUGE round body, short thick limbs, oversized fists/shoes, very
// large brown eyes under thick angled brows and a big open mouth.
// Every helper below is sized for that read, not the old noodle rig.

fn mat(r: f32, g: f32, b: f32, rough: f32) -> SdfMaterial {
    SdfMaterial::new(v(r, g, b), rough)
}
fn skin_mat(r: f32, g: f32, b: f32) -> SdfMaterial {
    SdfMaterial { subsurface: 0.55, ..mat(r, g, b, 0.48) }
}

/// Big expressive face. `c` sits inside the body front; features
/// protrude toward +Z. Mouth is a real carved cavity (subtract)
/// with recessed back wall, teeth and tongue for depth.
fn add_face(s: &mut SdfScene, c: Vec3, scale: f32, iris: Vec3,
            determination: f32, lid: SdfMaterial) {
    let white = mat(0.98, 0.97, 0.94, 0.14);
    let dark = mat(0.04, 0.025, 0.02, 0.30);
    for side in [-1.0f32, 1.0] {
        let eye = c + v(side * 0.26 * scale, 0.16 * scale, 0.30 * scale);
        s.ellipsoid(eye, v(0.165, 0.205, 0.085) * scale, white, 0.010);
        // Iris with dark limbal ring, then pupil, then catchlights.
        s.ellipsoid(eye + v(0.0, -0.01 * scale, 0.055 * scale),
                    v(0.105, 0.13, 0.06) * scale, mat(0.10, 0.05, 0.03, 0.2), 0.005);
        s.ellipsoid(eye + v(0.0, -0.01 * scale, 0.072 * scale),
                    v(0.088, 0.112, 0.055) * scale,
                    SdfMaterial { subsurface: 0.25,
                                  ..mat(iris.x, iris.y, iris.z, 0.12) }, 0.005);
        s.ellipsoid(eye + v(0.0, -0.01 * scale, 0.105 * scale),
                    v(0.045, 0.06, 0.04) * scale, dark, 0.004);
        s.sphere(eye + v(0.04 * scale, 0.065 * scale, 0.125 * scale),
                 0.020 * scale,
                 SdfMaterial::emissive(v(1.0, 1.0, 1.0), v(1.4, 1.4, 1.4)), 0.0);
        s.sphere(eye + v(-0.045 * scale, -0.055 * scale, 0.12 * scale),
                 0.011 * scale,
                 SdfMaterial::emissive(v(1.0, 1.0, 1.0), v(0.8, 0.8, 0.8)), 0.0);
        // Upper lid pressing down = determination, not googly eyes.
        s.ellipsoid(eye + v(0.0, (0.185 + 0.03 * determination) * scale,
                            0.0),
                    v(0.185, 0.065, 0.085) * scale, lid, 0.035);
        // Thick angled brow: low at the nose, high outside.
        let inner_y = c.y + (0.37 - 0.05 * determination) * scale;
        let mid_y = c.y + (0.45 + 0.01 * determination) * scale;
        let outer_y = c.y + (0.47 + 0.02 * determination) * scale;
        let brow = mat(0.06, 0.04, 0.03, 0.62);
        s.capsule(v(c.x + side * 0.09 * scale, inner_y, c.z + 0.40 * scale),
                  v(c.x + side * 0.26 * scale, mid_y, c.z + 0.40 * scale),
                  0.058 * scale, 0.052 * scale, brow, 0.012);
        s.capsule(v(c.x + side * 0.26 * scale, mid_y, c.z + 0.40 * scale),
                  v(c.x + side * 0.42 * scale, outer_y, c.z + 0.33 * scale),
                  0.052 * scale, 0.034 * scale, brow, 0.012);
    }
    // Small rounded nose bump in skin tone.
    s.ellipsoid(c + v(0.0, -0.10 * scale, 0.46 * scale),
                v(0.045, 0.058, 0.045) * scale, lid, 0.04);
    // Big open mouth: carve, then build inside the cavity.
    let mouth = c + v(0.0, -0.50 * scale, 0.36 * scale);
    s.subtract(SdfShape::Ellipsoid {
        center: mouth, radii: v(0.30, 0.20, 0.16) * scale });
    s.ellipsoid(mouth + v(0.0, -0.02 * scale, -0.12 * scale),
                v(0.28, 0.18, 0.08) * scale, mat(0.24, 0.03, 0.06, 0.55), 0.006);
    // Upper teeth: a curved band following the smile arc, recessed
    // inside the cavity (not a floating white bar).
    for i in 0..7 {
        let t = i as f32 / 6.0 - 0.5;
        s.ellipsoid(mouth + v(t * 0.36 * scale,
                              (0.105 - t.abs() * 0.06) * scale, -0.06 * scale),
                    v(0.045, 0.028, 0.032) * scale,
                    mat(0.99, 0.98, 0.95, 0.22), 0.012);
    }
    s.ellipsoid(mouth + v(0.0, -0.145 * scale, -0.02 * scale),
                v(0.15, 0.055, 0.055) * scale,
                SdfMaterial { subsurface: 0.75, ..mat(0.94, 0.32, 0.36, 0.38) }, 0.008);

}

fn rot_y(p: Vec3, ang: f32) -> Vec3 {
    let (s, c) = ang.sin_cos();
    v(p.x * c + p.z * s, p.y, -p.x * s + p.z * c)
}

/// Oversized chunky sneaker, yawed outward like the reference.
fn add_shoe(s: &mut SdfScene, foot: Vec3, main: SdfMaterial,
            accent: SdfMaterial, yaw: f32) {
    let rot = Quat::from_euler(0.0, yaw, 0.0);
    let at = |p: Vec3| foot + rot_y(p, yaw);
    let white = mat(0.97, 0.96, 0.93, 0.42);
    s.rounded_box(at(v(0.0, 0.065, 0.07)), v(0.16, 0.02, 0.30), 0.05,
                  rot, white, 0.02);                       // thick sole
    s.rounded_box(at(v(0.0, 0.21, 0.03)), v(0.13, 0.085, 0.24), 0.07,
                  rot, main, 0.05);                        // upper
    s.ellipsoid(at(v(0.0, 0.14, 0.31)), v(0.18, 0.10, 0.12),
                white, 0.03);                              // toe cap
    s.rounded_box(at(v(0.0, 0.28, -0.20)), v(0.12, 0.08, 0.04), 0.05,
                  rot, accent, 0.03);                      // ankle collar
    for i in 0..3 {                                        // laces
        let z = 0.20 - i as f32 * 0.11;
        let y = 0.355 + i as f32 * 0.02;
        s.capsule(at(v(-0.115, y, z)), at(v(0.115, y, z)),
                  0.024, 0.024, white, 0.005);
    }
    for side in [-1.0f32, 1.0] {                           // side stripe
        s.capsule(at(v(side * 0.205, 0.17, -0.16)),
                  at(v(side * 0.205, 0.20, 0.22)),
                  0.028, 0.028, white, 0.005);
    }
}

/// Oversized fist with knuckle row and curled fingers.
fn add_fist(s: &mut SdfScene, c: Vec3, m: SdfMaterial) {
    s.ellipsoid(c, v(0.23, 0.21, 0.22), m, 0.06);
    for i in 0..4 {
        let x = -0.15 + i as f32 * 0.10;
        s.sphere(c + v(x, 0.145, 0.10), 0.072, m, 0.035);  // knuckle
        s.capsule(c + v(x, 0.13, 0.13), c + v(x, -0.04, 0.19),
                  0.046, 0.042, m, 0.028);                 // curled finger
    }
    s.capsule(c + v(0.18, -0.04, 0.09), c + v(0.12, 0.09, 0.18),
              0.052, 0.046, m, 0.03);                      // thumb
}

/// Thick sculpted arm: deltoid, bicep belly, forearm belly, cuff, fist.
fn add_arm(s: &mut SdfScene, shoulder: Vec3, elbow: Vec3, wrist: Vec3,
           skin: SdfMaterial, cuff: Option<SdfMaterial>,
           fist: SdfMaterial, fist_lift: f32) {
    s.ellipsoid(shoulder, v(0.30, 0.32, 0.30), skin, 0.18);
    s.capsule(shoulder, elbow, 0.24, 0.185, skin, 0.15);
    s.ellipsoid(shoulder.lerp(elbow, 0.42) + v(0.0, 0.07, 0.06),
                v(0.23, 0.27, 0.23), skin, 0.17);          // bicep
    s.capsule(elbow, wrist, 0.20, 0.155, skin, 0.13);
    s.ellipsoid(elbow.lerp(wrist, 0.38), v(0.20, 0.23, 0.20), skin, 0.15);
    if let Some(cuff) = cuff {
        s.capsule(elbow.lerp(wrist, 0.58), wrist + v(0.0, 0.12, 0.02),
                  0.245, 0.24, cuff, 0.004);               // wrist cuff
    }
    add_fist(s, wrist + v(0.0, fist_lift, 0.04), fist);
}

/// Short thick leg: quad + calf bellies into an oversized shoe.
fn add_leg(s: &mut SdfScene, hip: Vec3, knee: Vec3, ankle: Vec3,
           skin: SdfMaterial, shoe: SdfMaterial, accent: SdfMaterial,
           yaw: f32) {
    s.capsule(hip, knee, 0.30, 0.22, skin, 0.16);
    s.ellipsoid(hip.lerp(knee, 0.38) + v(0.0, 0.02, 0.09),
                v(0.27, 0.32, 0.27), skin, 0.16);          // quad
    s.capsule(knee, ankle, 0.21, 0.145, skin, 0.13);
    s.ellipsoid(knee.lerp(ankle, 0.32) + v(0.0, 0.03, -0.07),
                v(0.18, 0.22, 0.18), skin, 0.14);          // calf
    add_shoe(s, v(ankle.x, 0.0, ankle.z + 0.04), shoe, accent, yaw);
}

// ---------- the four fruit heroes (smooth-union sculpted) ----------

/// Muscular watermelon fighter: huge round rind body, flex pose.
pub fn watermelon_hero(s: &mut SdfScene, x: f32, z: f32) {
    let origin = v(x, 1.94, z);
    let rind = SdfMaterial::fruit(v(0.30, 0.72, 0.26), SdfPattern::MelonRind, origin);
    let skin = skin_mat(0.33, 0.73, 0.26);
    s.ellipsoid(origin, v(0.80, 0.84, 0.68), rind, 0.10);
    // Trapezius shelf so arms grow out of the body, not stick on.
    s.ellipsoid(origin + v(0.0, 0.42, -0.05), v(0.66, 0.42, 0.52), rind, 0.22);
    let cuff = mat(0.85, 0.08, 0.12, 0.52);
    for side in [-1.0f32, 1.0] {
        add_arm(s, v(x + side * 0.72, 2.14, z),
                v(x + side * 1.06, 1.68, z + 0.14),
                v(x + side * 0.96, 2.24, z + 0.30),
                skin, Some(cuff), skin, 0.20);
        add_leg(s, v(x + side * 0.38, 1.12, z),
                v(x + side * 0.56, 0.66, z + 0.08),
                v(x + side * 0.62, 0.32, z + 0.02),
                skin, mat(0.88, 0.10, 0.14, 0.46),
                mat(0.16, 0.55, 0.20, 0.5), side * 0.38);
    }
    // Red sash low on the belly + knot + hanging tails.
    let sash = mat(0.86, 0.09, 0.13, 0.55);
    for i in 0..8 {
        let a0 = -1.05 + i as f32 * 0.30;
        let a1 = a0 + 0.32;
        let pt = |a: f32| v(x + a.sin() * 0.66,
                            1.34 - a.cos() * 0.05 + a * 0.045,
                            z + a.cos() * 0.50);
        s.capsule(pt(a0), pt(a1), 0.095, 0.095, sash, 0.03);
    }
    s.ellipsoid(v(x + 0.28, 1.28, z + 0.44), v(0.13, 0.11, 0.11), sash, 0.04);
    s.capsule(v(x + 0.32, 1.22, z + 0.42), v(x + 0.44, 0.72, z + 0.36),
              0.075, 0.052, sash, 0.04);
    s.capsule(v(x + 0.22, 1.20, z + 0.44), v(x + 0.26, 0.66, z + 0.40),
              0.07, 0.048, sash, 0.04);
    // Curled stem.
    s.capsule(origin + v(0.0, 0.80, 0.0), origin + v(0.14, 1.02, -0.04),
              0.06, 0.045, mat(0.28, 0.45, 0.16, 0.7), 0.05);
    s.capsule(origin + v(0.14, 1.02, -0.04), origin + v(0.34, 1.04, 0.02),
              0.045, 0.035, mat(0.32, 0.52, 0.18, 0.7), 0.04);
    add_face(s, origin + v(0.0, 0.30, 0.20), 1.18, v(0.42, 0.20, 0.06), 0.9,
             skin_mat(0.24, 0.60, 0.20));
}

pub fn strawberry_hero(s: &mut SdfScene, x: f32, z: f32) {
    let origin = v(x, 2.04, z);
    let berry = SdfMaterial::fruit(v(0.90, 0.08, 0.12),
                                   SdfPattern::StrawberrySeeds, origin);
    let skin = skin_mat(0.92, 0.14, 0.18);
    s.ellipsoid(origin + v(0.0, 0.16, 0.0), v(0.72, 0.68, 0.60), berry, 0.12);
    s.ellipsoid(origin + v(0.0, -0.48, 0.0), v(0.50, 0.54, 0.44), berry, 0.20);
    s.ellipsoid(origin + v(0.0, -0.96, 0.0), v(0.23, 0.32, 0.23), berry, 0.18);
    // Cape: wide layered panels flowing behind.
    let cape = SdfMaterial { subsurface: 0.25, ..mat(0.72, 0.04, 0.10, 0.60) };
    for (dx, dy, tilt) in [(-0.52, -0.30, 0.34), (0.0, -0.44, 0.0), (0.52, -0.30, -0.34)] {
        s.rounded_box(v(x + dx, 1.42 + dy, z - 0.58), v(0.40, 0.95, 0.08), 0.07,
                      Quat::from_euler(0.16, 0.0, tilt), cape, 0.08);
    }
    s.add(SdfShape::Torus {
        center: v(x, 2.30, z - 0.06), major: 0.48, minor: 0.10,
        rotation: Quat::from_euler(std::f32::consts::FRAC_PI_2 - 0.35, 0.0, 0.0),
    }, mat(0.78, 0.05, 0.12, 0.58), 0.05);
    // Leaf crown: big pointed leaves radiating on top.
    let leaf = skin_mat(0.20, 0.66, 0.24);
    for i in 0..9 {
        let a = (i as f32 / 9.0) * std::f32::consts::TAU;
        let base_pt = origin + v(a.cos() * 0.16, 0.78, a.sin() * 0.14 - 0.04);
        let tip = origin + v(a.cos() * 0.62, 1.02, a.sin() * 0.50 - 0.04);
        s.capsule(base_pt, tip, 0.11, 0.02, leaf, 0.04);
    }
    s.capsule(origin + v(0.0, 0.80, 0.0), origin + v(-0.08, 1.10, -0.03),
              0.05, 0.036, mat(0.28, 0.50, 0.18, 0.7), 0.04);
    s.sphere(origin + v(0.0, 0.66, 0.54), 0.085,
             SdfMaterial::metal(v(0.98, 0.75, 0.28), 0.16), 0.01);
    let glove = mat(0.97, 0.95, 0.90, 0.48);
    // Guard fist up (left), power fist low (right).
    add_arm(s, v(x - 0.64, 2.06, z + 0.06), v(x - 0.98, 1.78, z + 0.26),
            v(x - 0.82, 2.20, z + 0.44), skin, None, glove, 0.10);
    add_arm(s, v(x + 0.64, 2.06, z + 0.06), v(x + 1.00, 1.74, z + 0.20),
            v(x + 1.04, 1.34, z + 0.38), skin, None, glove, 0.02);
    for side in [-1.0f32, 1.0] {
        add_leg(s, v(x + side * 0.28, 0.98, z),
                v(x + side * 0.46, 0.60, z + 0.08),
                v(x + side * 0.52, 0.32, z + 0.02),
                skin, mat(0.90, 0.10, 0.16, 0.46),
                mat(0.97, 0.96, 0.93, 0.45), side * 0.34);
    }
    add_face(s, origin + v(0.0, 0.30, 0.20), 1.08, v(0.40, 0.14, 0.22), 0.55, skin);
}

pub fn banana_hero(s: &mut SdfScene, x: f32, z: f32) {
    let peel = SdfMaterial::fruit(v(1.0, 0.80, 0.18),
                                  SdfPattern::BananaRidges, v(x, 1.85, z));
    let skin = skin_mat(1.0, 0.82, 0.26);
    // Thick curved banana body along an arc.
    for i in 0..8 {
        let t = i as f32 / 7.0;
        let y = 1.02 + t * 1.72;
        let bend = (t - 0.38) * (t - 0.38) * 0.62 - 0.06;
        let r = 0.52 - (t - 0.45).abs() * 0.26;
        s.ellipsoid(v(x + bend, y, z), v(r, 0.38, r * 0.92), peel, 0.22);
    }
    s.capsule(v(x + 0.24, 2.78, z), v(x + 0.36, 3.04, z - 0.03),
              0.08, 0.055, mat(0.48, 0.34, 0.15, 0.75), 0.05);
    // Ninja gi wrap + belt.
    let gi = mat(0.07, 0.07, 0.10, 0.62);
    s.ellipsoid(v(x - 0.02, 1.18, z + 0.02), v(0.48, 0.34, 0.42), gi, 0.10);
    s.rounded_box(v(x - 0.26, 1.52, z + 0.34), v(0.13, 0.34, 0.05), 0.06,
                  Quat::from_euler(0.0, 0.0, 0.50), gi, 0.05);
    s.rounded_box(v(x + 0.28, 1.52, z + 0.36), v(0.13, 0.34, 0.05), 0.06,
                  Quat::from_euler(0.0, 0.0, -0.50), gi, 0.05);
    s.add(SdfShape::Torus {
        center: v(x, 1.10, z), major: 0.41, minor: 0.085,
        rotation: Quat::from_euler(std::f32::consts::FRAC_PI_2, 0.0, 0.0),
    }, mat(0.08, 0.08, 0.11, 0.58), 0.03);
    s.capsule(v(x + 0.36, 1.04, z + 0.42), v(x + 0.56, 0.64, z + 0.34),
              0.07, 0.052, mat(0.08, 0.08, 0.11, 0.58), 0.03);
    // Headband + flying tails + steel plate.
    let band = mat(0.07, 0.07, 0.10, 0.58);
    s.add(SdfShape::Torus {
        center: v(x + 0.18, 2.74, z + 0.02), major: 0.37, minor: 0.085,
        rotation: Quat::from_euler(std::f32::consts::FRAC_PI_2, 0.0, 0.0),
    }, band, 0.03);
    s.capsule(v(x - 0.16, 2.76, z - 0.20), v(x - 0.86, 2.62, z - 0.38),
              0.065, 0.045, band, 0.03);
    s.capsule(v(x - 0.14, 2.66, z - 0.22), v(x - 0.78, 2.36, z - 0.40),
              0.058, 0.04, band, 0.03);
    s.sphere(v(x + 0.18, 2.74, z + 0.42), 0.065,
             SdfMaterial::metal(v(0.88, 0.90, 0.93), 0.20), 0.01);
    // Open palm strike (left), chambered fist (right).
    let shoulder = v(x - 0.50, 2.02, z + 0.06);
    let elbow = v(x - 0.90, 1.86, z + 0.28);
    let wrist = v(x - 1.02, 2.04, z + 0.62);
    s.ellipsoid(shoulder, v(0.26, 0.28, 0.26), skin, 0.16);
    s.capsule(shoulder, elbow, 0.20, 0.16, skin, 0.13);
    s.capsule(elbow, wrist, 0.17, 0.135, skin, 0.12);
    s.ellipsoid(wrist + v(0.0, 0.06, 0.12), v(0.18, 0.20, 0.08), skin, 0.05);
    for i in 0..4 {
        let fx = -0.11 + i as f32 * 0.073;
        s.capsule(wrist + v(fx, 0.19, 0.16), wrist + v(fx * 1.3, 0.42, 0.18),
                  0.036, 0.031, skin, 0.02);
    }
    s.capsule(wrist + v(0.17, 0.02, 0.14), wrist + v(0.31, 0.15, 0.16),
              0.04, 0.035, skin, 0.02);
    add_arm(s, v(x + 0.50, 2.02, z + 0.06), v(x + 0.92, 1.66, z + 0.14),
            v(x + 0.62, 1.26, z + 0.42), skin, None, skin, 0.02);
    for side in [-1.0f32, 1.0] {
        add_leg(s, v(x + side * 0.26, 0.98, z),
                v(x + side * 0.58, 0.62, z + 0.10),
                v(x + side * 0.68, 0.32, z + 0.02),
                gi, mat(0.08, 0.08, 0.11, 0.52),
                mat(0.98, 0.80, 0.20, 0.5), side * 0.42);
    }
    add_face(s, v(x + 0.12, 2.16, z + 0.10), 1.02, v(0.30, 0.16, 0.06), 0.75, skin);
}

pub fn grapes_hero(s: &mut SdfScene, x: f32, z: f32) {
    let origin = v(x, 1.98, z);
    let tones = [v(0.46, 0.18, 0.78), v(0.54, 0.24, 0.86),
                 v(0.40, 0.14, 0.68), v(0.60, 0.30, 0.90)];
    let rows: [(f32, i32, f32); 5] = [
        (0.58, 3, 0.36), (0.24, 4, 0.41), (-0.12, 4, 0.42),
        (-0.48, 3, 0.38), (-0.80, 2, 0.33),
    ];
    let mut n = 0usize;
    for (ry, count, r) in rows {
        for i in 0..count {
            let t = if count > 1 { i as f32 / (count - 1) as f32 } else { 0.5 };
            let gx = (t - 0.5) * (count as f32 - 1.0) * 0.50;
            let gz = ((n * 37) % 5) as f32 * 0.08 - 0.16;
            let m = SdfMaterial::fruit(tones[n % 4], SdfPattern::GrapeBloom, origin);
            s.sphere(origin + v(gx, ry, gz), r * (0.94 + (n % 3) as f32 * 0.05),
                     m, 0.13);
            n += 1;
        }
        s.sphere(origin + v(0.0, ry - 0.06, -0.40), r * 0.98,
                 SdfMaterial::fruit(tones[n % 4], SdfPattern::GrapeBloom, origin),
                 0.13);
        n += 1;
    }
    let skin = skin_mat(0.52, 0.24, 0.82);
    let leaf = skin_mat(0.22, 0.68, 0.26);
    s.ellipsoid(origin + v(0.40, 0.98, 0.0), v(0.40, 0.09, 0.24), leaf, 0.06);
    s.ellipsoid(origin + v(-0.33, 0.94, -0.06), v(0.31, 0.08, 0.19), leaf, 0.06);
    let mut prev = origin + v(0.0, 0.92, 0.0);
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        let p = origin + v((t * 4.2).sin() * 0.18, 0.92 + t * 0.46,
                           (t * 4.2).cos() * 0.09);
        s.capsule(prev, p, 0.052, 0.04, mat(0.38, 0.45, 0.17, 0.7), 0.04);
        prev = p;
    }
    // Chunky sunglasses with glossy reflective lenses.
    let frame = mat(0.05, 0.05, 0.08, 0.32);
    let lens = SdfMaterial::metal(v(0.06, 0.06, 0.10), 0.06);
    for side in [-1.0f32, 1.0] {
        let c = origin + v(side * 0.34, 0.36, 0.62);
        s.rounded_box(c, v(0.26, 0.175, 0.06), 0.055, Quat::IDENTITY, frame, 0.015);
        s.rounded_box(c + v(0.0, 0.0, 0.045), v(0.22, 0.135, 0.034), 0.045,
                      Quat::IDENTITY, lens, 0.01);
        s.capsule(c + v(-0.15, 0.10, 0.10), c + v(0.03, -0.08, 0.10),
                  0.026, 0.026,
                  SdfMaterial::emissive(v(0.92, 0.96, 1.0), v(0.9, 1.0, 1.1)), 0.0);
        s.capsule(c + v(side * 0.29, 0.10, -0.02),
                  origin + v(side * 0.84, 0.48, -0.34),
                  0.04, 0.035, frame, 0.01);
    }
    s.rounded_box(origin + v(0.0, 0.46, 0.63), v(0.12, 0.04, 0.045), 0.035,
                  Quat::IDENTITY, frame, 0.01);
    // Big grin under the glasses: carved cavity + teeth + tongue.
    let mouth = origin + v(0.0, -0.34, 0.56);
    s.subtract(SdfShape::Ellipsoid { center: mouth, radii: v(0.28, 0.20, 0.17) });
    s.ellipsoid(mouth + v(0.0, 0.0, -0.11), v(0.26, 0.18, 0.09),
                mat(0.22, 0.04, 0.14, 0.55), 0.006);
    for i in 0..5 {
        let t = i as f32 / 4.0 - 0.5;
        s.ellipsoid(mouth + v(t * 0.30, 0.125 - t.abs() * 0.06, -0.05),
                    v(0.045, 0.038, 0.03), mat(0.99, 0.98, 0.95, 0.22), 0.006);
    }
    s.ellipsoid(mouth + v(0.0, -0.105, 0.025), v(0.16, 0.075, 0.06),
                SdfMaterial { subsurface: 0.75, ..mat(0.92, 0.34, 0.52, 0.38) }, 0.008);
    for side in [-1.0f32, 1.0] {
        // Double thumbs-up, thick arms.
        let shoulder = v(x + side * 0.78, 1.98, z + 0.06);
        let elbow = v(x + side * 1.14, 1.66, z + 0.20);
        let wrist = v(x + side * 1.04, 2.08, z + 0.42);
        s.ellipsoid(shoulder, v(0.27, 0.29, 0.27), skin, 0.17);
        s.capsule(shoulder, elbow, 0.21, 0.165, skin, 0.14);
        s.capsule(elbow, wrist, 0.18, 0.14, skin, 0.12);
        s.ellipsoid(elbow.lerp(wrist, 0.4), v(0.19, 0.22, 0.19), skin, 0.14);
        let glove = mat(0.97, 0.95, 0.90, 0.48);
        s.ellipsoid(wrist, v(0.19, 0.18, 0.19), glove, 0.06);
        for i in 0..4 {
            let fx = -0.12 + i as f32 * 0.08;
            s.capsule(wrist + v(fx, 0.11, 0.12), wrist + v(fx, -0.04, 0.18),
                      0.044, 0.04, glove, 0.028);
        }
        s.capsule(wrist + v(-side * 0.15, 0.02, 0.12),
                  wrist + v(-side * 0.19, 0.38, 0.16),
                  0.055, 0.048, glove, 0.03);   // thumb up
        add_leg(s, v(x + side * 0.30, 1.00, z),
                v(x + side * 0.50, 0.62, z + 0.08),
                v(x + side * 0.56, 0.32, z + 0.02),
                skin, mat(0.50, 0.20, 0.80, 0.46),
                mat(0.98, 0.82, 0.28, 0.45), side * 0.36);
    }
}

fn studio_set(s: &mut SdfScene, floor_albedo: Vec3, wall_albedo: Vec3) {
    let mut floor = mat(floor_albedo.x, floor_albedo.y, floor_albedo.z, 0.24);
    floor.metallic = 0.08;
    floor.pattern = SdfPattern::StudioFloor;
    s.add(SdfShape::Plane { normal: Vec3::Y, offset: 0.0 }, floor, 0.0);
    let mut wall = mat(wall_albedo.x, wall_albedo.y, wall_albedo.z, 0.85);
    wall.pattern = SdfPattern::StudioWall;
    s.add(SdfShape::Plane { normal: v(0.0, 0.0, 1.0), offset: -2.7 }, wall, 0.0);
}

/// Studio set + all four heroes, staggered in depth like a team
/// poster so bodies overlap and fill the frame.
pub fn fruit_heroes_sdf_scene() -> SdfScene {
    let mut s = SdfScene::new();
    studio_set(&mut s, v(0.10, 0.34, 0.38), v(0.12, 0.52, 0.58));
    watermelon_hero(&mut s, -3.30, 0.18);
    strawberry_hero(&mut s, -1.10, -0.14);
    banana_hero(&mut s, 1.10, 0.14);
    grapes_hero(&mut s, 3.30, -0.10);
    s
}

/// Solo watermelon poster scene on a saturated green cyclorama,
/// framed like Sai's reference (hero fills ~85% of frame height).
pub fn watermelon_solo_sdf_scene() -> SdfScene {
    let mut s = SdfScene::new();
    studio_set(&mut s, v(0.20, 0.60, 0.18), v(0.24, 0.74, 0.20));
    watermelon_hero(&mut s, 0.0, 0.0);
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
        for x in [-3.30, -1.10, 1.10, 3.30] {
            assert!(scene.distance(v(x, 1.7, 0.0)) < 0.0, "hero at {x} hollow");
        }
        assert!(scene.distance(v(0.0, 3.4, 0.0)) > 0.2);
        // Normals point outward on the watermelon belly.
        let p = v(-3.30, 1.94, 0.86);
        let n = scene.normal(p);
        assert!(n.z > 0.7 && n.length() > 0.99, "normal {n:?}");
    }

    #[test]
    fn solo_scene_and_carved_mouth() {
        let scene = watermelon_solo_sdf_scene();
        scene.validate().unwrap();
        assert!(scene.distance(v(0.0, 1.94, 0.0)) < 0.0, "body hollow");
        // Mouth cavity is carved air in front of the back wall,
        // not a painted-on dark blob.
        assert!(scene.distance(v(0.0, 1.72, 0.72)) > 0.0, "mouth not carved");
        // Eye white sits proud of the rind.
        assert!(scene.distance(v(0.32, 2.43, 0.62)) < 0.05);
    }

    #[test]
    fn material_validation_names_bad_field() {
        let mut m = SdfMaterial::new(v(1.0, 0.0, 0.0), 1.4);
        assert!(m.validate().unwrap_err().contains("roughness"));
        m.roughness = 0.4; m.metallic = -0.1;
        assert!(m.validate().unwrap_err().contains("metallic"));
    }
}
