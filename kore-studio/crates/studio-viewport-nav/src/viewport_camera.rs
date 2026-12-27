//! Core viewport camera: orbit, pan, dolly, and frame selected.
//!
//! [`ViewportCamera`] is the main control system. It maintains camera position,
//! orientation, and distance from the pivot point. All operations are smooth and
//! can be animated over multiple frames.

use crate::{Result, ViewportError};
use glam::{Quat, Vec3};

/// Camera transform and properties.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Position in world space.
    pub position: Vec3,
    /// Orientation as a quaternion.
    pub rotation: Quat,
    /// Vertical field of view in degrees.
    pub fov_degrees: f32,
}

impl Camera {
    /// Forward vector from the camera's view.
    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }

    /// Right vector from the camera's view.
    pub fn right(&self) -> Vec3 {
        self.rotation * Vec3::X
    }

    /// Up vector from the camera's view.
    pub fn up(&self) -> Vec3 {
        self.rotation * Vec3::Y
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 0.0, 10.0),
            rotation: Quat::IDENTITY,
            fov_degrees: 45.0,
        }
    }
}

/// A camera operation: orbit, pan, dolly, or frame.
#[derive(Clone, Debug, PartialEq)]
pub enum CameraOperation {
    /// Rotate around the pivot point. Angles in degrees.
    Orbit { horizontal: f32, vertical: f32 },
    /// Move the camera in its local plane (up/right).
    Pan { horizontal: f32, vertical: f32 },
    /// Move closer or farther from the pivot. Positive = away, negative = closer.
    Dolly { amount: f32 },
    /// Frame a bounding box. Min and max corners.
    Frame { min: Vec3, max: Vec3 },
    /// Set the pivot point (look-at target).
    SetPivot { pivot: Vec3 },
}

/// Viewport camera control system.
///
/// Maintains a pivot-based camera: the camera orbits around a pivot point,
/// can pan in its local plane, and dolly toward/away from the pivot.
/// All transformations are smooth and preserve camera orientation.
#[derive(Clone, Debug)]
pub struct ViewportCamera {
    /// Camera in world space.
    camera: Camera,
    /// The point around which the camera orbits.
    pivot: Vec3,
    /// Distance from camera to pivot.
    distance: f32,
}

impl ViewportCamera {
    /// Create a new viewport camera looking at a pivot point.
    ///
    /// # Arguments
    /// * `position` - Initial camera position
    /// * `pivot` - Point to orbit around
    /// * `up` - Up vector (should be normalized)
    ///
    /// # Errors
    /// Returns error if distance is too small or zero.
    pub fn new(position: Vec3, pivot: Vec3, up: Vec3) -> Result<Self> {
        let distance = position.distance(pivot);
        if distance < 0.01 {
            return Err(ViewportError::InvalidDistance(
                "Camera must be more than 0.01 units from pivot".to_string(),
            ));
        }

        // Create rotation to look at pivot
        let forward = (pivot - position).normalize();
        let right = forward.cross(up).normalize();
        let corrected_up = right.cross(forward).normalize();

        let rotation = Quat::from_mat3(&glam::Mat3::from_cols(right, corrected_up, -forward));

        Ok(ViewportCamera {
            camera: Camera {
                position,
                rotation,
                fov_degrees: 45.0,
            },
            pivot,
            distance,
        })
    }

    /// Create a default viewport camera looking at the origin.
    pub fn default_looking_at(pivot: Vec3) -> Self {
        let position = pivot + Vec3::new(5.0, 5.0, 5.0);
        Self::new(position, pivot, Vec3::Y).unwrap_or_else(|_| {
            ViewportCamera {
                camera: Camera::default(),
                pivot: Vec3::ZERO,
                distance: 10.0,
            }
        })
    }

    /// Get the current camera.
    pub fn camera(&self) -> Camera {
        self.camera
    }

    /// Get the pivot point.
    pub fn pivot(&self) -> Vec3 {
        self.pivot
    }

    /// Get the distance from camera to pivot.
    pub fn distance(&self) -> f32 {
        self.distance
    }

