//! Manual documentation module for KORE Studio user and developer manuals.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Represents a section within a manual chapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManualSection {
    /// Title of the section.
    pub title: String,
    /// Content of the section.
    pub content: String,
    /// Subsections within this section.
    pub subsections: Vec<ManualSection>,
}

impl ManualSection {
    /// Creates a new manual section.
    pub fn new(title: String, content: String) -> Self {
        Self {
            title,
            content,
            subsections: Vec::new(),
        }
    }

    /// Adds a subsection to this section.
    pub fn add_subsection(&mut self, subsection: ManualSection) {
        self.subsections.push(subsection);
    }

    /// Returns the number of subsections.
    pub fn subsection_count(&self) -> usize {
        self.subsections.len()
    }

    /// Finds a section by title (recursive search).
    pub fn find_section(&self, title: &str) -> Option<&ManualSection> {
        if self.title == title {
            return Some(self);
        }
        for subsection in &self.subsections {
            if let Some(found) = subsection.find_section(title) {
                return Some(found);
            }
        }
        None
    }

    /// Gets the total word count of this section and all subsections.
    pub fn word_count(&self) -> usize {
        let mut count = self.content.split_whitespace().count();
        for subsection in &self.subsections {
            count += subsection.word_count();
        }
        count
    }
}

/// Represents a chapter within a manual.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManualChapter {
    /// Chapter number.
    pub number: u32,
    /// Chapter title.
    pub title: String,
    /// Chapter introduction.
    pub introduction: String,
    /// Sections in this chapter.
    pub sections: Vec<ManualSection>,
}

impl ManualChapter {
    /// Creates a new manual chapter.
    pub fn new(number: u32, title: String, introduction: String) -> Self {
        Self {
            number,
            title,
            introduction,
            sections: Vec::new(),
        }
    }

    /// Adds a section to this chapter.
    pub fn add_section(&mut self, section: ManualSection) {
        self.sections.push(section);
    }

    /// Returns the number of sections in this chapter.
    pub fn section_count(&self) -> usize {
        self.sections.len()
    }

    /// Gets total word count including introduction and all sections.
    pub fn word_count(&self) -> usize {
        let mut count = self.introduction.split_whitespace().count();
        for section in &self.sections {
            count += section.word_count();
        }
        count
    }

    /// Finds a section by title.
    pub fn find_section(&self, title: &str) -> Option<&ManualSection> {
        self.sections.iter().find(|s| s.title == title)
    }
}

/// Represents a complete manual.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manual {
    /// Manual title.
    pub title: String,
    /// Manual version.
    pub version: String,
    /// Manual introduction/description.
    pub description: String,
    /// Chapters in the manual.
    pub chapters: Vec<ManualChapter>,
    /// Tags for categorizing the manual.
    pub tags: Vec<String>,
    /// Target audience (e.g., "Users", "Developers").
    pub audience: String,
}

impl Manual {
    /// Creates a new manual.
    pub fn new(title: String, version: String) -> Self {
        Self {
            title,
            version,
            description: String::new(),
            chapters: Vec::new(),
            tags: Vec::new(),
            audience: String::new(),
        }
    }

    /// Sets the description.
    pub fn with_description(mut self, description: String) -> Self {
        self.description = description;
        self
    }

    /// Sets the target audience.
    pub fn with_audience(mut self, audience: String) -> Self {
        self.audience = audience;
        self
    }

    /// Adds a tag.
    pub fn add_tag(&mut self, tag: String) {
        self.tags.push(tag);
    }

    /// Adds a chapter.
    pub fn add_chapter(&mut self, chapter: ManualChapter) {
        self.chapters.push(chapter);
    }

    /// Returns the number of chapters.
    pub fn chapter_count(&self) -> usize {
        self.chapters.len()
    }

    /// Gets the total word count of the entire manual.
    pub fn word_count(&self) -> usize {
        let mut count = self.description.split_whitespace().count();
        for chapter in &self.chapters {
            count += chapter.word_count();
        }
        count
    }

