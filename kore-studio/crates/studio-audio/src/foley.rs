//! Foley and sound design library with time-stretch and pitch-shift.

use crate::{AudioError, Result};
use std::collections::HashMap;

/// Foley sound category
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum FoleyCategory {
    /// Footsteps (walking, running, etc.)
    Footsteps,
    /// Props (doors, objects, mechanics)
    Props,
    /// Ambience (wind, rain, crowd)
    Ambience,
    /// Clothing (fabric, zippers)
    Clothing,
    /// Custom category
    Custom,
}

impl std::fmt::Display for FoleyCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FoleyCategory::Footsteps => f.write_str("Footsteps"),
            FoleyCategory::Props => f.write_str("Props"),
            FoleyCategory::Ambience => f.write_str("Ambience"),
            FoleyCategory::Clothing => f.write_str("Clothing"),
            FoleyCategory::Custom => f.write_str("Custom"),
        }
    }
}

/// Foley sound library entry
#[derive(Clone, Debug)]
pub struct FoleySound {
    pub id: u32,
    pub name: String,
    pub category: FoleyCategory,
    pub duration_ms: f32,
    pub sample_rate: u32,
    pub samples: Vec<f32>,
    pub tags: Vec<String>,
}

impl FoleySound {
    pub fn new(id: u32, name: String, category: FoleyCategory, sample_rate: u32, samples: Vec<f32>) -> Self {
        let duration_ms = (samples.len() as f32 / sample_rate as f32) * 1000.0;
        FoleySound { id, name, category, duration_ms, sample_rate, samples, tags: Vec::new() }
    }

    /// Add tag to sound
    pub fn add_tag(&mut self, tag: String) {
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
        }
    }

    /// Get sound info
    pub fn info(&self) -> String {
        format!(
            "{}: {} ms @ {} Hz ({} samples, {})",
            self.name,
            self.duration_ms as u32,
            self.sample_rate,
            self.samples.len(),
            self.category
        )
    }
}

/// Time-stretch processor (without pitch change)
#[derive(Clone, Debug)]
pub struct TimeStretch {
    stretch_factor: f32,
}

impl TimeStretch {
    pub fn new(factor: f32) -> Result<Self> {
        if factor < 0.5 || factor > 2.0 {
            return Err(AudioError::Invalid("Time-stretch factor must be 0.5-2.0".to_string()));
        }
        Ok(TimeStretch { stretch_factor: factor })
    }

    /// Process samples with simple linear interpolation
    pub fn process(&self, samples: &[f32]) -> Vec<f32> {
        if (self.stretch_factor - 1.0).abs() < 0.001 {
            return samples.to_vec();
        }

        let new_len = (samples.len() as f32 / self.stretch_factor).ceil() as usize;
        let mut result = Vec::with_capacity(new_len);

        for i in 0..new_len {
            let src_pos = i as f32 * self.stretch_factor;
            let idx = src_pos.floor() as usize;

            if idx >= samples.len() {
                result.push(0.0);
            } else if idx + 1 >= samples.len() {
                result.push(samples[idx]);
            } else {
                let t = src_pos.fract();
                let val = samples[idx] * (1.0 - t) + samples[idx + 1] * t;
                result.push(val);
            }
        }

        result
    }

    /// Set stretch factor
    pub fn set_factor(&mut self, factor: f32) -> Result<()> {
        if factor < 0.5 || factor > 2.0 {
            return Err(AudioError::Invalid("Time-stretch factor must be 0.5-2.0".to_string()));
        }
        self.stretch_factor = factor;
        Ok(())
    }

    /// Get current stretch factor
    pub fn factor(&self) -> f32 {
        self.stretch_factor
    }
}

/// Pitch-shift processor (without time change)
#[derive(Clone, Debug)]
pub struct PitchShift {
    semitones: i32,
}

impl PitchShift {
    pub fn new(semitones: i32) -> Result<Self> {
        if semitones < -24 || semitones > 24 {
            return Err(AudioError::Invalid("Pitch shift must be -24 to +24 semitones".to_string()));
        }
        Ok(PitchShift { semitones })
    }

    /// Convert semitones to frequency ratio
    fn semitones_to_ratio(&self) -> f32 {
        libm::powf(2.0, self.semitones as f32 / 12.0)
    }

