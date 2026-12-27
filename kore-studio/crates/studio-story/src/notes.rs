//! Collaborative notes and feedback system.
//!
//! Page-keyed notes, threading, replies, version control, and export.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Draft version information
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DraftVersion {
    pub version_number: usize,
    pub date: String,
    pub description: String,
    pub notes_count: usize,
}

impl DraftVersion {
    pub fn new(version: usize, date: String) -> Self {
        DraftVersion {
            version_number: version,
            date,
            description: String::new(),
            notes_count: 0,
        }
    }

    pub fn with_description(mut self, desc: String) -> Self {
        self.description = desc;
        self
    }

    pub fn get_summary(&self) -> String {
        format!(
            "Draft v{} ({}) - {} notes",
            self.version_number, self.date, self.notes_count
        )
    }
}

/// Individual note
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub author: String,
    pub page_number: usize,
    pub content: String,
    pub created_date: String,
    pub modified_date: String,
    pub draft_version: usize,
    pub status: String, // "Open", "Addressed", "Rejected", etc.
    pub priority: String, // "Low", "Medium", "High"
}

impl Note {
    pub fn new(author: String, page: usize, content: String, date: String, version: usize) -> Self {
        Note {
            id: uuid::Uuid::new_v4().to_string(),
            author,
            page_number: page,
            content,
            created_date: date.clone(),
            modified_date: date,
            draft_version: version,
            status: "Open".to_string(),
            priority: "Medium".to_string(),
        }
    }

    pub fn with_priority(mut self, priority: String) -> Self {
        self.priority = priority;
        self
    }

    pub fn set_status(&mut self, status: String) {
        self.status = status;
    }

    pub fn update_content(&mut self, content: String, modified_date: String) {
        self.content = content;
        self.modified_date = modified_date;
    }

    pub fn get_summary(&self) -> String {
        format!(
            "Page {}: {} [{}] by {} (v{})",
            self.page_number, &self.content[..20.min(self.content.len())],
            self.status, self.author, self.draft_version
        )
    }

    pub fn get_age_days(&self, current_date: &str) -> usize {
        // Simplified calculation - in real implementation would parse dates
        0
    }

    pub fn is_open(&self) -> bool {
        self.status == "Open"
    }

    pub fn is_addressed(&self) -> bool {
        self.status == "Addressed"
    }

    pub fn is_high_priority(&self) -> bool {
        self.priority == "High"
    }
}

/// Note thread for discussions
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NoteThread {
    pub thread_id: String,
    pub root_note_id: String,
    pub replies: Vec<Note>,
    pub is_resolved: bool,
}

impl NoteThread {
    pub fn new(root_note_id: String) -> Self {
        NoteThread {
            thread_id: uuid::Uuid::new_v4().to_string(),
            root_note_id,
            replies: Vec::new(),
            is_resolved: false,
        }
    }

    pub fn add_reply(&mut self, reply: Note) {
        self.replies.push(reply);
    }

    pub fn get_reply_count(&self) -> usize {
        self.replies.len()
    }

    pub fn get_all_authors(&self) -> Vec<String> {
        let mut authors = Vec::new();
        for reply in &self.replies {
            if !authors.contains(&reply.author) {
                authors.push(reply.author.clone());
            }
        }
        authors.sort();
        authors
    }

    pub fn mark_resolved(&mut self) {
        self.is_resolved = true;
    }

    pub fn get_summary(&self) -> String {
        format!(
            "Thread with {} replies, resolved: {}",
            self.get_reply_count(),
            self.is_resolved
        )
    }
}

/// Note System - Manages all notes and threads
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NoteSystem {
    pub notes: HashMap<String, Note>,
    pub threads: HashMap<String, NoteThread>,
    pub current_draft_version: usize,
    pub draft_versions: Vec<DraftVersion>,
    pub pages: HashMap<usize, Vec<String>>, // page -> note_ids
}

impl NoteSystem {
    pub fn new() -> Self {
        NoteSystem {
            notes: HashMap::new(),
            threads: HashMap::new(),
            current_draft_version: 1,
            draft_versions: vec![DraftVersion::new(1, chrono::Local::now().to_string())],
            pages: HashMap::new(),
        }
    }

    pub fn create_new_draft_version(&mut self, description: String) {
        self.current_draft_version += 1;
        let version = DraftVersion::new(
            self.current_draft_version,
            chrono::Local::now().to_string(),
        ).with_description(description);
        self.draft_versions.push(version);
    }

