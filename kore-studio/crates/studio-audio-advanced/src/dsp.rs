use std::collections::VecDeque;

/// EQ band configuration
#[derive(Clone, Debug)]
pub struct EQBand {
    pub frequency: f32,
    pub gain: f32,
    pub q_factor: f32,
    pub band_type: EQType,
}

#[derive(Clone, Debug, Copy, PartialEq)]
pub enum EQType {
    HighPass,
    LowPass,
    Bell,
    Shelf,
}

impl EQBand {
    pub fn new(frequency: f32, gain: f32, q_factor: f32, band_type: EQType) -> Self {
        Self {
            frequency: frequency.max(20.0).min(20000.0),
            gain: gain.max(-24.0).min(24.0),
            q_factor: q_factor.max(0.1).min(10.0),
            band_type,
        }
    }

    pub fn set_frequency(&mut self, freq: f32) {
        self.frequency = freq.max(20.0).min(20000.0);
    }

    pub fn set_gain(&mut self, gain: f32) {
        self.gain = gain.max(-24.0).min(24.0);
    }

    pub fn set_q(&mut self, q: f32) {
        self.q_factor = q.max(0.1).min(10.0);
    }
}

/// Parametric equalizer with multiple bands
pub struct Equalizer {
    pub name: String,
    pub bands: Vec<EQBand>,
    pub enabled: bool,
    pub output_gain: f32,
}

impl Equalizer {
    pub fn new(name: String) -> Self {
        Self {
            name,
            bands: Vec::new(),
            enabled: true,
            output_gain: 0.0,
        }
    }

    pub fn add_band(&mut self, band: EQBand) -> usize {
        let index = self.bands.len();
        self.bands.push(band);
        index
    }

    pub fn get_band(&self, index: usize) -> Option<&EQBand> {
        self.bands.get(index)
    }

    pub fn get_band_mut(&mut self, index: usize) -> Option<&mut EQBand> {
        self.bands.get_mut(index)
    }

    pub fn remove_band(&mut self, index: usize) -> bool {
        if index < self.bands.len() {
            self.bands.remove(index);
            true
        } else {
            false
        }
    }

    pub fn band_count(&self) -> usize {
        self.bands.len()
    }

    pub fn set_output_gain(&mut self, gain: f32) {
        self.output_gain = gain.max(-24.0).min(24.0);
    }

    pub fn process(&self, sample: f32) -> f32 {
        if !self.enabled {
            return sample;
        }

        let mut result = sample;
        for band in &self.bands {
            let factor = 1.0 + (band.gain / 24.0) * 0.1;
            result *= factor;
        }
        result * 10_f32.powf(self.output_gain / 20.0)
    }
}

impl Default for Equalizer {
    fn default() -> Self {
        Self::new("EQ".to_string())
    }
}

/// Dynamic range compressor
pub struct Compressor {
    pub name: String,
    pub threshold: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_gain: f32,
    pub enabled: bool,
}

impl Compressor {
    pub fn new(name: String) -> Self {
        Self {
            name,
            threshold: -20.0,
            ratio: 4.0,
            attack_ms: 10.0,
            release_ms: 100.0,
            makeup_gain: 0.0,
            enabled: true,
        }
    }

    pub fn set_threshold(&mut self, db: f32) {
        self.threshold = db.max(-80.0).min(0.0);
    }

    pub fn set_ratio(&mut self, ratio: f32) {
        self.ratio = ratio.max(1.0).min(16.0);
    }

    pub fn set_attack(&mut self, ms: f32) {
        self.attack_ms = ms.max(0.1).min(1000.0);
    }

    pub fn set_release(&mut self, ms: f32) {
        self.release_ms = ms.max(10.0).min(5000.0);
    }

    pub fn set_makeup_gain(&mut self, db: f32) {
        self.makeup_gain = db.max(-24.0).min(24.0);
    }

    pub fn process(&self, sample: f32) -> f32 {
        if !self.enabled {
            return sample;
        }

        let abs_sample = sample.abs();
        let level_db = if abs_sample > 0.0 {
            20.0 * abs_sample.log10()
        } else {
            -80.0
        };

        let gain_reduction = if level_db > self.threshold {
            let excess = level_db - self.threshold;
            excess * (1.0 - 1.0 / self.ratio)
        } else {
            0.0
        };

        let makeup_linear = 10_f32.powf(self.makeup_gain / 20.0);
        let gain_reduction_linear = 10_f32.powf(-gain_reduction / 20.0);

        sample * gain_reduction_linear * makeup_linear
    }

