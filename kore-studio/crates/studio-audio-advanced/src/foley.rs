use std::collections::HashMap;

/// Time stretch mode
#[derive(Clone, Debug, Copy, PartialEq, Eq)]
pub enum TimeStretchMode {
    RubberBand,
    PhaseVocoder,
    TimeDomain,
}

/// Sound library entry
#[derive(Clone, Debug)]
pub struct SoundEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub duration: f64,
    pub sample_rate: u32,
    pub channels: u32,
    pub tags: Vec<String>,
    pub metadata: HashMap<String, String>,
}

impl SoundEntry {
    pub fn new(id: String, name: String, category: String) -> Self {
        Self {
            id,
            name,
            category,
            duration: 0.0,
            sample_rate: 48000,
            channels: 2,
            tags: Vec::new(),
            metadata: HashMap::new(),
        }
    }

    pub fn with_duration(mut self, duration: f64) -> Self {
        self.duration = duration;
        self
    }

    pub fn add_tag(&mut self, tag: String) {
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
        }
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.contains(&tag.to_string())
    }

    pub fn set_metadata(&mut self, key: String, value: String) {
        self.metadata.insert(key, value);
    }

    pub fn get_metadata(&self, key: &str) -> Option<&String> {
        self.metadata.get(key)
    }
}

/// Pitch shift effect
#[derive(Clone, Debug)]
pub struct PitchShift {
    pub semitones: f32,
    pub preserve_duration: bool,
}

impl PitchShift {
    pub fn new(semitones: f32) -> Self {
        Self {
            semitones: semitones.max(-12.0).min(12.0),
            preserve_duration: true,
        }
    }

    pub fn get_frequency_ratio(&self) -> f32 {
        2.0_f32.powf(self.semitones / 12.0)
    }

    pub fn get_cents(&self) -> f32 {
        self.semitones * 100.0
    }
}

impl Default for PitchShift {
    fn default() -> Self {
        Self::new(0.0)
    }
}

/// Sound library for foley and effects
pub struct SoundLibrary {
    pub name: String,
    pub sounds: HashMap<String, SoundEntry>,
    pub categories: Vec<String>,
}

impl SoundLibrary {
    pub fn new(name: String) -> Self {
        Self {
            name,
            sounds: HashMap::new(),
            categories: Vec::new(),
        }
    }

    pub fn add_sound(&mut self, sound: SoundEntry) -> bool {
        if !self.sounds.contains_key(&sound.id) {
            if !self.categories.contains(&sound.category) {
                self.categories.push(sound.category.clone());
            }
            self.sounds.insert(sound.id.clone(), sound);
            true
        } else {
            false
        }
    }

    pub fn get_sound(&self, id: &str) -> Option<&SoundEntry> {
        self.sounds.get(id)
    }

    pub fn get_sound_mut(&mut self, id: &str) -> Option<&mut SoundEntry> {
        self.sounds.get_mut(id)
    }

    pub fn remove_sound(&mut self, id: &str) -> bool {
        self.sounds.remove(id).is_some()
    }

    pub fn get_sounds_by_category(&self, category: &str) -> Vec<&SoundEntry> {
        self.sounds.iter()
            .filter(|(_, s)| s.category == category)
            .map(|(_, s)| s)
            .collect()
    }

    pub fn search_by_tag(&self, tag: &str) -> Vec<&SoundEntry> {
        self.sounds.iter()
            .filter(|(_, s)| s.has_tag(tag))
            .map(|(_, s)| s)
            .collect()
    }

    pub fn search_by_name(&self, query: &str) -> Vec<&SoundEntry> {
        let query_lower = query.to_lowercase();
        self.sounds.iter()
            .filter(|(_, s)| s.name.to_lowercase().contains(&query_lower))
            .map(|(_, s)| s)
            .collect()
    }

    pub fn get_sound_count(&self) -> usize {
        self.sounds.len()
    }

    pub fn get_category_count(&self) -> usize {
        self.categories.len()
    }

    pub fn total_duration(&self) -> f64 {
        self.sounds.values().map(|s| s.duration).sum()
    }

    pub fn get_categories(&self) -> &[String] {
        &self.categories
    }
}

impl Default for SoundLibrary {
    fn default() -> Self {
        Self::new("Default Library".to_string())
    }
}