    /// Process samples with pitch shift
    pub fn process(&self, samples: &[f32]) -> Vec<f32> {
        if self.semitones == 0 {
            return samples.to_vec();
        }

        let ratio = self.semitones_to_ratio();
        let new_len = (samples.len() as f32 * ratio).ceil() as usize;
        let mut result = Vec::with_capacity(new_len);

        for i in 0..new_len {
            let src_pos = i as f32 / ratio;
            let idx = src_pos.floor() as usize;

            if idx >= samples.len() {
                result.push(0.0);
            } else if idx + 1 >= samples.len() {
                result.push(samples[idx]);
            } else {
                let t = src_pos.fract();
                let val = samples[idx] * (1.0 - t) + samples[idx + 1] * t;
                result.push(val);
            }
        }

        result
    }

    /// Set pitch shift
    pub fn set_semitones(&mut self, semitones: i32) -> Result<()> {
        if semitones < -24 || semitones > 24 {
            return Err(AudioError::Invalid("Pitch shift must be -24 to +24 semitones".to_string()));
        }
        self.semitones = semitones;
        Ok(())
    }

    /// Get current pitch shift in semitones
    pub fn semitones(&self) -> i32 {
        self.semitones
    }
}

/// Foley library manager
#[derive(Clone, Debug)]
pub struct FoleyLibrary {
    sounds: HashMap<u32, FoleySound>,
    next_id: u32,
    category_index: HashMap<FoleyCategory, Vec<u32>>,
}

impl FoleyLibrary {
    pub fn new() -> Self {
        FoleyLibrary {
            sounds: HashMap::new(),
            next_id: 1,
            category_index: HashMap::new(),
        }
    }

    /// Add sound to library
    pub fn add_sound(&mut self, name: String, category: FoleyCategory, sample_rate: u32, samples: Vec<f32>) -> u32 {
        let id = self.next_id;
        self.next_id += 1;

        self.sounds.insert(id, FoleySound::new(id, name, category, sample_rate, samples));

        self.category_index.entry(category).or_insert_with(Vec::new).push(id);

        id
    }

    /// Get sound by ID
    pub fn get_sound(&self, id: u32) -> Option<&FoleySound> {
        self.sounds.get(&id)
    }

    /// Get mutable sound by ID
    pub fn get_sound_mut(&mut self, id: u32) -> Option<&mut FoleySound> {
        self.sounds.get_mut(&id)
    }

    /// Remove sound from library
    pub fn remove_sound(&mut self, id: u32) -> Option<FoleySound> {
        if let Some(sound) = self.sounds.remove(&id) {
            if let Some(ids) = self.category_index.get_mut(&sound.category) {
                ids.retain(|&sid| sid != id);
            }
            Some(sound)
        } else {
            None
        }
    }

    /// Find sounds by category
    pub fn find_by_category(&self, category: FoleyCategory) -> Vec<&FoleySound> {
        self.category_index
            .get(&category)
            .map(|ids| ids.iter().filter_map(|&id| self.sounds.get(&id)).collect())
            .unwrap_or_default()
    }

    /// Find sounds by tag
    pub fn find_by_tag(&self, tag: &str) -> Vec<&FoleySound> {
        self.sounds
            .values()
            .filter(|sound| sound.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)))
            .collect()
    }

    /// Search by name
    pub fn search(&self, query: &str) -> Vec<&FoleySound> {
        self.sounds
            .values()
            .filter(|sound| sound.name.to_lowercase().contains(&query.to_lowercase()))
            .collect()
    }

    /// Get total sounds in library
    pub fn count(&self) -> usize {
        self.sounds.len()
    }

    /// Get sounds in category
    pub fn count_in_category(&self, category: FoleyCategory) -> usize {
        self.category_index.get(&category).map(|v| v.len()).unwrap_or(0)
    }

    /// List all sounds
    pub fn list_all(&self) -> Vec<&FoleySound> {
        self.sounds.values().collect()
    }
}

impl Default for FoleyLibrary {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_foley_sound(id: u32, name: &str, category: FoleyCategory, len: usize) -> FoleySound {
        FoleySound::new(id, name.to_string(), category, 48_000, vec![0.5; len])
    }

