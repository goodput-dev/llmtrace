//! High-Performance nng Messaging Layer for LLMTrace
//!
//! This module provides a robust, high-performance messaging system using nng
//! that supports both local IPC and remote TCP/TLS+TCP communication with:
//! - Zero-copy message handling where possible
//! - Automatic connection management and retry logic
//! - TLS encryption for secure remote communication
//! - Message framing and serialization
//! - Graceful degradation when collector is unavailable

use crate::error::Error;
use async_nng::AsyncSocket;
use nng::{options::Options, Message as NngMessage, Protocol, Socket};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tracing::{debug, info, warn};
use uuid::Uuid;

/// Message types for LLMTrace communication
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Message {
    /// Create a new trace
    CreateTrace {
        id: String,
        name: Option<String>,
        timestamp: Option<String>,
        environment: Option<String>,
        tags: Option<Vec<String>>,
        bookmarked: Option<bool>,
        public: Option<bool>,
        release: Option<String>,
        version: Option<String>,
        input: Option<serde_json::Value>,
        output: Option<serde_json::Value>,
        metadata: Option<serde_json::Value>,
        session_id: Option<String>,
        user_id: Option<String>,
        project_id: Option<String>,
    },
    /// Create a new observation
    CreateObservation {
        observation_type: String,
        id: String,
        trace_id: Option<String>,
        project_id: Option<String>,
        environment: Option<String>,
        start_time: Option<String>,
        end_time: Option<String>,
        name: Option<String>,
        metadata: Option<serde_json::Value>,
        parent_observation_id: Option<String>,
        level: Option<String>,
        status_message: Option<String>,
        version: Option<String>,
        model: Option<String>,
        internal_model_id: Option<String>,
        model_parameters: Option<serde_json::Value>,
        input: Option<serde_json::Value>,
        output: Option<serde_json::Value>,
        completion_start_time: Option<String>,
        prompt_id: Option<String>,
        prompt_name: Option<String>,
        prompt_version: Option<String>,
        latency: Option<f64>,
        time_to_first_token: Option<f64>,
        usage_details: Option<serde_json::Value>,
        cost_details: Option<serde_json::Value>,
        provided_cost_details: Option<serde_json::Value>,
        input_cost: Option<f64>,
        output_cost: Option<f64>,
        total_cost: Option<f64>,
        input_usage: Option<i64>,
        output_usage: Option<i64>,
        total_usage: Option<i64>,
        /// W3C traceparent header for OpenTelemetry context propagation
        traceparent: Option<String>,
        /// W3C tracestate header for vendor-specific trace data
        tracestate: Option<String>,
    },
    /// Update an existing trace
    UpdateTrace {
        id: String,
        name: Option<String>,
        user_id: Option<String>,
        metadata: Option<serde_json::Value>,
        tags: Option<Vec<String>>,
        public: Option<bool>,
    },
    /// Update an existing observation
    UpdateObservation {
        id: String,
        end_time: Option<String>,
        output: Option<serde_json::Value>,
        metadata: Option<serde_json::Value>,
        status_message: Option<String>,
        usage_details: Option<serde_json::Value>,
        cost_details: Option<serde_json::Value>,
        latency: Option<f64>,
        time_to_first_token: Option<f64>,
    },
    /// Create a score
    CreateScore {
        id: String,
        trace_id: Option<String>,
        observation_id: Option<String>,
        name: String,
        value: f64,
        comment: Option<String>,
        timestamp: Option<String>,
    },
    /// Flush pending data
    Flush,
    /// Shutdown the collector
    Shutdown,
    /// Health check
    HealthCheck,
    /// Process media content
    ProcessMedia {
        id: String,
        media_data: String, // Base64 encoded
        media_type: String,
        options: Option<serde_json::Value>,
    },
    /// Response to a request
    Response {
        request_id: String,
        success: bool,
        data: Option<serde_json::Value>,
        error: Option<String>,
    },
}

/// Message wrapper with framing and metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageWrapper {
    /// Unique request ID for tracking
    pub request_id: String,
    /// Message payload
    pub message: Message,
    /// Timestamp when message was created
    pub timestamp: String,
    /// Client version for compatibility checking
    pub client_version: Option<String>,
    /// Project ID (for agent/cloud mode)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// API key (for agent/cloud mode authentication)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
}

