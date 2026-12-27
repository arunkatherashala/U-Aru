//! Error recovery strategies and mechanisms.
//!
//! This module provides strategies for recovering from various error conditions,
//! including retry logic, fallback mechanisms, and error mitigation techniques.

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Result type for recovery operations.
pub type RecoveryResult<T> = std::result::Result<T, RecoveryError>;

/// Errors that can occur during recovery operations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RecoveryError {
    MaxRetriesExceeded { attempts: u32 },
    FallbackFailed { reason: String },
    InvalidStrategy { strategy: String },
    TimeoutExceeded { timeout_ms: u64 },
}

impl std::fmt::Display for RecoveryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RecoveryError::MaxRetriesExceeded { attempts } => {
                write!(f, "Maximum retries exceeded: {} attempts", attempts)
            }
            RecoveryError::FallbackFailed { reason } => {
                write!(f, "Fallback failed: {}", reason)
            }
            RecoveryError::InvalidStrategy { strategy } => {
                write!(f, "Invalid strategy: {}", strategy)
            }
            RecoveryError::TimeoutExceeded { timeout_ms } => {
                write!(f, "Timeout exceeded: {}ms", timeout_ms)
            }
        }
    }
}

impl std::error::Error for RecoveryError {}

/// Different kinds of recovery strategies.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum RecoveryStrategyKind {
    /// Retry with exponential backoff
    ExponentialBackoff,
    /// Linear retry with fixed delay
    LinearRetry,
    /// Immediate retry
    Immediate,
    /// Use a fallback value
    Fallback,
    /// Ignore and continue
    Ignore,
    /// Circuit breaker pattern
    CircuitBreaker,
    /// Timeout with fallback
    TimeoutFallback,
}

/// Configuration for recovery strategies.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryStrategy {
    pub kind: RecoveryStrategyKind,
    pub max_retries: u32,
    pub initial_delay_ms: u64,
    pub max_delay_ms: u64,
    pub timeout_ms: u64,
}

impl Default for RecoveryStrategy {
    fn default() -> Self {
        RecoveryStrategy {
            kind: RecoveryStrategyKind::ExponentialBackoff,
            max_retries: 3,
            initial_delay_ms: 100,
            max_delay_ms: 5000,
            timeout_ms: 30000,
        }
    }
}

impl RecoveryStrategy {
    /// Create a new recovery strategy with exponential backoff.
    pub fn exponential_backoff(max_retries: u32) -> Self {
        RecoveryStrategy {
            kind: RecoveryStrategyKind::ExponentialBackoff,
            max_retries,
            initial_delay_ms: 100,
            max_delay_ms: 5000,
            timeout_ms: 30000,
        }
    }

    /// Create a new recovery strategy with linear retry.
    pub fn linear_retry(max_retries: u32, delay_ms: u64) -> Self {
        RecoveryStrategy {
            kind: RecoveryStrategyKind::LinearRetry,
            max_retries,
            initial_delay_ms: delay_ms,
            max_delay_ms: delay_ms,
            timeout_ms: 30000,
        }
    }

    /// Create a new recovery strategy that ignores errors.
    pub fn ignore() -> Self {
        RecoveryStrategy {
            kind: RecoveryStrategyKind::Ignore,
            max_retries: 0,
            initial_delay_ms: 0,
            max_delay_ms: 0,
            timeout_ms: 0,
        }
    }

    /// Create a new recovery strategy with timeout.
    pub fn timeout_fallback(timeout_ms: u64) -> Self {
        RecoveryStrategy {
            kind: RecoveryStrategyKind::TimeoutFallback,
            max_retries: 1,
            initial_delay_ms: 0,
            max_delay_ms: 0,
            timeout_ms,
        }
    }

    /// Calculate the delay for a given retry attempt.
    pub fn calculate_delay(&self, attempt: u32) -> Duration {
        match self.kind {
            RecoveryStrategyKind::ExponentialBackoff => {
                let delay = self.initial_delay_ms * (2_u64.pow(attempt));
                let capped = delay.min(self.max_delay_ms);
                Duration::from_millis(capped)
            }
            RecoveryStrategyKind::LinearRetry => Duration::from_millis(self.initial_delay_ms),
            RecoveryStrategyKind::Immediate => Duration::from_millis(0),
            RecoveryStrategyKind::Ignore => Duration::from_millis(0),
            _ => Duration::from_millis(self.initial_delay_ms),
        }
    }

    /// Check if this strategy should retry.
    pub fn should_retry(&self, attempt: u32) -> bool {
        match self.kind {
            RecoveryStrategyKind::Ignore => false,
            RecoveryStrategyKind::Fallback => false,
            _ => attempt < self.max_retries,
        }
    }

    /// Check if this strategy has a timeout.
    pub fn has_timeout(&self) -> bool {
        self.timeout_ms > 0
    }

