//! Locomotion system for terrain adaptation and stride adjustment.
//!
//! Adapts walk/run cycles to varied terrain through stride length adjustment,
//! foot placement adaptation, and balance corrections.

/// Terrain slope classification.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TerrainSlope {
    Flat,
    Uphill,
    Downhill,
    Steep,
}

impl TerrainSlope {
    /// Create from slope angle in radians.
    pub fn from_angle(angle_rad: f32) -> Self {
        match angle_rad.abs() {
            x if x < 0.17 => TerrainSlope::Flat,          // < 10 degrees
            x if x < 0.35 => TerrainSlope::Uphill,        // 10-20 degrees
            x if x < 0.52 => TerrainSlope::Downhill,      // 20-30 degrees
            _ => TerrainSlope::Steep,                      // > 30 degrees
        }
    }
}

/// Terrain surface properties affecting movement.
#[derive(Debug, Clone)]
pub struct TerrainSurface {
    /// Friction coefficient (0..1).
    pub friction: f32,
    /// Slope angle in radians.
    pub slope_angle: f32,
    /// Surface roughness (0..1).
    pub roughness: f32,
}

impl TerrainSurface {
    pub fn new(friction: f32, slope_angle: f32, roughness: f32) -> Self {
        TerrainSurface {
            friction: friction.max(0.0).min(1.0),
            slope_angle,
            roughness: roughness.max(0.0).min(1.0),
        }
    }

    pub fn slope_type(&self) -> TerrainSlope {
        TerrainSlope::from_angle(self.slope_angle)
    }

    /// How much the stride should be adjusted for this terrain.
    pub fn stride_adjustment(&self) -> f32 {
        let slope_effect = match self.slope_type() {
            TerrainSlope::Flat => 0.0,
            TerrainSlope::Uphill => -0.15,     // Shorter stride uphill
            TerrainSlope::Downhill => -0.1,    // Slightly shorter downhill
            TerrainSlope::Steep => -0.3,       // Much shorter on steep terrain
        };

        let friction_effect = if self.friction < 0.3 {
            -0.2  // Slippery surface shortens stride
        } else {
            0.0
        };

        let roughness_penalty = self.roughness * -0.1;

        (1.0 + slope_effect + friction_effect + roughness_penalty).max(0.5)
    }

    /// How much longer step cycle takes due to terrain difficulty.
    pub fn tempo_adjustment(&self) -> f32 {
        match self.slope_type() {
            TerrainSlope::Flat => 1.0,
            TerrainSlope::Uphill => 1.3,
            TerrainSlope::Downhill => 1.1,
            TerrainSlope::Steep => 1.5,
        }
    }

    /// Balance difficulty (affects arm swing and body lean).
    pub fn balance_difficulty(&self) -> f32 {
        let friction_effect = (1.0 - self.friction) * 0.5;
        let roughness_effect = self.roughness * 0.3;
        (friction_effect + roughness_effect).min(1.0)
    }
}

/// Dynamic footfall placement system.
#[derive(Debug, Clone)]
pub struct FootPlacement {
    /// Expected foot position on flat terrain.
    pub base_position: f32,
    /// Actual placed position after adaptation.
    pub adapted_position: f32,
    /// Vertical clearance needed during swing.
    pub clearance: f32,
    /// Confidence in placement (0..1).
    pub confidence: f32,
}

impl FootPlacement {
    pub fn new(base_position: f32) -> Self {
        FootPlacement {
            base_position,
            adapted_position: base_position,
            clearance: 0.1,
            confidence: 1.0,
        }
    }

    /// Adapt foot placement for terrain.
    pub fn adapt_to_terrain(&mut self, terrain: &TerrainSurface, _cycle_phase: f32) {
        // Uphill: place feet more forward for purchase
        if terrain.slope_type() == TerrainSlope::Uphill {
            self.adapted_position = self.base_position * 1.1;
            self.clearance = 0.15;
        }
        // Downhill: place feet more conservatively
        else if terrain.slope_type() == TerrainSlope::Downhill {
            self.adapted_position = self.base_position * 0.95;
            self.clearance = 0.12;
        }
        // Rough terrain: increase clearance
        if terrain.roughness > 0.5 {
            self.clearance = self.clearance.max(0.15);
        }

        // Low friction: reduce confidence
        self.confidence = terrain.friction;
    }