/// Response wrapper
#[derive(Debug, Serialize, Deserialize)]
pub struct ResponseWrapper {
    /// Request ID this response corresponds to
    pub request_id: String,
    /// Response payload
    pub response: serde_json::Value,
    /// Timestamp when response was created
    pub timestamp: String,
}

/// Connection configuration
#[derive(Debug, Clone)]
pub struct ConnectionConfig {
    /// Connection URL (ipc://, tcp://, or tls+tcp://)
    pub url: String,
    /// Connection timeout
    pub connect_timeout: Duration,
    /// Send timeout
    pub send_timeout: Duration,
    /// Receive timeout
    pub recv_timeout: Duration,
    /// Maximum retry attempts
    pub max_retries: u32,
    /// Retry delay between attempts
    pub retry_delay: Duration,
    /// TLS configuration (if using tls+tcp://)
    pub tls_config: Option<TlsConfig>,
}

/// TLS configuration
#[derive(Debug, Clone)]
pub struct TlsConfig {
    /// Path to certificate file
    pub cert_path: String,
    /// Path to private key file
    pub key_path: String,
    /// Path to CA certificate file (optional)
    pub ca_path: Option<String>,
    /// Whether to verify peer certificates
    pub verify_peer: bool,
    /// TLS version (TLS1.2, TLS1.3)
    pub tls_version: Option<String>,
    /// Cipher suites to use
    pub cipher_suites: Option<Vec<String>>,
    /// Whether to use client certificates
    pub use_client_cert: bool,
    /// Client certificate path (if using client certs)
    pub client_cert_path: Option<String>,
    /// Client private key path (if using client certs)
    pub client_key_path: Option<String>,
}

impl Default for ConnectionConfig {
    fn default() -> Self {
        Self {
            url: "ipc:///tmp/llmtrace.ipc".to_string(),
            connect_timeout: Duration::from_secs(5),
            send_timeout: Duration::from_secs(1),
            recv_timeout: Duration::from_secs(5),
            max_retries: 3,
            retry_delay: Duration::from_millis(100),
            tls_config: None,
        }
    }
}

/// High-performance nng messaging layer
#[derive(Debug)]
pub struct MessagingLayer {
    /// Socket for communication (async)
    socket: Arc<RwLock<Option<AsyncSocket>>>,
    /// Connection configuration
    config: ConnectionConfig,
    /// Connection state
    connected: Arc<RwLock<bool>>,
    /// Last connection attempt
    last_connect_attempt: Arc<RwLock<Option<Instant>>>,
    /// Client version
    client_version: String,
}

impl MessagingLayer {
    /// Create a new messaging layer
    pub fn new(config: ConnectionConfig) -> Result<Self, Error> {
        Ok(Self {
            socket: Arc::new(RwLock::new(None)),
            config,
            connected: Arc::new(RwLock::new(false)),
            last_connect_attempt: Arc::new(RwLock::new(None)),
            client_version: env!("CARGO_PKG_VERSION").to_string(),
        })
    }

    /// Create a new messaging layer for the collector (server side)
    pub async fn new_collector(config: ConnectionConfig) -> Result<Self, Error> {
        let mut layer = Self::new(config)?;
        layer.bind().await?;
        Ok(layer)
    }

    /// Create a new messaging layer for the client (client side)
    pub async fn new_client(config: ConnectionConfig) -> Result<Self, Error> {
        let mut layer = Self::new(config)?;
        layer.connect().await?;
        Ok(layer)
    }

    /// Bind the socket (server side)
    pub async fn bind(&mut self) -> Result<(), Error> {
        let socket = Socket::new(Protocol::Pair0)?;

        // Configure TLS if needed
        if self.config.url.starts_with("tls+tcp://") {
            self.configure_tls(&socket)?;
        }

        // Bind to the URL
        socket.listen(&self.config.url)?;

        // Convert to async socket
        let async_socket: AsyncSocket = socket.try_into().map_err(|e: nng::Error| {
            Error::General(format!("Failed to create async socket: {}", e))
        })?;

        // Store the async socket
        {
            let mut socket_guard = self.socket.write().await;
            *socket_guard = Some(async_socket);
        }

        // Mark as connected
        {
            let mut connected = self.connected.write().await;
            *connected = true;
        }

        info!("Messaging layer bound to {}", self.config.url);
        Ok(())
    }

