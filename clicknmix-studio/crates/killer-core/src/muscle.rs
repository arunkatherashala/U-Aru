//! Muscle deformation (K Studios item 36).
//!
//! A muscle is a segment (origin -> insertion) with a belly radius.
//! Activation bulges vertices radially around the belly (profile
//! peaks mid-segment, zero at the attachments) and pulls them
//! slightly toward the belly centre — the classic volume-preserving
//! squash-and-stretch look, without a full FEM solve (pending).

use crate::math::Vec3;
use crate::scene::Mesh;

#[derive(Clone, Debug, PartialEq)]
pub struct Muscle {
    pub name: String,
    pub origin: Vec3,
    pub insertion: Vec3,
    pub belly_radius: f32,
    /// Max radial bulge at full activation (world units).
    pub max_bulge: f32,
    /// 0 = relaxed, 1 = fully flexed.
    pub activation: f32,
}
impl Muscle {
    pub fn new(name: &str, origin: Vec3, insertion: Vec3,
               belly_radius: f32, max_bulge: f32) -> Self {
        Self { name: name.into(), origin, insertion,
               belly_radius: belly_radius.max(0.01),
               max_bulge: max_bulge.max(0.0), activation: 0.0 }
    }
    pub fn length(&self) -> f32 { (self.insertion - self.origin).length() }
    /// Activation from a joint angle: flexing past `rest_deg`
    /// toward `max_deg` ramps 0 -> 1.
    pub fn activation_for_angle(angle_deg: f32, rest_deg: f32, max_deg: f32) -> f32 {
        if (max_deg - rest_deg).abs() < 1e-6 { return 0.0; }
        ((angle_deg - rest_deg) / (max_deg - rest_deg)).clamp(0.0, 1.0)
    }
    /// Belly profile: 0 at attachments, 1 mid-segment.
    pub fn profile(t: f32) -> f32 {
        // sin(PI) is a hair below zero in f32, and a negative base is NaN.
        (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin().max(0.0).powf(1.5)
    }
    /// Deform a mesh in place. Returns vertices moved.
    pub fn deform(&self, mesh: &mut Mesh) -> usize {
        let act = self.activation.clamp(0.0, 1.0);
        if act <= 0.0 || self.max_bulge <= 0.0 { return 0; }
        let axis = self.insertion - self.origin;
        let len2 = axis.dot(axis).max(1e-8);
        let centre = (self.origin + self.insertion) * 0.5;
        let mut moved = 0;
        for i in 0..mesh.positions.len() {
            let p = mesh.positions[i];
            let t = ((p - self.origin).dot(axis) / len2).clamp(0.0, 1.0);
            let on_axis = self.origin + axis * t;
            let radial = p - on_axis;
            let dist = radial.length();
            // Gaussian falloff around the belly.
            let fall = (-(dist / self.belly_radius).powi(2)).exp();
            let amount = act * self.max_bulge * Self::profile(t) * fall;
            if amount < 1e-5 { continue; }
            let dir = if dist > 1e-5 { radial * (1.0 / dist) }
                      else { mesh.normals.get(i).copied().unwrap_or(Vec3::Y) };
            // Bulge out + slight pull toward belly centre (shortening).
            mesh.positions[i] = p + dir * amount
                + (centre - p) * (0.08 * act * Self::profile(t) * fall);
            moved += 1;
        }
        if moved > 0 { mesh.recompute_smooth_normals(); }
        moved
    }
    /// Fibre sample points along the belly (debug/groom guides).
    pub fn fibre_points(&self, count: usize) -> Vec<Vec3> {
        (0..count.max(2)).map(|i| {
            let t = i as f32 / (count.max(2) - 1) as f32;
            let r = self.belly_radius * Self::profile(t)
                * (1.0 + 0.5 * self.activation.clamp(0.0, 1.0));
            self.origin.lerp(self.insertion, t) + Vec3::new(r, 0.0, 0.0)
        }).collect()
    }
}

#[derive(Clone, Debug, Default)]
pub struct MuscleSystem { pub muscles: Vec<Muscle> }
impl MuscleSystem {
    pub fn add(&mut self, m: Muscle) { self.muscles.push(m); }
    pub fn set_activation(&mut self, name: &str, activation: f32) -> bool {
        match self.muscles.iter_mut().find(|m| m.name == name) {
            Some(m) => { m.activation = activation.clamp(0.0, 1.0); true }
            None => false,
        }
    }
    /// Apply every muscle (in order). Returns total vertex moves.
    pub fn deform(&self, mesh: &mut Mesh) -> usize {
        self.muscles.iter().map(|m| m.deform(mesh)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn arm() -> Mesh {
        // Elongated sphere: vertices along the whole segment.
        let mut m = Mesh::sphere(0.35, 20, 16);
        for p in &mut m.positions { p.y *= 2.8; }
        m.recompute_smooth_normals();
        m
    }
    fn max_radial(m: &Mesh) -> f32 {
        m.positions.iter().map(|p| (p.x * p.x + p.z * p.z).sqrt())
            .fold(0.0, f32::max)
    }
    #[test]
    fn flex_bulges_belly_relaxed_noop() {
        let mut m = Muscle::new("bicep", Vec3::new(0.0, -1.0, 0.0),
                                Vec3::new(0.0, 1.0, 0.0), 0.7, 0.30);
        let mut mesh = arm();
        let rest = max_radial(&mesh);
        assert_eq!(m.deform(&mut mesh), 0); // relaxed
        m.activation = 1.0;
        assert!(m.deform(&mut mesh) > 10);
        assert!(max_radial(&mesh) > rest + 0.08,
                "{} vs rest {rest}", max_radial(&mesh));
        // Belly (mid-height) bulges more than the ends.
        let belly = mesh.positions.iter().filter(|p| p.y.abs() < 0.25)
            .map(|p| (p.x * p.x + p.z * p.z).sqrt()).fold(0.0, f32::max);
        let ends = mesh.positions.iter().filter(|p| p.y.abs() > 0.9)
            .map(|p| (p.x * p.x + p.z * p.z).sqrt()).fold(0.0, f32::max);
        assert!(belly > ends, "belly {belly} ends {ends}");
    }
    #[test]
    fn a_vertex_on_the_attachment_stays_finite() {
        assert_eq!(Muscle::profile(1.0), 0.0);
        let mut mesh = Mesh::sphere(0.7, 20, 16);
        let (lo, hi) = mesh.bounds();
        let mut m = Muscle::new("arm", Vec3::new(0.0, lo.y, 0.0),
                                Vec3::new(0.0, hi.y, 0.0), 1.4, 0.22);
        m.activation = 1.0;
        assert!(m.deform(&mut mesh) > 0);
        assert!(mesh.positions.iter().chain(&mesh.normals)
            .all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite()));
    }
    #[test]
    fn activation_curve_and_system() {
        assert_eq!(Muscle::activation_for_angle(0.0, 10.0, 110.0), 0.0);
        assert!((Muscle::activation_for_angle(60.0, 10.0, 110.0) - 0.5).abs() < 1e-6);
        assert_eq!(Muscle::activation_for_angle(200.0, 10.0, 110.0), 1.0);
        assert!(Muscle::profile(0.5) > 0.99 && Muscle::profile(0.0) < 0.01);
        let mut sys = MuscleSystem::default();
        sys.add(Muscle::new("bicep", Vec3::new(0.0, -1.0, 0.0),
                            Vec3::new(0.0, 1.0, 0.0), 0.7, 0.3));
        assert!(sys.set_activation("bicep", 2.0)); // clamps to 1
        assert!(!sys.set_activation("nope", 1.0));
        let mut mesh = arm();
        assert!(sys.deform(&mut mesh) > 0);
        assert_eq!(sys.muscles[0].fibre_points(5).len(), 5);
    }
}
