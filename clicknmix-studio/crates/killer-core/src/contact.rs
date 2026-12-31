//! Animation contact depth (Track 3): the layer that makes a hit
//! *land* and a foot *plant* instead of sliding through the world.
//!
//! Authored in Killer (`hero.contact_point`, `hero.foot_lock`,
//! `hero.hit_contact`, `hero.weight_transfer`, `hero.muscle_flex`,
//! `hero.ground_clamp`, `hero.cape_pin`); Rust is only the solver
//! mechanism. Everything here is deterministic and closed-form per
//! frame, so the same script renders identical frames, and a hero
//! with no contact authored is byte-identical to before.
//!
//! Pieces:
//! - [`ContactPoint`]: a named sphere on a part (foot / hand / fist /
//!   kick / body), the thing that actually touches the world.
//! - [`ContactTiming`]: anticipation -> contact (hit-stop hold) ->
//!   recover curves, sampled at clip-local time.
//! - [`FootLock`]: ground clamp + world-fixed plant during the
//!   contact window (no sliding), blending in/out at the edges.
//! - [`solve_hit`]: sphere-vs-sphere distance / penetration / normal
//!   / contact point, plus [`resolve_hit`] separation and the POW
//!   trigger ([`pow_crossed`]) so the effect fires at the contact
//!   frame, at the contact point — not on a guessed timeline time.
//! - [`weight_transfer`]: centre-of-mass shift toward the support
//!   foot with left/right support weights that always sum to 1.
//! - [`muscle_activation`]: flex amount driven by the contact curve
//!   (anticipation loads, contact peaks, recover releases), feeding
//!   the existing muscle bulge (`muscle::Muscle`) / limb scale.
//! - Cape pins live on the verlet cloth (`physics::Cloth::pin`,
//!   roadmap A7): extra pinned particles beyond the shoulder row.

use crate::math::Vec3;

/// What a contact point is for. Drives defaults (radius) and which
/// solver treats it (ground vs hit).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactKind {
    Foot,
    Hand,
    Fist,
    Kick,
    Body,
}

impl ContactKind {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_lowercase().replace([' ', '-'], "_").as_str() {
            "foot" | "shoe" => Some(Self::Foot),
            "hand" | "palm" => Some(Self::Hand),
            "fist" | "punch" => Some(Self::Fist),
            "kick" => Some(Self::Kick),
            "body" | "target" => Some(Self::Body),
            _ => None,
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Self::Foot => "foot",
            Self::Hand => "hand",
            Self::Fist => "fist",
            Self::Kick => "kick",
            Self::Body => "body",
        }
    }
    /// Sensible sphere radius when Killer does not author one.
    pub fn default_radius(&self) -> f32 {
        match self {
            Self::Foot => 0.30,
            Self::Hand => 0.22,
            Self::Fist => 0.26,
            Self::Kick => 0.34,
            Self::Body => 0.90,
        }
    }
}

/// A named contact sphere attached to a part. `offset` is in world
/// units from the part pivot (unrotated approximation — the part
/// pivot is the anchor the clip already poses).
#[derive(Clone, Debug, PartialEq)]
pub struct ContactPoint {
    pub name: String,
    pub part: String,
    pub kind: ContactKind,
    pub offset: Vec3,
    pub radius: f32,
}

impl ContactPoint {
    pub fn new(name: &str, part: &str, kind: ContactKind,
               offset: Vec3, radius: f32) -> Self {
        Self {
            name: name.into(),
            part: part.into(),
            kind,
            offset,
            radius: if radius > 0.0 { radius } else { kind.default_radius() },
        }
    }
    /// World centre of the contact sphere given the part's world pos.
    pub fn world(&self, part_world: Vec3) -> Vec3 {
        part_world + self.offset
    }
}

