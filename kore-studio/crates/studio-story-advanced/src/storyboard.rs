use std::collections::HashMap;

/// Individual storyboard frame
#[derive(Clone, Debug)]
pub struct StoryboardFrame {
    pub frame_id: String,
    pub sequence: u32,
    pub description: String,
    pub timing_seconds: f32,
    pub camera_direction: String,
    pub notes: String,
}

impl StoryboardFrame {
    pub fn new(frame_id: String, sequence: u32, description: String) -> Self {
        Self {
            frame_id,
            sequence,
            description,
            timing_seconds: 0.0,
            camera_direction: String::new(),
            notes: String::new(),
        }
    }

    pub fn with_timing(mut self, seconds: f32) -> Self {
        self.timing_seconds = seconds;
        self
    }

    pub fn with_camera_direction(mut self, direction: String) -> Self {
        self.camera_direction = direction;
        self
    }

    pub fn with_notes(mut self, notes: String) -> Self {
        self.notes = notes;
        self
    }
}

/// Grid layout for frame display
#[derive(Clone, Debug)]
pub struct FrameGrid {
    pub grid_id: String,
    pub columns: u32,
    pub rows: u32,
    pub frames: Vec<StoryboardFrame>,
}

impl FrameGrid {
    pub fn new(grid_id: String, columns: u32, rows: u32) -> Self {
        Self {
            grid_id,
            columns,
            rows,
            frames: Vec::new(),
        }
    }

    pub fn add_frame(&mut self, frame: StoryboardFrame) -> bool {
        let capacity = self.columns as usize * self.rows as usize;
        if self.frames.len() < capacity {
            self.frames.push(frame);
            true
        } else {
            false
        }
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn capacity(&self) -> usize {
        (self.columns * self.rows) as usize
    }

    pub fn is_full(&self) -> bool {
        self.frame_count() >= self.capacity()
    }

    pub fn get_frame(&self, index: usize) -> Option<&StoryboardFrame> {
        self.frames.get(index)
    }

    pub fn total_duration(&self) -> f32 {
        self.frames.iter().map(|f| f.timing_seconds).sum()
    }
}

impl Default for FrameGrid {
    fn default() -> Self {
        Self::new("default".to_string(), 3, 3)
    }
}

/// Complete storyboard for a sequence
pub struct Storyboard {
    pub storyboard_id: String,
    pub sequence_name: String,
    pub grids: Vec<FrameGrid>,
    pub metadata: HashMap<String, String>,
}

impl Storyboard {
    pub fn new(storyboard_id: String, sequence_name: String) -> Self {
        Self {
            storyboard_id,
            sequence_name,
            grids: Vec::new(),
            metadata: HashMap::new(),
        }
    }

    pub fn add_grid(&mut self, grid: FrameGrid) {
        self.grids.push(grid);
    }

    pub fn add_metadata(&mut self, key: String, value: String) {
        self.metadata.insert(key, value);
    }

    pub fn total_frames(&self) -> usize {
        self.grids.iter().map(|g| g.frame_count()).sum()
    }

    pub fn total_duration(&self) -> f32 {
        self.grids.iter().map(|g| g.total_duration()).sum()
    }

    pub fn get_all_frames(&self) -> Vec<&StoryboardFrame> {
        self.grids
            .iter()
            .flat_map(|g| &g.frames)
            .collect()
    }

    pub fn grid_count(&self) -> usize {
        self.grids.len()
    }

