//! Sculpting brush implementations.
//!
//! Provides 6 brush types: grab, smooth, crease, flatten, pinch, and twist,
//! each with configurable strength and radius.

use crate::deformation::MeshDeformer;
use crate::Result;
use glam::Vec3;

/// Brush type enumeration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrushType {
    Grab,
    Smooth,
    Crease,
    Flatten,
    Pinch,
    Twist,
}

impl BrushType {
    pub fn name(&self) -> &'static str {
        match self {
            BrushType::Grab => "Grab",
            BrushType::Smooth => "Smooth",
            BrushType::Crease => "Crease",
            BrushType::Flatten => "Flatten",
            BrushType::Pinch => "Pinch",
            BrushType::Twist => "Twist",
        }
    }
}

/// Common brush parameters.
#[derive(Clone, Debug)]
pub struct BrushParams {
    /// Center position of the brush stroke in world space
    pub center: Vec3,
    /// Brush radius
    pub radius: f32,
    /// Brush strength (0.0 to 1.0)
    pub strength: f32,
}

impl BrushParams {
    /// Create new brush parameters.
    pub fn new(center: Vec3, radius: f32, strength: f32) -> Result<Self> {
        if radius <= 0.0 {
            return Err(crate::SculptError::InvalidBrush("radius must be > 0".into()));
        }
        if strength < 0.0 || strength > 1.0 {
            return Err(crate::SculptError::InvalidBrush(
                "strength must be in range [0, 1]".into(),
            ));
        }
        Ok(BrushParams { center, radius, strength })
    }
}

/// Brush trait for polymorphic brush operations.
pub trait Brush {
    /// Apply the brush to the deformer.
    fn apply(&self, deformer: &mut MeshDeformer) -> Result<()>;

    /// Get the brush type.
    fn brush_type(&self) -> BrushType;
}

// ============================================================================
// BRUSH 1: GRAB BRUSH
// ============================================================================

/// Grab brush: moves vertices under the brush in the direction of movement.
#[derive(Clone, Debug)]
pub struct GrabBrush {
    pub params: BrushParams,
    /// Direction and magnitude of the grab
    pub delta: Vec3,
}

impl GrabBrush {
    /// Create a new grab brush.
    pub fn new(center: Vec3, delta: Vec3, radius: f32, strength: f32) -> Result<Self> {
        let params = BrushParams::new(center, radius, strength)?;
        Ok(GrabBrush { params, delta })
    }

    /// Apply with falloff (soft brush edges).
    pub fn apply_with_falloff(&self, deformer: &mut MeshDeformer) -> Result<()> {
        let vertices = deformer.find_vertices_in_radius(self.params.center, self.params.radius);

        for v in vertices {
            let v_pos = Vec3::from(deformer.state().current_positions[v as usize]);

            // Calculate falloff: smooth from 1.0 at center to 0.0 at radius
            let dist = (v_pos - self.params.center).length();
            let falloff = if dist < self.params.radius {
                // Smooth step: (1 - t^2)^2 where t = dist / radius
                let t = dist / self.params.radius;
                let s = 1.0 - t;
                s * s // Could use (1.0 - t*t).powi(2) for smoother falloff
            } else {
                0.0
            };

            let move_delta = self.delta * falloff * self.params.strength;
            deformer.move_vertex(v, move_delta)?;
        }

        Ok(())
    }
}

impl Brush for GrabBrush {
    fn apply(&self, deformer: &mut MeshDeformer) -> Result<()> {
        self.apply_with_falloff(deformer)
    }

    fn brush_type(&self) -> BrushType {
        BrushType::Grab
    }
}

// ============================================================================
// BRUSH 2: SMOOTH BRUSH
// ============================================================================

/// Smooth brush: smooths mesh surface by averaging vertex positions.
#[derive(Clone, Debug)]
pub struct SmoothBrush {
    pub params: BrushParams,
}

impl SmoothBrush {
    /// Create a new smooth brush.
    pub fn new(center: Vec3, radius: f32, strength: f32) -> Result<Self> {
        let params = BrushParams::new(center, radius, strength)?;
        Ok(SmoothBrush { params })
    }

