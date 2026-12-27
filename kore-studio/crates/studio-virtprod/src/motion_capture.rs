//! Motion Capture Processing
//!
//! This module handles mocap data streaming, cleanup, inverse kinematics solving,
//! and character retargeting for virtual production.

use std::collections::VecDeque;

/// Motion capture frame data
#[derive(Debug, Clone)]
pub struct MocapFrame {
    pub frame_id: u32,
    pub timestamp_ms: f32,
    pub joint_positions: Vec<[f32; 3]>,
    pub joint_rotations: Vec<[f32; 4]>, // quaternions
    pub confidence: f32,
    pub tracking_quality: f32,
}

impl MocapFrame {
    /// Create new mocap frame
    pub fn new(frame_id: u32, timestamp_ms: f32, joint_count: usize) -> Self {
        MocapFrame {
            frame_id,
            timestamp_ms,
            joint_positions: vec![[0.0, 0.0, 0.0]; joint_count],
            joint_rotations: vec![[0.0, 0.0, 0.0, 1.0]; joint_count],
            confidence: 1.0,
            tracking_quality: 1.0,
        }
    }

    /// Set joint position
    pub fn set_joint_position(&mut self, joint_index: usize, position: [f32; 3]) {
        if joint_index < self.joint_positions.len() {
            self.joint_positions[joint_index] = position;
        }
    }

    /// Set joint rotation
    pub fn set_joint_rotation(&mut self, joint_index: usize, rotation: [f32; 4]) {
        if joint_index < self.joint_rotations.len() {
            self.joint_rotations[joint_index] = rotation;
        }
    }

    /// Get total movement this frame
    pub fn get_total_movement(&self) -> f32 {
        if self.joint_positions.len() < 2 {
            return 0.0;
        }

        let mut movement = 0.0;
        for i in 0..self.joint_positions.len() - 1 {
            let p1 = self.joint_positions[i];
            let p2 = self.joint_positions[i + 1];
            let dx = p1[0] - p2[0];
            let dy = p1[1] - p2[1];
            let dz = p1[2] - p2[2];
            movement += (dx * dx + dy * dy + dz * dz).sqrt();
        }
        movement
    }

    /// Check if frame is valid
    pub fn is_valid(&self) -> bool {
        self.confidence > 0.5 && self.tracking_quality > 0.5
    }
}

/// Mocap data stream
pub struct MocapStream {
    pub stream_id: String,
    pub frame_rate: f32,
    pub joint_names: Vec<String>,
    pub frame_buffer: VecDeque<MocapFrame>,
    pub max_buffer_size: usize,
    pub is_recording: bool,
}

impl MocapStream {
    /// Create new mocap stream
    pub fn new(stream_id: String, frame_rate: f32, joint_names: Vec<String>) -> Self {
        MocapStream {
            stream_id,
            frame_rate,
            joint_names,
            frame_buffer: VecDeque::new(),
            max_buffer_size: 300, // ~5 seconds at 60fps
            is_recording: false,
        }
    }

    /// Start recording
    pub fn start_recording(&mut self) {
        self.is_recording = true;
        self.frame_buffer.clear();
    }

    /// Stop recording
    pub fn stop_recording(&mut self) {
        self.is_recording = false;
    }

    /// Add frame to stream
    pub fn add_frame(&mut self, frame: MocapFrame) {
        if self.is_recording {
            self.frame_buffer.push_back(frame);
            if self.frame_buffer.len() > self.max_buffer_size {
                self.frame_buffer.pop_front();
            }
        }
    }

    /// Get latest frame
    pub fn get_latest_frame(&self) -> Option<&MocapFrame> {
        self.frame_buffer.back()
    }

    /// Get frame by index
    pub fn get_frame(&self, index: usize) -> Option<&MocapFrame> {
        if index < self.frame_buffer.len() {
            self.frame_buffer.get(index)
        } else {
            None
        }
    }

    /// Get buffer size
    pub fn buffer_size(&self) -> usize {
        self.frame_buffer.len()
    }

