use glam::Vec3;
use std::collections::HashMap;

/// Type of body constraint
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ConstraintType {
    Distance,
    Angle,
    Rotation,
    Scale,
    Custom,
}

/// Single body constraint
#[derive(Clone, Debug)]
pub struct BodyConstraint {
    pub constraint_type: ConstraintType,
    pub targets: Vec<usize>,
    pub min_value: f32,
    pub max_value: f32,
    pub active: bool,
}

impl BodyConstraint {
    pub fn new(constraint_type: ConstraintType) -> Self {
        Self {
            constraint_type,
            targets: Vec::new(),
            min_value: 0.0,
            max_value: 1.0,
            active: true,
        }
    }

    pub fn with_range(mut self, min: f32, max: f32) -> Self {
        self.min_value = min;
        self.max_value = max;
        self
    }

    pub fn add_target(&mut self, target: usize) {
        self.targets.push(target);
    }

    pub fn clamp_value(&self, value: f32) -> f32 {
        value.max(self.min_value).min(self.max_value)
    }

    pub fn is_valid(&self) -> bool {
        !self.targets.is_empty() && self.min_value <= self.max_value
    }
}

/// Proportional measurement
#[derive(Clone, Debug)]
pub struct Measurement {
    pub name: String,
    pub value: f32,
    pub tolerance: f32,
}

impl Measurement {
    pub fn new(name: String, value: f32) -> Self {
        Self {
            name,
            value,
            tolerance: 0.1,
        }
    }

    pub fn with_tolerance(mut self, tol: f32) -> Self {
        self.tolerance = tol.max(0.0);
        self
    }

    pub fn is_within_tolerance(&self, actual: f32) -> bool {
        (actual - self.value).abs() <= self.tolerance
    }

    pub fn error_ratio(&self, actual: f32) -> f32 {
        if self.value == 0.0 {
            return 0.0;
        }
        ((actual - self.value) / self.value).abs()
    }
}

/// Anatomical proportion model
#[derive(Clone, Debug)]
pub struct ProportionModel {
    pub name: String,
    pub base_height: f32,
    pub measurements: HashMap<String, Measurement>,
    pub proportions: HashMap<String, f32>,
}

impl ProportionModel {
    pub fn new(name: String, base_height: f32) -> Self {
        Self {
            name,
            base_height,
            measurements: HashMap::new(),
            proportions: HashMap::new(),
        }
    }

    pub fn add_measurement(&mut self, measurement: Measurement) {
        self.measurements.insert(measurement.name.clone(), measurement);
    }

    pub fn add_proportion(&mut self, key: String, ratio: f32) {
        self.proportions.insert(key, ratio.max(0.0));
    }

    pub fn get_measurement(&self, name: &str) -> Option<&Measurement> {
        self.measurements.get(name)
    }

    pub fn get_proportion(&self, key: &str) -> Option<f32> {
        self.proportions.get(key).copied()
    }

    pub fn scale_height(&mut self, new_height: f32) {
        let scale = new_height / self.base_height;
        for measurement in self.measurements.values_mut() {
            measurement.value *= scale;
        }
        self.base_height = new_height;
    }

    pub fn validate_proportions(&self, measurements: &HashMap<String, f32>) -> bool {
        for (key, expected_meas) in &self.measurements {
            if let Some(actual) = measurements.get(key) {
                if !expected_meas.is_within_tolerance(*actual) {
                    return false;
                }
            }
        }
        true
    }

    pub fn get_proportion_errors(&self, measurements: &HashMap<String, f32>) -> Vec<(String, f32)> {
        let mut errors = Vec::new();
        for (key, expected_meas) in &self.measurements {
            if let Some(actual) = measurements.get(key) {
                let error = expected_meas.error_ratio(*actual);
                if error > 0.0 {
                    errors.push((key.clone(), error));
                }
            }
        }
        errors
    }
}

/// Constraint management system
#[derive(Clone, Debug)]
pub struct ConstraintSystem {
    pub constraints: HashMap<String, BodyConstraint>,
}

impl ConstraintSystem {
    pub fn new() -> Self {
        Self {
            constraints: HashMap::new(),
        }
    }

    pub fn add_constraint(&mut self, name: String, constraint: BodyConstraint) -> bool {
        if !constraint.is_valid() {
            return false;
        }
        self.constraints.insert(name, constraint);
        true
    }

    pub fn remove_constraint(&mut self, name: &str) -> Option<BodyConstraint> {
        self.constraints.remove(name)
    }

    pub fn get_constraint(&self, name: &str) -> Option<&BodyConstraint> {
        self.constraints.get(name)
    }

    pub fn get_constraint_mut(&mut self, name: &str) -> Option<&mut BodyConstraint> {
        self.constraints.get_mut(name)
    }

    pub fn constraint_count(&self) -> usize {
        self.constraints.len()
    }

