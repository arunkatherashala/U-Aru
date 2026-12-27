use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::error::{Error, Result};
use parking_lot::RwLock;
use std::sync::Arc;

pub mod rest;
pub mod graphql;

pub use rest::RestApiClient;
pub use graphql::GraphQLClient;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Delete,
    Patch,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiEndpoint {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub method: HttpMethod,
    pub path: String,
    pub headers: HashMap<String, String>,
    pub timeout_secs: u64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl ApiEndpoint {
    pub fn new(name: impl Into<String>, base_url: impl Into<String>, method: HttpMethod, path: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            base_url: base_url.into(),
            method,
            path: path.into(),
            headers: HashMap::new(),
            timeout_secs: 30,
            created_at: now,
            updated_at: now,
        }
    }

    pub fn with_header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(key.into(), value.into());
        self
    }

    pub fn with_timeout(mut self, secs: u64) -> Self {
        self.timeout_secs = secs;
        self
    }

    pub fn full_url(&self) -> String {
        format!("{}{}", self.base_url, self.path)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiResponse {
    pub status_code: u16,
    pub headers: HashMap<String, String>,
    pub body: String,
    pub latency_ms: u64,
}

impl ApiResponse {
    pub fn json<T: for<'de> Deserialize<'de>>(&self) -> Result<T> {
        serde_json::from_str(&self.body).map_err(Error::from)
    }

    pub fn is_success(&self) -> bool {
        self.status_code >= 200 && self.status_code < 300
    }

    pub fn is_error(&self) -> bool {
        self.status_code >= 400
    }
}

pub struct ApiRegistry {
    endpoints: Arc<RwLock<HashMap<String, ApiEndpoint>>>,
}

impl ApiRegistry {
    pub fn new() -> Self {
        Self {
            endpoints: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn register(&self, endpoint: ApiEndpoint) -> Result<String> {
        let mut endpoints = self.endpoints.write();
        if endpoints.contains_key(&endpoint.id) {
            return Err(Error::AlreadyExists(format!("Endpoint {}", endpoint.id)));
        }
        let id = endpoint.id.clone();
        endpoints.insert(id.clone(), endpoint);
        Ok(id)
    }

    pub fn unregister(&self, id: &str) -> Result<()> {
        let mut endpoints = self.endpoints.write();
        endpoints.remove(id).ok_or_else(|| Error::NotFound(format!("Endpoint {}", id)))?;
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<ApiEndpoint> {
        self.endpoints
            .read()
            .get(id)
            .cloned()
            .ok_or_else(|| Error::NotFound(format!("Endpoint {}", id)))
    }

    pub fn list(&self) -> Vec<ApiEndpoint> {
        self.endpoints.read().values().cloned().collect()
    }

    pub fn count(&self) -> usize {
        self.endpoints.read().len()
    }
}

impl Default for ApiRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for ApiRegistry {
    fn clone(&self) -> Self {
        Self {
            endpoints: Arc::clone(&self.endpoints),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_api_endpoint_creation() {
        let endpoint = ApiEndpoint::new("test", "http://api.example.com", HttpMethod::Get, "/users");
        assert_eq!(endpoint.name, "test");
        assert_eq!(endpoint.base_url, "http://api.example.com");
        assert_eq!(endpoint.path, "/users");
        assert_eq!(endpoint.method, HttpMethod::Get);
        assert_eq!(endpoint.timeout_secs, 30);
    }

    #[test]
    fn test_api_endpoint_with_headers() {
        let endpoint = ApiEndpoint::new("test", "http://api.example.com", HttpMethod::Post, "/users")
            .with_header("Authorization", "Bearer token")
            .with_header("Content-Type", "application/json");
        assert_eq!(endpoint.headers.len(), 2);
        assert_eq!(endpoint.headers.get("Authorization"), Some(&"Bearer token".to_string()));
    }

    #[test]
    fn test_api_endpoint_full_url() {
        let endpoint = ApiEndpoint::new("test", "http://api.example.com", HttpMethod::Get, "/users");
        assert_eq!(endpoint.full_url(), "http://api.example.com/users");
    }

    #[test]
    fn test_api_endpoint_with_timeout() {
        let endpoint = ApiEndpoint::new("test", "http://api.example.com", HttpMethod::Get, "/users")
            .with_timeout(60);
        assert_eq!(endpoint.timeout_secs, 60);
    }

    #[test]
    fn test_api_response_success() {
        let response = ApiResponse {
            status_code: 200,
            headers: HashMap::new(),
            body: "{}".to_string(),
            latency_ms: 100,
        };
        assert!(response.is_success());
        assert!(!response.is_error());
    }

    #[test]
    fn test_api_response_error() {
        let response = ApiResponse {
            status_code: 404,
            headers: HashMap::new(),
            body: "Not found".to_string(),
            latency_ms: 50,
        };
        assert!(!response.is_success());
        assert!(response.is_error());
    }

    #[test]
    fn test_api_response_json() {
        #[derive(Deserialize)]
        struct TestData {
            message: String,
        }

        let response = ApiResponse {
            status_code: 200,
            headers: HashMap::new(),
            body: r#"{"message": "hello"}"#.to_string(),
            latency_ms: 100,
        };

        let data: TestData = response.json().unwrap();
        assert_eq!(data.message, "hello");
    }

    #[test]
    fn test_api_registry_register() {
        let registry = ApiRegistry::new();
        let endpoint = ApiEndpoint::new("test", "http://api.example.com", HttpMethod::Get, "/users");
        let id = endpoint.id.clone();

        assert!(registry.register(endpoint).is_ok());
        assert_eq!(registry.count(), 1);

        let retrieved = registry.get(&id).unwrap();
        assert_eq!(retrieved.name, "test");
    }

    #[test]
    fn test_api_registry_duplicate_registration() {
        let registry = ApiRegistry::new();
        let endpoint = ApiEndpoint::new("test", "http://api.example.com", HttpMethod::Get, "/users");
        let id = endpoint.id.clone();

        registry.register(endpoint.clone()).unwrap();
        let result = registry.register(endpoint);
        assert!(result.is_err());
    }

    #[test]
    fn test_api_registry_unregister() {
        let registry = ApiRegistry::new();
        let endpoint = ApiEndpoint::new("test", "http://api.example.com", HttpMethod::Get, "/users");
        let id = endpoint.id.clone();

        registry.register(endpoint).unwrap();
        assert_eq!(registry.count(), 1);

        assert!(registry.unregister(&id).is_ok());
        assert_eq!(registry.count(), 0);
    }

    #[test]
    fn test_api_registry_unregister_nonexistent() {
        let registry = ApiRegistry::new();
        assert!(registry.unregister("nonexistent").is_err());
    }

    #[test]
    fn test_api_registry_list() {
        let registry = ApiRegistry::new();
        let e1 = ApiEndpoint::new("test1", "http://api.example.com", HttpMethod::Get, "/users");
        let e2 = ApiEndpoint::new("test2", "http://api.example.com", HttpMethod::Post, "/posts");

        registry.register(e1).unwrap();
        registry.register(e2).unwrap();

        let list = registry.list();
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn test_http_method_equality() {
        assert_eq!(HttpMethod::Get, HttpMethod::Get);
        assert_ne!(HttpMethod::Get, HttpMethod::Post);
    }

    #[test]
    fn test_api_response_latency() {
        let response = ApiResponse {
            status_code: 200,
            headers: HashMap::new(),
            body: "{}".to_string(),
            latency_ms: 150,
        };
        assert_eq!(response.latency_ms, 150);
    }

    #[test]
    fn test_api_response_headers() {
        let mut headers = HashMap::new();
        headers.insert("X-Custom-Header".to_string(), "value".to_string());

        let response = ApiResponse {
            status_code: 200,
            headers,
            body: "{}".to_string(),
            latency_ms: 100,
        };

        assert_eq!(response.headers.get("X-Custom-Header"), Some(&"value".to_string()));
    }

    #[test]
    fn test_api_registry_clone() {
        let registry = ApiRegistry::new();
        let endpoint = ApiEndpoint::new("test", "http://api.example.com", HttpMethod::Get, "/users");
        let id = endpoint.id.clone();

        registry.register(endpoint).unwrap();

        let cloned_registry = registry.clone();
        assert!(cloned_registry.get(&id).is_ok());
        assert_eq!(cloned_registry.count(), 1);
    }

    #[test]
    fn test_api_endpoint_serialization() {
        let endpoint = ApiEndpoint::new("test", "http://api.example.com", HttpMethod::Get, "/users");
        let json = serde_json::to_string(&endpoint).unwrap();
        let deserialized: ApiEndpoint = serde_json::from_str(&json).unwrap();
        assert_eq!(endpoint.id, deserialized.id);
        assert_eq!(endpoint.name, deserialized.name);
    }
}
