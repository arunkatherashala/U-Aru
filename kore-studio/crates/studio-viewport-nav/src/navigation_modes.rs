//! DCC-compatible navigation styles: Maya, Blender, Cinema4D.
//!
//! Different 3D applications have different viewport navigation paradigms.
//! This module provides navigation styles that match user expectations from
//! their favorite DCC tools.

use crate::viewport_camera::ViewportCamera;
use crate::Result;
use glam::Vec3;

/// Navigation input from mouse or input device.
#[derive(Clone, Debug, PartialEq)]
pub struct NavigationInput {
    /// Horizontal mouse delta (pixels or normalized).
    pub delta_x: f32,
    /// Vertical mouse delta (pixels or normalized).
    pub delta_y: f32,
    /// Scroll amount (positive = zoom out, negative = zoom in).
    pub scroll: f32,
    /// Modifiers applied to the input.
    pub modifiers: NavigationModifiers,
}

/// Input modifiers: shift, ctrl, alt.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct NavigationModifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

impl NavigationInput {
    /// Create a new navigation input.
    pub fn new(delta_x: f32, delta_y: f32, scroll: f32) -> Self {
        Self {
            delta_x,
            delta_y,
            scroll,
            modifiers: NavigationModifiers::default(),
        }
    }

    /// Set shift modifier.
    pub fn with_shift(mut self) -> Self {
        self.modifiers.shift = true;
        self
    }

    /// Set ctrl modifier.
    pub fn with_ctrl(mut self) -> Self {
        self.modifiers.ctrl = true;
        self
    }

    /// Set alt modifier.
    pub fn with_alt(mut self) -> Self {
        self.modifiers.alt = true;
        self
    }
}

/// Navigation style: Maya, Blender, or Cinema4D.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NavigationStyle {
    /// Maya: RMB orbit, MMB pan, RMB+Alt dolly
    Maya,
    /// Blender: MMB orbit, Shift+MMB pan, Scroll dolly
    Blender,
    /// Cinema4D: RMB orbit, Shift+RMB pan, Ctrl+RMB dolly
    Cinema4d,
}

/// Navigation mode: interprets input according to a DCC style.
pub struct NavigationMode {
    style: NavigationStyle,
    /// Sensitivity for orbit rotation (degrees per pixel).
    orbit_sensitivity: f32,
    /// Sensitivity for pan movement (units per pixel).
    pan_sensitivity: f32,
    /// Sensitivity for dolly movement (units per scroll).
    dolly_sensitivity: f32,
}

impl NavigationMode {
    /// Create a new navigation mode with default sensitivities.
    pub fn new(style: NavigationStyle) -> Self {
        Self {
            style,
            orbit_sensitivity: 0.5,
            pan_sensitivity: 0.01,
            dolly_sensitivity: 0.5,
        }
    }

    /// Create a Maya-style navigation mode.
    pub fn maya() -> Self {
        Self::new(NavigationStyle::Maya)
    }

    /// Create a Blender-style navigation mode.
    pub fn blender() -> Self {
        Self::new(NavigationStyle::Blender)
    }

    /// Create a Cinema4D-style navigation mode.
    pub fn cinema4d() -> Self {
        Self::new(NavigationStyle::Cinema4d)
    }

    /// Get the current style.
    pub fn style(&self) -> NavigationStyle {
        self.style
    }

    /// Set orbit sensitivity (degrees per pixel).
    pub fn set_orbit_sensitivity(&mut self, sensitivity: f32) {
        self.orbit_sensitivity = sensitivity;
    }

    /// Set pan sensitivity (units per pixel).
    pub fn set_pan_sensitivity(&mut self, sensitivity: f32) {
        self.pan_sensitivity = sensitivity;
    }

    /// Set dolly sensitivity (units per scroll).
    pub fn set_dolly_sensitivity(&mut self, sensitivity: f32) {
        self.dolly_sensitivity = sensitivity;
    }

    /// Process navigation input according to the current style.
    ///
    /// Returns whether the camera was modified.
    pub fn process_input(&self, camera: &mut ViewportCamera, input: &NavigationInput) -> Result<bool> {
        match self.style {
            NavigationStyle::Maya => self.process_maya(camera, input),
            NavigationStyle::Blender => self.process_blender(camera, input),
            NavigationStyle::Cinema4d => self.process_cinema4d(camera, input),
        }
    }

