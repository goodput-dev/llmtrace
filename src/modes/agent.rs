//! Agent/Sidecar Mode Implementation
//!
//! Agent mode acts as a lightweight proxy that receives traces via IPC
//! and forwards them to a cloud collector via TLS/TCP.
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────┐
//! │                  AgentMode                          │
//! │                                                     │
//! │  ┌──────────────┐    ┌──────────────────────┐      │
//! │  │ IPC Listener │───►│ Buffer (VecDeque)    │      │
//! │  │ (nng Rep0)   │    │ max 10,000 messages  │      │
//! │  └──────────────┘    └──────────┬───────────┘      │
//! │                                 │                  │
//! │                    ┌────────────▼────────────┐     │
//! │                    │ Cloud Forwarder Task    │     │
//! │                    │ • Batch (100 msgs)      │     │
//! │                    │ • Retry with backoff    │     │
//! │                    │ • API key auth          │     │
//! │                    └────────────┬────────────┘     │
//! │                                 ▼                  │
//! └─────────────────────────────────────────────────────┘
//!                          Cloud Collector
//! ```

use crate::error::Error;
use crate::messaging::{MessageWrapper, ResponseWrapper};
use async_nng::AsyncSocket;
use nng::{options::Options, Message as NngMessage, Protocol, Socket};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tracing::{debug, error, info, warn};

/// Configuration for agent/sidecar mode
#[derive(Debug, Clone)]
pub struct AgentModeConfig {
    /// IPC URL to listen on (e.g., ipc:///tmp/llmtrace.ipc)
    pub listen_url: String,
    /// Cloud collector URL to forward to (e.g., tcp://collector.example.com:9001)
    pub forward_url: String,
    /// Project ID for cloud collector
    pub project_id: String,
    /// API key for authentication
    pub api_key: String,
    /// Buffer size for handling temporary outages
    pub buffer_size: usize,
    /// Batch size for efficient forwarding
    pub batch_size: usize,
    /// Flush interval in milliseconds
    pub flush_interval_ms: u64,
    /// Enable compression (placeholder for future)
    pub compress: bool,
    /// Optional TLS configuration
    pub tls_config: Option<TlsConfig>,
    /// Maximum retry attempts for cloud forwarding
    pub max_retries: u32,
    /// Base delay for exponential backoff (ms)
    pub retry_base_delay_ms: u64,
    /// Maximum delay for exponential backoff (ms)
    pub retry_max_delay_ms: u64,
}

#[derive(Debug, Clone)]
pub struct TlsConfig {
    pub cert_path: Option<String>,
    pub key_path: Option<String>,
    pub ca_path: Option<String>,
}

impl Default for AgentModeConfig {
    fn default() -> Self {
        Self {
            listen_url: "ipc:///tmp/llmtrace.ipc".to_string(),
            forward_url: "tcp://localhost:9001".to_string(),
            project_id: "".to_string(),
            api_key: "".to_string(),
            buffer_size: 10000,
            batch_size: 100,
            flush_interval_ms: 1000, // 1 second
            compress: false,         // Disabled for now
            tls_config: None,
            max_retries: 5,
            retry_base_delay_ms: 100,
            retry_max_delay_ms: 30000, // 30 seconds
        }
    }
}

/// Statistics for the agent
#[derive(Debug, Default)]
pub struct AgentStats {
    pub messages_received: u64,
    pub messages_forwarded: u64,
    pub messages_dropped: u64,
    pub forward_failures: u64,
    pub buffer_high_watermark: usize,
}

/// Agent/Sidecar mode runner
pub struct AgentMode {
    config: AgentModeConfig,
    buffer: Arc<Mutex<VecDeque<MessageWrapper>>>,
    running: Arc<Mutex<bool>>,
    stats: Arc<Mutex<AgentStats>>,
    listener_handle: Option<JoinHandle<()>>,
    forwarder_handle: Option<JoinHandle<()>>,
    cloud_connected: Arc<Mutex<bool>>,
}

impl AgentMode {
    /// Create a new agent mode instance
    pub fn new(config: AgentModeConfig) -> Self {
        Self {
            config,
            buffer: Arc::new(Mutex::new(VecDeque::new())),
            running: Arc::new(Mutex::new(false)),
            stats: Arc::new(Mutex::new(AgentStats::default())),
            listener_handle: None,
            forwarder_handle: None,
            cloud_connected: Arc::new(Mutex::new(false)),
        }
    }

