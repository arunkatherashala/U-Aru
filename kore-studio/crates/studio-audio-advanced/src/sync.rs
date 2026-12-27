/// Timecode representation
#[derive(Clone, Debug, Copy, PartialEq, Eq)]
pub struct Timecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub frame_rate: u8,
}

impl Timecode {
    pub fn new(hours: u8, minutes: u8, seconds: u8, frames: u8, frame_rate: u8) -> Self {
        Self {
            hours,
            minutes,
            seconds,
            frames: frames.min(frame_rate - 1),
            frame_rate,
        }
    }

    pub fn from_frames(total_frames: u64, frame_rate: u8) -> Self {
        let frames_per_second = frame_rate as u64;
        let total_seconds = total_frames / frames_per_second;

        let hours = (total_seconds / 3600) as u8;
        let minutes = ((total_seconds % 3600) / 60) as u8;
        let seconds = (total_seconds % 60) as u8;
        let frames = (total_frames % frames_per_second) as u8;

        Self {
            hours,
            minutes,
            seconds,
            frames,
            frame_rate,
        }
    }

    pub fn to_frames(&self) -> u64 {
        let total_seconds = self.hours as u64 * 3600
            + self.minutes as u64 * 60
            + self.seconds as u64;
        total_seconds * self.frame_rate as u64 + self.frames as u64
    }

    pub fn to_seconds(&self) -> f64 {
        self.to_frames() as f64 / self.frame_rate as f64
    }

    pub fn increment(&mut self) {
        self.frames += 1;
        if self.frames >= self.frame_rate {
            self.frames = 0;
            self.seconds += 1;
            if self.seconds >= 60 {
                self.seconds = 0;
                self.minutes += 1;
                if self.minutes >= 60 {
                    self.minutes = 0;
                    self.hours += 1;
                }
            }
        }
    }

    pub fn decrement(&mut self) {
        if self.frames > 0 {
            self.frames -= 1;
        } else {
            self.frames = self.frame_rate - 1;
            if self.seconds > 0 {
                self.seconds -= 1;
            } else {
                self.seconds = 59;
                if self.minutes > 0 {
                    self.minutes -= 1;
                } else {
                    self.minutes = 59;
                    if self.hours > 0 {
                        self.hours -= 1;
                    }
                }
            }
        }
    }

    pub fn format(&self) -> String {
        format!("{:02}:{:02}:{:02}:{:02}", self.hours, self.minutes, self.seconds, self.frames)
    }

    pub fn is_valid(&self) -> bool {
        self.minutes < 60 && self.seconds < 60 && self.frames < self.frame_rate
    }
}

/// Frame synchronization controller
pub struct FrameSync {
    pub current_frame: u64,
    pub frame_rate: u8,
    pub sample_rate: u32,
    pub locked: bool,
    pub drift: i64,
}

impl FrameSync {
    pub fn new(frame_rate: u8, sample_rate: u32) -> Self {
        Self {
            current_frame: 0,
            frame_rate,
            sample_rate,
            locked: false,
            drift: 0,
        }
    }

    pub fn advance_samples(&mut self, num_samples: u32) {
        let frames_per_sample = self.sample_rate as f64 / self.frame_rate as f64;
        let frames_advanced = (num_samples as f64 / frames_per_sample) as u64;
        self.current_frame += frames_advanced;
    }

    pub fn advance_frames(&mut self, num_frames: u64) {
        self.current_frame += num_frames;
    }

    pub fn set_frame(&mut self, frame: u64) {
        self.current_frame = frame;
    }

    pub fn get_timecode(&self) -> Timecode {
        Timecode::from_frames(self.current_frame, self.frame_rate)
    }

    pub fn measure_drift(&mut self, expected_frame: u64) {
        self.drift = self.current_frame as i64 - expected_frame as i64;
    }

    pub fn is_in_sync(&self) -> bool {
        self.drift.abs() <= 1
    }

    pub fn get_drift_ms(&self) -> f64 {
        (self.drift as f64 / self.frame_rate as f64) * 1000.0
    }

    pub fn sync_to_timecode(&mut self, timecode: Timecode) {
        if timecode.frame_rate == self.frame_rate {
            self.current_frame = timecode.to_frames();
            self.drift = 0;
            self.locked = true;
        }
    }

    pub fn reset(&mut self) {
        self.current_frame = 0;
        self.drift = 0;
        self.locked = false;
    }
}

/// Synchronized playback controller
pub struct SyncController {
    pub master_sync: FrameSync,
    pub slave_syncs: Vec<FrameSync>,
    pub is_synced: bool,
}

impl SyncController {
    pub fn new(frame_rate: u8, sample_rate: u32) -> Self {
        Self {
            master_sync: FrameSync::new(frame_rate, sample_rate),
            slave_syncs: Vec::new(),
            is_synced: false,
        }
    }

    pub fn add_slave(&mut self, slave: FrameSync) -> usize {
        let index = self.slave_syncs.len();
        self.slave_syncs.push(slave);
        index
    }

    pub fn advance_all(&mut self, num_samples: u32) {
        self.master_sync.advance_samples(num_samples);
        for slave in &mut self.slave_syncs {
            slave.advance_samples(num_samples);
        }
    }

