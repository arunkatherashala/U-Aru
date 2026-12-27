//! Studio Integrations System
//!
//! Comprehensive integration framework for KORE Studio supporting:
//! - API integrations (REST, GraphQL, webhooks)
//! - Plugin system (dynamic loading, extensibility)
//! - Webhook management (delivery, retries, filtering)
//! - Extension framework (custom features, hooks)

pub mod apis;
pub mod error;
pub mod extensions;
pub mod plugins;
pub mod webhooks;

pub use error::{Error, Result};
pub use {apis::*, extensions::*, plugins::*, webhooks::*};

#[derive(Debug, Clone)]
pub struct IntegrationConfig {
    pub max_retries: u32,
    pub timeout_secs: u64,
    pub max_concurrent_calls: usize,
}

impl Default for IntegrationConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            timeout_secs: 30,
            max_concurrent_calls: 10,
        }
    }
}