    /// Apply with falloff (soft brush edges).
    pub fn apply_with_falloff(&self, deformer: &mut MeshDeformer) -> Result<()> {
        let vertices = deformer.find_vertices_in_radius(self.params.center, self.params.radius);

        // Build vertex adjacency
        let mut neighbors: Vec<Vec<usize>> = vec![Vec::new(); deformer.state().vertex_count()];

        for chunk in deformer.state().indices.chunks_exact(3) {
            for i in 0..3 {
                for j in 0..3 {
                    if i != j {
                        neighbors[chunk[i] as usize].push(chunk[j] as usize);
                    }
                }
            }
        }

        // Deduplicate and sort neighbors
        for n in &mut neighbors {
            n.sort_unstable();
            n.dedup();
        }

        let mut new_positions = deformer.state().current_positions.clone();

        for &v in &vertices {
            let v_idx = v as usize;
            let neighbors_of_v = &neighbors[v_idx];
            if neighbors_of_v.is_empty() {
                continue;
            }

            let v_pos = Vec3::from(deformer.state().current_positions[v_idx]);

            // Calculate falloff
            let dist = (v_pos - self.params.center).length();
            let falloff = if dist < self.params.radius {
                let t = dist / self.params.radius;
                let s = 1.0 - t;
                s * s
            } else {
                0.0
            };

            if falloff > 0.0 {
                // Calculate average neighbor position
                let mut avg = Vec3::ZERO;
                for &n_idx in neighbors_of_v {
                    avg += Vec3::from(deformer.state().current_positions[n_idx]);
                }
                avg /= neighbors_of_v.len() as f32;

                // Lerp towards average with falloff and strength
                let smoothed = v_pos.lerp(avg, falloff * self.params.strength);
                new_positions[v_idx] = smoothed.to_array();
            }
        }

        // Update positions
        for (i, pos) in new_positions.into_iter().enumerate() {
            deformer.state_mut().current_positions[i] = pos;
        }

        // Mark modified
        for &v in &vertices {
            deformer.state_mut().mark_modified(v);
        }

        Ok(())
    }
}

impl Brush for SmoothBrush {
    fn apply(&self, deformer: &mut MeshDeformer) -> Result<()> {
        self.apply_with_falloff(deformer)
    }

    fn brush_type(&self) -> BrushType {
        BrushType::Smooth
    }
}

// ============================================================================
// BRUSH 3: CREASE BRUSH
// ============================================================================

/// Crease brush: creates sharp edges by pushing vertices along surface normal.
#[derive(Clone, Debug)]
pub struct CreaseBrush {
    pub params: BrushParams,
    /// Direction along which to create the crease (usually along surface normal)
    pub direction: Vec3,
}

impl CreaseBrush {
    /// Create a new crease brush.
    pub fn new(center: Vec3, direction: Vec3, radius: f32, strength: f32) -> Result<Self> {
        let params = BrushParams::new(center, radius, strength)?;
        let direction = direction.try_normalize().unwrap_or(Vec3::Y);
        Ok(CreaseBrush { params, direction })
    }

    /// Apply with falloff (soft brush edges).
    pub fn apply_with_falloff(&self, deformer: &mut MeshDeformer) -> Result<()> {
        let vertices = deformer.find_vertices_in_radius(self.params.center, self.params.radius);

        for v in vertices {
            let v_pos = Vec3::from(deformer.state().current_positions[v as usize]);

            // Calculate falloff
            let dist = (v_pos - self.params.center).length();
            let falloff = if dist < self.params.radius {
                let t = dist / self.params.radius;
                // Sharper falloff for crease: (1 - t^2)^3
                let s = 1.0 - t;
                s * s * s
            } else {
                0.0
            };

            if falloff > 0.0 {
                // Push along direction
                let push_delta = self.direction * self.params.strength * falloff;
                deformer.move_vertex(v, push_delta)?;
            }
        }

        Ok(())
    }
}

impl Brush for CreaseBrush {
    fn apply(&self, deformer: &mut MeshDeformer) -> Result<()> {
        self.apply_with_falloff(deformer)
    }

    fn brush_type(&self) -> BrushType {
        BrushType::Crease
    }
}

// ============================================================================
// BRUSH 4: FLATTEN BRUSH
// ============================================================================

/// Flatten brush: flattens surface by moving vertices towards a plane.
#[derive(Clone, Debug)]
pub struct FlattenBrush {
    pub params: BrushParams,
    /// Normal of the flatten plane
    pub plane_normal: Vec3,
}

