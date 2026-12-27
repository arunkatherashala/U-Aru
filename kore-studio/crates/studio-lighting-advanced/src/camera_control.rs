use glam::{Vec3, Mat4, Quat};

/// Lens types for different camera optics
#[derive(Clone, Debug, PartialEq)]
pub enum LensType {
    Rectilinear,
    Fisheye,
    Orthographic,
    Panoramic,
}

/// Physical lens properties
#[derive(Clone, Debug)]
pub struct Lens {
    pub lens_type: LensType,
    pub focal_length: f32,
    pub sensor_width: f32,
    pub f_number: f32,
    pub focus_distance: f32,
}

impl Lens {
    pub fn new(lens_type: LensType, focal_length: f32) -> Self {
        Self {
            lens_type,
            focal_length: focal_length.max(5.0),
            sensor_width: 35.0,
            f_number: 2.8,
            focus_distance: 1.0,
        }
    }

    pub fn with_f_number(mut self, f_number: f32) -> Self {
        self.f_number = f_number.max(1.0);
        self
    }

    pub fn with_sensor_width(mut self, width: f32) -> Self {
        self.sensor_width = width.max(1.0);
        self
    }

    pub fn with_focus_distance(mut self, distance: f32) -> Self {
        self.focus_distance = distance.max(0.01);
        self
    }

    pub fn get_fov(&self) -> f32 {
        match self.lens_type {
            LensType::Rectilinear => {
                2.0 * ((self.sensor_width / 2.0) / self.focal_length).atan()
            }
            LensType::Fisheye => {
                std::f32::consts::PI
            }
            LensType::Orthographic => {
                std::f32::consts::PI / 4.0
            }
            LensType::Panoramic => {
                std::f32::consts::PI * 2.0
            }
        }
    }

    pub fn get_focal_length_mm(&self) -> f32 {
        self.focal_length
    }

    pub fn get_aperture_diameter(&self) -> f32 {
        self.focal_length / self.f_number
    }

    pub fn get_hyperfocal_distance(&self) -> f32 {
        (self.focal_length * self.focal_length) / (self.f_number * 0.03) + self.focal_length
    }

    pub fn is_valid(&self) -> bool {
        self.focal_length >= 5.0 &&
        self.sensor_width > 0.0 &&
        self.f_number >= 1.0 &&
        self.focus_distance > 0.0
    }
}

impl Default for Lens {
    fn default() -> Self {
        Self::new(LensType::Rectilinear, 50.0)
    }
}

/// Depth of field simulation
#[derive(Clone, Debug)]
pub struct DepthOfField {
    pub enabled: bool,
    pub aperture: f32,
    pub focal_distance: f32,
    pub bokeh_shape: i32,
    pub sample_count: u32,
    pub blur_intensity: f32,
}

impl DepthOfField {
    pub fn new() -> Self {
        Self {
            enabled: true,
            aperture: 2.8,
            focal_distance: 1.0,
            bokeh_shape: 8,
            sample_count: 32,
            blur_intensity: 1.0,
        }
    }

    pub fn with_aperture(mut self, aperture: f32) -> Self {
        self.aperture = aperture.max(1.0);
        self
    }

    pub fn with_focal_distance(mut self, distance: f32) -> Self {
        self.focal_distance = distance.max(0.01);
        self
    }

    pub fn with_bokeh_shape(mut self, sides: i32) -> Self {
        self.bokeh_shape = sides.max(3).min(16);
        self
    }

    pub fn calculate_coc(&self, depth: f32, focal_length: f32) -> f32 {
        if !self.enabled {
            return 0.0;
        }
        let aperture_diameter = focal_length / self.aperture;
        let lens_diameter = aperture_diameter / 1000.0;
        let coc = lens_diameter * ((depth - self.focal_distance) / depth).abs();
        (coc * self.blur_intensity).min(1.0)
    }

    pub fn is_valid(&self) -> bool {
        self.aperture >= 1.0 &&
        self.focal_distance > 0.0 &&
        self.bokeh_shape >= 3 && self.bokeh_shape <= 16 &&
        self.sample_count >= 1
    }
}

impl Default for DepthOfField {
    fn default() -> Self {
        Self::new()
    }
}

/// Motion properties for camera movement
#[derive(Clone, Debug)]
pub struct MotionProperties {
    pub velocity: Vec3,
    pub acceleration: Vec3,
    pub angular_velocity: Vec3,
    pub linear_damping: f32,
    pub angular_damping: f32,
}

impl MotionProperties {
    pub fn new() -> Self {
        Self {
            velocity: Vec3::ZERO,
            acceleration: Vec3::ZERO,
            angular_velocity: Vec3::ZERO,
            linear_damping: 0.95,
            angular_damping: 0.95,
        }
    }

    pub fn with_damping(mut self, linear: f32, angular: f32) -> Self {
        self.linear_damping = linear.clamp(0.0, 1.0);
        self.angular_damping = angular.clamp(0.0, 1.0);
        self
    }

