//! Six sculpting brush implementations.
use crate::deformation::MeshDeformer;
use crate::Result;
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrushType { Grab, Smooth, Crease, Flatten, Pinch, Twist, }
impl BrushType {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Grab => "Grab", Self::Smooth => "Smooth", Self::Crease => "Crease",
            Self::Flatten => "Flatten", Self::Pinch => "Pinch", Self::Twist => "Twist",
        }
    }
}

#[derive(Clone, Debug)]
pub struct BrushParams { pub center: Vec3, pub radius: f32, pub strength: f32, }
impl BrushParams {
    pub fn new(center: Vec3, radius: f32, strength: f32) -> Result<Self> {
        if radius <= 0.0 { return Err(crate::SculptError::InvalidBrush("radius > 0".into())); }
        if strength < 0.0 || strength > 1.0 { return Err(crate::SculptError::InvalidBrush("strength in [0,1]".into())); }
        Ok(BrushParams { center, radius, strength })
    }
}

pub trait Brush {
    fn apply(&self, deformer: &mut MeshDeformer) -> Result<()>;
    fn brush_type(&self) -> BrushType;
}

// Falloff helper: smooth step (1-t)^2
fn falloff(dist: f32, radius: f32) -> f32 {
    if dist >= radius { 0.0 } else { let t = dist / radius; (1.0 - t) * (1.0 - t) }
}

// BRUSH 1: GRAB
#[derive(Clone, Debug)]
pub struct GrabBrush { pub params: BrushParams, pub delta: Vec3, }
impl GrabBrush {
    pub fn new(center: Vec3, delta: Vec3, radius: f32, strength: f32) -> Result<Self> {
        Ok(GrabBrush { params: BrushParams::new(center, radius, strength)?, delta })
    }
}
impl Brush for GrabBrush {
    fn apply(&self, deformer: &mut MeshDeformer) -> Result<()> {
        for v in deformer.find_vertices_in_radius(self.params.center, self.params.radius) {
            let v_pos = Vec3::from(deformer.state().current_positions[v as usize]);
            let f = falloff((v_pos - self.params.center).length(), self.params.radius);
            deformer.move_vertex(v, self.delta * f * self.params.strength)?;
        }
        Ok(())
    }
    fn brush_type(&self) -> BrushType { BrushType::Grab }
}

// BRUSH 2: SMOOTH
#[derive(Clone, Debug)]
pub struct SmoothBrush { pub params: BrushParams, }
impl SmoothBrush {
    pub fn new(center: Vec3, radius: f32, strength: f32) -> Result<Self> {
        Ok(SmoothBrush { params: BrushParams::new(center, radius, strength)? })
    }
}
impl Brush for SmoothBrush {
    fn apply(&self, deformer: &mut MeshDeformer) -> Result<()> {
        let mut neighbors: Vec<Vec<usize>> = vec![Vec::new(); deformer.state().vertex_count()];
        for chunk in deformer.state().indices.chunks_exact(3) {
            for i in 0..3 {
                for j in 0..3 {
                    if i != j { neighbors[chunk[i] as usize].push(chunk[j] as usize); }
                }
            }
        }
        for n in &mut neighbors { n.sort_unstable(); n.dedup(); }
        let mut new_pos = deformer.state().current_positions.clone();
        for v in deformer.find_vertices_in_radius(self.params.center, self.params.radius) {
            let v_idx = v as usize;
            if neighbors[v_idx].is_empty() { continue; }
            let v_pos = Vec3::from(deformer.state().current_positions[v_idx]);
            let f = falloff((v_pos - self.params.center).length(), self.params.radius);
            if f > 0.0 {
                let mut avg = Vec3::ZERO;
                for &n_idx in &neighbors[v_idx] { avg += Vec3::from(deformer.state().current_positions[n_idx]); }
                avg /= neighbors[v_idx].len() as f32;
                new_pos[v_idx] = v_pos.lerp(avg, f * self.params.strength).to_array();
            }
        }
        deformer.state_mut().current_positions = new_pos;
        for v in deformer.find_vertices_in_radius(self.params.center, self.params.radius) {
            deformer.state_mut().mark_modified(v);
        }
        Ok(())
    }
    fn brush_type(&self) -> BrushType { BrushType::Smooth }
}

// BRUSH 3: CREASE
#[derive(Clone, Debug)]
pub struct CreaseBrush { pub params: BrushParams, pub direction: Vec3, }
impl CreaseBrush {
    pub fn new(center: Vec3, direction: Vec3, radius: f32, strength: f32) -> Result<Self> {
        Ok(CreaseBrush {
            params: BrushParams::new(center, radius, strength)?,
            direction: direction.try_normalize().unwrap_or(Vec3::Y),
        })
    }
}
impl Brush for CreaseBrush {
    fn apply(&self, deformer: &mut MeshDeformer) -> Result<()> {
        for v in deformer.find_vertices_in_radius(self.params.center, self.params.radius) {
            let v_pos = Vec3::from(deformer.state().current_positions[v as usize]);
            let f = falloff((v_pos - self.params.center).length(), self.params.radius);
            if f > 0.0 { deformer.move_vertex(v, self.direction * self.params.strength * f)?; }
        }
        Ok(())
    }
    fn brush_type(&self) -> BrushType { BrushType::Crease }
}

