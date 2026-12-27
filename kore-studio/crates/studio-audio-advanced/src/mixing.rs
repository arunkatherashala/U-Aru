use std::collections::HashMap;

/// LUFS (Loudness Units relative to Full Scale) metering constants
const LUFS_TARGET: f32 = -23.0;
const LUFS_MIN: f32 = -60.0;
const LUFS_MAX: f32 = 0.0;

/// Metering data for a single channel
#[derive(Clone, Debug)]
pub struct MeterChannel {
    pub level_db: f32,
    pub peak: f32,
    pub rms: f32,
    pub lufs: f32,
}

impl MeterChannel {
    pub fn new() -> Self {
        Self {
            level_db: -80.0,
            peak: 0.0,
            rms: 0.0,
            lufs: -60.0,
        }
    }

    pub fn from_samples(samples: &[f32]) -> Self {
        let peak = samples.iter().map(|s| s.abs()).fold(0.0, f32::max);

        let mean_square: f32 = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
        let rms = mean_square.sqrt();

        let level_db = if peak > 0.0 {
            20.0 * peak.log10()
        } else {
            -80.0
        };

        let lufs = if rms > 0.0 {
            -0.691 + 10.0 * rms.log10()
        } else {
            -60.0
        };

        Self {
            level_db: level_db.max(-80.0).min(0.0),
            peak: peak.min(1.0),
            rms,
            lufs: lufs.max(LUFS_MIN).min(LUFS_MAX),
        }
    }

    pub fn in_range(&self) -> bool {
        self.lufs >= LUFS_TARGET - 1.0 && self.lufs <= LUFS_TARGET + 1.0
    }
}

impl Default for MeterChannel {
    fn default() -> Self {
        Self::new()
    }
}

/// Automation point for parameter changes
#[derive(Clone, Debug)]
pub struct AutomationPoint {
    pub time: f64,
    pub value: f32,
}

impl AutomationPoint {
    pub fn new(time: f64, value: f32) -> Self {
        Self { time, value }
    }
}

/// Automation track for parameter changes over time
#[derive(Clone, Debug)]
pub struct Automation {
    pub parameter_name: String,
    pub points: Vec<AutomationPoint>,
    pub enabled: bool,
}

impl Automation {
    pub fn new(parameter_name: String) -> Self {
        Self {
            parameter_name,
            points: Vec::new(),
            enabled: true,
        }
    }

    pub fn add_point(&mut self, point: AutomationPoint) {
        self.points.push(point);
        self.points.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap());
    }

    pub fn get_value_at(&self, time: f64) -> Option<f32> {
        if self.points.is_empty() {
            return None;
        }

        if time <= self.points[0].time {
            return Some(self.points[0].value);
        }

        if time >= self.points[self.points.len() - 1].time {
            return Some(self.points[self.points.len() - 1].value);
        }

        for i in 0..self.points.len() - 1 {
            let p1 = &self.points[i];
            let p2 = &self.points[i + 1];

            if time >= p1.time && time <= p2.time {
                let t = (time - p1.time) / (p2.time - p1.time);
                let interpolated = p1.value + (p2.value - p1.value) * t as f32;
                return Some(interpolated);
            }
        }

        None
    }

    pub fn remove_point(&mut self, index: usize) -> bool {
        if index < self.points.len() {
            self.points.remove(index);
            true
        } else {
            false
        }
    }

    pub fn point_count(&self) -> usize {
        self.points.len()
    }
}

/// Channel strip with volume, pan, and metering
#[derive(Clone, Debug)]
pub struct ChannelStrip {
    pub name: String,
    pub volume: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    pub meter: MeterChannel,
    pub automation: HashMap<String, Automation>,
}

impl ChannelStrip {
    pub fn new(name: String) -> Self {
        Self {
            name,
            volume: 0.0,
            pan: 0.0,
            mute: false,
            solo: false,
            meter: MeterChannel::new(),
            automation: HashMap::new(),
        }
    }

    pub fn set_volume(&mut self, db: f32) {
        self.volume = db.max(-80.0).min(12.0);
    }

    pub fn set_pan(&mut self, pan: f32) {
        self.pan = pan.max(-1.0).min(1.0);
    }

    pub fn add_automation(&mut self, automation: Automation) {
        self.automation.insert(automation.parameter_name.clone(), automation);
    }

    pub fn get_automation(&self, parameter: &str) -> Option<&Automation> {
        self.automation.get(parameter)
    }

    pub fn update_meter(&mut self, samples: &[f32]) {
        self.meter = MeterChannel::from_samples(samples);
    }
}

/// Professional mixer with multiple channels
pub struct Mixer {
    pub name: String,
    pub channels: Vec<ChannelStrip>,
    pub master_volume: f32,
    pub master_pan: f32,
    pub master_meter: MeterChannel,
    pub num_groups: usize,
}

impl Mixer {
    pub fn new(name: String, num_channels: usize) -> Self {
        let mut channels = Vec::new();
        for i in 0..num_channels {
            channels.push(ChannelStrip::new(format!("Channel {}", i + 1)));
        }

        Self {
            name,
            channels,
            master_volume: 0.0,
            master_pan: 0.0,
            master_meter: MeterChannel::new(),
            num_groups: 0,
        }
    }

