//! KORE Studio QA and Testing System
//!
//! A comprehensive quality assurance framework for KORE Studio with:
//! - `test_runner`: Flexible test execution engine with result aggregation
//! - `bug_tracker`: Issue tracking and management system
//! - `test_reporting`: Test result reporting and analysis

pub mod bug_tracker;
pub mod test_reporting;
pub mod test_runner;

pub use bug_tracker::{BugReport, BugReporter, BugSeverity, BugStatus};
pub use test_reporting::{TestReport, TestReportBuilder, TestResult, TestResultStatus};
pub use test_runner::{Test, TestRunner, TestRunnerBuilder, TestRunnerConfig};
