//! Cloud mode TCP/TLS listener
//!
//! This module provides the TCP/TLS listener for cloud mode, accepting
//! connections from agents and clients, processing messages through the
//! middleware chain, and storing validated data.

use crate::error::Error;
use crate::messaging::Message;
use crate::models::{Observation, Trace, DEFAULT_ADMIN_TENANT_ID};
use crate::modes::cloud_middleware::{
    CloudContext, MessageWrapper, MiddlewareAction, MiddlewareChain,
};
use crate::storage::Database;
use async_nng::AsyncSocket;
use nng::{Protocol, Socket};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, Mutex, Semaphore};
use tracing::{debug, error, info, warn};
use uuid::Uuid;

/// Statistics for the cloud listener
#[derive(Debug, Default)]
pub struct ListenerStats {
    /// Total connections accepted
    pub connections_accepted: AtomicUsize,
    /// Currently active connections
    pub active_connections: AtomicUsize,
    /// Total messages received
    pub messages_received: AtomicUsize,
    /// Messages successfully processed
    pub messages_processed: AtomicUsize,
    /// Messages rejected by middleware
    pub messages_rejected: AtomicUsize,
    /// Processing errors
    pub processing_errors: AtomicUsize,
}

impl ListenerStats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn connection_accepted(&self) {
        self.connections_accepted.fetch_add(1, Ordering::Relaxed);
        self.active_connections.fetch_add(1, Ordering::Relaxed);
    }

    pub fn connection_closed(&self) {
        self.active_connections.fetch_sub(1, Ordering::Relaxed);
    }

    pub fn message_received(&self) {
        self.messages_received.fetch_add(1, Ordering::Relaxed);
    }

    pub fn message_processed(&self) {
        self.messages_processed.fetch_add(1, Ordering::Relaxed);
    }

    pub fn message_rejected(&self) {
        self.messages_rejected.fetch_add(1, Ordering::Relaxed);
    }

    pub fn processing_error(&self) {
        self.processing_errors.fetch_add(1, Ordering::Relaxed);
    }
}

/// Cloud listener configuration
#[derive(Debug, Clone)]
pub struct ListenerConfig {
    /// URL to listen on (tcp://host:port)
    pub listen_url: String,
    /// Maximum concurrent connections
    pub max_connections: usize,
    /// Message receive timeout
    pub recv_timeout: Duration,
    /// Enable authentication (if false, uses default tenant)
    pub auth_enabled: bool,
}

impl Default for ListenerConfig {
    fn default() -> Self {
        Self {
            listen_url: "tcp://0.0.0.0:9001".to_string(),
            max_connections: 10000,
            recv_timeout: Duration::from_secs(30),
            auth_enabled: true,
        }
    }
}

/// Cloud listener for accepting and processing connections
pub struct CloudListener {
    /// Configuration
    config: ListenerConfig,
    /// NNG socket
    socket: Arc<Mutex<AsyncSocket>>,
    /// Middleware chain
    middleware: Option<Arc<MiddlewareChain>>,
    /// Storage backend
    storage: Arc<dyn Database>,
    /// Statistics
    stats: Arc<ListenerStats>,
    /// Connection semaphore for limiting concurrent connections
    connection_limiter: Arc<Semaphore>,
    /// Shutdown receiver
    shutdown_rx: Option<broadcast::Receiver<()>>,
    /// Running flag
    running: Arc<Mutex<bool>>,
}

impl CloudListener {
    /// Create a new cloud listener
    pub async fn new(
        config: ListenerConfig,
        storage: Arc<dyn Database>,
        middleware: Option<MiddlewareChain>,
    ) -> Result<Self, Error> {
        // Create nng socket with Rep0 protocol for request-reply
        let socket = Socket::new(Protocol::Rep0)
            .map_err(|e| Error::General(format!("Failed to create socket: {}", e)))?;

        // Bind to the listen URL
        socket.listen(&config.listen_url).map_err(|e| {
            Error::General(format!("Failed to bind to {}: {}", config.listen_url, e))
        })?;

        // Convert to async socket
        let async_socket: AsyncSocket = socket.try_into().map_err(|e: nng::Error| {
            Error::General(format!("Failed to create async socket: {}", e))
        })?;

        let max_connections = config.max_connections;

        Ok(Self {
            config,
            socket: Arc::new(Mutex::new(async_socket)),
            middleware: middleware.map(Arc::new),
            storage,
            stats: Arc::new(ListenerStats::new()),
            connection_limiter: Arc::new(Semaphore::new(max_connections)),
            shutdown_rx: None,
            running: Arc::new(Mutex::new(false)),
        })
    }