    /// Orbit around the pivot point.
    ///
    /// # Arguments
    /// * `horizontal` - Rotation in degrees around world up (yaw)
    /// * `vertical` - Rotation in degrees around camera right (pitch)
    pub fn orbit(&mut self, horizontal: f32, vertical: f32) {
        let yaw = Quat::from_axis_angle(Vec3::Y, horizontal.to_radians());
        let pitch = Quat::from_axis_angle(self.camera.right(), vertical.to_radians());

        // Apply rotations: pitch then yaw
        let new_rotation = yaw * self.camera.rotation * pitch;
        self.camera.rotation = new_rotation;

        // Recalculate position based on new rotation
        let forward = self.camera.forward();
        self.camera.position = self.pivot - forward * self.distance;
    }

    /// Pan the camera in its local plane (horizontal and vertical movement).
    ///
    /// Pan moves both camera and pivot together.
    pub fn pan(&mut self, horizontal: f32, vertical: f32) {
        let right = self.camera.right();
        let up = self.camera.up();

        let offset = right * horizontal + up * vertical;

        self.camera.position += offset;
        self.pivot += offset;
    }

    /// Move toward or away from the pivot point.
    ///
    /// # Arguments
    /// * `amount` - Negative moves closer, positive moves away
    ///
    /// # Errors
    /// Returns error if the resulting distance would be invalid.
    pub fn dolly(&mut self, amount: f32) -> Result<()> {
        let new_distance = self.distance + amount;
        if new_distance < 0.01 {
            return Err(ViewportError::InvalidDistance(
                "Cannot dolly closer than 0.01 units from pivot".to_string(),
            ));
        }

        let forward = self.camera.forward();
        self.distance = new_distance;
        self.camera.position = self.pivot - forward * new_distance;

        Ok(())
    }

    /// Frame a bounding box in the viewport with margin.
    ///
    /// Centers the camera on the bounding box and zooms to fit with 20% margin.
    pub fn frame(&mut self, min: Vec3, max: Vec3) -> Result<()> {
        let center = (min + max) / 2.0;
        let size = max - min;
        let extent = size.length() / 2.0;

        // Calculate distance to frame the object: distance = extent / tan(fov/2)
        let fov_rad = self.camera.fov_degrees.to_radians();
        let frame_distance = extent / (fov_rad / 2.0).tan();
        let distance_with_margin = frame_distance * 1.2; // 20% margin

        if distance_with_margin < 0.01 {
            return Err(ViewportError::InvalidDistance(
                "Frame operation resulted in invalid distance".to_string(),
            ));
        }

        self.pivot = center;
        self.distance = distance_with_margin;

        let forward = self.camera.forward();
        self.camera.position = center - forward * distance_with_margin;

        Ok(())
    }

    /// Set the field of view in degrees.
    ///
    /// # Errors
    /// Returns error if FOV is invalid (must be between 1 and 179 degrees).
    pub fn set_fov(&mut self, fov_degrees: f32) -> Result<()> {
        if !(1.0..=179.0).contains(&fov_degrees) {
            return Err(ViewportError::InvalidFov(
                format!("FOV must be between 1 and 179 degrees, got {}", fov_degrees),
            ));
        }
        self.camera.fov_degrees = fov_degrees;
        Ok(())
    }

    /// Set the pivot point and recalculate camera to maintain the same view direction.
    pub fn set_pivot(&mut self, new_pivot: Vec3) {
        let old_direction = (self.pivot - self.camera.position).normalize();
        self.pivot = new_pivot;
        self.camera.position = new_pivot - old_direction * self.distance;
    }

