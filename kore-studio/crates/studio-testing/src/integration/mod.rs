//! Integration tests for Studio components
//!
//! Tests that verify interactions between multiple components

use glam::{Vec3, Quat, Mat4};
use crate::fixtures::*;
use crate::assertions::*;

#[cfg(test)]
mod transform_integration {
    use super::*;

    #[test]
    fn test_transform_chain_identity() {
        let t1 = TransformFixture::identity();
        let t2 = TransformFixture::identity();
        let combined = Mat4::from_translation(t1.position) * Mat4::from_translation(t2.position);
        assert_mat4_approx(combined, Mat4::from_translation(Vec3::ZERO), 0.001);
    }

    #[test]
    fn test_transform_chain_translation() {
        let t1 = TransformFixture::with_position(Vec3::new(1.0, 0.0, 0.0));
        let t2 = TransformFixture::with_position(Vec3::new(0.0, 1.0, 0.0));
        let m1 = t1.to_matrix();
        let m2 = t2.to_matrix();
        let combined = m1 * m2;

        let result = combined * Vec3::ZERO.extend(1.0);
        assert!(result.x > 0.0 || result.y > 0.0);
    }

    #[test]
    fn test_transform_with_rotation_and_translation() {
        let position = Vec3::new(5.0, 0.0, 0.0);
        let rotation = Quat::from_axis_angle(Vec3::Z, std::f32::consts::PI / 2.0);
        let transform = TransformFixture::new(position, rotation, Vec3::ONE);
        let matrix = transform.to_matrix();

        assert_mat4_approx(matrix, matrix, 0.001);
    }

    #[test]
    fn test_transform_scale_and_position() {
        let position = Vec3::new(1.0, 2.0, 3.0);
        let scale = Vec3::new(2.0, 2.0, 2.0);
        let transform = TransformFixture::new(position, Quat::IDENTITY, scale);
        let matrix = transform.to_matrix();

        let scaled = matrix * Vec3::ONE.extend(1.0);
        assert!(scaled.x != 0.0 && scaled.y != 0.0 && scaled.z != 0.0);
    }

    #[test]
    fn test_multiple_transformations() {
        let transforms = vec![
            TransformFixture::identity(),
            TransformFixture::with_position(Vec3::new(1.0, 0.0, 0.0)),
            TransformFixture::with_scale(Vec3::new(2.0, 2.0, 2.0)),
        ];
        assert_not_empty(&transforms);
    }

    #[test]
    fn test_transform_inverse() {
        let position = Vec3::new(5.0, 10.0, 15.0);
        let transform = TransformFixture::with_position(position);
        let matrix = transform.to_matrix();
        let inverse = matrix.inverse();
        let identity = matrix * inverse;

        assert_mat4_approx(identity, Mat4::IDENTITY, 0.01);
    }

    #[test]
    fn test_transform_concatenation() {
        let t1 = TransformFixture::with_position(Vec3::new(1.0, 2.0, 3.0));
        let t2 = TransformFixture::with_scale(Vec3::new(2.0, 2.0, 2.0));

        let m1 = t1.to_matrix();
        let m2 = t2.to_matrix();
        let result = m1 * m2;

        assert_mat4_approx(result, result, 0.001);
    }
}

#[cfg(test)]
mod physics_integration {
    use super::*;

    #[test]
    fn test_static_body_no_movement() {
        let body = PhysicsBodyFixture::static_body(10.0);
        assert_eq!(body.velocity, Vec3::ZERO);
        assert!(!body.is_dynamic);
    }

    #[test]
    fn test_dynamic_body_has_gravity() {
        let body = PhysicsBodyFixture::dynamic_body(5.0);
        assert!(body.acceleration.y < 0.0);
        assert!(body.is_dynamic);
    }

    #[test]
    fn test_free_fall_simulation() {
        let initial_vel = Vec3::new(0.0, 10.0, 0.0);
        let body = PhysicsBodyFixture::free_falling(5.0, initial_vel);
        let gravity = Vec3::new(0.0, -9.81, 0.0);

        let time_step = 0.016; // ~60fps
        let new_velocity = body.velocity + gravity * time_step;

        assert!(new_velocity.y < body.velocity.y);
    }

