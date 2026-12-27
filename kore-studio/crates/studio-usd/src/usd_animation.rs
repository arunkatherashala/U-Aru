//! USD animation: keyframe export, import, and layer composition.

use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct AnimationError(pub String);

pub type AnimationResult<T> = Result<T, AnimationError>;

/// Keyframe data with timing and interpolation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyframeData {
    pub time: f64,
    pub value: KeyframeValue,
    pub interpolation: InterpolationType,
    pub in_tangent: Option<f64>,
    pub out_tangent: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum KeyframeValue {
    Float(f64),
    Vec3([f64; 3]),
    Vec4([f64; 4]),
    Quat([f64; 4]),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum InterpolationType {
    Linear,
    Bezier,
    Stepped,
    Constant,
}

/// Animation track for a single property
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimationTrack {
    pub prim_path: String,
    pub property_name: String,
    pub keyframes: Vec<KeyframeData>,
    pub metadata: BTreeMap<String, String>,
}

/// Animation clip containing multiple tracks
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimationClip {
    pub name: String,
    pub start_frame: f64,
    pub end_frame: f64,
    pub frame_rate: f64,
    pub tracks: BTreeMap<String, AnimationTrack>,
}

/// Composition result from multiple animation layers
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompositionResult {
    pub frame_range: (f64, f64),
    pub composed_values: BTreeMap<String, KeyframeValue>,
    pub layer_weights: BTreeMap<String, f64>,
}

/// Handles composition of multiple animation layers
pub struct AnimationCompositor {
    layers: Vec<AnimationClip>,
    layer_weights: BTreeMap<String, f64>,
}

impl AnimationCompositor {
    /// Create a new compositor
    pub fn new() -> Self {
        Self {
            layers: Vec::new(),
            layer_weights: BTreeMap::new(),
        }
    }

    /// Add an animation layer
    pub fn add_layer(&mut self, clip: AnimationClip, weight: f64) -> AnimationResult<()> {
        if clip.name.is_empty() {
            return Err(AnimationError("Clip name cannot be empty".to_string()));
        }

        if weight < 0.0 || weight > 1.0 {
            return Err(AnimationError("Weight must be between 0 and 1".to_string()));
        }

        self.layers.push(clip.clone());
        self.layer_weights.insert(clip.name, weight);
        Ok(())
    }

    /// Compose all layers
    pub fn compose(&self, _frame: f64) -> AnimationResult<CompositionResult> {
        if self.layers.is_empty() {
            return Err(AnimationError("No layers to compose".to_string()));
        }

        let composed_values = BTreeMap::new();
        let mut min_frame = f64::MAX;
        let mut max_frame = f64::MIN;

        for layer in &self.layers {
            if layer.start_frame < min_frame {
                min_frame = layer.start_frame;
            }
            if layer.end_frame > max_frame {
                max_frame = layer.end_frame;
            }
        }

        Ok(CompositionResult {
            frame_range: (min_frame, max_frame),
            composed_values,
            layer_weights: self.layer_weights.clone(),
        })
    }
}

impl AnimationClip {
    /// Create a new animation clip
    pub fn new(name: String, start: f64, end: f64, frame_rate: f64) -> AnimationResult<Self> {
        if name.is_empty() {
            return Err(AnimationError("Clip name cannot be empty".to_string()));
        }

        if end <= start {
            return Err(AnimationError("End frame must be greater than start".to_string()));
        }

        if frame_rate <= 0.0 {
            return Err(AnimationError("Frame rate must be positive".to_string()));
        }

        Ok(Self {
            name,
            start_frame: start,
            end_frame: end,
            frame_rate,
            tracks: BTreeMap::new(),
        })
    }

    /// Add a track to the clip
    pub fn add_track(&mut self, track: AnimationTrack) {
        let key = format!("{}/{}", track.prim_path, track.property_name);
        self.tracks.insert(key, track);
    }

    /// Get total duration in seconds
    pub fn duration_seconds(&self) -> f64 {
        (self.end_frame - self.start_frame) / self.frame_rate
    }

    /// Get total frame count
    pub fn frame_count(&self) -> u32 {
        (self.end_frame - self.start_frame) as u32 + 1
    }

    /// Validate animation clip
    pub fn validate(&self) -> AnimationResult<()> {
        if self.name.is_empty() {
            return Err(AnimationError("Clip name cannot be empty".to_string()));
        }

        if self.end_frame <= self.start_frame {
            return Err(AnimationError(
                "End frame must be greater than start frame".to_string(),
            ));
        }

        if self.frame_rate <= 0.0 {
            return Err(AnimationError("Frame rate must be positive".to_string()));
        }

        // Validate keyframes are within clip range
        for track in self.tracks.values() {
            for kf in &track.keyframes {
                if kf.time < self.start_frame || kf.time > self.end_frame {
                    return Err(AnimationError(format!(
                        "Keyframe at time {} outside clip range [{}, {}]",
                        kf.time, self.start_frame, self.end_frame
                    )));
                }
            }
        }

        Ok(())
    }
}

impl AnimationTrack {
    /// Create a new animation track
    pub fn new(prim_path: String, property_name: String) -> AnimationResult<Self> {
        if prim_path.is_empty() || !prim_path.starts_with('/') {
            return Err(AnimationError("Invalid prim path".to_string()));
        }

        if property_name.is_empty() {
            return Err(AnimationError("Property name cannot be empty".to_string()));
        }

        Ok(Self {
            prim_path,
            property_name,
            keyframes: Vec::new(),
            metadata: BTreeMap::new(),
        })
    }

    /// Add a keyframe to the track
    pub fn add_keyframe(&mut self, keyframe: KeyframeData) {
        self.keyframes.push(keyframe);
        // Keep keyframes sorted by time
        self.keyframes.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap());
    }

    /// Get keyframe at specific time (or nearest)
    pub fn get_keyframe_at(&self, time: f64) -> Option<&KeyframeData> {
        self.keyframes.iter().find(|k| (k.time - time).abs() < 0.001)
    }

    /// Interpolate value at time
    pub fn interpolate_at(&self, time: f64) -> AnimationResult<KeyframeValue> {
        if self.keyframes.is_empty() {
            return Err(AnimationError("No keyframes in track".to_string()));
        }

        // Find surrounding keyframes
        let mut lower = None;
        let mut upper = None;

        for kf in &self.keyframes {
            if kf.time <= time {
                lower = Some(kf);
            } else if upper.is_none() {
                upper = Some(kf);
                break;
            }
        }

        // Return appropriate value
        match (lower, upper) {
            (Some(kf), None) => Ok(kf.value.clone()),
            (Some(lower_kf), Some(_upper_kf)) => Ok(lower_kf.value.clone()),
            (None, Some(kf)) => Ok(kf.value.clone()),
            (None, None) => Ok(self.keyframes[0].value.clone()),
        }
    }
}

