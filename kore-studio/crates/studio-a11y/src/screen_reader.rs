//! Screen reader support with announcements and live regions.

use crate::{A11yError, Result};
use std::collections::VecDeque;

/// Announcement priority level for screen readers
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnnouncementLevel {
    /// Polite: waits for silence before announcing
    Polite,
    /// Assertive: interrupts current speech
    Assertive,
    /// Alert: highest priority, interrupts immediately
    Alert,
}

/// An announcement to be read by screen readers
#[derive(Debug, Clone, PartialEq)]
pub struct Announcement {
    pub text: String,
    pub level: AnnouncementLevel,
    pub id: Option<String>,
}

impl Announcement {
    /// Create a new polite announcement
    pub fn polite(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            level: AnnouncementLevel::Polite,
            id: None,
        }
    }

    /// Create a new assertive announcement
    pub fn assertive(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            level: AnnouncementLevel::Assertive,
            id: None,
        }
    }

    /// Create a new alert announcement
    pub fn alert(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            level: AnnouncementLevel::Alert,
            id: None,
        }
    }

    /// Set an ID for the announcement
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }
}

/// Screen reader manager for announcements and live regions
pub struct ScreenReaderManager {
    announcements: VecDeque<Announcement>,
    live_regions: Vec<LiveRegion>,
    max_queue_size: usize,
}

struct LiveRegion {
    id: String,
    content: String,
    politeness: AnnouncementLevel,
}

impl ScreenReaderManager {
    /// Create a new screen reader manager
    pub fn new() -> Self {
        Self {
            announcements: VecDeque::new(),
            live_regions: Vec::new(),
            max_queue_size: 100,
        }
    }

    /// Create with a custom maximum queue size
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            announcements: VecDeque::with_capacity(capacity),
            live_regions: Vec::new(),
            max_queue_size: capacity,
        }
    }

    /// Announce something to screen readers
    pub fn announce(&mut self, announcement: Announcement) -> Result<()> {
        if self.announcements.len() >= self.max_queue_size {
            return Err(A11yError::Invalid(
                "announcement queue is full".to_string(),
            ));
        }

        self.announcements.push_back(announcement);
        Ok(())
    }

    /// Get the next announcement from the queue
    pub fn next_announcement(&mut self) -> Result<Announcement> {
        self.announcements
            .pop_front()
            .ok_or(A11yError::EmptyAnnouncementQueue)
    }

    /// Peek at the next announcement without removing it
    pub fn peek_announcement(&self) -> Option<&Announcement> {
        self.announcements.front()
    }

    /// Get the number of pending announcements
    pub fn announcement_count(&self) -> usize {
        self.announcements.len()
    }

    /// Clear all pending announcements
    pub fn clear_announcements(&mut self) {
        self.announcements.clear();
    }

    /// Create or update a live region
    pub fn set_live_region(
        &mut self,
        id: impl Into<String>,
        content: impl Into<String>,
        politeness: AnnouncementLevel,
    ) {
        let id = id.into();
        let content = content.into();

        // Check if region exists
        if let Some(region) = self.live_regions.iter_mut().find(|r| r.id == id) {
            region.content = content;
            region.politeness = politeness;
        } else {
            self.live_regions.push(LiveRegion {
                id,
                content,
                politeness,
            });
        }
    }

    /// Get a live region by ID
    pub fn get_live_region(&self, id: &str) -> Option<&str> {
        self.live_regions
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.content.as_str())
    }

    /// Remove a live region by ID
    pub fn remove_live_region(&mut self, id: &str) {
        self.live_regions.retain(|r| r.id != id);
    }

    /// Get the number of active live regions
    pub fn live_region_count(&self) -> usize {
        self.live_regions.len()
    }

    /// Clear all live regions
    pub fn clear_live_regions(&mut self) {
        self.live_regions.clear();
    }

    /// Validate that text is suitable for screen readers
    pub fn validate_text(text: &str) -> Result<()> {
        if text.is_empty() {
            return Err(A11yError::Invalid("text cannot be empty".to_string()));
        }

        if text.len() > 1000 {
            return Err(A11yError::Invalid(
                "text is too long for screen reader".to_string(),
            ));
        }

        Ok(())
    }

    /// Create descriptive text for an element
    pub fn create_description(element_type: &str, attributes: &str) -> String {
        format!("{}: {}", element_type, attributes)
    }

    /// Create label text for an element
    pub fn create_label(label: &str, required: bool) -> String {
        if required {
            format!("{} (required)", label)
        } else {
            label.to_string()
        }
    }

    /// Create error announcement
    pub fn create_error_announcement(field_name: &str, error_message: &str) -> Announcement {
        Announcement::alert(format!("Error in {}: {}", field_name, error_message))
    }

    /// Create success announcement
    pub fn create_success_announcement(message: &str) -> Announcement {
        Announcement::polite(message.to_string())
    }
}