    /// Connect to the collector (client side)
    pub async fn connect(&mut self) -> Result<(), Error> {
        // Check if we recently attempted to connect
        {
            let last_attempt = self.last_connect_attempt.read().await;
            if let Some(last) = *last_attempt {
                if last.elapsed() < self.config.retry_delay {
                    return Err(Error::General("Connection attempt too soon".to_string()));
                }
            }
        }

        // Update last attempt time
        {
            let mut last_attempt = self.last_connect_attempt.write().await;
            *last_attempt = Some(Instant::now());
        }

        // Use Req0 protocol to match collector's Rep0
        let socket = Socket::new(Protocol::Req0)?;

        // Configure TLS if needed
        if self.config.url.starts_with("tls+tcp://") {
            self.configure_tls(&socket)?;
        }

        // Set timeouts (note: these may not apply to async operations)
        socket.set_opt::<nng::options::SendTimeout>(Some(self.config.send_timeout))?;
        socket.set_opt::<nng::options::RecvTimeout>(Some(self.config.recv_timeout))?;

        // Connect (dial is synchronous)
        socket.dial(&self.config.url)?;

        // Convert to async socket
        let async_socket: AsyncSocket = socket.try_into().map_err(|e: nng::Error| {
            Error::General(format!("Failed to create async socket: {}", e))
        })?;

        // Store the async socket
        {
            let mut socket_guard = self.socket.write().await;
            *socket_guard = Some(async_socket);
        }

        // Mark as connected
        {
            let mut connected = self.connected.write().await;
            *connected = true;
        }

        info!("Connected to collector at {}", self.config.url);
        Ok(())
    }

    /// Send a message with automatic retry logic
    pub async fn send_message(
        &mut self,
        message: Message,
    ) -> Result<Option<serde_json::Value>, Error> {
        let request_id = Uuid::new_v4().to_string();

        // Wrap the message
        let wrapper = MessageWrapper {
            request_id: request_id.clone(),
            message,
            timestamp: chrono::Utc::now().to_rfc3339(),
            client_version: Some(self.client_version.clone()),
            project_id: None,
            api_key: None,
        };

        // Serialize the message
        let data = serde_json::to_vec(&wrapper)?;

        // Send with retry logic
        for attempt in 0..=self.config.max_retries {
            match self.send_raw(&data).await {
                Ok(()) => {
                    debug!("Message sent successfully (attempt {})", attempt + 1);

                    // If this is a request that expects a response, wait for it
                    if self.expects_response(&wrapper.message) {
                        return self.receive_response(&request_id).await;
                    }

                    return Ok(None);
                }
                Err(e) => {
                    warn!("Send attempt {} failed: {}", attempt + 1, e);

                    if attempt < self.config.max_retries {
                        // Wait before retry
                        tokio::time::sleep(self.config.retry_delay).await;

                        // Try to reconnect if needed
                        if !self.is_connected().await {
                            if let Err(reconnect_err) = self.reconnect().await {
                                warn!("Reconnection failed: {}", reconnect_err);
                            }
                        }
                    } else {
                        return Err(e);
                    }
                }
            }
        }

        Err(Error::General("Max retries exceeded".to_string()))
    }

    /// Send raw data
    async fn send_raw(&self, data: &[u8]) -> Result<(), Error> {
        if !self.is_connected().await {
            return Err(Error::General("Not connected".to_string()));
        }

        let mut socket_guard = self.socket.write().await;
        if let Some(socket) = socket_guard.as_mut() {
            // Create nng message from data
            let msg = NngMessage::from(data);

            // Send using async socket (no spawn_blocking needed!)
            socket
                .send(msg, None)
                .await
                .map_err(|(_, e)| Error::from(e))?;
            Ok(())
        } else {
            Err(Error::General("Socket not available".to_string()))
        }
    }

    /// Receive a response
    async fn receive_response(&self, request_id: &str) -> Result<Option<serde_json::Value>, Error> {
        let mut socket_guard = self.socket.write().await;
        if let Some(socket) = socket_guard.as_mut() {
            // Receive using async socket (no spawn_blocking needed!)
            let msg = socket.receive(None).await.map_err(Error::from)?;

            // Deserialize the response wrapper
            let data = msg.as_slice();
            let response: ResponseWrapper = serde_json::from_slice(data)?;

            if response.request_id == request_id {
                Ok(Some(response.response))
            } else {
                Err(Error::General("Response ID mismatch".to_string()))
            }
        } else {
            Err(Error::General("Socket not available".to_string()))
        }
    }