    /// Start agent mode
    pub async fn start(&mut self) -> Result<(), Error> {
        println!("🚀 Starting LLMTrace in Agent/Sidecar Mode");
        println!("   Listen:  {}", self.config.listen_url);
        println!("   Forward: {}", self.config.forward_url);
        println!("   Project: {}", self.config.project_id);
        println!("   Buffer:  {} messages", self.config.buffer_size);
        println!("   Batch:   {} messages", self.config.batch_size);
        println!("   Flush:   every {}ms", self.config.flush_interval_ms);

        // Validate configuration
        if self.config.project_id.is_empty() || self.config.api_key.is_empty() {
            return Err(Error::Config(
                "Project ID and API key are required in agent mode".to_string(),
            ));
        }

        // Set running flag
        *self.running.lock().await = true;

        // Start IPC listener task
        println!("   📡 Starting IPC listener...");
        self.start_ipc_listener().await?;

        // Start cloud forwarder task
        println!("   ☁️  Starting cloud forwarder...");
        self.start_cloud_forwarder().await?;

        println!("\n✨ Agent is ready!");
        println!("   Applications can connect to: {}", self.config.listen_url);
        println!("   Forwarding to: {}\n", self.config.forward_url);
        println!("   Press Ctrl+C to stop\n");

        // Wait for Ctrl+C
        tokio::signal::ctrl_c()
            .await
            .map_err(|e| Error::General(format!("Signal error: {}", e)))?;

        // Graceful shutdown
        self.stop().await?;

        Ok(())
    }

    /// Start the IPC listener task
    async fn start_ipc_listener(&mut self) -> Result<(), Error> {
        // Create IPC socket (Rep0 for request-reply)
        let socket = Socket::new(Protocol::Rep0)?;
        socket.listen(&self.config.listen_url)?;

        // Convert to async socket
        let async_socket: AsyncSocket = socket.try_into().map_err(|e: nng::Error| {
            Error::General(format!("Failed to create async socket: {}", e))
        })?;

        let socket = Arc::new(Mutex::new(async_socket));
        let buffer = Arc::clone(&self.buffer);
        let running = Arc::clone(&self.running);
        let stats = Arc::clone(&self.stats);
        let buffer_size = self.config.buffer_size;
        let project_id = self.config.project_id.clone();
        let api_key = self.config.api_key.clone();

        let handle = tokio::spawn(async move {
            info!("IPC listener started");

            while *running.lock().await {
                // Receive message from application
                let msg_result = {
                    let mut socket_guard = socket.lock().await;
                    // Use a short timeout to allow checking running flag
                    // A timeout yields None and the loop continues
                    tokio::time::timeout(Duration::from_millis(100), socket_guard.receive(None))
                        .await
                        .ok()
                };

                if let Some(Ok(msg)) = msg_result {
                    // Deserialize the message wrapper
                    let data = msg.as_slice();
                    match serde_json::from_slice::<MessageWrapper>(data) {
                        Ok(mut wrapper) => {
                            // Inject authentication
                            wrapper.project_id = Some(project_id.clone());
                            wrapper.api_key = Some(api_key.clone());

                            // Add to buffer
                            let mut buf = buffer.lock().await;
                            let mut stats_guard = stats.lock().await;
                            stats_guard.messages_received += 1;

                            if buf.len() >= buffer_size {
                                // Buffer full, drop oldest message
                                buf.pop_front();
                                stats_guard.messages_dropped += 1;
                                warn!("Buffer full, dropping oldest message");
                            }

                            buf.push_back(wrapper.clone());

                            // Track high watermark
                            if buf.len() > stats_guard.buffer_high_watermark {
                                stats_guard.buffer_high_watermark = buf.len();
                            }

                            debug!("Message buffered, buffer size: {}", buf.len());
                            drop(stats_guard);
                            drop(buf);

                            // Send acknowledgment response
                            let response = ResponseWrapper {
                                request_id: wrapper.request_id.clone(),
                                response: serde_json::json!({"status": "buffered"}),
                                timestamp: chrono::Utc::now().to_rfc3339(),
                            };

                            let response_bytes =
                                serde_json::to_vec(&response).unwrap_or_else(|_| b"null".to_vec());
                            let mut socket_guard = socket.lock().await;
                            let response_msg = NngMessage::from(response_bytes.as_slice());
                            if let Err((_, e)) = socket_guard.send(response_msg, None).await {
                                error!("Failed to send acknowledgment: {}", e);
                            }
                        }
                        Err(e) => {
                            error!("Error deserializing message: {}", e);
                            // Send error response
                            let response = ResponseWrapper {
                                request_id: "unknown".to_string(),
                                response: serde_json::json!({"error": e.to_string()}),
                                timestamp: chrono::Utc::now().to_rfc3339(),
                            };
                            let response_bytes =
                                serde_json::to_vec(&response).unwrap_or_else(|_| b"null".to_vec());
                            let mut socket_guard = socket.lock().await;
                            let response_msg = NngMessage::from(response_bytes.as_slice());
                            let _ = socket_guard.send(response_msg, None).await;
                        }
                    }
                }
            }

            info!("IPC listener stopped");
        });

        self.listener_handle = Some(handle);
        Ok(())
    }