    /// Maya-style navigation: RMB orbit, MMB pan, RMB+Alt dolly.
    fn process_maya(&self, camera: &mut ViewportCamera, input: &NavigationInput) -> Result<bool> {
        let mut modified = false;

        // RMB+Alt dolly
        if input.modifiers.alt {
            let dolly_amount = input.delta_y * self.dolly_sensitivity;
            if dolly_amount != 0.0 {
                camera.dolly(-dolly_amount)?;
                modified = true;
            }
        }
        // RMB orbit (default LMB behavior in this simplified model)
        else if input.delta_x != 0.0 || input.delta_y != 0.0 {
            let horizontal = input.delta_x * self.orbit_sensitivity;
            let vertical = input.delta_y * self.orbit_sensitivity;
            if horizontal != 0.0 || vertical != 0.0 {
                camera.orbit(horizontal, vertical);
                modified = true;
            }
        }

        // Scroll wheel pan (vertical)
        if input.scroll != 0.0 {
            camera.pan(0.0, input.scroll * self.pan_sensitivity);
            modified = true;
        }

        Ok(modified)
    }

    /// Blender-style navigation: MMB orbit, Shift+MMB pan, Scroll dolly.
    fn process_blender(&self, camera: &mut ViewportCamera, input: &NavigationInput) -> Result<bool> {
        let mut modified = false;

        // Shift+MMB pan
        if input.modifiers.shift && (input.delta_x != 0.0 || input.delta_y != 0.0) {
            camera.pan(input.delta_x * self.pan_sensitivity, input.delta_y * self.pan_sensitivity);
            modified = true;
        }
        // MMB orbit
        else if input.delta_x != 0.0 || input.delta_y != 0.0 {
            let horizontal = input.delta_x * self.orbit_sensitivity;
            let vertical = input.delta_y * self.orbit_sensitivity;
            if horizontal != 0.0 || vertical != 0.0 {
                camera.orbit(horizontal, vertical);
                modified = true;
            }
        }

        // Scroll dolly
        if input.scroll != 0.0 {
            let dolly_amount = input.scroll * self.dolly_sensitivity;
            camera.dolly(dolly_amount)?;
            modified = true;
        }

        Ok(modified)
    }

