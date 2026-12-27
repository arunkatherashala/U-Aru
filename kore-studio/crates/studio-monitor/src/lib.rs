//! Studio Monitor - A comprehensive monitoring system for KORE Studio
//!
//! Provides metrics collection, telemetry aggregation, alerting capabilities,
//! and dashboard management for studio performance and health monitoring.

pub mod metrics;
pub mod telemetry;
pub mod alerts;
pub mod dashboards;

pub use metrics::{Metrics, MetricValue, MetricType};
pub use telemetry::{Telemetry, TelemetryEvent, TelemetrySpan};
pub use alerts::{Alert, AlertLevel, AlertManager};
pub use dashboards::{Dashboard, DashboardWidget};

#[derive(Debug, Clone)]
pub struct MonitorConfig {
    pub enabled: bool,
    pub sample_rate: f64,
    pub buffer_size: usize,
    pub flush_interval_ms: u64,
}

impl Default for MonitorConfig {
    fn default() -> Self {
        MonitorConfig {
            enabled: true,
            sample_rate: 1.0,
            buffer_size: 1000,
            flush_interval_ms: 5000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_monitor_config_default() {
        let config = MonitorConfig::default();
        assert!(config.enabled);
        assert_eq!(config.sample_rate, 1.0);
        assert_eq!(config.buffer_size, 1000);
        assert_eq!(config.flush_interval_ms, 5000);
    }

    #[test]
    fn test_monitor_config_custom() {
        let config = MonitorConfig {
            enabled: false,
            sample_rate: 0.5,
            buffer_size: 500,
            flush_interval_ms: 10000,
        };
        assert!(!config.enabled);
        assert_eq!(config.sample_rate, 0.5);
        assert_eq!(config.buffer_size, 500);
        assert_eq!(config.flush_interval_ms, 10000);
    }
}
