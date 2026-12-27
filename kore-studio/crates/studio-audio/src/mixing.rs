//! Audio mixing and mastering with level metering and automation.

use crate::{AudioError, Result};

/// Pan law constants
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PanLaw {
    ConstantPower,
    Linear,
}

impl PanLaw {
    pub fn apply(&self, pan: f32) -> [f64; 2] {
        let pan = pan.clamp(-1.0, 1.0) as f64;
        match self {
            PanLaw::ConstantPower => {
                let angle = (pan + 1.0) * std::f64::consts::PI / 4.0;
                [libm::cos(angle), libm::sin(angle)]
            }
            PanLaw::Linear => {
                let left = (1.0 - pan) / 2.0;
                let right = (1.0 + pan) / 2.0;
                [left, right]
            }
        }
    }
}

/// Level meter for audio analysis
#[derive(Clone, Debug, PartialEq)]
pub struct LevelMeter {
    pub rms_db: f64,
    pub peak_linear: f64,
    pub loudness_lufs: f64,
    sample_count: u64,
    square_sum: f64,
    peak: f64,
}

impl LevelMeter {
    pub fn new() -> Self {
        LevelMeter { rms_db: -80.0, peak_linear: 0.0, loudness_lufs: -80.0, sample_count: 0, square_sum: 0.0, peak: 0.0 }
    }

    pub fn process_sample(&mut self, left: f32, right: f32) {
        let l = left.abs() as f64;
        let r = right.abs() as f64;
        self.peak = self.peak.max(l).max(r);
        self.square_sum += l * l + r * r;
        self.sample_count += 2;
    }

    pub fn process_buffer(&mut self, samples: &[[f32; 2]]) {
        for &[left, right] in samples {
            self.process_sample(left, right);
        }
    }

    pub fn finalize(&mut self) {
        self.peak_linear = self.peak.clamp(0.0, 1.0);
        if self.sample_count > 0 {
            let rms = libm::sqrt(self.square_sum / self.sample_count as f64);
            self.rms_db = if rms > 0.0 { 20.0 * libm::log10(rms) } else { -80.0 };
            self.loudness_lufs = self.rms_db - 23.0;
        }
    }
}

impl Default for LevelMeter {
    fn default() -> Self {
        Self::new()
    }
}

/// Mixer fader group
#[derive(Clone, Debug)]
pub struct MixerFader {
    pub name: String,
    pub level_db: f64,
}

impl MixerFader {
    pub fn new(name: String) -> Self {
        MixerFader { name, level_db: 0.0 }
    }

    pub fn gain(&self) -> f64 {
        if self.level_db <= -80.0 { 0.0 } else { libm::pow(10.0, self.level_db / 20.0) }
    }

    pub fn set_level(&mut self, db: f64) {
        self.level_db = db.clamp(-80.0, 12.0);
    }
}

/// Automation point
#[derive(Clone, Debug, PartialEq)]
pub struct AutomationPoint {
    pub sample: u64,
    pub value: f32,
}

/// Automation curve
#[derive(Clone, Debug)]
pub struct AutomationCurve {
    pub points: Vec<AutomationPoint>,
}

impl AutomationCurve {
    pub fn new() -> Self {
        AutomationCurve { points: Vec::new() }
    }

    pub fn add_point(&mut self, sample: u64, value: f32) -> Result<()> {
        if self.points.iter().any(|p| p.sample == sample) {
            return Err(AudioError::Invalid("Point exists".to_string()));
        }
        let mut points = self.points.clone();
        points.push(AutomationPoint { sample, value });
        points.sort_by_key(|p| p.sample);
        self.points = points;
        Ok(())
    }

    pub fn value_at(&self, sample: u64) -> f32 {
        if self.points.is_empty() { return 0.0; }
        let mut before = None;
        let mut after = None;
        for (i, p) in self.points.iter().enumerate() {
            if p.sample <= sample { before = Some(i); } else if after.is_none() { after = Some(i); break; }
        }
        match (before, after) {
            (Some(b), Some(a)) => {
                let bf = &self.points[b];
                let af = &self.points[a];
                let t = (sample - bf.sample) as f32 / (af.sample - bf.sample) as f32;
                bf.value * (1.0 - t) + af.value * t
            }
            (Some(b), None) => self.points[b].value,
            (None, Some(a)) => self.points[a].value,
            _ => 0.0,
        }
    }
}

impl Default for AutomationCurve {
    fn default() -> Self {
        Self::new()
    }
}

/// Mixer
#[derive(Clone, Debug)]
pub struct Mixer {
    pub master_fader: MixerFader,
    pub group_faders: Vec<MixerFader>,
    pub channel_faders: Vec<MixerFader>,
    pub pan_law: PanLaw,
    pub volume_automation: Vec<AutomationCurve>,
    pub pan_automation: Vec<AutomationCurve>,
}

impl Mixer {
    pub fn new(channel_count: usize) -> Self {
        Mixer {
            master_fader: MixerFader::new("Master".to_string()),
            group_faders: Vec::new(),
            channel_faders: (0..channel_count).map(|i| MixerFader::new(format!("Channel {}", i))).collect(),
            pan_law: PanLaw::ConstantPower,
            volume_automation: vec![AutomationCurve::new(); channel_count],
            pan_automation: vec![AutomationCurve::new(); channel_count],
        }
    }

    pub fn add_group(&mut self, name: String) -> usize {
        self.group_faders.push(MixerFader::new(name));
        self.group_faders.len() - 1
    }

    pub fn set_channel_level(&mut self, channel: usize, db: f64) -> Result<()> {
        self.channel_faders.get_mut(channel).ok_or_else(|| AudioError::Invalid("Out of bounds".to_string()))?.set_level(db);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pan_law_constant_power() {
        let law = PanLaw::ConstantPower;
        let [l, _r] = law.apply(0.0);
        assert!((l - 0.707).abs() < 0.01);
    }

    #[test]
    fn test_level_meter() {
        let mut meter = LevelMeter::new();
        meter.process_sample(0.5, -0.5);
        meter.finalize();
        assert!(meter.peak_linear > 0.0);
    }

    #[test]
    fn test_mixer_fader() {
        let mut f = MixerFader::new("T".to_string());
        f.set_level(0.0);
        assert!((f.gain() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_automation_curve() {
        let mut c = AutomationCurve::new();
        c.add_point(0, 0.0).unwrap();
        c.add_point(100, 1.0).unwrap();
        assert!((c.value_at(50) - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_mixer() {
        let m = Mixer::new(4);
        assert_eq!(m.channel_faders.len(), 4);
    }
}