    /// Start the cloud forwarder task
    async fn start_cloud_forwarder(&mut self) -> Result<(), Error> {
        let buffer = Arc::clone(&self.buffer);
        let running = Arc::clone(&self.running);
        let stats = Arc::clone(&self.stats);
        let cloud_connected = Arc::clone(&self.cloud_connected);
        let config = self.config.clone();

        let handle = tokio::spawn(async move {
            info!("Cloud forwarder started");

            // Create cloud socket (Req0 for request)
            let cloud_socket = match Self::connect_to_cloud(&config).await {
                Ok(socket) => {
                    *cloud_connected.lock().await = true;
                    info!("Connected to cloud collector at {}", config.forward_url);
                    Some(Arc::new(Mutex::new(socket)))
                }
                Err(e) => {
                    error!("Failed to connect to cloud collector: {}", e);
                    *cloud_connected.lock().await = false;
                    None
                }
            };

            let flush_interval = Duration::from_millis(config.flush_interval_ms);
            let mut interval = tokio::time::interval(flush_interval);

            while *running.lock().await {
                interval.tick().await;

                // Check if we have messages to forward
                let batch = {
                    let mut buf = buffer.lock().await;
                    if buf.is_empty() {
                        continue;
                    }

                    // Take up to batch_size messages
                    let batch_size = config.batch_size.min(buf.len());
                    buf.drain(..batch_size).collect::<Vec<_>>()
                };

                if batch.is_empty() {
                    continue;
                }

                // Forward batch to cloud
                if let Some(ref socket) = cloud_socket {
                    match Self::forward_batch_with_retry(socket, &batch, &config, &stats).await {
                        Ok(()) => {
                            let mut stats_guard = stats.lock().await;
                            stats_guard.messages_forwarded += batch.len() as u64;
                            debug!("Forwarded {} messages to cloud", batch.len());
                        }
                        Err(e) => {
                            error!("Failed to forward batch: {}", e);
                            // Re-add messages to buffer
                            let mut buf = buffer.lock().await;
                            for msg in batch.into_iter().rev() {
                                if buf.len() < config.buffer_size {
                                    buf.push_front(msg);
                                } else {
                                    let mut stats_guard = stats.lock().await;
                                    stats_guard.messages_dropped += 1;
                                }
                            }
                        }
                    }
                } else {
                    // Try to reconnect
                    match Self::connect_to_cloud(&config).await {
                        Ok(_socket) => {
                            *cloud_connected.lock().await = true;
                            info!("Reconnected to cloud collector");
                            // Re-add messages to buffer for next iteration
                            let mut buf = buffer.lock().await;
                            for msg in batch.into_iter().rev() {
                                if buf.len() < config.buffer_size {
                                    buf.push_front(msg);
                                }
                            }
                        }
                        Err(e) => {
                            debug!("Still unable to connect to cloud: {}", e);
                            // Re-add messages to buffer
                            let mut buf = buffer.lock().await;
                            for msg in batch.into_iter().rev() {
                                if buf.len() < config.buffer_size {
                                    buf.push_front(msg);
                                } else {
                                    let mut stats_guard = stats.lock().await;
                                    stats_guard.messages_dropped += 1;
                                }
                            }
                        }
                    }
                }
            }

            info!("Cloud forwarder stopped");
        });

        self.forwarder_handle = Some(handle);
        Ok(())
    }

    /// Connect to cloud collector
    async fn connect_to_cloud(config: &AgentModeConfig) -> Result<AsyncSocket, Error> {
        let socket = Socket::new(Protocol::Req0)?;

        // Set socket options for better reliability
        socket
            .set_opt::<nng::options::SendTimeout>(Some(Duration::from_secs(30)))
            .map_err(|e| Error::General(format!("Failed to set send timeout: {}", e)))?;
        socket
            .set_opt::<nng::options::RecvTimeout>(Some(Duration::from_secs(30)))
            .map_err(|e| Error::General(format!("Failed to set recv timeout: {}", e)))?;

        // Connect to cloud collector
        socket.dial(&config.forward_url)?;

        // Convert to async socket
        let async_socket: AsyncSocket = socket.try_into().map_err(|e: nng::Error| {
            Error::General(format!("Failed to create async socket: {}", e))
        })?;

        Ok(async_socket)
    }

