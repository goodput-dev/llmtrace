//! HTTP Client for LLMTrace API
//!
//! This client is used by the MCP server to communicate with a running LLMTrace server.
//! All trace data access goes through the LLMTrace HTTP API.

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// HTTP client for LLMTrace API
pub struct LLMTraceClient {
    /// Base URL of the LLMTrace server
    base_url: String,
    /// HTTP client
    client: reqwest::Client,
}

/// Trace from the API
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trace {
    pub id: String,
    pub name: Option<String>,
    pub timestamp: Option<String>,
    pub environment: Option<String>,
    pub user_id: Option<String>,
    pub session_id: Option<String>,
    pub tags: Option<Vec<String>>,
    pub input: Option<serde_json::Value>,
    pub output: Option<serde_json::Value>,
    pub metadata: Option<serde_json::Value>,
    #[serde(default)]
    pub total_cost: Option<f64>,
    #[serde(default)]
    pub total_tokens: Option<i64>,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub has_error: bool,
}

/// Observation from the API
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Observation {
    pub id: String,
    pub trace_id: Option<String>,
    pub name: Option<String>,
    pub observation_type: String,
    pub start_time: String,
    pub end_time: Option<String>,
    pub level: Option<String>,
    pub status_message: Option<String>,
    pub model: Option<String>,
    pub input: Option<serde_json::Value>,
    pub output: Option<serde_json::Value>,
    pub metadata: Option<serde_json::Value>,
    pub parent_observation_id: Option<String>,
    #[serde(default)]
    pub latency: Option<f64>,
    #[serde(default)]
    pub time_to_first_token: Option<f64>,
    #[serde(default)]
    pub input_usage: Option<i64>,
    #[serde(default)]
    pub output_usage: Option<i64>,
    #[serde(default)]
    pub total_usage: Option<i64>,
    #[serde(default)]
    pub input_cost: Option<f64>,
    #[serde(default)]
    pub output_cost: Option<f64>,
    #[serde(default)]
    pub total_cost: Option<f64>,
}

/// Query result from the API
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<serde_json::Value>>,
    pub row_count: usize,
    #[serde(default)]
    pub truncated: bool,
}

/// Schema info from the API
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaInfo {
    pub tables: Vec<TableSchema>,
    pub query_templates: Vec<QueryTemplate>,
}

/// Table schema
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableSchema {
    pub name: String,
    pub columns: Vec<ColumnSchema>,
}

/// Column schema
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColumnSchema {
    pub name: String,
    #[serde(rename = "type")]
    pub column_type: String,
    pub nullable: bool,
}

/// Query template
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryTemplate {
    pub name: String,
    pub description: String,
    pub sql: String,
}

impl LLMTraceClient {
    /// Create a new client
    pub fn new(base_url: &str, timeout_secs: u64) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(timeout_secs))
            .build()
            .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

        Ok(Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            client,
        })
    }

    /// Check if the server is reachable
    pub async fn health_check(&self) -> Result<(), String> {
        let url = format!("{}/api/traces?limit=1", self.base_url);
        self.client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Server not reachable: {}", e))?
            .error_for_status()
            .map_err(|e| format!("Server health check failed: {}", e))?;
        Ok(())
    }

    /// Get a trace by ID
    pub async fn get_trace(&self, trace_id: &str) -> Result<Trace, String> {
        let url = format!("{}/api/traces/{}", self.base_url, trace_id);
        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Request failed: {}", e))?;

        if !response.status().is_success() {
            return Err(format!("Trace not found: {}", trace_id));
        }

        response
            .json()
            .await
            .map_err(|e| format!("Failed to parse trace: {}", e))
    }

    /// Get observations for a trace
    pub async fn get_observations(&self, trace_id: &str) -> Result<Vec<Observation>, String> {
        let url = format!("{}/api/traces/{}/observations", self.base_url, trace_id);
        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Request failed: {}", e))?;

        if !response.status().is_success() {
            return Err(format!(
                "Failed to get observations for trace: {}",
                trace_id
            ));
        }

        response
            .json()
            .await
            .map_err(|e| format!("Failed to parse observations: {}", e))
    }

    /// Execute a SQL query
    pub async fn execute_query(&self, sql: &str) -> Result<QueryResult, String> {
        let url = format!("{}/api/query", self.base_url);
        let response = self
            .client
            .post(&url)
            .json(&serde_json::json!({ "sql": sql }))
            .send()
            .await
            .map_err(|e| format!("Request failed: {}", e))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Query failed ({}): {}", status, body));
        }

        response
            .json()
            .await
            .map_err(|e| format!("Failed to parse query result: {}", e))
    }

    /// Get schema information
    pub async fn get_schema(&self) -> Result<SchemaInfo, String> {
        let url = format!("{}/api/schema", self.base_url);
        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Request failed: {}", e))?;

        if !response.status().is_success() {
            // Return default schema if endpoint doesn't exist
            return Ok(SchemaInfo {
                tables: vec![],
                query_templates: vec![],
            });
        }

        response
            .json()
            .await
            .map_err(|e| format!("Failed to parse schema: {}", e))
    }

    /// Search for traces
    pub async fn search_traces(&self, options: SearchOptions) -> Result<Vec<Trace>, String> {
        let mut url = format!("{}/api/traces/search?", self.base_url);

        if let Some(name) = &options.name {
            url.push_str(&format!("name={}&", Self::url_encode(name)));
        }
        if let Some(env) = &options.environment {
            url.push_str(&format!("environment={}&", Self::url_encode(env)));
        }
        if let Some(user_id) = &options.user_id {
            url.push_str(&format!("user_id={}&", Self::url_encode(user_id)));
        }
        if let Some(error) = options.error {
            url.push_str(&format!("error={}&", error));
        }
        if let Some(min_cost) = options.min_cost {
            url.push_str(&format!("min_cost={}&", min_cost));
        }
        if let Some(limit) = options.limit {
            url.push_str(&format!("limit={}&", limit));
        }

        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Request failed: {}", e))?;

        if !response.status().is_success() {
            // Fall back to basic traces endpoint
            return self.get_traces(options.limit.unwrap_or(50)).await;
        }

        response
            .json()
            .await
            .map_err(|e| format!("Failed to parse traces: {}", e))
    }

    /// Simple URL encoding for query parameters
    fn url_encode(s: &str) -> String {
        let mut result = String::new();
        for c in s.chars() {
            match c {
                'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.' | '~' => {
                    result.push(c);
                }
                ' ' => result.push('+'),
                _ => {
                    for byte in c.to_string().as_bytes() {
                        result.push_str(&format!("%{:02X}", byte));
                    }
                }
            }
        }
        result
    }

    /// Get recent traces
    pub async fn get_traces(&self, limit: usize) -> Result<Vec<Trace>, String> {
        let url = format!("{}/api/traces?limit={}", self.base_url, limit);
        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Request failed: {}", e))?;

        if !response.status().is_success() {
            return Err("Failed to get traces".to_string());
        }

        response
            .json()
            .await
            .map_err(|e| format!("Failed to parse traces: {}", e))
    }
}

/// Options for searching traces
#[derive(Debug, Default)]
pub struct SearchOptions {
    pub name: Option<String>,
    pub environment: Option<String>,
    pub user_id: Option<String>,
    pub error: Option<bool>,
    pub min_cost: Option<f64>,
    pub limit: Option<usize>,
}