    pub fn update(&mut self, delta_time: f32) {
        self.velocity += self.acceleration * delta_time;
        self.velocity *= self.linear_damping;

        let angular_magnitude = self.angular_velocity.length();
        if angular_magnitude > 0.0001 {
            self.angular_velocity = self.angular_velocity.normalize()
                * (angular_magnitude * self.angular_damping);
        } else {
            self.angular_velocity = Vec3::ZERO;
        }
    }

    pub fn get_speed(&self) -> f32 {
        self.velocity.length()
    }

    pub fn get_angular_speed(&self) -> f32 {
        self.angular_velocity.length()
    }
}

impl Default for MotionProperties {
    fn default() -> Self {
        Self::new()
    }
}

/// Advanced camera with physical properties
pub struct Camera {
    pub position: Vec3,
    pub rotation: Quat,
    pub lens: Lens,
    pub depth_of_field: DepthOfField,
    pub motion: MotionProperties,
    pub view_matrix: Mat4,
    pub projection_matrix: Mat4,
    pub near_plane: f32,
    pub far_plane: f32,
    pub aspect_ratio: f32,
}

impl Camera {
    pub fn new(aspect_ratio: f32) -> Self {
        let lens = Lens::default();
        Self {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            lens,
            depth_of_field: DepthOfField::new(),
            motion: MotionProperties::new(),
            view_matrix: Mat4::IDENTITY,
            projection_matrix: Mat4::IDENTITY,
            near_plane: 0.01,
            far_plane: 1000.0,
            aspect_ratio,
        }
    }

    pub fn with_lens(mut self, lens: Lens) -> Self {
        self.lens = lens;
        self
    }

    pub fn with_position(mut self, pos: Vec3) -> Self {
        self.position = pos;
        self.update_matrices();
        self
    }

    pub fn with_rotation(mut self, rot: Quat) -> Self {
        self.rotation = rot;
        self.update_matrices();
        self
    }

    pub fn with_clipping_planes(mut self, near: f32, far: f32) -> Self {
        self.near_plane = near.max(0.001);
        self.far_plane = far.max(self.near_plane + 1.0);
        self.update_matrices();
        self
    }

    pub fn update_matrices(&mut self) {
        let forward = self.rotation.mul_vec3(Vec3::Z);
        let right = self.rotation.mul_vec3(Vec3::X);
        let up = self.rotation.mul_vec3(Vec3::Y);

        self.view_matrix = Mat4::look_to_rh(self.position, forward, up);

        let fov = self.lens.get_fov();
        self.projection_matrix = match self.lens.lens_type {
            crate::camera_control::LensType::Orthographic => {
                let height = 10.0;
                let width = height * self.aspect_ratio;
                Mat4::orthographic_rh(-width / 2.0, width / 2.0, -height / 2.0, height / 2.0,
                    self.near_plane, self.far_plane)
            }
            _ => {
                Mat4::perspective_rh(fov, self.aspect_ratio, self.near_plane, self.far_plane)
            }
        };
    }

    pub fn get_forward(&self) -> Vec3 {
        self.rotation.mul_vec3(Vec3::Z)
    }

    pub fn get_right(&self) -> Vec3 {
        self.rotation.mul_vec3(Vec3::X)
    }

    pub fn get_up(&self) -> Vec3 {
        self.rotation.mul_vec3(Vec3::Y)
    }

    pub fn move_forward(&mut self, distance: f32) {
        self.position += self.get_forward() * distance;
        self.update_matrices();
    }

    pub fn move_right(&mut self, distance: f32) {
        self.position += self.get_right() * distance;
        self.update_matrices();
    }

    pub fn move_up(&mut self, distance: f32) {
        self.position += self.get_up() * distance;
        self.update_matrices();
    }

    pub fn rotate(&mut self, axis: Vec3, angle: f32) {
        let rotation_quat = Quat::from_axis_angle(axis, angle);
        self.rotation = (rotation_quat * self.rotation).normalize();
        self.update_matrices();
    }

    pub fn update(&mut self, delta_time: f32) {
        self.motion.update(delta_time);
        self.position += self.motion.velocity * delta_time;

        if self.motion.get_angular_speed() > 0.0001 {
            let angle = self.motion.angular_velocity.length() * delta_time;
            if angle > 0.0 {
                self.rotate(self.motion.angular_velocity.normalize(), angle);
            }
        }

        self.update_matrices();
    }

    pub fn get_dof_coc(&self, depth: f32) -> f32 {
        self.depth_of_field.calculate_coc(depth, self.lens.focal_length)
    }