    /// Apply a camera operation.
    pub fn apply_operation(&mut self, op: CameraOperation) -> Result<()> {
        match op {
            CameraOperation::Orbit { horizontal, vertical } => {
                self.orbit(horizontal, vertical);
                Ok(())
            }
            CameraOperation::Pan { horizontal, vertical } => {
                self.pan(horizontal, vertical);
                Ok(())
            }
            CameraOperation::Dolly { amount } => self.dolly(amount),
            CameraOperation::Frame { min, max } => self.frame(min, max),
            CameraOperation::SetPivot { pivot } => {
                self.set_pivot(pivot);
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_camera_default() {
        let camera = Camera::default();
        assert!(camera.position.distance(Vec3::new(0.0, 0.0, 10.0)) < 0.001);
        assert_eq!(camera.rotation, Quat::IDENTITY);
        assert_eq!(camera.fov_degrees, 45.0);
    }

    #[test]
    fn test_camera_forward_vector() {
        let camera = Camera::default();
        let forward = camera.forward();
        assert!((forward - Vec3::NEG_Z).length() < 0.001);
    }

    #[test]
    fn test_camera_right_vector() {
        let camera = Camera::default();
        let right = camera.right();
        assert!((right - Vec3::X).length() < 0.001);
    }

    #[test]
    fn test_camera_up_vector() {
        let camera = Camera::default();
        let up = camera.up();
        assert!((up - Vec3::Y).length() < 0.001);
    }

    #[test]
    fn test_viewport_camera_creation() {
        let position = Vec3::new(5.0, 5.0, 5.0);
        let pivot = Vec3::ZERO;
        let camera = ViewportCamera::new(position, pivot, Vec3::Y).unwrap();

        assert!(camera.distance() - position.distance(pivot) < 0.001);
        assert_eq!(camera.pivot(), pivot);
    }

    #[test]
    fn test_viewport_camera_invalid_distance() {
        let position = Vec3::new(0.0, 0.0, 0.001);
        let pivot = Vec3::ZERO;
        let result = ViewportCamera::new(position, pivot, Vec3::Y);
        assert!(result.is_err());
    }

    #[test]
    fn test_viewport_camera_default_looking_at() {
        let pivot = Vec3::new(1.0, 2.0, 3.0);
        let camera = ViewportCamera::default_looking_at(pivot);
        assert_eq!(camera.pivot(), pivot);
        assert!(camera.distance() > 0.0);
    }

    #[test]
    fn test_orbit_horizontal() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);
        let initial_pos = camera.camera().position;

        camera.orbit(90.0, 0.0);

        // After 90 degree yaw, the camera should have rotated around Y
        let final_pos = camera.camera().position;
        assert!(final_pos.distance(initial_pos) > 0.1);
    }

    #[test]
    fn test_orbit_maintains_distance() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);
        let initial_distance = camera.distance();

        camera.orbit(45.0, 30.0);