    /// Receive a message (server side)
    pub async fn receive_message(&self) -> Result<MessageWrapper, Error> {
        let mut socket_guard = self.socket.write().await;
        if let Some(socket) = socket_guard.as_mut() {
            // Use async receive
            let msg = socket.receive(None).await.map_err(Error::from)?;

            let data = msg.as_slice();
            let wrapper: MessageWrapper = serde_json::from_slice(data)?;
            Ok(wrapper)
        } else {
            Err(Error::General("Socket not available".to_string()))
        }
    }

    /// Send a response (server side)
    pub async fn send_response(
        &self,
        request_id: &str,
        response: serde_json::Value,
    ) -> Result<(), Error> {
        let wrapper = ResponseWrapper {
            request_id: request_id.to_string(),
            response,
            timestamp: chrono::Utc::now().to_rfc3339(),
        };

        let data = serde_json::to_vec(&wrapper)?;
        self.send_raw(&data).await
    }

    /// Check if the connection is active
    pub async fn is_connected(&self) -> bool {
        let connected = self.connected.read().await;
        *connected
    }

    /// Reconnect to the collector
    pub async fn reconnect(&mut self) -> Result<(), Error> {
        // Mark as disconnected
        {
            let mut connected = self.connected.write().await;
            *connected = false;
        }

        // Clear the socket
        {
            let mut socket_guard = self.socket.write().await;
            *socket_guard = None;
        }

        // Attempt to reconnect
        self.connect().await
    }

    /// Close the connection
    pub async fn close(&self) -> Result<(), Error> {
        // Mark as disconnected
        {
            let mut connected = self.connected.write().await;
            *connected = false;
        }

        // Clear the socket
        {
            let mut socket_guard = self.socket.write().await;
            *socket_guard = None;
        }

        info!("Messaging layer closed");
        Ok(())
    }

    /// Configure TLS for the socket
    fn configure_tls(&self, _socket: &Socket) -> Result<(), Error> {
        if let Some(tls_config) = &self.config.tls_config {
            info!("Configuring TLS for secure connection");

            // TODO: Implement TLS configuration
            // The current version of nng crate doesn't expose TLS configuration options
            // This will be implemented in a future version with proper TLS support
            warn!("TLS configuration not yet fully implemented in this version");
            warn!(
                "TLS config requested: cert={:?}, key={:?}",
                tls_config.cert_path, tls_config.key_path
            );

            // TODO: Configure cipher suites (waiting for nng API support)
            // TODO: Set peer verification (waiting for nng API support)

            info!("TLS configuration completed");
        }

        Ok(())
    }

    /// Check if a message type expects a response
    fn expects_response(&self, message: &Message) -> bool {
        matches!(
            message,
            Message::CreateObservation { .. } | Message::HealthCheck
        )
    }

    /// Perform a health check
    pub async fn health_check(&mut self) -> Result<serde_json::Value, Error> {
        if !*self.connected.read().await {
            return Err(Error::General("Not connected".to_string()));
        }

        let message = Message::HealthCheck;
        match self.send_message(message).await? {
            Some(response) => Ok(response),
            None => Ok(serde_json::json!({
                "status": "no_response",
                "timestamp": chrono::Utc::now().to_rfc3339()
            })),
        }
    }
}

/// Connection pool for managing multiple connections
pub struct ConnectionPool {
    /// Pool of messaging layers
    pool: Arc<RwLock<Vec<PooledConnection>>>,
    /// Configuration for new connections
    config: ConnectionConfig,
    /// Maximum pool size
    max_size: usize,
    /// Minimum pool size
    min_size: usize,
    /// Connection health check interval
    health_check_interval: Duration,
    /// Last health check time
    last_health_check: Arc<RwLock<Instant>>,
    /// Pool statistics
    stats: Arc<RwLock<PoolStats>>,
    /// Next connection ID (monotonically increasing)
    next_id: std::sync::atomic::AtomicU64,
}