impl FlattenBrush {
    /// Create a new flatten brush.
    pub fn new(center: Vec3, plane_normal: Vec3, radius: f32, strength: f32) -> Result<Self> {
        let params = BrushParams::new(center, radius, strength)?;
        let plane_normal = plane_normal.try_normalize().unwrap_or(Vec3::Y);
        Ok(FlattenBrush { params, plane_normal })
    }

    /// Apply with falloff (soft brush edges).
    pub fn apply_with_falloff(&self, deformer: &mut MeshDeformer) -> Result<()> {
        let vertices = deformer.find_vertices_in_radius(self.params.center, self.params.radius);

        for v in vertices {
            let v_pos = Vec3::from(deformer.state().current_positions[v as usize]);

            // Calculate falloff
            let dist = (v_pos - self.params.center).length();
            let falloff = if dist < self.params.radius {
                let t = dist / self.params.radius;
                let s = 1.0 - t;
                s * s
            } else {
                0.0
            };

            if falloff > 0.0 {
                // Project vertex onto plane
                let to_v = v_pos - self.params.center;
                let proj_length = to_v.dot(self.plane_normal);
                let proj_offset = self.plane_normal * proj_length;
                let flat_pos = v_pos - proj_offset * falloff * self.params.strength;
                deformer.set_vertex_position(v, flat_pos)?;
            }
        }

        Ok(())
    }
}

impl Brush for FlattenBrush {
    fn apply(&self, deformer: &mut MeshDeformer) -> Result<()> {
        self.apply_with_falloff(deformer)
    }

    fn brush_type(&self) -> BrushType {
        BrushType::Flatten
    }
}

// ============================================================================
// BRUSH 5: PINCH BRUSH
// ============================================================================

/// Pinch brush: pulls vertices towards the brush center (inward).
#[derive(Clone, Debug)]
pub struct PinchBrush {
    pub params: BrushParams,
}

impl PinchBrush {
    /// Create a new pinch brush.
    pub fn new(center: Vec3, radius: f32, strength: f32) -> Result<Self> {
        let params = BrushParams::new(center, radius, strength)?;
        Ok(PinchBrush { params })
    }

    /// Apply with falloff (soft brush edges).
    pub fn apply_with_falloff(&self, deformer: &mut MeshDeformer) -> Result<()> {
        let vertices = deformer.find_vertices_in_radius(self.params.center, self.params.radius);

        for v in vertices {
            let v_pos = Vec3::from(deformer.state().current_positions[v as usize]);

            // Calculate falloff
            let dist = (v_pos - self.params.center).length();
            let falloff = if dist < self.params.radius {
                let t = dist / self.params.radius;
                let s = 1.0 - t;
                s * s
            } else {
                0.0
            };

            if falloff > 0.0 && dist > 0.001 {
                // Pull towards center
                let to_center = (self.params.center - v_pos).normalize();
                let pinch_delta = to_center * dist * falloff * self.params.strength;
                deformer.move_vertex(v, pinch_delta)?;
            }
        }

        Ok(())
    }
}

impl Brush for PinchBrush {
    fn apply(&self, deformer: &mut MeshDeformer) -> Result<()> {
        self.apply_with_falloff(deformer)
    }

    fn brush_type(&self) -> BrushType {
        BrushType::Pinch
    }
}

// ============================================================================
// BRUSH 6: TWIST BRUSH
// ============================================================================

/// Twist brush: rotates vertices around an axis through the brush center.
#[derive(Clone, Debug)]
pub struct TwistBrush {
    pub params: BrushParams,
    /// Axis of rotation
    pub axis: Vec3,
}

impl TwistBrush {
    /// Create a new twist brush.
    pub fn new(center: Vec3, axis: Vec3, radius: f32, strength: f32) -> Result<Self> {
        let params = BrushParams::new(center, radius, strength)?;
        let axis = axis.try_normalize().unwrap_or(Vec3::Z);
        Ok(TwistBrush { params, axis })
    }

