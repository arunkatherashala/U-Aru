//! Error handling and handler configuration.
//!
//! This module provides error handling infrastructure with support for custom handlers,
//! error chains, and configurable behavior.

use crate::{ErrorContext, StudioError};
use serde::{Deserialize, Serialize};

/// Configuration for error handling behavior.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandlerConfig {
    pub panic_on_critical: bool,
    pub log_to_file: bool,
    pub log_file_path: Option<String>,
    pub max_errors_stored: usize,
    pub include_stack_trace: bool,
    pub auto_recovery_enabled: bool,
}

impl Default for HandlerConfig {
    fn default() -> Self {
        HandlerConfig {
            panic_on_critical: false,
            log_to_file: false,
            log_file_path: None,
            max_errors_stored: 100,
            include_stack_trace: true,
            auto_recovery_enabled: true,
        }
    }
}

impl HandlerConfig {
    pub fn with_panic_on_critical(mut self, panic: bool) -> Self {
        self.panic_on_critical = panic;
        self
    }

    pub fn with_log_to_file(mut self, log: bool) -> Self {
        self.log_to_file = log;
        self
    }

    pub fn with_log_file_path(mut self, path: impl Into<String>) -> Self {
        self.log_file_path = Some(path.into());
        self.log_to_file = true;
        self
    }

    pub fn with_max_errors_stored(mut self, max: usize) -> Self {
        self.max_errors_stored = max;
        self
    }

    pub fn with_stack_trace(mut self, include: bool) -> Self {
        self.include_stack_trace = include;
        self
    }

    pub fn with_auto_recovery(mut self, enabled: bool) -> Self {
        self.auto_recovery_enabled = enabled;
        self
    }
}

/// Error handler for managing error events.
pub struct ErrorHandler {
    config: HandlerConfig,
    errors: Vec<ErrorEntry>,
    context_stack: Vec<ErrorContext>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ErrorEntry {
    error: StudioError,
    context: Option<ErrorContext>,
    timestamp: u64,
}

impl ErrorHandler {
    pub fn new(config: HandlerConfig) -> Self {
        ErrorHandler {
            config,
            errors: Vec::new(),
            context_stack: Vec::new(),
        }
    }

    /// Create a builder for constructing an ErrorHandler.
    pub fn builder() -> ErrorHandlerBuilder {
        ErrorHandlerBuilder::default()
    }

    /// Handle an error.
    pub fn handle(&mut self, error: StudioError) {
        self.handle_with_context(error, None);
    }

    /// Handle an error with context.
    pub fn handle_with_context(&mut self, error: StudioError, context: Option<ErrorContext>) {
        if self.config.panic_on_critical && error.is_critical() {
            panic!("Critical error: {}", error);
        }

        let entry = ErrorEntry {
            error: error.clone(),
            context,
            timestamp: get_error_timestamp(),
        };

        self.errors.push(entry);

        if self.errors.len() > self.config.max_errors_stored {
            self.errors.remove(0);
        }
    }

    /// Push a context onto the stack.
    pub fn push_context(&mut self, context: ErrorContext) {
        self.context_stack.push(context);
    }

    /// Pop a context from the stack.
    pub fn pop_context(&mut self) -> Option<ErrorContext> {
        self.context_stack.pop()
    }

    /// Get the current context.
    pub fn current_context(&self) -> Option<&ErrorContext> {
        self.context_stack.last()
    }

    /// Get all errors.
    pub fn get_errors(&self) -> &[ErrorEntry] {
        &self.errors
    }

    /// Get the last error.
    pub fn get_last_error(&self) -> Option<&StudioError> {
        self.errors.last().map(|e| &e.error)
    }

    /// Get critical errors.
    pub fn get_critical_errors(&self) -> Vec<&StudioError> {
        self.errors
            .iter()
            .filter(|e| e.error.is_critical())
            .map(|e| &e.error)
            .collect()
    }

    /// Get recoverable errors.
    pub fn get_recoverable_errors(&self) -> Vec<&StudioError> {
        self.errors
            .iter()
            .filter(|e| e.error.is_recoverable())
            .map(|e| &e.error)
            .collect()
    }

    /// Clear all errors.
    pub fn clear_errors(&mut self) {
        self.errors.clear();
    }

    /// Clear all contexts.
    pub fn clear_contexts(&mut self) {
        self.context_stack.clear();
    }