    pub fn active_constraint_count(&self) -> usize {
        self.constraints.values().filter(|c| c.active).count()
    }

    pub fn enable_constraint(&mut self, name: &str) {
        if let Some(constraint) = self.get_constraint_mut(name) {
            constraint.active = true;
        }
    }

    pub fn disable_constraint(&mut self, name: &str) {
        if let Some(constraint) = self.get_constraint_mut(name) {
            constraint.active = false;
        }
    }

    pub fn get_active_constraints(&self) -> Vec<&BodyConstraint> {
        self.constraints
            .values()
            .filter(|c| c.active)
            .collect()
    }
}

impl Default for ConstraintSystem {
    fn default() -> Self {
        Self::new()
    }
}

/// Complete anatomy system
pub struct AnatomySystem {
    pub proportion_models: HashMap<String, ProportionModel>,
    pub constraint_system: ConstraintSystem,
    pub current_measurements: HashMap<String, f32>,
}

impl AnatomySystem {
    pub fn new() -> Self {
        Self {
            proportion_models: HashMap::new(),
            constraint_system: ConstraintSystem::new(),
            current_measurements: HashMap::new(),
        }
    }

    pub fn add_proportion_model(&mut self, model: ProportionModel) {
        self.proportion_models
            .insert(model.name.clone(), model);
    }

    pub fn get_proportion_model(&self, name: &str) -> Option<&ProportionModel> {
        self.proportion_models.get(name)
    }

    pub fn get_proportion_model_mut(&mut self, name: &str) -> Option<&mut ProportionModel> {
        self.proportion_models.get_mut(name)
    }

    pub fn set_measurement(&mut self, name: String, value: f32) {
        self.current_measurements.insert(name, value);
    }

    pub fn get_measurement(&self, name: &str) -> Option<f32> {
        self.current_measurements.get(name).copied()
    }

    pub fn model_count(&self) -> usize {
        self.proportion_models.len()
    }

    pub fn get_constraint_system(&self) -> &ConstraintSystem {
        &self.constraint_system
    }

    pub fn get_constraint_system_mut(&mut self) -> &mut ConstraintSystem {
        &mut self.constraint_system
    }
}

impl Default for AnatomySystem {
    fn default() -> Self {
        Self::new()
    }
}

/// Validate character proportions
pub fn validate_proportions(
    model: &ProportionModel,
    measurements: &HashMap<String, f32>,
) -> bool {
    model.validate_proportions(measurements)
}

