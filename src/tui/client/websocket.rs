//! WebSocket client for live streaming

use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::sync::Mutex;

use crate::models::Trace;

/// WebSocket handler for live streaming
pub struct WebSocketHandler {
    /// Shutdown signal sender
    shutdown_tx: mpsc::Sender<()>,
}

impl WebSocketHandler {
    /// Connect to the WebSocket endpoint
    pub async fn connect(url: &str, trace_buffer: Arc<Mutex<Vec<Trace>>>) -> Result<Self, String> {
        let (shutdown_tx, mut shutdown_rx) = mpsc::channel::<()>(1);

        // For now, use SSE polling as a fallback since we don't have a full WS client
        // In a production implementation, we would use tokio-tungstenite here
        let url = url.to_string();
        let buffer = trace_buffer.clone();

        // Spawn the connection handler
        tokio::spawn(async move {
            // Convert WebSocket URL back to HTTP for SSE
            let sse_url = url
                .replace("ws://", "http://")
                .replace("wss://", "https://")
                .replace("/api/live", "/api/traces/stream");

            let client = reqwest::Client::new();

            loop {
                tokio::select! {
                    _ = shutdown_rx.recv() => {
                        break;
                    }
                    result = poll_traces(&client, &sse_url) => {
                        if let Ok(traces) = result {
                            let mut buf = buffer.lock().await;
                            buf.extend(traces);
                        }
                        // Wait before next poll
                        tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
                    }
                }
            }
        });

        Ok(Self { shutdown_tx })
    }

    /// Close the WebSocket connection
    pub async fn close(self) {
        let _ = self.shutdown_tx.send(()).await;
    }
}

/// Poll for new traces (fallback when WebSocket not available)
async fn poll_traces(client: &reqwest::Client, url: &str) -> Result<Vec<Trace>, String> {
    // Try to get recent traces
    let base_url = url.replace("/api/traces/stream", "");
    let traces_url = format!("{}/api/traces?limit=10", base_url);

    let resp = client
        .get(&traces_url)
        .send()
        .await
        .map_err(|e| format!("Poll failed: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("Server returned {}", resp.status()));
    }

    // Parse response
    let text = resp
        .text()
        .await
        .map_err(|e| format!("Failed to read response: {}", e))?;

    // Try parsing as array
    if let Ok(traces) = serde_json::from_str::<Vec<Trace>>(&text) {
        return Ok(traces);
    }

    // Try parsing as object
    #[derive(serde::Deserialize)]
    struct TracesResponse {
        traces: Vec<Trace>,
    }

    if let Ok(resp) = serde_json::from_str::<TracesResponse>(&text) {
        return Ok(resp.traces);
    }

    Ok(Vec::new())
}

/// Message types for WebSocket communication
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type")]
pub enum WsMessage {
    /// New trace received
    #[serde(rename = "trace")]
    Trace { data: Trace },

    /// New observation received
    #[serde(rename = "observation")]
    Observation { data: serde_json::Value },

    /// Ping message
    #[serde(rename = "ping")]
    Ping,

    /// Pong response
    #[serde(rename = "pong")]
    Pong,

    /// Error message
    #[serde(rename = "error")]
    Error { message: String },
}