    /// Set shutdown receiver
    pub fn with_shutdown(mut self, shutdown_rx: broadcast::Receiver<()>) -> Self {
        self.shutdown_rx = Some(shutdown_rx);
        self
    }

    /// Get listener statistics
    pub fn stats(&self) -> &Arc<ListenerStats> {
        &self.stats
    }

    /// Start the listener
    pub async fn start(&mut self) -> Result<(), Error> {
        info!("Starting cloud listener on {}", self.config.listen_url);

        *self.running.lock().await = true;

        let socket = Arc::clone(&self.socket);
        let middleware = self.middleware.clone();
        let storage = Arc::clone(&self.storage);
        let stats = Arc::clone(&self.stats);
        let running = Arc::clone(&self.running);
        let auth_enabled = self.config.auth_enabled;
        let connection_limiter = Arc::clone(&self.connection_limiter);
        let mut shutdown_rx = self.shutdown_rx.take();

        // Main accept loop
        loop {
            // Check for shutdown signal
            if let Some(ref mut rx) = shutdown_rx {
                tokio::select! {
                    _ = rx.recv() => {
                        info!("Shutdown signal received, stopping listener");
                        break;
                    }
                    result = Self::receive_message(&socket) => {
                        match result {
                            Ok((bytes, reply_fn)) => {
                                // Acquire connection permit
                                let _permit = connection_limiter.acquire().await
                                    .map_err(|e| Error::General(format!("Semaphore error: {}", e)))?;

                                stats.connection_accepted();

                                // Process message
                                Self::handle_message(
                                    bytes,
                                    reply_fn,
                                    middleware.clone(),
                                    Arc::clone(&storage),
                                    Arc::clone(&stats),
                                    auth_enabled,
                                ).await;
                            }
                            Err(e) => {
                                error!("Error receiving message: {}", e);
                                stats.processing_error();
                            }
                        }
                    }
                }
            } else {
                // No shutdown receiver, just process messages
                match Self::receive_message(&socket).await {
                    Ok((bytes, reply_fn)) => {
                        let _permit = connection_limiter
                            .acquire()
                            .await
                            .map_err(|e| Error::General(format!("Semaphore error: {}", e)))?;

                        stats.connection_accepted();

                        Self::handle_message(
                            bytes,
                            reply_fn,
                            middleware.clone(),
                            Arc::clone(&storage),
                            Arc::clone(&stats),
                            auth_enabled,
                        )
                        .await;
                    }
                    Err(e) => {
                        if !*running.lock().await {
                            break;
                        }
                        error!("Error receiving message: {}", e);
                        stats.processing_error();
                    }
                }
            }
        }

        *self.running.lock().await = false;
        info!("Cloud listener stopped");
        Ok(())
    }

    /// Receive a message from the socket
    async fn receive_message(
        socket: &Arc<Mutex<AsyncSocket>>,
    ) -> Result<(Vec<u8>, Box<dyn FnOnce(Vec<u8>) + Send>), Error> {
        let mut socket_guard = socket.lock().await;

        // Receive message using async socket (None = no timeout)
        let msg = socket_guard
            .receive(None)
            .await
            .map_err(|e| Error::General(format!("Receive error: {}", e)))?;

        let bytes = msg.as_slice().to_vec();

        // Create reply function - we need to clone socket for reply
        // Note: In nng Rep0, we must reply before receiving the next message
        // For now, we'll handle replies inline
        let reply_fn = Box::new(move |_reply_bytes: Vec<u8>| {
            // Reply is handled inline in handle_message
        });

        Ok((bytes, reply_fn))
    }