/// Foley effects processor
pub struct Foley {
    pub name: String,
    pub library: SoundLibrary,
    pub current_sound: Option<String>,
    pub time_stretch_mode: TimeStretchMode,
    pub pitch_shift: PitchShift,
}

impl Foley {
    pub fn new(name: String) -> Self {
        Self {
            name,
            library: SoundLibrary::new("Foley Library".to_string()),
            current_sound: None,
            time_stretch_mode: TimeStretchMode::RubberBand,
            pitch_shift: PitchShift::default(),
        }
    }

    pub fn add_sound(&mut self, sound: SoundEntry) -> bool {
        self.library.add_sound(sound)
    }

    pub fn select_sound(&mut self, id: &str) -> bool {
        if self.library.get_sound(id).is_some() {
            self.current_sound = Some(id.to_string());
            true
        } else {
            false
        }
    }

    pub fn get_selected_sound(&self) -> Option<&SoundEntry> {
        self.current_sound.as_ref()
            .and_then(|id| self.library.get_sound(id))
    }

    pub fn set_time_stretch_mode(&mut self, mode: TimeStretchMode) {
        self.time_stretch_mode = mode;
    }

    pub fn set_pitch_shift(&mut self, semitones: f32) {
        self.pitch_shift = PitchShift::new(semitones);
    }

    pub fn apply_pitch_shift(&self, sample: f32) -> f32 {
        let ratio = self.pitch_shift.get_frequency_ratio();
        sample * ratio
    }

    pub fn apply_time_stretch(&self, sample: f32, _stretch_factor: f32) -> f32 {
        match self.time_stretch_mode {
            TimeStretchMode::RubberBand => sample,
            TimeStretchMode::PhaseVocoder => sample,
            TimeStretchMode::TimeDomain => sample,
        }
    }

    pub fn process_foley(&self, sample: f32, stretch_factor: f32) -> f32 {
        let shifted = self.apply_pitch_shift(sample);
        self.apply_time_stretch(shifted, stretch_factor)
    }

    pub fn get_library_stats(&self) -> (usize, usize, f64) {
        let count = self.library.get_sound_count();
        let categories = self.library.get_category_count();
        let duration = self.library.total_duration();
        (count, categories, duration)
    }
}

