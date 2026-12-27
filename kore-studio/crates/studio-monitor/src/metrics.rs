//! Metrics collection and aggregation module
//!
//! Provides capabilities to record, aggregate, and query various performance metrics.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use chrono::{DateTime, Utc};

/// Enum representing different types of metrics
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MetricType {
    Counter,
    Gauge,
    Histogram,
    Timer,
}

/// Enum for metric values
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MetricValue {
    Counter(u64),
    Gauge(f64),
    Histogram(Vec<f64>),
    Timer(u64), // milliseconds
}

/// A single metric record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricRecord {
    pub name: String,
    pub metric_type: MetricType,
    pub value: MetricValue,
    pub timestamp: DateTime<Utc>,
    pub tags: HashMap<String, String>,
}

impl MetricRecord {
    pub fn new(name: String, metric_type: MetricType, value: MetricValue) -> Self {
        MetricRecord {
            name,
            metric_type,
            value,
            timestamp: Utc::now(),
            tags: HashMap::new(),
        }
    }

    pub fn with_tags(mut self, tags: HashMap<String, String>) -> Self {
        self.tags = tags;
        self
    }
}

/// Metrics collector and aggregator
pub struct Metrics {
    records: Arc<Mutex<Vec<MetricRecord>>>,
    aggregates: Arc<Mutex<HashMap<String, MetricValue>>>,
}