    /// Handle a received message
    async fn handle_message(
        bytes: Vec<u8>,
        _reply_fn: Box<dyn FnOnce(Vec<u8>) + Send>,
        middleware: Option<Arc<MiddlewareChain>>,
        storage: Arc<dyn Database>,
        stats: Arc<ListenerStats>,
        auth_enabled: bool,
    ) {
        stats.message_received();

        // Parse message
        let message: Message = match serde_json::from_slice(&bytes) {
            Ok(msg) => msg,
            Err(e) => {
                error!("Failed to parse message: {}", e);
                stats.processing_error();
                return;
            }
        };

        // Create context
        let request_id = Uuid::new_v4().to_string();
        let mut ctx = CloudContext::new(request_id.clone());

        // Create message wrapper
        let wrapper = MessageWrapper::with_bytes(message.clone(), bytes);

        // Extract API key from message metadata if present
        if let Some(api_key) = wrapper.extract_api_key() {
            ctx.api_key = Some(api_key);
        }

        // Process through middleware chain if enabled
        let tenant_id = if auth_enabled {
            if let Some(ref mw) = middleware {
                match mw.process(&wrapper, &mut ctx).await {
                    Ok(MiddlewareAction::Continue) => {
                        // Get tenant ID from context
                        match ctx.tenant_id() {
                            Ok(id) => id,
                            Err(e) => {
                                error!("No tenant after middleware: {}", e);
                                stats.message_rejected();
                                return;
                            }
                        }
                    }
                    Ok(MiddlewareAction::Reject(reason)) => {
                        warn!("Request {} rejected: {:?}", request_id, reason);
                        stats.message_rejected();
                        return;
                    }
                    Ok(MiddlewareAction::RateLimit {
                        retry_after,
                        tenant_id,
                    }) => {
                        warn!(
                            "Request {} rate limited for tenant {}, retry after {:?}",
                            request_id, tenant_id, retry_after
                        );
                        stats.message_rejected();
                        return;
                    }
                    Err(e) => {
                        error!("Middleware error: {}", e);
                        stats.processing_error();
                        return;
                    }
                }
            } else {
                // No middleware, use default tenant
                DEFAULT_ADMIN_TENANT_ID
            }
        } else {
            // Auth disabled, use default tenant
            DEFAULT_ADMIN_TENANT_ID
        };

        // Process the message
        if let Err(e) = Self::process_message(message, tenant_id, &storage).await {
            error!("Failed to process message: {}", e);
            stats.processing_error();
            return;
        }

        stats.message_processed();
        debug!("Processed message {} for tenant {}", request_id, tenant_id);
    }