    /// Apply with falloff (soft brush edges).
    pub fn apply_with_falloff(&self, deformer: &mut MeshDeformer) -> Result<()> {
        let vertices = deformer.find_vertices_in_radius(self.params.center, self.params.radius);

        for v in vertices {
            let v_pos = Vec3::from(deformer.state().current_positions[v as usize]);

            // Calculate falloff
            let dist = (v_pos - self.params.center).length();
            let falloff = if dist < self.params.radius {
                let t = dist / self.params.radius;
                let s = 1.0 - t;
                s * s
            } else {
                0.0
            };

            if falloff > 0.0 {
                // Rotate around axis
                let to_v = v_pos - self.params.center;

                // Component along axis
                let along_axis = self.axis * to_v.dot(self.axis);

                // Component perpendicular to axis
                let perp = to_v - along_axis;

                if perp.length() > 0.001 {
                    // Rotation angle
                    let angle = falloff * self.params.strength * std::f32::consts::PI; // Max 180 degrees

                    // Rotate perp around axis
                    let perp_norm = perp.normalize();
                    let axis_x_perp = self.axis.cross(perp_norm);

                    let rotated = perp_norm * angle.cos() + axis_x_perp * angle.sin();
                    let new_to_v = along_axis + rotated * perp.length();
                    let new_pos = self.params.center + new_to_v;

                    deformer.set_vertex_position(v, new_pos)?;
                }
            }
        }

        Ok(())
    }
}

impl Brush for TwistBrush {
    fn apply(&self, deformer: &mut MeshDeformer) -> Result<()> {
        self.apply_with_falloff(deformer)
    }

    fn brush_type(&self) -> BrushType {
        BrushType::Twist
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::asset::MeshData;

    fn create_test_mesh() -> MeshData {
        MeshData {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [1.0, 1.0, 0.0],
            ],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            indices: vec![0, 1, 2, 1, 3, 2],
        }
    }

    #[test]
    fn test_brush_params_validation() {
        // Valid params
        assert!(BrushParams::new(Vec3::ZERO, 1.0, 0.5).is_ok());

        // Invalid radius
        assert!(BrushParams::new(Vec3::ZERO, 0.0, 0.5).is_err());
        assert!(BrushParams::new(Vec3::ZERO, -1.0, 0.5).is_err());

        // Invalid strength
        assert!(BrushParams::new(Vec3::ZERO, 1.0, -0.1).is_err());
        assert!(BrushParams::new(Vec3::ZERO, 1.0, 1.1).is_err());

        // Valid strength bounds
        assert!(BrushParams::new(Vec3::ZERO, 1.0, 0.0).is_ok());
        assert!(BrushParams::new(Vec3::ZERO, 1.0, 1.0).is_ok());
    }

    #[test]
    fn test_all_brush_types_exist() {
        assert_eq!(BrushType::Grab.name(), "Grab");
        assert_eq!(BrushType::Smooth.name(), "Smooth");
        assert_eq!(BrushType::Crease.name(), "Crease");
        assert_eq!(BrushType::Flatten.name(), "Flatten");
        assert_eq!(BrushType::Pinch.name(), "Pinch");
        assert_eq!(BrushType::Twist.name(), "Twist");
    }

    #[test]
    fn test_grab_brush() {
        let mesh = create_test_mesh();
        let mut deformer = MeshDeformer::new(&mesh).unwrap();

        let grab = GrabBrush::new(Vec3::new(0.5, 0.5, 0.0), Vec3::new(0.0, 0.0, 1.0), 1.0, 1.0)
            .unwrap();
        grab.apply(&mut deformer).unwrap();

        let pos = Vec3::from(deformer.state().current_positions[0]);
        // Vertex 0 should have moved up (z direction)
        assert!(pos.z > 0.0);
    }

    #[test]
    fn test_smooth_brush() {
        let mesh = create_test_mesh();
        let mut deformer = MeshDeformer::new(&mesh).unwrap();

        // Move a vertex before smoothing
        deformer
            .set_vertex_position(0, Vec3::new(0.5, 0.0, 0.0))
            .unwrap();

        let smooth = SmoothBrush::new(Vec3::new(0.0, 0.0, 0.0), 2.0, 0.5).unwrap();
        smooth.apply(&mut deformer).unwrap();

        // Position should move towards neighbor average
        let pos = Vec3::from(deformer.state().current_positions[0]);
        // After smoothing, x should be somewhere between 0.5 and original
        assert!(pos.x < 0.5);
    }

    #[test]
    fn test_crease_brush() {
        let mesh = create_test_mesh();
        let mut deformer = MeshDeformer::new(&mesh).unwrap();

        let crease = CreaseBrush::new(Vec3::new(0.5, 0.5, 0.0), Vec3::new(0.0, 0.0, 1.0), 1.0, 1.0)
            .unwrap();
        crease.apply(&mut deformer).unwrap();

        let pos = Vec3::from(deformer.state().current_positions[0]);
        // Vertex 0 should have moved in the crease direction
        assert!(pos.z > 0.0);
    }

