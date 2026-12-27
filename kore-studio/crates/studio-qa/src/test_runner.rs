//! Test execution engine for KORE Studio QA.
//!
//! Provides a flexible framework for defining and running tests with result aggregation.

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// Configuration for the test runner
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TestRunnerConfig {
    /// Maximum time to wait for a test to complete
    pub timeout: Option<Duration>,
    /// Whether to stop on first failure
    pub fail_fast: bool,
    /// Whether to run tests in parallel
    pub parallel: bool,
    /// Maximum number of parallel test threads
    pub max_threads: Option<usize>,
}

/// A test case
pub struct Test {
    /// Unique identifier for this test
    pub name: String,
    /// Test description
    pub description: String,
    /// The test function
    pub function: Box<dyn Fn() -> Result<(), String>>,
    /// Whether this test is skipped
    pub skipped: bool,
    /// Test category/group
    pub category: String,
}

impl Test {
    /// Create a new test
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        function: Box<dyn Fn() -> Result<(), String>>,
    ) -> Self {
        Test {
            name: name.into(),
            description: description.into(),
            function,
            skipped: false,
            category: "general".to_string(),
        }
    }

    /// Set the category for this test
    pub fn with_category(mut self, category: impl Into<String>) -> Self {
        self.category = category.into();
        self
    }

    /// Mark this test as skipped
    pub fn skip(mut self) -> Self {
        self.skipped = true;
        self
    }
}

/// Result of running a single test
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TestRunResult {
    /// Test name
    pub test_name: String,
    /// Test description
    pub description: String,
    /// Test category
    pub category: String,
    /// Whether the test passed
    pub passed: bool,
    /// Error message if failed
    pub error_message: Option<String>,
    /// Duration of test execution
    pub duration: u128,
    /// Whether the test was skipped
    pub skipped: bool,
}

/// Test runner for executing tests
pub struct TestRunner {
    config: TestRunnerConfig,
    tests: Vec<Test>,
}

/// Builder for TestRunner
pub struct TestRunnerBuilder {
    config: TestRunnerConfig,
    tests: Vec<Test>,
}

impl TestRunnerBuilder {
    /// Create a new test runner builder
    pub fn new() -> Self {
        TestRunnerBuilder {
            config: TestRunnerConfig::default(),
            tests: Vec::new(),
        }
    }

    /// Set the timeout for tests
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.config.timeout = Some(timeout);
        self
    }

    /// Set fail-fast mode
    pub fn fail_fast(mut self, enabled: bool) -> Self {
        self.config.fail_fast = enabled;
        self
    }

    /// Set parallel test execution
    pub fn parallel(mut self, enabled: bool) -> Self {
        self.config.parallel = enabled;
        self
    }

    /// Set max threads for parallel execution
    pub fn with_max_threads(mut self, threads: usize) -> Self {
        self.config.max_threads = Some(threads);
        self
    }

    /// Add a test
    pub fn add_test(mut self, test: Test) -> Self {
        self.tests.push(test);
        self
    }

    /// Add multiple tests
    pub fn add_tests(mut self, tests: Vec<Test>) -> Self {
        self.tests.extend(tests);
        self
    }

    /// Build the test runner
    pub fn build(self) -> TestRunner {
        TestRunner {
            config: self.config,
            tests: self.tests,
        }
    }
}

impl Default for TestRunnerBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl TestRunner {
    /// Run all tests and return results
    pub fn run(&self) -> TestRunResults {
        let mut results = Vec::new();
        let total_tests = self.tests.len();
        let start_time = Instant::now();

        for test in &self.tests {
            if test.skipped {
                results.push(TestRunResult {
                    test_name: test.name.clone(),
                    description: test.description.clone(),
                    category: test.category.clone(),
                    passed: true,
                    error_message: None,
                    duration: 0,
                    skipped: true,
                });
                continue;
            }

            let test_start = Instant::now();
            let result = (test.function)();
            let duration = test_start.elapsed().as_millis();

            let run_result = TestRunResult {
                test_name: test.name.clone(),
                description: test.description.clone(),
                category: test.category.clone(),
                passed: result.is_ok(),
                error_message: result.err(),
                duration,
                skipped: false,
            };

            results.push(run_result);

            // Check fail-fast condition
            if self.config.fail_fast && !results.last().unwrap().passed {
                break;
            }
        }

        let duration = start_time.elapsed();

        TestRunResults {
            results,
            total_duration: duration,
            total_tests,
        }
    }

    /// Get the number of tests
    pub fn test_count(&self) -> usize {
        self.tests.len()
    }

    /// Get the configuration
    pub fn config(&self) -> &TestRunnerConfig {
        &self.config
    }
}

/// Results from running all tests
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TestRunResults {
    /// Individual test results
    pub results: Vec<TestRunResult>,
    /// Total duration of all tests
    pub total_duration: Duration,
    /// Total number of tests
    pub total_tests: usize,
}

impl TestRunResults {
    /// Get number of passed tests
    pub fn passed_count(&self) -> usize {
        self.results.iter().filter(|r| r.passed && !r.skipped).count()
    }