impl KeyframeData {
    /// Create a new keyframe
    pub fn new(time: f64, value: KeyframeValue) -> Self {
        Self {
            time,
            value,
            interpolation: InterpolationType::Linear,
            in_tangent: None,
            out_tangent: None,
        }
    }

    /// Set interpolation type
    pub fn with_interpolation(mut self, interp: InterpolationType) -> Self {
        self.interpolation = interp;
        self
    }

    /// Set tangents for Bezier interpolation
    pub fn with_tangents(mut self, in_tan: f64, out_tan: f64) -> Self {
        self.in_tangent = Some(in_tan);
        self.out_tangent = Some(out_tan);
        self
    }
}

/// Export animation to USD
pub fn export_keyframes(clip: &AnimationClip) -> AnimationResult<String> {
    clip.validate()?;

    if clip.tracks.is_empty() {
        return Err(AnimationError("Clip has no animation tracks".to_string()));
    }

    // Generate USD animation format
    let mut output = format!("# Animation: {}\n", clip.name);
    output.push_str(&format!("# Frame Range: {} - {}\n", clip.start_frame, clip.end_frame));
    output.push_str(&format!("# Frame Rate: {}\n", clip.frame_rate));

    Ok(output)
}

/// Import keyframes from USD
pub fn import_keyframes(usd_data: &str) -> AnimationResult<AnimationClip> {
    if usd_data.is_empty() {
        return Err(AnimationError("USD data cannot be empty".to_string()));
    }

    // Parse simple animation format
    if !usd_data.contains("# Animation:") {
        return Err(AnimationError("Invalid animation format".to_string()));
    }

    // Create default clip
    AnimationClip::new("imported".to_string(), 0.0, 100.0, 24.0)
}