    /// Get frame time
    pub fn get_frame_time_ms(&self) -> f32 {
        1000.0 / self.frame_rate
    }

    /// Export frame range
    pub fn export_range(&self, start: usize, end: usize) -> Vec<MocapFrame> {
        let mut result = Vec::new();
        for i in start..end.min(self.frame_buffer.len()) {
            if let Some(frame) = self.frame_buffer.get(i) {
                result.push(frame.clone());
            }
        }
        result
    }
}

/// Mocap data cleanup processor
pub struct MocapCleaner {
    pub cleaner_id: String,
    pub remove_jitter: bool,
    pub remove_drift: bool,
    pub interpolate_gaps: bool,
    pub smoothing_factor: f32,
}

impl MocapCleaner {
    /// Create new mocap cleaner
    pub fn new(cleaner_id: String) -> Self {
        MocapCleaner {
            cleaner_id,
            remove_jitter: true,
            remove_drift: true,
            interpolate_gaps: true,
            smoothing_factor: 0.3,
        }
    }

    /// Clean frame
    pub fn clean_frame(&self, frame: &MocapFrame) -> MocapFrame {
        let mut cleaned = frame.clone();

        if self.remove_jitter {
            cleaned = self.remove_jitter_internal(cleaned);
        }

        if self.remove_drift {
            cleaned = self.remove_drift_internal(cleaned);
        }

        cleaned
    }

    /// Clean frame sequence
    pub fn clean_sequence(&self, frames: &[MocapFrame]) -> Vec<MocapFrame> {
        let mut cleaned = Vec::new();

        for frame in frames {
            let mut clean_frame = self.clean_frame(frame);

            if self.interpolate_gaps && !cleaned.is_empty() {
                let prev = &cleaned[cleaned.len() - 1];
                if (frame.timestamp_ms - prev.timestamp_ms).abs() > 20.0 {
                    // Gap detected, interpolate
                    let interpolated = self.interpolate_frames(prev, frame, 0.5);
                    cleaned.push(interpolated);
                }
            }

            cleaned.push(clean_frame);
        }

        cleaned
    }

    fn remove_jitter_internal(&self, mut frame: MocapFrame) -> MocapFrame {
        // Apply smoothing to positions
        for pos in &mut frame.joint_positions {
            pos[0] = (pos[0] * (1.0 - self.smoothing_factor)).round() / 1000.0 * 1000.0;
            pos[1] = (pos[1] * (1.0 - self.smoothing_factor)).round() / 1000.0 * 1000.0;
            pos[2] = (pos[2] * (1.0 - self.smoothing_factor)).round() / 1000.0 * 1000.0;
        }
        frame
    }

    fn remove_drift_internal(&self, mut frame: MocapFrame) -> MocapFrame {
        // Apply small correction to remove accumulated drift
        for pos in &mut frame.joint_positions {
            pos[1] *= 0.9999; // Slight vertical correction
        }
        frame
    }

    fn interpolate_frames(&self, frame1: &MocapFrame, frame2: &MocapFrame, t: f32) -> MocapFrame {
        let mut interpolated = MocapFrame::new(
            frame1.frame_id,
            frame1.timestamp_ms + (frame2.timestamp_ms - frame1.timestamp_ms) * t,
            frame1.joint_positions.len(),
        );

        for i in 0..frame1.joint_positions.len() {
            let p1 = frame1.joint_positions[i];
            let p2 = frame2.joint_positions[i];
            interpolated.joint_positions[i] = [
                p1[0] + (p2[0] - p1[0]) * t,
                p1[1] + (p2[1] - p1[1]) * t,
                p1[2] + (p2[2] - p1[2]) * t,
            ];
        }

        interpolated
    }
}

/// Inverse kinematics solver
pub struct IKSolver {
    pub solver_id: String,
    pub max_iterations: u32,
    pub tolerance: f32,
    pub chain_length: usize,
}

impl IKSolver {
    /// Create new IK solver
    pub fn new(solver_id: String, chain_length: usize) -> Self {
        IKSolver {
            solver_id,
            max_iterations: 10,
            tolerance: 0.01,
            chain_length,
        }
    }

