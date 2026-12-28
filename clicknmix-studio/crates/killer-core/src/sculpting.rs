//! K Studios Sculpting engine, phase 1 (missing-6 build).
//!
//! Brushes over the studio `Mesh`: Grab, Smooth, Crease, Flatten,
//! Pinch, Twist, Inflate — smooth falloff, normal recompute, an
//! undoable `SculptSession`, and multiresolution detail storage
//! (base + per-vertex delta, the way real sculptors keep levels).

use crate::math::Vec3;
use crate::scene::Mesh;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brush { Grab, Smooth, Crease, Flatten, Pinch, Twist, Inflate }

pub const BRUSHES: [&str; 7] =
    ["grab", "smooth", "crease", "flatten", "pinch", "twist", "inflate"];

impl Brush {
    pub fn from_name(name: &str) -> Result<Brush, String> {
        Ok(match name {
            "grab" => Brush::Grab, "smooth" => Brush::Smooth,
            "crease" => Brush::Crease, "flatten" => Brush::Flatten,
            "pinch" => Brush::Pinch, "twist" => Brush::Twist,
            "inflate" => Brush::Inflate,
            other => return Err(format!("unknown brush '{other}' (have {})", BRUSHES.join(", "))),
        })
    }
}

fn falloff(distance: f32, radius: f32) -> f32 {
    if distance >= radius { return 0.0; }
    let t = 1.0 - distance / radius;
    t * t * (3.0 - 2.0 * t) // smoothstep
}

/// One brush dab. `direction` is used by Grab (drag vector) and
/// Twist (axis); other brushes use the surface normal / center.
/// Returns how many vertices moved.
pub fn apply_brush(mesh: &mut Mesh, brush: Brush, center: Vec3,
                   radius: f32, strength: f32, direction: Vec3) -> usize {
    if radius <= 0.0 || strength == 0.0 { return 0; }
    let original = mesh.positions.clone();
    // Neighbour average for Smooth (from index adjacency).
    let mut moved = 0;
    for i in 0..mesh.positions.len() {
        let p = original[i];
        let d = (p - center).length();
        let w = falloff(d, radius) * strength.clamp(-1.0, 1.0);
        if w == 0.0 { continue; }
        let normal = mesh.normals.get(i).copied().unwrap_or(Vec3::Y);
        let new_p = match brush {
            Brush::Grab => p + direction * w,
            Brush::Inflate => p + normal * (w * radius * 0.5),
            Brush::Crease => p - normal * (w * radius * 0.5),
            Brush::Pinch => p + (center - p) * (w * 0.6),
            Brush::Flatten => {
                // Project toward the plane through center with the
                // average normal approximated by direction (or Y).
                let n = if direction.length() > 0.5 { direction.normalize() } else { Vec3::Y };
                let dist = (p - center).dot(n);
                p - n * (dist * w)
            }
            Brush::Twist => {
                let axis = if direction.length() > 0.5 { direction.normalize() } else { Vec3::Y };
                let angle = w * 1.2;
                let v = p - center;
                // Rodrigues rotation around axis.
                let rotated = v * angle.cos()
                    + axis.cross(v) * angle.sin()
                    + axis * (axis.dot(v) * (1.0 - angle.cos()));
                center + rotated
            }
            Brush::Smooth => p, // handled below with adjacency
        };
        if new_p != p { mesh.positions[i] = new_p; moved += 1; }
    }
    if brush == Brush::Smooth {
        let mut sum = vec![Vec3::ZERO; mesh.positions.len()];
        let mut count = vec![0u32; mesh.positions.len()];
        for t in &mesh.indices {
            for &a in t { for &b in t { if a != b {
                sum[a as usize] = sum[a as usize] + original[b as usize];
                count[a as usize] += 1;
            }}}
        }
        for i in 0..mesh.positions.len() {
            if count[i] == 0 { continue; }
            let w = falloff((original[i] - center).length(), radius)
                * strength.clamp(0.0, 1.0);
            if w == 0.0 { continue; }
            let avg = sum[i] * (1.0 / count[i] as f32);
            mesh.positions[i] = original[i] + (avg - original[i]) * w;
            moved += 1;
        }
    }
    if moved > 0 { mesh.recompute_smooth_normals(); }
    moved
}

