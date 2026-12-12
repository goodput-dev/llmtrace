//! HTTP client utilities

use std::time::Duration;

/// Create a configured HTTP client
pub fn create_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .build()
        .expect("Failed to create HTTP client")
}

/// API endpoints
pub struct Endpoints;

impl Endpoints {
    /// Health check endpoint
    pub fn health(base_url: &str) -> String {
        format!("{}/api/health", base_url)
    }

    /// List traces endpoint
    pub fn traces(base_url: &str, limit: usize, offset: usize) -> String {
        format!("{}/api/traces?limit={}&offset={}", base_url, limit, offset)
    }

    /// Get trace by ID
    pub fn trace(base_url: &str, trace_id: &str) -> String {
        format!("{}/api/traces/{}", base_url, trace_id)
    }

    /// Get observations for a trace
    pub fn observations(base_url: &str, trace_id: &str) -> String {
        format!("{}/api/traces/{}/observations", base_url, trace_id)
    }

    /// Execute SQL query
    pub fn query(base_url: &str) -> String {
        format!("{}/api/query", base_url)
    }

    /// Live stream WebSocket endpoint
    pub fn live_stream(base_url: &str) -> String {
        let ws_url = base_url
            .replace("http://", "ws://")
            .replace("https://", "wss://");
        format!("{}/api/live", ws_url)
    }

    /// Histogram endpoint
    pub fn histogram(base_url: &str, from: &str, to: &str, buckets: usize) -> String {
        format!(
            "{}/api/traces/histogram?from={}&to={}&buckets={}",
            base_url, from, to, buckets
        )
    }
}
