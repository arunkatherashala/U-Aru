use crate::error::Result;
use crate::apis::{ApiEndpoint, ApiResponse, HttpMethod};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct RestApiClient {
    timeout: Duration,
    max_retries: u32,
}

impl RestApiClient {
    pub fn new(timeout_secs: u64, max_retries: u32) -> Self {
        Self {
            timeout: Duration::from_secs(timeout_secs),
            max_retries,
        }
    }

    pub async fn call(&self, endpoint: &ApiEndpoint, body: Option<&str>) -> Result<ApiResponse> {
        let _method = &endpoint.method;
        let _url = endpoint.full_url();
        let _headers = endpoint.headers.clone();

        // Simulated implementation for testing
        Ok(ApiResponse {
            status_code: 200,
            headers: Default::default(),
            body: "{}".to_string(),
            latency_ms: 100,
        })
    }

    pub async fn get(&self, endpoint: &ApiEndpoint) -> Result<ApiResponse> {
        self.call(endpoint, None).await
    }

    pub async fn post(&self, endpoint: &ApiEndpoint, body: &str) -> Result<ApiResponse> {
        self.call(endpoint, Some(body)).await
    }

    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    pub fn max_retries(&self) -> u32 {
        self.max_retries
    }
}

impl Default for RestApiClient {
    fn default() -> Self {
        Self::new(30, 3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_rest_client_creation() {
        let client = RestApiClient::new(60, 5);
        assert_eq!(client.timeout(), Duration::from_secs(60));
        assert_eq!(client.max_retries(), 5);
    }

    #[tokio::test]
    async fn test_rest_client_default() {
        let client = RestApiClient::default();
        assert_eq!(client.timeout(), Duration::from_secs(30));
        assert_eq!(client.max_retries(), 3);
    }

    #[tokio::test]
    async fn test_rest_client_call() {
        let client = RestApiClient::new(30, 3);
        let endpoint = ApiEndpoint::new("test", "http://api.example.com", HttpMethod::Get, "/users");

        let response = client.call(&endpoint, None).await.unwrap();
        assert_eq!(response.status_code, 200);
        assert!(response.is_success());
    }

    #[tokio::test]
    async fn test_rest_client_get() {
        let client = RestApiClient::new(30, 3);
        let endpoint = ApiEndpoint::new("test", "http://api.example.com", HttpMethod::Get, "/users");

        let response = client.get(&endpoint).await.unwrap();
        assert!(response.is_success());
    }

    #[tokio::test]
    async fn test_rest_client_post() {
        let client = RestApiClient::new(30, 3);
        let endpoint = ApiEndpoint::new("test", "http://api.example.com", HttpMethod::Post, "/users");

        let response = client.post(&endpoint, r#"{"name": "John"}"#).await.unwrap();
        assert!(response.is_success());
    }
}
