//! Test result reporting and analysis system.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Status of a test result
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum TestResultStatus {
    /// Test passed
    Passed,
    /// Test failed
    Failed,
    /// Test was skipped
    Skipped,
    /// Test had an error
    Error,
}

impl TestResultStatus {
    /// Get string representation
    pub fn as_str(&self) -> &'static str {
        match self {
            TestResultStatus::Passed => "Passed",
            TestResultStatus::Failed => "Failed",
            TestResultStatus::Skipped => "Skipped",
            TestResultStatus::Error => "Error",
        }
    }
}

/// A single test result
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TestResult {
    /// Test name
    pub name: String,
    /// Test description
    pub description: String,
    /// Status of the test
    pub status: TestResultStatus,
    /// Duration in milliseconds
    pub duration_ms: u128,
    /// Error message if failed
    pub error_message: Option<String>,
    /// Test category
    pub category: String,
    /// Test suite it belongs to
    pub suite: String,
}

impl TestResult {
    /// Create a new test result
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        status: TestResultStatus,
        duration_ms: u128,
    ) -> Self {
        TestResult {
            name: name.into(),
            description: description.into(),
            status,
            duration_ms,
            error_message: None,
            category: "general".to_string(),
            suite: "default".to_string(),
        }
    }

    /// Create a passed test result
    pub fn passed(name: impl Into<String>, duration_ms: u128) -> Self {
        Self::new(name, "", TestResultStatus::Passed, duration_ms)
    }

    /// Create a failed test result
    pub fn failed(name: impl Into<String>, error: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: String::new(),
            status: TestResultStatus::Failed,
            duration_ms: 0,
            error_message: Some(error.into()),
            category: "general".to_string(),
            suite: "default".to_string(),
        }
    }

    /// Create a skipped test result
    pub fn skipped(name: impl Into<String>) -> Self {
        Self::new(name, "", TestResultStatus::Skipped, 0)
    }

    /// Set the category
    pub fn with_category(mut self, category: impl Into<String>) -> Self {
        self.category = category.into();
        self
    }

    /// Set the suite
    pub fn with_suite(mut self, suite: impl Into<String>) -> Self {
        self.suite = suite.into();
        self
    }

    /// Set error message
    pub fn with_error(mut self, error: impl Into<String>) -> Self {
        self.error_message = Some(error.into());
        self
    }

    /// Set description
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }
}

/// A test report containing multiple test results
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TestReport {
    /// All test results
    pub results: Vec<TestResult>,
    /// Report generation timestamp
    pub generated_at: String,
    /// Total duration in milliseconds
    pub total_duration_ms: u128,
    /// Test environment/configuration
    pub environment: String,
}

impl TestReport {
    /// Create a new test report
    pub fn new(environment: impl Into<String>) -> Self {
        TestReport {
            results: Vec::new(),
            generated_at: chrono::Utc::now().to_rfc3339(),
            total_duration_ms: 0,
            environment: environment.into(),
        }
    }

    /// Add a test result
    pub fn add_result(mut self, result: TestResult) -> Self {
        self.results.push(result);
        self
    }

    /// Add multiple results
    pub fn add_results(mut self, results: Vec<TestResult>) -> Self {
        self.results.extend(results);
        self
    }

    /// Get total number of tests
    pub fn total_tests(&self) -> usize {
        self.results.len()
    }

    /// Get number of passed tests
    pub fn passed_count(&self) -> usize {
        self.results
            .iter()
            .filter(|r| r.status == TestResultStatus::Passed)
            .count()
    }

    /// Get number of failed tests
    pub fn failed_count(&self) -> usize {
        self.results
            .iter()
            .filter(|r| r.status == TestResultStatus::Failed)
            .count()
    }

    /// Get number of skipped tests
    pub fn skipped_count(&self) -> usize {
        self.results
            .iter()
            .filter(|r| r.status == TestResultStatus::Skipped)
            .count()
    }

    /// Get number of error tests
    pub fn error_count(&self) -> usize {
        self.results
            .iter()
            .filter(|r| r.status == TestResultStatus::Error)
            .count()
    }

    /// Calculate pass rate percentage
    pub fn pass_rate(&self) -> f64 {
        let non_skipped = self.total_tests() - self.skipped_count();
        if non_skipped == 0 {
            0.0
        } else {
            (self.passed_count() as f64) / (non_skipped as f64) * 100.0
        }
    }

