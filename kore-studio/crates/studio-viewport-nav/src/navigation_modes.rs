use crate::viewport_camera::ViewportCamera;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationMode { Maya, Blender, Cinema4D, Custom, }

#[derive(Debug, Clone)]
pub struct NavigationConfig {
    pub mode: NavigationMode,
    pub orbit_sensitivity: f32,
    pub pan_sensitivity: f32,
    pub dolly_sensitivity: f32,
    pub invert_x: bool,
    pub invert_y: bool,
    pub middle_mouse_orbit: bool,
    pub right_mouse_dolly: bool,
    pub left_mouse_pan: bool,
}

impl Default for NavigationConfig {
    fn default() -> Self { Self::maya() }
}

impl NavigationConfig {
    pub fn maya() -> Self {
        Self {
            mode: NavigationMode::Maya,
            orbit_sensitivity: 0.5,
            pan_sensitivity: 0.01,
            dolly_sensitivity: 0.1,
            invert_x: false,
            invert_y: false,
            middle_mouse_orbit: true,
            right_mouse_dolly: true,
            left_mouse_pan: false,
        }
    }

    pub fn blender() -> Self {
        Self {
            mode: NavigationMode::Blender,
            orbit_sensitivity: 0.3,
            pan_sensitivity: 0.02,
            dolly_sensitivity: 0.15,
            invert_x: false,
            invert_y: false,
            middle_mouse_orbit: true,
            right_mouse_dolly: false,
            left_mouse_pan: false,
        }
    }

    pub fn cinema4d() -> Self {
        Self {
            mode: NavigationMode::Cinema4D,
            orbit_sensitivity: 0.4,
            pan_sensitivity: 0.015,
            dolly_sensitivity: 0.12,
            invert_x: false,
            invert_y: true,
            middle_mouse_orbit: false,
            right_mouse_dolly: true,
            left_mouse_pan: true,
        }
    }

    pub fn custom() -> Self {
        Self {
            mode: NavigationMode::Custom,
            orbit_sensitivity: 0.5,
            pan_sensitivity: 0.01,
            dolly_sensitivity: 0.1,
            invert_x: false,
            invert_y: false,
            middle_mouse_orbit: true,
            right_mouse_dolly: true,
            left_mouse_pan: false,
        }
    }

    pub fn with_orbit_sensitivity(mut self, sensitivity: f32) -> Self {
        self.orbit_sensitivity = sensitivity.clamp(0.1, 2.0);
        self
    }

    pub fn with_pan_sensitivity(mut self, sensitivity: f32) -> Self {
        self.pan_sensitivity = sensitivity.clamp(0.001, 0.1);
        self
    }

    pub fn with_dolly_sensitivity(mut self, sensitivity: f32) -> Self {
        self.dolly_sensitivity = sensitivity.clamp(0.01, 1.0);
        self
    }

    pub fn with_invert_x(mut self, invert: bool) -> Self {
        self.invert_x = invert;
        self
    }

    pub fn with_invert_y(mut self, invert: bool) -> Self {
        self.invert_y = invert;
        self
    }

    pub fn apply_orbit(&self, camera: &mut ViewportCamera, delta_x: f32, delta_y: f32) {
        let x = if self.invert_x { -delta_x } else { delta_x } * self.orbit_sensitivity;
        let y = if self.invert_y { -delta_y } else { delta_y } * self.orbit_sensitivity;
        camera.orbit(x, y);
    }

    pub fn apply_pan(&self, camera: &mut ViewportCamera, delta_x: f32, delta_y: f32) {
        let x = if self.invert_x { -delta_x } else { delta_x } * self.pan_sensitivity;
        let y = if self.invert_y { -delta_y } else { delta_y } * self.pan_sensitivity;
        camera.pan(x, y);
    }

    pub fn apply_dolly(&self, camera: &mut ViewportCamera, delta: f32) {
        let d = if self.invert_y { -delta } else { delta } * self.dolly_sensitivity;
        camera.dolly(d);
    }

