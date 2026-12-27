use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphQLQuery {
    pub query: String,
    pub variables: HashMap<String, serde_json::Value>,
    pub operation_name: Option<String>,
}

impl GraphQLQuery {
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            variables: HashMap::new(),
            operation_name: None,
        }
    }

    pub fn with_variable(mut self, key: impl Into<String>, value: serde_json::Value) -> Self {
        self.variables.insert(key.into(), value);
        self
    }

    pub fn with_operation(mut self, name: impl Into<String>) -> Self {
        self.operation_name = Some(name.into());
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphQLResponse {
    pub data: Option<serde_json::Value>,
    pub errors: Option<Vec<GraphQLError>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphQLError {
    pub message: String,
    pub locations: Option<Vec<ErrorLocation>>,
    pub path: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorLocation {
    pub line: usize,
    pub column: usize,
}

pub struct GraphQLClient {
    endpoint: String,
    headers: HashMap<String, String>,
}

impl GraphQLClient {
    pub fn new(endpoint: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
            headers: HashMap::new(),
        }
    }

    pub fn with_header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(key.into(), value.into());
        self
    }

    pub async fn query(&self, query: &GraphQLQuery) -> Result<GraphQLResponse> {
        let _request = serde_json::to_string(query)?;

        // Simulated implementation
        Ok(GraphQLResponse {
            data: Some(serde_json::json!({})),
            errors: None,
        })
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub fn headers(&self) -> &HashMap<String, String> {
        &self.headers
    }
}

impl Clone for GraphQLClient {
    fn clone(&self) -> Self {
        Self {
            endpoint: self.endpoint.clone(),
            headers: self.headers.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_graphql_query_creation() {
        let query = GraphQLQuery::new("query { users { id name } }");
        assert_eq!(query.query, "query { users { id name } }");
        assert!(query.variables.is_empty());
        assert!(query.operation_name.is_none());
    }

    #[test]
    fn test_graphql_query_with_variables() {
        let query = GraphQLQuery::new("query GetUser($id: ID!) { user(id: $id) { name } }")
            .with_variable("id", serde_json::json!("123"));

        assert_eq!(query.variables.len(), 1);
        assert_eq!(query.variables.get("id"), Some(&serde_json::json!("123")));
    }

    #[test]
    fn test_graphql_query_with_operation() {
        let query = GraphQLQuery::new("query GetUser { users { id } }")
            .with_operation("GetUser");

        assert_eq!(query.operation_name, Some("GetUser".to_string()));
    }

    #[test]
    fn test_graphql_response_success() {
        let response = GraphQLResponse {
            data: Some(serde_json::json!({"users": []})),
            errors: None,
        };
        assert!(response.errors.is_none());
    }

    #[test]
    fn test_graphql_response_with_errors() {
        let errors = vec![GraphQLError {
            message: "Field not found".to_string(),
            locations: None,
            path: None,
        }];

        let response = GraphQLResponse {
            data: None,
            errors: Some(errors),
        };

        assert!(response.errors.is_some());
        assert_eq!(response.errors.as_ref().unwrap().len(), 1);
    }

    #[test]
    fn test_error_location() {
        let location = ErrorLocation {
            line: 1,
            column: 5,
        };
        assert_eq!(location.line, 1);
        assert_eq!(location.column, 5);
    }

    #[test]
    fn test_graphql_client_creation() {
        let client = GraphQLClient::new("http://api.example.com/graphql");
        assert_eq!(client.endpoint(), "http://api.example.com/graphql");
        assert!(client.headers().is_empty());
    }

    #[test]
    fn test_graphql_client_with_headers() {
        let client = GraphQLClient::new("http://api.example.com/graphql")
            .with_header("Authorization", "Bearer token")
            .with_header("Content-Type", "application/json");

        assert_eq!(client.headers().len(), 2);
        assert_eq!(client.headers().get("Authorization"), Some(&"Bearer token".to_string()));
    }

    #[tokio::test]
    async fn test_graphql_client_query() {
        let client = GraphQLClient::new("http://api.example.com/graphql");
        let query = GraphQLQuery::new("query { users { id name } }");

        let response = client.query(&query).await.unwrap();
        assert!(response.errors.is_none());
        assert!(response.data.is_some());
    }

    #[test]
    fn test_graphql_client_clone() {
        let client = GraphQLClient::new("http://api.example.com/graphql")
            .with_header("Auth", "token");

        let cloned = client.clone();
        assert_eq!(cloned.endpoint(), client.endpoint());
        assert_eq!(cloned.headers().len(), client.headers().len());
    }

    #[test]
    fn test_graphql_query_serialization() {
        let query = GraphQLQuery::new("query { users { id } }")
            .with_variable("id", serde_json::json!("123"));

        let json = serde_json::to_string(&query).unwrap();
        let deserialized: GraphQLQuery = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.query, query.query);
    }
}
