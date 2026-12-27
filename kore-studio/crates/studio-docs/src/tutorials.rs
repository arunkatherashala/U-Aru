//! Tutorial documentation module for step-by-step KORE Studio guides.

use serde::{Deserialize, Serialize};

/// Represents a single step in a tutorial.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TutorialStep {
    /// Step number.
    pub number: u32,
    /// Step title.
    pub title: String,
    /// Step description.
    pub description: String,
    /// Code or command examples.
    pub example: Option<String>,
    /// Expected output or result.
    pub expected_result: Option<String>,
    /// Tips and notes for this step.
    pub tips: Vec<String>,
}

impl TutorialStep {
    /// Creates a new tutorial step.
    pub fn new(number: u32, title: String, description: String) -> Self {
        Self {
            number,
            title,
            description,
            example: None,
            expected_result: None,
            tips: Vec::new(),
        }
    }

    /// Sets the example/code.
    pub fn with_example(mut self, example: String) -> Self {
        self.example = Some(example);
        self
    }

    /// Sets the expected result.
    pub fn with_expected_result(mut self, expected_result: String) -> Self {
        self.expected_result = Some(expected_result);
        self
    }

    /// Adds a tip to this step.
    pub fn add_tip(&mut self, tip: String) {
        self.tips.push(tip);
    }

    /// Returns the number of tips.
    pub fn tip_count(&self) -> usize {
        self.tips.len()
    }

    /// Gets the total word count of this step.
    pub fn word_count(&self) -> usize {
        let mut count = self.title.split_whitespace().count();
        count += self.description.split_whitespace().count();
        if let Some(example) = &self.example {
            count += example.split_whitespace().count();
        }
        if let Some(result) = &self.expected_result {
            count += result.split_whitespace().count();
        }
        for tip in &self.tips {
            count += tip.split_whitespace().count();
        }
        count
    }

    /// Checks if this step has an example.
    pub fn has_example(&self) -> bool {
        self.example.is_some()
    }

    /// Checks if this step has expected results.
    pub fn has_expected_result(&self) -> bool {
        self.expected_result.is_some()
    }
}

/// Represents a lesson within a tutorial.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TutorialLesson {
    /// Lesson number.
    pub number: u32,
    /// Lesson title.
    pub title: String,
    /// Lesson introduction.
    pub introduction: String,
    /// Learning objectives for this lesson.
    pub objectives: Vec<String>,
    /// Steps in this lesson.
    pub steps: Vec<TutorialStep>,
    /// Estimated time in minutes to complete.
    pub estimated_time_minutes: u32,
}

impl TutorialLesson {
    /// Creates a new tutorial lesson.
    pub fn new(number: u32, title: String, introduction: String) -> Self {
        Self {
            number,
            title,
            introduction,
            objectives: Vec::new(),
            steps: Vec::new(),
            estimated_time_minutes: 0,
        }
    }

    /// Sets the estimated time for this lesson.
    pub fn with_estimated_time(mut self, minutes: u32) -> Self {
        self.estimated_time_minutes = minutes;
        self
    }

    /// Adds a learning objective.
    pub fn add_objective(&mut self, objective: String) {
        self.objectives.push(objective);
    }

    /// Adds a step to this lesson.
    pub fn add_step(&mut self, step: TutorialStep) {
        self.steps.push(step);
    }

    /// Returns the number of steps.
    pub fn step_count(&self) -> usize {
        self.steps.len()
    }

    /// Gets a step by number.
    pub fn get_step(&self, number: u32) -> Option<&TutorialStep> {
        self.steps.iter().find(|s| s.number == number)
    }

    /// Gets the total word count of this lesson.
    pub fn word_count(&self) -> usize {
        let mut count = self.introduction.split_whitespace().count();
        for objective in &self.objectives {
            count += objective.split_whitespace().count();
        }
        for step in &self.steps {
            count += step.word_count();
        }
        count
    }

    /// Gets the number of steps with examples.
    pub fn steps_with_examples(&self) -> usize {
        self.steps.iter().filter(|s| s.has_example()).count()
    }
}