// BRUSH 4: FLATTEN
#[derive(Clone, Debug)]
pub struct FlattenBrush { pub params: BrushParams, pub plane_normal: Vec3, }
impl FlattenBrush {
    pub fn new(center: Vec3, plane_normal: Vec3, radius: f32, strength: f32) -> Result<Self> {
        Ok(FlattenBrush {
            params: BrushParams::new(center, radius, strength)?,
            plane_normal: plane_normal.try_normalize().unwrap_or(Vec3::Y),
        })
    }
}
impl Brush for FlattenBrush {
    fn apply(&self, deformer: &mut MeshDeformer) -> Result<()> {
        for v in deformer.find_vertices_in_radius(self.params.center, self.params.radius) {
            let v_pos = Vec3::from(deformer.state().current_positions[v as usize]);
            let f = falloff((v_pos - self.params.center).length(), self.params.radius);
            if f > 0.0 {
                let proj = (v_pos - self.params.center).dot(self.plane_normal) * self.plane_normal;
                deformer.set_vertex_position(v, v_pos - proj * f * self.params.strength)?;
            }
        }
        Ok(())
    }
    fn brush_type(&self) -> BrushType { BrushType::Flatten }
}

// BRUSH 5: PINCH
#[derive(Clone, Debug)]
pub struct PinchBrush { pub params: BrushParams, }
impl PinchBrush {
    pub fn new(center: Vec3, radius: f32, strength: f32) -> Result<Self> {
        Ok(PinchBrush { params: BrushParams::new(center, radius, strength)? })
    }
}
impl Brush for PinchBrush {
    fn apply(&self, deformer: &mut MeshDeformer) -> Result<()> {
        for v in deformer.find_vertices_in_radius(self.params.center, self.params.radius) {
            let v_pos = Vec3::from(deformer.state().current_positions[v as usize]);
            let dist = (v_pos - self.params.center).length();
            let f = falloff(dist, self.params.radius);
            if f > 0.0 && dist > 0.001 {
                let pull = (self.params.center - v_pos).normalize() * dist * f * self.params.strength;
                deformer.move_vertex(v, pull)?;
            }
        }
        Ok(())
    }
    fn brush_type(&self) -> BrushType { BrushType::Pinch }
}

// BRUSH 6: TWIST
#[derive(Clone, Debug)]
pub struct TwistBrush { pub params: BrushParams, pub axis: Vec3, }
impl TwistBrush {
    pub fn new(center: Vec3, axis: Vec3, radius: f32, strength: f32) -> Result<Self> {
        Ok(TwistBrush {
            params: BrushParams::new(center, radius, strength)?,
            axis: axis.try_normalize().unwrap_or(Vec3::Z),
        })
    }
}
impl Brush for TwistBrush {
    fn apply(&self, deformer: &mut MeshDeformer) -> Result<()> {
        for v in deformer.find_vertices_in_radius(self.params.center, self.params.radius) {
            let v_pos = Vec3::from(deformer.state().current_positions[v as usize]);
            let f = falloff((v_pos - self.params.center).length(), self.params.radius);
            if f > 0.0 {
                let to_v = v_pos - self.params.center;
                let along = self.axis * to_v.dot(self.axis);
                let perp = to_v - along;
                if perp.length() > 0.001 {
                    let angle = f * self.params.strength * std::f32::consts::PI;
                    let perp_n = perp.normalize();
                    let ax_p = self.axis.cross(perp_n);
                    let rot = perp_n * angle.cos() + ax_p * angle.sin();
                    deformer.set_vertex_position(v, self.params.center + along + rot * perp.length())?;
                }
            }
        }
        Ok(())
    }
    fn brush_type(&self) -> BrushType { BrushType::Twist }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::asset::MeshData;

