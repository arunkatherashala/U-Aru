//! Digital Signal Processing: EQ, compression, reverb, delay, distortion.

use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EqType { HighPass, LowPass, Peaking, ShelfingHigh, ShelfingLow }

#[derive(Clone, Debug)]
pub struct EqBand {
    pub eq_type: EqType,
    pub frequency: f32,
    pub gain_db: f32,
    pub q_factor: f32,
}

impl EqBand {
    pub fn new(eq_type: EqType, frequency: f32, gain_db: f32) -> Self {
        EqBand { eq_type, frequency, gain_db, q_factor: 1.0 }
    }

    pub fn process_sample(&self, sample: f32, sample_rate: u32) -> f32 {
        let w0 = 2.0 * std::f32::consts::PI * self.frequency / sample_rate as f32;
        let gain = libm::powf(10.0, self.gain_db / 20.0) as f32;
        match self.eq_type {
            EqType::HighPass => sample * (1.0 - w0 / 2.0) * gain,
            EqType::LowPass => sample * w0 / 2.0 * gain,
            EqType::Peaking => sample * gain,
            EqType::ShelfingHigh => sample * (1.0 + gain * w0) / (1.0 + w0),
            EqType::ShelfingLow => sample * (gain + w0) / (1.0 + w0),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Compressor {
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_gain_db: f32,
    envelope: f32,
}

impl Compressor {
    pub fn new(threshold_db: f32, ratio: f32, attack_ms: f32, release_ms: f32) -> Self {
        Compressor { threshold_db, ratio, attack_ms, release_ms, makeup_gain_db: 0.0, envelope: 0.0 }
    }

    pub fn process_sample(&mut self, sample: f32, sample_rate: u32) -> f32 {
        let input_db = if sample.abs() > 0.0 { 20.0 * libm::log10f(sample.abs()) } else { -80.0 };
        let above = (input_db - self.threshold_db).max(0.0);
        let gain_db = -above * (1.0 - 1.0 / self.ratio);
        let target = libm::powf(10.0, gain_db / 20.0);
        let attack = libm::powf(0.01, 1.0 / (self.attack_ms * sample_rate as f32 / 1000.0));
        let release = libm::powf(0.01, 1.0 / (self.release_ms * sample_rate as f32 / 1000.0));
        self.envelope = if target < self.envelope {
            self.envelope * attack + target * (1.0 - attack)
        } else {
            self.envelope * release + target * (1.0 - release)
        };
        sample * self.envelope * libm::powf(10.0, self.makeup_gain_db / 20.0)
    }

    pub fn set_makeup_gain(&mut self, db: f32) { self.makeup_gain_db = db; }
}

#[derive(Clone, Debug)]
pub struct DelayLine {
    buffer: VecDeque<f32>,
    max_samples: usize,
}

impl DelayLine {
    pub fn new(sample_rate: u32, max_seconds: f32) -> Self {
        let max_samples = (sample_rate as f32 * max_seconds).ceil() as usize;
        DelayLine { buffer: VecDeque::with_capacity(max_samples), max_samples }
    }

    pub fn process(&mut self, input: f32, delay_samples: usize) -> f32 {
        let clamped = delay_samples.min(self.max_samples);
        while self.buffer.len() < clamped { self.buffer.push_back(0.0); }
        let delayed = if clamped > 0 && clamped <= self.buffer.len() {
            self.buffer[self.buffer.len() - clamped]
        } else {
            0.0
        };
        self.buffer.push_back(input);
        if self.buffer.len() > self.max_samples { self.buffer.pop_front(); }
        delayed
    }

    pub fn clear(&mut self) { self.buffer.clear(); }
}

#[derive(Clone, Debug)]
pub struct Reverb {
    delays: [DelayLine; 4],
    decay_factor: f32,
}

impl Reverb {
    pub fn new(sample_rate: u32, room_size: f32) -> Self {
        let decay = room_size.clamp(0.5, 0.95);
        let delay_times = [1116, 1188, 1277, 1356];
        let scale = 1.0 / 25641.0 * sample_rate as f32;
        Reverb {
            delays: [
                DelayLine::new(sample_rate, delay_times[0] as f32 * scale / 1000.0),
                DelayLine::new(sample_rate, delay_times[1] as f32 * scale / 1000.0),
                DelayLine::new(sample_rate, delay_times[2] as f32 * scale / 1000.0),
                DelayLine::new(sample_rate, delay_times[3] as f32 * scale / 1000.0),
            ],
            decay_factor: decay,
        }
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let mut output = 0.0;
        for (i, delay) in self.delays.iter_mut().enumerate() {
            let delayed = delay.process(input * self.decay_factor, 100 + i * 50);
            output += delayed;
        }
        output / 4.0 + input * 0.3
    }

    pub fn clear(&mut self) { for delay in &mut self.delays { delay.clear(); } }
}

#[derive(Clone, Debug)]
pub struct Delay {
    line: DelayLine,
    delay_ms: f32,
    sample_rate: u32,
    feedback: f32,
    wet_mix: f32,
}

impl Delay {
    pub fn new(sample_rate: u32, max_delay_ms: f32) -> Self {
        Delay {
            line: DelayLine::new(sample_rate, max_delay_ms / 1000.0),
            delay_ms: 500.0,
            sample_rate,
            feedback: 0.5,
            wet_mix: 0.3,
        }
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let delay_samples = ((self.delay_ms / 1000.0) * self.sample_rate as f32) as usize;
        let delayed = self.line.process(input, delay_samples);
        let fed_back = delayed * self.feedback;
        let delayed_fb = self.line.process(fed_back, delay_samples);
        input * (1.0 - self.wet_mix) + delayed_fb * self.wet_mix
    }

    pub fn set_delay_time(&mut self, ms: f32) { self.delay_ms = ms.clamp(1.0, 5000.0); }
    pub fn set_feedback(&mut self, f: f32) { self.feedback = f.clamp(0.0, 0.95); }
    pub fn set_wet_mix(&mut self, m: f32) { self.wet_mix = m.clamp(0.0, 1.0); }
}

#[derive(Clone, Debug)]
pub struct Distortion {
    pub drive: f32,
    pub output_gain: f32,
}

impl Distortion {
    pub fn new() -> Self { Distortion { drive: 1.0, output_gain: 1.0 } }
    
    pub fn process_sample(&self, sample: f32) -> f32 {
        let driven = sample * self.drive;
        let sat = if driven > 1.0 { libm::tanhf(driven) } else if driven < -1.0 { libm::tanhf(driven) } else { driven };
        sat * self.output_gain
    }

    pub fn process_buffer(&self, samples: &[f32]) -> Vec<f32> {
        samples.iter().map(|&s| self.process_sample(s)).collect()
    }

    pub fn set_drive(&mut self, d: f32) { self.drive = d.clamp(0.1, 10.0); }
}

impl Default for Distortion { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eq_band() { let b = EqBand::new(EqType::Peaking, 1000.0, 6.0); assert_eq!(b.frequency, 1000.0); }

    #[test]
    fn test_compressor() { let c = Compressor::new(-20.0, 4.0, 10.0, 100.0); assert_eq!(c.threshold_db, -20.0); }

    #[test]
    fn test_delay_line() { let d = DelayLine::new(48_000, 1.0); assert_eq!(d.max_samples, 48_000); }

    #[test]
    fn test_reverb() { let mut r = Reverb::new(48_000, 0.8); let _ = r.process_sample(0.5); }

    #[test]
    fn test_distortion() { let d = Distortion::new(); assert_eq!(d.drive, 1.0); }

    #[test]
    fn test_dsp_chain() {
        let mut comp = Compressor::new(-20.0, 4.0, 10.0, 100.0);
        let dist = Distortion::new();
        let s1 = comp.process_sample(0.5, 48_000);
        let s2 = dist.process_sample(s1);
        assert!(s2.abs() <= 1.0);
    }
}