    pub fn orbit_button(&self) -> NavigationButton {
        match self.mode {
            NavigationMode::Maya | NavigationMode::Blender => NavigationButton::MiddleMouse,
            NavigationMode::Cinema4D => NavigationButton::RightMouse,
            NavigationMode::Custom => if self.middle_mouse_orbit { NavigationButton::MiddleMouse } else { NavigationButton::RightMouse }
        }
    }

    pub fn dolly_button(&self) -> NavigationButton {
        match self.mode {
            NavigationMode::Maya | NavigationMode::Cinema4D => NavigationButton::RightMouse,
            NavigationMode::Blender => NavigationButton::Scroll,
            NavigationMode::Custom => if self.right_mouse_dolly { NavigationButton::RightMouse } else { NavigationButton::Scroll }
        }
    }

    pub fn pan_button(&self) -> NavigationButton {
        match self.mode {
            NavigationMode::Maya | NavigationMode::Blender => NavigationButton::MiddleMouseShift,
            NavigationMode::Cinema4D => NavigationButton::LeftMouse,
            NavigationMode::Custom => if self.left_mouse_pan { NavigationButton::LeftMouse } else { NavigationButton::MiddleMouseShift }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationButton { LeftMouse, RightMouse, MiddleMouse, MiddleMouseShift, Scroll, }

#[derive(Debug, Clone)]
pub struct NavigationHistory {
    stack: Vec<NavigationState>,
    current: usize,
}

#[derive(Debug, Clone)]
pub struct NavigationState {
    pub position: glam::Vec3,
    pub target: glam::Vec3,
}

impl Default for NavigationHistory {
    fn default() -> Self { Self::new() }
}

impl NavigationHistory {
    pub fn new() -> Self { Self { stack: vec![], current: 0, } }
    pub fn push(&mut self, camera: &ViewportCamera) {
        self.stack.truncate(self.current);
        self.stack.push(NavigationState { position: camera.position, target: camera.target, });
        self.current = self.stack.len();
    }
    pub fn undo(&mut self, camera: &mut ViewportCamera) -> bool {
        if self.current > 0 {
            self.current -= 1;
            if let Some(state) = self.stack.get(self.current) {
                camera.position = state.position;
                camera.target = state.target;
                return true;
            }
        }
        false
    }
    pub fn redo(&mut self, camera: &mut ViewportCamera) -> bool {
        if self.current < self.stack.len() - 1 {
            self.current += 1;
            if let Some(state) = self.stack.get(self.current) {
                camera.position = state.position;
                camera.target = state.target;
                return true;
            }
        }
        false
    }
    pub fn can_undo(&self) -> bool { self.current > 0 }
    pub fn can_redo(&self) -> bool { self.current < self.stack.len() - 1 }
    pub fn clear(&mut self) { self.stack.clear(); self.current = 0; }
    pub fn size(&self) -> usize { self.stack.len() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn test_maya_config() { let c = NavigationConfig::maya(); assert_eq!(c.mode, NavigationMode::Maya); }
    #[test] fn test_blender_config() { let c = NavigationConfig::blender(); assert_eq!(c.mode, NavigationMode::Blender); }
    #[test] fn test_cinema4d_config() { let c = NavigationConfig::cinema4d(); assert_eq!(c.mode, NavigationMode::Cinema4D); }
    #[test] fn test_custom_config() { let c = NavigationConfig::custom(); assert_eq!(c.mode, NavigationMode::Custom); }
    #[test] fn test_orbit_sensitivity_clamp() { let c = NavigationConfig::default().with_orbit_sensitivity(5.0); assert_eq!(c.orbit_sensitivity, 2.0); }
    #[test] fn test_pan_sensitivity_clamp() { let c = NavigationConfig::default().with_pan_sensitivity(0.2); assert_eq!(c.pan_sensitivity, 0.1); }
    #[test] fn test_dolly_sensitivity_clamp() { let c = NavigationConfig::default().with_dolly_sensitivity(2.0); assert_eq!(c.dolly_sensitivity, 1.0); }
    #[test] fn test_apply_orbit() { let c = NavigationConfig::maya(); let mut cam = ViewportCamera::default(); let p = cam.position; c.apply_orbit(&mut cam, 10.0, 0.0); assert_ne!(cam.position, p); }
    #[test] fn test_apply_pan() { let c = NavigationConfig::maya(); let mut cam = ViewportCamera::default(); let t = cam.target; c.apply_pan(&mut cam, 5.0, 0.0); assert_ne!(cam.target, t); }
    #[test] fn test_apply_dolly() { let c = NavigationConfig::maya(); let mut cam = ViewportCamera::default(); let d = cam.distance_to_target(); c.apply_dolly(&mut cam, 1.0); assert!(cam.distance_to_target() < d); }
    #[test] fn test_invert_x() { let n = NavigationConfig::maya(); let i = NavigationConfig::maya().with_invert_x(true); let mut c1 = ViewportCamera::default(); let mut c2 = ViewportCamera::default(); n.apply_orbit(&mut c1, 10.0, 0.0); i.apply_orbit(&mut c2, 10.0, 0.0); assert_ne!(c1.position, c2.position); }
    #[test] fn test_invert_y() { let n = NavigationConfig::maya(); let i = NavigationConfig::maya().with_invert_y(true); let mut c1 = ViewportCamera::default(); let mut c2 = ViewportCamera::default(); n.apply_orbit(&mut c1, 0.0, 10.0); i.apply_orbit(&mut c2, 0.0, 10.0); assert_ne!(c1.position, c2.position); }
    #[test] fn test_orbit_button_maya() { let c = NavigationConfig::maya(); assert_eq!(c.orbit_button(), NavigationButton::MiddleMouse); }
    #[test] fn test_dolly_button_maya() { let c = NavigationConfig::maya(); assert_eq!(c.dolly_button(), NavigationButton::RightMouse); }
    #[test] fn test_pan_button_maya() { let c = NavigationConfig::maya(); assert_eq!(c.pan_button(), NavigationButton::MiddleMouseShift); }
    #[test] fn test_nav_history_push() { let mut h = NavigationHistory::new(); let c = ViewportCamera::default(); h.push(&c); assert_eq!(h.size(), 1); }
    #[test] fn test_nav_history_undo() { let mut h = NavigationHistory::new(); let c = ViewportCamera::default(); h.push(&c); let mut c2 = c; c2.position.x = 5.0; assert!(h.undo(&mut c2)); assert_eq!(c2.position, c.position); }
    #[test] fn test_nav_history_redo() { let mut h = NavigationHistory::new(); let c = ViewportCamera::default(); h.push(&c); let mut c2 = c; c2.position.x = 5.0; h.push(&c2); assert!(h.undo(&mut c2)); assert!(h.redo(&mut c2)); assert_eq!(c2.position.x, 5.0); }
    #[test] fn test_nav_history_can_undo() { let mut h = NavigationHistory::new(); assert!(!h.can_undo()); let c = ViewportCamera::default(); h.push(&c); assert!(h.can_undo()); }
    #[test] fn test_nav_history_can_redo() { let mut h = NavigationHistory::new(); let c = ViewportCamera::default(); h.push(&c); assert!(!h.can_redo()); h.undo(&mut ViewportCamera::default().clone()); assert!(h.can_redo()); }
    #[test] fn test_nav_history_clear() { let mut h = NavigationHistory::new(); let c = ViewportCamera::default(); h.push(&c); h.push(&c); h.clear(); assert_eq!(h.size(), 0); }
    #[test] fn test_nav_button_enum() { assert_ne!(NavigationButton::LeftMouse, NavigationButton::RightMouse); }
}