    /// Process a validated message
    async fn process_message(
        message: Message,
        tenant_id: Uuid,
        storage: &Arc<dyn Database>,
    ) -> Result<(), Error> {
        match message {
            Message::CreateTrace {
                id,
                name,
                timestamp,
                environment,
                tags,
                bookmarked,
                public,
                release,
                version,
                input,
                output,
                metadata,
                session_id,
                user_id,
                project_id,
            } => {
                // Parse metadata from JSON to HashMap<String, Option<JsonValue>>
                let parsed_metadata = metadata
                    .and_then(|m| m.as_object().cloned())
                    .map(|o| o.into_iter().map(|(k, v)| (k, Some(v))).collect());

                let trace = Trace {
                    id,
                    tenant_id,
                    name,
                    timestamp: timestamp.and_then(|t| {
                        chrono::DateTime::parse_from_rfc3339(&t)
                            .ok()
                            .map(|dt| dt.with_timezone(&chrono::Utc))
                    }),
                    environment,
                    tags,
                    bookmarked,
                    public,
                    release,
                    version,
                    input,
                    output,
                    metadata: parsed_metadata,
                    session_id,
                    user_id,
                    project_id,
                    ..Default::default()
                };
                storage.store_trace(&trace).await?;
            }
            Message::CreateObservation {
                observation_type,
                id,
                trace_id,
                project_id,
                environment,
                start_time,
                end_time,
                name,
                metadata,
                parent_observation_id,
                level,
                status_message,
                version,
                model,
                internal_model_id,
                model_parameters,
                input,
                output,
                completion_start_time,
                prompt_id,
                prompt_name,
                prompt_version,
                latency,
                time_to_first_token,
                usage_details,
                cost_details,
                provided_cost_details,
                input_cost,
                output_cost,
                total_cost,
                input_usage,
                output_usage,
                total_usage,
                traceparent,
                tracestate,
            } => {
                // Parse start_time, default to now if not provided
                let parsed_start_time = start_time
                    .and_then(|t| chrono::DateTime::parse_from_rfc3339(&t).ok())
                    .map(|dt| dt.with_timezone(&chrono::Utc))
                    .unwrap_or_else(chrono::Utc::now);

                // Parse metadata from JSON to HashMap<String, Option<JsonValue>>
                let parsed_metadata = metadata
                    .and_then(|m| m.as_object().cloned())
                    .map(|o| o.into_iter().map(|(k, v)| (k, Some(v))).collect())
                    .unwrap_or_default();

                // Parse usage_details from JSON to HashMap<String, i64>
                let parsed_usage_details: HashMap<String, i64> = usage_details
                    .and_then(|u| u.as_object().cloned())
                    .map(|o| {
                        o.into_iter()
                            .filter_map(|(k, v)| v.as_i64().map(|n| (k, n)))
                            .collect()
                    })
                    .unwrap_or_default();

                // Parse cost_details from JSON to HashMap<String, f64>
                let parsed_cost_details: HashMap<String, f64> = cost_details
                    .and_then(|c| c.as_object().cloned())
                    .map(|o| {
                        o.into_iter()
                            .filter_map(|(k, v)| v.as_f64().map(|n| (k, n)))
                            .collect()
                    })
                    .unwrap_or_default();

                // Parse provided_cost_details from JSON to HashMap<String, f64>
                let parsed_provided_cost_details: HashMap<String, f64> = provided_cost_details
                    .and_then(|c| c.as_object().cloned())
                    .map(|o| {
                        o.into_iter()
                            .filter_map(|(k, v)| v.as_f64().map(|n| (k, n)))
                            .collect()
                    })
                    .unwrap_or_default();

                let obs = Observation {
                    id,
                    tenant_id,
                    trace_id,
                    observation_type: observation_type
                        .parse()
                        .unwrap_or(crate::models::ObservationType::Span),
                    project_id: project_id.unwrap_or_default(),
                    environment: environment.unwrap_or_default(),
                    start_time: parsed_start_time,
                    end_time: end_time.and_then(|t| {
                        chrono::DateTime::parse_from_rfc3339(&t)
                            .ok()
                            .map(|dt| dt.with_timezone(&chrono::Utc))
                    }),
                    name,
                    metadata: parsed_metadata,
                    parent_observation_id,
                    level: level.and_then(|l| l.parse().ok()).unwrap_or_default(),
                    status_message,
                    version,
                    model,
                    internal_model_id,
                    model_parameters,
                    input,
                    output,
                    completion_start_time: completion_start_time.and_then(|t| {
                        chrono::DateTime::parse_from_rfc3339(&t)
                            .ok()
                            .map(|dt| dt.with_timezone(&chrono::Utc))
                    }),
                    prompt_id,
                    prompt_name,
                    prompt_version: prompt_version.and_then(|v| v.parse().ok()),
                    latency,
                    time_to_first_token,
                    usage_details: parsed_usage_details,
                    cost_details: parsed_cost_details,
                    provided_cost_details: parsed_provided_cost_details,
                    input_cost,
                    output_cost,
                    total_cost,
                    input_usage: input_usage.unwrap_or(0),
                    output_usage: output_usage.unwrap_or(0),
                    total_usage: total_usage.unwrap_or(0),
                    trace_context: {
                        // Parse W3C traceparent header if provided
                        if let Some(ref tp) = traceparent {
                            crate::models::TraceContext::from_traceparent(tp).map(|mut ctx| {
                                ctx.tracestate = tracestate.clone();
                                ctx
                            })
                        } else {
                            None
                        }
                    },
                    ..Default::default()
                };
                storage.store_observation(&obs).await?;
            }
            Message::UpdateTrace {
                id,
                name,
                user_id,
                metadata,
                tags,
                public,
            } => {
                // Fetch existing trace and update
                if let Some(mut trace) = storage.get_trace_by_id(&id).await? {
                    if let Some(n) = name {
                        trace.name = Some(n);
                    }
                    if let Some(u) = user_id {
                        trace.user_id = Some(u);
                    }
                    if let Some(m) = metadata {
                        if let Some(obj) = m.as_object() {
                            trace.metadata = Some(
                                obj.iter()
                                    .map(|(k, v)| (k.clone(), Some(v.clone())))
                                    .collect(),
                            );
                        }
                    }
                    if let Some(t) = tags {
                        trace.tags = Some(t);
                    }
                    if let Some(p) = public {
                        trace.public = Some(p);
                    }
                    storage.store_trace(&trace).await?;
                }
            }
            Message::UpdateObservation {
                id,
                end_time,
                output,
                metadata,
                status_message,
                usage_details,
                cost_details,
                latency,
                time_to_first_token,
            } => {
                // Fetch existing observation and update
                if let Some(mut obs) = storage.get_observation_by_id(&id).await? {
                    if let Some(t) = end_time {
                        obs.end_time = chrono::DateTime::parse_from_rfc3339(&t)
                            .ok()
                            .map(|dt| dt.with_timezone(&chrono::Utc));
                    }
                    if output.is_some() {
                        obs.output = output;
                    }
                    if let Some(m) = metadata {
                        if let Some(obj) = m.as_object() {
                            for (k, v) in obj {
                                obs.metadata.insert(k.clone(), Some(v.clone()));
                            }
                        }
                    }
                    if status_message.is_some() {
                        obs.status_message = status_message;
                    }
                    if let Some(u) = usage_details {
                        if let Some(obj) = u.as_object() {
                            for (k, v) in obj {
                                if let Some(n) = v.as_i64() {
                                    obs.usage_details.insert(k.clone(), n);
                                }
                            }
                        }
                    }
                    if let Some(c) = cost_details {
                        if let Some(obj) = c.as_object() {
                            for (k, v) in obj {
                                if let Some(n) = v.as_f64() {
                                    obs.cost_details.insert(k.clone(), n);
                                }
                            }
                        }
                    }
                    if latency.is_some() {
                        obs.latency = latency;
                    }
                    if time_to_first_token.is_some() {
                        obs.time_to_first_token = time_to_first_token;
                    }
                    storage.store_observation(&obs).await?;
                }
            }
            Message::CreateScore { .. } => {
                // TODO: Implement score handling
                debug!("Score creation not yet implemented");
            }
            Message::Flush => {
                // Flush is handled by storage layer
                debug!("Flush requested");
            }
            Message::HealthCheck => {
                debug!("Health check received");
            }
            _ => {
                debug!("Unhandled message type");
            }
        }

        Ok(())
    }

    /// Stop the listener
    pub async fn stop(&self) -> Result<(), Error> {
        info!("Stopping cloud listener");
        *self.running.lock().await = false;
        Ok(())
    }
}

impl Drop for CloudListener {
    fn drop(&mut self) {
        // Note: The running flag uses tokio::Mutex which can't be locked in Drop
        // The socket will be closed automatically when all Arc references are dropped
        // This is a best-effort cleanup - use stop() for graceful shutdown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_listener_stats() {
        let stats = ListenerStats::new();

        stats.connection_accepted();
        assert_eq!(stats.connections_accepted.load(Ordering::Relaxed), 1);
        assert_eq!(stats.active_connections.load(Ordering::Relaxed), 1);

        stats.message_received();
        stats.message_processed();
        assert_eq!(stats.messages_received.load(Ordering::Relaxed), 1);
        assert_eq!(stats.messages_processed.load(Ordering::Relaxed), 1);

        stats.connection_closed();
        assert_eq!(stats.active_connections.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn test_listener_config_default() {
        let config = ListenerConfig::default();
        assert_eq!(config.listen_url, "tcp://0.0.0.0:9001");
        assert_eq!(config.max_connections, 10000);
        assert!(config.auth_enabled);
    }
}