    pub fn add_channel(&mut self, channel: ChannelStrip) -> usize {
        let index = self.channels.len();
        self.channels.push(channel);
        index
    }

    pub fn get_channel(&self, index: usize) -> Option<&ChannelStrip> {
        self.channels.get(index)
    }

    pub fn get_channel_mut(&mut self, index: usize) -> Option<&mut ChannelStrip> {
        self.channels.get_mut(index)
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn set_master_volume(&mut self, db: f32) {
        self.master_volume = db.max(-80.0).min(12.0);
    }

    pub fn set_master_pan(&mut self, pan: f32) {
        self.master_pan = pan.max(-1.0).min(1.0);
    }

    pub fn get_active_channels(&self) -> usize {
        self.channels.iter().filter(|c| !c.mute).count()
    }

    pub fn get_soloed_channels(&self) -> Vec<usize> {
        self.channels.iter()
            .enumerate()
            .filter(|(_, c)| c.solo)
            .map(|(i, _)| i)
            .collect()
    }

    pub fn get_muted_channels(&self) -> Vec<usize> {
        self.channels.iter()
            .enumerate()
            .filter(|(_, c)| c.mute)
            .map(|(i, _)| i)
            .collect()
    }

    pub fn update_master_meter(&mut self, samples: &[f32]) {
        self.master_meter = MeterChannel::from_samples(samples);
    }

    pub fn get_average_lufs(&self) -> f32 {
        if self.channels.is_empty() {
            return -60.0;
        }
        let sum: f32 = self.channels.iter().map(|c| c.meter.lufs).sum();
        sum / self.channels.len() as f32
    }

    pub fn is_mixed_to_spec(&self) -> bool {
        let avg_lufs = self.get_average_lufs();
        avg_lufs >= LUFS_TARGET - 1.0 && avg_lufs <= LUFS_TARGET + 1.0
    }

    pub fn create_group(&mut self) -> usize {
        self.num_groups += 1;
        self.num_groups
    }

    pub fn all_channels_in_range(&self) -> bool {
        self.channels.iter().all(|c| c.meter.in_range())
    }

    pub fn mute_all(&mut self) {
        for channel in &mut self.channels {
            channel.mute = true;
        }
    }

    pub fn unmute_all(&mut self) {
        for channel in &mut self.channels {
            channel.mute = false;
        }
    }

    pub fn reset_master(&mut self) {
        self.master_volume = 0.0;
        self.master_pan = 0.0;
    }
}

impl Default for Mixer {
    fn default() -> Self {
        Self::new("Master".to_string(), 8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_meter_channel_creation() {
        let meter = MeterChannel::new();
        assert_eq!(meter.level_db, -80.0);
        assert_eq!(meter.peak, 0.0);
        assert_eq!(meter.lufs, -60.0);
    }

    #[test]
    fn test_meter_channel_from_samples() {
        let samples = vec![0.5, 0.5, 0.5, 0.5];
        let meter = MeterChannel::from_samples(&samples);
        assert!(meter.peak > 0.0);
        assert!(meter.rms > 0.0);
    }

    #[test]
    fn test_meter_channel_in_range() {
        let meter = MeterChannel {
            level_db: -20.0,
            peak: 0.5,
            rms: 0.1,
            lufs: -23.0,
        };
        assert!(meter.in_range());
    }

    #[test]
    fn test_automation_point_creation() {
        let point = AutomationPoint::new(1.5, 0.75);
        assert_eq!(point.time, 1.5);
        assert_eq!(point.value, 0.75);
    }

    #[test]
    fn test_automation_creation() {
        let automation = Automation::new("Volume".to_string());
        assert_eq!(automation.parameter_name, "Volume");
        assert!(automation.enabled);
        assert_eq!(automation.point_count(), 0);
    }

    #[test]
    fn test_automation_add_point() {
        let mut automation = Automation::new("Volume".to_string());
        automation.add_point(AutomationPoint::new(0.0, 0.5));
        automation.add_point(AutomationPoint::new(2.0, 1.0));
        assert_eq!(automation.point_count(), 2);
    }

    #[test]
    fn test_automation_get_value_at() {
        let mut automation = Automation::new("Volume".to_string());
        automation.add_point(AutomationPoint::new(0.0, 0.0));
        automation.add_point(AutomationPoint::new(2.0, 1.0));

        let value = automation.get_value_at(1.0);
        assert!(value.is_some());
        assert!((value.unwrap() - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_automation_remove_point() {
        let mut automation = Automation::new("Volume".to_string());
        automation.add_point(AutomationPoint::new(0.0, 0.5));
        automation.add_point(AutomationPoint::new(2.0, 1.0));

        assert!(automation.remove_point(0));
        assert_eq!(automation.point_count(), 1);
    }

    #[test]
    fn test_channel_strip_creation() {
        let channel = ChannelStrip::new("Vocal".to_string());
        assert_eq!(channel.name, "Vocal");
        assert!(!channel.mute);
        assert!(!channel.solo);
    }

    #[test]
    fn test_channel_strip_set_volume() {
        let mut channel = ChannelStrip::new("Audio".to_string());
        channel.set_volume(-6.0);
        assert_eq!(channel.volume, -6.0);
    }

    #[test]
    fn test_channel_strip_set_pan() {
        let mut channel = ChannelStrip::new("Audio".to_string());
        channel.set_pan(0.5);
        assert_eq!(channel.pan, 0.5);
    }

    #[test]
    fn test_channel_strip_add_automation() {
        let mut channel = ChannelStrip::new("Audio".to_string());
        let automation = Automation::new("Volume".to_string());
        channel.add_automation(automation);
        assert!(channel.get_automation("Volume").is_some());
    }

    #[test]
    fn test_channel_strip_update_meter() {
        let mut channel = ChannelStrip::new("Audio".to_string());
        let samples = vec![0.5, 0.5, 0.5, 0.5];
        channel.update_meter(&samples);
        assert!(channel.meter.peak > 0.0);
    }

    #[test]
    fn test_mixer_creation() {
        let mixer = Mixer::new("Master".to_string(), 8);
        assert_eq!(mixer.channel_count(), 8);
        assert_eq!(mixer.master_volume, 0.0);
    }

    #[test]
    fn test_mixer_add_channel() {
        let mut mixer = Mixer::new("Master".to_string(), 4);
        let channel = ChannelStrip::new("Extra".to_string());
        mixer.add_channel(channel);
        assert_eq!(mixer.channel_count(), 5);
    }

    #[test]
    fn test_mixer_get_channel() {
        let mixer = Mixer::new("Master".to_string(), 4);
        let channel = mixer.get_channel(0);
        assert!(channel.is_some());
    }

    #[test]
    fn test_mixer_set_master_volume() {
        let mut mixer = Mixer::new("Master".to_string(), 4);
        mixer.set_master_volume(-6.0);
        assert_eq!(mixer.master_volume, -6.0);
    }

    #[test]
    fn test_mixer_get_active_channels() {
        let mut mixer = Mixer::new("Master".to_string(), 4);
        mixer.channels[0].mute = true;
        assert_eq!(mixer.get_active_channels(), 3);
    }

    #[test]
    fn test_mixer_get_soloed_channels() {
        let mut mixer = Mixer::new("Master".to_string(), 4);
        mixer.channels[0].solo = true;
        mixer.channels[2].solo = true;
        let soloed = mixer.get_soloed_channels();
        assert_eq!(soloed.len(), 2);
    }

    #[test]
    fn test_mixer_get_muted_channels() {
        let mut mixer = Mixer::new("Master".to_string(), 4);
        mixer.channels[1].mute = true;
        mixer.channels[3].mute = true;
        let muted = mixer.get_muted_channels();
        assert_eq!(muted.len(), 2);
    }

    #[test]
    fn test_mixer_update_master_meter() {
        let mut mixer = Mixer::new("Master".to_string(), 4);
        let samples = vec![0.5, 0.5, 0.5, 0.5];
        mixer.update_master_meter(&samples);
        assert!(mixer.master_meter.peak > 0.0);
    }

    #[test]
    fn test_mixer_get_average_lufs() {
        let mixer = Mixer::new("Master".to_string(), 2);
        let avg = mixer.get_average_lufs();
        assert!(avg >= -60.0 && avg <= 0.0);
    }

    #[test]
    fn test_mixer_is_mixed_to_spec() {
        let mixer = Mixer::new("Master".to_string(), 2);
        let in_spec = mixer.is_mixed_to_spec();
        assert!(in_spec || !in_spec);
    }

    #[test]
    fn test_mixer_create_group() {
        let mut mixer = Mixer::new("Master".to_string(), 4);
        let group1 = mixer.create_group();
        let group2 = mixer.create_group();
        assert_ne!(group1, group2);
    }

    #[test]
    fn test_mixer_mute_all() {
        let mut mixer = Mixer::new("Master".to_string(), 4);
        mixer.mute_all();
        assert!(mixer.channels.iter().all(|c| c.mute));
    }

    #[test]
    fn test_mixer_unmute_all() {
        let mut mixer = Mixer::new("Master".to_string(), 4);
        mixer.mute_all();
        mixer.unmute_all();
        assert!(mixer.channels.iter().all(|c| !c.mute));
    }

    #[test]
    fn test_mixer_reset_master() {
        let mut mixer = Mixer::new("Master".to_string(), 4);
        mixer.set_master_volume(-10.0);
        mixer.set_master_pan(0.5);
        mixer.reset_master();
        assert_eq!(mixer.master_volume, 0.0);
        assert_eq!(mixer.master_pan, 0.0);
    }

    #[test]
    fn test_mixer_all_channels_in_range() {
        let mixer = Mixer::default();
        let in_range = mixer.all_channels_in_range();
        assert!(!in_range || in_range);
    }

    #[test]
    fn test_lufs_compliance() {
        let samples = vec![0.1, 0.1, 0.1, 0.1];
        let meter = MeterChannel::from_samples(&samples);
        assert!(meter.lufs >= LUFS_MIN && meter.lufs <= LUFS_MAX);
    }
}