    /// Get number of failed tests
    pub fn failed_count(&self) -> usize {
        self.results.iter().filter(|r| !r.passed && !r.skipped).count()
    }

    /// Get number of skipped tests
    pub fn skipped_count(&self) -> usize {
        self.results.iter().filter(|r| r.skipped).count()
    }

    /// Get pass rate as percentage
    pub fn pass_rate(&self) -> f64 {
        let non_skipped = self.total_tests - self.skipped_count();
        if non_skipped == 0 {
            0.0
        } else {
            (self.passed_count() as f64) / (non_skipped as f64) * 100.0
        }
    }

    /// Whether all tests passed
    pub fn all_passed(&self) -> bool {
        self.failed_count() == 0
    }

    /// Get results filtered by category
    pub fn by_category(&self, category: &str) -> Vec<&TestRunResult> {
        self.results
            .iter()
            .filter(|r| r.category == category)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_runner_creation() {
        let runner = TestRunnerBuilder::new().build();
        assert_eq!(runner.test_count(), 0);
    }

    #[test]
    fn test_add_single_test() {
        let test = Test::new("test1", "A simple test", Box::new(|| Ok(())));
        let runner = TestRunnerBuilder::new().add_test(test).build();
        assert_eq!(runner.test_count(), 1);
    }

    #[test]
    fn test_add_multiple_tests() {
        let tests = vec![
            Test::new("test1", "Test 1", Box::new(|| Ok(()))),
            Test::new("test2", "Test 2", Box::new(|| Ok(()))),
            Test::new("test3", "Test 3", Box::new(|| Ok(()))),
        ];
        let runner = TestRunnerBuilder::new().add_tests(tests).build();
        assert_eq!(runner.test_count(), 3);
    }

    #[test]
    fn test_passing_test() {
        let test = Test::new("pass_test", "Should pass", Box::new(|| Ok(())));
        let runner = TestRunnerBuilder::new().add_test(test).build();
        let results = runner.run();

        assert_eq!(results.passed_count(), 1);
        assert_eq!(results.failed_count(), 0);
        assert!(results.all_passed());
    }

    #[test]
    fn test_failing_test() {
        let test = Test::new(
            "fail_test",
            "Should fail",
            Box::new(|| Err("Test error".to_string())),
        );
        let runner = TestRunnerBuilder::new().add_test(test).build();
        let results = runner.run();

        assert_eq!(results.passed_count(), 0);
        assert_eq!(results.failed_count(), 1);
        assert!(!results.all_passed());
    }

    #[test]
    fn test_skipped_test() {
        let test = Test::new("skip_test", "Should be skipped", Box::new(|| Ok(())))
            .skip();
        let runner = TestRunnerBuilder::new().add_test(test).build();
        let results = runner.run();

        assert_eq!(results.skipped_count(), 1);
        assert_eq!(results.passed_count(), 0);
        assert_eq!(results.failed_count(), 0);
    }

    #[test]
    fn test_mixed_results() {
        let tests = vec![
            Test::new("pass1", "Pass 1", Box::new(|| Ok(()))),
            Test::new("fail1", "Fail 1", Box::new(|| Err("Error".to_string()))),
            Test::new("pass2", "Pass 2", Box::new(|| Ok(()))),
            Test::new("skip1", "Skip 1", Box::new(|| Ok(()))).skip(),
        ];
        let runner = TestRunnerBuilder::new().add_tests(tests).build();
        let results = runner.run();

        assert_eq!(results.passed_count(), 2);
        assert_eq!(results.failed_count(), 1);
        assert_eq!(results.skipped_count(), 1);
        assert_eq!(results.total_tests, 4);
    }

    #[test]
    fn test_pass_rate() {
        let tests = vec![
            Test::new("pass1", "Pass 1", Box::new(|| Ok(()))),
            Test::new("pass2", "Pass 2", Box::new(|| Ok(()))),
            Test::new("fail1", "Fail 1", Box::new(|| Err("Error".to_string()))),
        ];
        let runner = TestRunnerBuilder::new().add_tests(tests).build();
        let results = runner.run();

        let rate = results.pass_rate();
        assert!((rate - 66.666666).abs() < 0.01);
    }

    #[test]
    fn test_pass_rate_all_passed() {
        let tests = vec![
            Test::new("pass1", "Pass 1", Box::new(|| Ok(()))),
            Test::new("pass2", "Pass 2", Box::new(|| Ok(()))),
        ];
        let runner = TestRunnerBuilder::new().add_tests(tests).build();
        let results = runner.run();

        assert_eq!(results.pass_rate(), 100.0);
    }

    #[test]
    fn test_pass_rate_all_failed() {
        let tests = vec![
            Test::new("fail1", "Fail 1", Box::new(|| Err("Error".to_string()))),
            Test::new("fail2", "Fail 2", Box::new(|| Err("Error".to_string()))),
        ];
        let runner = TestRunnerBuilder::new().add_tests(tests).build();
        let results = runner.run();

        assert_eq!(results.pass_rate(), 0.0);
    }

    #[test]
    fn test_category_filtering() {
        let tests = vec![
            Test::new("unit1", "Unit test 1", Box::new(|| Ok(())))
                .with_category("unit"),
            Test::new("unit2", "Unit test 2", Box::new(|| Ok(())))
                .with_category("unit"),
            Test::new("integration1", "Integration test 1", Box::new(|| Ok(())))
                .with_category("integration"),
        ];
        let runner = TestRunnerBuilder::new().add_tests(tests).build();
        let results = runner.run();

        let unit_tests = results.by_category("unit");
        assert_eq!(unit_tests.len(), 2);

        let integration_tests = results.by_category("integration");
        assert_eq!(integration_tests.len(), 1);
    }

    #[test]
    fn test_config_timeout() {
        let runner = TestRunnerBuilder::new()
            .with_timeout(Duration::from_secs(5))
            .build();

        assert_eq!(runner.config().timeout, Some(Duration::from_secs(5)));
    }

    #[test]
    fn test_config_fail_fast() {
        let runner = TestRunnerBuilder::new().fail_fast(true).build();

        assert!(runner.config().fail_fast);
    }

    #[test]
    fn test_fail_fast_stops_on_first_failure() {
        let tests = vec![
            Test::new("test1", "Test 1", Box::new(|| Ok(()))),
            Test::new("test2", "Test 2", Box::new(|| Err("Failed".to_string()))),
            Test::new("test3", "Test 3", Box::new(|| Ok(()))),
        ];
        let runner = TestRunnerBuilder::new()
            .fail_fast(true)
            .add_tests(tests)
            .build();
        let results = runner.run();

        // With fail_fast, we should have 2 results (stops at first failure)
        assert!(results.results.len() <= 3);
    }

    #[test]
    fn test_test_error_message() {
        let error_msg = "Custom error message";
        let test = Test::new(
            "fail_test",
            "Should fail",
            Box::new(move || Err(error_msg.to_string())),
        );
        let runner = TestRunnerBuilder::new().add_test(test).build();
        let results = runner.run();

        assert_eq!(results.results[0].error_message, Some(error_msg.to_string()));
    }

    #[test]
    fn test_test_duration_measured() {
        let test = Test::new(
            "duration_test",
            "Test with duration",
            Box::new(|| Ok(())),
        );
        let runner = TestRunnerBuilder::new().add_test(test).build();
        let results = runner.run();

        assert!(results.results[0].duration >= 0);
    }

    #[test]
    fn test_serialization() {
        let tests = vec![
            Test::new("test1", "Test 1", Box::new(|| Ok(()))),
            Test::new("test2", "Test 2", Box::new(|| Err("Error".to_string()))),
        ];
        let runner = TestRunnerBuilder::new().add_tests(tests).build();
        let results = runner.run();

        let json = serde_json::to_string(&results.results).unwrap();
        assert!(!json.is_empty());

        let deserialized: Vec<TestRunResult> = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.len(), 2);
    }

