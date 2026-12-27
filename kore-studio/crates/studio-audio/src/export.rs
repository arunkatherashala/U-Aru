//! Audio export with multi-format support and loudness normalization.

use crate::{AudioError, Result};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExportFormat { Wav, Mp3, Aac }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BitDepth { Bit16, Bit24, Bit32Float }

impl BitDepth {
    pub fn bytes_per_sample(&self) -> usize {
        match self {
            BitDepth::Bit16 => 2,
            BitDepth::Bit24 => 3,
            BitDepth::Bit32Float => 4,
        }
    }

    pub fn max_value(&self) -> f64 {
        match self {
            BitDepth::Bit16 => 32767.0,
            BitDepth::Bit24 => 8_388_607.0,
            BitDepth::Bit32Float => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChannelConfig { Mono, Stereo, Surround5_1, Surround7_1 }

impl ChannelConfig {
    pub fn channel_count(&self) -> usize {
        match self {
            ChannelConfig::Mono => 1,
            ChannelConfig::Stereo => 2,
            ChannelConfig::Surround5_1 => 6,
            ChannelConfig::Surround7_1 => 8,
        }
    }

    pub fn channel_labels(&self) -> Vec<&'static str> {
        match self {
            ChannelConfig::Mono => vec!["Mono"],
            ChannelConfig::Stereo => vec!["Left", "Right"],
            ChannelConfig::Surround5_1 => vec!["L", "R", "C", "LFE", "Ls", "Rs"],
            ChannelConfig::Surround7_1 => vec!["L", "R", "C", "LFE", "Ls", "Rs", "Lss", "Rss"],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoudnessTarget { pub target_lufs: f64 }

impl LoudnessTarget {
    pub const STREAMING: LoudnessTarget = LoudnessTarget { target_lufs: -14.0 };
    pub const BROADCAST_EBU: LoudnessTarget = LoudnessTarget { target_lufs: -23.0 };
    pub const BROADCAST_ATSC: LoudnessTarget = LoudnessTarget { target_lufs: -24.0 };

    pub fn new(lufs: f64) -> Self {
        LoudnessTarget { target_lufs: lufs.clamp(-80.0, 0.0) }
    }

    pub fn gain_db(&self, measured_lufs: f64) -> f64 {
        self.target_lufs - measured_lufs
    }
}

#[derive(Clone, Debug, Default)]
pub struct ExportMetadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub year: Option<u16>,
}

#[derive(Clone, Debug)]
pub struct ExportConfig {
    pub format: ExportFormat,
    pub sample_rate: u32,
    pub bit_depth: BitDepth,
    pub channels: ChannelConfig,
    pub loudness_target: Option<LoudnessTarget>,
    pub metadata: ExportMetadata,
}

impl ExportConfig {
    pub fn new(sample_rate: u32) -> Self {
        ExportConfig {
            format: ExportFormat::Wav,
            sample_rate,
            bit_depth: BitDepth::Bit16,
            channels: ChannelConfig::Stereo,
            loudness_target: Some(LoudnessTarget::STREAMING),
            metadata: ExportMetadata::default(),
        }
    }

    pub fn with_format(mut self, fmt: ExportFormat) -> Self { self.format = fmt; self }
    pub fn with_bit_depth(mut self, d: BitDepth) -> Self { self.bit_depth = d; self }
    pub fn with_channels(mut self, c: ChannelConfig) -> Self { self.channels = c; self }
}

#[derive(Clone, Debug)]
pub struct AudioExporter { config: ExportConfig }

impl AudioExporter {
    pub fn new(config: ExportConfig) -> Self { AudioExporter { config } }

    pub fn convert_bit_depth(&self, samples: &[[f32; 2]]) -> Result<Vec<[i32; 2]>> {
        let max = self.config.bit_depth.max_value();
        Ok(samples.iter().map(|&[l, r]| {
            let li = ((l as f64 * max).round() as i32).clamp(-(max as i32), (max as i32));
            let ri = ((r as f64 * max).round() as i32).clamp(-(max as i32), (max as i32));
            [li, ri]
        }).collect())
    }

    pub fn normalize_loudness(&self, samples: &[[f32; 2]]) -> Result<Vec<[f32; 2]>> {
        if let Some(target) = self.config.loudness_target {
            let mut power = 0.0;
            for &[l, r] in samples {
                power += (l as f64).powi(2) + (r as f64).powi(2);
            }
            let rms = libm::sqrt(power / (samples.len() as f64 * 2.0));
            let measured = if rms > 0.0 { 20.0 * libm::log10(rms) - 23.0 } else { -80.0 };
            let gain = libm::pow(10.0, target.gain_db(measured) / 20.0);
            Ok(samples.iter().map(|&[l, r]| {
                [((l as f64) * gain).clamp(-1.0, 1.0) as f32,
                 ((r as f64) * gain).clamp(-1.0, 1.0) as f32]
            }).collect())
        } else {
            Ok(samples.to_vec())
        }
    }

    pub fn to_mono(&self, samples: &[[f32; 2]]) -> Vec<f32> {
        samples.iter().map(|&[l, r]| (l + r) / 2.0).collect()
    }

    pub fn from_mono(&self, samples: &[f32]) -> Vec<[f32; 2]> {
        samples.iter().map(|&s| [s, s]).collect()
    }

    pub fn to_surround_5_1(&self, samples: &[[f32; 2]]) -> Result<Vec<[f32; 6]>> {
        Ok(samples.iter().map(|&[l, r]| {
            let c = (l + r) / 2.0 * 0.5;
            let lfe = l + r * 0.3;
            let ls = l * 0.5;
            let rs = r * 0.5;
            [l, r, c, lfe, ls, rs]
        }).collect())
    }

    pub fn estimate_file_size(&self, duration_secs: f64) -> usize {
        let total = (duration_secs * self.config.sample_rate as f64) as usize;
        total * self.config.bit_depth.bytes_per_sample() * self.config.channels.channel_count() + 44
    }

    pub fn validate(&self) -> Result<()> {
        if self.config.sample_rate < 8_000 || self.config.sample_rate > 192_000 {
            return Err(AudioError::Invalid("Sample rate invalid".to_string()));
        }
        Ok(())
    }

    pub fn format_string(&self) -> String {
        format!("{} {} {} {}",
            match self.config.format { ExportFormat::Wav => "WAV", ExportFormat::Mp3 => "MP3", ExportFormat::Aac => "AAC" },
            self.config.sample_rate,
            match self.config.bit_depth { BitDepth::Bit16 => "16-bit", BitDepth::Bit24 => "24-bit", BitDepth::Bit32Float => "32-bit" },
            match self.config.channels { ChannelConfig::Mono => "Mono", ChannelConfig::Stereo => "Stereo", _ => "Multi" }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bit_depth() { assert_eq!(BitDepth::Bit16.bytes_per_sample(), 2); }

    #[test]
    fn test_channel_config() { assert_eq!(ChannelConfig::Stereo.channel_count(), 2); }

    #[test]
    fn test_loudness_target() { let t = LoudnessTarget::STREAMING; assert_eq!(t.target_lufs, -14.0); }

    #[test]
    fn test_export_config() { let c = ExportConfig::new(48_000); assert_eq!(c.sample_rate, 48_000); }

    #[test]
    fn test_exporter() { let c = ExportConfig::new(48_000); let e = AudioExporter::new(c); assert!(e.validate().is_ok()); }

    #[test]
    fn test_convert_bit_depth() {
        let c = ExportConfig::new(48_000);
        let e = AudioExporter::new(c);
        let r = e.convert_bit_depth(&vec![[0.5, -0.5]; 10]).unwrap();
        assert_eq!(r.len(), 10);
    }

    #[test]
    fn test_to_mono() {
        let c = ExportConfig::new(48_000);
        let e = AudioExporter::new(c);
        let r = e.to_mono(&vec![[1.0, 0.0]; 5]);
        assert_eq!(r.len(), 5);
    }

    #[test]
    fn test_estimate_size() {
        let c = ExportConfig::new(48_000);
        let e = AudioExporter::new(c);
        let s = e.estimate_file_size(1.0);
        assert!(s > 0);
    }
}
