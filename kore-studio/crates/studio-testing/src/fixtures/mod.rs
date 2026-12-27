//! Test fixtures and data builders for Studio testing

use glam::{Vec2, Vec3, Vec4, Quat, Mat4};
use serde::{Deserialize, Serialize};

/// A test fixture for color values
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColorFixture {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl ColorFixture {
    /// Create a new color fixture
    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Create white color
    pub fn white() -> Self {
        Self { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }
    }

    /// Create black color
    pub fn black() -> Self {
        Self { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }
    }

    /// Create red color
    pub fn red() -> Self {
        Self { r: 1.0, g: 0.0, b: 0.0, a: 1.0 }
    }

    /// Create green color
    pub fn green() -> Self {
        Self { r: 0.0, g: 1.0, b: 0.0, a: 1.0 }
    }

    /// Create blue color
    pub fn blue() -> Self {
        Self { r: 0.0, g: 0.0, b: 1.0, a: 1.0 }
    }

    pub fn to_vec4(&self) -> Vec4 {
        Vec4::new(self.r, self.g, self.b, self.a)
    }
}

/// A test fixture for transform data
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransformFixture {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl TransformFixture {
    /// Create a new transform fixture
    pub fn new(position: Vec3, rotation: Quat, scale: Vec3) -> Self {
        Self { position, rotation, scale }
    }

    /// Create an identity transform
    pub fn identity() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    /// Create a transform with translation only
    pub fn with_position(position: Vec3) -> Self {
        Self {
            position,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    /// Create a transform with rotation only
    pub fn with_rotation(rotation: Quat) -> Self {
        Self {
            position: Vec3::ZERO,
            rotation,
            scale: Vec3::ONE,
        }
    }

    /// Create a transform with scale only
    pub fn with_scale(scale: Vec3) -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale,
        }
    }

    pub fn to_matrix(&self) -> Mat4 {
        Mat4::from_translation(self.position)
            * Mat4::from_quat(self.rotation)
            * Mat4::from_scale(self.scale)
    }
}

/// A test fixture for physics body properties
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicsBodyFixture {
    pub mass: f32,
    pub velocity: Vec3,
    pub acceleration: Vec3,
    pub is_dynamic: bool,
}

impl PhysicsBodyFixture {
    /// Create a new physics body fixture
    pub fn new(mass: f32, velocity: Vec3, acceleration: Vec3, is_dynamic: bool) -> Self {
        Self { mass, velocity, acceleration, is_dynamic }
    }

    /// Create a static body
    pub fn static_body(mass: f32) -> Self {
        Self {
            mass,
            velocity: Vec3::ZERO,
            acceleration: Vec3::ZERO,
            is_dynamic: false,
        }
    }

    /// Create a dynamic body
    pub fn dynamic_body(mass: f32) -> Self {
        Self {
            mass,
            velocity: Vec3::ZERO,
            acceleration: Vec3::new(0.0, -9.81, 0.0),
            is_dynamic: true,
        }
    }

    /// Create a free-falling body
    pub fn free_falling(mass: f32, initial_velocity: Vec3) -> Self {
        Self {
            mass,
            velocity: initial_velocity,
            acceleration: Vec3::new(0.0, -9.81, 0.0),
            is_dynamic: true,
        }
    }
}

/// A test fixture for animation state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimationStateFixture {
    pub current_frame: u32,
    pub total_frames: u32,
    pub playback_speed: f32,
    pub is_playing: bool,
    pub loop_enabled: bool,
}

impl AnimationStateFixture {
    /// Create a new animation state fixture
    pub fn new(current_frame: u32, total_frames: u32, playback_speed: f32, is_playing: bool, loop_enabled: bool) -> Self {
        Self {
            current_frame,
            total_frames,
            playback_speed,
            is_playing,
            loop_enabled,
        }
    }

    /// Create a stopped animation
    pub fn stopped(total_frames: u32) -> Self {
        Self {
            current_frame: 0,
            total_frames,
            playback_speed: 1.0,
            is_playing: false,
            loop_enabled: false,
        }
    }

    /// Create a playing animation
    pub fn playing(total_frames: u32) -> Self {
        Self {
            current_frame: 0,
            total_frames,
            playback_speed: 1.0,
            is_playing: true,
            loop_enabled: false,
        }
    }

    /// Create a looped animation
    pub fn looped(total_frames: u32) -> Self {
        Self {
            current_frame: 0,
            total_frames,
            playback_speed: 1.0,
            is_playing: true,
            loop_enabled: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_fixture_creation() {
        let color = ColorFixture::new(0.5, 0.5, 0.5, 1.0);
        assert_eq!(color.r, 0.5);
        assert_eq!(color.g, 0.5);
        assert_eq!(color.b, 0.5);
        assert_eq!(color.a, 1.0);
    }

    #[test]
    fn test_color_fixture_white() {
        let white = ColorFixture::white();
        assert_eq!(white.r, 1.0);
        assert_eq!(white.g, 1.0);
        assert_eq!(white.b, 1.0);
        assert_eq!(white.a, 1.0);
    }

    #[test]
    fn test_color_fixture_black() {
        let black = ColorFixture::black();
        assert_eq!(black.r, 0.0);
        assert_eq!(black.g, 0.0);
        assert_eq!(black.b, 0.0);
        assert_eq!(black.a, 1.0);
    }

    #[test]
    fn test_color_fixture_red() {
        let red = ColorFixture::red();
        assert_eq!(red.r, 1.0);
        assert_eq!(red.g, 0.0);
        assert_eq!(red.b, 0.0);
    }

    #[test]
    fn test_color_fixture_green() {
        let green = ColorFixture::green();
        assert_eq!(green.r, 0.0);
        assert_eq!(green.g, 1.0);
        assert_eq!(green.b, 0.0);
    }

    #[test]
    fn test_color_fixture_blue() {
        let blue = ColorFixture::blue();
        assert_eq!(blue.r, 0.0);
        assert_eq!(blue.g, 0.0);
        assert_eq!(blue.b, 1.0);
    }

    #[test]
    fn test_color_fixture_to_vec4() {
        let color = ColorFixture::new(0.5, 0.5, 0.5, 1.0);
        let vec = color.to_vec4();
        assert_eq!(vec.x, 0.5);
        assert_eq!(vec.y, 0.5);
        assert_eq!(vec.z, 0.5);
        assert_eq!(vec.w, 1.0);
    }

    #[test]
    fn test_transform_fixture_identity() {
        let transform = TransformFixture::identity();
        assert_eq!(transform.position, Vec3::ZERO);
        assert_eq!(transform.rotation, Quat::IDENTITY);
        assert_eq!(transform.scale, Vec3::ONE);
    }

    #[test]
    fn test_transform_fixture_with_position() {
        let pos = Vec3::new(1.0, 2.0, 3.0);
        let transform = TransformFixture::with_position(pos);
        assert_eq!(transform.position, pos);
        assert_eq!(transform.rotation, Quat::IDENTITY);
        assert_eq!(transform.scale, Vec3::ONE);
    }

    #[test]
    fn test_transform_fixture_with_scale() {
        let scale = Vec3::new(2.0, 2.0, 2.0);
        let transform = TransformFixture::with_scale(scale);
        assert_eq!(transform.position, Vec3::ZERO);
        assert_eq!(transform.scale, scale);
    }

    #[test]
    fn test_transform_fixture_to_matrix() {
        let transform = TransformFixture::identity();
        let matrix = transform.to_matrix();
        assert_eq!(matrix, Mat4::IDENTITY);
    }

    #[test]
    fn test_physics_body_static() {
        let body = PhysicsBodyFixture::static_body(10.0);
        assert_eq!(body.mass, 10.0);
        assert_eq!(body.velocity, Vec3::ZERO);
        assert!(!body.is_dynamic);
    }

    #[test]
    fn test_physics_body_dynamic() {
        let body = PhysicsBodyFixture::dynamic_body(5.0);
        assert_eq!(body.mass, 5.0);
        assert!(body.is_dynamic);
        assert!(body.acceleration.y < 0.0);
    }

    #[test]
    fn test_physics_body_free_falling() {
        let initial_vel = Vec3::new(1.0, 2.0, 3.0);
        let body = PhysicsBodyFixture::free_falling(5.0, initial_vel);
        assert_eq!(body.velocity, initial_vel);
        assert!(body.is_dynamic);
    }

    #[test]
    fn test_animation_state_stopped() {
        let anim = AnimationStateFixture::stopped(60);
        assert_eq!(anim.current_frame, 0);
        assert_eq!(anim.total_frames, 60);
        assert!(!anim.is_playing);
        assert!(!anim.loop_enabled);
    }

    #[test]
    fn test_animation_state_playing() {
        let anim = AnimationStateFixture::playing(60);
        assert_eq!(anim.total_frames, 60);
        assert!(anim.is_playing);
    }

    #[test]
    fn test_animation_state_looped() {
        let anim = AnimationStateFixture::looped(60);
        assert_eq!(anim.total_frames, 60);
        assert!(anim.is_playing);
        assert!(anim.loop_enabled);
    }

    #[test]
    fn test_animation_state_custom() {
        let anim = AnimationStateFixture::new(30, 60, 2.0, true, true);
        assert_eq!(anim.current_frame, 30);
        assert_eq!(anim.total_frames, 60);
        assert_eq!(anim.playback_speed, 2.0);
        assert!(anim.is_playing);
        assert!(anim.loop_enabled);
    }
}