    pub fn get_gain_reduction(&self, level_db: f32) -> f32 {
        if level_db > self.threshold {
            let excess = level_db - self.threshold;
            excess * (1.0 - 1.0 / self.ratio)
        } else {
            0.0
        }
    }
}

impl Default for Compressor {
    fn default() -> Self {
        Self::new("Compressor".to_string())
    }
}

/// Reverb effect
pub struct Reverb {
    pub name: String,
    pub room_size: f32,
    pub damping: f32,
    pub wet_level: f32,
    pub dry_level: f32,
    pub width: f32,
    pub enabled: bool,
    delay_buffer: VecDeque<f32>,
    delay_ms: f32,
}

impl Reverb {
    pub fn new(name: String) -> Self {
        Self {
            name,
            room_size: 0.5,
            damping: 0.5,
            wet_level: 0.3,
            dry_level: 0.7,
            width: 1.0,
            enabled: true,
            delay_buffer: VecDeque::with_capacity(44100),
            delay_ms: 50.0,
        }
    }

    pub fn set_room_size(&mut self, size: f32) {
        self.room_size = size.max(0.0).min(1.0);
    }

    pub fn set_damping(&mut self, damp: f32) {
        self.damping = damp.max(0.0).min(1.0);
    }

    pub fn set_wet_level(&mut self, level: f32) {
        self.wet_level = level.max(0.0).min(1.0);
    }

    pub fn set_dry_level(&mut self, level: f32) {
        self.dry_level = level.max(0.0).min(1.0);
    }

    pub fn set_width(&mut self, width: f32) {
        self.width = width.max(0.0).min(1.0);
    }

    pub fn process(&mut self, sample: f32) -> f32 {
        if !self.enabled {
            return sample;
        }

        self.delay_buffer.push_back(sample);
        let delayed = if self.delay_buffer.len() > 2205 {
            self.delay_buffer.pop_front().unwrap_or(0.0)
        } else {
            0.0
        };

        let wet = delayed * self.room_size * self.damping;
        sample * self.dry_level + wet * self.wet_level
    }

    pub fn clear(&mut self) {
        self.delay_buffer.clear();
    }
}

impl Default for Reverb {
    fn default() -> Self {
        Self::new("Reverb".to_string())
    }
}

/// Delay effect
pub struct Delay {
    pub name: String,
    pub time_ms: f32,
    pub feedback: f32,
    pub wet_level: f32,
    pub dry_level: f32,
    pub enabled: bool,
    delay_buffer: VecDeque<f32>,
}

impl Delay {
    pub fn new(name: String) -> Self {
        Self {
            name,
            time_ms: 500.0,
            feedback: 0.4,
            wet_level: 0.5,
            dry_level: 0.5,
            enabled: true,
            delay_buffer: VecDeque::with_capacity(96000),
        }
    }

    pub fn set_time(&mut self, ms: f32) {
        self.time_ms = ms.max(1.0).min(5000.0);
    }

    pub fn set_feedback(&mut self, fb: f32) {
        self.feedback = fb.max(0.0).min(0.95);
    }

    pub fn set_wet_level(&mut self, level: f32) {
        self.wet_level = level.max(0.0).min(1.0);
    }

    pub fn set_dry_level(&mut self, level: f32) {
        self.dry_level = level.max(0.0).min(1.0);
    }

    pub fn process(&mut self, sample: f32, sample_rate: u32) -> f32 {
        if !self.enabled {
            return sample;
        }

        let delay_samples = (self.time_ms / 1000.0) * sample_rate as f32;

        self.delay_buffer.push_back(sample);
        let delayed = if self.delay_buffer.len() > delay_samples as usize {
            self.delay_buffer.pop_front().unwrap_or(0.0)
        } else {
            0.0
        };

        self.delay_buffer.push_back(delayed * self.feedback);

        sample * self.dry_level + delayed * self.wet_level
    }

    pub fn clear(&mut self) {
        self.delay_buffer.clear();
    }

    pub fn get_buffer_size(&self) -> usize {
        self.delay_buffer.len()
    }
}

impl Default for Delay {
    fn default() -> Self {
        Self::new("Delay".to_string())
    }
}

