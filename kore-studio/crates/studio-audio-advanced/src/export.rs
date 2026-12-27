use std::collections::HashMap;

/// Audio export format
#[derive(Clone, Debug, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    WAV,
    AIFF,
    FLAC,
    MP3,
    AAC,
    OGG,
}

impl ExportFormat {
    pub fn extension(&self) -> &str {
        match self {
            ExportFormat::WAV => "wav",
            ExportFormat::AIFF => "aiff",
            ExportFormat::FLAC => "flac",
            ExportFormat::MP3 => "mp3",
            ExportFormat::AAC => "aac",
            ExportFormat::OGG => "ogg",
        }
    }

    pub fn mime_type(&self) -> &str {
        match self {
            ExportFormat::WAV => "audio/wav",
            ExportFormat::AIFF => "audio/aiff",
            ExportFormat::FLAC => "audio/flac",
            ExportFormat::MP3 => "audio/mpeg",
            ExportFormat::AAC => "audio/aac",
            ExportFormat::OGG => "audio/ogg",
        }
    }

    pub fn supports_lossless(&self) -> bool {
        matches!(self, ExportFormat::WAV | ExportFormat::AIFF | ExportFormat::FLAC)
    }
}

/// Export configuration
#[derive(Clone, Debug)]
pub struct ExportConfig {
    pub format: ExportFormat,
    pub sample_rate: u32,
    pub bit_depth: u32,
    pub channels: u32,
    pub filename: String,
    pub metadata: HashMap<String, String>,
    pub apply_dithering: bool,
    pub loudness_normalize: bool,
    pub target_lufs: f32,
}

impl ExportConfig {
    pub fn new(filename: String, format: ExportFormat) -> Self {
        Self {
            format,
            sample_rate: 48000,
            bit_depth: 24,
            channels: 2,
            filename,
            metadata: HashMap::new(),
            apply_dithering: false,
            loudness_normalize: false,
            target_lufs: -23.0,
        }
    }

    pub fn with_sample_rate(mut self, rate: u32) -> Self {
        self.sample_rate = rate.max(8000).min(192000);
        self
    }

    pub fn with_bit_depth(mut self, depth: u32) -> Self {
        self.bit_depth = match depth {
            8 | 16 | 24 | 32 => depth,
            _ => 24,
        };
        self
    }

    pub fn with_channels(mut self, channels: u32) -> Self {
        self.channels = channels.max(1).min(8);
        self
    }

    pub fn set_metadata(&mut self, key: String, value: String) {
        self.metadata.insert(key, value);
    }

    pub fn get_metadata(&self, key: &str) -> Option<&String> {
        self.metadata.get(key)
    }

    pub fn get_file_path(&self) -> String {
        format!("{}.{}", self.filename, self.format.extension())
    }

    pub fn get_estimated_file_size(&self) -> u64 {
        let samples_per_second = self.sample_rate as u64 * self.channels as u64;
        let bytes_per_sample = self.bit_depth as u64 / 8;
        samples_per_second * bytes_per_sample
    }

    pub fn is_valid(&self) -> bool {
        !self.filename.is_empty() && self.sample_rate >= 8000
    }
}

impl Default for ExportConfig {
    fn default() -> Self {
        Self::new("export".to_string(), ExportFormat::WAV)
    }
}

/// Audio exporter
pub struct AudioExporter {
    pub name: String,
    pub config: ExportConfig,
    pub is_exporting: bool,
    pub progress_percent: f32,
    pub exported_samples: u64,
}

impl AudioExporter {
    pub fn new(config: ExportConfig) -> Self {
        Self {
            name: config.filename.clone(),
            config,
            is_exporting: false,
            progress_percent: 0.0,
            exported_samples: 0,
        }
    }

    pub fn start_export(&mut self) -> bool {
        if !self.config.is_valid() {
            return false;
        }
        self.is_exporting = true;
        self.progress_percent = 0.0;
        self.exported_samples = 0;
        true
    }

    pub fn update_progress(&mut self, samples: u64, total_samples: u64) {
        self.exported_samples = samples;
        if total_samples > 0 {
            self.progress_percent = (samples as f32 / total_samples as f32) * 100.0;
        }
    }

    pub fn finish_export(&mut self) -> bool {
        if self.config.is_valid() {
            self.is_exporting = false;
            self.progress_percent = 100.0;
            true
        } else {
            false
        }
    }

    pub fn abort_export(&mut self) {
        self.is_exporting = false;
        self.progress_percent = 0.0;
        self.exported_samples = 0;
    }

    pub fn can_export(&self) -> bool {
        !self.is_exporting && self.config.is_valid()
    }

    pub fn get_estimated_duration(&self, num_samples: u64) -> f64 {
        num_samples as f64 / self.config.sample_rate as f64
    }

    pub fn supports_metadata(&self) -> bool {
        matches!(self.config.format, ExportFormat::WAV | ExportFormat::FLAC | ExportFormat::OGG)
    }

    pub fn needs_normalization(&self) -> bool {
        self.config.loudness_normalize
    }

    pub fn should_dither(&self) -> bool {
        self.config.apply_dithering && self.config.bit_depth < 32
    }

