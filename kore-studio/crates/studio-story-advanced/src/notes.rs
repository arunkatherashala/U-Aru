use std::collections::HashMap;

/// Individual note with author and timestamp
#[derive(Clone, Debug)]
pub struct Note {
    pub note_id: String,
    pub content: String,
    pub author: String,
    pub timestamp: String,
    pub tags: Vec<String>,
}

impl Note {
    pub fn new(note_id: String, content: String, author: String, timestamp: String) -> Self {
        Self {
            note_id,
            content,
            author,
            timestamp,
            tags: Vec::new(),
        }
    }

    pub fn add_tag(&mut self, tag: String) {
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
        }
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.contains(&tag.to_string())
    }
}

/// Version history for a note
#[derive(Clone, Debug)]
pub struct NoteVersion {
    pub version_number: u32,
    pub content: String,
    pub author: String,
    pub timestamp: String,
    pub change_summary: String,
}

impl NoteVersion {
    pub fn new(
        version_number: u32,
        content: String,
        author: String,
        timestamp: String,
    ) -> Self {
        Self {
            version_number,
            content,
            author,
            timestamp,
            change_summary: String::new(),
        }
    }

    pub fn with_change_summary(mut self, summary: String) -> Self {
        self.change_summary = summary;
        self
    }
}

/// Collaborative notes system
pub struct CollaborativeNotes {
    pub notes_id: String,
    pub project_id: String,
    pub notes: HashMap<String, Note>,
    pub versions: HashMap<String, Vec<NoteVersion>>,
    pub collaborators: Vec<String>,
}

impl CollaborativeNotes {
    pub fn new(notes_id: String, project_id: String) -> Self {
        Self {
            notes_id,
            project_id,
            notes: HashMap::new(),
            versions: HashMap::new(),
            collaborators: Vec::new(),
        }
    }

    pub fn add_note(&mut self, note: Note) {
        self.notes.insert(note.note_id.clone(), note);
        self.versions.insert(note.note_id.clone(), Vec::new());
    }

    pub fn get_note(&self, note_id: &str) -> Option<&Note> {
        self.notes.get(note_id)
    }

    pub fn get_note_mut(&mut self, note_id: &str) -> Option<&mut Note> {
        self.notes.get_mut(note_id)
    }

    pub fn update_note(&mut self, note_id: &str, new_content: String, author: String, timestamp: String) -> bool {
        if let Some(note) = self.get_note_mut(note_id) {
            // Create version entry
            if let Some(versions) = self.versions.get_mut(note_id) {
                let version_num = (versions.len() as u32) + 1;
                let version = NoteVersion::new(version_num, note.content.clone(), note.author.clone(), note.timestamp.clone());
                versions.push(version);
            }

            note.content = new_content;
            note.author = author;
            note.timestamp = timestamp;
            true
        } else {
            false
        }
    }

    pub fn add_collaborator(&mut self, collaborator: String) {
        if !self.collaborators.contains(&collaborator) {
            self.collaborators.push(collaborator);
        }
    }

    pub fn remove_note(&mut self, note_id: &str) -> Option<Note> {
        self.versions.remove(note_id);
        self.notes.remove(note_id)
    }

    pub fn get_note_versions(&self, note_id: &str) -> Option<&Vec<NoteVersion>> {
        self.versions.get(note_id)
    }

    pub fn note_count(&self) -> usize {
        self.notes.len()
    }

    pub fn collaborator_count(&self) -> usize {
        self.collaborators.len()
    }

    pub fn get_notes_by_author(&self, author: &str) -> Vec<&Note> {
        self.notes
            .values()
            .filter(|n| n.author == author)
            .collect()
    }

    pub fn get_notes_by_tag(&self, tag: &str) -> Vec<&Note> {
        self.notes
            .values()
            .filter(|n| n.has_tag(tag))
            .collect()
    }

    pub fn get_all_notes(&self) -> Vec<&Note> {
        self.notes.values().collect()
    }