/// Represents a complete tutorial.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tutorial {
    /// Tutorial title.
    pub title: String,
    /// Tutorial category.
    pub category: String,
    /// Tutorial description.
    pub description: String,
    /// Prerequisites for this tutorial.
    pub prerequisites: Vec<String>,
    /// Lessons in the tutorial.
    pub lessons: Vec<TutorialLesson>,
    /// Difficulty level (Beginner, Intermediate, Advanced).
    pub difficulty: String,
    /// Tags for categorization.
    pub tags: Vec<String>,
}

impl Tutorial {
    /// Creates a new tutorial.
    pub fn new(title: String, category: String) -> Self {
        Self {
            title,
            category,
            description: String::new(),
            prerequisites: Vec::new(),
            lessons: Vec::new(),
            difficulty: "Beginner".to_string(),
            tags: Vec::new(),
        }
    }

    /// Sets the description.
    pub fn with_description(mut self, description: String) -> Self {
        self.description = description;
        self
    }

    /// Sets the difficulty level.
    pub fn with_difficulty(mut self, difficulty: String) -> Self {
        self.difficulty = difficulty;
        self
    }

    /// Adds a prerequisite.
    pub fn add_prerequisite(&mut self, prerequisite: String) {
        self.prerequisites.push(prerequisite);
    }

    /// Adds a lesson.
    pub fn add_lesson(&mut self, lesson: TutorialLesson) {
        self.lessons.push(lesson);
    }

    /// Adds a tag.
    pub fn add_tag(&mut self, tag: String) {
        self.tags.push(tag);
    }

    /// Returns the number of lessons.
    pub fn lesson_count(&self) -> usize {
        self.lessons.len()
    }

    /// Gets a lesson by number.
    pub fn get_lesson(&self, number: u32) -> Option<&TutorialLesson> {
        self.lessons.iter().find(|l| l.number == number)
    }

    /// Gets the total word count.
    pub fn word_count(&self) -> usize {
        let mut count = self.description.split_whitespace().count();
        for prereq in &self.prerequisites {
            count += prereq.split_whitespace().count();
        }
        for lesson in &self.lessons {
            count += lesson.word_count();
        }
        count
    }

    /// Calculates total estimated time in minutes.
    pub fn total_estimated_time(&self) -> u32 {
        self.lessons.iter().map(|l| l.estimated_time_minutes).sum()
    }

    /// Gets total number of steps in all lessons.
    pub fn total_steps(&self) -> usize {
        self.lessons.iter().map(|l| l.step_count()).sum()
    }

    /// Finds a lesson by title.
    pub fn find_lesson(&self, title: &str) -> Option<&TutorialLesson> {
        self.lessons.iter().find(|l| l.title == title)
    }

    /// Gets progress percentage given completion of a lesson.
    pub fn completion_percentage(&self, completed_lessons: u32) -> u32 {
        if self.lessons.is_empty() {
            return 0;
        }
        (completed_lessons * 100) / (self.lessons.len() as u32)
    }
}

impl PartialEq for Tutorial {
    fn eq(&self, other: &Self) -> bool {
        self.title == other.title
            && self.category == other.category
            && self.lessons == other.lessons
            && self.tags == other.tags
    }
}

/// Errors specific to tutorial operations.
#[derive(Debug, Clone, PartialEq)]
pub enum TutorialError {
    /// Lesson not found.
    LessonNotFound(u32),
    /// Step not found.
    StepNotFound(u32),
    /// Invalid difficulty level.
    InvalidDifficulty(String),
    /// No lessons in tutorial.
    EmptyTutorial,
    /// Content validation failed.
    InvalidContent(String),
}

impl std::fmt::Display for TutorialError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TutorialError::LessonNotFound(n) => write!(f, "Lesson {} not found", n),
            TutorialError::StepNotFound(n) => write!(f, "Step {} not found", n),
            TutorialError::InvalidDifficulty(d) => write!(f, "Invalid difficulty level: {}", d),
            TutorialError::EmptyTutorial => write!(f, "Tutorial has no lessons"),
            TutorialError::InvalidContent(e) => write!(f, "Invalid content: {}", e),
        }
    }
}