// ---------------------------------------------------------- timing

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactPhase {
    /// Before the windup starts / after recovery ends.
    Idle,
    /// Windup: pull back, load the muscle, shift weight away.
    Anticipation,
    /// The hit-stop hold at the contact moment (impact = 1).
    Contact,
    /// Recoil / settle back to the authored pose.
    Recover,
}

impl ContactPhase {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Anticipation => "anticipation",
            Self::Contact => "contact",
            Self::Recover => "recover",
        }
    }
}

/// Anticipation / contact / recover timing inside one clip.
/// Invariant: `start < contact < end`, all inside the clip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactTiming {
    pub start: f32,
    pub contact: f32,
    pub end: f32,
}

/// One sample of the contact curves at clip-local time `t`.
/// All amounts are 0..=1; endpoints are exact zeros so a contact
/// never pops the pose at its window edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactSample {
    pub phase: ContactPhase,
    /// Windup load: 0 at `start`, 1 at the contact moment.
    pub anticipation: f32,
    /// Impact pulse: 1 through the hit-stop hold, then decays.
    pub impact: f32,
    /// Recovery progress: 0 at contact, 1 at `end`.
    pub recover: f32,
    /// Signed pose weight: negative while anticipating (pull back),
    /// +1 at contact (drive through), easing to 0 in recovery.
    /// Multiply an authored offset by this for ACR motion.
    pub weight: f32,
}

impl ContactTiming {
    pub fn new(start: f32, contact: f32, end: f32) -> Option<Self> {
        if start.is_finite() && contact.is_finite() && end.is_finite()
            && start >= 0.0 && start < contact && contact < end {
            Some(Self { start, contact, end })
        } else {
            None
        }
    }

    /// Hit-stop hold length: a few frames at 24fps, scaled down for
    /// very short recoveries so it never eats the whole recover.
    pub fn hit_stop(&self) -> f32 {
        ((self.end - self.contact) * 0.35).min(0.09)
    }

    pub fn sample(&self, t: f32) -> ContactSample {
        let smooth = |u: f32| {
            let u = u.clamp(0.0, 1.0);
            u * u * (3.0 - 2.0 * u)
        };
        if t <= self.start || t >= self.end {
            return ContactSample {
                phase: ContactPhase::Idle,
                anticipation: 0.0, impact: 0.0, recover: 0.0, weight: 0.0,
            };
        }
        if t < self.contact {
            // Anticipation: ease-in load (slow start, committed end),
            // weight pulls back to -0.45 of the drive-through offset.
            let u = (t - self.start) / (self.contact - self.start);
            let load = u * u * u;
            return ContactSample {
                phase: ContactPhase::Anticipation,
                anticipation: load,
                impact: 0.0,
                recover: 0.0,
                weight: -0.45 * smooth(u),
            };
        }
        let hold = self.hit_stop();
        if t < self.contact + hold {
            // Contact: hit-stop. Impact pinned at 1, weight drives
            // through to +1 and holds — the frame the POW fires on.
            return ContactSample {
                phase: ContactPhase::Contact,
                anticipation: 1.0,
                impact: 1.0,
                recover: 0.0,
                weight: 1.0,
            };
        }
        // Recover: impact decays fast, weight settles 1 -> 0 with an
        // ease-out so the recoil overshoots visually then rests.
        let u = (t - self.contact - hold)
            / (self.end - self.contact - hold).max(1e-6);
        let recover = smooth(u);
        ContactSample {
            phase: ContactPhase::Recover,
            anticipation: 1.0 - recover,
            impact: (1.0 - u).powi(2),
            recover,
            weight: 1.0 - recover,
        }
    }
}

// ---------------------------------------------------- ground / foot

/// Ground clamp: a contact sphere may not sink below `ground_y`.
/// Returns (clamped centre, penetration removed). Above ground is
/// an exact no-op.
pub fn ground_clamp(centre: Vec3, radius: f32, ground_y: f32) -> (Vec3, f32) {
    let floor = ground_y + radius.max(0.0);
    if centre.y >= floor {
        (centre, 0.0)
    } else {
        (Vec3::new(centre.x, floor, centre.z), floor - centre.y)
    }
}