    /// Get the error count.
    pub fn error_count(&self) -> usize {
        self.errors.len()
    }

    /// Check if there are any errors.
    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    /// Check if there are any critical errors.
    pub fn has_critical_errors(&self) -> bool {
        self.errors.iter().any(|e| e.error.is_critical())
    }

    /// Get context stack depth.
    pub fn context_depth(&self) -> usize {
        self.context_stack.len()
    }

    /// Format all errors as a string.
    pub fn format_errors(&self) -> String {
        self.errors
            .iter()
            .map(|e| format!("[{}] {}", get_error_timestamp(), e.error))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Get configuration.
    pub fn config(&self) -> &HandlerConfig {
        &self.config
    }
}

/// Builder for ErrorHandler.
pub struct ErrorHandlerBuilder {
    config: HandlerConfig,
}

impl Default for ErrorHandlerBuilder {
    fn default() -> Self {
        ErrorHandlerBuilder {
            config: HandlerConfig::default(),
        }
    }
}

impl ErrorHandlerBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_panic_on_critical(mut self, panic: bool) -> Self {
        self.config.panic_on_critical = panic;
        self
    }

    pub fn with_log_to_file(mut self, log: bool) -> Self {
        self.config.log_to_file = log;
        self
    }

    pub fn with_log_file_path(mut self, path: impl Into<String>) -> Self {
        self.config.log_file_path = Some(path.into());
        self.config.log_to_file = true;
        self
    }

    pub fn with_max_errors_stored(mut self, max: usize) -> Self {
        self.config.max_errors_stored = max;
        self
    }

    pub fn with_stack_trace(mut self, include: bool) -> Self {
        self.config.include_stack_trace = include;
        self
    }

    pub fn with_auto_recovery(mut self, enabled: bool) -> Self {
        self.config.auto_recovery_enabled = enabled;
        self
    }

