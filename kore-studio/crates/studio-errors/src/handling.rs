//! Error handling and handler configuration.

use crate::{ErrorContext, StudioError};
use serde::{Deserialize, Serialize};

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
    pub fn with_panic_on_critical(mut self, panic: bool) -> Self { self.panic_on_critical = panic; self }
    pub fn with_log_to_file(mut self, log: bool) -> Self { self.log_to_file = log; self }
    pub fn with_log_file_path(mut self, path: impl Into<String>) -> Self { self.log_file_path = Some(path.into()); self.log_to_file = true; self }
    pub fn with_max_errors_stored(mut self, max: usize) -> Self { self.max_errors_stored = max; self }
    pub fn with_stack_trace(mut self, include: bool) -> Self { self.include_stack_trace = include; self }
    pub fn with_auto_recovery(mut self, enabled: bool) -> Self { self.auto_recovery_enabled = enabled; self }
}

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
        ErrorHandler { config, errors: Vec::new(), context_stack: Vec::new() }
    }

    pub fn builder() -> ErrorHandlerBuilder { ErrorHandlerBuilder::default() }

    pub fn handle(&mut self, error: StudioError) {
        self.handle_with_context(error, None);
    }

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

    pub fn push_context(&mut self, context: ErrorContext) { self.context_stack.push(context); }
    pub fn pop_context(&mut self) -> Option<ErrorContext> { self.context_stack.pop() }
    pub fn current_context(&self) -> Option<&ErrorContext> { self.context_stack.last() }
    pub fn get_errors(&self) -> &[ErrorEntry] { &self.errors }
    pub fn get_last_error(&self) -> Option<&StudioError> { self.errors.last().map(|e| &e.error) }

    pub fn get_critical_errors(&self) -> Vec<&StudioError> {
        self.errors.iter().filter(|e| e.error.is_critical()).map(|e| &e.error).collect()
    }

    pub fn get_recoverable_errors(&self) -> Vec<&StudioError> {
        self.errors.iter().filter(|e| e.error.is_recoverable()).map(|e| &e.error).collect()
    }

    pub fn clear_errors(&mut self) { self.errors.clear(); }
    pub fn clear_contexts(&mut self) { self.context_stack.clear(); }
    pub fn error_count(&self) -> usize { self.errors.len() }
    pub fn has_errors(&self) -> bool { !self.errors.is_empty() }
    pub fn has_critical_errors(&self) -> bool { self.errors.iter().any(|e| e.error.is_critical()) }
    pub fn context_depth(&self) -> usize { self.context_stack.len() }

    pub fn format_errors(&self) -> String {
        self.errors
            .iter()
            .map(|e| format!("[{}] {}", get_error_timestamp(), e.error))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn config(&self) -> &HandlerConfig { &self.config }
}

pub struct ErrorHandlerBuilder {
    config: HandlerConfig,
}

impl Default for ErrorHandlerBuilder {
    fn default() -> Self { ErrorHandlerBuilder { config: HandlerConfig::default() } }
}