        // Distance should remain the same after orbit
        let final_distance = camera.distance();
        assert!((initial_distance - final_distance).abs() < 0.001);
    }

    #[test]
    fn test_orbit_full_rotation() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);
        let initial_pos = camera.camera().position;

        // 360 degree rotation should return to approximately the same position
        for _ in 0..8 {
            camera.orbit(45.0, 0.0);
        }

        let final_pos = camera.camera().position;
        assert!(initial_pos.distance(final_pos) < 0.01);
    }

    #[test]
    fn test_pan_moves_camera_and_pivot() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);
        let initial_camera_pos = camera.camera().position;
        let initial_pivot = camera.pivot();

        camera.pan(1.0, 0.0);

        let final_camera_pos = camera.camera().position;
        let final_pivot = camera.pivot();

        // Both should move by the same amount
        let camera_offset = final_camera_pos - initial_camera_pos;
        let pivot_offset = final_pivot - initial_pivot;

        assert!(camera_offset.distance(pivot_offset) < 0.001);
    }

    #[test]
    fn test_pan_does_not_affect_distance() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);
        let initial_distance = camera.distance();

        camera.pan(5.0, 5.0);

        // Distance from camera to pivot should not change
        let final_pos = camera.camera().position;
        let final_pivot = camera.pivot();
        let new_distance = final_pos.distance(final_pivot);

        assert!((initial_distance - new_distance).abs() < 0.001);
    }

    #[test]
    fn test_dolly_closer() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);
        let initial_distance = camera.distance();

        camera.dolly(-2.0).unwrap();

        let final_distance = camera.distance();
        assert!((final_distance - (initial_distance - 2.0)).abs() < 0.001);
    }

    #[test]
    fn test_dolly_farther() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);
        let initial_distance = camera.distance();

        camera.dolly(3.0).unwrap();

        let final_distance = camera.distance();
        assert!((final_distance - (initial_distance + 3.0)).abs() < 0.001);
    }

    #[test]
    fn test_dolly_too_close() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);
        let initial_distance = camera.distance();

        let result = camera.dolly(-initial_distance - 1.0);
        assert!(result.is_err());

        // Camera should not have changed
        assert!((camera.distance() - initial_distance).abs() < 0.001);
    }

    #[test]
    fn test_dolly_maintains_pivot() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::new(1.0, 2.0, 3.0));
        let initial_pivot = camera.pivot();

        camera.dolly(2.0).unwrap();

        let final_pivot = camera.pivot();
        assert!(initial_pivot.distance(final_pivot) < 0.001);
    }

    #[test]
    fn test_frame_bounding_box() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);

        let min = Vec3::new(-1.0, -1.0, -1.0);
        let max = Vec3::new(1.0, 1.0, 1.0);

        camera.frame(min, max).unwrap();

        let pivot = camera.pivot();
        let center = (min + max) / 2.0;

        // Pivot should be at the center of the bounding box
        assert!(pivot.distance(center) < 0.001);
    }

    #[test]
    fn test_frame_adds_margin() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);

        let min = Vec3::new(-0.5, -0.5, -0.5);
        let max = Vec3::new(0.5, 0.5, 0.5);

        camera.frame(min, max).unwrap();

        let final_distance = camera.distance();

        // Frame should result in a valid distance
        assert!(final_distance > 0.0);

        // Check that the camera can see the object
        // Extent is 0.5 * sqrt(3), frame distance = extent / tan(fov/2)
        let extent = (max - min).length() / 2.0;
        let fov_rad = camera.camera().fov_degrees.to_radians();
        let expected_distance = extent / (fov_rad / 2.0).tan() * 1.2;

        assert!((final_distance - expected_distance).abs() < 0.1);
    }

    #[test]
    fn test_set_fov_valid() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);

        camera.set_fov(60.0).unwrap();
        assert_eq!(camera.camera().fov_degrees, 60.0);

        camera.set_fov(30.0).unwrap();
        assert_eq!(camera.camera().fov_degrees, 30.0);
    }

    #[test]
    fn test_set_fov_too_small() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);

        let result = camera.set_fov(0.5);
        assert!(result.is_err());
    }

    #[test]
    fn test_set_fov_too_large() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);

        let result = camera.set_fov(180.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_set_pivot() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);
        let initial_view_direction = (camera.pivot() - camera.camera().position).normalize();

        let new_pivot = Vec3::new(5.0, 5.0, 5.0);
        camera.set_pivot(new_pivot);

        assert_eq!(camera.pivot(), new_pivot);

        // The view direction should remain the same (direction from camera to pivot)
        let new_view_direction = (camera.pivot() - camera.camera().position).normalize();
        assert!(initial_view_direction.distance(new_view_direction) < 0.01);
    }

    #[test]
    fn test_apply_operation_orbit() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);
        let initial_pos = camera.camera().position;

        let op = CameraOperation::Orbit { horizontal: 45.0, vertical: 0.0 };
        camera.apply_operation(op).unwrap();

        let final_pos = camera.camera().position;
        assert!(initial_pos.distance(final_pos) > 0.1);
    }

    #[test]
    fn test_apply_operation_pan() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);
        let initial_pivot = camera.pivot();

        let op = CameraOperation::Pan { horizontal: 2.0, vertical: 0.0 };
        camera.apply_operation(op).unwrap();

        let final_pivot = camera.pivot();
        assert!(initial_pivot.distance(final_pivot) > 0.1);
    }

    #[test]
    fn test_apply_operation_dolly() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);
        let initial_distance = camera.distance();

        let op = CameraOperation::Dolly { amount: 1.5 };
        camera.apply_operation(op).unwrap();

        let final_distance = camera.distance();
        assert!((final_distance - (initial_distance + 1.5)).abs() < 0.001);
    }

    #[test]
    fn test_apply_operation_frame() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);

        let min = Vec3::new(-2.0, -2.0, -2.0);
        let max = Vec3::new(2.0, 2.0, 2.0);

        let op = CameraOperation::Frame { min, max };
        camera.apply_operation(op).unwrap();

        let pivot = camera.pivot();
        let center = (min + max) / 2.0;
        assert!(pivot.distance(center) < 0.001);
    }

    #[test]
    fn test_apply_operation_set_pivot() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);

        let new_pivot = Vec3::new(3.0, 2.0, 1.0);
        let op = CameraOperation::SetPivot { pivot: new_pivot };

        camera.apply_operation(op).unwrap();
        assert_eq!(camera.pivot(), new_pivot);
    }

    #[test]
    fn test_combined_operations() {
        let mut camera = ViewportCamera::default_looking_at(Vec3::ZERO);

        camera.orbit(45.0, 30.0);
        camera.pan(1.0, 1.0);
        camera.dolly(2.0).unwrap();

        let distance = camera.distance();
        assert!(distance > 0.0);

        let pivot = camera.pivot();
        assert!(pivot.length() > 0.0);
    }
}