    /// Solve IK for target position
    pub fn solve(&self, positions: &[[f32; 3]], target: [f32; 3]) -> Vec<[f32; 3]> {
        let mut result = positions.to_vec();

        for _iter in 0..self.max_iterations {
            // Simplified IK: move last joint toward target
            if !result.is_empty() {
                let current = result[result.len() - 1];
                let dx = target[0] - current[0];
                let dy = target[1] - current[1];
                let dz = target[2] - current[2];
                let dist_sq = dx * dx + dy * dy + dz * dz;

                if dist_sq < self.tolerance * self.tolerance {
                    break;
                }

                result[result.len() - 1] = [
                    current[0] + dx * 0.1,
                    current[1] + dy * 0.1,
                    current[2] + dz * 0.1,
                ];
            }
        }

        result
    }

    /// Check if solution converged
    pub fn check_convergence(&self, current: &[[f32; 3]], target: [f32; 3]) -> bool {
        if let Some(end_effector) = current.last() {
            let dx = target[0] - end_effector[0];
            let dy = target[1] - end_effector[1];
            let dz = target[2] - end_effector[2];
            let dist_sq = dx * dx + dy * dy + dz * dz;
            dist_sq < self.tolerance * self.tolerance
        } else {
            false
        }
    }
}

/// Character retargeting
pub struct Retargeter {
    pub retargeter_id: String,
    pub source_skeleton_joints: usize,
    pub target_skeleton_joints: usize,
    pub scale_factor: f32,
    pub joint_mapping: Vec<Option<usize>>,
}

impl Retargeter {
    /// Create new retargeter
    pub fn new(
        retargeter_id: String,
        source_joints: usize,
        target_joints: usize,
    ) -> Self {
        Retargeter {
            retargeter_id,
            source_skeleton_joints: source_joints,
            target_skeleton_joints: target_joints,
            scale_factor: 1.0,
            joint_mapping: vec![None; target_joints],
        }
    }

    /// Set joint mapping
    pub fn map_joint(&mut self, target_joint: usize, source_joint: Option<usize>) {
        if target_joint < self.joint_mapping.len() {
            self.joint_mapping[target_joint] = source_joint;
        }
    }

    /// Retarget frame
    pub fn retarget(&self, source_frame: &MocapFrame) -> MocapFrame {
        let mut target_frame = MocapFrame::new(
            source_frame.frame_id,
            source_frame.timestamp_ms,
            self.target_skeleton_joints,
        );

        for (target_idx, source_idx_opt) in self.joint_mapping.iter().enumerate() {
            if let Some(source_idx) = source_idx_opt {
                if *source_idx < source_frame.joint_positions.len() {
                    let source_pos = source_frame.joint_positions[*source_idx];
                    target_frame.joint_positions[target_idx] = [
                        source_pos[0] * self.scale_factor,
                        source_pos[1] * self.scale_factor,
                        source_pos[2] * self.scale_factor,
                    ];
                }

                if *source_idx < source_frame.joint_rotations.len() {
                    target_frame.joint_rotations[target_idx] = source_frame.joint_rotations[*source_idx];
                }
            }
        }

        target_frame.confidence = source_frame.confidence;
        target_frame.tracking_quality = source_frame.tracking_quality;
        target_frame
    }

    /// Retarget frame sequence
    pub fn retarget_sequence(&self, frames: &[MocapFrame]) -> Vec<MocapFrame> {
        frames.iter().map(|f| self.retarget(f)).collect()
    }
}