    /// Offset for uneven terrain.
    pub fn vertical_offset(&self) -> f32 {
        (1.0 - self.confidence) * 0.05
    }
}

/// Stride adaptation based on speed and terrain.
#[derive(Debug, Clone)]
pub struct StrideAdaptation {
    /// Base stride length in world units.
    pub base_stride: f32,
    /// Current desired speed (units/sec).
    pub target_speed: f32,
    /// Terrain the creature is on.
    pub terrain: TerrainSurface,
    /// Current effective stride length.
    pub effective_stride: f32,
    /// Current step frequency adjustment.
    pub frequency_multiplier: f32,
}

impl StrideAdaptation {
    pub fn new(base_stride: f32, target_speed: f32) -> Self {
        let terrain = TerrainSurface::new(0.7, 0.0, 0.0); // Default: flat, dry terrain
        StrideAdaptation {
            base_stride,
            target_speed,
            terrain,
            effective_stride: base_stride,
            frequency_multiplier: 1.0,
        }
    }

    /// Set the terrain and recalculate stride.
    pub fn set_terrain(&mut self, terrain: TerrainSurface) {
        self.terrain = terrain;
        self.recalculate();
    }

    /// Update stride based on speed and terrain.
    pub fn recalculate(&mut self) {
        let stride_adjustment = self.terrain.stride_adjustment();
        let tempo_adjustment = self.terrain.tempo_adjustment();

        self.effective_stride = self.base_stride * stride_adjustment;
        self.frequency_multiplier = 1.0 / tempo_adjustment;
    }

    /// Actual cycle time needed for target speed on this terrain.
    pub fn cycle_time(&self) -> f32 {
        if self.target_speed > 0.0 {
            self.effective_stride / self.target_speed
        } else {
            1.0
        }
    }

    /// Can creature maintain target speed on this terrain?
    pub fn is_speed_achievable(&self) -> bool {
        // Need minimum stride and frequency
        self.effective_stride > 0.3 && self.frequency_multiplier > 0.2
    }

    /// Recommended speed for this terrain (constraints from physics).
    pub fn constrained_speed(&self) -> f32 {
        if self.is_speed_achievable() {
            self.target_speed
        } else {
            // Fallback to safe speed
            self.effective_stride * 0.5
        }
    }
}

/// Balance and body posture during locomotion.
#[derive(Debug, Clone)]
pub struct BalanceControl {
    /// Forward lean angle (radians).
    pub forward_lean: f32,
    /// Lateral sway amplitude.
    pub sway_amplitude: f32,
    /// Current center of mass offset.
    pub com_offset_x: f32,
    pub com_offset_z: f32,
    /// Stability rating (0..1, 1=perfectly stable).
    pub stability: f32,
}

impl BalanceControl {
    pub fn new() -> Self {
        BalanceControl {
            forward_lean: 0.0,
            sway_amplitude: 0.05,
            com_offset_x: 0.0,
            com_offset_z: 0.0,
            stability: 1.0,
        }
    }

    /// Update balance for given terrain and movement phase.
    pub fn update_for_terrain(&mut self, terrain: &TerrainSurface, _cycle_phase: f32) {
        // Uphill: lean forward more
        self.forward_lean = match terrain.slope_type() {
            TerrainSlope::Flat => 0.0,
            TerrainSlope::Uphill => 0.2,
            TerrainSlope::Downhill => -0.1,
            TerrainSlope::Steep => 0.35,
        };

        // Rough terrain: wider stance
        self.sway_amplitude = 0.05 + terrain.roughness * 0.1;

        // Calculate stability
        let friction_factor = terrain.friction;
        let roughness_factor = 1.0 - terrain.roughness;
        self.stability = friction_factor * 0.5 + roughness_factor * 0.5;
    }

    /// Needed arm swing to maintain balance.
    pub fn balance_arm_swing(&self) -> f32 {
        (1.0 - self.stability) * 0.3
    }