impl Default for Foley {
    fn default() -> Self {
        Self::new("Foley".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sound_entry_creation() {
        let sound = SoundEntry::new(
            "sound1".to_string(),
            "Door Close".to_string(),
            "Doors".to_string(),
        );
        assert_eq!(sound.name, "Door Close");
        assert_eq!(sound.category, "Doors");
    }

    #[test]
    fn test_sound_entry_with_duration() {
        let sound = SoundEntry::new(
            "sound1".to_string(),
            "Door Close".to_string(),
            "Doors".to_string(),
        ).with_duration(1.5);
        assert_eq!(sound.duration, 1.5);
    }

    #[test]
    fn test_sound_entry_add_tag() {
        let mut sound = SoundEntry::new(
            "sound1".to_string(),
            "Door Close".to_string(),
            "Doors".to_string(),
        );
        sound.add_tag("wood".to_string());
        assert!(sound.has_tag("wood"));
    }

    #[test]
    fn test_sound_entry_metadata() {
        let mut sound = SoundEntry::new(
            "sound1".to_string(),
            "Door Close".to_string(),
            "Doors".to_string(),
        );
        sound.set_metadata("source".to_string(), "library".to_string());
        assert!(sound.get_metadata("source").is_some());
    }

    #[test]
    fn test_pitch_shift_creation() {
        let shift = PitchShift::new(5.0);
        assert_eq!(shift.semitones, 5.0);
        assert!(shift.preserve_duration);
    }

    #[test]
    fn test_pitch_shift_get_frequency_ratio() {
        let shift = PitchShift::new(12.0);
        let ratio = shift.get_frequency_ratio();
        assert!((ratio - 2.0).abs() < 0.01);
    }

    #[test]
    fn test_pitch_shift_get_cents() {
        let shift = PitchShift::new(1.0);
        let cents = shift.get_cents();
        assert_eq!(cents, 100.0);
    }

    #[test]
    fn test_sound_library_creation() {
        let lib = SoundLibrary::new("Test Library".to_string());
        assert_eq!(lib.name, "Test Library");
        assert_eq!(lib.get_sound_count(), 0);
    }

    #[test]
    fn test_sound_library_add_sound() {
        let mut lib = SoundLibrary::new("Library".to_string());
        let sound = SoundEntry::new(
            "sound1".to_string(),
            "Door".to_string(),
            "Doors".to_string(),
        );
        assert!(lib.add_sound(sound));
        assert_eq!(lib.get_sound_count(), 1);
    }

    #[test]
    fn test_sound_library_get_sound() {
        let mut lib = SoundLibrary::new("Library".to_string());
        let sound = SoundEntry::new(
            "sound1".to_string(),
            "Door".to_string(),
            "Doors".to_string(),
        );
        lib.add_sound(sound);
        assert!(lib.get_sound("sound1").is_some());
    }

    #[test]
    fn test_sound_library_remove_sound() {
        let mut lib = SoundLibrary::new("Library".to_string());
        let sound = SoundEntry::new(
            "sound1".to_string(),
            "Door".to_string(),
            "Doors".to_string(),
        );
        lib.add_sound(sound);
        assert!(lib.remove_sound("sound1"));
        assert_eq!(lib.get_sound_count(), 0);
    }

    #[test]
    fn test_sound_library_get_by_category() {
        let mut lib = SoundLibrary::new("Library".to_string());
        let sound1 = SoundEntry::new(
            "sound1".to_string(),
            "Door".to_string(),
            "Doors".to_string(),
        );
        let sound2 = SoundEntry::new(
            "sound2".to_string(),
            "Window".to_string(),
            "Windows".to_string(),
        );
        lib.add_sound(sound1);
        lib.add_sound(sound2);

        let doors = lib.get_sounds_by_category("Doors");
        assert_eq!(doors.len(), 1);
    }

    #[test]
    fn test_sound_library_search_by_tag() {
        let mut lib = SoundLibrary::new("Library".to_string());
        let mut sound = SoundEntry::new(
            "sound1".to_string(),
            "Door".to_string(),
            "Doors".to_string(),
        );
        sound.add_tag("wood".to_string());
        lib.add_sound(sound);

        let results = lib.search_by_tag("wood");
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn test_sound_library_search_by_name() {
        let mut lib = SoundLibrary::new("Library".to_string());
        let sound = SoundEntry::new(
            "sound1".to_string(),
            "Door".to_string(),
            "Doors".to_string(),
        );
        lib.add_sound(sound);

        let results = lib.search_by_name("door");
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn test_sound_library_total_duration() {
        let mut lib = SoundLibrary::new("Library".to_string());
        let sound1 = SoundEntry::new(
            "sound1".to_string(),
            "Door1".to_string(),
            "Doors".to_string(),
        ).with_duration(1.0);
        let sound2 = SoundEntry::new(
            "sound2".to_string(),
            "Door2".to_string(),
            "Doors".to_string(),
        ).with_duration(2.0);

        lib.add_sound(sound1);
        lib.add_sound(sound2);

        assert_eq!(lib.total_duration(), 3.0);
    }

    #[test]
    fn test_foley_creation() {
        let foley = Foley::new("Foley".to_string());
        assert_eq!(foley.name, "Foley");
        assert_eq!(foley.time_stretch_mode, TimeStretchMode::RubberBand);
    }

    #[test]
    fn test_foley_add_sound() {
        let mut foley = Foley::new("Foley".to_string());
        let sound = SoundEntry::new(
            "sound1".to_string(),
            "Door".to_string(),
            "Doors".to_string(),
        );
        assert!(foley.add_sound(sound));
    }

    #[test]
    fn test_foley_select_sound() {
        let mut foley = Foley::new("Foley".to_string());
        let sound = SoundEntry::new(
            "sound1".to_string(),
            "Door".to_string(),
            "Doors".to_string(),
        );
        foley.add_sound(sound);
        assert!(foley.select_sound("sound1"));
        assert!(foley.get_selected_sound().is_some());
    }

    #[test]
    fn test_foley_set_pitch_shift() {
        let mut foley = Foley::new("Foley".to_string());
        foley.set_pitch_shift(5.0);
        assert_eq!(foley.pitch_shift.semitones, 5.0);
    }

    #[test]
    fn test_foley_process() {
        let foley = Foley::new("Foley".to_string());
        let output = foley.process_foley(0.5, 1.0);
        assert!(output.is_finite());
    }
}