    /// Get all passed results
    pub fn passed_results(&self) -> Vec<&TestResult> {
        self.results
            .iter()
            .filter(|r| r.status == TestResultStatus::Passed)
            .collect()
    }

    /// Get all failed results
    pub fn failed_results(&self) -> Vec<&TestResult> {
        self.results
            .iter()
            .filter(|r| r.status == TestResultStatus::Failed)
            .collect()
    }

    /// Get all skipped results
    pub fn skipped_results(&self) -> Vec<&TestResult> {
        self.results
            .iter()
            .filter(|r| r.status == TestResultStatus::Skipped)
            .collect()
    }

    /// Get results by category
    pub fn by_category(&self, category: &str) -> Vec<&TestResult> {
        self.results
            .iter()
            .filter(|r| r.category == category)
            .collect()
    }

    /// Get results by suite
    pub fn by_suite(&self, suite: &str) -> Vec<&TestResult> {
        self.results
            .iter()
            .filter(|r| r.suite == suite)
            .collect()
    }

    /// Get slowest tests
    pub fn slowest_tests(&self, limit: usize) -> Vec<&TestResult> {
        let mut sorted = self.results.iter().collect::<Vec<_>>();
        sorted.sort_by(|a, b| b.duration_ms.cmp(&a.duration_ms));
        sorted.into_iter().take(limit).collect()
    }

    /// Get fastest tests
    pub fn fastest_tests(&self, limit: usize) -> Vec<&TestResult> {
        let mut sorted = self.results.iter().collect::<Vec<_>>();
        sorted.sort_by(|a, b| a.duration_ms.cmp(&b.duration_ms));
        sorted.into_iter().take(limit).collect()
    }

    /// Get average test duration
    pub fn average_duration_ms(&self) -> f64 {
        if self.results.is_empty() {
            0.0
        } else {
            let sum: u128 = self.results.iter().map(|r| r.duration_ms).sum();
            sum as f64 / self.results.len() as f64
        }
    }

    /// Generate a text summary
    pub fn summary(&self) -> String {
        format!(
            "Test Report\n\
             Environment: {}\n\
             Total Tests: {}\n\
             Passed: {}\n\
             Failed: {}\n\
             Skipped: {}\n\
             Errors: {}\n\
             Pass Rate: {:.2}%\n\
             Total Duration: {}ms\n\
             Average Duration: {:.2}ms",
            self.environment,
            self.total_tests(),
            self.passed_count(),
            self.failed_count(),
            self.skipped_count(),
            self.error_count(),
            self.pass_rate(),
            self.total_duration_ms,
            self.average_duration_ms()
        )
    }

    /// Check if all tests passed
    pub fn all_passed(&self) -> bool {
        self.failed_count() == 0 && self.error_count() == 0
    }

    /// Get statistics by category
    pub fn category_stats(&self) -> HashMap<String, CategoryStats> {
        let mut stats: HashMap<String, CategoryStats> = HashMap::new();

        for result in &self.results {
            let entry = stats
                .entry(result.category.clone())
                .or_insert_with(CategoryStats::new);
            entry.total += 1;
            match result.status {
                TestResultStatus::Passed => entry.passed += 1,
                TestResultStatus::Failed => entry.failed += 1,
                TestResultStatus::Skipped => entry.skipped += 1,
                TestResultStatus::Error => entry.errors += 1,
            }
            entry.total_duration_ms += result.duration_ms;
        }

        stats
    }

    /// Get statistics by suite
    pub fn suite_stats(&self) -> HashMap<String, SuiteStats> {
        let mut stats: HashMap<String, SuiteStats> = HashMap::new();

        for result in &self.results {
            let entry = stats
                .entry(result.suite.clone())
                .or_insert_with(SuiteStats::new);
            entry.total += 1;
            match result.status {
                TestResultStatus::Passed => entry.passed += 1,
                TestResultStatus::Failed => entry.failed += 1,
                TestResultStatus::Skipped => entry.skipped += 1,
                TestResultStatus::Error => entry.errors += 1,
            }
            entry.total_duration_ms += result.duration_ms;
        }

        stats
    }
}

/// Statistics for a category
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CategoryStats {
    /// Total tests in category
    pub total: usize,
    /// Passed tests
    pub passed: usize,
    /// Failed tests
    pub failed: usize,
    /// Skipped tests
    pub skipped: usize,
    /// Tests with errors
    pub errors: usize,
    /// Total duration in milliseconds
    pub total_duration_ms: u128,
}

impl CategoryStats {
    /// Create new category stats
    pub fn new() -> Self {
        CategoryStats::default()
    }

