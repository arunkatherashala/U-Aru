//! Error recovery strategies.

use serde::{Deserialize, Serialize};
use std::time::Duration;

pub type RecoveryResult<T> = std::result::Result<T, RecoveryError>;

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
            RecoveryError::MaxRetriesExceeded { attempts } => write!(f, "Maximum retries exceeded: {} attempts", attempts),
            RecoveryError::FallbackFailed { reason } => write!(f, "Fallback failed: {}", reason),
            RecoveryError::InvalidStrategy { strategy } => write!(f, "Invalid strategy: {}", strategy),
            RecoveryError::TimeoutExceeded { timeout_ms } => write!(f, "Timeout exceeded: {}ms", timeout_ms),
        }
    }
}

impl std::error::Error for RecoveryError {}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum RecoveryStrategyKind {
    ExponentialBackoff,
    LinearRetry,
    Immediate,
    Fallback,
    Ignore,
    CircuitBreaker,
    TimeoutFallback,
}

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
    pub fn exponential_backoff(max_retries: u32) -> Self {
        RecoveryStrategy { kind: RecoveryStrategyKind::ExponentialBackoff, max_retries, initial_delay_ms: 100, max_delay_ms: 5000, timeout_ms: 30000 }
    }

    pub fn linear_retry(max_retries: u32, delay_ms: u64) -> Self {
        RecoveryStrategy { kind: RecoveryStrategyKind::LinearRetry, max_retries, initial_delay_ms: delay_ms, max_delay_ms: delay_ms, timeout_ms: 30000 }
    }

    pub fn ignore() -> Self {
        RecoveryStrategy { kind: RecoveryStrategyKind::Ignore, max_retries: 0, initial_delay_ms: 0, max_delay_ms: 0, timeout_ms: 0 }
    }

    pub fn timeout_fallback(timeout_ms: u64) -> Self {
        RecoveryStrategy { kind: RecoveryStrategyKind::TimeoutFallback, max_retries: 1, initial_delay_ms: 0, max_delay_ms: 0, timeout_ms }
    }

    pub fn calculate_delay(&self, attempt: u32) -> Duration {
        match self.kind {
            RecoveryStrategyKind::ExponentialBackoff => {
                let delay = self.initial_delay_ms * (2_u64.pow(attempt));
                let capped = delay.min(self.max_delay_ms);
                Duration::from_millis(capped)
            },
            RecoveryStrategyKind::LinearRetry => Duration::from_millis(self.initial_delay_ms),
            RecoveryStrategyKind::Immediate => Duration::from_millis(0),
            _ => Duration::from_millis(self.initial_delay_ms),
        }
    }

    pub fn should_retry(&self, attempt: u32) -> bool {
        match self.kind {
            RecoveryStrategyKind::Ignore | RecoveryStrategyKind::Fallback => false,
            _ => attempt < self.max_retries,
        }
    }

    pub fn has_timeout(&self) -> bool {
        self.timeout_ms > 0
    }

    pub fn timeout(&self) -> Duration {
        Duration::from_millis(self.timeout_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_1() { let s = RecoveryStrategy::default(); assert_eq!(s.max_retries, 3); }
    #[test]
    fn test_2() { let s = RecoveryStrategy::exponential_backoff(5); assert_eq!(s.max_retries, 5); }
    #[test]
    fn test_3() { let s = RecoveryStrategy::linear_retry(3, 500); assert_eq!(s.initial_delay_ms, 500); }
    #[test]
    fn test_4() { let s = RecoveryStrategy::ignore(); assert_eq!(s.max_retries, 0); }
    #[test]
    fn test_5() { let s = RecoveryStrategy::timeout_fallback(5000); assert!(s.has_timeout()); }
    #[test]
    fn test_6() { let s = RecoveryStrategy::exponential_backoff(5); assert_eq!(s.calculate_delay(0).as_millis(), 100); }
    #[test]
    fn test_7() { let s = RecoveryStrategy::exponential_backoff(5); assert_eq!(s.calculate_delay(1).as_millis(), 200); }
    #[test]
    fn test_8() { let s = RecoveryStrategy::linear_retry(5, 300); assert_eq!(s.calculate_delay(0).as_millis(), 300); }
    #[test]
    fn test_9() { let s = RecoveryStrategy::exponential_backoff(3); assert!(s.should_retry(0)); assert!(!s.should_retry(3)); }
    #[test]
    fn test_10() { let s = RecoveryStrategy::ignore(); assert!(!s.should_retry(0)); }
    #[test]
    fn test_11() { let e = RecoveryError::MaxRetriesExceeded { attempts: 5 }; assert_eq!(e.to_string(), "Maximum retries exceeded: 5 attempts"); }
    #[test]
    fn test_12() { let e = RecoveryError::TimeoutExceeded { timeout_ms: 1000 }; assert_eq!(e.to_string(), "Timeout exceeded: 1000ms"); }
    #[test]
    fn test_13() { let _: Box<dyn std::error::Error> = Box::new(RecoveryError::MaxRetriesExceeded { attempts: 1 }); }
    #[test]
    fn test_14() { let s = RecoveryStrategy { kind: RecoveryStrategyKind::ExponentialBackoff, max_retries: 10, initial_delay_ms: 100, max_delay_ms: 2000, timeout_ms: 0 }; assert!(s.calculate_delay(5).as_millis() <= 2000); }
    #[test]
    fn test_15() { let mut s = RecoveryStrategy::default(); s.kind = RecoveryStrategyKind::Immediate; assert_eq!(s.calculate_delay(0).as_millis(), 0); }
    #[test]
    fn test_16() { let s = RecoveryStrategy::exponential_backoff(3); let json = serde_json::to_string(&s).unwrap(); let d: RecoveryStrategy = serde_json::from_str(&json).unwrap(); assert_eq!(d.kind, s.kind); }
    #[test]
    fn test_17() { let s = RecoveryStrategy { kind: RecoveryStrategyKind::CircuitBreaker, max_retries: 5, initial_delay_ms: 100, max_delay_ms: 5000, timeout_ms: 30000 }; assert_eq!(s.kind, RecoveryStrategyKind::CircuitBreaker); }
    #[test]
    fn test_18() { let s = RecoveryStrategy::linear_retry(3, 500); assert!(s.should_retry(0)); assert!(s.should_retry(2)); assert!(!s.should_retry(3)); }
    #[test]
    fn test_19() { let e = RecoveryError::FallbackFailed { reason: "test".to_string() }; assert!(e.to_string().contains("Fallback failed")); }
    #[test]
    fn test_20() { let e = RecoveryError::InvalidStrategy { strategy: "unknown".to_string() }; assert!(e.to_string().contains("Invalid strategy")); }
}