    /// Finds a chapter by number.
    pub fn get_chapter(&self, number: u32) -> Option<&ManualChapter> {
        self.chapters.iter().find(|c| c.number == number)
    }

    /// Finds a chapter by title.
    pub fn find_chapter(&self, title: &str) -> Option<&ManualChapter> {
        self.chapters.iter().find(|c| c.title == title)
    }

    /// Generates a table of contents.
    pub fn generate_toc(&self) -> HashMap<u32, (String, usize)> {
        let mut toc = HashMap::new();
        for chapter in &self.chapters {
            toc.insert(chapter.number, (chapter.title.clone(), chapter.section_count()));
        }
        toc
    }
}

impl PartialEq for Manual {
    fn eq(&self, other: &Self) -> bool {
        self.title == other.title
            && self.version == other.version
            && self.chapters == other.chapters
            && self.tags == other.tags
    }
}

/// Errors specific to manual operations.
#[derive(Debug, Clone, PartialEq)]
pub enum ManualError {
    /// Chapter not found.
    ChapterNotFound(u32),
    /// Section not found in chapter.
    SectionNotFound(String),
    /// Invalid chapter number.
    InvalidChapterNumber(u32),
    /// Content validation failed.
    InvalidContent(String),
}

impl std::fmt::Display for ManualError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ManualError::ChapterNotFound(n) => write!(f, "Chapter {} not found", n),
            ManualError::SectionNotFound(s) => write!(f, "Section '{}' not found", s),
            ManualError::InvalidChapterNumber(n) => write!(f, "Invalid chapter number: {}", n),
            ManualError::InvalidContent(e) => write!(f, "Invalid content: {}", e),
        }
    }
}