    pub fn export_samples(&mut self, samples: &[f32]) -> bool {
        if !self.is_exporting {
            return false;
        }

        let mut processed = samples.to_vec();

        if self.config.loudness_normalize {
            let peak = processed.iter().map(|s| s.abs()).fold(0.0, f32::max);
            if peak > 0.0 {
                let scale = 1.0 / peak;
                for sample in &mut processed {
                    *sample *= scale;
                }
            }
        }

        if self.should_dither() {
            let dither_amount = 1.0 / (2_i32.pow(self.config.bit_depth - 1) as f32);
            for sample in &mut processed {
                *sample += (rand_simple() * dither_amount - dither_amount / 2.0);
            }
        }

        self.exported_samples += samples.len() as u64;
        true
    }
}

impl Default for AudioExporter {
    fn default() -> Self {
        Self::new(ExportConfig::default())
    }
}

/// Simple pseudo-random number generator for dithering
fn rand_simple() -> f32 {
    ((12345 * 67890) % 2147483647) as f32 / 2147483647.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_export_format_wav() {
        let format = ExportFormat::WAV;
        assert_eq!(format.extension(), "wav");
        assert_eq!(format.mime_type(), "audio/wav");
        assert!(format.supports_lossless());
    }

    #[test]
    fn test_export_format_flac() {
        let format = ExportFormat::FLAC;
        assert_eq!(format.extension(), "flac");
        assert!(format.supports_lossless());
    }

    #[test]
    fn test_export_format_mp3() {
        let format = ExportFormat::MP3;
        assert_eq!(format.extension(), "mp3");
        assert!(!format.supports_lossless());
    }

    #[test]
    fn test_export_config_creation() {
        let config = ExportConfig::new("test".to_string(), ExportFormat::WAV);
        assert_eq!(config.filename, "test");
        assert_eq!(config.format, ExportFormat::WAV);
        assert_eq!(config.sample_rate, 48000);
        assert_eq!(config.bit_depth, 24);
    }

    #[test]
    fn test_export_config_with_sample_rate() {
        let config = ExportConfig::new("test".to_string(), ExportFormat::WAV)
            .with_sample_rate(44100);
        assert_eq!(config.sample_rate, 44100);
    }

    #[test]
    fn test_export_config_with_bit_depth() {
        let config = ExportConfig::new("test".to_string(), ExportFormat::WAV)
            .with_bit_depth(16);
        assert_eq!(config.bit_depth, 16);
    }

    #[test]
    fn test_export_config_with_channels() {
        let config = ExportConfig::new("test".to_string(), ExportFormat::WAV)
            .with_channels(5);
        assert_eq!(config.channels, 5);
    }

    #[test]
    fn test_export_config_metadata() {
        let mut config = ExportConfig::new("test".to_string(), ExportFormat::WAV);
        config.set_metadata("Artist".to_string(), "Test Artist".to_string());
        assert!(config.get_metadata("Artist").is_some());
    }

    #[test]
    fn test_export_config_get_file_path() {
        let config = ExportConfig::new("myaudio".to_string(), ExportFormat::WAV);
        assert_eq!(config.get_file_path(), "myaudio.wav");
    }

    #[test]
    fn test_export_config_is_valid() {
        let config = ExportConfig::new("test".to_string(), ExportFormat::WAV);
        assert!(config.is_valid());
    }

    #[test]
    fn test_audio_exporter_creation() {
        let config = ExportConfig::new("test".to_string(), ExportFormat::WAV);
        let exporter = AudioExporter::new(config);
        assert_eq!(exporter.name, "test");
        assert!(!exporter.is_exporting);
    }

    #[test]
    fn test_audio_exporter_start_export() {
        let config = ExportConfig::new("test".to_string(), ExportFormat::WAV);
        let mut exporter = AudioExporter::new(config);
        assert!(exporter.start_export());
        assert!(exporter.is_exporting);
    }

    #[test]
    fn test_audio_exporter_finish_export() {
        let config = ExportConfig::new("test".to_string(), ExportFormat::WAV);
        let mut exporter = AudioExporter::new(config);
        exporter.start_export();
        assert!(exporter.finish_export());
        assert!(!exporter.is_exporting);
        assert_eq!(exporter.progress_percent, 100.0);
    }

    #[test]
    fn test_audio_exporter_abort_export() {
        let config = ExportConfig::new("test".to_string(), ExportFormat::WAV);
        let mut exporter = AudioExporter::new(config);
        exporter.start_export();
        exporter.update_progress(500, 1000);
        exporter.abort_export();
        assert!(!exporter.is_exporting);
        assert_eq!(exporter.exported_samples, 0);
    }

    #[test]
    fn test_audio_exporter_update_progress() {
        let config = ExportConfig::new("test".to_string(), ExportFormat::WAV);
        let mut exporter = AudioExporter::new(config);
        exporter.start_export();
        exporter.update_progress(500, 1000);
        assert_eq!(exporter.progress_percent, 50.0);
        assert_eq!(exporter.exported_samples, 500);
    }

    #[test]
    fn test_audio_exporter_supports_metadata() {
        let config = ExportConfig::new("test".to_string(), ExportFormat::WAV);
        let exporter = AudioExporter::new(config);
        assert!(exporter.supports_metadata());
    }

    #[test]
    fn test_audio_exporter_should_dither() {
        let mut config = ExportConfig::new("test".to_string(), ExportFormat::WAV);
        config.apply_dithering = true;
        config.bit_depth = 16;
        let exporter = AudioExporter::new(config);
        assert!(exporter.should_dither());
    }
}
