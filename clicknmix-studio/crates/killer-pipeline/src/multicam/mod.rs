//! Multicam editor: manage and switch between multiple camera angles.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CameraId(pub u32);

#[derive(Debug, Clone)]
pub struct Camera {
    pub id: CameraId,
    pub name: String,
    pub angle: String,
    pub frame_offset: i32,
    pub is_active: bool,
}

#[derive(Debug, Clone)]
pub struct CameraSwitch {
    pub frame: u32,
    pub from_camera: CameraId,
    pub to_camera: CameraId,
    pub transition_frames: u32,
}

#[derive(Debug)]
pub struct MulticamEditor {
    cameras: BTreeMap<CameraId, Camera>,
    next_id: u32,
    switches: Vec<CameraSwitch>,
    current_frame: u32,
    sync_tolerance: i32,
}

impl MulticamEditor {
    pub fn new() -> Self {
        MulticamEditor {
            cameras: BTreeMap::new(),
            next_id: 1,
            switches: Vec::new(),
            current_frame: 0,
            sync_tolerance: 2,
        }
    }

    pub fn add_camera(&mut self, name: String, angle: String) -> CameraId {
        let id = CameraId(self.next_id);
        self.next_id += 1;
        self.cameras.insert(
            id,
            Camera {
                id,
                name,
                angle,
                frame_offset: 0,
                is_active: false,
            },
        );
        id
    }

    pub fn get_camera(&self, id: CameraId) -> Option<&Camera> {
        self.cameras.get(&id)
    }

    pub fn get_camera_mut(&mut self, id: CameraId) -> Option<&mut Camera> {
        self.cameras.get_mut(&id)
    }

    pub fn set_camera_offset(&mut self, id: CameraId, offset: i32) -> bool {
        if let Some(camera) = self.cameras.get_mut(&id) {
            camera.frame_offset = offset;
            return true;
        }
        false
    }

    pub fn sync_cameras(&mut self) -> Vec<(CameraId, i32)> {
        let mut adjustments = Vec::new();
        let mut avg_offset = 0i64;
        let camera_count = self.cameras.len() as i64;

        if camera_count == 0 {
            return adjustments;
        }

        for camera in self.cameras.values() {
            avg_offset += camera.frame_offset as i64;
        }
        avg_offset /= camera_count;

        for (id, camera) in self.cameras.iter_mut() {
            let sync_adjustment = camera.frame_offset - avg_offset as i32;
            if sync_adjustment.abs() <= self.sync_tolerance {
                adjustments.push((*id, sync_adjustment));
            }
        }

        adjustments
    }

    pub fn add_switch(&mut self, frame: u32, from: CameraId, to: CameraId, transition: u32) -> bool {
        if !self.cameras.contains_key(&from) || !self.cameras.contains_key(&to) {
            return false;
        }
        self.switches.push(CameraSwitch {
            frame,
            from_camera: from,
            to_camera: to,
            transition_frames: transition,
        });
        self.switches.sort_by_key(|s| s.frame);
        true
    }

    pub fn get_active_camera(&self, frame: u32) -> Option<CameraId> {
        for switch in self.switches.iter().rev() {
            if switch.frame <= frame {
                if frame < switch.frame + switch.transition_frames {
                    return Some(switch.to_camera);
                }
                return Some(switch.to_camera);
            }
        }
        self.cameras.keys().next().copied()
    }

    pub fn list_cameras(&self) -> Vec<(CameraId, String, String)> {
        self.cameras
            .values()
            .map(|c| (c.id, c.name.clone(), c.angle.clone()))
            .collect()
    }

    pub fn get_switches(&self) -> &[CameraSwitch] {
        &self.switches
    }

    pub fn set_sync_tolerance(&mut self, tolerance: i32) {
        self.sync_tolerance = tolerance;
    }

    pub fn advance_frame(&mut self) {
        self.current_frame += 1;
    }

    pub fn set_frame(&mut self, frame: u32) {
        self.current_frame = frame;
    }

    pub fn get_current_frame(&self) -> u32 {
        self.current_frame
    }

    pub fn camera_count(&self) -> usize {
        self.cameras.len()
    }

    pub fn switch_count(&self) -> usize {
        self.switches.len()
    }

    pub fn remove_camera(&mut self, id: CameraId) -> bool {
        self.cameras.remove(&id).is_some()
    }