    #[test]
    fn test_flatten_brush() {
        let mesh = create_test_mesh();
        let mut deformer = MeshDeformer::new(&mesh).unwrap();

        let flatten = FlattenBrush::new(Vec3::new(0.5, 0.5, 0.0), Vec3::new(0.0, 0.0, 1.0), 1.0, 1.0)
            .unwrap();
        flatten.apply(&mut deformer).unwrap();

        // All vertices should move towards the flattening plane
        let pos0 = Vec3::from(deformer.state().current_positions[0]);
        let pos3 = Vec3::from(deformer.state().current_positions[3]);
        assert!(!pos0.is_nan());
        assert!(!pos3.is_nan());
    }

    #[test]
    fn test_pinch_brush() {
        let mesh = create_test_mesh();
        let mut deformer = MeshDeformer::new(&mesh).unwrap();

        let pinch = PinchBrush::new(Vec3::new(0.5, 0.5, 0.0), 1.0, 1.0).unwrap();
        pinch.apply(&mut deformer).unwrap();

        // Vertices should move towards center
        let pos0 = Vec3::from(deformer.state().current_positions[0]);
        let orig_dist = (Vec3::new(0.0, 0.0, 0.0) - Vec3::new(0.5, 0.5, 0.0)).length();
        let new_dist = (pos0 - Vec3::new(0.5, 0.5, 0.0)).length();
        assert!(new_dist < orig_dist);
    }

    #[test]
    fn test_twist_brush() {
        let mesh = create_test_mesh();
        let mut deformer = MeshDeformer::new(&mesh).unwrap();

        let twist = TwistBrush::new(Vec3::new(0.5, 0.5, 0.0), Vec3::new(0.0, 0.0, 1.0), 1.0, 0.5)
            .unwrap();
        twist.apply(&mut deformer).unwrap();

        // Vertices should be rotated
        let pos1 = Vec3::from(deformer.state().current_positions[1]);
        // Position should change but be valid
        assert!(!pos1.is_nan());
    }

    #[test]
    fn test_all_brush_traits() {
        let center = Vec3::ZERO;
        let radius = 1.0;
        let strength = 0.5;

        let meshdata = create_test_mesh();

        // Test each brush can be applied
        {
            let mut deformer = MeshDeformer::new(&meshdata).unwrap();
            let brush: Box<dyn Brush> = Box::new(GrabBrush::new(center, Vec3::Z, radius, strength).unwrap());
            assert!(brush.apply(&mut deformer).is_ok());
            assert_eq!(brush.brush_type(), BrushType::Grab);
        }

        {
            let mut deformer = MeshDeformer::new(&meshdata).unwrap();
            let brush: Box<dyn Brush> = Box::new(SmoothBrush::new(center, radius, strength).unwrap());
            assert!(brush.apply(&mut deformer).is_ok());
            assert_eq!(brush.brush_type(), BrushType::Smooth);
        }

        {
            let mut deformer = MeshDeformer::new(&meshdata).unwrap();
            let brush: Box<dyn Brush> = Box::new(CreaseBrush::new(center, Vec3::Z, radius, strength).unwrap());
            assert!(brush.apply(&mut deformer).is_ok());
            assert_eq!(brush.brush_type(), BrushType::Crease);
        }

        {
            let mut deformer = MeshDeformer::new(&meshdata).unwrap();
            let brush: Box<dyn Brush> = Box::new(FlattenBrush::new(center, Vec3::Z, radius, strength).unwrap());
            assert!(brush.apply(&mut deformer).is_ok());
            assert_eq!(brush.brush_type(), BrushType::Flatten);
        }

        {
            let mut deformer = MeshDeformer::new(&meshdata).unwrap();
            let brush: Box<dyn Brush> = Box::new(PinchBrush::new(center, radius, strength).unwrap());
            assert!(brush.apply(&mut deformer).is_ok());
            assert_eq!(brush.brush_type(), BrushType::Pinch);
        }

        {
            let mut deformer = MeshDeformer::new(&meshdata).unwrap();
            let brush: Box<dyn Brush> = Box::new(TwistBrush::new(center, Vec3::Z, radius, strength).unwrap());
            assert!(brush.apply(&mut deformer).is_ok());
            assert_eq!(brush.brush_type(), BrushType::Twist);
        }
    }
}