/// Apply anatomical constraints
pub fn apply_constraints(
    constraint_system: &ConstraintSystem,
    values: &mut HashMap<String, f32>,
) {
    for constraint in constraint_system.get_active_constraints() {
        for (key, value) in values.iter_mut() {
            *value = constraint.clamp_value(*value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_body_constraint_new() {
        let bc = BodyConstraint::new(ConstraintType::Distance);
        assert_eq!(bc.constraint_type, ConstraintType::Distance);
        assert!(bc.active);
    }

    #[test]
    fn test_body_constraint_with_range() {
        let bc = BodyConstraint::new(ConstraintType::Distance).with_range(0.5, 1.5);
        assert_eq!(bc.min_value, 0.5);
        assert_eq!(bc.max_value, 1.5);
    }

    #[test]
    fn test_body_constraint_add_target() {
        let mut bc = BodyConstraint::new(ConstraintType::Distance);
        bc.add_target(0);
        bc.add_target(1);
        assert_eq!(bc.targets.len(), 2);
    }

    #[test]
    fn test_body_constraint_clamp_value() {
        let bc = BodyConstraint::new(ConstraintType::Distance).with_range(0.0, 1.0);
        assert_eq!(bc.clamp_value(0.5), 0.5);
        assert_eq!(bc.clamp_value(1.5), 1.0);
        assert_eq!(bc.clamp_value(-0.5), 0.0);
    }

    #[test]
    fn test_body_constraint_is_valid() {
        let mut bc = BodyConstraint::new(ConstraintType::Distance);
        assert!(!bc.is_valid());
        bc.add_target(0);
        assert!(bc.is_valid());
    }

    #[test]
    fn test_measurement_new() {
        let m = Measurement::new("arm_length".to_string(), 100.0);
        assert_eq!(m.name, "arm_length");
        assert_eq!(m.value, 100.0);
    }

    #[test]
    fn test_measurement_with_tolerance() {
        let m = Measurement::new("arm_length".to_string(), 100.0).with_tolerance(5.0);
        assert_eq!(m.tolerance, 5.0);
    }

    #[test]
    fn test_measurement_is_within_tolerance() {
        let m = Measurement::new("arm_length".to_string(), 100.0).with_tolerance(5.0);
        assert!(m.is_within_tolerance(102.0));
        assert!(!m.is_within_tolerance(110.0));
    }

    #[test]
    fn test_measurement_error_ratio() {
        let m = Measurement::new("arm_length".to_string(), 100.0);
        let error = m.error_ratio(110.0);
        assert!((error - 0.1).abs() < 0.001);
    }

    #[test]
    fn test_proportion_model_new() {
        let pm = ProportionModel::new("human".to_string(), 180.0);
        assert_eq!(pm.name, "human");
        assert_eq!(pm.base_height, 180.0);
    }

    #[test]
    fn test_proportion_model_add_measurement() {
        let mut pm = ProportionModel::new("human".to_string(), 180.0);
        let m = Measurement::new("arm_length".to_string(), 68.0);
        pm.add_measurement(m);
        assert!(pm.measurements.contains_key("arm_length"));
    }

    #[test]
    fn test_proportion_model_add_proportion() {
        let mut pm = ProportionModel::new("human".to_string(), 180.0);
        pm.add_proportion("arm_to_height".to_string(), 0.38);
        assert_eq!(pm.get_proportion("arm_to_height"), Some(0.38));
    }

    #[test]
    fn test_proportion_model_scale_height() {
        let mut pm = ProportionModel::new("human".to_string(), 180.0);
        let m = Measurement::new("arm_length".to_string(), 68.0);
        pm.add_measurement(m);
        pm.scale_height(200.0);
        assert_eq!(pm.base_height, 200.0);
        assert!((pm.get_measurement("arm_length").unwrap().value - 75.56).abs() < 0.1);
    }

    #[test]
    fn test_proportion_model_validate_proportions() {
        let mut pm = ProportionModel::new("human".to_string(), 180.0);
        let m = Measurement::new("arm_length".to_string(), 68.0).with_tolerance(2.0);
        pm.add_measurement(m);
        
        let mut measurements = HashMap::new();
        measurements.insert("arm_length".to_string(), 69.0);
        
        assert!(pm.validate_proportions(&measurements));
    }

    #[test]
    fn test_constraint_system_new() {
        let cs = ConstraintSystem::new();
        assert_eq!(cs.constraint_count(), 0);
    }

    #[test]
    fn test_constraint_system_add_constraint() {
        let mut cs = ConstraintSystem::new();
        let mut bc = BodyConstraint::new(ConstraintType::Distance);
        bc.add_target(0);
        assert!(cs.add_constraint("test".to_string(), bc));
        assert_eq!(cs.constraint_count(), 1);
    }

    #[test]
    fn test_constraint_system_add_invalid_constraint() {
        let mut cs = ConstraintSystem::new();
        let bc = BodyConstraint::new(ConstraintType::Distance);
        assert!(!cs.add_constraint("invalid".to_string(), bc));
    }

    #[test]
    fn test_constraint_system_enable_disable() {
        let mut cs = ConstraintSystem::new();
        let mut bc = BodyConstraint::new(ConstraintType::Distance);
        bc.add_target(0);
        cs.add_constraint("test".to_string(), bc);
        cs.disable_constraint("test");
        assert!(!cs.get_constraint("test").unwrap().active);
        cs.enable_constraint("test");
        assert!(cs.get_constraint("test").unwrap().active);
    }

    #[test]
    fn test_constraint_system_active_count() {
        let mut cs = ConstraintSystem::new();
        let mut bc1 = BodyConstraint::new(ConstraintType::Distance);
        bc1.add_target(0);
        let mut bc2 = BodyConstraint::new(ConstraintType::Angle);
        bc2.add_target(1);
        cs.add_constraint("c1".to_string(), bc1);
        cs.add_constraint("c2".to_string(), bc2);
        assert_eq!(cs.active_constraint_count(), 2);
        cs.disable_constraint("c1");
        assert_eq!(cs.active_constraint_count(), 1);
    }

    #[test]
    fn test_anatomy_system_new() {
        let as_ = AnatomySystem::new();
        assert_eq!(as_.model_count(), 0);
    }

    #[test]
    fn test_anatomy_system_add_model() {
        let mut as_ = AnatomySystem::new();
        let pm = ProportionModel::new("human".to_string(), 180.0);
        as_.add_proportion_model(pm);
        assert_eq!(as_.model_count(), 1);
    }

    #[test]
    fn test_anatomy_system_set_measurement() {
        let mut as_ = AnatomySystem::new();
        as_.set_measurement("height".to_string(), 180.0);
        assert_eq!(as_.get_measurement("height"), Some(180.0));
    }

    #[test]
    fn test_validate_proportions_function() {
        let mut pm = ProportionModel::new("human".to_string(), 180.0);
        let m = Measurement::new("arm_length".to_string(), 68.0).with_tolerance(2.0);
        pm.add_measurement(m);
        
        let mut measurements = HashMap::new();
        measurements.insert("arm_length".to_string(), 68.5);
        
        assert!(validate_proportions(&pm, &measurements));
    }
}
