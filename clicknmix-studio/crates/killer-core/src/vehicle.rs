//! Vehicle dynamics (K Studios item 60).
//!
//! Bicycle-model car: throttle/brake with quadratic drag, steering
//! with a rate limit, heading from wheelbase geometry, wheel spin,
//! lateral-g estimate, and a 4-wheel ground sampler that gives body
//! height/pitch/roll for suspension posing. Tyre slip curves and
//! rigid-body chassis collision are still pending.

use crate::math::Vec3;

#[derive(Clone, Debug, PartialEq)]
pub struct Vehicle {
    pub position: Vec3,
    /// Radians around Y; 0 faces +Z.
    pub heading: f32,
    pub speed: f32,
    pub steering: f32,
    pub wheel_spin: f32,
    pub wheelbase: f32,
    pub track_width: f32,
    pub wheel_radius: f32,
    pub max_steer: f32,
    pub engine_accel: f32,
    pub brake_decel: f32,
    pub drag: f32,
    pub max_speed: f32,
    pub max_reverse: f32,
}
impl Default for Vehicle {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO, heading: 0.0, speed: 0.0, steering: 0.0,
            wheel_spin: 0.0, wheelbase: 2.7, track_width: 1.6,
            wheel_radius: 0.33, max_steer: 0.55, engine_accel: 6.0,
            brake_decel: 9.0, drag: 0.012, max_speed: 55.0, max_reverse: 8.0,
        }
    }
}
impl Vehicle {
    pub fn forward(&self) -> Vec3 {
        Vec3::new(self.heading.sin(), 0.0, self.heading.cos())
    }
    /// One dynamics step. `throttle` -1 (brake/reverse) .. 1,
    /// `steer` -1 (left) .. 1 (right).
    pub fn step(&mut self, dt: f32, throttle: f32, steer: f32) {
        let dt = dt.clamp(0.0, 0.1);
        if dt == 0.0 { return; }
        // Steering chases the target at a limited rate.
        let target = steer.clamp(-1.0, 1.0) * self.max_steer;
        let rate = 3.5 * dt;
        self.steering += (target - self.steering).clamp(-rate, rate);
        // Longitudinal: engine / brake / reverse + drag + rolling.
        let throttle = throttle.clamp(-1.0, 1.0);
        let mut accel = -self.drag * self.speed * self.speed.abs()
            - 0.15 * self.speed.signum();
        if throttle > 0.0 {
            accel += throttle * self.engine_accel;
        } else if throttle < 0.0 {
            if self.speed > 0.2 {
                accel += throttle * self.brake_decel; // braking
            } else {
                accel += throttle * self.engine_accel * 0.5; // reverse
            }
        }
        self.speed = (self.speed + accel * dt)
            .clamp(-self.max_reverse, self.max_speed);
        if throttle == 0.0 && self.speed.abs() < 0.05 { self.speed = 0.0; }
        // Bicycle-model yaw.
        let yaw_rate = self.speed / self.wheelbase * self.steering.tan();
        self.heading += yaw_rate * dt;
        self.position = self.position + self.forward() * (self.speed * dt);
        self.wheel_spin += self.speed / self.wheel_radius * dt;
    }
    pub fn yaw_rate(&self) -> f32 {
        self.speed / self.wheelbase * self.steering.tan()
    }
    /// Lateral acceleration in g (cornering load).
    pub fn lateral_g(&self) -> f32 {
        (self.speed * self.yaw_rate()).abs() / 9.81
    }
    pub fn speed_kmh(&self) -> f32 { self.speed * 3.6 }
    /// Wheel world positions: [front-left, front-right, rear-left,
    /// rear-right] on the ground plane (y from position).
    pub fn wheel_positions(&self) -> [Vec3; 4] {
        let f = self.forward();
        let r = Vec3::new(f.z, 0.0, -f.x);
        let (hl, hw) = (self.wheelbase * 0.5, self.track_width * 0.5);
        [
            self.position + f * hl - r * hw,
            self.position + f * hl + r * hw,
            self.position - f * hl - r * hw,
            self.position - f * hl + r * hw,
        ]
    }
    /// Suspension pose from ground heights under the 4 wheels:
    /// (body_y, pitch_rad, roll_rad).
    pub fn suspension_pose(&self, heights: [f32; 4]) -> (f32, f32, f32) {
        let y = heights.iter().sum::<f32>() / 4.0 + self.wheel_radius;
        let front = (heights[0] + heights[1]) * 0.5;
        let rear = (heights[2] + heights[3]) * 0.5;
        let left = (heights[0] + heights[2]) * 0.5;
        let right = (heights[1] + heights[3]) * 0.5;
        let pitch = ((rear - front) / self.wheelbase).atan();
        let roll = ((left - right) / self.track_width).atan();
        (y, pitch, roll)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn drive(v: &mut Vehicle, seconds: f32, throttle: f32, steer: f32) {
        let steps = (seconds * 60.0) as usize;
        for _ in 0..steps { v.step(1.0 / 60.0, throttle, steer); }
    }
    #[test]
    fn accelerates_drag_limits_and_brakes() {
        let mut v = Vehicle::default();
        drive(&mut v, 5.0, 1.0, 0.0);
        assert!(v.speed > 15.0 && v.speed < v.max_speed, "speed {}", v.speed);
        assert!(v.position.z > 40.0 && v.position.x.abs() < 0.01);
        assert!(v.wheel_spin > 50.0);
        let fast = v.speed;
        drive(&mut v, 30.0, 1.0, 0.0);
        assert!(v.speed > fast && v.speed <= v.max_speed);
        // Drag terminal velocity is below the hard cap.
        assert!(v.speed < 40.0, "terminal {}", v.speed);
        drive(&mut v, 4.0, -1.0, 0.0);
        assert!(v.speed < 0.5, "braked speed {}", v.speed);
    }
    #[test]
    fn steering_turns_and_reverse_works() {
        let mut v = Vehicle::default();
        drive(&mut v, 3.0, 1.0, 0.0);
        let straight_z = v.position.z;
        drive(&mut v, 2.0, 0.6, 1.0);
        assert!(v.heading > 0.3, "heading {}", v.heading);
        assert!(v.position.x > 0.3, "x {}", v.position.x);
        assert!(v.position.z > straight_z);
        assert!(v.lateral_g() > 0.05);
        let mut r = Vehicle::default();
        drive(&mut r, 2.0, -1.0, 0.0);
        assert!(r.speed < -1.0 && r.position.z < -1.0);
        assert!(r.speed >= -r.max_reverse);
    }
    #[test]
    fn suspension_pose_from_ground() {
        let v = Vehicle::default();
        let (y, pitch, roll) = v.suspension_pose([0.0, 0.0, 0.0, 0.0]);
        assert!((y - v.wheel_radius).abs() < 1e-6 && pitch == 0.0 && roll == 0.0);
        // Front wheels on a ramp: nose up (negative pitch here),
        // left side raised: positive roll.
        let (_, pitch, roll) = v.suspension_pose([0.5, 0.0, 0.0, 0.0]);
        assert!(pitch < 0.0 && roll > 0.0);
        let wheels = v.wheel_positions();
        assert!((wheels[0].z - v.wheelbase * 0.5).abs() < 1e-6);
    }
}