    pub fn clear_switches(&mut self) {
        self.switches.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_editor() {
        let editor = MulticamEditor::new();
        assert_eq!(editor.camera_count(), 0);
        assert_eq!(editor.switch_count(), 0);
    }

    #[test]
    fn test_add_single_camera() {
        let mut editor = MulticamEditor::new();
        let id = editor.add_camera("Wide".to_string(), "Front".to_string());
        assert_eq!(editor.camera_count(), 1);
        assert_eq!(id, CameraId(1));
    }

    #[test]
    fn test_add_multiple_cameras() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());
        let id3 = editor.add_camera("Top".to_string(), "Overhead".to_string());

        assert_eq!(editor.camera_count(), 3);
        assert_eq!(id1, CameraId(1));
        assert_eq!(id2, CameraId(2));
        assert_eq!(id3, CameraId(3));
    }

    #[test]
    fn test_get_camera() {
        let mut editor = MulticamEditor::new();
        let id = editor.add_camera("Wide".to_string(), "Front".to_string());

        let camera = editor.get_camera(id).unwrap();
        assert_eq!(camera.name, "Wide");
        assert_eq!(camera.angle, "Front");
    }

    #[test]
    fn test_set_camera_offset() {
        let mut editor = MulticamEditor::new();
        let id = editor.add_camera("Wide".to_string(), "Front".to_string());

        let result = editor.set_camera_offset(id, 5);
        assert!(result);
        assert_eq!(editor.get_camera(id).unwrap().frame_offset, 5);
    }

    #[test]
    fn test_set_offset_nonexistent_camera() {
        let mut editor = MulticamEditor::new();
        let result = editor.set_camera_offset(CameraId(99), 5);
        assert!(!result);
    }

    #[test]
    fn test_sync_cameras_no_adjustment_needed() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());

        editor.set_camera_offset(id1, 0);
        editor.set_camera_offset(id2, 0);

        let adjustments = editor.sync_cameras();
        assert_eq!(adjustments.len(), 2);
    }

    #[test]
    fn test_sync_cameras_with_offsets() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());

        editor.set_camera_offset(id1, 0);
        editor.set_camera_offset(id2, 2);

        let adjustments = editor.sync_cameras();
        assert!(adjustments.iter().any(|(id, _)| *id == id1));
    }

    #[test]
    fn test_add_camera_switch() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());

        let result = editor.add_switch(100, id1, id2, 10);
        assert!(result);
        assert_eq!(editor.switch_count(), 1);
    }

    #[test]
    fn test_add_switch_invalid_camera() {
        let mut editor = MulticamEditor::new();
        let id = editor.add_camera("Wide".to_string(), "Front".to_string());

        let result = editor.add_switch(100, id, CameraId(99), 10);
        assert!(!result);
    }

    #[test]
    fn test_get_active_camera_before_switch() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());

        editor.add_switch(100, id1, id2, 10);
        let active = editor.get_active_camera(50);
        assert_eq!(active, Some(id1));
    }

    #[test]
    fn test_get_active_camera_at_switch() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());

        editor.add_switch(100, id1, id2, 10);
        let active = editor.get_active_camera(100);
        assert_eq!(active, Some(id2));
    }

    #[test]
    fn test_get_active_camera_after_switch() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());

        editor.add_switch(100, id1, id2, 10);
        let active = editor.get_active_camera(200);
        assert_eq!(active, Some(id2));
    }

    #[test]
    fn test_multiple_switches() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());
        let id3 = editor.add_camera("Top".to_string(), "Overhead".to_string());

        editor.add_switch(100, id1, id2, 10);
        editor.add_switch(200, id2, id3, 10);

        assert_eq!(editor.get_active_camera(50), Some(id1));
        assert_eq!(editor.get_active_camera(150), Some(id2));
        assert_eq!(editor.get_active_camera(250), Some(id3));
    }

    #[test]
    fn test_list_cameras() {
        let mut editor = MulticamEditor::new();
        editor.add_camera("Wide".to_string(), "Front".to_string());
        editor.add_camera("Close".to_string(), "Side".to_string());

        let cameras = editor.list_cameras();
        assert_eq!(cameras.len(), 2);
        assert_eq!(cameras[0].1, "Wide");
        assert_eq!(cameras[1].1, "Close");
    }

    #[test]
    fn test_set_sync_tolerance() {
        let mut editor = MulticamEditor::new();
        editor.set_sync_tolerance(5);
        assert_eq!(editor.sync_tolerance, 5);
    }

    #[test]
    fn test_frame_tracking() {
        let mut editor = MulticamEditor::new();
        assert_eq!(editor.get_current_frame(), 0);

        editor.advance_frame();
        assert_eq!(editor.get_current_frame(), 1);

        editor.set_frame(100);
        assert_eq!(editor.get_current_frame(), 100);
    }

    #[test]
    fn test_remove_camera() {
        let mut editor = MulticamEditor::new();
        let id = editor.add_camera("Wide".to_string(), "Front".to_string());

        assert_eq!(editor.camera_count(), 1);
        let removed = editor.remove_camera(id);
        assert!(removed);
        assert_eq!(editor.camera_count(), 0);
    }

    #[test]
    fn test_remove_nonexistent_camera() {
        let mut editor = MulticamEditor::new();
        let removed = editor.remove_camera(CameraId(99));
        assert!(!removed);
    }

    #[test]
    fn test_clear_switches() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());

        editor.add_switch(100, id1, id2, 10);
        editor.add_switch(200, id2, id1, 10);

        assert_eq!(editor.switch_count(), 2);
        editor.clear_switches();
        assert_eq!(editor.switch_count(), 0);
    }

    #[test]
    fn test_switches_ordered_by_frame() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());

        editor.add_switch(300, id1, id2, 10);
        editor.add_switch(100, id1, id2, 10);
        editor.add_switch(200, id1, id2, 10);

        let switches = editor.get_switches();
        assert_eq!(switches[0].frame, 100);
        assert_eq!(switches[1].frame, 200);
        assert_eq!(switches[2].frame, 300);
    }

    #[test]
    fn test_camera_id_uniqueness() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Cam1".to_string(), "Angle1".to_string());
        let id2 = editor.add_camera("Cam2".to_string(), "Angle2".to_string());
        let id3 = editor.add_camera("Cam3".to_string(), "Angle3".to_string());

        assert_ne!(id1, id2);
        assert_ne!(id2, id3);
        assert_ne!(id1, id3);
    }

    #[test]
    fn test_sync_with_large_offset() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());

        editor.set_camera_offset(id1, 10);
        editor.set_camera_offset(id2, -10);

        let adjustments = editor.sync_cameras();
        assert!(adjustments.iter().any(|(id, _)| *id == id1 || *id == id2));
    }

    #[test]
    fn test_transition_frames() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());

        editor.add_switch(100, id1, id2, 20);

        let switch = &editor.get_switches()[0];
        assert_eq!(switch.transition_frames, 20);
        assert_eq!(switch.frame, 100);
    }

    #[test]
    fn test_empty_camera_list() {
        let editor = MulticamEditor::new();
        let cameras = editor.list_cameras();
        assert_eq!(cameras.len(), 0);
    }

    #[test]
    fn test_negative_offset() {
        let mut editor = MulticamEditor::new();
        let id = editor.add_camera("Wide".to_string(), "Front".to_string());

        editor.set_camera_offset(id, -5);
        assert_eq!(editor.get_camera(id).unwrap().frame_offset, -5);
    }

    #[test]
    fn test_large_camera_collection() {
        let mut editor = MulticamEditor::new();
        for i in 0..100 {
            editor.add_camera(format!("Camera{}", i), format!("Angle{}", i));
        }
        assert_eq!(editor.camera_count(), 100);
    }

    #[test]
    fn test_active_camera_no_switches() {
        let mut editor = MulticamEditor::new();
        let id = editor.add_camera("Wide".to_string(), "Front".to_string());

        let active = editor.get_active_camera(0);
        assert_eq!(active, Some(id));
    }

    #[test]
    fn test_active_camera_at_frame_zero() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());

        editor.add_switch(0, id1, id2, 10);
        assert_eq!(editor.get_active_camera(0), Some(id2));
    }

    #[test]
    fn test_sync_with_single_camera() {
        let mut editor = MulticamEditor::new();
        let id = editor.add_camera("Wide".to_string(), "Front".to_string());

        editor.set_camera_offset(id, 5);
        let adjustments = editor.sync_cameras();

        assert_eq!(adjustments.len(), 1);
        assert_eq!(adjustments[0].0, id);
    }

    #[test]
    fn test_camera_switch_different_transitions() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());
        let id3 = editor.add_camera("Top".to_string(), "Overhead".to_string());

        editor.add_switch(100, id1, id2, 5);
        editor.add_switch(200, id2, id3, 15);

        let switches = editor.get_switches();
        assert_eq!(switches[0].transition_frames, 5);
        assert_eq!(switches[1].transition_frames, 15);
    }

    #[test]
    fn test_sync_exact_tolerance() {
        let mut editor = MulticamEditor::new();
        let id1 = editor.add_camera("Wide".to_string(), "Front".to_string());
        let id2 = editor.add_camera("Close".to_string(), "Side".to_string());

        editor.set_sync_tolerance(2);
        editor.set_camera_offset(id1, 0);
        editor.set_camera_offset(id2, 2);

        let adjustments = editor.sync_cameras();
        assert_eq!(adjustments.len(), 2);
    }
}