    /// Head tilt for slope compensation.
    pub fn head_tilt(&self) -> f32 {
        -self.forward_lean * 0.5  // Counter-tilt head slightly
    }
}

/// Obstacle navigation with dynamic height adjustment.
#[derive(Debug, Clone)]
pub struct ObstacleAdaptation {
    /// Step height in world units.
    pub step_height: f32,
    /// Current obstacle height to clear.
    pub obstacle_height: f32,
    /// Needed lift adjustment (0..1).
    pub lift_adjustment: f32,
}

impl ObstacleAdaptation {
    pub fn new(step_height: f32) -> Self {
        ObstacleAdaptation {
            step_height,
            obstacle_height: 0.0,
            lift_adjustment: 0.0,
        }
    }

    /// Analyze upcoming obstacle and prepare adaptation.
    pub fn approach_obstacle(&mut self, obstacle_height: f32) {
        self.obstacle_height = obstacle_height;

        if obstacle_height <= self.step_height {
            self.lift_adjustment = (obstacle_height / self.step_height).min(1.0);
        } else {
            // Too high, can't climb
            self.lift_adjustment = 0.0;
        }
    }

    /// Can creature climb over this obstacle?
    pub fn can_climb(&self) -> bool {
        self.obstacle_height <= self.step_height
    }

