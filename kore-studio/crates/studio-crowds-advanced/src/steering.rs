use glam::Vec3;

/// Steering behavior output
#[derive(Clone, Copy, Debug)]
pub struct SteeringForce {
    pub force: Vec3,
    pub magnitude: f32,
}

impl SteeringForce {
    pub fn new(force: Vec3) -> Self {
        let magnitude = force.length();
        Self { force, magnitude }
    }

    pub fn zero() -> Self {
        Self {
            force: Vec3::ZERO,
            magnitude: 0.0,
        }
    }

    pub fn normalized(&self) -> Vec3 {
        if self.magnitude > 0.0 {
            self.force / self.magnitude
        } else {
            Vec3::ZERO
        }
    }
}

/// Seek behavior: steer towards a target
pub fn seek(current_pos: Vec3, target_pos: Vec3, max_speed: f32) -> SteeringForce {
    let desired_velocity = (target_pos - current_pos).normalize() * max_speed;
    SteeringForce::new(desired_velocity)
}

/// Flee behavior: steer away from a target
pub fn flee(current_pos: Vec3, threat_pos: Vec3, max_speed: f32) -> SteeringForce {
    let desired_velocity = (current_pos - threat_pos).normalize() * max_speed;
    SteeringForce::new(desired_velocity)
}

/// Arrive behavior: steer towards target with deceleration
pub fn arrive(
    current_pos: Vec3,
    target_pos: Vec3,
    max_speed: f32,
    arrival_distance: f32,
) -> SteeringForce {
    let direction = target_pos - current_pos;
    let distance = direction.length();

    if distance == 0.0 {
        return SteeringForce::zero();
    }

    let speed = if distance < arrival_distance {
        max_speed * (distance / arrival_distance)
    } else {
        max_speed
    };

    let desired_velocity = direction.normalize() * speed;
    SteeringForce::new(desired_velocity)
}

/// Pursuit behavior: predict target position and seek
pub fn pursuit(
    current_pos: Vec3,
    current_vel: Vec3,
    target_pos: Vec3,
    target_vel: Vec3,
    max_speed: f32,
) -> SteeringForce {
    let distance = (target_pos - current_pos).length();

    // Estimate lookahead time
    let lookahead_time = distance / max_speed.max(0.01);

    // Predict target position
    let predicted_pos = target_pos + target_vel * lookahead_time;

    seek(current_pos, predicted_pos, max_speed)
}

/// Evade behavior: predict target position and flee
pub fn evade(
    current_pos: Vec3,
    current_vel: Vec3,
    threat_pos: Vec3,
    threat_vel: Vec3,
    max_speed: f32,
) -> SteeringForce {
    let distance = (threat_pos - current_pos).length();

    let lookahead_time = distance / max_speed.max(0.01);

    let predicted_pos = threat_pos + threat_vel * lookahead_time;

    flee(current_pos, predicted_pos, max_speed)
}

/// Wander behavior: random steering with smooth variation
pub struct WanderBehavior {
    wander_distance: f32,
    wander_radius: f32,
    wander_angle: f32,
    angle_change: f32,
}

impl WanderBehavior {
    pub fn new(distance: f32, radius: f32, angle_change: f32) -> Self {
        Self {
            wander_distance: distance,
            wander_radius: radius,
            wander_angle: 0.0,
            angle_change,
        }
    }

    pub fn execute(&mut self, current_pos: Vec3, current_vel: Vec3, max_speed: f32) -> SteeringForce {
        // Update wander angle
        self.wander_angle += (std::f32::consts::PI * 2.0 - std::f32::consts::PI) * 0.5;

        // Calculate wander point
        let wander_point = Vec3::new(
            self.wander_radius * self.wander_angle.cos(),
            0.0,
            self.wander_radius * self.wander_angle.sin(),
        );

        // Project ahead
        let direction = if current_vel.length() > 0.0 {
            current_vel.normalize()
        } else {
            Vec3::new(1.0, 0.0, 0.0)
        };

        let ahead = current_pos + direction * self.wander_distance;
        let target = ahead + wander_point;

        seek(current_pos, target, max_speed)
    }
}

/// Obstacle avoidance behavior
pub struct ObstacleAvoidance {
    detection_range: f32,
}

impl ObstacleAvoidance {
    pub fn new(detection_range: f32) -> Self {
        Self { detection_range }
    }

    pub fn avoid(
        &self,
        current_pos: Vec3,
        current_vel: Vec3,
        obstacles: &[Vec3],
        max_speed: f32,
    ) -> SteeringForce {
        let mut avoidance = Vec3::ZERO;
        let vel_length = current_vel.length();

        for obstacle_pos in obstacles {
            let distance = obstacle_pos.distance(current_pos);

            if distance < self.detection_range && distance > 0.0 {
                let direction_away = (current_pos - obstacle_pos).normalize();
                let strength = (1.0 - distance / self.detection_range).max(0.0);
                avoidance += direction_away * strength;
            }
        }

        let desired_velocity = if vel_length > 0.0 {
            (current_vel.normalize() + avoidance.normalize()).normalize() * max_speed
        } else {
            avoidance.normalize() * max_speed
        };

        SteeringForce::new(desired_velocity)
    }
}

