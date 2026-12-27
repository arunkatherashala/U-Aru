//! Telemetry collection and event tracking
//!
//! Manages telemetry events, distributed tracing, and performance spans.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use chrono::{DateTime, Utc};

/// A telemetry event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryEvent {
    pub event_type: String,
    pub timestamp: DateTime<Utc>,
    pub data: HashMap<String, String>,
    pub level: TelemetryLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TelemetryLevel {
    Debug,
    Info,
    Warning,
    Error,
}

impl TelemetryEvent {
    pub fn new(event_type: String, level: TelemetryLevel) -> Self {
        TelemetryEvent {
            event_type,
            timestamp: Utc::now(),
            data: HashMap::new(),
            level,
        }
    }

    pub fn with_data(mut self, key: String, value: String) -> Self {
        self.data.insert(key, value);
        self
    }

    pub fn with_data_map(mut self, data: HashMap<String, String>) -> Self {
        self.data.extend(data);
        self
    }
}

/// A distributed tracing span
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySpan {
    pub span_id: String,
    pub trace_id: String,
    pub parent_span_id: Option<String>,
    pub operation: String,
    pub start_time: DateTime<Utc>,
    pub end_time: Option<DateTime<Utc>>,
    pub duration_ms: Option<u64>,
    pub status: SpanStatus,
    pub attributes: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpanStatus {
    Running,
    Completed,
    Failed,
}

impl TelemetrySpan {
    pub fn new(span_id: String, trace_id: String, operation: String) -> Self {
        TelemetrySpan {
            span_id,
            trace_id,
            parent_span_id: None,
            operation,
            start_time: Utc::now(),
            end_time: None,
            duration_ms: None,
            status: SpanStatus::Running,
            attributes: HashMap::new(),
        }
    }

    pub fn with_parent(mut self, parent_id: String) -> Self {
        self.parent_span_id = Some(parent_id);
        self
    }

    pub fn with_attributes(mut self, attrs: HashMap<String, String>) -> Self {
        self.attributes = attrs;
        self
    }

    pub fn complete(&mut self, status: SpanStatus) {
        self.end_time = Some(Utc::now());
        self.status = status;
        if let (Some(start), Some(end)) = (self.start_time, self.end_time) {
            self.duration_ms = Some((end.timestamp_millis() - start.timestamp_millis()) as u64);
        }
    }
}

/// Telemetry collector
pub struct Telemetry {
    events: Arc<Mutex<Vec<TelemetryEvent>>>,
    spans: Arc<Mutex<Vec<TelemetrySpan>>>,
    max_events: usize,
}

impl Telemetry {
    pub fn new() -> Self {
        Telemetry {
            events: Arc::new(Mutex::new(Vec::new())),
            spans: Arc::new(Mutex::new(Vec::new())),
            max_events: 10000,
        }
    }

    pub fn with_max_events(mut self, max: usize) -> Self {
        self.max_events = max;
        self
    }

    pub fn record_event(&self, event: TelemetryEvent) {
        if let Ok(mut events) = self.events.lock() {
            events.push(event);
            if events.len() > self.max_events {
                events.remove(0);
            }
        }
    }

    pub fn record_span(&self, span: TelemetrySpan) {
        if let Ok(mut spans) = self.spans.lock() {
            spans.push(span);
        }
    }

    pub fn get_events(&self) -> Vec<TelemetryEvent> {
        self.events
            .lock()
            .map(|e| e.clone())
            .unwrap_or_default()
    }

    pub fn get_spans(&self) -> Vec<TelemetrySpan> {
        self.spans
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    pub fn get_events_by_type(&self, event_type: &str) -> Vec<TelemetryEvent> {
        self.events
            .lock()
            .map(|e| {
                e.iter()
                    .filter(|evt| evt.event_type == event_type)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn get_events_by_level(&self, level: TelemetryLevel) -> Vec<TelemetryEvent> {
        self.events
            .lock()
            .map(|e| {
                e.iter()
                    .filter(|evt| evt.level == level)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn get_spans_by_trace(&self, trace_id: &str) -> Vec<TelemetrySpan> {
        self.spans
            .lock()
            .map(|s| {
                s.iter()
                    .filter(|span| span.trace_id == trace_id)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn clear_events(&self) {
        if let Ok(mut events) = self.events.lock() {
            events.clear();
        }
    }

    pub fn clear_spans(&self) {
        if let Ok(mut spans) = self.spans.lock() {
            spans.clear();
        }
    }

    pub fn event_count(&self) -> usize {
        self.events
            .lock()
            .map(|e| e.len())
            .unwrap_or(0)
    }

    pub fn span_count(&self) -> usize {
        self.spans
            .lock()
            .map(|s| s.len())
            .unwrap_or(0)
    }
}

impl Default for Telemetry {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for Telemetry {
    fn clone(&self) -> Self {
        Telemetry {
            events: Arc::clone(&self.events),
            spans: Arc::clone(&self.spans),
            max_events: self.max_events,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_telemetry_event_creation() {
        let event = TelemetryEvent::new("user_login".to_string(), TelemetryLevel::Info);
        assert_eq!(event.event_type, "user_login");
        assert_eq!(event.level, TelemetryLevel::Info);
    }

    #[test]
    fn test_telemetry_event_with_data() {
        let event = TelemetryEvent::new("api_call".to_string(), TelemetryLevel::Debug)
            .with_data("endpoint".to_string(), "/users".to_string())
            .with_data("method".to_string(), "GET".to_string());

        assert_eq!(event.data.get("endpoint"), Some(&"/users".to_string()));
        assert_eq!(event.data.get("method"), Some(&"GET".to_string()));
    }

    #[test]
    fn test_telemetry_event_with_data_map() {
        let mut data = HashMap::new();
        data.insert("service".to_string(), "api".to_string());
        data.insert("version".to_string(), "1.0".to_string());

        let event = TelemetryEvent::new("event".to_string(), TelemetryLevel::Warning)
            .with_data_map(data);

        assert_eq!(event.data.len(), 2);
    }

    #[test]
    fn test_span_creation() {
        let span = TelemetrySpan::new(
            "span_123".to_string(),
            "trace_456".to_string(),
            "database_query".to_string(),
        );

        assert_eq!(span.span_id, "span_123");
        assert_eq!(span.trace_id, "trace_456");
        assert_eq!(span.operation, "database_query");
        assert_eq!(span.status, SpanStatus::Running);
    }

    #[test]
    fn test_span_with_parent() {
        let span = TelemetrySpan::new(
            "span_123".to_string(),
            "trace_456".to_string(),
            "operation".to_string(),
        )
        .with_parent("parent_span_789".to_string());

        assert_eq!(span.parent_span_id, Some("parent_span_789".to_string()));
    }

    #[test]
    fn test_span_complete() {
        let mut span = TelemetrySpan::new(
            "span_1".to_string(),
            "trace_1".to_string(),
            "operation".to_string(),
        );

        assert_eq!(span.status, SpanStatus::Running);
        assert!(span.end_time.is_none());

        span.complete(SpanStatus::Completed);

        assert_eq!(span.status, SpanStatus::Completed);
        assert!(span.end_time.is_some());
        assert!(span.duration_ms.is_some());
    }

    #[test]
    fn test_telemetry_record_event() {
        let telemetry = Telemetry::new();
        let event = TelemetryEvent::new("test_event".to_string(), TelemetryLevel::Info);
        telemetry.record_event(event);

        assert_eq!(telemetry.event_count(), 1);
    }

    #[test]
    fn test_telemetry_record_span() {
        let telemetry = Telemetry::new();
        let span = TelemetrySpan::new(
            "span_1".to_string(),
            "trace_1".to_string(),
            "operation".to_string(),
        );
        telemetry.record_span(span);

        assert_eq!(telemetry.span_count(), 1);
    }

    #[test]
    fn test_telemetry_get_events() {
        let telemetry = Telemetry::new();
        for i in 0..5 {
            telemetry.record_event(TelemetryEvent::new(
                format!("event_{}", i),
                TelemetryLevel::Info,
            ));
        }

        let events = telemetry.get_events();
        assert_eq!(events.len(), 5);
    }

    #[test]
    fn test_telemetry_get_spans() {
        let telemetry = Telemetry::new();
        for i in 0..3 {
            telemetry.record_span(TelemetrySpan::new(
                format!("span_{}", i),
                "trace_1".to_string(),
                "operation".to_string(),
            ));
        }

        let spans = telemetry.get_spans();
        assert_eq!(spans.len(), 3);
    }

    #[test]
    fn test_telemetry_get_events_by_type() {
        let telemetry = Telemetry::new();
        telemetry.record_event(TelemetryEvent::new("login".to_string(), TelemetryLevel::Info));
        telemetry.record_event(TelemetryEvent::new("logout".to_string(), TelemetryLevel::Info));
        telemetry.record_event(TelemetryEvent::new("login".to_string(), TelemetryLevel::Info));

        let login_events = telemetry.get_events_by_type("login");
        assert_eq!(login_events.len(), 2);
    }

    #[test]
    fn test_telemetry_get_events_by_level() {
        let telemetry = Telemetry::new();
        telemetry.record_event(TelemetryEvent::new("event1".to_string(), TelemetryLevel::Error));
        telemetry.record_event(TelemetryEvent::new("event2".to_string(), TelemetryLevel::Info));
        telemetry.record_event(TelemetryEvent::new("event3".to_string(), TelemetryLevel::Error));

        let errors = telemetry.get_events_by_level(TelemetryLevel::Error);
        assert_eq!(errors.len(), 2);
    }

    #[test]
    fn test_telemetry_get_spans_by_trace() {
        let telemetry = Telemetry::new();
        telemetry.record_span(TelemetrySpan::new(
            "span_1".to_string(),
            "trace_A".to_string(),
            "op1".to_string(),
        ));
        telemetry.record_span(TelemetrySpan::new(
            "span_2".to_string(),
            "trace_B".to_string(),
            "op2".to_string(),
        ));
        telemetry.record_span(TelemetrySpan::new(
            "span_3".to_string(),
            "trace_A".to_string(),
            "op3".to_string(),
        ));

        let trace_a_spans = telemetry.get_spans_by_trace("trace_A");
        assert_eq!(trace_a_spans.len(), 2);
    }

    #[test]
    fn test_telemetry_clear_events() {
        let telemetry = Telemetry::new();
        telemetry.record_event(TelemetryEvent::new("event".to_string(), TelemetryLevel::Info));
        assert_eq!(telemetry.event_count(), 1);

        telemetry.clear_events();
        assert_eq!(telemetry.event_count(), 0);
    }

    #[test]
    fn test_telemetry_clear_spans() {
        let telemetry = Telemetry::new();
        telemetry.record_span(TelemetrySpan::new(
            "span_1".to_string(),
            "trace_1".to_string(),
            "op".to_string(),
        ));
        assert_eq!(telemetry.span_count(), 1);

        telemetry.clear_spans();
        assert_eq!(telemetry.span_count(), 0);
    }

    #[test]
    fn test_telemetry_max_events() {
        let telemetry = Telemetry::with_max_events(5);
        for i in 0..10 {
            telemetry.record_event(TelemetryEvent::new(
                format!("event_{}", i),
                TelemetryLevel::Info,
            ));
        }

        assert_eq!(telemetry.event_count(), 5);
    }

    #[test]
    fn test_telemetry_clone() {
        let telemetry = Telemetry::new();
        telemetry.record_event(TelemetryEvent::new("event".to_string(), TelemetryLevel::Info));

        let cloned = telemetry.clone();
        assert_eq!(cloned.event_count(), 1);
    }

    #[test]
    fn test_span_with_attributes() {
        let mut attrs = HashMap::new();
        attrs.insert("db.type".to_string(), "postgresql".to_string());
        attrs.insert("db.name".to_string(), "mydb".to_string());

        let span = TelemetrySpan::new("span_1".to_string(), "trace_1".to_string(), "query".to_string())
            .with_attributes(attrs);

        assert_eq!(span.attributes.len(), 2);
    }
}