    pub fn build(self) -> ErrorHandler {
        ErrorHandler::new(self.config)
    }
}

/// Get current error timestamp.
fn get_error_timestamp() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};

    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_handler_config_creation() {
        let config = HandlerConfig::default();
        assert!(!config.panic_on_critical);
        assert!(!config.log_to_file);
        assert_eq!(config.max_errors_stored, 100);
    }

    #[test]
    fn test_handler_config_with_panic_on_critical() {
        let config = HandlerConfig::default().with_panic_on_critical(true);
        assert!(config.panic_on_critical);
    }

    #[test]
    fn test_handler_config_with_log_to_file() {
        let config = HandlerConfig::default()
            .with_log_to_file(true);
        assert!(config.log_to_file);
    }

    #[test]
    fn test_handler_config_with_log_file_path() {
        let config = HandlerConfig::default()
            .with_log_file_path("/tmp/errors.log");
        assert!(config.log_to_file);
        assert_eq!(config.log_file_path, Some("/tmp/errors.log".to_string()));
    }

    #[test]
    fn test_handler_config_with_max_errors_stored() {
        let config = HandlerConfig::default()
            .with_max_errors_stored(500);
        assert_eq!(config.max_errors_stored, 500);
    }

    #[test]
    fn test_handler_config_with_stack_trace() {
        let config = HandlerConfig::default()
            .with_stack_trace(false);
        assert!(!config.include_stack_trace);
    }

    #[test]
    fn test_handler_config_with_auto_recovery() {
        let config = HandlerConfig::default()
            .with_auto_recovery(false);
        assert!(!config.auto_recovery_enabled);
    }

    #[test]
    fn test_error_handler_creation() {
        let handler = ErrorHandler::new(HandlerConfig::default());
        assert_eq!(handler.error_count(), 0);
        assert!(!handler.has_errors());
    }

    #[test]
    fn test_error_handler_handle() {
        let mut handler = ErrorHandler::new(HandlerConfig::default());
        handler.handle(StudioError::warning("test"));
        assert_eq!(handler.error_count(), 1);
        assert!(handler.has_errors());
    }

    #[test]
    fn test_error_handler_get_last_error() {
        let mut handler = ErrorHandler::new(HandlerConfig::default());
        handler.handle(StudioError::warning("first"));
        handler.handle(StudioError::critical("second"));

        let last = handler.get_last_error();
        assert!(last.is_some());
        assert!(last.unwrap().is_critical());
    }

    #[test]
    fn test_error_handler_get_critical_errors() {
        let mut handler = ErrorHandler::new(HandlerConfig::default());
        handler.handle(StudioError::warning("w"));
        handler.handle(StudioError::critical("c"));
        handler.handle(StudioError::recoverable("r"));

        let critical = handler.get_critical_errors();
        assert_eq!(critical.len(), 1);
    }

    #[test]
    fn test_error_handler_get_recoverable_errors() {
        let mut handler = ErrorHandler::new(HandlerConfig::default());
        handler.handle(StudioError::warning("w"));
        handler.handle(StudioError::critical("c"));
        handler.handle(StudioError::recoverable("r"));

        let recoverable = handler.get_recoverable_errors();
        assert!(recoverable.len() >= 2);
    }

    #[test]
    fn test_error_handler_clear_errors() {
        let mut handler = ErrorHandler::new(HandlerConfig::default());
        handler.handle(StudioError::warning("test"));
        assert_eq!(handler.error_count(), 1);

        handler.clear_errors();
        assert_eq!(handler.error_count(), 0);
    }

    #[test]
    fn test_error_handler_has_critical_errors() {
        let mut handler = ErrorHandler::new(HandlerConfig::default());
        handler.handle(StudioError::warning("w"));
        assert!(!handler.has_critical_errors());

        handler.handle(StudioError::critical("c"));
        assert!(handler.has_critical_errors());
    }

    #[test]
    fn test_error_handler_push_pop_context() {
        let mut handler = ErrorHandler::new(HandlerConfig::default());
        let ctx = ErrorContext::new("test");
        handler.push_context(ctx);

        assert_eq!(handler.context_depth(), 1);
        assert!(handler.current_context().is_some());

        let popped = handler.pop_context();
        assert!(popped.is_some());
        assert_eq!(handler.context_depth(), 0);
    }

    #[test]
    fn test_error_handler_clear_contexts() {
        let mut handler = ErrorHandler::new(HandlerConfig::default());
        handler.push_context(ErrorContext::new("ctx1"));
        handler.push_context(ErrorContext::new("ctx2"));

        assert_eq!(handler.context_depth(), 2);
        handler.clear_contexts();
        assert_eq!(handler.context_depth(), 0);
    }

    #[test]
    fn test_error_handler_builder() {
        let handler = ErrorHandler::builder()
            .with_max_errors_stored(200)
            .with_panic_on_critical(true)
            .build();

        assert_eq!(handler.config().max_errors_stored, 200);
        assert!(handler.config().panic_on_critical);
    }

    #[test]
    fn test_error_handler_builder_default() {
        let handler = ErrorHandler::builder().build();
        assert_eq!(handler.error_count(), 0);
    }

    #[test]
    fn test_error_handler_max_errors_cap() {
        let config = HandlerConfig::default()
            .with_max_errors_stored(3);
        let mut handler = ErrorHandler::new(config);

        handler.handle(StudioError::warning("1"));
        handler.handle(StudioError::warning("2"));
        handler.handle(StudioError::warning("3"));
        handler.handle(StudioError::warning("4"));

        assert_eq!(handler.error_count(), 3);
    }

    #[test]
    fn test_error_handler_format_errors() {
        let mut handler = ErrorHandler::new(HandlerConfig::default());
        handler.handle(StudioError::warning("test1"));
        handler.handle(StudioError::critical("test2"));

        let formatted = handler.format_errors();
        assert!(formatted.contains("test1"));
        assert!(formatted.contains("test2"));
    }

    #[test]
    fn test_error_handler_handle_with_context() {
        let mut handler = ErrorHandler::new(HandlerConfig::default());
        let ctx = ErrorContext::new("operation");
        handler.handle_with_context(StudioError::warning("test"), Some(ctx));

        assert_eq!(handler.error_count(), 1);
    }

    #[test]
    fn test_error_handler_nested_contexts() {
        let mut handler = ErrorHandler::new(HandlerConfig::default());
        handler.push_context(ErrorContext::new("outer"));
        handler.push_context(ErrorContext::new("inner"));

        assert_eq!(handler.context_depth(), 2);
        assert_eq!(handler.current_context().unwrap().operation, "inner");

        handler.pop_context();
        assert_eq!(handler.current_context().unwrap().operation, "outer");
    }
}