    fn test_mesh() -> MeshData {
        MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            indices: vec![0, 1, 2, 1, 3, 2],
        }
    }

    #[test] fn test_brush_params() {
        assert!(BrushParams::new(Vec3::ZERO, 1.0, 0.5).is_ok());
        assert!(BrushParams::new(Vec3::ZERO, 0.0, 0.5).is_err());
        assert!(BrushParams::new(Vec3::ZERO, 1.0, 1.1).is_err());
    }

    #[test] fn test_grab() {
        let mut d = MeshDeformer::new(&test_mesh()).unwrap();
        GrabBrush::new(Vec3::new(0.5, 0.5, 0.0), Vec3::new(0.0, 0.0, 1.0), 1.0, 1.0)
            .unwrap().apply(&mut d).unwrap();
        assert!(Vec3::from(d.state().current_positions[0]).z > 0.0);
    }

    #[test] fn test_smooth() {
        let mut d = MeshDeformer::new(&test_mesh()).unwrap();
        d.set_vertex_position(0, Vec3::new(0.5, 0.0, 0.0)).unwrap();
        SmoothBrush::new(Vec3::new(0.0, 0.0, 0.0), 2.0, 0.5).unwrap().apply(&mut d).unwrap();
        let pos = Vec3::from(d.state().current_positions[0]);
        assert!(pos.x < 0.5);
    }

    #[test] fn test_crease() {
        let mut d = MeshDeformer::new(&test_mesh()).unwrap();
        CreaseBrush::new(Vec3::new(0.5, 0.5, 0.0), Vec3::new(0.0, 0.0, 1.0), 1.0, 1.0)
            .unwrap().apply(&mut d).unwrap();
        assert!(Vec3::from(d.state().current_positions[0]).z > 0.0);
    }

    #[test] fn test_flatten() {
        let mut d = MeshDeformer::new(&test_mesh()).unwrap();
        FlattenBrush::new(Vec3::new(0.5, 0.5, 0.0), Vec3::new(0.0, 0.0, 1.0), 1.0, 1.0)
            .unwrap().apply(&mut d).unwrap();
        assert!(!Vec3::from(d.state().current_positions[0]).is_nan());
    }

    #[test] fn test_pinch() {
        let mut d = MeshDeformer::new(&test_mesh()).unwrap();
        PinchBrush::new(Vec3::new(0.5, 0.5, 0.0), 1.0, 1.0).unwrap().apply(&mut d).unwrap();
        let orig_dist = (Vec3::new(0.0, 0.0, 0.0) - Vec3::new(0.5, 0.5, 0.0)).length();
        let new_dist = (Vec3::from(d.state().current_positions[0]) - Vec3::new(0.5, 0.5, 0.0)).length();
        assert!(new_dist < orig_dist);
    }

    #[test] fn test_twist() {
        let mut d = MeshDeformer::new(&test_mesh()).unwrap();
        TwistBrush::new(Vec3::new(0.5, 0.5, 0.0), Vec3::new(0.0, 0.0, 1.0), 1.0, 0.5)
            .unwrap().apply(&mut d).unwrap();
        assert!(!Vec3::from(d.state().current_positions[1]).is_nan());
    }

    #[test] fn test_all_brush_types() {
        let m = test_mesh();
        let c = Vec3::ZERO;
        let r = 1.0;
        let s = 0.5;

        let mut d = MeshDeformer::new(&m).unwrap();
        let b: Box<dyn Brush> = Box::new(GrabBrush::new(c, Vec3::Z, r, s).unwrap());
        assert!(b.apply(&mut d).is_ok());
        assert_eq!(b.brush_type(), BrushType::Grab);

        let mut d = MeshDeformer::new(&m).unwrap();
        let b: Box<dyn Brush> = Box::new(SmoothBrush::new(c, r, s).unwrap());
        assert!(b.apply(&mut d).is_ok());
        assert_eq!(b.brush_type(), BrushType::Smooth);

        let mut d = MeshDeformer::new(&m).unwrap();
        let b: Box<dyn Brush> = Box::new(CreaseBrush::new(c, Vec3::Z, r, s).unwrap());
        assert!(b.apply(&mut d).is_ok());
        assert_eq!(b.brush_type(), BrushType::Crease);

        let mut d = MeshDeformer::new(&m).unwrap();
        let b: Box<dyn Brush> = Box::new(FlattenBrush::new(c, Vec3::Z, r, s).unwrap());
        assert!(b.apply(&mut d).is_ok());
        assert_eq!(b.brush_type(), BrushType::Flatten);

        let mut d = MeshDeformer::new(&m).unwrap();
        let b: Box<dyn Brush> = Box::new(PinchBrush::new(c, r, s).unwrap());
        assert!(b.apply(&mut d).is_ok());
        assert_eq!(b.brush_type(), BrushType::Pinch);

        let mut d = MeshDeformer::new(&m).unwrap();
        let b: Box<dyn Brush> = Box::new(TwistBrush::new(c, Vec3::Z, r, s).unwrap());
        assert!(b.apply(&mut d).is_ok());
        assert_eq!(b.brush_type(), BrushType::Twist);
    }

    #[test] fn test_all_brush_names() {
        assert_eq!(BrushType::Grab.name(), "Grab");
        assert_eq!(BrushType::Smooth.name(), "Smooth");
        assert_eq!(BrushType::Crease.name(), "Crease");
        assert_eq!(BrushType::Flatten.name(), "Flatten");
        assert_eq!(BrushType::Pinch.name(), "Pinch");
        assert_eq!(BrushType::Twist.name(), "Twist");
    }
}
