use glam::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct SteeringForce { pub force: Vec3, pub magnitude: f32 }

impl SteeringForce {
    pub fn new(force: Vec3) -> Self { let magnitude = force.length(); Self { force, magnitude } }
    pub fn zero() -> Self { Self { force: Vec3::ZERO, magnitude: 0.0 } }
}

pub fn seek(current_pos: Vec3, target_pos: Vec3, max_speed: f32) -> SteeringForce {
    SteeringForce::new((target_pos - current_pos).normalize() * max_speed)
}

pub fn flee(current_pos: Vec3, threat_pos: Vec3, max_speed: f32) -> SteeringForce {
    SteeringForce::new((current_pos - threat_pos).normalize() * max_speed)
}

pub fn arrive(current_pos: Vec3, target_pos: Vec3, max_speed: f32, arrival_distance: f32) -> SteeringForce {
    let direction = target_pos - current_pos;
    let distance = direction.length();
    if distance == 0.0 { return SteeringForce::zero(); }
    let speed = if distance < arrival_distance { max_speed * (distance / arrival_distance) } else { max_speed };
    SteeringForce::new(direction.normalize() * speed)
}

pub fn pursuit(current_pos: Vec3, _current_vel: Vec3, target_pos: Vec3, target_vel: Vec3, max_speed: f32) -> SteeringForce {
    let distance = (target_pos - current_pos).length();
    let lookahead_time = distance / max_speed.max(0.01);
    let predicted_pos = target_pos + target_vel * lookahead_time;
    seek(current_pos, predicted_pos, max_speed)
}

pub fn evade(current_pos: Vec3, _current_vel: Vec3, threat_pos: Vec3, threat_vel: Vec3, max_speed: f32) -> SteeringForce {
    let distance = (threat_pos - current_pos).length();
    let lookahead_time = distance / max_speed.max(0.01);
    let predicted_pos = threat_pos + threat_vel * lookahead_time;
    flee(current_pos, predicted_pos, max_speed)
}

pub struct WanderBehavior { wander_distance: f32, wander_radius: f32, wander_angle: f32 }
impl WanderBehavior {
    pub fn new(distance: f32, radius: f32, _angle_change: f32) -> Self { Self { wander_distance: distance, wander_radius: radius, wander_angle: 0.0 } }
    pub fn execute(&mut self, current_pos: Vec3, current_vel: Vec3, max_speed: f32) -> SteeringForce {
        self.wander_angle += 0.5;
        let wander_point = Vec3::new(self.wander_radius * self.wander_angle.cos(), 0.0, self.wander_radius * self.wander_angle.sin());
        let direction = if current_vel.length() > 0.0 { current_vel.normalize() } else { Vec3::Z };
        let target = current_pos + direction * self.wander_distance + wander_point;
        seek(current_pos, target, max_speed)
    }
}

pub struct ObstacleAvoidance { detection_range: f32 }
impl ObstacleAvoidance {
    pub fn new(detection_range: f32) -> Self { Self { detection_range } }
    pub fn avoid(&self, current_pos: Vec3, current_vel: Vec3, obstacles: &[Vec3], max_speed: f32) -> SteeringForce {
        let mut avoidance = Vec3::ZERO;
        for obstacle_pos in obstacles {
            let distance = obstacle_pos.distance(current_pos);
            if distance < self.detection_range && distance > 0.0 {
                let direction_away = (current_pos - obstacle_pos).normalize();
                let strength = (1.0 - distance / self.detection_range).max(0.0);
                avoidance += direction_away * strength;
            }
        }
        let vel_length = current_vel.length();
        let desired_velocity = if vel_length > 0.0 { (current_vel.normalize() + avoidance.normalize()).normalize() * max_speed } else { avoidance.normalize() * max_speed };
        SteeringForce::new(desired_velocity)
    }
}

pub fn separation(current_pos: Vec3, neighbors: &[(Vec3, f32)], separation_distance: f32, max_speed: f32) -> SteeringForce {
    let mut steer = Vec3::ZERO;
    let mut count = 0;
    for (neighbor_pos, _) in neighbors {
        let distance = current_pos.distance(*neighbor_pos);
        if distance > 0.0 && distance < separation_distance {
            steer += (current_pos - neighbor_pos).normalize() / distance;
            count += 1;
        }
    }
    if count > 0 { SteeringForce::new(steer.normalize() * max_speed) } else { SteeringForce::zero() }
}

pub fn alignment(neighbors: &[(Vec3, Vec3)], max_speed: f32) -> SteeringForce {
    if neighbors.is_empty() { return SteeringForce::zero(); }
    let mut avg_velocity = Vec3::ZERO;
    for (_, vel) in neighbors { avg_velocity += *vel; }
    avg_velocity /= neighbors.len() as f32;
    if avg_velocity.length() > 0.0 { SteeringForce::new(avg_velocity.normalize() * max_speed) } else { SteeringForce::zero() }
}

pub fn cohesion(current_pos: Vec3, neighbors: &[(Vec3, Vec3)], max_speed: f32) -> SteeringForce {
    if neighbors.is_empty() { return SteeringForce::zero(); }
    let mut center = Vec3::ZERO;
    for (pos, _) in neighbors { center += *pos; }
    center /= neighbors.len() as f32;
    seek(current_pos, center, max_speed)
}

pub struct SteeringMixer { weights: Vec<f32>, behaviors: Vec<String> }
impl SteeringMixer {
    pub fn new() -> Self { Self { weights: Vec::new(), behaviors: Vec::new() } }
    pub fn add_behavior(&mut self, name: String, weight: f32) { self.behaviors.push(name); self.weights.push(weight.max(0.0)); }
    pub fn blend(&self, forces: &[SteeringForce]) -> SteeringForce {
        if forces.is_empty() { return SteeringForce::zero(); }
        let mut blended = Vec3::ZERO;
        let mut total_weight = 0.0;
        for (i, force) in forces.iter().enumerate() {
            if i < self.weights.len() {
                let weight = self.weights[i];
                blended += force.force * weight;
                total_weight += weight;
            }
        }
        if total_weight > 0.0 { SteeringForce::new(blended / total_weight) } else { SteeringForce::zero() }
    }
}
impl Default for SteeringMixer { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_seek() { let f = seek(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), 5.0); assert!(f.magnitude > 0.0); }
    #[test]
    fn test_flee() { let f = flee(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), 5.0); assert!(f.force.x < 0.0); }
    #[test]
    fn test_obstacle() { let o = ObstacleAvoidance::new(20.0); let f = o.avoid(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), &[Vec3::new(5.0, 0.0, 0.0)], 5.0); assert!(f.magnitude >= 0.0); }
}