impl std::error::Error for TutorialError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tutorial_step_creation() {
        let step = TutorialStep::new(1, "First Step".to_string(), "Do this first.".to_string());
        assert_eq!(step.number, 1);
        assert_eq!(step.title, "First Step");
        assert_eq!(step.description, "Do this first.");
        assert!(!step.has_example());
    }

    #[test]
    fn test_tutorial_step_with_example() {
        let step = TutorialStep::new(1, "Step".to_string(), "Description".to_string())
            .with_example("code here".to_string());

        assert!(step.has_example());
        assert_eq!(step.example.unwrap(), "code here");
    }

    #[test]
    fn test_tutorial_step_with_expected_result() {
        let step = TutorialStep::new(1, "Step".to_string(), "Description".to_string())
            .with_expected_result("success".to_string());

        assert!(step.has_expected_result());
        assert_eq!(step.expected_result.unwrap(), "success");
    }

    #[test]
    fn test_tutorial_step_add_tip() {
        let mut step = TutorialStep::new(1, "Step".to_string(), "Description".to_string());
        step.add_tip("Tip 1".to_string());
        step.add_tip("Tip 2".to_string());

        assert_eq!(step.tip_count(), 2);
    }

    #[test]
    fn test_tutorial_step_word_count() {
        let step = TutorialStep::new(1, "One Two".to_string(), "Three Four Five".to_string());
        assert_eq!(step.word_count(), 5);
    }

    #[test]
    fn test_tutorial_step_word_count_with_example() {
        let step = TutorialStep::new(1, "One Two".to_string(), "Three Four".to_string())
            .with_example("Five Six Seven".to_string());

        assert_eq!(step.word_count(), 7);
    }

    #[test]
    fn test_tutorial_lesson_creation() {
        let lesson = TutorialLesson::new(1, "Lesson One".to_string(), "Introduction".to_string());
        assert_eq!(lesson.number, 1);
        assert_eq!(lesson.title, "Lesson One");
        assert_eq!(lesson.steps.len(), 0);
        assert_eq!(lesson.objectives.len(), 0);
    }

    #[test]
    fn test_tutorial_lesson_with_estimated_time() {
        let lesson = TutorialLesson::new(1, "Lesson".to_string(), "Intro".to_string())
            .with_estimated_time(30);

        assert_eq!(lesson.estimated_time_minutes, 30);
    }

    #[test]
    fn test_tutorial_lesson_add_objective() {
        let mut lesson = TutorialLesson::new(1, "Lesson".to_string(), "Intro".to_string());
        lesson.add_objective("Learn basics".to_string());
        lesson.add_objective("Practice".to_string());

        assert_eq!(lesson.objectives.len(), 2);
    }

    #[test]
    fn test_tutorial_lesson_add_step() {
        let mut lesson = TutorialLesson::new(1, "Lesson".to_string(), "Intro".to_string());
        let step = TutorialStep::new(1, "Step 1".to_string(), "Do this".to_string());

        lesson.add_step(step);
        assert_eq!(lesson.step_count(), 1);
    }

    #[test]
    fn test_tutorial_lesson_get_step() {
        let mut lesson = TutorialLesson::new(1, "Lesson".to_string(), "Intro".to_string());
        lesson.add_step(TutorialStep::new(1, "First".to_string(), "Do this".to_string()));
        lesson.add_step(TutorialStep::new(2, "Second".to_string(), "Then this".to_string()));

        assert!(lesson.get_step(1).is_some());
        assert!(lesson.get_step(2).is_some());
        assert!(lesson.get_step(3).is_none());
    }

    #[test]
    fn test_tutorial_lesson_word_count() {
        let lesson = TutorialLesson::new(1, "Lesson".to_string(), "one two three".to_string());
        assert_eq!(lesson.word_count(), 3);
    }

    #[test]
    fn test_tutorial_lesson_steps_with_examples() {
        let mut lesson = TutorialLesson::new(1, "Lesson".to_string(), "Intro".to_string());

        lesson.add_step(TutorialStep::new(1, "Step 1".to_string(), "Do".to_string())
            .with_example("code".to_string()));
        lesson.add_step(TutorialStep::new(2, "Step 2".to_string(), "Do".to_string()));
        lesson.add_step(TutorialStep::new(3, "Step 3".to_string(), "Do".to_string())
            .with_example("code".to_string()));

        assert_eq!(lesson.steps_with_examples(), 2);
    }

    #[test]
    fn test_tutorial_creation() {
        let tutorial = Tutorial::new("Getting Started".to_string(), "Basics".to_string());
        assert_eq!(tutorial.title, "Getting Started");
        assert_eq!(tutorial.category, "Basics");
        assert_eq!(tutorial.difficulty, "Beginner");
    }

    #[test]
    fn test_tutorial_with_description() {
        let tutorial = Tutorial::new("Guide".to_string(), "Cat".to_string())
            .with_description("A comprehensive guide".to_string());

        assert_eq!(tutorial.description, "A comprehensive guide");
    }

    #[test]
    fn test_tutorial_with_difficulty() {
        let tutorial = Tutorial::new("Guide".to_string(), "Cat".to_string())
            .with_difficulty("Advanced".to_string());

        assert_eq!(tutorial.difficulty, "Advanced");
    }

    #[test]
    fn test_tutorial_add_prerequisite() {
        let mut tutorial = Tutorial::new("Guide".to_string(), "Cat".to_string());
        tutorial.add_prerequisite("Basic knowledge".to_string());
        tutorial.add_prerequisite("Installed software".to_string());

        assert_eq!(tutorial.prerequisites.len(), 2);
    }

    #[test]
    fn test_tutorial_add_lesson() {
        let mut tutorial = Tutorial::new("Guide".to_string(), "Cat".to_string());
        let lesson = TutorialLesson::new(1, "Lesson 1".to_string(), "Intro".to_string());

        tutorial.add_lesson(lesson);
        assert_eq!(tutorial.lesson_count(), 1);
    }

    #[test]
    fn test_tutorial_add_tag() {
        let mut tutorial = Tutorial::new("Guide".to_string(), "Cat".to_string());
        tutorial.add_tag("beginner".to_string());
        tutorial.add_tag("interactive".to_string());

        assert_eq!(tutorial.tags.len(), 2);
    }

    #[test]
    fn test_tutorial_get_lesson() {
        let mut tutorial = Tutorial::new("Guide".to_string(), "Cat".to_string());
        tutorial.add_lesson(TutorialLesson::new(1, "L1".to_string(), "Intro".to_string()));
        tutorial.add_lesson(TutorialLesson::new(2, "L2".to_string(), "Intro".to_string()));

        assert!(tutorial.get_lesson(1).is_some());
        assert!(tutorial.get_lesson(3).is_none());
    }

    #[test]
    fn test_tutorial_find_lesson() {
        let mut tutorial = Tutorial::new("Guide".to_string(), "Cat".to_string());
        tutorial.add_lesson(TutorialLesson::new(1, "Introduction".to_string(), "Intro".to_string()));
        tutorial.add_lesson(TutorialLesson::new(2, "Advanced".to_string(), "Intro".to_string()));

        assert!(tutorial.find_lesson("Introduction").is_some());
        assert!(tutorial.find_lesson("Missing").is_none());
    }

    #[test]
    fn test_tutorial_total_estimated_time() {
        let mut tutorial = Tutorial::new("Guide".to_string(), "Cat".to_string());
        tutorial.add_lesson(TutorialLesson::new(1, "L1".to_string(), "Intro".to_string()).with_estimated_time(10));
        tutorial.add_lesson(TutorialLesson::new(2, "L2".to_string(), "Intro".to_string()).with_estimated_time(20));
        tutorial.add_lesson(TutorialLesson::new(3, "L3".to_string(), "Intro".to_string()).with_estimated_time(30));

        assert_eq!(tutorial.total_estimated_time(), 60);
    }

    #[test]
    fn test_tutorial_total_steps() {
        let mut tutorial = Tutorial::new("Guide".to_string(), "Cat".to_string());

        let mut lesson = TutorialLesson::new(1, "L1".to_string(), "Intro".to_string());
        lesson.add_step(TutorialStep::new(1, "Step 1".to_string(), "Do".to_string()));
        lesson.add_step(TutorialStep::new(2, "Step 2".to_string(), "Do".to_string()));
        tutorial.add_lesson(lesson);

        let mut lesson = TutorialLesson::new(2, "L2".to_string(), "Intro".to_string());
        lesson.add_step(TutorialStep::new(1, "Step 1".to_string(), "Do".to_string()));
        tutorial.add_lesson(lesson);

        assert_eq!(tutorial.total_steps(), 3);
    }

    #[test]
    fn test_tutorial_completion_percentage() {
        let mut tutorial = Tutorial::new("Guide".to_string(), "Cat".to_string());

        for i in 1..=5 {
            tutorial.add_lesson(TutorialLesson::new(i, format!("L{}", i), "Intro".to_string()));
        }

        assert_eq!(tutorial.completion_percentage(0), 0);
        assert_eq!(tutorial.completion_percentage(1), 20);
        assert_eq!(tutorial.completion_percentage(5), 100);
    }

    #[test]
    fn test_tutorial_completion_empty() {
        let tutorial = Tutorial::new("Guide".to_string(), "Cat".to_string());
        assert_eq!(tutorial.completion_percentage(0), 0);
    }

    #[test]
    fn test_tutorial_equality() {
        let t1 = Tutorial::new("Guide".to_string(), "Cat".to_string());
        let t2 = Tutorial::new("Guide".to_string(), "Cat".to_string());

        assert_eq!(t1, t2);
    }

    #[test]
    fn test_tutorial_inequality() {
        let t1 = Tutorial::new("Guide1".to_string(), "Cat".to_string());
        let t2 = Tutorial::new("Guide2".to_string(), "Cat".to_string());

        assert_ne!(t1, t2);
    }

    #[test]
    fn test_tutorial_error_display() {
        let err = TutorialError::LessonNotFound(1);
        assert_eq!(err.to_string(), "Lesson 1 not found");

        let err = TutorialError::StepNotFound(5);
        assert_eq!(err.to_string(), "Step 5 not found");
    }

    #[test]
    fn test_tutorial_error_clone_and_eq() {
        let err = TutorialError::InvalidDifficulty("Expert".to_string());
        let err_clone = err.clone();
        assert_eq!(err, err_clone);
    }

    #[test]
    fn test_complete_tutorial_structure() {
        let mut tutorial = Tutorial::new("Complete Guide".to_string(), "Advanced".to_string())
            .with_description("A full tutorial".to_string())
            .with_difficulty("Advanced".to_string());

        tutorial.add_prerequisite("Experience with basics".to_string());
        tutorial.add_tag("advanced".to_string());

        for i in 1..=3 {
            let mut lesson = TutorialLesson::new(i, format!("Lesson {}", i), format!("Introduction {}", i))
                .with_estimated_time(20);

            lesson.add_objective(format!("Learn concept {}", i));

            for j in 1..=3 {
                let mut step = TutorialStep::new(j, format!("Step {}", j), format!("Action {}", j))
                    .with_example(format!("code {}", j));
                step.add_tip(format!("Tip for step {}", j));
                lesson.add_step(step);
            }

            tutorial.add_lesson(lesson);
        }

        assert_eq!(tutorial.lesson_count(), 3);
        assert_eq!(tutorial.total_steps(), 9);
        assert_eq!(tutorial.total_estimated_time(), 60);
    }

    #[test]
    fn test_step_cloning() {
        let step = TutorialStep::new(1, "Step".to_string(), "Desc".to_string());
        let step_clone = step.clone();
        assert_eq!(step, step_clone);
    }

    #[test]
    fn test_lesson_cloning() {
        let lesson = TutorialLesson::new(1, "Lesson".to_string(), "Intro".to_string());
        let lesson_clone = lesson.clone();
        assert_eq!(lesson, lesson_clone);
    }

    #[test]
    fn test_tutorial_cloning() {
        let tutorial = Tutorial::new("Guide".to_string(), "Cat".to_string());
        let tutorial_clone = tutorial.clone();
        assert_eq!(tutorial, tutorial_clone);
    }
}