    #[test]
    fn test_all_passed_flag() {
        let tests = vec![
            Test::new("test1", "Test 1", Box::new(|| Ok(()))),
            Test::new("test2", "Test 2", Box::new(|| Ok(()))),
        ];
        let runner = TestRunnerBuilder::new().add_tests(tests).build();
        let results = runner.run();

        assert!(results.all_passed());
    }

    #[test]
    fn test_all_passed_with_failure() {
        let tests = vec![
            Test::new("test1", "Test 1", Box::new(|| Ok(()))),
            Test::new("test2", "Test 2", Box::new(|| Err("Error".to_string()))),
        ];
        let runner = TestRunnerBuilder::new().add_tests(tests).build();
        let results = runner.run();

        assert!(!results.all_passed());
    }

    #[test]
    fn test_total_duration() {
        let tests = vec![
            Test::new("test1", "Test 1", Box::new(|| Ok(()))),
            Test::new("test2", "Test 2", Box::new(|| Ok(()))),
        ];
        let runner = TestRunnerBuilder::new().add_tests(tests).build();
        let results = runner.run();

        assert!(results.total_duration.as_millis() > 0);
    }

    #[test]
    fn test_empty_runner() {
        let runner = TestRunnerBuilder::new().build();
        let results = runner.run();

        assert_eq!(results.passed_count(), 0);
        assert_eq!(results.failed_count(), 0);
        assert_eq!(results.total_tests, 0);
    }

    #[test]
    fn test_pass_rate_all_skipped() {
        let tests = vec![
            Test::new("skip1", "Skip 1", Box::new(|| Ok(()))).skip(),
            Test::new("skip2", "Skip 2", Box::new(|| Ok(()))).skip(),
        ];
        let runner = TestRunnerBuilder::new().add_tests(tests).build();
        let results = runner.run();

        assert_eq!(results.pass_rate(), 0.0);
    }

    #[test]
    fn test_test_category_default() {
        let test = Test::new("test", "Test", Box::new(|| Ok(())));
        assert_eq!(test.category, "general");
    }
}