impl Metrics {
    pub fn new() -> Self {
        Metrics {
            records: Arc::new(Mutex::new(Vec::new())),
            aggregates: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Record a new metric
    pub fn record(&self, record: MetricRecord) {
        if let Ok(mut records) = self.records.lock() {
            records.push(record.clone());
        }

        // Update aggregates
        if let Ok(mut aggs) = self.aggregates.lock() {
            match &record.value {
                MetricValue::Counter(val) => {
                    let new_val = match aggs.get(&record.name) {
                        Some(MetricValue::Counter(existing)) => MetricValue::Counter(existing + val),
                        _ => MetricValue::Counter(*val),
                    };
                    aggs.insert(record.name, new_val);
                }
                MetricValue::Gauge(val) => {
                    aggs.insert(record.name, MetricValue::Gauge(*val));
                }
                _ => {
                    aggs.insert(record.name, record.value);
                }
            }
        }
    }

    /// Get all records
    pub fn get_records(&self) -> Vec<MetricRecord> {
        self.records
            .lock()
            .map(|r| r.clone())
            .unwrap_or_default()
    }

    /// Get aggregated value for a metric
    pub fn get_aggregate(&self, name: &str) -> Option<MetricValue> {
        self.aggregates
            .lock()
            .ok()
            .and_then(|aggs| aggs.get(name).cloned())
    }

    /// Clear all records
    pub fn clear(&self) {
        if let Ok(mut records) = self.records.lock() {
            records.clear();
        }
    }

    /// Count records by type
    pub fn count_by_type(&self) -> HashMap<MetricType, usize> {
        let mut counts = HashMap::new();
        if let Ok(records) = self.records.lock() {
            for record in records.iter() {
                *counts.entry(record.metric_type).or_insert(0) += 1;
            }
        }
        counts
    }

    /// Get metrics by name
    pub fn get_by_name(&self, name: &str) -> Vec<MetricRecord> {
        self.records
            .lock()
            .map(|r| {
                r.iter()
                    .filter(|m| m.name == name)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl Default for Metrics {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for Metrics {
    fn clone(&self) -> Self {
        Metrics {
            records: Arc::clone(&self.records),
            aggregates: Arc::clone(&self.aggregates),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metric_record_creation() {
        let record = MetricRecord::new(
            "test.metric".to_string(),
            MetricType::Counter,
            MetricValue::Counter(1),
        );
        assert_eq!(record.name, "test.metric");
        assert_eq!(record.metric_type, MetricType::Counter);
    }

    #[test]
    fn test_metric_record_with_tags() {
        let mut tags = HashMap::new();
        tags.insert("service".to_string(), "api".to_string());

        let record = MetricRecord::new(
            "requests".to_string(),
            MetricType::Counter,
            MetricValue::Counter(100),
        )
        .with_tags(tags.clone());

        assert_eq!(record.tags.get("service"), Some(&"api".to_string()));
    }

    #[test]
    fn test_metrics_record() {
        let metrics = Metrics::new();
        let record = MetricRecord::new(
            "test.counter".to_string(),
            MetricType::Counter,
            MetricValue::Counter(5),
        );
        metrics.record(record);

        let records = metrics.get_records();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].name, "test.counter");
    }

    #[test]
    fn test_metrics_counter_aggregation() {
        let metrics = Metrics::new();
        metrics.record(MetricRecord::new(
            "count".to_string(),
            MetricType::Counter,
            MetricValue::Counter(10),
        ));
        metrics.record(MetricRecord::new(
            "count".to_string(),
            MetricType::Counter,
            MetricValue::Counter(5),
        ));

        let aggregate = metrics.get_aggregate("count");
        assert_eq!(aggregate, Some(MetricValue::Counter(15)));
    }

    #[test]
    fn test_metrics_gauge_aggregation() {
        let metrics = Metrics::new();
        metrics.record(MetricRecord::new(
            "temperature".to_string(),
            MetricType::Gauge,
            MetricValue::Gauge(25.5),
        ));
        metrics.record(MetricRecord::new(
            "temperature".to_string(),
            MetricType::Gauge,
            MetricValue::Gauge(26.0),
        ));

        let aggregate = metrics.get_aggregate("temperature");
        assert_eq!(aggregate, Some(MetricValue::Gauge(26.0)));
    }

    #[test]
    fn test_metrics_clear() {
        let metrics = Metrics::new();
        metrics.record(MetricRecord::new(
            "metric1".to_string(),
            MetricType::Counter,
            MetricValue::Counter(1),
        ));

        assert_eq!(metrics.get_records().len(), 1);
        metrics.clear();
        assert_eq!(metrics.get_records().len(), 0);
    }

    #[test]
    fn test_metrics_count_by_type() {
        let metrics = Metrics::new();
        metrics.record(MetricRecord::new(
            "counter1".to_string(),
            MetricType::Counter,
            MetricValue::Counter(1),
        ));
        metrics.record(MetricRecord::new(
            "gauge1".to_string(),
            MetricType::Gauge,
            MetricValue::Gauge(1.0),
        ));
        metrics.record(MetricRecord::new(
            "counter2".to_string(),
            MetricType::Counter,
            MetricValue::Counter(2),
        ));

        let counts = metrics.count_by_type();
        assert_eq!(counts.get(&MetricType::Counter), Some(&2));
        assert_eq!(counts.get(&MetricType::Gauge), Some(&1));
    }

    #[test]
    fn test_metrics_get_by_name() {
        let metrics = Metrics::new();
        metrics.record(MetricRecord::new(
            "cpu".to_string(),
            MetricType::Gauge,
            MetricValue::Gauge(50.0),
        ));
        metrics.record(MetricRecord::new(
            "memory".to_string(),
            MetricType::Gauge,
            MetricValue::Gauge(75.0),
        ));
        metrics.record(MetricRecord::new(
            "cpu".to_string(),
            MetricType::Gauge,
            MetricValue::Gauge(55.0),
        ));

        let cpu_metrics = metrics.get_by_name("cpu");
        assert_eq!(cpu_metrics.len(), 2);
        assert!(cpu_metrics.iter().all(|m| m.name == "cpu"));
    }

    #[test]
    fn test_metrics_histogram() {
        let metrics = Metrics::new();
        let histogram = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        metrics.record(MetricRecord::new(
            "latency".to_string(),
            MetricType::Histogram,
            MetricValue::Histogram(histogram),
        ));

        let records = metrics.get_records();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].metric_type, MetricType::Histogram);
    }

    #[test]
    fn test_metrics_timer() {
        let metrics = Metrics::new();
        metrics.record(MetricRecord::new(
            "operation_time".to_string(),
            MetricType::Timer,
            MetricValue::Timer(150),
        ));

        let records = metrics.get_records();
        assert_eq!(records.len(), 1);
        match &records[0].value {
            MetricValue::Timer(ms) => assert_eq!(*ms, 150),
            _ => panic!("Expected Timer metric"),
        }
    }

    #[test]
    fn test_metrics_clone() {
        let metrics = Metrics::new();
        metrics.record(MetricRecord::new(
            "test".to_string(),
            MetricType::Counter,
            MetricValue::Counter(1),
        ));

        let cloned = metrics.clone();
        let records = cloned.get_records();
        assert_eq!(records.len(), 1);
    }

    #[test]
    fn test_metrics_multiple_records() {
        let metrics = Metrics::new();
        for i in 0..10 {
            metrics.record(MetricRecord::new(
                format!("metric_{}", i),
                MetricType::Counter,
                MetricValue::Counter(i as u64),
            ));
        }

        assert_eq!(metrics.get_records().len(), 10);
    }

    #[test]
    fn test_metric_value_serialization() {
        let value = MetricValue::Counter(42);
        let json = serde_json::to_string(&value).unwrap();
        let deserialized: MetricValue = serde_json::from_str(&json).unwrap();
        assert_eq!(value, deserialized);
    }
}