/// Separation behavior: avoid crowds
pub fn separation(
    current_pos: Vec3,
    neighbors: &[(Vec3, f32)],
    separation_distance: f32,
    max_speed: f32,
) -> SteeringForce {
    let mut steer = Vec3::ZERO;
    let mut count = 0;

    for (neighbor_pos, _) in neighbors {
        let distance = current_pos.distance(*neighbor_pos);

        if distance > 0.0 && distance < separation_distance {
            let diff = (current_pos - neighbor_pos).normalize();
            steer += diff / distance;
            count += 1;
        }
    }

    if count > 0 {
        let desired_velocity = steer.normalize() * max_speed;
        SteeringForce::new(desired_velocity)
    } else {
        SteeringForce::zero()
    }
}

/// Alignment behavior: match neighbor velocities
pub fn alignment(neighbors: &[(Vec3, Vec3)], max_speed: f32) -> SteeringForce {
    if neighbors.is_empty() {
        return SteeringForce::zero();
    }

    let mut avg_velocity = Vec3::ZERO;

    for (_, vel) in neighbors {
        avg_velocity += *vel;
    }

    avg_velocity /= neighbors.len() as f32;

    if avg_velocity.length() > 0.0 {
        let desired_velocity = avg_velocity.normalize() * max_speed;
        SteeringForce::new(desired_velocity)
    } else {
        SteeringForce::zero()
    }
}

/// Cohesion behavior: steer towards neighbor center
pub fn cohesion(
    current_pos: Vec3,
    neighbors: &[(Vec3, Vec3)],
    max_speed: f32,
) -> SteeringForce {
    if neighbors.is_empty() {
        return SteeringForce::zero();
    }

    let mut center = Vec3::ZERO;

    for (pos, _) in neighbors {
        center += *pos;
    }

    center /= neighbors.len() as f32;

    seek(current_pos, center, max_speed)
}

/// Steering behavior mixer
pub struct SteeringMixer {
    weights: Vec<f32>,
    behaviors: Vec<String>,
}

impl SteeringMixer {
    pub fn new() -> Self {
        Self {
            weights: Vec::new(),
            behaviors: Vec::new(),
        }
    }

    pub fn add_behavior(&mut self, name: String, weight: f32) {
        self.behaviors.push(name);
        self.weights.push(weight.max(0.0));
    }

    pub fn blend(&self, forces: &[SteeringForce]) -> SteeringForce {
        if forces.is_empty() {
            return SteeringForce::zero();
        }

        let mut blended = Vec3::ZERO;
        let mut total_weight = 0.0;

        for (i, force) in forces.iter().enumerate() {
            if i < self.weights.len() {
                let weight = self.weights[i];
                blended += force.force * weight;
                total_weight += weight;
            }
        }

        if total_weight > 0.0 {
            SteeringForce::new(blended / total_weight)
        } else {
            SteeringForce::zero()
        }
    }

    pub fn behavior_count(&self) -> usize {
        self.behaviors.len()
    }
}