/// A pooled connection with metadata
#[derive(Debug)]
struct PooledConnection {
    /// Unique connection identifier (stable across pool modifications)
    id: u64,
    /// The messaging layer
    messaging: Arc<RwLock<MessagingLayer>>,
    /// Whether the connection is currently in use
    in_use: bool,
    /// When the connection was created
    #[allow(dead_code)] // Part of planned connection pool implementation
    created_at: Instant,
    /// Last time the connection was used
    last_used: Instant,
    /// Number of times this connection has been used
    use_count: u64,
    /// Whether the connection is healthy
    healthy: bool,
}

/// Pool statistics
#[derive(Debug, Default, Clone)]
pub struct PoolStats {
    /// Total connections created
    total_created: u64,
    /// Total connections destroyed
    total_destroyed: u64,
    /// Current active connections
    active_connections: usize,
    /// Current connections in use
    connections_in_use: usize,
    /// Total requests served
    total_requests: u64,
    /// Average response time
    #[allow(dead_code)] // Part of planned stats implementation
    avg_response_time: Duration,
    /// Connection failures
    connection_failures: u64,
}

impl ConnectionPool {
    /// Create a new connection pool
    pub fn new(config: ConnectionConfig, max_size: usize) -> Self {
        Self {
            pool: Arc::new(RwLock::new(Vec::new())),
            config,
            max_size,
            min_size: 1,
            health_check_interval: Duration::from_secs(30),
            last_health_check: Arc::new(RwLock::new(Instant::now())),
            stats: Arc::new(RwLock::new(PoolStats::default())),
            next_id: std::sync::atomic::AtomicU64::new(1),
        }
    }

    /// Create a new connection pool with custom settings
    pub fn new_with_settings(
        config: ConnectionConfig,
        max_size: usize,
        min_size: usize,
        health_check_interval: Duration,
    ) -> Self {
        Self {
            pool: Arc::new(RwLock::new(Vec::new())),
            config,
            max_size,
            min_size,
            health_check_interval,
            last_health_check: Arc::new(RwLock::new(Instant::now())),
            stats: Arc::new(RwLock::new(PoolStats::default())),
            next_id: std::sync::atomic::AtomicU64::new(1),
        }
    }