    /// Get pass rate
    pub fn pass_rate(&self) -> f64 {
        let non_skipped = self.total - self.skipped;
        if non_skipped == 0 {
            0.0
        } else {
            (self.passed as f64) / (non_skipped as f64) * 100.0
        }
    }

    /// Get average duration
    pub fn average_duration_ms(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.total_duration_ms as f64 / self.total as f64
        }
    }
}

/// Statistics for a test suite
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SuiteStats {
    /// Total tests in suite
    pub total: usize,
    /// Passed tests
    pub passed: usize,
    /// Failed tests
    pub failed: usize,
    /// Skipped tests
    pub skipped: usize,
    /// Tests with errors
    pub errors: usize,
    /// Total duration in milliseconds
    pub total_duration_ms: u128,
}

impl SuiteStats {
    /// Create new suite stats
    pub fn new() -> Self {
        SuiteStats::default()
    }

    /// Get pass rate
    pub fn pass_rate(&self) -> f64 {
        let non_skipped = self.total - self.skipped;
        if non_skipped == 0 {
            0.0
        } else {
            (self.passed as f64) / (non_skipped as f64) * 100.0
        }
    }

    /// Get average duration
    pub fn average_duration_ms(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.total_duration_ms as f64 / self.total as f64
        }
    }
}

/// Builder for TestReport
pub struct TestReportBuilder {
    report: TestReport,
}

impl TestReportBuilder {
    /// Create a new report builder
    pub fn new(environment: impl Into<String>) -> Self {
        TestReportBuilder {
            report: TestReport::new(environment),
        }
    }

    /// Add a test result
    pub fn add_result(mut self, result: TestResult) -> Self {
        self.report.results.push(result);
        self
    }

    /// Add multiple results
    pub fn add_results(mut self, results: Vec<TestResult>) -> Self {
        self.report.results.extend(results);
        self
    }

    /// Set total duration
    pub fn with_total_duration(mut self, duration_ms: u128) -> Self {
        self.report.total_duration_ms = duration_ms;
        self
    }