    /// Forward a batch of messages with retry logic
    async fn forward_batch_with_retry(
        socket: &Arc<Mutex<AsyncSocket>>,
        batch: &[MessageWrapper],
        config: &AgentModeConfig,
        stats: &Arc<Mutex<AgentStats>>,
    ) -> Result<(), Error> {
        let mut retry_count = 0;
        let mut delay_ms = config.retry_base_delay_ms;

        loop {
            match Self::forward_batch(socket, batch).await {
                Ok(()) => return Ok(()),
                Err(e) => {
                    retry_count += 1;
                    if retry_count >= config.max_retries {
                        let mut stats_guard = stats.lock().await;
                        stats_guard.forward_failures += 1;
                        return Err(Error::General(format!(
                            "Failed to forward after {} retries: {}",
                            config.max_retries, e
                        )));
                    }

                    warn!(
                        "Forward attempt {} failed: {}, retrying in {}ms",
                        retry_count, e, delay_ms
                    );
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;

                    // Exponential backoff
                    delay_ms = (delay_ms * 2).min(config.retry_max_delay_ms);
                }
            }
        }
    }

    /// Forward a batch of messages to cloud
    async fn forward_batch(
        socket: &Arc<Mutex<AsyncSocket>>,
        batch: &[MessageWrapper],
    ) -> Result<(), Error> {
        for wrapper in batch {
            // Serialize the message
            let data = serde_json::to_vec(wrapper)
                .map_err(|e| Error::General(format!("Serialization error: {}", e)))?;

            // Send to cloud
            let msg = NngMessage::from(data.as_slice());
            let mut socket_guard = socket.lock().await;
            socket_guard
                .send(msg, None)
                .await
                .map_err(|(_, e)| Error::General(format!("Send error: {}", e)))?;

            // Wait for response
            let response = socket_guard
                .receive(None)
                .await
                .map_err(|e| Error::General(format!("Receive error: {:?}", e)))?;

            // Verify response (basic check)
            let response_data = response.as_slice();
            if let Ok(resp) = serde_json::from_slice::<ResponseWrapper>(response_data) {
                if resp.request_id != wrapper.request_id {
                    warn!(
                        "Response ID mismatch: expected {}, got {}",
                        wrapper.request_id, resp.request_id
                    );
                }
            }
        }

        Ok(())
    }

    /// Stop agent mode gracefully
    pub async fn stop(&mut self) -> Result<(), Error> {
        println!("⏳ Stopping agent mode...");

        // Set running flag to false
        *self.running.lock().await = false;

        // Flush remaining buffer
        let remaining = {
            let buf = self.buffer.lock().await;
            buf.len()
        };
        if remaining > 0 {
            println!("   Flushing {} remaining messages...", remaining);
            // Give forwarder time to flush
            tokio::time::sleep(Duration::from_secs(2)).await;
        }

        // Wait for tasks to finish
        if let Some(handle) = self.listener_handle.take() {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if !handle.is_finished() {
                handle.abort();
            }
        }

        if let Some(handle) = self.forwarder_handle.take() {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if !handle.is_finished() {
                handle.abort();
            }
        }

        // Print stats
        let stats = self.stats.lock().await;
        println!("\n📊 Agent Statistics:");
        println!("   Messages received:  {}", stats.messages_received);
        println!("   Messages forwarded: {}", stats.messages_forwarded);
        println!("   Messages dropped:   {}", stats.messages_dropped);
        println!("   Forward failures:   {}", stats.forward_failures);
        println!("   Buffer high water:  {}", stats.buffer_high_watermark);

        println!("\n✅ Agent mode stopped");
        Ok(())
    }

    /// Get current statistics
    pub async fn stats(&self) -> AgentStats {
        let stats = self.stats.lock().await;
        AgentStats {
            messages_received: stats.messages_received,
            messages_forwarded: stats.messages_forwarded,
            messages_dropped: stats.messages_dropped,
            forward_failures: stats.forward_failures,
            buffer_high_watermark: stats.buffer_high_watermark,
        }
    }

    /// Check if connected to cloud
    pub async fn is_cloud_connected(&self) -> bool {
        *self.cloud_connected.lock().await
    }
}

impl Drop for AgentMode {
    fn drop(&mut self) {
        // Abort any running tasks
        if let Some(handle) = self.listener_handle.take() {
            if !handle.is_finished() {
                handle.abort();
            }
        }
        if let Some(handle) = self.forwarder_handle.take() {
            if !handle.is_finished() {
                handle.abort();
            }
        }
    }
}