    pub fn add_note(&mut self, mut note: Note) -> String {
        note.draft_version = self.current_draft_version;
        let note_id = note.id.clone();

        // Add to page index
        self.pages.entry(note.page_number)
            .or_insert_with(Vec::new)
            .push(note_id.clone());

        self.notes.insert(note_id.clone(), note);
        note_id
    }

    pub fn get_note(&self, note_id: &str) -> Option<&Note> {
        self.notes.get(note_id)
    }

    pub fn get_note_mut(&mut self, note_id: &str) -> Option<&mut Note> {
        self.notes.get_mut(note_id)
    }

    pub fn get_notes_for_page(&self, page: usize) -> Vec<&Note> {
        if let Some(note_ids) = self.pages.get(&page) {
            note_ids.iter()
                .filter_map(|id| self.notes.get(id))
                .collect()
        } else {
            Vec::new()
        }
    }

    pub fn get_all_notes(&self) -> Vec<&Note> {
        let mut notes: Vec<_> = self.notes.values().collect();
        notes.sort_by(|a, b| {
            if a.page_number == b.page_number {
                a.created_date.cmp(&b.created_date)
            } else {
                a.page_number.cmp(&b.page_number)
            }
        });
        notes
    }

    pub fn get_notes_by_author(&self, author: &str) -> Vec<&Note> {
        self.get_all_notes()
            .into_iter()
            .filter(|n| n.author == author)
            .collect()
    }

    pub fn get_notes_by_status(&self, status: &str) -> Vec<&Note> {
        self.get_all_notes()
            .into_iter()
            .filter(|n| n.status == status)
            .collect()
    }

    pub fn get_high_priority_notes(&self) -> Vec<&Note> {
        self.get_all_notes()
            .into_iter()
            .filter(|n| n.is_high_priority())
            .collect()
    }

    pub fn get_open_notes(&self) -> Vec<&Note> {
        self.get_notes_by_status("Open")
    }

    pub fn get_notes_by_draft(&self, version: usize) -> Vec<&Note> {
        self.get_all_notes()
            .into_iter()
            .filter(|n| n.draft_version == version)
            .collect()
    }

    pub fn create_thread(&mut self, root_note_id: String) -> String {
        let thread = NoteThread::new(root_note_id);
        let thread_id = thread.thread_id.clone();
        self.threads.insert(thread_id.clone(), thread);
        thread_id
    }

    pub fn get_thread(&self, thread_id: &str) -> Option<&NoteThread> {
        self.threads.get(thread_id)
    }

    pub fn get_thread_mut(&mut self, thread_id: &str) -> Option<&mut NoteThread> {
        self.threads.get_mut(thread_id)
    }

    pub fn add_reply_to_thread(&mut self, thread_id: &str, reply: Note) -> bool {
        if let Some(thread) = self.get_thread_mut(thread_id) {
            let reply_id = reply.id.clone();
            thread.add_reply(reply);
            self.add_note(reply);
            true
        } else {
            false
        }
    }

    pub fn get_all_threads(&self) -> Vec<&NoteThread> {
        let mut threads: Vec<_> = self.threads.values().collect();
        threads.sort_by_key(|t| t.thread_id.clone());
        threads
    }

    pub fn get_resolved_threads(&self) -> Vec<&NoteThread> {
        self.get_all_threads()
            .into_iter()
            .filter(|t| t.is_resolved)
            .collect()
    }

    pub fn get_active_threads(&self) -> Vec<&NoteThread> {
        self.get_all_threads()
            .into_iter()
            .filter(|t| !t.is_resolved)
            .collect()
    }

    pub fn get_total_notes(&self) -> usize {
        self.notes.len()
    }

    pub fn get_total_threads(&self) -> usize {
        self.threads.len()
    }

    pub fn get_all_authors(&self) -> Vec<String> {
        let mut authors = std::collections::HashSet::new();
        for note in self.get_all_notes() {
            authors.insert(note.author.clone());
        }
        let mut result: Vec<_> = authors.into_iter().collect();
        result.sort();
        result
    }

    pub fn get_all_pages_with_notes(&self) -> Vec<usize> {
        let mut pages: Vec<_> = self.pages.keys().copied().collect();
        pages.sort();
        pages
    }

    pub fn get_note_coverage(&self) -> f32 {
        if self.pages.is_empty() {
            0.0
        } else {
            self.get_all_pages_with_notes().len() as f32
        }
    }

    pub fn generate_notes_report(&self) -> NotesReport {
        let total_open = self.get_open_notes().len();
        let total_addressed = self.get_notes_by_status("Addressed").len();
        let high_priority = self.get_high_priority_notes().len();

        NotesReport {
            total_notes: self.get_total_notes(),
            open_notes: total_open,
            addressed_notes: total_addressed,
            high_priority_notes: high_priority,
            authors: self.get_all_authors(),
            pages_with_notes: self.get_all_pages_with_notes(),
            current_draft_version: self.current_draft_version,
        }
    }