/// Undoable sculpting session with multires detail: the base mesh
/// plus the sculpted delta, so level changes keep the sculpt.
#[derive(Clone, Debug)]
pub struct SculptSession {
    pub mesh: Mesh,
    base: Vec<Vec3>,
    undo: Vec<Vec<Vec3>>,
    pub strokes: usize,
}
impl SculptSession {
    pub fn new(mesh: Mesh) -> Self {
        let base = mesh.positions.clone();
        Self { mesh, base, undo: Vec::new(), strokes: 0 }
    }
    pub fn stroke(&mut self, brush: Brush, center: Vec3, radius: f32,
                  strength: f32, direction: Vec3) -> usize {
        self.undo.push(self.mesh.positions.clone());
        if self.undo.len() > 32 { self.undo.remove(0); }
        self.strokes += 1;
        apply_brush(&mut self.mesh, brush, center, radius, strength, direction)
    }
    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(prev) => { self.mesh.positions = prev;
                            self.mesh.recompute_smooth_normals(); true }
            None => false,
        }
    }
    /// Multires detail delta vs base (transferable to a subdivided
    /// level by nearest-vertex in phase 2).
    pub fn detail_delta(&self) -> Vec<Vec3> {
        self.mesh.positions.iter().zip(&self.base).map(|(p, b)| *p - *b).collect()
    }
    pub fn max_displacement(&self) -> f32 {
        self.detail_delta().iter().map(|d| d.length()).fold(0.0, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ball() -> Mesh { Mesh::sphere(1.0, 24, 16) }

    #[test]
    fn brushes_move_vertices_with_falloff() {
        for name in BRUSHES {
            let mut m = ball();
            let before = m.positions.clone();
            let moved = apply_brush(&mut m, Brush::from_name(name).unwrap(),
                Vec3::new(0.0, 1.0, 0.0), 0.8, 0.8, Vec3::new(0.0, 0.5, 0.0));
            assert!(moved > 0, "{name} moved nothing");
            assert!(m.positions != before, "{name}");
            // Far side untouched (falloff).
            let bottom = m.positions.iter().min_by(|a, b| a.y.partial_cmp(&b.y).unwrap()).unwrap();
            assert!(bottom.y < -0.99, "{name} touched far side: {}", bottom.y);
        }
        assert!(Brush::from_name("laser").is_err());
    }

    #[test]
    fn inflate_grows_crease_shrinks_smooth_calms() {
        let mut m = ball();
        apply_brush(&mut m, Brush::Inflate, Vec3::Y, 1.2, 1.0, Vec3::ZERO);
        assert!(m.positions.iter().map(|p| p.y).fold(f32::MIN, f32::max) > 1.1);
        let mut m = ball();
        apply_brush(&mut m, Brush::Crease, Vec3::Y, 1.2, 1.0, Vec3::ZERO);
        assert!(m.positions.iter().map(|p| p.y).fold(f32::MIN, f32::max) < 1.0);
        // Smooth reduces a spike.
        let mut m = ball();
        apply_brush(&mut m, Brush::Grab, Vec3::Y, 0.4, 1.0, Vec3::new(0.0, 1.0, 0.0));
        let spiky = m.positions.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        apply_brush(&mut m, Brush::Smooth, Vec3::new(0.0, spiky, 0.0), 1.0, 1.0, Vec3::ZERO);
        let calmed = m.positions.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!(calmed < spiky, "{spiky} -> {calmed}");
    }

    #[test]
    fn session_undo_and_detail() {
        let mut s = SculptSession::new(ball());
        let original = s.mesh.positions.clone();
        s.stroke(Brush::Grab, Vec3::Y, 0.8, 1.0, Vec3::new(0.0, 0.5, 0.0));
        assert!(s.max_displacement() > 0.1);
        assert_eq!(s.detail_delta().len(), original.len());
        assert!(s.undo());
        assert_eq!(s.mesh.positions, original);
        assert!(!s.undo());
    }
}