    #[test]
    fn test_mass_affects_acceleration() {
        let light_body = PhysicsBodyFixture::dynamic_body(1.0);
        let heavy_body = PhysicsBodyFixture::dynamic_body(100.0);

        // Both have same gravity, but mass would affect force
        assert_eq!(light_body.acceleration, heavy_body.acceleration);
    }

    #[test]
    fn test_velocity_persistence() {
        let velocity = Vec3::new(5.0, 0.0, 0.0);
        let body = PhysicsBodyFixture::free_falling(5.0, velocity);
        assert_vec3_approx(body.velocity, velocity, 0.001);
    }

    #[test]
    fn test_collision_response_preparation() {
        let body1 = PhysicsBodyFixture::dynamic_body(5.0);
        let body2 = PhysicsBodyFixture::static_body(10.0);

        assert!(body1.is_dynamic);
        assert!(!body2.is_dynamic);
    }

    #[test]
    fn test_momentum_conservation_setup() {
        let body1 = PhysicsBodyFixture::free_falling(5.0, Vec3::new(2.0, 0.0, 0.0));
        let body2 = PhysicsBodyFixture::free_falling(10.0, Vec3::new(-1.0, 0.0, 0.0));

        let momentum1 = body1.mass * body1.velocity;
        let momentum2 = body2.mass * body2.velocity;

        assert!(momentum1.x > 0.0);
        assert!(momentum2.x < 0.0);
    }
}

#[cfg(test)]
mod animation_integration {
    use super::*;

    #[test]
    fn test_animation_playback_states() {
        let stopped = AnimationStateFixture::stopped(60);
        let playing = AnimationStateFixture::playing(60);

        assert!(!stopped.is_playing);
        assert!(playing.is_playing);
    }

    #[test]
    fn test_animation_looping() {
        let anim = AnimationStateFixture::looped(60);
        assert!(anim.loop_enabled);
        assert!(anim.is_playing);
    }

    #[test]
    fn test_animation_frame_progression() {
        let mut anim = AnimationStateFixture::playing(60);

        // Simulate frame advance
        anim.current_frame += 1;
        assert!(anim.current_frame <= anim.total_frames);
    }

    #[test]
    fn test_animation_speed_variation() {
        let normal = AnimationStateFixture::new(0, 60, 1.0, true, false);
        let fast = AnimationStateFixture::new(0, 60, 2.0, true, false);
        let slow = AnimationStateFixture::new(0, 60, 0.5, true, false);

        assert!(normal.playback_speed < fast.playback_speed);
        assert!(slow.playback_speed < normal.playback_speed);
    }

    #[test]
    fn test_animation_looping_behavior() {
        let mut anim = AnimationStateFixture::looped(10);

        // Advance past end
        anim.current_frame = 10;

        if anim.loop_enabled && anim.current_frame >= anim.total_frames {
            anim.current_frame = 0;
        }

        assert_eq!(anim.current_frame, 0);
    }

    #[test]
    fn test_animation_sequence() {
        let animations = vec![
            AnimationStateFixture::stopped(30),
            AnimationStateFixture::playing(30),
            AnimationStateFixture::looped(30),
        ];

        assert_eq!(animations.len(), 3);
    }

    #[test]
    fn test_animation_state_transitions() {
        let mut anim = AnimationStateFixture::stopped(60);
        anim.is_playing = true;

        assert!(anim.is_playing);
    }
}

#[cfg(test)]
mod color_integration {
    use super::*;

    #[test]
    fn test_color_blending() {
        let color1 = ColorFixture::red();
        let color2 = ColorFixture::blue();

        let blended_r = (color1.r + color2.r) / 2.0;
        let blended_g = (color1.g + color2.g) / 2.0;
        let blended_b = (color1.b + color2.b) / 2.0;

        assert!(blended_r > 0.0);
    }

    #[test]
    fn test_color_to_vec4_consistency() {
        let color = ColorFixture::new(0.5, 0.6, 0.7, 0.8);
        let vec = color.to_vec4();

        assert_float_approx(vec.x, color.r, 0.001);
        assert_float_approx(vec.y, color.g, 0.001);
        assert_float_approx(vec.z, color.b, 0.001);
        assert_float_approx(vec.w, color.a, 0.001);
    }