impl ErrorHandlerBuilder {
    pub fn new() -> Self { Self::default() }
    pub fn with_panic_on_critical(mut self, panic: bool) -> Self { self.config.panic_on_critical = panic; self }
    pub fn with_log_to_file(mut self, log: bool) -> Self { self.config.log_to_file = log; self }
    pub fn with_log_file_path(mut self, path: impl Into<String>) -> Self { self.config.log_file_path = Some(path.into()); self.config.log_to_file = true; self }
    pub fn with_max_errors_stored(mut self, max: usize) -> Self { self.config.max_errors_stored = max; self }
    pub fn with_stack_trace(mut self, include: bool) -> Self { self.config.include_stack_trace = include; self }
    pub fn with_auto_recovery(mut self, enabled: bool) -> Self { self.config.auto_recovery_enabled = enabled; self }
    pub fn build(self) -> ErrorHandler { ErrorHandler::new(self.config) }
}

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
    fn test_config_creation() { let c = HandlerConfig::default(); assert!(!c.panic_on_critical); assert_eq!(c.max_errors_stored, 100); }
    #[test]
    fn test_config_panic() { let c = HandlerConfig::default().with_panic_on_critical(true); assert!(c.panic_on_critical); }
    #[test]
    fn test_config_log() { let c = HandlerConfig::default().with_log_to_file(true); assert!(c.log_to_file); }
    #[test]
    fn test_config_path() { let c = HandlerConfig::default().with_log_file_path("/tmp/errors.log"); assert!(c.log_to_file); assert_eq!(c.log_file_path, Some("/tmp/errors.log".to_string())); }
    #[test]
    fn test_config_max_errors() { let c = HandlerConfig::default().with_max_errors_stored(500); assert_eq!(c.max_errors_stored, 500); }
    #[test]
    fn test_config_stack_trace() { let c = HandlerConfig::default().with_stack_trace(false); assert!(!c.include_stack_trace); }
    #[test]
    fn test_config_recovery() { let c = HandlerConfig::default().with_auto_recovery(false); assert!(!c.auto_recovery_enabled); }
    #[test]
    fn test_handler_creation() { let h = ErrorHandler::new(HandlerConfig::default()); assert_eq!(h.error_count(), 0); assert!(!h.has_errors()); }
    #[test]
    fn test_handler_handle() { let mut h = ErrorHandler::new(HandlerConfig::default()); h.handle(StudioError::warning("test")); assert_eq!(h.error_count(), 1); assert!(h.has_errors()); }
    #[test]
    fn test_handler_last_error() { let mut h = ErrorHandler::new(HandlerConfig::default()); h.handle(StudioError::warning("first")); h.handle(StudioError::critical("second")); let last = h.get_last_error(); assert!(last.is_some()); assert!(last.unwrap().is_critical()); }
    #[test]
    fn test_handler_critical() { let mut h = ErrorHandler::new(HandlerConfig::default()); h.handle(StudioError::warning("w")); h.handle(StudioError::critical("c")); assert_eq!(h.get_critical_errors().len(), 1); }
    #[test]
    fn test_handler_recoverable() { let mut h = ErrorHandler::new(HandlerConfig::default()); h.handle(StudioError::warning("w")); h.handle(StudioError::critical("c")); h.handle(StudioError::recoverable("r")); assert!(h.get_recoverable_errors().len() >= 2); }
    #[test]
    fn test_handler_clear_errors() { let mut h = ErrorHandler::new(HandlerConfig::default()); h.handle(StudioError::warning("test")); assert_eq!(h.error_count(), 1); h.clear_errors(); assert_eq!(h.error_count(), 0); }
    #[test]
    fn test_handler_has_critical() { let mut h = ErrorHandler::new(HandlerConfig::default()); h.handle(StudioError::warning("w")); assert!(!h.has_critical_errors()); h.handle(StudioError::critical("c")); assert!(h.has_critical_errors()); }
    #[test]
    fn test_handler_context_push_pop() { let mut h = ErrorHandler::new(HandlerConfig::default()); let c = ErrorContext::new("test"); h.push_context(c); assert_eq!(h.context_depth(), 1); assert!(h.current_context().is_some()); h.pop_context(); assert_eq!(h.context_depth(), 0); }
    #[test]
    fn test_handler_clear_context() { let mut h = ErrorHandler::new(HandlerConfig::default()); h.push_context(ErrorContext::new("ctx1")); h.push_context(ErrorContext::new("ctx2")); assert_eq!(h.context_depth(), 2); h.clear_contexts(); assert_eq!(h.context_depth(), 0); }
    #[test]
    fn test_handler_builder() { let h = ErrorHandler::builder().with_max_errors_stored(200).with_panic_on_critical(true).build(); assert_eq!(h.config().max_errors_stored, 200); assert!(h.config().panic_on_critical); }
    #[test]
    fn test_handler_builder_default() { let h = ErrorHandler::builder().build(); assert_eq!(h.error_count(), 0); }
    #[test]
    fn test_handler_max_cap() { let c = HandlerConfig::default().with_max_errors_stored(3); let mut h = ErrorHandler::new(c); h.handle(StudioError::warning("1")); h.handle(StudioError::warning("2")); h.handle(StudioError::warning("3")); h.handle(StudioError::warning("4")); assert_eq!(h.error_count(), 3); }
    #[test]
    fn test_handler_format() { let mut h = ErrorHandler::new(HandlerConfig::default()); h.handle(StudioError::warning("test1")); h.handle(StudioError::critical("test2")); let f = h.format_errors(); assert!(f.contains("test1")); assert!(f.contains("test2")); }
    #[test]
    fn test_handler_with_context() { let mut h = ErrorHandler::new(HandlerConfig::default()); let c = ErrorContext::new("operation"); h.handle_with_context(StudioError::warning("test"), Some(c)); assert_eq!(h.error_count(), 1); }
    #[test]
    fn test_handler_nested_context() { let mut h = ErrorHandler::new(HandlerConfig::default()); h.push_context(ErrorContext::new("outer")); h.push_context(ErrorContext::new("inner")); assert_eq!(h.context_depth(), 2); assert_eq!(h.current_context().unwrap().operation, "inner"); h.pop_context(); assert_eq!(h.current_context().unwrap().operation, "outer"); }
}