impl std::error::Error for ManualError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_manual_section_creation() {
        let section = ManualSection::new("Introduction".to_string(), "This is an introduction.".to_string());
        assert_eq!(section.title, "Introduction");
        assert_eq!(section.content, "This is an introduction.");
        assert_eq!(section.subsections.len(), 0);
    }

    #[test]
    fn test_manual_section_add_subsection() {
        let mut section = ManualSection::new("Main".to_string(), "Main content".to_string());
        let subsection = ManualSection::new("Sub".to_string(), "Sub content".to_string());

        section.add_subsection(subsection);
        assert_eq!(section.subsection_count(), 1);
    }

    #[test]
    fn test_manual_section_word_count() {
        let section = ManualSection::new("Title".to_string(), "One two three four five".to_string());
        assert_eq!(section.word_count(), 5);
    }

    #[test]
    fn test_manual_section_word_count_with_subsections() {
        let mut section = ManualSection::new("Main".to_string(), "one two".to_string());
        let subsection = ManualSection::new("Sub".to_string(), "three four five".to_string());
        section.add_subsection(subsection);

        assert_eq!(section.word_count(), 5);
    }

    #[test]
    fn test_manual_section_find_section() {
        let subsection = ManualSection::new("Found".to_string(), "content".to_string());
        let mut section = ManualSection::new("Main".to_string(), "content".to_string());
        section.add_subsection(subsection);

        assert!(section.find_section("Found").is_some());
        assert!(section.find_section("Main").is_some());
        assert!(section.find_section("NotFound").is_none());
    }

    #[test]
    fn test_manual_chapter_creation() {
        let chapter = ManualChapter::new(1, "Getting Started".to_string(), "Welcome to the guide.".to_string());
        assert_eq!(chapter.number, 1);
        assert_eq!(chapter.title, "Getting Started");
        assert_eq!(chapter.introduction, "Welcome to the guide.");
        assert_eq!(chapter.sections.len(), 0);
    }

    #[test]
    fn test_manual_chapter_add_section() {
        let mut chapter = ManualChapter::new(1, "Chapter".to_string(), "Intro".to_string());
        let section = ManualSection::new("Section 1".to_string(), "Content".to_string());

        chapter.add_section(section);
        assert_eq!(chapter.section_count(), 1);
    }

    #[test]
    fn test_manual_chapter_word_count() {
        let chapter = ManualChapter::new(1, "Chapter".to_string(), "one two three".to_string());
        assert_eq!(chapter.word_count(), 3);
    }

    #[test]
    fn test_manual_chapter_word_count_with_sections() {
        let mut chapter = ManualChapter::new(1, "Chapter".to_string(), "one two".to_string());
        let section = ManualSection::new("Section".to_string(), "three four five".to_string());
        chapter.add_section(section);

        assert_eq!(chapter.word_count(), 5);
    }

    #[test]
    fn test_manual_chapter_find_section() {
        let mut chapter = ManualChapter::new(1, "Chapter".to_string(), "Intro".to_string());
        let section = ManualSection::new("Target".to_string(), "Content".to_string());
        chapter.add_section(section);

        assert!(chapter.find_section("Target").is_some());
        assert!(chapter.find_section("Missing").is_none());
    }

    #[test]
    fn test_manual_creation() {
        let manual = Manual::new("User Guide".to_string(), "1.0.0".to_string());
        assert_eq!(manual.title, "User Guide");
        assert_eq!(manual.version, "1.0.0");
        assert_eq!(manual.chapters.len(), 0);
        assert_eq!(manual.tags.len(), 0);
    }

    #[test]
    fn test_manual_with_description() {
        let manual = Manual::new("Guide".to_string(), "1.0".to_string())
            .with_description("A comprehensive guide".to_string());

        assert_eq!(manual.description, "A comprehensive guide");
    }

    #[test]
    fn test_manual_with_audience() {
        let manual = Manual::new("Guide".to_string(), "1.0".to_string())
            .with_audience("Developers".to_string());

        assert_eq!(manual.audience, "Developers");
    }

    #[test]
    fn test_manual_add_tag() {
        let mut manual = Manual::new("Guide".to_string(), "1.0".to_string());
        manual.add_tag("tutorial".to_string());
        manual.add_tag("beginner".to_string());

        assert_eq!(manual.tags.len(), 2);
        assert!(manual.tags.contains(&"tutorial".to_string()));
        assert!(manual.tags.contains(&"beginner".to_string()));
    }

    #[test]
    fn test_manual_add_chapter() {
        let mut manual = Manual::new("Guide".to_string(), "1.0".to_string());
        let chapter = ManualChapter::new(1, "Chapter 1".to_string(), "Intro".to_string());

        manual.add_chapter(chapter);
        assert_eq!(manual.chapter_count(), 1);
    }

    #[test]
    fn test_manual_chapter_count() {
        let mut manual = Manual::new("Guide".to_string(), "1.0".to_string());

        for i in 1..=5 {
            manual.add_chapter(ManualChapter::new(i, format!("Chapter {}", i), "Intro".to_string()));
        }

        assert_eq!(manual.chapter_count(), 5);
    }

    #[test]
    fn test_manual_word_count() {
        let mut manual = Manual::new("Guide".to_string(), "1.0".to_string());
        manual.description = "one two three".to_string();

        let mut chapter = ManualChapter::new(1, "Chapter".to_string(), "four five".to_string());
        let section = ManualSection::new("Section".to_string(), "six seven eight".to_string());
        chapter.add_section(section);
        manual.add_chapter(chapter);

        assert_eq!(manual.word_count(), 8);
    }

    #[test]
    fn test_manual_get_chapter() {
        let mut manual = Manual::new("Guide".to_string(), "1.0".to_string());
        manual.add_chapter(ManualChapter::new(1, "First".to_string(), "Intro".to_string()));
        manual.add_chapter(ManualChapter::new(2, "Second".to_string(), "Intro".to_string()));

        assert!(manual.get_chapter(1).is_some());
        assert!(manual.get_chapter(2).is_some());
        assert!(manual.get_chapter(3).is_none());
    }

    #[test]
    fn test_manual_find_chapter() {
        let mut manual = Manual::new("Guide".to_string(), "1.0".to_string());
        manual.add_chapter(ManualChapter::new(1, "Introduction".to_string(), "Intro".to_string()));
        manual.add_chapter(ManualChapter::new(2, "Advanced".to_string(), "Intro".to_string()));

        assert!(manual.find_chapter("Introduction").is_some());
        assert!(manual.find_chapter("Advanced").is_some());
        assert!(manual.find_chapter("Missing").is_none());
    }

    #[test]
    fn test_manual_generate_toc() {
        let mut manual = Manual::new("Guide".to_string(), "1.0".to_string());

        let mut chapter = ManualChapter::new(1, "Chapter 1".to_string(), "Intro".to_string());
        chapter.add_section(ManualSection::new("Section 1".to_string(), "Content".to_string()));
        chapter.add_section(ManualSection::new("Section 2".to_string(), "Content".to_string()));
        manual.add_chapter(chapter);

        let toc = manual.generate_toc();
        assert_eq!(toc.len(), 1);
        assert_eq!(toc.get(&1).unwrap().1, 2);
    }

    #[test]
    fn test_manual_equality() {
        let manual1 = Manual::new("Guide".to_string(), "1.0".to_string());
        let manual2 = Manual::new("Guide".to_string(), "1.0".to_string());

        assert_eq!(manual1, manual2);
    }

    #[test]
    fn test_manual_inequality() {
        let manual1 = Manual::new("Guide1".to_string(), "1.0".to_string());
        let manual2 = Manual::new("Guide2".to_string(), "1.0".to_string());

        assert_ne!(manual1, manual2);
    }

    #[test]
    fn test_manual_error_display() {
        let err = ManualError::ChapterNotFound(1);
        assert_eq!(err.to_string(), "Chapter 1 not found");

        let err = ManualError::SectionNotFound("test".to_string());
        assert_eq!(err.to_string(), "Section 'test' not found");
    }

    #[test]
    fn test_manual_error_clone_and_eq() {
        let err = ManualError::InvalidChapterNumber(5);
        let err_clone = err.clone();
        assert_eq!(err, err_clone);
    }

    #[test]
    fn test_manual_section_clone() {
        let section = ManualSection::new("Title".to_string(), "Content".to_string());
        let section_clone = section.clone();
        assert_eq!(section, section_clone);
    }

    #[test]
    fn test_manual_chapter_clone() {
        let chapter = ManualChapter::new(1, "Title".to_string(), "Intro".to_string());
        let chapter_clone = chapter.clone();
        assert_eq!(chapter, chapter_clone);
    }

    #[test]
    fn test_manual_clone() {
        let manual = Manual::new("Guide".to_string(), "1.0".to_string());
        let manual_clone = manual.clone();
        assert_eq!(manual, manual_clone);
    }

    #[test]
    fn test_nested_subsections() {
        let mut main = ManualSection::new("Main".to_string(), "content".to_string());
        let mut sub1 = ManualSection::new("Sub1".to_string(), "content".to_string());
        let sub2 = ManualSection::new("Sub2".to_string(), "content".to_string());

        sub1.add_subsection(sub2);
        main.add_subsection(sub1);

        assert_eq!(main.subsection_count(), 1);
        assert_eq!(main.subsections[0].subsection_count(), 1);
    }

    #[test]
    fn test_multiple_chapters_organization() {
        let mut manual = Manual::new("Complete Guide".to_string(), "2.0".to_string());

        for i in 1..=10 {
            let mut chapter = ManualChapter::new(i, format!("Chapter {}", i), format!("Introduction to chapter {}", i));
            for j in 1..=3 {
                chapter.add_section(ManualSection::new(
                    format!("Section {}.{}", i, j),
                    format!("Content for section {}.{}", i, j),
                ));
            }
            manual.add_chapter(chapter);
        }

        assert_eq!(manual.chapter_count(), 10);
        assert_eq!(manual.get_chapter(5).unwrap().section_count(), 3);
    }
}