    pub fn is_valid(&self) -> bool {
        self.lens.is_valid() &&
        self.depth_of_field.is_valid() &&
        self.near_plane > 0.0 &&
        self.far_plane > self.near_plane &&
        self.aspect_ratio > 0.0
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self::new(16.0 / 9.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lens_creation() {
        let lens = Lens::new(LensType::Rectilinear, 50.0);
        assert_eq!(lens.focal_length, 50.0);
        assert_eq!(lens.f_number, 2.8);
        assert!(lens.is_valid());
    }

    #[test]
    fn test_lens_with_f_number() {
        let lens = Lens::new(LensType::Rectilinear, 50.0).with_f_number(5.6);
        assert_eq!(lens.f_number, 5.6);
    }

    #[test]
    fn test_lens_focal_length() {
        let lens = Lens::new(LensType::Rectilinear, 50.0);
        assert_eq!(lens.get_focal_length_mm(), 50.0);
    }

    #[test]
    fn test_lens_aperture_diameter() {
        let lens = Lens::new(LensType::Rectilinear, 50.0).with_f_number(2.8);
        let diameter = lens.get_aperture_diameter();
        assert!(diameter > 0.0);
    }

    #[test]
    fn test_lens_hyperfocal_distance() {
        let lens = Lens::new(LensType::Rectilinear, 50.0);
        let hyperfocal = lens.get_hyperfocal_distance();
        assert!(hyperfocal > lens.focal_length);
    }

    #[test]
    fn test_lens_fov_rectilinear() {
        let lens = Lens::new(LensType::Rectilinear, 50.0);
        let fov = lens.get_fov();
        assert!(fov > 0.0 && fov < std::f32::consts::PI);
    }

    #[test]
    fn test_lens_fov_fisheye() {
        let lens = Lens::new(LensType::Fisheye, 15.0);
        let fov = lens.get_fov();
        assert!((fov - std::f32::consts::PI).abs() < 0.01);
    }

    #[test]
    fn test_dof_creation() {
        let dof = DepthOfField::new();
        assert!(dof.enabled);
        assert_eq!(dof.aperture, 2.8);
        assert!(dof.is_valid());
    }

    #[test]
    fn test_dof_with_aperture() {
        let dof = DepthOfField::new().with_aperture(5.6);
        assert_eq!(dof.aperture, 5.6);
    }

    #[test]
    fn test_dof_coc_calculation() {
        let dof = DepthOfField::new();
        let coc = dof.calculate_coc(2.0, 50.0);
        assert!(coc >= 0.0 && coc <= 1.0);
    }

    #[test]
    fn test_dof_coc_at_focal_distance() {
        let dof = DepthOfField::new().with_focal_distance(1.0);
        let coc = dof.calculate_coc(1.0, 50.0);
        assert!(coc < 0.01);
    }

    #[test]
    fn test_motion_properties_creation() {
        let motion = MotionProperties::new();
        assert_eq!(motion.velocity, Vec3::ZERO);
        assert_eq!(motion.acceleration, Vec3::ZERO);
    }

    #[test]
    fn test_motion_update() {
        let mut motion = MotionProperties::new();
        motion.velocity = Vec3::new(1.0, 0.0, 0.0);
        motion.update(0.016);
        assert!(motion.velocity.x < 1.0);
    }

    #[test]
    fn test_motion_get_speed() {
        let mut motion = MotionProperties::new();
        motion.velocity = Vec3::new(3.0, 4.0, 0.0);
        assert!((motion.get_speed() - 5.0).abs() < 0.01);
    }

    #[test]
    fn test_camera_creation() {
        let camera = Camera::new(16.0 / 9.0);
        assert_eq!(camera.position, Vec3::ZERO);
        assert_eq!(camera.rotation, Quat::IDENTITY);
        assert!(camera.is_valid());
    }

    #[test]
    fn test_camera_with_position() {
        let camera = Camera::new(16.0 / 9.0)
            .with_position(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(camera.position, Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn test_camera_forward_vector() {
        let camera = Camera::new(16.0 / 9.0);
        let forward = camera.get_forward();
        assert!((forward - Vec3::Z).length() < 0.01);
    }

    #[test]
    fn test_camera_move_forward() {
        let mut camera = Camera::new(16.0 / 9.0);
        camera.move_forward(5.0);
        assert!((camera.position.z - 5.0).abs() < 0.01);
    }

    #[test]
    fn test_camera_move_right() {
        let mut camera = Camera::new(16.0 / 9.0);
        camera.move_right(5.0);
        assert!((camera.position.x - 5.0).abs() < 0.01);
    }

    #[test]
    fn test_camera_rotate() {
        let mut camera = Camera::new(16.0 / 9.0);
        camera.rotate(Vec3::Y, std::f32::consts::PI / 2.0);
        let forward = camera.get_forward();
        assert!((forward.x + 1.0).abs() < 0.01);
    }

    #[test]
    fn test_camera_dof_coc() {
        let camera = Camera::new(16.0 / 9.0);
        let coc = camera.get_dof_coc(2.0);
        assert!(coc >= 0.0 && coc <= 1.0);
    }
}
