//! API client for the TUI
//!
//! Provides HTTP and WebSocket connectivity to the LLMTrace server.

pub mod http;
pub mod websocket;

use std::sync::Arc;
use tokio::sync::Mutex;

use crate::models::{Observation, Trace};

/// API client for connecting to LLMTrace server
pub struct ApiClient {
    /// Server base URL
    base_url: String,
    /// HTTP client
    http: reqwest::Client,
    /// WebSocket connection for live streaming
    ws_handler: Arc<Mutex<Option<websocket::WebSocketHandler>>>,
    /// Buffer for live traces
    live_trace_buffer: Arc<Mutex<Vec<Trace>>>,
}

impl ApiClient {
    /// Create a new API client
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            http: reqwest::Client::new(),
            ws_handler: Arc::new(Mutex::new(None)),
            live_trace_buffer: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Check server health
    pub async fn health_check(&self) -> Result<bool, String> {
        let url = format!("{}/api/health", self.base_url);

        match self.http.get(&url).send().await {
            Ok(resp) => {
                if resp.status().is_success() {
                    Ok(true)
                } else {
                    Ok(false)
                }
            }
            Err(e) => Err(format!("Connection failed: {}", e)),
        }
    }

    /// Get traces with pagination
    pub async fn get_traces(&self, limit: usize, offset: usize) -> Result<Vec<Trace>, String> {
        let url = format!(
            "{}/api/traces?limit={}&offset={}",
            self.base_url, limit, offset
        );

        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Request failed: {}", e))?;

        if !resp.status().is_success() {
            return Err(format!("Server returned {}", resp.status()));
        }

        // Parse response - handle both array and object formats
        let text = resp
            .text()
            .await
            .map_err(|e| format!("Failed to read response: {}", e))?;

        // Try parsing as array first
        if let Ok(traces) = serde_json::from_str::<Vec<Trace>>(&text) {
            return Ok(traces);
        }

        // Try parsing as object with "traces" field
        #[derive(serde::Deserialize)]
        struct TracesResponse {
            traces: Vec<Trace>,
        }

        if let Ok(resp) = serde_json::from_str::<TracesResponse>(&text) {
            return Ok(resp.traces);
        }

        Err("Failed to parse traces response".to_string())
    }

    /// Get observations for a trace
    pub async fn get_observations(&self, trace_id: &str) -> Result<Vec<Observation>, String> {
        let url = format!("{}/api/traces/{}/observations", self.base_url, trace_id);

        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Request failed: {}", e))?;

        if !resp.status().is_success() {
            return Err(format!("Server returned {}", resp.status()));
        }

        // Parse response
        let text = resp
            .text()
            .await
            .map_err(|e| format!("Failed to read response: {}", e))?;

        // Try parsing as array
        if let Ok(obs) = serde_json::from_str::<Vec<Observation>>(&text) {
            return Ok(obs);
        }

        // Try parsing as object with "observations" field
        #[derive(serde::Deserialize)]
        struct ObservationsResponse {
            observations: Vec<Observation>,
        }

        if let Ok(resp) = serde_json::from_str::<ObservationsResponse>(&text) {
            return Ok(resp.observations);
        }

        Err("Failed to parse observations response".to_string())
    }

    /// Start live streaming via WebSocket
    pub async fn start_live_stream(&self) -> Result<(), String> {
        let ws_url = self
            .base_url
            .replace("http://", "ws://")
            .replace("https://", "wss://");
        let ws_url = format!("{}/api/live", ws_url);

        let handler =
            websocket::WebSocketHandler::connect(&ws_url, self.live_trace_buffer.clone()).await?;

        let mut ws_guard = self.ws_handler.lock().await;
        *ws_guard = Some(handler);

        Ok(())
    }

    /// Stop live streaming
    pub async fn stop_live_stream(&self) {
        let mut ws_guard = self.ws_handler.lock().await;
        if let Some(handler) = ws_guard.take() {
            handler.close().await;
        }
    }

    /// Poll for new traces from live stream
    pub async fn poll_live_traces(&self) -> Option<Vec<Trace>> {
        let mut buffer = self.live_trace_buffer.lock().await;
        if buffer.is_empty() {
            None
        } else {
            Some(buffer.drain(..).collect())
        }
    }

    /// Get trace by ID
    pub async fn get_trace(&self, trace_id: &str) -> Result<Option<Trace>, String> {
        let url = format!("{}/api/traces/{}", self.base_url, trace_id);

        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Request failed: {}", e))?;

        if resp.status().as_u16() == 404 {
            return Ok(None);
        }

        if !resp.status().is_success() {
            return Err(format!("Server returned {}", resp.status()));
        }

        let trace = resp
            .json::<Trace>()
            .await
            .map_err(|e| format!("Failed to parse trace: {}", e))?;

        Ok(Some(trace))
    }

    /// Execute SQL query (for SQL mode)
    pub async fn execute_query(&self, sql: &str) -> Result<serde_json::Value, String> {
        let url = format!("{}/api/query", self.base_url);

        #[derive(serde::Serialize)]
        struct QueryRequest<'a> {
            sql: &'a str,
        }

        let resp = self
            .http
            .post(&url)
            .json(&QueryRequest { sql })
            .send()
            .await
            .map_err(|e| format!("Request failed: {}", e))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("Query failed ({}): {}", status, body));
        }

        resp.json::<serde_json::Value>()
            .await
            .map_err(|e| format!("Failed to parse query result: {}", e))
    }
}