    pub fn sync_all(&mut self) {
        let master_frame = self.master_sync.current_frame;
        let master_tc = self.master_sync.get_timecode();

        for slave in &mut self.slave_syncs {
            slave.sync_to_timecode(master_tc);
            slave.measure_drift(master_frame);
        }

        self.is_synced = self.slave_syncs.iter().all(|s| s.is_in_sync());
    }

    pub fn get_all_drifts(&mut self) -> Vec<i64> {
        self.slave_syncs.iter().map(|s| s.drift).collect()
    }

    pub fn all_in_sync(&self) -> bool {
        self.slave_syncs.iter().all(|s| s.is_in_sync())
    }

    pub fn reset_all(&mut self) {
        self.master_sync.reset();
        for slave in &mut self.slave_syncs {
            slave.reset();
        }
        self.is_synced = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_timecode_creation() {
        let tc = Timecode::new(0, 0, 5, 10, 24);
        assert_eq!(tc.seconds, 5);
        assert_eq!(tc.frames, 10);
        assert_eq!(tc.frame_rate, 24);
    }

    #[test]
    fn test_timecode_from_frames() {
        let tc = Timecode::from_frames(120, 24);
        assert_eq!(tc.seconds, 5);
        assert_eq!(tc.frames, 0);
    }

    #[test]
    fn test_timecode_to_frames() {
        let tc = Timecode::new(0, 0, 5, 0, 24);
        assert_eq!(tc.to_frames(), 120);
    }

    #[test]
    fn test_timecode_to_seconds() {
        let tc = Timecode::new(0, 0, 10, 0, 24);
        assert_eq!(tc.to_seconds(), 10.0);
    }

    #[test]
    fn test_timecode_increment() {
        let mut tc = Timecode::new(0, 0, 0, 23, 24);
        tc.increment();
        assert_eq!(tc.seconds, 1);
        assert_eq!(tc.frames, 0);
    }

    #[test]
    fn test_timecode_decrement() {
        let mut tc = Timecode::new(0, 0, 1, 0, 24);
        tc.decrement();
        assert_eq!(tc.seconds, 0);
        assert_eq!(tc.frames, 23);
    }

    #[test]
    fn test_timecode_format() {
        let tc = Timecode::new(1, 30, 45, 12, 24);
        assert_eq!(tc.format(), "01:30:45:12");
    }

    #[test]
    fn test_timecode_is_valid() {
        let tc = Timecode::new(0, 0, 0, 10, 24);
        assert!(tc.is_valid());
    }

    #[test]
    fn test_frame_sync_creation() {
        let fs = FrameSync::new(24, 48000);
        assert_eq!(fs.frame_rate, 24);
        assert_eq!(fs.sample_rate, 48000);
        assert_eq!(fs.current_frame, 0);
    }

    #[test]
    fn test_frame_sync_advance_samples() {
        let mut fs = FrameSync::new(24, 48000);
        fs.advance_samples(48000);
        assert!(fs.current_frame > 0);
    }

    #[test]
    fn test_frame_sync_advance_frames() {
        let mut fs = FrameSync::new(24, 48000);
        fs.advance_frames(24);
        assert_eq!(fs.current_frame, 24);
    }

    #[test]
    fn test_frame_sync_set_frame() {
        let mut fs = FrameSync::new(24, 48000);
        fs.set_frame(100);
        assert_eq!(fs.current_frame, 100);
    }

    #[test]
    fn test_frame_sync_get_timecode() {
        let mut fs = FrameSync::new(24, 48000);
        fs.set_frame(120);
        let tc = fs.get_timecode();
        assert_eq!(tc.seconds, 5);
    }

    #[test]
    fn test_frame_sync_measure_drift() {
        let mut fs = FrameSync::new(24, 48000);
        fs.set_frame(100);
        fs.measure_drift(99);
        assert_eq!(fs.drift, 1);
    }

    #[test]
    fn test_frame_sync_is_in_sync() {
        let mut fs = FrameSync::new(24, 48000);
        fs.drift = 0;
        assert!(fs.is_in_sync());

        fs.drift = 2;
        assert!(!fs.is_in_sync());
    }

    #[test]
    fn test_frame_sync_get_drift_ms() {
        let mut fs = FrameSync::new(24, 48000);
        fs.drift = 24;
        let drift_ms = fs.get_drift_ms();
        assert!(drift_ms > 0.0);
    }

    #[test]
    fn test_sync_controller_creation() {
        let sc = SyncController::new(24, 48000);
        assert_eq!(sc.master_sync.frame_rate, 24);
        assert!(!sc.is_synced);
    }

    #[test]
    fn test_sync_controller_add_slave() {
        let mut sc = SyncController::new(24, 48000);
        let slave = FrameSync::new(24, 48000);
        sc.add_slave(slave);
        assert_eq!(sc.slave_syncs.len(), 1);
    }

    #[test]
    fn test_sync_controller_advance_all() {
        let mut sc = SyncController::new(24, 48000);
        let slave = FrameSync::new(24, 48000);
        sc.add_slave(slave);
        sc.advance_all(1000);
        assert!(sc.master_sync.current_frame > 0);
    }

    #[test]
    fn test_sync_controller_reset_all() {
        let mut sc = SyncController::new(24, 48000);
        sc.master_sync.advance_frames(100);
        sc.reset_all();
        assert_eq!(sc.master_sync.current_frame, 0);
    }
}