    /// Build the report
    pub fn build(self) -> TestReport {
        self.report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_result_status_string() {
        assert_eq!(TestResultStatus::Passed.as_str(), "Passed");
        assert_eq!(TestResultStatus::Failed.as_str(), "Failed");
        assert_eq!(TestResultStatus::Skipped.as_str(), "Skipped");
        assert_eq!(TestResultStatus::Error.as_str(), "Error");
    }

    #[test]
    fn test_create_test_result() {
        let result =
            TestResult::new("test1", "A test", TestResultStatus::Passed, 100);

        assert_eq!(result.name, "test1");
        assert_eq!(result.status, TestResultStatus::Passed);
        assert_eq!(result.duration_ms, 100);
    }

    #[test]
    fn test_passed_result() {
        let result = TestResult::passed("test1", 50);

        assert_eq!(result.status, TestResultStatus::Passed);
        assert_eq!(result.duration_ms, 50);
    }

    #[test]
    fn test_failed_result() {
        let result = TestResult::failed("test1", "Assertion failed");

        assert_eq!(result.status, TestResultStatus::Failed);
        assert_eq!(result.error_message, Some("Assertion failed".to_string()));
    }

    #[test]
    fn test_skipped_result() {
        let result = TestResult::skipped("test1");

        assert_eq!(result.status, TestResultStatus::Skipped);
    }

    #[test]
    fn test_result_with_category() {
        let result = TestResult::passed("test1", 100)
            .with_category("unit");

        assert_eq!(result.category, "unit");
    }

    #[test]
    fn test_result_with_suite() {
        let result = TestResult::passed("test1", 100)
            .with_suite("core");

        assert_eq!(result.suite, "core");
    }

    #[test]
    fn test_result_with_error() {
        let result = TestResult::passed("test1", 100)
            .with_error("Some error");

        assert_eq!(result.error_message, Some("Some error".to_string()));
    }

    #[test]
    fn test_create_report() {
        let report = TestReport::new("Linux");

        assert_eq!(report.environment, "Linux");
        assert_eq!(report.total_tests(), 0);
    }

    #[test]
    fn test_add_result_to_report() {
        let result = TestResult::passed("test1", 100);
        let report = TestReport::new("Linux").add_result(result);

        assert_eq!(report.total_tests(), 1);
    }

    #[test]
    fn test_add_multiple_results_to_report() {
        let results = vec![
            TestResult::passed("test1", 100),
            TestResult::passed("test2", 150),
            TestResult::failed("test3", "Error"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert_eq!(report.total_tests(), 3);
    }

    #[test]
    fn test_passed_count() {
        let results = vec![
            TestResult::passed("test1", 100),
            TestResult::passed("test2", 150),
            TestResult::failed("test3", "Error"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert_eq!(report.passed_count(), 2);
    }

    #[test]
    fn test_failed_count() {
        let results = vec![
            TestResult::passed("test1", 100),
            TestResult::failed("test2", "Error"),
            TestResult::failed("test3", "Error"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert_eq!(report.failed_count(), 2);
    }

    #[test]
    fn test_skipped_count() {
        let results = vec![
            TestResult::passed("test1", 100),
            TestResult::skipped("test2"),
            TestResult::skipped("test3"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert_eq!(report.skipped_count(), 2);
    }

    #[test]
    fn test_error_count() {
        let results = vec![
            TestResult::new("test1", "", TestResultStatus::Error, 100),
            TestResult::passed("test2", 100),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert_eq!(report.error_count(), 1);
    }

    #[test]
    fn test_pass_rate() {
        let results = vec![
            TestResult::passed("test1", 100),
            TestResult::passed("test2", 100),
            TestResult::failed("test3", "Error"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        let rate = report.pass_rate();
        assert!((rate - 66.666666).abs() < 0.01);
    }

    #[test]
    fn test_pass_rate_all_passed() {
        let results = vec![
            TestResult::passed("test1", 100),
            TestResult::passed("test2", 100),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert_eq!(report.pass_rate(), 100.0);
    }

    #[test]
    fn test_pass_rate_all_skipped() {
        let results = vec![
            TestResult::skipped("test1"),
            TestResult::skipped("test2"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert_eq!(report.pass_rate(), 0.0);
    }

    #[test]
    fn test_all_passed() {
        let results = vec![
            TestResult::passed("test1", 100),
            TestResult::passed("test2", 100),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert!(report.all_passed());
    }

    #[test]
    fn test_all_passed_with_failure() {
        let results = vec![
            TestResult::passed("test1", 100),
            TestResult::failed("test2", "Error"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert!(!report.all_passed());
    }

    #[test]
    fn test_passed_results() {
        let results = vec![
            TestResult::passed("test1", 100),
            TestResult::passed("test2", 100),
            TestResult::failed("test3", "Error"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert_eq!(report.passed_results().len(), 2);
    }

    #[test]
    fn test_failed_results() {
        let results = vec![
            TestResult::passed("test1", 100),
            TestResult::failed("test2", "Error"),
            TestResult::failed("test3", "Error"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert_eq!(report.failed_results().len(), 2);
    }

    #[test]
    fn test_skipped_results() {
        let results = vec![
            TestResult::passed("test1", 100),
            TestResult::skipped("test2"),
            TestResult::skipped("test3"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert_eq!(report.skipped_results().len(), 2);
    }

    #[test]
    fn test_by_category() {
        let results = vec![
            TestResult::passed("test1", 100).with_category("unit"),
            TestResult::passed("test2", 100).with_category("unit"),
            TestResult::passed("test3", 100).with_category("integration"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert_eq!(report.by_category("unit").len(), 2);
        assert_eq!(report.by_category("integration").len(), 1);
    }

    #[test]
    fn test_by_suite() {
        let results = vec![
            TestResult::passed("test1", 100).with_suite("core"),
            TestResult::passed("test2", 100).with_suite("core"),
            TestResult::passed("test3", 100).with_suite("extra"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert_eq!(report.by_suite("core").len(), 2);
        assert_eq!(report.by_suite("extra").len(), 1);
    }

    #[test]
    fn test_slowest_tests() {
        let results = vec![
            TestResult::passed("test1", 50),
            TestResult::passed("test2", 150),
            TestResult::passed("test3", 100),
        ];
        let report = TestReport::new("Linux").add_results(results);

        let slowest = report.slowest_tests(2);
        assert_eq!(slowest.len(), 2);
        assert_eq!(slowest[0].duration_ms, 150);
    }

    #[test]
    fn test_fastest_tests() {
        let results = vec![
            TestResult::passed("test1", 150),
            TestResult::passed("test2", 50),
            TestResult::passed("test3", 100),
        ];
        let report = TestReport::new("Linux").add_results(results);

        let fastest = report.fastest_tests(2);
        assert_eq!(fastest.len(), 2);
        assert_eq!(fastest[0].duration_ms, 50);
    }

    #[test]
    fn test_average_duration() {
        let results = vec![
            TestResult::passed("test1", 100),
            TestResult::passed("test2", 200),
            TestResult::passed("test3", 300),
        ];
        let report = TestReport::new("Linux").add_results(results);

        assert_eq!(report.average_duration_ms(), 200.0);
    }

    #[test]
    fn test_summary() {
        let results = vec![
            TestResult::passed("test1", 100),
            TestResult::failed("test2", "Error"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        let summary = report.summary();
        assert!(summary.contains("Test Report"));
        assert!(summary.contains("Linux"));
    }

    #[test]
    fn test_category_stats() {
        let results = vec![
            TestResult::passed("test1", 100).with_category("unit"),
            TestResult::passed("test2", 100).with_category("unit"),
            TestResult::failed("test3", "Error").with_category("integration"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        let stats = report.category_stats();
        assert!(stats.contains_key("unit"));
        assert!(stats.contains_key("integration"));
        assert_eq!(stats["unit"].total, 2);
        assert_eq!(stats["integration"].total, 1);
    }

    #[test]
    fn test_suite_stats() {
        let results = vec![
            TestResult::passed("test1", 100).with_suite("core"),
            TestResult::passed("test2", 100).with_suite("core"),
            TestResult::failed("test3", "Error").with_suite("extra"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        let stats = report.suite_stats();
        assert!(stats.contains_key("core"));
        assert!(stats.contains_key("extra"));
        assert_eq!(stats["core"].total, 2);
    }

    #[test]
    fn test_category_stats_pass_rate() {
        let mut stats = CategoryStats::new();
        stats.total = 3;
        stats.passed = 2;
        stats.failed = 1;

        assert!((stats.pass_rate() - 66.666666).abs() < 0.01);
    }

    #[test]
    fn test_category_stats_average_duration() {
        let mut stats = CategoryStats::new();
        stats.total = 2;
        stats.total_duration_ms = 200;

        assert_eq!(stats.average_duration_ms(), 100.0);
    }

    #[test]
    fn test_suite_stats_pass_rate() {
        let mut stats = SuiteStats::new();
        stats.total = 2;
        stats.passed = 2;

        assert_eq!(stats.pass_rate(), 100.0);
    }

    #[test]
    fn test_test_report_builder() {
        let report = TestReportBuilder::new("Windows")
            .add_result(TestResult::passed("test1", 100))
            .add_result(TestResult::failed("test2", "Error"))
            .with_total_duration(200)
            .build();

        assert_eq!(report.total_tests(), 2);
        assert_eq!(report.total_duration_ms, 200);
    }

    #[test]
    fn test_serialization() {
        let results = vec![
            TestResult::passed("test1", 100),
            TestResult::failed("test2", "Error"),
        ];
        let report = TestReport::new("Linux").add_results(results);

        let json = serde_json::to_string(&report).unwrap();
        let deserialized: TestReport = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.total_tests(), 2);
    }

    #[test]
    fn test_comprehensive_report() {
        let results = vec![
            TestResult::passed("unit1", 50).with_category("unit").with_suite("core"),
            TestResult::passed("unit2", 60).with_category("unit").with_suite("core"),
            TestResult::failed("integration1", "Timeout").with_category("integration").with_suite("system"),
            TestResult::skipped("perf1").with_category("performance").with_suite("benchmarks"),
        ];

        let report = TestReportBuilder::new("CI/CD Pipeline")
            .add_results(results)
            .with_total_duration(170)
            .build();

        assert_eq!(report.passed_count(), 2);
        assert_eq!(report.failed_count(), 1);
        assert_eq!(report.skipped_count(), 1);
        assert_eq!(report.total_duration_ms, 170);

        let category_stats = report.category_stats();
        assert_eq!(category_stats["unit"].total, 2);
        assert_eq!(category_stats["integration"].total, 1);

        let suite_stats = report.suite_stats();
        assert_eq!(suite_stats["core"].total, 2);
    }

    #[test]
    fn test_empty_report() {
        let report = TestReport::new("Test");
        assert_eq!(report.total_tests(), 0);
        assert_eq!(report.passed_count(), 0);
        assert_eq!(report.average_duration_ms(), 0.0);
    }

    #[test]
    fn test_result_with_description() {
        let result = TestResult::passed("test", 100)
            .with_description("This is a test");

        assert_eq!(result.description, "This is a test");
    }
}