    pub fn get_all_collaborators(&self) -> &Vec<String> {
        &self.collaborators
    }
}

impl Default for CollaborativeNotes {
    fn default() -> Self {
        Self::new("default".to_string(), "default".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_note_creation() {
        let note = Note::new(
            "n001".to_string(),
            "This is a note".to_string(),
            "John".to_string(),
            "2024-01-01".to_string(),
        );
        assert_eq!(note.note_id, "n001");
        assert_eq!(note.content, "This is a note");
        assert_eq!(note.author, "John");
    }

    #[test]
    fn test_note_add_tag() {
        let mut note = Note::new(
            "n001".to_string(),
            "Note".to_string(),
            "John".to_string(),
            "2024-01-01".to_string(),
        );
        note.add_tag("urgent".to_string());
        assert_eq!(note.tags.len(), 1);
        assert!(note.has_tag("urgent"));
    }

    #[test]
    fn test_note_add_tag_duplicate() {
        let mut note = Note::new(
            "n001".to_string(),
            "Note".to_string(),
            "John".to_string(),
            "2024-01-01".to_string(),
        );
        note.add_tag("urgent".to_string());
        note.add_tag("urgent".to_string());
        assert_eq!(note.tags.len(), 1);
    }

    #[test]
    fn test_note_has_tag() {
        let mut note = Note::new(
            "n001".to_string(),
            "Note".to_string(),
            "John".to_string(),
            "2024-01-01".to_string(),
        );
        note.add_tag("urgent".to_string());
        assert!(note.has_tag("urgent"));
        assert!(!note.has_tag("archived"));
    }

    #[test]
    fn test_note_version_creation() {
        let version = NoteVersion::new(
            1,
            "Original content".to_string(),
            "John".to_string(),
            "2024-01-01".to_string(),
        );
        assert_eq!(version.version_number, 1);
        assert_eq!(version.content, "Original content");
    }

    #[test]
    fn test_note_version_with_change_summary() {
        let version = NoteVersion::new(
            1,
            "Content".to_string(),
            "John".to_string(),
            "2024-01-01".to_string(),
        )
        .with_change_summary("Fixed typo".to_string());
        assert_eq!(version.change_summary, "Fixed typo");
    }

    #[test]
    fn test_collaborative_notes_creation() {
        let cn = CollaborativeNotes::new("cn01".to_string(), "proj01".to_string());
        assert_eq!(cn.notes_id, "cn01");
        assert_eq!(cn.project_id, "proj01");
        assert_eq!(cn.note_count(), 0);
    }

    #[test]
    fn test_collaborative_notes_default() {
        let cn = CollaborativeNotes::default();
        assert_eq!(cn.notes_id, "default");
    }

    #[test]
    fn test_collaborative_notes_add_note() {
        let mut cn = CollaborativeNotes::new("cn01".to_string(), "proj01".to_string());
        let note = Note::new(
            "n001".to_string(),
            "Test note".to_string(),
            "John".to_string(),
            "2024-01-01".to_string(),
        );
        cn.add_note(note);
        assert_eq!(cn.note_count(), 1);
    }

    #[test]
    fn test_collaborative_notes_get_note() {
        let mut cn = CollaborativeNotes::new("cn01".to_string(), "proj01".to_string());
        let note = Note::new(
            "n001".to_string(),
            "Test note".to_string(),
            "John".to_string(),
            "2024-01-01".to_string(),
        );
        cn.add_note(note);
        let retrieved = cn.get_note("n001");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().content, "Test note");
    }

    #[test]
    fn test_collaborative_notes_update_note() {
        let mut cn = CollaborativeNotes::new("cn01".to_string(), "proj01".to_string());
        let note = Note::new(
            "n001".to_string(),
            "Original".to_string(),
            "John".to_string(),
            "2024-01-01".to_string(),
        );
        cn.add_note(note);
        cn.update_note("n001".to_string(), "Updated".to_string(), "Jane".to_string(), "2024-01-02".to_string());
        let updated = cn.get_note("n001").unwrap();
        assert_eq!(updated.content, "Updated");
        assert_eq!(updated.author, "Jane");
    }

    #[test]
    fn test_collaborative_notes_add_collaborator() {
        let mut cn = CollaborativeNotes::new("cn01".to_string(), "proj01".to_string());
        cn.add_collaborator("John".to_string());
        cn.add_collaborator("Jane".to_string());
        assert_eq!(cn.collaborator_count(), 2);
    }

    #[test]
    fn test_collaborative_notes_add_collaborator_duplicate() {
        let mut cn = CollaborativeNotes::new("cn01".to_string(), "proj01".to_string());
        cn.add_collaborator("John".to_string());
        cn.add_collaborator("John".to_string());
        assert_eq!(cn.collaborator_count(), 1);
    }

    #[test]
    fn test_collaborative_notes_remove_note() {
        let mut cn = CollaborativeNotes::new("cn01".to_string(), "proj01".to_string());
        let note = Note::new(
            "n001".to_string(),
            "Test".to_string(),
            "John".to_string(),
            "2024-01-01".to_string(),
        );
        cn.add_note(note);
        let removed = cn.remove_note("n001");
        assert!(removed.is_some());
        assert_eq!(cn.note_count(), 0);
    }

    #[test]
    fn test_collaborative_notes_get_notes_by_author() {
        let mut cn = CollaborativeNotes::new("cn01".to_string(), "proj01".to_string());
        cn.add_note(Note::new(
            "n001".to_string(),
            "Note 1".to_string(),
            "John".to_string(),
            "2024-01-01".to_string(),
        ));
        cn.add_note(Note::new(
            "n002".to_string(),
            "Note 2".to_string(),
            "John".to_string(),
            "2024-01-02".to_string(),
        ));
        cn.add_note(Note::new(
            "n003".to_string(),
            "Note 3".to_string(),
            "Jane".to_string(),
            "2024-01-03".to_string(),
        ));
        let john_notes = cn.get_notes_by_author("John");
        assert_eq!(john_notes.len(), 2);
    }

    #[test]
    fn test_collaborative_notes_get_notes_by_tag() {
        let mut cn = CollaborativeNotes::new("cn01".to_string(), "proj01".to_string());
        let mut note1 = Note::new(
            "n001".to_string(),
            "Note 1".to_string(),
            "John".to_string(),
            "2024-01-01".to_string(),
        );
        note1.add_tag("urgent".to_string());
        cn.add_note(note1);

        let mut note2 = Note::new(
            "n002".to_string(),
            "Note 2".to_string(),
            "John".to_string(),
            "2024-01-02".to_string(),
        );
        note2.add_tag("review".to_string());
        cn.add_note(note2);

        let urgent_notes = cn.get_notes_by_tag("urgent");
        assert_eq!(urgent_notes.len(), 1);
    }

    #[test]
    fn test_collaborative_notes_get_all_notes() {
        let mut cn = CollaborativeNotes::new("cn01".to_string(), "proj01".to_string());
        cn.add_note(Note::new(
            "n001".to_string(),
            "Note 1".to_string(),
            "John".to_string(),
            "2024-01-01".to_string(),
        ));
        cn.add_note(Note::new(
            "n002".to_string(),
            "Note 2".to_string(),
            "Jane".to_string(),
            "2024-01-02".to_string(),
        ));
        let all = cn.get_all_notes();
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn test_collaborative_notes_get_all_collaborators() {
        let mut cn = CollaborativeNotes::new("cn01".to_string(), "proj01".to_string());
        cn.add_collaborator("John".to_string());
        cn.add_collaborator("Jane".to_string());
        let all_collab = cn.get_all_collaborators();
        assert_eq!(all_collab.len(), 2);
    }
}