    pub fn generate_notes_export(&self) -> String {
        let mut export = String::new();
        export.push_str(&format!(
            "NOTES REPORT - Draft v{}\n",
            self.current_draft_version
        ));
        export.push_str(&format!("Total Notes: {}\n", self.get_total_notes()));
        export.push_str(&format!(
            "Open: {} | Addressed: {}\n",
            self.get_open_notes().len(),
            self.get_notes_by_status("Addressed").len()
        ));
        export.push_str("\n--- NOTES BY PAGE ---\n");

        for page in self.get_all_pages_with_notes() {
            export.push_str(&format!("\nPage {}:\n", page));
            for note in self.get_notes_for_page(page) {
                export.push_str(&format!(
                    "  - [{}] {} (by {}, Priority: {})\n",
                    note.status, note.content, note.author, note.priority
                ));
            }
        }

        export
    }

    pub fn delete_note(&mut self, note_id: &str) -> Option<Note> {
        if let Some(note) = self.notes.remove(note_id) {
            if let Some(page_notes) = self.pages.get_mut(&note.page_number) {
                page_notes.retain(|id| id != note_id);
            }
            Some(note)
        } else {
            None
        }
    }

    pub fn get_notes_summary_by_page(&self) -> NotesPageSummary {
        let mut summary_data = HashMap::new();

        for page in self.get_all_pages_with_notes() {
            let notes = self.get_notes_for_page(page);
            summary_data.insert(
                page,
                (notes.len(), notes.iter().filter(|n| n.is_open()).count()),
            );
        }

        NotesPageSummary {
            page_summaries: summary_data,
        }
    }
}

impl Default for NoteSystem {
    fn default() -> Self {
        Self::new()
    }
}

/// Notes report
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NotesReport {
    pub total_notes: usize,
    pub open_notes: usize,
    pub addressed_notes: usize,
    pub high_priority_notes: usize,
    pub authors: Vec<String>,
    pub pages_with_notes: Vec<usize>,
    pub current_draft_version: usize,
}