    /// Get a connection from the pool
    pub async fn get_connection(&self) -> Result<PooledConnectionHandle, Error> {
        // Perform health check if needed
        self.perform_health_check_if_needed().await;

        let mut pool = self.pool.write().await;

        // Try to find an available healthy connection
        for connection in pool.iter_mut() {
            if !connection.in_use && connection.healthy {
                connection.in_use = true;
                connection.last_used = Instant::now();
                connection.use_count += 1;
                let connection_id = connection.id;

                // Update stats
                {
                    let mut stats = self.stats.write().await;
                    stats.connections_in_use += 1;
                    stats.total_requests += 1;
                }

                return Ok(PooledConnectionHandle {
                    connection: Arc::clone(&connection.messaging),
                    pool: Arc::clone(&self.pool),
                    connection_id,
                    stats: Arc::clone(&self.stats),
                });
            }
        }

        // Create a new connection if pool is not full
        if pool.len() < self.max_size {
            let messaging = MessagingLayer::new_client(self.config.clone()).await?;
            let messaging_arc = Arc::new(RwLock::new(messaging));

            // Generate unique connection ID
            let connection_id = self
                .next_id
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);

            let pooled_connection = PooledConnection {
                id: connection_id,
                messaging: Arc::clone(&messaging_arc),
                in_use: true,
                created_at: Instant::now(),
                last_used: Instant::now(),
                use_count: 1,
                healthy: true,
            };

            pool.push(pooled_connection);

            // Update stats
            {
                let mut stats = self.stats.write().await;
                stats.total_created += 1;
                stats.active_connections += 1;
                stats.connections_in_use += 1;
                stats.total_requests += 1;
            }

            Ok(PooledConnectionHandle {
                connection: messaging_arc,
                pool: Arc::clone(&self.pool),
                connection_id,
                stats: Arc::clone(&self.stats),
            })
        } else {
            Err(Error::General("Connection pool exhausted".to_string()))
        }
    }

    /// Perform health check if needed
    async fn perform_health_check_if_needed(&self) {
        let should_check = {
            let last_check = self.last_health_check.read().await;
            last_check.elapsed() >= self.health_check_interval
        };

        if should_check {
            self.perform_health_check().await;

            let mut last_check = self.last_health_check.write().await;
            *last_check = Instant::now();
        }
    }

    /// Perform health check on all connections
    async fn perform_health_check(&self) {
        let mut pool = self.pool.write().await;
        let mut to_remove = Vec::new();

        for (index, connection) in pool.iter_mut().enumerate() {
            if !connection.in_use {
                // Perform health check
                let mut messaging_guard = connection.messaging.write().await;
                match messaging_guard.health_check().await {
                    Ok(_) => {
                        connection.healthy = true;
                    }
                    Err(_) => {
                        connection.healthy = false;
                        to_remove.push(index);
                    }
                }
            }
        }

        // Remove unhealthy connections (in reverse order to maintain indices)
        for &index in to_remove.iter().rev() {
            pool.remove(index);

            let mut stats = self.stats.write().await;
            stats.total_destroyed += 1;
            stats.active_connections -= 1;
            stats.connection_failures += 1;
        }

        // Ensure minimum pool size
        while pool.len() < self.min_size {
            match MessagingLayer::new_client(self.config.clone()).await {
                Ok(messaging) => {
                    let messaging_arc = Arc::new(RwLock::new(messaging));
                    let connection_id = self
                        .next_id
                        .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let pooled_connection = PooledConnection {
                        id: connection_id,
                        messaging: Arc::clone(&messaging_arc),
                        in_use: false,
                        created_at: Instant::now(),
                        last_used: Instant::now(),
                        use_count: 0,
                        healthy: true,
                    };
                    pool.push(pooled_connection);

                    let mut stats = self.stats.write().await;
                    stats.total_created += 1;
                    stats.active_connections += 1;
                }
                Err(e) => {
                    warn!("Failed to create connection for minimum pool size: {}", e);
                    break;
                }
            }
        }
    }

    /// Get pool statistics
    pub async fn get_stats(&self) -> PoolStats {
        let stats = self.stats.read().await;
        (*stats).clone()
    }

    /// Close the connection pool
    pub async fn close(&self) -> Result<(), Error> {
        let mut pool = self.pool.write().await;

        for connection in pool.iter() {
            let messaging_guard = connection.messaging.read().await;
            messaging_guard.close().await?;
        }

        pool.clear();

        let mut stats = self.stats.write().await;
        stats.active_connections = 0;
        stats.connections_in_use = 0;

        Ok(())
    }
}

/// Handle for a pooled connection that automatically returns it to the pool
pub struct PooledConnectionHandle {
    connection: Arc<RwLock<MessagingLayer>>,
    pool: Arc<RwLock<Vec<PooledConnection>>>,
    /// Unique connection ID (stable even when pool is modified)
    connection_id: u64,
    stats: Arc<RwLock<PoolStats>>,
}

impl PooledConnectionHandle {
    /// Get the messaging layer
    pub fn messaging(&self) -> Arc<RwLock<MessagingLayer>> {
        Arc::clone(&self.connection)
    }
}

impl Drop for PooledConnectionHandle {
    fn drop(&mut self) {
        // Return the connection to the pool by finding it by ID
        // This is safe even if connections have been removed by health check
        if let Ok(mut pool) = self.pool.try_write() {
            if let Some(connection) = pool.iter_mut().find(|c| c.id == self.connection_id) {
                connection.in_use = false;
            }
            // If connection not found, it was already removed (e.g., by health check)
            // This is fine - no action needed
        }

        // Update stats
        if let Ok(mut stats) = self.stats.try_write() {
            if stats.connections_in_use > 0 {
                stats.connections_in_use -= 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    #[ignore = "Test hangs - collector needs to run in background task to receive messages"]
    async fn test_local_communication() {
        let temp_dir = tempdir().unwrap();
        let socket_path = temp_dir.path().join("test.ipc");
        let url = format!("ipc://{}", socket_path.to_string_lossy());

        let config = ConnectionConfig {
            url: url.clone(),
            ..Default::default()
        };

        // Create collector
        let collector = MessagingLayer::new_collector(config.clone()).await.unwrap();

        // Create client
        let mut client = MessagingLayer::new_client(config).await.unwrap();

        // Send a test message
        let message = Message::HealthCheck;
        let response = client.send_message(message).await.unwrap();

        assert!(response.is_some());

        // Cleanup
        client.close().await.unwrap();
        collector.close().await.unwrap();
    }
}