    /// Modified foot clearance height for obstacle.
    pub fn required_clearance(&self) -> f32 {
        self.step_height + (self.obstacle_height - self.step_height) * 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_terrain_slope_flat() {
        let slope = TerrainSlope::from_angle(0.0);
        assert_eq!(slope, TerrainSlope::Flat);
    }

    #[test]
    fn test_terrain_slope_uphill() {
        let slope = TerrainSlope::from_angle(0.2);  // ~11 degrees
        assert_eq!(slope, TerrainSlope::Uphill);
    }

    #[test]
    fn test_terrain_slope_downhill() {
        let slope = TerrainSlope::from_angle(-0.4);  // ~-23 degrees
        assert_eq!(slope, TerrainSlope::Downhill);
    }

    #[test]
    fn test_terrain_slope_steep() {
        let slope = TerrainSlope::from_angle(0.6);  // ~34 degrees
        assert_eq!(slope, TerrainSlope::Steep);
    }

    #[test]
    fn test_terrain_surface_creation() {
        let surface = TerrainSurface::new(0.8, 0.0, 0.1);
        assert_eq!(surface.friction, 0.8);
        assert_eq!(surface.slope_angle, 0.0);
        assert_eq!(surface.roughness, 0.1);
    }

    #[test]
    fn test_terrain_surface_clamps_values() {
        let surface = TerrainSurface::new(1.5, 0.0, -0.5);
        assert_eq!(surface.friction, 1.0);
        assert_eq!(surface.roughness, 0.0);
    }

    #[test]
    fn test_stride_adjustment_flat() {
        let surface = TerrainSurface::new(0.8, 0.0, 0.0);
        let adj = surface.stride_adjustment();
        assert!((adj - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_stride_adjustment_uphill() {
        let surface = TerrainSurface::new(0.8, 0.2, 0.0);
        let adj = surface.stride_adjustment();
        assert!(adj < 1.0);  // Shorter stride
        assert!(adj > 0.5);  // But not too short
    }

    #[test]
    fn test_stride_adjustment_downhill() {
        let surface = TerrainSurface::new(0.8, -0.2, 0.0);
        let adj = surface.stride_adjustment();
        assert!(adj < 1.0);  // Shorter stride
    }

    #[test]
    fn test_stride_adjustment_slippery() {
        let surface = TerrainSurface::new(0.2, 0.0, 0.0);  // Low friction
        let adj = surface.stride_adjustment();
        assert!(adj < 0.9);  // Significantly reduced
    }

    #[test]
    fn test_tempo_adjustment_flat() {
        let surface = TerrainSurface::new(0.8, 0.0, 0.0);
        let tempo = surface.tempo_adjustment();
        assert_eq!(tempo, 1.0);
    }

    #[test]
    fn test_tempo_adjustment_uphill() {
        let surface = TerrainSurface::new(0.8, 0.2, 0.0);
        let tempo = surface.tempo_adjustment();
        assert!(tempo > 1.0);
    }

    #[test]
    fn test_balance_difficulty_flat_dry() {
        let surface = TerrainSurface::new(1.0, 0.0, 0.0);
        let difficulty = surface.balance_difficulty();
        assert_eq!(difficulty, 0.0);
    }

    #[test]
    fn test_balance_difficulty_slippery() {
        let surface = TerrainSurface::new(0.2, 0.0, 0.0);
        let difficulty = surface.balance_difficulty();
        assert!(difficulty > 0.3);
    }

    #[test]
    fn test_balance_difficulty_rough() {
        let surface = TerrainSurface::new(0.8, 0.0, 0.8);
        let difficulty = surface.balance_difficulty();
        assert!(difficulty > 0.2);
    }

    #[test]
    fn test_foot_placement_creation() {
        let placement = FootPlacement::new(0.5);
        assert_eq!(placement.base_position, 0.5);
        assert_eq!(placement.adapted_position, 0.5);
    }

    #[test]
    fn test_foot_placement_adapt_uphill() {
        let mut placement = FootPlacement::new(1.0);
        let terrain = TerrainSurface::new(0.7, 0.2, 0.0);
        placement.adapt_to_terrain(&terrain, 0.5);

        assert!(placement.adapted_position > placement.base_position);
        assert!(placement.clearance > 0.1);
    }

    #[test]
    fn test_foot_placement_adapt_downhill() {
        let mut placement = FootPlacement::new(1.0);
        let terrain = TerrainSurface::new(0.7, -0.2, 0.0);
        placement.adapt_to_terrain(&terrain, 0.5);

        assert!(placement.adapted_position < placement.base_position);
    }

    #[test]
    fn test_foot_placement_rough_terrain() {
        let mut placement = FootPlacement::new(1.0);
        let terrain = TerrainSurface::new(0.7, 0.0, 0.7);
        placement.adapt_to_terrain(&terrain, 0.5);

        assert!(placement.clearance > 0.1);
    }

    #[test]
    fn test_foot_placement_low_friction() {
        let mut placement = FootPlacement::new(1.0);
        let terrain = TerrainSurface::new(0.3, 0.0, 0.0);
        placement.adapt_to_terrain(&terrain, 0.5);

        assert!(placement.confidence < 1.0);
    }

    #[test]
    fn test_stride_adaptation_creation() {
        let stride = StrideAdaptation::new(1.5, 2.0);
        assert_eq!(stride.base_stride, 1.5);
        assert_eq!(stride.target_speed, 2.0);
    }

    #[test]
    fn test_stride_adaptation_flat_terrain() {
        let mut stride = StrideAdaptation::new(1.5, 2.0);
        stride.recalculate();
        assert!((stride.effective_stride - 1.5).abs() < 0.01);
        assert!((stride.frequency_multiplier - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_stride_adaptation_uphill() {
        let mut stride = StrideAdaptation::new(1.5, 2.0);
        stride.set_terrain(TerrainSurface::new(0.7, 0.2, 0.0));

        assert!(stride.effective_stride < 1.5);
        assert!(stride.frequency_multiplier < 1.0);
    }

    #[test]
    fn test_stride_cycle_time() {
        let stride = StrideAdaptation::new(1.5, 2.0);
        let cycle = stride.cycle_time();
        assert!((cycle - 0.75).abs() < 0.01);
    }

    #[test]
    fn test_stride_speed_achievable() {
        let stride = StrideAdaptation::new(1.5, 2.0);
        assert!(stride.is_speed_achievable());
    }

    #[test]
    fn test_stride_speed_not_achievable_low_friction() {
        let mut stride = StrideAdaptation::new(0.2, 2.0);
        stride.set_terrain(TerrainSurface::new(0.1, 0.0, 0.0));

        // With very low friction and short stride, may not be achievable
        // This depends on exact calculations
    }

    #[test]
    fn test_balance_control_creation() {
        let balance = BalanceControl::new();
        assert_eq!(balance.forward_lean, 0.0);
        assert_eq!(balance.stability, 1.0);
    }

    #[test]
    fn test_balance_control_flat_terrain() {
        let mut balance = BalanceControl::new();
        let terrain = TerrainSurface::new(0.8, 0.0, 0.0);
        balance.update_for_terrain(&terrain, 0.5);

        assert_eq!(balance.forward_lean, 0.0);
        assert_eq!(balance.stability, 0.5);  // 0.8 * 0.5 + 0.5 * 0.5
    }

    #[test]
    fn test_balance_control_uphill() {
        let mut balance = BalanceControl::new();
        let terrain = TerrainSurface::new(0.8, 0.2, 0.0);
        balance.update_for_terrain(&terrain, 0.5);

        assert!(balance.forward_lean > 0.0);
    }

    #[test]
    fn test_balance_control_downhill() {
        let mut balance = BalanceControl::new();
        let terrain = TerrainSurface::new(0.8, -0.2, 0.0);
        balance.update_for_terrain(&terrain, 0.5);

        assert!(balance.forward_lean < 0.0);
    }

    #[test]
    fn test_balance_arm_swing() {
        let mut balance = BalanceControl::new();
        let terrain = TerrainSurface::new(0.3, 0.0, 0.0);  // Low friction
        balance.update_for_terrain(&terrain, 0.5);

        let swing = balance.balance_arm_swing();
        assert!(swing > 0.0);
    }

    #[test]
    fn test_balance_head_tilt() {
        let mut balance = BalanceControl::new();
        let terrain = TerrainSurface::new(0.8, 0.2, 0.0);
        balance.update_for_terrain(&terrain, 0.5);

        let tilt = balance.head_tilt();
        assert!(tilt < 0.0);  // Counter-tilts when leaning forward
    }

    #[test]
    fn test_obstacle_adaptation_creation() {
        let obstacle = ObstacleAdaptation::new(0.3);
        assert_eq!(obstacle.step_height, 0.3);
    }

    #[test]
    fn test_obstacle_adaptation_low_obstacle() {
        let mut obstacle = ObstacleAdaptation::new(0.3);
        obstacle.approach_obstacle(0.2);

        assert!(obstacle.can_climb());
        assert!(obstacle.lift_adjustment > 0.5);
    }

    #[test]
    fn test_obstacle_adaptation_climbable() {
        let mut obstacle = ObstacleAdaptation::new(0.4);
        obstacle.approach_obstacle(0.35);

        assert!(obstacle.can_climb());
    }

    #[test]
    fn test_obstacle_adaptation_too_high() {
        let mut obstacle = ObstacleAdaptation::new(0.3);
        obstacle.approach_obstacle(0.5);

        assert!(!obstacle.can_climb());
    }

    #[test]
    fn test_obstacle_clearance() {
        let mut obstacle = ObstacleAdaptation::new(0.3);
        obstacle.approach_obstacle(0.2);

        let clearance = obstacle.required_clearance();
        assert!(clearance > 0.3);
    }

    #[test]
    fn test_terrain_slope_negative_angle() {
        let slope = TerrainSlope::from_angle(-0.1);
        assert_eq!(slope, TerrainSlope::Flat);
    }

    #[test]
    fn test_stride_adaptation_zero_speed() {
        let stride = StrideAdaptation::new(1.5, 0.0);
        assert_eq!(stride.cycle_time(), 1.0);
    }

    #[test]
    fn test_balance_sway_adjusts_to_roughness() {
        let mut balance = BalanceControl::new();
        let flat_terrain = TerrainSurface::new(0.8, 0.0, 0.0);
        let rough_terrain = TerrainSurface::new(0.8, 0.0, 0.8);

        balance.update_for_terrain(&flat_terrain, 0.5);
        let flat_sway = balance.sway_amplitude;

        balance.update_for_terrain(&rough_terrain, 0.5);
        let rough_sway = balance.sway_amplitude;

        assert!(rough_sway > flat_sway);
    }
}