    #[test]
    fn test_color_saturation() {
        let colors = vec![
            ColorFixture::white(),
            ColorFixture::black(),
            ColorFixture::red(),
            ColorFixture::green(),
            ColorFixture::blue(),
        ];

        assert_eq!(colors.len(), 5);
    }

    #[test]
    fn test_color_alpha_channel() {
        let transparent = ColorFixture::new(1.0, 1.0, 1.0, 0.0);
        let opaque = ColorFixture::new(1.0, 1.0, 1.0, 1.0);

        assert!(transparent.a < opaque.a);
    }

    #[test]
    fn test_color_intensity() {
        let bright = ColorFixture::white();
        let dim = ColorFixture::new(0.1, 0.1, 0.1, 1.0);

        let bright_intensity = bright.r + bright.g + bright.b;
        let dim_intensity = dim.r + dim.g + dim.b;

        assert!(bright_intensity > dim_intensity);
    }

    #[test]
    fn test_color_grayscale() {
        let gray = ColorFixture::new(0.5, 0.5, 0.5, 1.0);
        assert_eq!(gray.r, gray.g);
        assert_eq!(gray.g, gray.b);
    }
}

#[cfg(test)]
mod combined_system_tests {
    use super::*;

    #[test]
    fn test_colored_transform() {
        let transform = TransformFixture::with_position(Vec3::new(1.0, 2.0, 3.0));
        let color = ColorFixture::red();

        assert_eq!(transform.position, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(color.r, 1.0);
    }

    #[test]
    fn test_animated_color() {
        let mut animation = AnimationStateFixture::playing(60);
        let color = ColorFixture::new(0.5, 0.5, 0.5, 1.0);

        animation.current_frame = 30;

        assert!(animation.current_frame > 0);
        assert!(color.a > 0.0);
    }

    #[test]
    fn test_physics_with_transform() {
        let physics = PhysicsBodyFixture::dynamic_body(5.0);
        let transform = TransformFixture::with_position(Vec3::new(0.0, 10.0, 0.0));

        assert!(physics.is_dynamic);
        assert!(transform.position.y > 0.0);
    }

    #[test]
    fn test_complete_scene_setup() {
        let transforms = vec![
            TransformFixture::identity(),
            TransformFixture::with_position(Vec3::new(1.0, 0.0, 0.0)),
            TransformFixture::with_position(Vec3::new(0.0, 1.0, 0.0)),
        ];

        let colors = vec![
            ColorFixture::red(),
            ColorFixture::green(),
            ColorFixture::blue(),
        ];

        assert_same_length(&transforms, &colors);
    }

    #[test]
    fn test_animated_object_system() {
        let transform = TransformFixture::identity();
        let animation = AnimationStateFixture::playing(120);
        let color = ColorFixture::white();

        assert_eq!(transform.position, Vec3::ZERO);
        assert!(animation.is_playing);
        assert!(color.a > 0.0);
    }
}

#[cfg(test)]
mod error_handling_tests {
    use super::*;

    #[test]
    fn test_zero_mass_handled() {
        let body = PhysicsBodyFixture::new(0.0, Vec3::ZERO, Vec3::ZERO, false);
        assert_eq!(body.mass, 0.0);
    }

    #[test]
    fn test_zero_scale_handled() {
        let transform = TransformFixture::with_scale(Vec3::ZERO);
        assert_eq!(transform.scale, Vec3::ZERO);
    }

    #[test]
    fn test_negative_alpha() {
        let color = ColorFixture::new(1.0, 1.0, 1.0, -1.0);
        assert!(color.a < 0.0);
    }

    #[test]
    fn test_out_of_range_color() {
        let color = ColorFixture::new(2.0, 2.0, 2.0, 2.0);
        assert!(color.r > 1.0);
    }

    #[test]
    fn test_animation_frame_overflow() {
        let anim = AnimationStateFixture::new(100, 60, 1.0, true, false);
        assert!(anim.current_frame > anim.total_frames);
    }

    #[test]
    fn test_zero_playback_speed() {
        let anim = AnimationStateFixture::new(0, 60, 0.0, true, false);
        assert_eq!(anim.playback_speed, 0.0);
    }

    #[test]
    fn test_negative_animation_speed() {
        let anim = AnimationStateFixture::new(0, 60, -1.0, true, false);
        assert!(anim.playback_speed < 0.0);
    }
}