impl Default for ScreenReaderManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_announcement_polite_creation() {
        let ann = Announcement::polite("Test message");
        assert_eq!(ann.text, "Test message");
        assert_eq!(ann.level, AnnouncementLevel::Polite);
        assert_eq!(ann.id, None);
    }

    #[test]
    fn test_announcement_assertive_creation() {
        let ann = Announcement::assertive("Test message");
        assert_eq!(ann.level, AnnouncementLevel::Assertive);
    }

    #[test]
    fn test_announcement_alert_creation() {
        let ann = Announcement::alert("Test message");
        assert_eq!(ann.level, AnnouncementLevel::Alert);
    }

    #[test]
    fn test_announcement_with_id() {
        let ann = Announcement::polite("Test").with_id("ann-1");
        assert_eq!(ann.id, Some("ann-1".to_string()));
    }

    #[test]
    fn test_screen_reader_manager_creation() {
        let mgr = ScreenReaderManager::new();
        assert_eq!(mgr.announcement_count(), 0);
    }

    #[test]
    fn test_announce_single() {
        let mut mgr = ScreenReaderManager::new();
        let ann = Announcement::polite("Hello");
        mgr.announce(ann).unwrap();
        assert_eq!(mgr.announcement_count(), 1);
    }

    #[test]
    fn test_announce_multiple() {
        let mut mgr = ScreenReaderManager::new();
        mgr.announce(Announcement::polite("First")).unwrap();
        mgr.announce(Announcement::polite("Second")).unwrap();
        mgr.announce(Announcement::polite("Third")).unwrap();
        assert_eq!(mgr.announcement_count(), 3);
    }

    #[test]
    fn test_next_announcement() {
        let mut mgr = ScreenReaderManager::new();
        mgr.announce(Announcement::polite("Test")).unwrap();
        let ann = mgr.next_announcement().unwrap();
        assert_eq!(ann.text, "Test");
        assert_eq!(mgr.announcement_count(), 0);
    }

    #[test]
    fn test_next_announcement_empty() {
        let mut mgr = ScreenReaderManager::new();
        assert!(mgr.next_announcement().is_err());
    }

    #[test]
    fn test_peek_announcement() {
        let mut mgr = ScreenReaderManager::new();
        mgr.announce(Announcement::polite("Test")).unwrap();
        let peeked = mgr.peek_announcement();
        assert!(peeked.is_some());
        assert_eq!(peeked.unwrap().text, "Test");
        assert_eq!(mgr.announcement_count(), 1);
    }

    #[test]
    fn test_peek_announcement_empty() {
        let mgr = ScreenReaderManager::new();
        assert!(mgr.peek_announcement().is_none());
    }

    #[test]
    fn test_fifo_ordering() {
        let mut mgr = ScreenReaderManager::new();
        mgr.announce(Announcement::polite("First")).unwrap();
        mgr.announce(Announcement::polite("Second")).unwrap();
        mgr.announce(Announcement::polite("Third")).unwrap();

        assert_eq!(mgr.next_announcement().unwrap().text, "First");
        assert_eq!(mgr.next_announcement().unwrap().text, "Second");
        assert_eq!(mgr.next_announcement().unwrap().text, "Third");
    }

    #[test]
    fn test_set_live_region() {
        let mut mgr = ScreenReaderManager::new();
        mgr.set_live_region("region-1", "Content here", AnnouncementLevel::Polite);
        assert_eq!(mgr.live_region_count(), 1);
        assert_eq!(mgr.get_live_region("region-1"), Some("Content here"));
    }

    #[test]
    fn test_update_live_region() {
        let mut mgr = ScreenReaderManager::new();
        mgr.set_live_region("region-1", "Old content", AnnouncementLevel::Polite);
        mgr.set_live_region("region-1", "New content", AnnouncementLevel::Assertive);
        assert_eq!(mgr.live_region_count(), 1);
        assert_eq!(mgr.get_live_region("region-1"), Some("New content"));
    }

    #[test]
    fn test_remove_live_region() {
        let mut mgr = ScreenReaderManager::new();
        mgr.set_live_region("region-1", "Content", AnnouncementLevel::Polite);
        mgr.remove_live_region("region-1");
        assert_eq!(mgr.live_region_count(), 0);
        assert!(mgr.get_live_region("region-1").is_none());
    }

    #[test]
    fn test_multiple_live_regions() {
        let mut mgr = ScreenReaderManager::new();
        mgr.set_live_region("region-1", "Content 1", AnnouncementLevel::Polite);
        mgr.set_live_region("region-2", "Content 2", AnnouncementLevel::Assertive);
        mgr.set_live_region("region-3", "Content 3", AnnouncementLevel::Alert);
        assert_eq!(mgr.live_region_count(), 3);
    }

    #[test]
    fn test_clear_announcements() {
        let mut mgr = ScreenReaderManager::new();
        mgr.announce(Announcement::polite("Test 1")).unwrap();
        mgr.announce(Announcement::polite("Test 2")).unwrap();
        mgr.clear_announcements();
        assert_eq!(mgr.announcement_count(), 0);
    }

    #[test]
    fn test_clear_live_regions() {
        let mut mgr = ScreenReaderManager::new();
        mgr.set_live_region("region-1", "Content 1", AnnouncementLevel::Polite);
        mgr.set_live_region("region-2", "Content 2", AnnouncementLevel::Assertive);
        mgr.clear_live_regions();
        assert_eq!(mgr.live_region_count(), 0);
    }

    #[test]
    fn test_validate_text_valid() {
        assert!(ScreenReaderManager::validate_text("Valid text").is_ok());
    }

    #[test]
    fn test_validate_text_empty() {
        assert!(ScreenReaderManager::validate_text("").is_err());
    }

    #[test]
    fn test_validate_text_too_long() {
        let long_text = "a".repeat(1001);
        assert!(ScreenReaderManager::validate_text(&long_text).is_err());
    }

    #[test]
    fn test_validate_text_exactly_at_limit() {
        let text = "a".repeat(1000);
        assert!(ScreenReaderManager::validate_text(&text).is_ok());
    }

    #[test]
    fn test_create_description() {
        let desc = ScreenReaderManager::create_description("button", "Submit form");
        assert_eq!(desc, "button: Submit form");
    }

    #[test]
    fn test_create_label_required() {
        let label = ScreenReaderManager::create_label("Email", true);
        assert_eq!(label, "Email (required)");
    }

    #[test]
    fn test_create_label_optional() {
        let label = ScreenReaderManager::create_label("Phone", false);
        assert_eq!(label, "Phone");
    }

    #[test]
    fn test_create_error_announcement() {
        let ann = ScreenReaderManager::create_error_announcement("email", "Invalid format");
        assert_eq!(ann.level, AnnouncementLevel::Alert);
        assert!(ann.text.contains("email"));
        assert!(ann.text.contains("Invalid format"));
    }

    #[test]
    fn test_create_success_announcement() {
        let ann = ScreenReaderManager::create_success_announcement("Form submitted successfully");
        assert_eq!(ann.level, AnnouncementLevel::Polite);
        assert!(ann.text.contains("successfully"));
    }

    #[test]
    fn test_announcement_level_ordering() {
        assert!(AnnouncementLevel::Alert > AnnouncementLevel::Assertive);
        assert!(AnnouncementLevel::Assertive > AnnouncementLevel::Polite);
    }

    #[test]
    fn test_announcement_level_equality() {
        assert_eq!(AnnouncementLevel::Polite, AnnouncementLevel::Polite);
        assert_ne!(AnnouncementLevel::Polite, AnnouncementLevel::Assertive);
    }

    #[test]
    fn test_with_capacity() {
        let mgr = ScreenReaderManager::with_capacity(50);
        assert_eq!(mgr.max_queue_size, 50);
    }

    #[test]
    fn test_announcement_queue_full() {
        let mut mgr = ScreenReaderManager::with_capacity(2);
        mgr.announce(Announcement::polite("First")).unwrap();
        mgr.announce(Announcement::polite("Second")).unwrap();
        assert!(mgr.announce(Announcement::polite("Third")).is_err());
    }

    #[test]
    fn test_live_region_nonexistent() {
        let mgr = ScreenReaderManager::new();
        assert!(mgr.get_live_region("nonexistent").is_none());
    }

    #[test]
    fn test_remove_nonexistent_region() {
        let mut mgr = ScreenReaderManager::new();
        mgr.set_live_region("region-1", "Content", AnnouncementLevel::Polite);
        mgr.remove_live_region("nonexistent");
        assert_eq!(mgr.live_region_count(), 1);
    }

    #[test]
    fn test_announcement_string_conversion() {
        let ann = Announcement::polite("Test".to_string());
        assert_eq!(ann.text, "Test");
    }
}