/// A planted foot: during `[start, end]` (clip-local) the contact
/// centre is world-fixed at `plant` (x/z authored, y = ground +
/// radius), so the foot cannot slide however the body/dance layer
/// moves over it. `blend` seconds at each edge ease between the
/// authored pose and the plant so touchdown/liftoff do not pop;
/// inside the blend the plant is exact (slide = 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FootLock {
    pub plant: Vec3,
    pub start: f32,
    pub end: f32,
    pub ground_y: f32,
    pub radius: f32,
    pub blend: f32,
}

impl FootLock {
    pub fn new(plant_x: f32, plant_z: f32, start: f32, end: f32,
               ground_y: f32, radius: f32) -> Option<Self> {
        if !(plant_x.is_finite() && plant_z.is_finite()
            && ground_y.is_finite() && radius > 0.0
            && start >= 0.0 && start < end) {
            return None;
        }
        Some(Self {
            plant: Vec3::new(plant_x, ground_y + radius, plant_z),
            start, end, ground_y, radius,
            blend: ((end - start) * 0.18).min(0.08),
        })
    }

    /// Lock weight at clip-local `t`: 0 outside, 1 in the plant
    /// core, smoothstep through the edge blends.
    pub fn weight(&self, t: f32) -> f32 {
        if t <= self.start || t >= self.end {
            return 0.0;
        }
        let b = self.blend.max(1e-6);
        let u = ((t - self.start) / b).min((self.end - t) / b).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    }

    /// Apply to an authored contact centre: ground-clamp first
    /// (never under the floor), then blend toward the plant.
    /// Returns the corrected centre; the caller shifts the hero
    /// root by `corrected - authored` (root compensation), which
    /// is also the visible weight transfer over the planted foot.
    pub fn apply(&self, centre: Vec3, t: f32) -> Vec3 {
        let (clamped, _) = ground_clamp(centre, self.radius, self.ground_y);
        let w = self.weight(t);
        if w <= 0.0 {
            return clamped;
        }
        clamped.lerp(self.plant, w)
    }

    /// Horizontal slide speed of a locked foot sampled from an
    /// authored centre path: 0 in the plant core by construction.
    pub fn slide_speed(&self, a: Vec3, b: Vec3, ta: f32, tb: f32) -> f32 {
        let pa = self.apply(a, ta);
        let pb = self.apply(b, tb);
        let dt = (tb - ta).abs().max(1e-6);
        ((pb.x - pa.x).powi(2) + (pb.z - pa.z).powi(2)).sqrt() / dt
    }
}

/// Weight transfer toward a support foot: shifts the centre of
/// mass (`com`, x/z) toward `support` by `amount` (0..=1 of the
/// way, capped so the COM never passes the support point) and
/// reports (left, right) support weights from the shifted COM's
/// position between the two feet. Weights always sum to 1; a COM
/// over the left foot reads (1, 0).
pub fn weight_transfer(com: Vec3, left: Vec3, right: Vec3,
                       support: Vec3, amount: f32) -> (Vec3, f32, f32) {
    let a = amount.clamp(0.0, 1.0);
    let shifted = Vec3::new(
        com.x + (support.x - com.x) * a,
        com.y,
        com.z + (support.z - com.z) * a,
    );
    // Project the shifted COM onto the left->right axis.
    let axis = Vec3::new(right.x - left.x, 0.0, right.z - left.z);
    let len2 = axis.dot(axis);
    let u = if len2 < 1e-8 {
        0.5
    } else {
        ((shifted.x - left.x) * axis.x + (shifted.z - left.z) * axis.z)
            / len2
    }
    .clamp(0.0, 1.0);
    (shifted, 1.0 - u, u)
}

// ------------------------------------------------------------- hit