    pub fn get_frames_by_timing_range(&self, min_seconds: f32, max_seconds: f32) -> Vec<&StoryboardFrame> {
        self.get_all_frames()
            .into_iter()
            .filter(|f| f.timing_seconds >= min_seconds && f.timing_seconds <= max_seconds)
            .collect()
    }
}

impl Default for Storyboard {
    fn default() -> Self {
        Self::new("default".to_string(), "Sequence".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_storyboard_frame_creation() {
        let frame = StoryboardFrame::new("f001".to_string(), 1, "Opening shot".to_string());
        assert_eq!(frame.frame_id, "f001");
        assert_eq!(frame.sequence, 1);
        assert_eq!(frame.description, "Opening shot");
        assert_eq!(frame.timing_seconds, 0.0);
    }

    #[test]
    fn test_storyboard_frame_with_timing() {
        let frame =
            StoryboardFrame::new("f001".to_string(), 1, "Shot".to_string()).with_timing(5.0);
        assert_eq!(frame.timing_seconds, 5.0);
    }

    #[test]
    fn test_storyboard_frame_with_camera_direction() {
        let frame = StoryboardFrame::new("f001".to_string(), 1, "Shot".to_string())
            .with_camera_direction("Pan right".to_string());
        assert_eq!(frame.camera_direction, "Pan right");
    }

    #[test]
    fn test_storyboard_frame_with_notes() {
        let frame = StoryboardFrame::new("f001".to_string(), 1, "Shot".to_string())
            .with_notes("Add music here".to_string());
        assert_eq!(frame.notes, "Add music here");
    }

    #[test]
    fn test_frame_grid_creation() {
        let grid = FrameGrid::new("g01".to_string(), 3, 3);
        assert_eq!(grid.grid_id, "g01");
        assert_eq!(grid.columns, 3);
        assert_eq!(grid.rows, 3);
        assert_eq!(grid.frame_count(), 0);
        assert_eq!(grid.capacity(), 9);
    }

    #[test]
    fn test_frame_grid_add_frame() {
        let mut grid = FrameGrid::new("g01".to_string(), 2, 2);
        let frame = StoryboardFrame::new("f001".to_string(), 1, "Shot".to_string());
        assert!(grid.add_frame(frame));
        assert_eq!(grid.frame_count(), 1);
    }

    #[test]
    fn test_frame_grid_add_frame_full() {
        let mut grid = FrameGrid::new("g01".to_string(), 1, 1);
        let frame1 = StoryboardFrame::new("f001".to_string(), 1, "Shot".to_string());
        assert!(grid.add_frame(frame1));
        let frame2 = StoryboardFrame::new("f002".to_string(), 2, "Shot".to_string());
        assert!(!grid.add_frame(frame2));
    }

    #[test]
    fn test_frame_grid_is_full() {
        let mut grid = FrameGrid::new("g01".to_string(), 1, 1);
        assert!(!grid.is_full());
        let frame = StoryboardFrame::new("f001".to_string(), 1, "Shot".to_string());
        grid.add_frame(frame);
        assert!(grid.is_full());
    }

    #[test]
    fn test_frame_grid_get_frame() {
        let mut grid = FrameGrid::new("g01".to_string(), 2, 2);
        let frame = StoryboardFrame::new("f001".to_string(), 1, "Shot".to_string());
        grid.add_frame(frame);
        let retrieved = grid.get_frame(0);
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().frame_id, "f001");
    }

    #[test]
    fn test_frame_grid_total_duration() {
        let mut grid = FrameGrid::new("g01".to_string(), 2, 2);
        grid.add_frame(StoryboardFrame::new("f001".to_string(), 1, "Shot".to_string()).with_timing(3.0));
        grid.add_frame(StoryboardFrame::new("f002".to_string(), 2, "Shot".to_string()).with_timing(2.0));
        assert_eq!(grid.total_duration(), 5.0);
    }

    #[test]
    fn test_frame_grid_default() {
        let grid = FrameGrid::default();
        assert_eq!(grid.columns, 3);
        assert_eq!(grid.rows, 3);
        assert_eq!(grid.capacity(), 9);
    }

    #[test]
    fn test_storyboard_creation() {
        let sb = Storyboard::new("sb01".to_string(), "Opening Sequence".to_string());
        assert_eq!(sb.storyboard_id, "sb01");
        assert_eq!(sb.sequence_name, "Opening Sequence");
        assert_eq!(sb.grid_count(), 0);
    }

    #[test]
    fn test_storyboard_default() {
        let sb = Storyboard::default();
        assert_eq!(sb.storyboard_id, "default");
    }

    #[test]
    fn test_storyboard_add_grid() {
        let mut sb = Storyboard::new("sb01".to_string(), "Sequence".to_string());
        let grid = FrameGrid::new("g01".to_string(), 3, 3);
        sb.add_grid(grid);
        assert_eq!(sb.grid_count(), 1);
    }

    #[test]
    fn test_storyboard_add_metadata() {
        let mut sb = Storyboard::new("sb01".to_string(), "Sequence".to_string());
        sb.add_metadata("director".to_string(), "Jane Doe".to_string());
        assert_eq!(sb.metadata.get("director"), Some(&"Jane Doe".to_string()));
    }

    #[test]
    fn test_storyboard_total_frames() {
        let mut sb = Storyboard::new("sb01".to_string(), "Sequence".to_string());
        let mut grid = FrameGrid::new("g01".to_string(), 2, 2);
        grid.add_frame(StoryboardFrame::new("f001".to_string(), 1, "Shot".to_string()));
        grid.add_frame(StoryboardFrame::new("f002".to_string(), 2, "Shot".to_string()));
        sb.add_grid(grid);
        assert_eq!(sb.total_frames(), 2);
    }

    #[test]
    fn test_storyboard_total_duration() {
        let mut sb = Storyboard::new("sb01".to_string(), "Sequence".to_string());
        let mut grid = FrameGrid::new("g01".to_string(), 2, 2);
        grid.add_frame(StoryboardFrame::new("f001".to_string(), 1, "Shot".to_string()).with_timing(2.5));
        grid.add_frame(StoryboardFrame::new("f002".to_string(), 2, "Shot".to_string()).with_timing(3.5));
        sb.add_grid(grid);
        assert_eq!(sb.total_duration(), 6.0);
    }

    #[test]
    fn test_storyboard_get_all_frames() {
        let mut sb = Storyboard::new("sb01".to_string(), "Sequence".to_string());
        let mut grid = FrameGrid::new("g01".to_string(), 2, 2);
        grid.add_frame(StoryboardFrame::new("f001".to_string(), 1, "Shot".to_string()));
        sb.add_grid(grid);
        let frames = sb.get_all_frames();
        assert_eq!(frames.len(), 1);
    }

    #[test]
    fn test_storyboard_get_frames_by_timing_range() {
        let mut sb = Storyboard::new("sb01".to_string(), "Sequence".to_string());
        let mut grid = FrameGrid::new("g01".to_string(), 3, 3);
        grid.add_frame(StoryboardFrame::new("f001".to_string(), 1, "Shot".to_string()).with_timing(1.0));
        grid.add_frame(StoryboardFrame::new("f002".to_string(), 2, "Shot".to_string()).with_timing(5.0));
        grid.add_frame(StoryboardFrame::new("f003".to_string(), 3, "Shot".to_string()).with_timing(10.0));
        sb.add_grid(grid);
        let frames = sb.get_frames_by_timing_range(2.0, 8.0);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].frame_id, "f002");
    }
}