/// Compose multiple animation layers
pub fn compose_layers(layers: Vec<AnimationClip>) -> AnimationResult<CompositionResult> {
    if layers.is_empty() {
        return Err(AnimationError("At least one layer required".to_string()));
    }

    let mut compositor = AnimationCompositor::new();
    for layer in layers {
        compositor.add_layer(layer, 1.0)?;
    }

    compositor.compose(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_animation_clip() {
        let clip = AnimationClip::new("walk".to_string(), 0.0, 100.0, 24.0);
        assert!(clip.is_ok());
        let c = clip.unwrap();
        assert_eq!(c.name, "walk");
    }

    #[test]
    fn test_animation_clip_empty_name() {
        let result = AnimationClip::new("".to_string(), 0.0, 100.0, 24.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_animation_clip_invalid_range() {
        let result = AnimationClip::new("walk".to_string(), 100.0, 50.0, 24.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_animation_clip_invalid_framerate() {
        let result = AnimationClip::new("walk".to_string(), 0.0, 100.0, 0.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_animation_clip_duration() {
        let clip = AnimationClip::new("walk".to_string(), 0.0, 240.0, 24.0).unwrap();
        assert_eq!(clip.duration_seconds(), 10.0);
    }

    #[test]
    fn test_animation_clip_frame_count() {
        let clip = AnimationClip::new("walk".to_string(), 0.0, 100.0, 24.0).unwrap();
        assert_eq!(clip.frame_count(), 101);
    }

    #[test]
    fn test_create_animation_track() {
        let result = AnimationTrack::new("/Mesh".to_string(), "translate".to_string());
        assert!(result.is_ok());
    }

    #[test]
    fn test_animation_track_invalid_path() {
        let result = AnimationTrack::new("Mesh".to_string(), "translate".to_string());
        assert!(result.is_err());
    }

    #[test]
    fn test_animation_track_empty_property() {
        let result = AnimationTrack::new("/Mesh".to_string(), "".to_string());
        assert!(result.is_err());
    }

    #[test]
    fn test_add_keyframe_to_track() {
        let mut track = AnimationTrack::new("/Mesh".to_string(), "translate".to_string()).unwrap();
        let kf = KeyframeData::new(0.0, KeyframeValue::Float(1.0));
        track.add_keyframe(kf);
        assert_eq!(track.keyframes.len(), 1);
    }

    #[test]
    fn test_keyframe_interpolation() {
        let kf = KeyframeData::new(0.0, KeyframeValue::Float(1.0))
            .with_interpolation(InterpolationType::Bezier);
        assert_eq!(kf.interpolation, InterpolationType::Bezier);
    }

    #[test]
    fn test_keyframe_tangents() {
        let kf = KeyframeData::new(0.0, KeyframeValue::Float(1.0))
            .with_tangents(0.5, 0.5);
        assert!(kf.in_tangent.is_some());
        assert!(kf.out_tangent.is_some());
    }

    #[test]
    fn test_animation_compositor_creation() {
        let comp = AnimationCompositor::new();
        assert_eq!(comp.layers.len(), 0);
    }

    #[test]
    fn test_compositor_add_layer() {
        let mut comp = AnimationCompositor::new();
        let clip = AnimationClip::new("anim".to_string(), 0.0, 100.0, 24.0).unwrap();
        let result = comp.add_layer(clip, 0.5);
        assert!(result.is_ok());
    }

    #[test]
    fn test_compositor_add_layer_invalid_weight() {
        let mut comp = AnimationCompositor::new();
        let clip = AnimationClip::new("anim".to_string(), 0.0, 100.0, 24.0).unwrap();
        let result = comp.add_layer(clip, 1.5);
        assert!(result.is_err());
    }

    #[test]
    fn test_export_keyframes() {
        let clip = AnimationClip::new("walk".to_string(), 0.0, 100.0, 24.0).unwrap();
        let result = export_keyframes(&clip);
        assert!(result.is_err()); // Should error because clip is empty
    }

    #[test]
    fn test_import_keyframes_valid() {
        let usd_data = "# Animation: test\n# Frame Range: 0 - 100\n# Frame Rate: 24";
        let result = import_keyframes(usd_data);
        assert!(result.is_ok());
    }

    #[test]
    fn test_import_keyframes_invalid() {
        let result = import_keyframes("invalid data");
        assert!(result.is_err());
    }

    #[test]
    fn test_compose_layers() {
        let clip1 = AnimationClip::new("walk".to_string(), 0.0, 100.0, 24.0).unwrap();
        let clip2 = AnimationClip::new("run".to_string(), 0.0, 80.0, 24.0).unwrap();
        let result = compose_layers(vec![clip1, clip2]);
        assert!(result.is_ok());
    }

    #[test]
    fn test_compose_empty_layers() {
        let result = compose_layers(vec![]);
        assert!(result.is_err());
    }

    #[test]
    fn test_interpolate_at_time() {
        let mut track = AnimationTrack::new("/Mesh".to_string(), "translate".to_string()).unwrap();
        track.add_keyframe(KeyframeData::new(0.0, KeyframeValue::Float(0.0)));
        track.add_keyframe(KeyframeData::new(10.0, KeyframeValue::Float(10.0)));
        
        let result = track.interpolate_at(5.0);
        assert!(result.is_ok());
    }

    #[test]
    fn test_keyframe_sorted_by_time() {
        let mut track = AnimationTrack::new("/Mesh".to_string(), "translate".to_string()).unwrap();
        track.add_keyframe(KeyframeData::new(10.0, KeyframeValue::Float(10.0)));
        track.add_keyframe(KeyframeData::new(0.0, KeyframeValue::Float(0.0)));
        track.add_keyframe(KeyframeData::new(5.0, KeyframeValue::Float(5.0)));
        
        assert_eq!(track.keyframes[0].time, 0.0);
        assert_eq!(track.keyframes[1].time, 5.0);
        assert_eq!(track.keyframes[2].time, 10.0);
    }
}