/// Sphere-vs-sphere hit solution between a striker contact point
/// (fist/foot) and a target contact point (body).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitSolution {
    /// Centre distance.
    pub distance: f32,
    /// Overlap depth: > 0 means the spheres interpenetrate.
    pub penetration: f32,
    /// Unit normal from striker to target (push direction).
    pub normal: Vec3,
    /// Surface point on the target where the hit lands (POW origin).
    pub point: Vec3,
    /// Touching or overlapping (within `touch_epsilon`).
    pub touching: bool,
}

pub fn solve_hit(striker: Vec3, striker_radius: f32,
                 target: Vec3, target_radius: f32) -> HitSolution {
    let delta = target - striker;
    let distance = delta.length();
    let normal = if distance > 1e-6 {
        delta * (1.0 / distance)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let penetration = striker_radius + target_radius - distance;
    HitSolution {
        distance,
        penetration,
        normal,
        point: target - normal * target_radius,
        touching: penetration >= -0.02,
    }
}

/// Separate an interpenetrating hit: the striker stops at the
/// target surface (share of the correction) and the target is
/// pushed along the normal (the rest) — recoil you can see.
/// `striker_share` 1 = target immovable, 0 = striker drives
/// through and only the target moves. No penetration = no-op.
pub fn resolve_hit(striker: Vec3, target: Vec3, hit: &HitSolution,
                   striker_share: f32) -> (Vec3, Vec3) {
    if hit.penetration <= 0.0 {
        return (striker, target);
    }
    let s = striker_share.clamp(0.0, 1.0);
    (
        striker - hit.normal * (hit.penetration * s),
        target + hit.normal * (hit.penetration * (1.0 - s)),
    )
}

/// POW trigger: fire exactly when the striker crosses into contact
/// (previous frame clear, this frame touching/penetrating), so the
/// burst/shockwave ignites at the contact frame and point. A
/// striker already inside at the window start also fires once
/// (`prev_distance` = infinity).
pub fn pow_crossed(prev_distance: f32, hit: &HitSolution,
                   striker_radius: f32, target_radius: f32) -> bool {
    let reach = striker_radius + target_radius;
    prev_distance > reach && hit.distance <= reach + 0.02
}

/// Muscle activation from a contact sample: anticipation loads the
/// muscle, contact peaks it, recovery releases. `base` is the
/// authored flex (0..=1); result clamps to 0..=1. Feeds
/// `muscle::Muscle::activation` or a limb bulge scale
/// ([`bulge_scale`]).
pub fn muscle_activation(sample: &ContactSample, base: f32) -> f32 {
    let driven = 0.55 * sample.anticipation + 0.45 * sample.impact;
    (base.clamp(0.0, 1.0) * driven.max(sample.impact)).clamp(0.0, 1.0)
}

/// Limb bulge scale for an activation: radial (x/z) swell with a
/// slight length squash — volume-preserving flex read.
pub fn bulge_scale(activation: f32, amount: f32) -> Vec3 {
    let a = activation.clamp(0.0, 1.0) * amount.clamp(0.0, 1.0);
    Vec3::new(1.0 + 0.22 * a, 1.0 - 0.05 * a, 1.0 + 0.22 * a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timing_curves_anticipation_contact_recover() {
        let timing = ContactTiming::new(0.2, 0.8, 1.4).unwrap();
        // Idle outside, exact zeros at the edges (no pose pop).
        for t in [0.0, 0.2, 1.4, 2.0] {
            let s = timing.sample(t);
            assert_eq!(s.phase, ContactPhase::Idle, "t={t}");
            assert_eq!(s.weight, 0.0);
            assert_eq!(s.impact, 0.0);
        }
        // Anticipation pulls back and loads, impact still 0.
        let mid = timing.sample(0.5);
        assert_eq!(mid.phase, ContactPhase::Anticipation);
        assert!(mid.weight < 0.0 && mid.anticipation > 0.0);
        assert_eq!(mid.impact, 0.0);
        // Contact moment + hit-stop hold: impact and weight pinned.
        for t in [0.8, 0.83, 0.8 + timing.hit_stop() * 0.9] {
            let s = timing.sample(t);
            assert_eq!(s.phase, ContactPhase::Contact, "t={t}");
            assert_eq!(s.impact, 1.0);
            assert_eq!(s.weight, 1.0);
        }
        assert!(timing.hit_stop() > 0.03 && timing.hit_stop() <= 0.09);
        // Recover settles monotonically back to rest.
        let mut prev = 1.0f32;
        for i in 1..=10 {
            let t = 0.9 + 0.05 * i as f32;
            let s = timing.sample(t.min(1.399));
            assert!(s.weight <= prev + 1e-6, "recover not settling");
            assert!(s.impact <= 1.0);
            prev = s.weight;
        }
        assert!(timing.sample(1.39).weight < 0.05);
        // Invalid timings rejected.
        assert!(ContactTiming::new(0.8, 0.2, 1.4).is_none());
        assert!(ContactTiming::new(0.2, 0.8, 0.8).is_none());
        assert!(ContactTiming::new(-0.1, 0.8, 1.4).is_none());
    }

    #[test]
    fn foot_lock_plants_without_sliding_and_clamps_ground() {
        let lock = FootLock::new(1.0, 0.5, 0.3, 1.1, 0.0, 0.3).unwrap();
        // Authored foot skating sideways + sinking under the floor.
        let authored = |t: f32| Vec3::new(0.2 + t * 1.5, -0.4, 0.1 + t);
        // Plant core: exact plant, zero slide, sole on the ground.
        let a = lock.apply(authored(0.6), 0.6);
        let b = lock.apply(authored(0.9), 0.9);
        assert_eq!(a, lock.plant);
        assert_eq!(b, lock.plant);
        assert_eq!(lock.slide_speed(authored(0.6), authored(0.9), 0.6, 0.9), 0.0);
        assert!((a.y - 0.3).abs() < 1e-6, "sole height {}", a.y);
        // Outside the window: only the ground clamp applies.
        let out = lock.apply(authored(0.1), 0.1);
        assert!((out.y - 0.3).abs() < 1e-6 && (out.x - 0.35).abs() < 1e-6);
        // Edge blend is continuous (no touchdown pop).
        let mut prev = lock.apply(authored(0.3), 0.3);
        for i in 1..=40 {
            let t = 0.3 + 0.01 * i as f32;
            let cur = lock.apply(authored(t), t);
            assert!((cur - prev).length() < 0.12, "plant pop at {t}");
            prev = cur;
        }
        // Ground clamp alone: above = no-op, below = lifted exactly.
        let (p, pen) = ground_clamp(Vec3::new(0.0, 2.0, 0.0), 0.3, 0.0);
        assert_eq!((p.y, pen), (2.0, 0.0));
        let (p, pen) = ground_clamp(Vec3::new(0.0, 0.1, 0.0), 0.3, 0.0);
        assert!((p.y - 0.3).abs() < 1e-6 && (pen - 0.2).abs() < 1e-6);
        assert!(FootLock::new(0.0, 0.0, 1.0, 0.5, 0.0, 0.3).is_none());
    }

    #[test]
    fn hit_solver_distance_penetration_resolve_and_pow() {
        let striker = Vec3::new(0.0, 1.5, 0.0);
        let target = Vec3::new(1.0, 1.5, 0.0);
        // Clear miss: no touch, resolve is a no-op, no POW.
        let miss = solve_hit(striker, 0.3, target, 0.5);
        assert!((miss.distance - 1.0).abs() < 1e-6);
        assert!(miss.penetration < 0.0 && !miss.touching);
        assert_eq!(resolve_hit(striker, target, &miss, 0.5), (striker, target));
        assert!(!pow_crossed(1.2, &miss, 0.3, 0.5));
        // Penetrating hit: normal, surface point, separation.
        let near = Vec3::new(0.65, 1.5, 0.0);
        let hit = solve_hit(near, 0.3, target, 0.5);
        assert!(hit.touching && (hit.penetration - 0.45).abs() < 1e-5);
        assert!((hit.normal.x - 1.0).abs() < 1e-6);
        assert!((hit.point.x - 0.5).abs() < 1e-6, "POW point {:?}", hit.point);
        let (s2, t2) = resolve_hit(near, target, &hit, 0.4);
        let after = solve_hit(s2, 0.3, t2, 0.5);
        assert!(after.penetration.abs() < 1e-5, "separated {}", after.penetration);
        assert!(t2.x > target.x, "target recoils along normal");
        // POW fires on the crossing frame only.
        assert!(pow_crossed(1.0, &hit, 0.3, 0.5));
        assert!(!pow_crossed(0.7, &hit, 0.3, 0.5), "already inside: no re-fire");
        assert!(pow_crossed(f32::INFINITY, &hit, 0.3, 0.5));
        // Coincident centres stay finite with a sane normal.
        let same = solve_hit(target, 0.3, target, 0.5);
        assert!(same.normal.length() > 0.99 && same.point.x.is_finite());
    }

    #[test]
    fn weight_transfer_and_muscle_bulge_follow_contact() {
        let left = Vec3::new(-0.5, 0.0, 0.0);
        let right = Vec3::new(0.5, 0.0, 0.0);
        let com = Vec3::new(0.0, 1.6, 0.0);
        // No transfer: centred, even weights.
        let (shifted, wl, wr) = weight_transfer(com, left, right, left, 0.0);
        assert_eq!(shifted.x, 0.0);
        assert!((wl - 0.5).abs() < 1e-6 && (wr - 0.5).abs() < 1e-6);
        // Full transfer onto the left foot: COM over it, weight (1,0).
        let (shifted, wl, wr) = weight_transfer(com, left, right, left, 1.0);
        assert!((shifted.x + 0.5).abs() < 1e-6);
        assert!((wl - 1.0).abs() < 1e-6 && wr.abs() < 1e-6);
        assert!((wl + wr - 1.0).abs() < 1e-6);
        // Half transfer reads between, height untouched.
        let (shifted, wl, _) = weight_transfer(com, left, right, right, 0.5);
        assert!((shifted.x - 0.25).abs() < 1e-6 && shifted.y == 1.6);
        assert!(wl < 0.5);
        // Muscle: relaxed at idle, loaded in anticipation, peak at
        // contact, released after recovery.
        let timing = ContactTiming::new(0.2, 0.8, 1.4).unwrap();
        assert_eq!(muscle_activation(&timing.sample(0.0), 1.0), 0.0);
        let load = muscle_activation(&timing.sample(0.7), 1.0);
        let peak = muscle_activation(&timing.sample(0.82), 1.0);
        assert!(load > 0.2 && peak > load && (peak - 1.0).abs() < 1e-6);
        assert!(muscle_activation(&timing.sample(1.39), 1.0) < 0.1);
        let bulge = bulge_scale(1.0, 1.0);
        assert!(bulge.x > 1.15 && bulge.y < 1.0, "flex swell {bulge:?}");
        assert_eq!(bulge_scale(0.0, 1.0), Vec3::ONE);
        // Contact kinds / points.
        assert_eq!(ContactKind::from_name("kick"), Some(ContactKind::Kick));
        assert_eq!(ContactKind::from_name("shoe"), Some(ContactKind::Foot));
        assert_eq!(ContactKind::from_name("elbow"), None);
        let point = ContactPoint::new("kick_foot", "RightShoe",
            ContactKind::Kick, Vec3::new(0.0, 0.0, 0.2), 0.0);
        assert_eq!(point.radius, ContactKind::Kick.default_radius());
        assert_eq!(point.world(Vec3::new(1.0, 2.0, 0.0)),
                   Vec3::new(1.0, 2.0, 0.2));
    }
}