    /// Get the timeout duration.
    pub fn timeout(&self) -> Duration {
        Duration::from_millis(self.timeout_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_recovery_strategy() {
        let strategy = RecoveryStrategy::default();
        assert_eq!(strategy.kind, RecoveryStrategyKind::ExponentialBackoff);
        assert_eq!(strategy.max_retries, 3);
        assert_eq!(strategy.initial_delay_ms, 100);
    }

    #[test]
    fn test_exponential_backoff_strategy() {
        let strategy = RecoveryStrategy::exponential_backoff(5);
        assert_eq!(strategy.kind, RecoveryStrategyKind::ExponentialBackoff);
        assert_eq!(strategy.max_retries, 5);
    }

    #[test]
    fn test_linear_retry_strategy() {
        let strategy = RecoveryStrategy::linear_retry(3, 500);
        assert_eq!(strategy.kind, RecoveryStrategyKind::LinearRetry);
        assert_eq!(strategy.initial_delay_ms, 500);
        assert_eq!(strategy.max_delay_ms, 500);
    }

    #[test]
    fn test_ignore_strategy() {
        let strategy = RecoveryStrategy::ignore();
        assert_eq!(strategy.kind, RecoveryStrategyKind::Ignore);
        assert_eq!(strategy.max_retries, 0);
    }

    #[test]
    fn test_timeout_fallback_strategy() {
        let strategy = RecoveryStrategy::timeout_fallback(5000);
        assert_eq!(strategy.kind, RecoveryStrategyKind::TimeoutFallback);
        assert_eq!(strategy.timeout_ms, 5000);
        assert!(strategy.has_timeout());
    }

    #[test]
    fn test_calculate_exponential_delay() {
        let strategy = RecoveryStrategy::exponential_backoff(5);
        let delay0 = strategy.calculate_delay(0);
        let delay1 = strategy.calculate_delay(1);
        let delay2 = strategy.calculate_delay(2);

        assert_eq!(delay0.as_millis(), 100);
        assert_eq!(delay1.as_millis(), 200);
        assert_eq!(delay2.as_millis(), 400);
    }

    #[test]
    fn test_calculate_linear_delay() {
        let strategy = RecoveryStrategy::linear_retry(5, 300);
        let delay0 = strategy.calculate_delay(0);
        let delay1 = strategy.calculate_delay(1);
        let delay2 = strategy.calculate_delay(2);

        assert_eq!(delay0.as_millis(), 300);
        assert_eq!(delay1.as_millis(), 300);
        assert_eq!(delay2.as_millis(), 300);
    }

    #[test]
    fn test_calculate_immediate_delay() {
        let strategy = RecoveryStrategy::default();
        strategy.kind = RecoveryStrategyKind::Immediate;
        let delay = strategy.calculate_delay(0);
        assert_eq!(delay.as_millis(), 0);
    }

    #[test]
    fn test_exponential_backoff_cap() {
        let strategy = RecoveryStrategy {
            kind: RecoveryStrategyKind::ExponentialBackoff,
            max_retries: 10,
            initial_delay_ms: 100,
            max_delay_ms: 2000,
            timeout_ms: 0,
        };

        let delay = strategy.calculate_delay(5);
        assert!(delay.as_millis() <= 2000);
    }

    #[test]
    fn test_should_retry_exponential() {
        let strategy = RecoveryStrategy::exponential_backoff(3);
        assert!(strategy.should_retry(0));
        assert!(strategy.should_retry(1));
        assert!(strategy.should_retry(2));
        assert!(!strategy.should_retry(3));
    }

    #[test]
    fn test_should_retry_ignore() {
        let strategy = RecoveryStrategy::ignore();
        assert!(!strategy.should_retry(0));
    }

    #[test]
    fn test_should_retry_fallback() {
        let strategy = RecoveryStrategy {
            kind: RecoveryStrategyKind::Fallback,
            max_retries: 5,
            initial_delay_ms: 0,
            max_delay_ms: 0,
            timeout_ms: 0,
        };
        assert!(!strategy.should_retry(0));
    }

    #[test]
    fn test_recovery_error_display() {
        let err = RecoveryError::MaxRetriesExceeded { attempts: 5 };
        assert_eq!(err.to_string(), "Maximum retries exceeded: 5 attempts");

        let err = RecoveryError::FallbackFailed {
            reason: "test".to_string(),
        };
        assert!(err.to_string().contains("Fallback failed"));

        let err = RecoveryError::InvalidStrategy {
            strategy: "unknown".to_string(),
        };
        assert!(err.to_string().contains("Invalid strategy"));

        let err = RecoveryError::TimeoutExceeded { timeout_ms: 1000 };
        assert_eq!(err.to_string(), "Timeout exceeded: 1000ms");
    }

    #[test]
    fn test_recovery_error_is_std_error() {
        let err: Box<dyn std::error::Error> =
            Box::new(RecoveryError::MaxRetriesExceeded { attempts: 1 });
        assert!(!err.to_string().is_empty());
    }

    #[test]
    fn test_circuit_breaker_strategy() {
        let strategy = RecoveryStrategy {
            kind: RecoveryStrategyKind::CircuitBreaker,
            max_retries: 5,
            initial_delay_ms: 100,
            max_delay_ms: 5000,
            timeout_ms: 30000,
        };
        assert_eq!(strategy.kind, RecoveryStrategyKind::CircuitBreaker);
        assert!(strategy.should_retry(0));
    }

    #[test]
    fn test_strategy_serialization() {
        let strategy = RecoveryStrategy::exponential_backoff(3);
        let json = serde_json::to_string(&strategy).unwrap();
        let deserialized: RecoveryStrategy = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.kind, strategy.kind);
        assert_eq!(deserialized.max_retries, strategy.max_retries);
    }
}