    /// Cinema4D-style navigation: RMB orbit, Shift+RMB pan, Ctrl+RMB dolly.
    fn process_cinema4d(&self, camera: &mut ViewportCamera, input: &NavigationInput) -> Result<bool> {
        let mut modified = false;

        // Ctrl+RMB dolly
        if input.modifiers.ctrl && (input.delta_x != 0.0 || input.delta_y != 0.0) {
            let dolly_amount = input.delta_y * self.dolly_sensitivity;
            if dolly_amount != 0.0 {
                camera.dolly(-dolly_amount)?;
                modified = true;
            }
        }
        // Shift+RMB pan
        else if input.modifiers.shift && (input.delta_x != 0.0 || input.delta_y != 0.0) {
            camera.pan(input.delta_x * self.pan_sensitivity, input.delta_y * self.pan_sensitivity);
            modified = true;
        }
        // RMB orbit (default)
        else if input.delta_x != 0.0 || input.delta_y != 0.0 {
            let horizontal = input.delta_x * self.orbit_sensitivity;
            let vertical = input.delta_y * self.orbit_sensitivity;
            if horizontal != 0.0 || vertical != 0.0 {
                camera.orbit(horizontal, vertical);
                modified = true;
            }
        }

        // Scroll wheel also dollies in Cinema4D
        if input.scroll != 0.0 {
            let dolly_amount = input.scroll * self.dolly_sensitivity;
            camera.dolly(dolly_amount)?;
            modified = true;
        }

        Ok(modified)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_camera() -> ViewportCamera {
        ViewportCamera::default_looking_at(Vec3::ZERO)
    }

    #[test]
    fn test_navigation_input_creation() {
        let input = NavigationInput::new(10.0, -5.0, 1.0);
        assert_eq!(input.delta_x, 10.0);
        assert_eq!(input.delta_y, -5.0);
        assert_eq!(input.scroll, 1.0);
    }

    #[test]
    fn test_navigation_input_with_modifiers() {
        let input = NavigationInput::new(0.0, 0.0, 0.0)
            .with_shift()
            .with_ctrl();

        assert!(input.modifiers.shift);
        assert!(input.modifiers.ctrl);
        assert!(!input.modifiers.alt);
    }

    #[test]
    fn test_navigation_style_maya() {
        let mode = NavigationMode::maya();
        assert_eq!(mode.style(), NavigationStyle::Maya);
    }

    #[test]
    fn test_navigation_style_blender() {
        let mode = NavigationMode::blender();
        assert_eq!(mode.style(), NavigationStyle::Blender);
    }

    #[test]
    fn test_navigation_style_cinema4d() {
        let mode = NavigationMode::cinema4d();
        assert_eq!(mode.style(), NavigationStyle::Cinema4d);
    }

    #[test]
    fn test_set_sensitivities() {
        let mut mode = NavigationMode::maya();

        mode.set_orbit_sensitivity(1.0);
        mode.set_pan_sensitivity(0.02);
        mode.set_dolly_sensitivity(0.8);

        assert_eq!(mode.orbit_sensitivity, 1.0);
        assert_eq!(mode.pan_sensitivity, 0.02);
        assert_eq!(mode.dolly_sensitivity, 0.8);
    }

    #[test]
    fn test_maya_orbit() {
        let mode = NavigationMode::maya();
        let mut camera = create_test_camera();
        let initial_pos = camera.camera().position;

        let input = NavigationInput::new(50.0, 0.0, 0.0);
        let modified = mode.process_input(&mut camera, &input).unwrap();

        assert!(modified);
        let final_pos = camera.camera().position;
        assert!(initial_pos.distance(final_pos) > 0.1);
    }

    #[test]
    fn test_maya_dolly() {
        let mode = NavigationMode::maya();
        let mut camera = create_test_camera();
        let initial_distance = camera.distance();

        // Use a smaller delta that won't exceed distance limits
        // Initial distance is ~8-9 units, with sensitivity 0.5, 10 pixels * 0.5 = 5 units dolly
        let input = NavigationInput::new(0.0, 10.0, 0.0).with_alt();
        let modified = mode.process_input(&mut camera, &input).unwrap();

        assert!(modified);
        let final_distance = camera.distance();
        assert!(final_distance < initial_distance);
    }

    #[test]
    fn test_maya_scroll_pan() {
        let mode = NavigationMode::maya();
        let mut camera = create_test_camera();
        let initial_pivot = camera.pivot();

        let input = NavigationInput::new(0.0, 0.0, 2.0);
        let modified = mode.process_input(&mut camera, &input).unwrap();

        assert!(modified);
        let final_pivot = camera.pivot();
        assert!(initial_pivot.distance(final_pivot) > 0.01);
    }

    #[test]
    fn test_blender_orbit() {
        let mode = NavigationMode::blender();
        let mut camera = create_test_camera();
        let initial_pos = camera.camera().position;

        let input = NavigationInput::new(40.0, 20.0, 0.0);
        let modified = mode.process_input(&mut camera, &input).unwrap();

        assert!(modified);
        let final_pos = camera.camera().position;
        assert!(initial_pos.distance(final_pos) > 0.1);
    }

    #[test]
    fn test_blender_shift_pan() {
        let mode = NavigationMode::blender();
        let mut camera = create_test_camera();
        let initial_pivot = camera.pivot();

        let input = NavigationInput::new(50.0, 0.0, 0.0).with_shift();
        let modified = mode.process_input(&mut camera, &input).unwrap();

        assert!(modified);
        let final_pivot = camera.pivot();
        assert!(initial_pivot.distance(final_pivot) > 0.1);
    }

    #[test]
    fn test_blender_scroll_dolly() {
        let mode = NavigationMode::blender();
        let mut camera = create_test_camera();
        let initial_distance = camera.distance();

        let input = NavigationInput::new(0.0, 0.0, 3.0);
        let modified = mode.process_input(&mut camera, &input).unwrap();

        assert!(modified);
        let final_distance = camera.distance();
        assert!(final_distance > initial_distance);
    }

    #[test]
    fn test_cinema4d_orbit() {
        let mode = NavigationMode::cinema4d();
        let mut camera = create_test_camera();
        let initial_pos = camera.camera().position;

        let input = NavigationInput::new(30.0, 15.0, 0.0);
        let modified = mode.process_input(&mut camera, &input).unwrap();

        assert!(modified);
        let final_pos = camera.camera().position;
        assert!(initial_pos.distance(final_pos) > 0.1);
    }

    #[test]
    fn test_cinema4d_shift_pan() {
        let mode = NavigationMode::cinema4d();
        let mut camera = create_test_camera();
        let initial_pivot = camera.pivot();

        let input = NavigationInput::new(40.0, 0.0, 0.0).with_shift();
        let modified = mode.process_input(&mut camera, &input).unwrap();

        assert!(modified);
        let final_pivot = camera.pivot();
        assert!(initial_pivot.distance(final_pivot) > 0.01);
    }

    #[test]
    fn test_cinema4d_ctrl_dolly() {
        let mode = NavigationMode::cinema4d();
        let mut camera = create_test_camera();
        let initial_distance = camera.distance();

        // Use a smaller delta that won't exceed distance limits
        // Initial distance is ~8-9 units, with sensitivity 0.5, 10 pixels * 0.5 = 5 units dolly
        let input = NavigationInput::new(0.0, 10.0, 0.0).with_ctrl();
        let modified = mode.process_input(&mut camera, &input).unwrap();

        assert!(modified);
        let final_distance = camera.distance();
        assert!(final_distance < initial_distance);
    }

    #[test]
    fn test_cinema4d_scroll_dolly() {
        let mode = NavigationMode::cinema4d();
        let mut camera = create_test_camera();
        let initial_distance = camera.distance();

        let input = NavigationInput::new(0.0, 0.0, 2.0);
        let modified = mode.process_input(&mut camera, &input).unwrap();

        assert!(modified);
        let final_distance = camera.distance();
        assert!(final_distance > initial_distance);
    }

    #[test]
    fn test_no_modification_on_zero_input() {
        let mode = NavigationMode::maya();
        let mut camera = create_test_camera();
        let initial_pos = camera.camera().position;

        let input = NavigationInput::new(0.0, 0.0, 0.0);
        let modified = mode.process_input(&mut camera, &input).unwrap();

        assert!(!modified);
        let final_pos = camera.camera().position;
        assert!(initial_pos.distance(final_pos) < 0.0001);
    }

    #[test]
    fn test_sensitivity_affects_orbit() {
        let mut mode1 = NavigationMode::maya();
        mode1.set_orbit_sensitivity(0.5);

        let mut mode2 = NavigationMode::maya();
        mode2.set_orbit_sensitivity(1.0);

        let mut camera1 = create_test_camera();
        let mut camera2 = create_test_camera();

        let input = NavigationInput::new(100.0, 0.0, 0.0);
        mode1.process_input(&mut camera1, &input).unwrap();
        mode2.process_input(&mut camera2, &input).unwrap();

        // Camera with higher sensitivity should move more
        let pos1 = camera1.camera().position;
        let pos2 = camera2.camera().position;

        // The angles applied should differ, so positions should be different
        assert!(pos1.distance(pos2) > 0.01);
    }

    #[test]
    fn test_sensitivity_affects_dolly() {
        let mut mode1 = NavigationMode::blender();
        mode1.set_dolly_sensitivity(0.5);

        let mut mode2 = NavigationMode::blender();
        mode2.set_dolly_sensitivity(1.0);

        let mut camera1 = create_test_camera();
        let mut camera2 = create_test_camera();

        let input = NavigationInput::new(0.0, 0.0, 10.0);
        mode1.process_input(&mut camera1, &input).unwrap();
        mode2.process_input(&mut camera2, &input).unwrap();

        // Camera with higher sensitivity should dolly more
        let dist1 = camera1.distance();
        let dist2 = camera2.distance();

        assert!(dist1 != dist2);
    }

    #[test]
    fn test_all_styles_basic_orbit() {
        let styles = [NavigationStyle::Maya, NavigationStyle::Blender, NavigationStyle::Cinema4d];

        for style in &styles {
            let mode = NavigationMode::new(*style);
            let mut camera = create_test_camera();
            let initial_distance = camera.distance();

            let input = NavigationInput::new(50.0, 25.0, 0.0);
            mode.process_input(&mut camera, &input).unwrap();

            // All styles should maintain distance during orbit
            let final_distance = camera.distance();
            assert!(
                (initial_distance - final_distance).abs() < 0.001,
                "Style {:?} changed distance during orbit",
                style
            );
        }
    }
}