/// Notes per page summary
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NotesPageSummary {
    pub page_summaries: HashMap<usize, (usize, usize)>, // (total, open)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_draft_version_creation() {
        let version = DraftVersion::new(1, "2026-12-28".to_string());
        assert_eq!(version.version_number, 1);
        assert_eq!(version.date, "2026-12-28");
    }

    #[test]
    fn test_draft_version_with_description() {
        let version = DraftVersion::new(1, "2026-12-28".to_string())
            .with_description("First draft".to_string());
        assert_eq!(version.description, "First draft");
    }

    #[test]
    fn test_draft_version_get_summary() {
        let version = DraftVersion::new(1, "2026-12-28".to_string())
            .with_description("First draft".to_string());
        let summary = version.get_summary();
        assert!(summary.contains("v1"));
        assert!(summary.contains("2026-12-28"));
    }

    #[test]
    fn test_note_creation() {
        let note = Note::new(
            "John".to_string(),
            1,
            "This line needs work".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        assert_eq!(note.author, "John");
        assert_eq!(note.page_number, 1);
        assert_eq!(note.status, "Open");
        assert_eq!(note.priority, "Medium");
    }

    #[test]
    fn test_note_with_priority() {
        let note = Note::new(
            "John".to_string(),
            1,
            "This line needs work".to_string(),
            "2026-12-28".to_string(),
            1,
        ).with_priority("High".to_string());
        assert_eq!(note.priority, "High");
    }

    #[test]
    fn test_note_set_status() {
        let mut note = Note::new(
            "John".to_string(),
            1,
            "This line needs work".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        note.set_status("Addressed".to_string());
        assert_eq!(note.status, "Addressed");
    }

    #[test]
    fn test_note_update_content() {
        let mut note = Note::new(
            "John".to_string(),
            1,
            "Original".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        note.update_content("Updated".to_string(), "2026-12-29".to_string());
        assert_eq!(note.content, "Updated");
        assert_eq!(note.modified_date, "2026-12-29");
    }

    #[test]
    fn test_note_is_open() {
        let note = Note::new(
            "John".to_string(),
            1,
            "Test".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        assert!(note.is_open());
    }

    #[test]
    fn test_note_is_addressed() {
        let mut note = Note::new(
            "John".to_string(),
            1,
            "Test".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        note.set_status("Addressed".to_string());
        assert!(note.is_addressed());
    }

    #[test]
    fn test_note_is_high_priority() {
        let note = Note::new(
            "John".to_string(),
            1,
            "Test".to_string(),
            "2026-12-28".to_string(),
            1,
        ).with_priority("High".to_string());
        assert!(note.is_high_priority());
    }

    #[test]
    fn test_note_get_summary() {
        let note = Note::new(
            "John".to_string(),
            1,
            "This is a long note content".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        let summary = note.get_summary();
        assert!(summary.contains("Page 1"));
        assert!(summary.contains("John"));
    }

    #[test]
    fn test_note_thread_creation() {
        let thread = NoteThread::new("note-001".to_string());
        assert_eq!(thread.root_note_id, "note-001");
        assert_eq!(thread.get_reply_count(), 0);
        assert!(!thread.is_resolved);
    }

    #[test]
    fn test_note_thread_add_reply() {
        let mut thread = NoteThread::new("note-001".to_string());
        let reply = Note::new(
            "Jane".to_string(),
            1,
            "I agree".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        thread.add_reply(reply);
        assert_eq!(thread.get_reply_count(), 1);
    }

    #[test]
    fn test_note_thread_mark_resolved() {
        let mut thread = NoteThread::new("note-001".to_string());
        thread.mark_resolved();
        assert!(thread.is_resolved);
    }

    #[test]
    fn test_note_thread_get_all_authors() {
        let mut thread = NoteThread::new("note-001".to_string());
        let reply1 = Note::new(
            "Jane".to_string(),
            1,
            "Reply 1".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        let reply2 = Note::new(
            "Bob".to_string(),
            1,
            "Reply 2".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        thread.add_reply(reply1);
        thread.add_reply(reply2);

        let authors = thread.get_all_authors();
        assert_eq!(authors.len(), 2);
    }

    #[test]
    fn test_note_system_creation() {
        let system = NoteSystem::new();
        assert_eq!(system.get_total_notes(), 0);
        assert_eq!(system.current_draft_version, 1);
    }

    #[test]
    fn test_add_note() {
        let mut system = NoteSystem::new();
        let note = Note::new(
            "John".to_string(),
            1,
            "Test note".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        system.add_note(note);
        assert_eq!(system.get_total_notes(), 1);
    }

    #[test]
    fn test_get_notes_for_page() {
        let mut system = NoteSystem::new();
        let note1 = Note::new(
            "John".to_string(),
            1,
            "Note 1".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        let note2 = Note::new(
            "Jane".to_string(),
            1,
            "Note 2".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        system.add_note(note1);
        system.add_note(note2);

        let page_notes = system.get_notes_for_page(1);
        assert_eq!(page_notes.len(), 2);
    }

    #[test]
    fn test_get_notes_by_author() {
        let mut system = NoteSystem::new();
        let note1 = Note::new(
            "John".to_string(),
            1,
            "Note 1".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        let note2 = Note::new(
            "Jane".to_string(),
            1,
            "Note 2".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        system.add_note(note1);
        system.add_note(note2);

        let john_notes = system.get_notes_by_author("John");
        assert_eq!(john_notes.len(), 1);
    }

    #[test]
    fn test_get_notes_by_status() {
        let mut system = NoteSystem::new();
        let mut note1 = Note::new(
            "John".to_string(),
            1,
            "Note 1".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        let note2 = Note::new(
            "Jane".to_string(),
            1,
            "Note 2".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        note1.set_status("Addressed".to_string());

        system.add_note(note1);
        system.add_note(note2);

        let open_notes = system.get_notes_by_status("Open");
        assert_eq!(open_notes.len(), 1);
    }

    #[test]
    fn test_get_high_priority_notes() {
        let mut system = NoteSystem::new();
        let note1 = Note::new(
            "John".to_string(),
            1,
            "Note 1".to_string(),
            "2026-12-28".to_string(),
            1,
        ).with_priority("High".to_string());
        let note2 = Note::new(
            "Jane".to_string(),
            1,
            "Note 2".to_string(),
            "2026-12-28".to_string(),
            1,
        );

        system.add_note(note1);
        system.add_note(note2);

        let high = system.get_high_priority_notes();
        assert_eq!(high.len(), 1);
    }

    #[test]
    fn test_create_new_draft_version() {
        let mut system = NoteSystem::new();
        system.create_new_draft_version("Second draft".to_string());
        assert_eq!(system.current_draft_version, 2);
        assert_eq!(system.draft_versions.len(), 2);
    }

    #[test]
    fn test_create_thread() {
        let mut system = NoteSystem::new();
        let thread_id = system.create_thread("note-001".to_string());
        assert!(system.get_thread(&thread_id).is_some());
    }

    #[test]
    fn test_get_all_authors() {
        let mut system = NoteSystem::new();
        let note1 = Note::new(
            "John".to_string(),
            1,
            "Note 1".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        let note2 = Note::new(
            "Jane".to_string(),
            1,
            "Note 2".to_string(),
            "2026-12-28".to_string(),
            1,
        );

        system.add_note(note1);
        system.add_note(note2);

        let authors = system.get_all_authors();
        assert_eq!(authors.len(), 2);
        assert!(authors.contains(&"John".to_string()));
        assert!(authors.contains(&"Jane".to_string()));
    }

    #[test]
    fn test_get_all_pages_with_notes() {
        let mut system = NoteSystem::new();
        let note1 = Note::new(
            "John".to_string(),
            1,
            "Note 1".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        let note2 = Note::new(
            "Jane".to_string(),
            3,
            "Note 2".to_string(),
            "2026-12-28".to_string(),
            1,
        );

        system.add_note(note1);
        system.add_note(note2);

        let pages = system.get_all_pages_with_notes();
        assert_eq!(pages.len(), 2);
        assert!(pages.contains(&1));
        assert!(pages.contains(&3));
    }

    #[test]
    fn test_generate_notes_report() {
        let mut system = NoteSystem::new();
        let note = Note::new(
            "John".to_string(),
            1,
            "Test note".to_string(),
            "2026-12-28".to_string(),
            1,
        ).with_priority("High".to_string());

        system.add_note(note);

        let report = system.generate_notes_report();
        assert_eq!(report.total_notes, 1);
        assert_eq!(report.open_notes, 1);
        assert_eq!(report.high_priority_notes, 1);
    }

    #[test]
    fn test_generate_notes_export() {
        let mut system = NoteSystem::new();
        let note = Note::new(
            "John".to_string(),
            1,
            "Test note".to_string(),
            "2026-12-28".to_string(),
            1,
        );

        system.add_note(note);

        let export = system.generate_notes_export();
        assert!(export.contains("NOTES REPORT"));
        assert!(export.contains("Page 1"));
    }

    #[test]
    fn test_delete_note() {
        let mut system = NoteSystem::new();
        let note = Note::new(
            "John".to_string(),
            1,
            "Test note".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        let note_id = note.id.clone();

        system.add_note(note);
        assert_eq!(system.get_total_notes(), 1);

        let deleted = system.delete_note(&note_id);
        assert!(deleted.is_some());
        assert_eq!(system.get_total_notes(), 0);
    }

    #[test]
    fn test_get_open_notes() {
        let mut system = NoteSystem::new();
        let mut note1 = Note::new(
            "John".to_string(),
            1,
            "Note 1".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        note1.set_status("Addressed".to_string());

        let note2 = Note::new(
            "Jane".to_string(),
            1,
            "Note 2".to_string(),
            "2026-12-28".to_string(),
            1,
        );

        system.add_note(note1);
        system.add_note(note2);

        let open = system.get_open_notes();
        assert_eq!(open.len(), 1);
    }

    #[test]
    fn test_get_notes_summary_by_page() {
        let mut system = NoteSystem::new();
        let note1 = Note::new(
            "John".to_string(),
            1,
            "Note 1".to_string(),
            "2026-12-28".to_string(),
            1,
        );
        let note2 = Note::new(
            "Jane".to_string(),
            1,
            "Note 2".to_string(),
            "2026-12-28".to_string(),
            1,
        );

        system.add_note(note1);
        system.add_note(note2);

        let summary = system.get_notes_summary_by_page();
        let page_summary = summary.page_summaries.get(&1);
        assert!(page_summary.is_some());
        assert_eq!(page_summary.unwrap().0, 2); // 2 total notes on page 1
    }

    #[test]
    fn test_empty_note_system() {
        let system = NoteSystem::new();
        assert_eq!(system.get_total_notes(), 0);
        assert_eq!(system.get_total_threads(), 0);
    }

    #[test]
    fn test_active_vs_resolved_threads() {
        let mut system = NoteSystem::new();
        let thread1_id = system.create_thread("note-001".to_string());
        let thread2_id = system.create_thread("note-002".to_string());

        if let Some(thread) = system.get_thread_mut(&thread2_id) {
            thread.mark_resolved();
        }

        let active = system.get_active_threads();
        let resolved = system.get_resolved_threads();

        assert_eq!(active.len(), 1);
        assert_eq!(resolved.len(), 1);
    }
}