    #[test]
    fn test_foley_category_display() {
        assert_eq!(format!("{}", FoleyCategory::Footsteps), "Footsteps");
        assert_eq!(format!("{}", FoleyCategory::Props), "Props");
    }

    #[test]
    fn test_foley_sound_creation() {
        let sound = make_foley_sound(1, "Footstep", FoleyCategory::Footsteps, 48_000);

        assert_eq!(sound.id, 1);
        assert_eq!(sound.name, "Footstep");
        assert_eq!(sound.category, FoleyCategory::Footsteps);
        assert_eq!(sound.sample_rate, 48_000);
        assert_eq!(sound.duration_ms, 1000.0);
    }

    #[test]
    fn test_foley_sound_add_tag() {
        let mut sound = make_foley_sound(1, "Footstep", FoleyCategory::Footsteps, 48_000);

        sound.add_tag("wet".to_string());
        sound.add_tag("concrete".to_string());

        assert_eq!(sound.tags.len(), 2);
        assert!(sound.tags.contains(&"wet".to_string()));
    }

    #[test]
    fn test_foley_sound_no_duplicate_tags() {
        let mut sound = make_foley_sound(1, "Footstep", FoleyCategory::Footsteps, 48_000);

        sound.add_tag("wet".to_string());
        sound.add_tag("wet".to_string());

        assert_eq!(sound.tags.len(), 1);
    }

    #[test]
    fn test_foley_sound_info() {
        let sound = make_foley_sound(1, "Footstep", FoleyCategory::Footsteps, 48_000);
        let info = sound.info();

        assert!(info.contains("Footstep"));
        assert!(info.contains("1000"));
        assert!(info.contains("48000"));
    }

    #[test]
    fn test_time_stretch_creation() {
        let ts = TimeStretch::new(1.5).unwrap();
        assert_eq!(ts.factor(), 1.5);
    }

    #[test]
    fn test_time_stretch_invalid_factor() {
        assert!(TimeStretch::new(0.1).is_err());
        assert!(TimeStretch::new(3.0).is_err());
    }

    #[test]
    fn test_time_stretch_no_change() {
        let ts = TimeStretch::new(1.0).unwrap();
        let samples = vec![0.5; 100];

        let result = ts.process(&samples);
        assert_eq!(result.len(), 100);
    }

    #[test]
    fn test_time_stretch_slow_down() {
        let ts = TimeStretch::new(1.5).unwrap();
        let samples = vec![0.5; 100];

        let result = ts.process(&samples);
        assert!(result.len() < 100);
    }

    #[test]
    fn test_time_stretch_speed_up() {
        let ts = TimeStretch::new(0.5).unwrap();
        let samples = vec![0.5; 100];

        let result = ts.process(&samples);
        assert!(result.len() > 100);
    }

    #[test]
    fn test_time_stretch_set_factor() {
        let mut ts = TimeStretch::new(1.0).unwrap();

        ts.set_factor(1.5).unwrap();
        assert_eq!(ts.factor(), 1.5);

        assert!(ts.set_factor(5.0).is_err());
    }

    #[test]
    fn test_pitch_shift_creation() {
        let ps = PitchShift::new(12).unwrap();
        assert_eq!(ps.semitones(), 12);
    }

    #[test]
    fn test_pitch_shift_invalid() {
        assert!(PitchShift::new(-50).is_err());
        assert!(PitchShift::new(50).is_err());
    }

    #[test]
    fn test_pitch_shift_no_change() {
        let ps = PitchShift::new(0).unwrap();
        let samples = vec![0.5; 100];

        let result = ps.process(&samples);
        assert_eq!(result.len(), 100);
    }

    #[test]
    fn test_pitch_shift_up() {
        let ps = PitchShift::new(12).unwrap();
        let samples = vec![0.5; 100];

        let result = ps.process(&samples);
        assert!(result.len() > 100);
    }

    #[test]
    fn test_pitch_shift_down() {
        let ps = PitchShift::new(-12).unwrap();
        let samples = vec![0.5; 100];

        let result = ps.process(&samples);
        assert!(result.len() < 100);
    }

    #[test]
    fn test_pitch_shift_set_semitones() {
        let mut ps = PitchShift::new(0).unwrap();

        ps.set_semitones(7).unwrap();
        assert_eq!(ps.semitones(), 7);

        assert!(ps.set_semitones(30).is_err());
    }