/// Process mocap data
pub fn process(
    stream: &MocapStream,
    cleaner: &MocapCleaner,
) -> Vec<MocapFrame> {
    let frames: Vec<MocapFrame> = stream.frame_buffer.iter().cloned().collect();
    cleaner.clean_sequence(&frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mocap_frame_creation() {
        let frame = MocapFrame::new(0, 0.0, 10);
        assert_eq!(frame.frame_id, 0);
        assert_eq!(frame.joint_positions.len(), 10);
    }

    #[test]
    fn test_mocap_frame_set_position() {
        let mut frame = MocapFrame::new(0, 0.0, 10);
        frame.set_joint_position(0, [1.0, 2.0, 3.0]);
        assert_eq!(frame.joint_positions[0], [1.0, 2.0, 3.0]);
    }

    #[test]
    fn test_mocap_frame_set_rotation() {
        let mut frame = MocapFrame::new(0, 0.0, 10);
        frame.set_joint_rotation(0, [0.0, 0.0, 0.707, 0.707]);
        assert_eq!(frame.joint_rotations[0], [0.0, 0.0, 0.707, 0.707]);
    }

    #[test]
    fn test_mocap_frame_is_valid() {
        let frame = MocapFrame::new(0, 0.0, 10);
        assert!(frame.is_valid());
    }

    #[test]
    fn test_mocap_frame_is_invalid_low_confidence() {
        let mut frame = MocapFrame::new(0, 0.0, 10);
        frame.confidence = 0.3;
        assert!(!frame.is_valid());
    }

    #[test]
    fn test_mocap_frame_total_movement() {
        let mut frame = MocapFrame::new(0, 0.0, 2);
        frame.set_joint_position(0, [0.0, 0.0, 0.0]);
        frame.set_joint_position(1, [1.0, 0.0, 0.0]);
        let movement = frame.get_total_movement();
        assert!(movement > 0.0);
    }

    #[test]
    fn test_mocap_stream_creation() {
        let stream = MocapStream::new(
            "stream_1".to_string(),
            60.0,
            vec!["hip".to_string(), "chest".to_string()],
        );
        assert_eq!(stream.stream_id, "stream_1");
        assert_eq!(stream.joint_names.len(), 2);
    }

    #[test]
    fn test_mocap_stream_start_recording() {
        let mut stream = MocapStream::new(
            "stream_1".to_string(),
            60.0,
            vec!["hip".to_string()],
        );
        stream.start_recording();
        assert!(stream.is_recording);
    }

    #[test]
    fn test_mocap_stream_stop_recording() {
        let mut stream = MocapStream::new(
            "stream_1".to_string(),
            60.0,
            vec!["hip".to_string()],
        );
        stream.start_recording();
        stream.stop_recording();
        assert!(!stream.is_recording);
    }

    #[test]
    fn test_mocap_stream_add_frame() {
        let mut stream = MocapStream::new(
            "stream_1".to_string(),
            60.0,
            vec!["hip".to_string()],
        );
        stream.start_recording();
        let frame = MocapFrame::new(0, 0.0, 1);
        stream.add_frame(frame);
        assert_eq!(stream.buffer_size(), 1);
    }

    #[test]
    fn test_mocap_stream_get_latest_frame() {
        let mut stream = MocapStream::new(
            "stream_1".to_string(),
            60.0,
            vec!["hip".to_string()],
        );
        stream.start_recording();
        let frame = MocapFrame::new(0, 0.0, 1);
        stream.add_frame(frame);
        assert!(stream.get_latest_frame().is_some());
    }

    #[test]
    fn test_mocap_stream_get_frame_time() {
        let stream = MocapStream::new(
            "stream_1".to_string(),
            60.0,
            vec!["hip".to_string()],
        );
        let frame_time = stream.get_frame_time_ms();
        assert!((frame_time - 16.67).abs() < 0.1);
    }

    #[test]
    fn test_mocap_stream_export_range() {
        let mut stream = MocapStream::new(
            "stream_1".to_string(),
            60.0,
            vec!["hip".to_string()],
        );
        stream.start_recording();
        for i in 0..5 {
            stream.add_frame(MocapFrame::new(i, (i as f32) * 16.67, 1));
        }
        let exported = stream.export_range(1, 3);
        assert_eq!(exported.len(), 2);
    }

    #[test]
    fn test_mocap_cleaner_creation() {
        let cleaner = MocapCleaner::new("cleaner_1".to_string());
        assert_eq!(cleaner.cleaner_id, "cleaner_1");
        assert!(cleaner.remove_jitter);
    }

    #[test]
    fn test_mocap_cleaner_clean_frame() {
        let cleaner = MocapCleaner::new("cleaner_1".to_string());
        let frame = MocapFrame::new(0, 0.0, 1);
        let cleaned = cleaner.clean_frame(&frame);
        assert_eq!(cleaned.frame_id, 0);
    }

    #[test]
    fn test_mocap_cleaner_clean_sequence() {
        let cleaner = MocapCleaner::new("cleaner_1".to_string());
        let frames = vec![
            MocapFrame::new(0, 0.0, 1),
            MocapFrame::new(1, 16.67, 1),
        ];
        let cleaned = cleaner.clean_sequence(&frames);
        assert!(cleaned.len() >= frames.len());
    }

    #[test]
    fn test_ik_solver_creation() {
        let solver = IKSolver::new("ik_1".to_string(), 3);
        assert_eq!(solver.solver_id, "ik_1");
        assert_eq!(solver.chain_length, 3);
    }

    #[test]
    fn test_ik_solver_solve() {
        let solver = IKSolver::new("ik_1".to_string(), 3);
        let positions = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]];
        let result = solver.solve(&positions, [3.0, 0.0, 0.0]);
        assert_eq!(result.len(), 3);
    }

    #[test]
    fn test_ik_solver_convergence() {
        let solver = IKSolver::new("ik_1".to_string(), 2);
        let positions = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
        let converged = solver.check_convergence(&positions, [1.1, 0.0, 0.0]);
        assert!(converged);
    }

    #[test]
    fn test_retargeter_creation() {
        let retargeter = Retargeter::new("retarget_1".to_string(), 10, 10);
        assert_eq!(retargeter.source_skeleton_joints, 10);
        assert_eq!(retargeter.target_skeleton_joints, 10);
    }

    #[test]
    fn test_retargeter_map_joint() {
        let mut retargeter = Retargeter::new("retarget_1".to_string(), 10, 10);
        retargeter.map_joint(0, Some(0));
        assert_eq!(retargeter.joint_mapping[0], Some(0));
    }

    #[test]
    fn test_retargeter_retarget_frame() {
        let mut retargeter = Retargeter::new("retarget_1".to_string(), 2, 2);
        retargeter.map_joint(0, Some(0));
        retargeter.map_joint(1, Some(1));

        let mut source = MocapFrame::new(0, 0.0, 2);
        source.set_joint_position(0, [1.0, 2.0, 3.0]);
        source.set_joint_position(1, [4.0, 5.0, 6.0]);

        let target = retargeter.retarget(&source);
        assert_eq!(target.joint_positions.len(), 2);
    }

    #[test]
    fn test_retargeter_scale_factor() {
        let mut retargeter = Retargeter::new("retarget_1".to_string(), 2, 2);
        retargeter.scale_factor = 2.0;
        retargeter.map_joint(0, Some(0));

        let mut source = MocapFrame::new(0, 0.0, 1);
        source.set_joint_position(0, [1.0, 2.0, 3.0]);

        let target = retargeter.retarget(&source);
        assert_eq!(target.joint_positions[0], [2.0, 4.0, 6.0]);
    }

    #[test]
    fn test_retargeter_retarget_sequence() {
        let mut retargeter = Retargeter::new("retarget_1".to_string(), 1, 1);
        retargeter.map_joint(0, Some(0));

        let frames = vec![
            MocapFrame::new(0, 0.0, 1),
            MocapFrame::new(1, 16.67, 1),
        ];

        let retargeted = retargeter.retarget_sequence(&frames);
        assert_eq!(retargeted.len(), 2);
    }

    #[test]
    fn test_process_mocap_data() {
        let mut stream = MocapStream::new(
            "stream_1".to_string(),
            60.0,
            vec!["hip".to_string()],
        );
        stream.start_recording();
        stream.add_frame(MocapFrame::new(0, 0.0, 1));
        stream.add_frame(MocapFrame::new(1, 16.67, 1));

        let cleaner = MocapCleaner::new("cleaner_1".to_string());
        let processed = process(&stream, &cleaner);
        assert!(processed.len() > 0);
    }
}