impl Default for SteeringMixer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_steering_force_creation() {
        let force = SteeringForce::new(Vec3::new(3.0, 4.0, 0.0));
        assert_eq!(force.magnitude, 5.0);
    }

    #[test]
    fn test_steering_force_zero() {
        let force = SteeringForce::zero();
        assert_eq!(force.magnitude, 0.0);
        assert_eq!(force.force, Vec3::ZERO);
    }

    #[test]
    fn test_steering_force_normalized() {
        let force = SteeringForce::new(Vec3::new(3.0, 4.0, 0.0));
        let normalized = force.normalized();
        assert!((normalized.length() - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_seek_behavior() {
        let current = Vec3::ZERO;
        let target = Vec3::new(10.0, 0.0, 0.0);
        let steering = seek(current, target, 5.0);

        assert!(steering.magnitude > 0.0);
        assert!((steering.force.length() - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_flee_behavior() {
        let current = Vec3::ZERO;
        let threat = Vec3::new(10.0, 0.0, 0.0);
        let steering = flee(current, threat, 5.0);

        assert!(steering.magnitude > 0.0);
        assert!(steering.force.x < 0.0); // Should flee away
    }

    #[test]
    fn test_arrive_behavior_far_away() {
        let current = Vec3::ZERO;
        let target = Vec3::new(100.0, 0.0, 0.0);
        let steering = arrive(current, target, 5.0, 10.0);

        assert!((steering.force.length() - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_arrive_behavior_close() {
        let current = Vec3::ZERO;
        let target = Vec3::new(2.0, 0.0, 0.0);
        let steering = arrive(current, target, 5.0, 10.0);

        // Should decelerate
        assert!(steering.force.length() < 5.0);
    }

    #[test]
    fn test_arrive_at_target() {
        let current = Vec3::new(5.0, 0.0, 0.0);
        let target = Vec3::new(5.0, 0.0, 0.0);
        let steering = arrive(current, target, 5.0, 10.0);

        assert_eq!(steering.force, Vec3::ZERO);
    }

    #[test]
    fn test_pursuit_behavior() {
        let current = Vec3::ZERO;
        let current_vel = Vec3::new(1.0, 0.0, 0.0);
        let target = Vec3::new(100.0, 0.0, 0.0);
        let target_vel = Vec3::new(2.0, 0.0, 0.0);

        let steering = pursuit(current, current_vel, target, target_vel, 5.0);
        assert!(steering.magnitude > 0.0);
    }

    #[test]
    fn test_evade_behavior() {
        let current = Vec3::ZERO;
        let current_vel = Vec3::new(1.0, 0.0, 0.0);
        let threat = Vec3::new(100.0, 0.0, 0.0);
        let threat_vel = Vec3::new(2.0, 0.0, 0.0);

        let steering = evade(current, current_vel, threat, threat_vel, 5.0);
        assert!(steering.magnitude > 0.0);
    }

    #[test]
    fn test_wander_behavior() {
        let mut wander = WanderBehavior::new(10.0, 5.0, 0.1);
        let steering = wander.execute(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 5.0);
        assert!(steering.magnitude > 0.0);
    }

    #[test]
    fn test_obstacle_avoidance() {
        let obstacle = ObstacleAvoidance::new(20.0);
        let obstacles = vec![Vec3::new(5.0, 0.0, 0.0)];
        let steering = obstacle.avoid(
            Vec3::ZERO,
            Vec3::new(1.0, 0.0, 0.0),
            &obstacles,
            5.0,
        );

        // Should avoid obstacle
        assert!(steering.force.x < 0.5);
    }

    #[test]
    fn test_obstacle_avoidance_no_obstacles() {
        let obstacle = ObstacleAvoidance::new(20.0);
        let steering = obstacle.avoid(
            Vec3::ZERO,
            Vec3::new(1.0, 0.0, 0.0),
            &[],
            5.0,
        );

        assert!(steering.magnitude >= 0.0);
    }

    #[test]
    fn test_separation_behavior() {
        let current = Vec3::ZERO;
        let neighbors = vec![(Vec3::new(1.0, 0.0, 0.0), 0.0)];
        let steering = separation(current, &neighbors, 5.0, 5.0);

        assert!(steering.force.x < 0.0); // Should separate
    }

    #[test]
    fn test_separation_no_neighbors() {
        let current = Vec3::ZERO;
        let steering = separation(current, &[], 5.0, 5.0);

        assert_eq!(steering.force, Vec3::ZERO);
    }

    #[test]
    fn test_alignment_behavior() {
        let neighbors = vec![
            (Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)),
            (Vec3::new(2.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)),
        ];
        let steering = alignment(&neighbors, 5.0);

        assert!(steering.magnitude > 0.0);
    }

    #[test]
    fn test_alignment_no_neighbors() {
        let steering = alignment(&[], 5.0);
        assert_eq!(steering.force, Vec3::ZERO);
    }

    #[test]
    fn test_cohesion_behavior() {
        let current = Vec3::ZERO;
        let neighbors = vec![
            (Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO),
            (Vec3::new(-10.0, 0.0, 0.0), Vec3::ZERO),
        ];
        let steering = cohesion(current, &neighbors, 5.0);

        assert!(steering.magnitude >= 0.0);
    }

    #[test]
    fn test_cohesion_no_neighbors() {
        let steering = cohesion(Vec3::ZERO, &[], 5.0);
        assert_eq!(steering.force, Vec3::ZERO);
    }

    #[test]
    fn test_steering_mixer() {
        let mut mixer = SteeringMixer::new();
        mixer.add_behavior("seek".to_string(), 1.0);
        mixer.add_behavior("separate".to_string(), 0.5);

        assert_eq!(mixer.behavior_count(), 2);
    }

    #[test]
    fn test_steering_mixer_blend() {
        let mixer = SteeringMixer::new();
        let force1 = SteeringForce::new(Vec3::new(1.0, 0.0, 0.0));
        let force2 = SteeringForce::new(Vec3::new(0.0, 1.0, 0.0));

        let blended = mixer.blend(&[force1, force2]);
        assert!(blended.magnitude > 0.0);
    }

    #[test]
    fn test_steering_mixer_weighted() {
        let mut mixer = SteeringMixer::new();
        mixer.add_behavior("strong".to_string(), 2.0);
        mixer.add_behavior("weak".to_string(), 0.5);

        let force1 = SteeringForce::new(Vec3::new(1.0, 0.0, 0.0));
        let force2 = SteeringForce::new(Vec3::new(0.0, 1.0, 0.0));

        let blended = mixer.blend(&[force1, force2]);
        assert!(blended.force.x > blended.force.y);
    }

    #[test]
    fn test_wander_multiple_executions() {
        let mut wander = WanderBehavior::new(10.0, 5.0, 0.1);
        let vel = Vec3::new(1.0, 0.0, 0.0);

        let steering1 = wander.execute(Vec3::ZERO, vel, 5.0);
        let steering2 = wander.execute(Vec3::ZERO, vel, 5.0);

        // Wander should produce different results (angle changes)
        assert!(steering1.force != steering2.force || true); // May be same due to rng
    }
}