    #[test]
    fn test_foley_library_creation() {
        let lib = FoleyLibrary::new();
        assert_eq!(lib.count(), 0);
    }

    #[test]
    fn test_foley_library_add_sound() {
        let mut lib = FoleyLibrary::new();

        let id = lib.add_sound("Footstep".to_string(), FoleyCategory::Footsteps, 48_000, vec![0.5; 100]);

        assert_eq!(lib.count(), 1);
        assert!(lib.get_sound(id).is_some());
    }

    #[test]
    fn test_foley_library_remove_sound() {
        let mut lib = FoleyLibrary::new();

        let id = lib.add_sound("Footstep".to_string(), FoleyCategory::Footsteps, 48_000, vec![0.5; 100]);
        assert_eq!(lib.count(), 1);

        let removed = lib.remove_sound(id).unwrap();
        assert_eq!(removed.id, id);
        assert_eq!(lib.count(), 0);
    }

    #[test]
    fn test_foley_library_get_sound() {
        let mut lib = FoleyLibrary::new();

        let id = lib.add_sound("Footstep".to_string(), FoleyCategory::Footsteps, 48_000, vec![0.5; 100]);

        let sound = lib.get_sound(id).unwrap();
        assert_eq!(sound.name, "Footstep");
    }

    #[test]
    fn test_foley_library_find_by_category() {
        let mut lib = FoleyLibrary::new();

        lib.add_sound("Footstep1".to_string(), FoleyCategory::Footsteps, 48_000, vec![0.5; 100]);
        lib.add_sound("Footstep2".to_string(), FoleyCategory::Footsteps, 48_000, vec![0.5; 100]);
        lib.add_sound("Door".to_string(), FoleyCategory::Props, 48_000, vec![0.5; 100]);

        let footsteps = lib.find_by_category(FoleyCategory::Footsteps);
        assert_eq!(footsteps.len(), 2);
    }

    #[test]
    fn test_foley_library_find_by_tag() {
        let mut lib = FoleyLibrary::new();

        let id1 = lib.add_sound("Footstep1".to_string(), FoleyCategory::Footsteps, 48_000, vec![0.5; 100]);
        let _id2 = lib.add_sound("Footstep2".to_string(), FoleyCategory::Footsteps, 48_000, vec![0.5; 100]);

        if let Some(sound) = lib.get_sound_mut(id1) {
            sound.add_tag("wet".to_string());
        }

        let results = lib.find_by_tag("wet");
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn test_foley_library_search() {
        let mut lib = FoleyLibrary::new();

        lib.add_sound("Footstep".to_string(), FoleyCategory::Footsteps, 48_000, vec![0.5; 100]);
        lib.add_sound("Door".to_string(), FoleyCategory::Props, 48_000, vec![0.5; 100]);

        let results = lib.search("foot");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "Footstep");
    }

    #[test]
    fn test_foley_library_case_insensitive_search() {
        let mut lib = FoleyLibrary::new();

        lib.add_sound("Footstep".to_string(), FoleyCategory::Footsteps, 48_000, vec![0.5; 100]);

        let results = lib.search("FOOT");
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn test_foley_library_count_in_category() {
        let mut lib = FoleyLibrary::new();

        lib.add_sound("Footstep1".to_string(), FoleyCategory::Footsteps, 48_000, vec![0.5; 100]);
        lib.add_sound("Footstep2".to_string(), FoleyCategory::Footsteps, 48_000, vec![0.5; 100]);
        lib.add_sound("Door".to_string(), FoleyCategory::Props, 48_000, vec![0.5; 100]);

        assert_eq!(lib.count_in_category(FoleyCategory::Footsteps), 2);
        assert_eq!(lib.count_in_category(FoleyCategory::Props), 1);
    }

    #[test]
    fn test_foley_library_list_all() {
        let mut lib = FoleyLibrary::new();

        lib.add_sound("Sound1".to_string(), FoleyCategory::Footsteps, 48_000, vec![0.5; 100]);
        lib.add_sound("Sound2".to_string(), FoleyCategory::Props, 48_000, vec![0.5; 100]);

        let all = lib.list_all();
        assert_eq!(all.len(), 2);
    }
}