/// DSP processing chain
pub struct DSPChain {
    pub name: String,
    pub equalizer: Equalizer,
    pub compressor: Compressor,
    pub reverb: Reverb,
    pub delay: Delay,
    pub enabled: bool,
}

impl DSPChain {
    pub fn new(name: String) -> Self {
        Self {
            name,
            equalizer: Equalizer::default(),
            compressor: Compressor::default(),
            reverb: Reverb::default(),
            delay: Delay::default(),
            enabled: true,
        }
    }

    pub fn process(&mut self, sample: f32, sample_rate: u32) -> f32 {
        if !self.enabled {
            return sample;
        }

        let mut processed = sample;
        processed = self.equalizer.process(processed);
        processed = self.compressor.process(processed);
        processed = self.reverb.process(processed);
        processed = self.delay.process(processed, sample_rate);
        processed
    }

    pub fn bypass_all(&mut self) {
        self.equalizer.enabled = false;
        self.compressor.enabled = false;
        self.reverb.enabled = false;
        self.delay.enabled = false;
    }

    pub fn enable_all(&mut self) {
        self.equalizer.enabled = true;
        self.compressor.enabled = true;
        self.reverb.enabled = true;
        self.delay.enabled = true;
    }
}

impl Default for DSPChain {
    fn default() -> Self {
        Self::new("DSP Chain".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eq_band_creation() {
        let band = EQBand::new(1000.0, 6.0, 1.0, EQType::Bell);
        assert_eq!(band.frequency, 1000.0);
        assert_eq!(band.gain, 6.0);
        assert_eq!(band.q_factor, 1.0);
    }

    #[test]
    fn test_eq_band_set_frequency() {
        let mut band = EQBand::new(1000.0, 0.0, 1.0, EQType::Bell);
        band.set_frequency(5000.0);
        assert_eq!(band.frequency, 5000.0);
    }

    #[test]
    fn test_eq_band_set_gain() {
        let mut band = EQBand::new(1000.0, 0.0, 1.0, EQType::Bell);
        band.set_gain(12.0);
        assert_eq!(band.gain, 12.0);
    }

    #[test]
    fn test_eq_band_set_q() {
        let mut band = EQBand::new(1000.0, 0.0, 1.0, EQType::Bell);
        band.set_q(2.0);
        assert_eq!(band.q_factor, 2.0);
    }

    #[test]
    fn test_equalizer_creation() {
        let eq = Equalizer::new("Master EQ".to_string());
        assert_eq!(eq.name, "Master EQ");
        assert!(eq.enabled);
        assert_eq!(eq.band_count(), 0);
    }

    #[test]
    fn test_equalizer_add_band() {
        let mut eq = Equalizer::new("EQ".to_string());
        let band = EQBand::new(1000.0, 6.0, 1.0, EQType::Bell);
        eq.add_band(band);
        assert_eq!(eq.band_count(), 1);
    }

    #[test]
    fn test_equalizer_remove_band() {
        let mut eq = Equalizer::new("EQ".to_string());
        let band = EQBand::new(1000.0, 6.0, 1.0, EQType::Bell);
        eq.add_band(band);
        assert!(eq.remove_band(0));
        assert_eq!(eq.band_count(), 0);
    }

    #[test]
    fn test_equalizer_set_output_gain() {
        let mut eq = Equalizer::new("EQ".to_string());
        eq.set_output_gain(6.0);
        assert_eq!(eq.output_gain, 6.0);
    }

    #[test]
    fn test_equalizer_process() {
        let eq = Equalizer::new("EQ".to_string());
        let output = eq.process(0.5);
        assert!(output.is_finite());
    }

    #[test]
    fn test_compressor_creation() {
        let comp = Compressor::new("Compressor".to_string());
        assert_eq!(comp.name, "Compressor");
        assert!(comp.enabled);
        assert_eq!(comp.ratio, 4.0);
    }

    #[test]
    fn test_compressor_set_threshold() {
        let mut comp = Compressor::new("Comp".to_string());
        comp.set_threshold(-10.0);
        assert_eq!(comp.threshold, -10.0);
    }

    #[test]
    fn test_compressor_set_ratio() {
        let mut comp = Compressor::new("Comp".to_string());
        comp.set_ratio(8.0);
        assert_eq!(comp.ratio, 8.0);
    }

    #[test]
    fn test_compressor_set_attack() {
        let mut comp = Compressor::new("Comp".to_string());
        comp.set_attack(5.0);
        assert_eq!(comp.attack_ms, 5.0);
    }

    #[test]
    fn test_compressor_set_release() {
        let mut comp = Compressor::new("Comp".to_string());
        comp.set_release(200.0);
        assert_eq!(comp.release_ms, 200.0);
    }

    #[test]
    fn test_compressor_set_makeup_gain() {
        let mut comp = Compressor::new("Comp".to_string());
        comp.set_makeup_gain(6.0);
        assert_eq!(comp.makeup_gain, 6.0);
    }

    #[test]
    fn test_compressor_process() {
        let comp = Compressor::new("Comp".to_string());
        let output = comp.process(0.5);
        assert!(output.is_finite());
    }

    #[test]
    fn test_compressor_get_gain_reduction() {
        let comp = Compressor::new("Comp".to_string());
        let reduction = comp.get_gain_reduction(-5.0);
        assert!(reduction >= 0.0);
    }

    #[test]
    fn test_reverb_creation() {
        let reverb = Reverb::new("Reverb".to_string());
        assert_eq!(reverb.name, "Reverb");
        assert!(reverb.enabled);
    }

    #[test]
    fn test_reverb_set_room_size() {
        let mut reverb = Reverb::new("Reverb".to_string());
        reverb.set_room_size(0.8);
        assert_eq!(reverb.room_size, 0.8);
    }

    #[test]
    fn test_reverb_set_damping() {
        let mut reverb = Reverb::new("Reverb".to_string());
        reverb.set_damping(0.6);
        assert_eq!(reverb.damping, 0.6);
    }

    #[test]
    fn test_reverb_set_wet_level() {
        let mut reverb = Reverb::new("Reverb".to_string());
        reverb.set_wet_level(0.5);
        assert_eq!(reverb.wet_level, 0.5);
    }

    #[test]
    fn test_reverb_process() {
        let mut reverb = Reverb::new("Reverb".to_string());
        let output = reverb.process(0.5);
        assert!(output.is_finite());
    }

    #[test]
    fn test_reverb_clear() {
        let mut reverb = Reverb::new("Reverb".to_string());
        reverb.process(0.5);
        reverb.clear();
        assert_eq!(reverb.delay_buffer.len(), 0);
    }

    #[test]
    fn test_delay_creation() {
        let delay = Delay::new("Delay".to_string());
        assert_eq!(delay.name, "Delay");
        assert!(delay.enabled);
        assert_eq!(delay.time_ms, 500.0);
    }

    #[test]
    fn test_delay_set_time() {
        let mut delay = Delay::new("Delay".to_string());
        delay.set_time(1000.0);
        assert_eq!(delay.time_ms, 1000.0);
    }

    #[test]
    fn test_delay_set_feedback() {
        let mut delay = Delay::new("Delay".to_string());
        delay.set_feedback(0.5);
        assert_eq!(delay.feedback, 0.5);
    }

    #[test]
    fn test_delay_process() {
        let mut delay = Delay::new("Delay".to_string());
        let output = delay.process(0.5, 48000);
        assert!(output.is_finite());
    }

    #[test]
    fn test_delay_clear() {
        let mut delay = Delay::new("Delay".to_string());
        delay.process(0.5, 48000);
        delay.clear();
        assert_eq!(delay.get_buffer_size(), 0);
    }

    #[test]
    fn test_dsp_chain_creation() {
        let chain = DSPChain::new("Chain".to_string());
        assert_eq!(chain.name, "Chain");
        assert!(chain.enabled);
    }

    #[test]
    fn test_dsp_chain_process() {
        let mut chain = DSPChain::new("Chain".to_string());
        let output = chain.process(0.5, 48000);
        assert!(output.is_finite());
    }

    #[test]
    fn test_dsp_chain_bypass_all() {
        let mut chain = DSPChain::new("Chain".to_string());
        chain.bypass_all();
        assert!(!chain.equalizer.enabled);
        assert!(!chain.compressor.enabled);
        assert!(!chain.reverb.enabled);
        assert!(!chain.delay.enabled);
    }

    #[test]
    fn test_dsp_chain_enable_all() {
        let mut chain = DSPChain::new("Chain".to_string());
        chain.bypass_all();
        chain.enable_all();
        assert!(chain.equalizer.enabled);
        assert!(chain.compressor.enabled);
        assert!(chain.reverb.enabled);
        assert!(chain.delay.enabled);
    }
}
