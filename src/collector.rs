//! Local collector for LLMTrace

use crate::debug_ui::BroadcastMessage;
use crate::error::Error;
use crate::messaging::Message;
use crate::models::{Observation, Trace, DEFAULT_ADMIN_TENANT_ID};
use crate::plugins::{HookPoint, PluginFileEvent, PluginManager, PluginWatcher};
use crate::queue::Queue;
use crate::storage::Database;
use crate::storage::{ClickHouseDatabase, Db, DuckDBDatabase};
use async_nng::AsyncSocket;
use nng::{Message as NngMessage, Protocol, Socket};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;
use tokio::sync::Mutex;
use tracing::{error, info, warn};

/// Local collector for LLMTrace
pub struct LocalCollector {
    /// Database instance
    pub db: Arc<Db>,
    /// Queue for batching writes
    queue: Arc<Queue>,
    /// Messaging layer (async socket)
    socket: Arc<Mutex<AsyncSocket>>,
    /// Flag to indicate if the collector is running
    running: Arc<Mutex<bool>>,
    /// Task handle for the collector
    task_handle: Option<tokio::task::JoinHandle<()>>,
    /// Plugin manager
    plugin_manager: Arc<PluginManager>,
    /// Broadcast sender for UI updates (optional, for local mode with UI)
    broadcast_tx: Option<broadcast::Sender<BroadcastMessage>>,
}

impl LocalCollector {
    /// Create a new local collector
    pub async fn new(
        database_type: &str,
        storage_path: &str,
        nng_url: &str,
        plugins_dir: Option<&str>,
        broadcast_tx: Option<broadcast::Sender<BroadcastMessage>>,
    ) -> Result<Self, Error> {
        // Create database
        let db = match database_type {
            "duckdb" => Arc::new(Db::DuckDB(DuckDBDatabase::new(storage_path)?)),
            "clickhouse" => Arc::new(Db::ClickHouse(ClickHouseDatabase::new(storage_path)?)),
            _ => {
                return Err(Error::General(format!(
                    "Unsupported database type: {}",
                    database_type
                )))
            }
        };

        // Initialize ClickHouse database if needed
        if database_type == "clickhouse" {
            // We'll initialize the tables later when we start the collector
        }

        // Create queue with batch size of 100 and flush interval of 1 second
        let queue = Arc::new(Queue::new(
            Arc::clone(&db),
            100,                    // batch size
            Duration::from_secs(1), // flush interval
        ));

        // Start the queue processor
        queue.start().await;

        // Create messaging layer using Rep0 for request-reply communication
        let socket = Socket::new(Protocol::Rep0)?;
        socket.listen(nng_url)?;

        // Convert to async socket
        let async_socket: AsyncSocket = socket.try_into().map_err(|e: nng::Error| {
            Error::General(format!("Failed to create async socket: {}", e))
        })?;

        // Create plugin manager and load plugins if directory is provided
        let plugin_manager = Arc::new(PluginManager::new());
        if let Some(dir) = plugins_dir {
            info!("Loading plugins from: {}", dir);
            plugin_manager.load_plugins_from_directory(dir).await?;
            info!("Loaded {} plugins", plugin_manager.plugin_count().await);

            // Start plugin hot reload watcher
            if let Some(ref tx) = broadcast_tx {
                info!("Starting plugin hot reload watcher for: {}", dir);
                Self::start_plugin_watcher(
                    dir.to_string(),
                    Arc::clone(&plugin_manager),
                    tx.clone(),
                );
            }
        }

        Ok(Self {
            db,
            queue,
            socket: Arc::new(Mutex::new(async_socket)),
            running: Arc::new(Mutex::new(false)),
            task_handle: None,
            plugin_manager,
            broadcast_tx,
        })
    }

    /// Start the plugin file watcher for hot reload
    fn start_plugin_watcher(
        plugins_dir: String,
        plugin_manager: Arc<PluginManager>,
        broadcast_tx: broadcast::Sender<BroadcastMessage>,
    ) {
        tokio::spawn(async move {
            // Create the watcher
            let mut watcher = match PluginWatcher::new(&plugins_dir) {
                Ok(w) => w,
                Err(e) => {
                    error!("Failed to create plugin watcher: {}", e);
                    return;
                }
            };

            info!("Plugin file watcher started for: {}", plugins_dir);

            // Watch for file events
            while let Some(event) = watcher.next_event().await {
                match event {
                    PluginFileEvent::Modified(path) => {
                        info!("Plugin file modified: {:?}", path);
                        let path_str = path.to_str().unwrap_or("");

                        match plugin_manager.reload_plugin(path_str).await {
                            Ok(_) => {
                                // Get plugin name from path
                                let plugin_name = path
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("unknown")
                                    .to_string();

                                info!("Successfully reloaded plugin: {}", plugin_name);
                                let _ = broadcast_tx.send(BroadcastMessage::PluginReloaded {
                                    plugin_name,
                                    success: true,
                                    error: None,
                                });
                            }
                            Err(e) => {
                                error!("Failed to reload plugin {:?}: {}", path, e);
                                let plugin_name = path
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("unknown")
                                    .to_string();

                                let _ = broadcast_tx.send(BroadcastMessage::PluginReloaded {
                                    plugin_name,
                                    success: false,
                                    error: Some(e.to_string()),
                                });
                            }
                        }
                    }
                    PluginFileEvent::Created(path) => {
                        info!("New plugin file created: {:?}", path);
                        let path_str = path.to_str().unwrap_or("");

                        match plugin_manager.reload_plugin(path_str).await {
                            Ok(_) => {
                                let plugin_name = path
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("unknown")
                                    .to_string();

                                info!("Successfully loaded new plugin: {}", plugin_name);
                                let _ = broadcast_tx
                                    .send(BroadcastMessage::PluginAdded { plugin_name });
                            }
                            Err(e) => {
                                error!("Failed to load new plugin {:?}: {}", path, e);
                            }
                        }
                    }
                    PluginFileEvent::Deleted(path) => {
                        info!("Plugin file deleted: {:?}", path);
                        let path_str = path.to_str().unwrap_or("");

                        match plugin_manager.remove_plugin(path_str).await {
                            Ok(_) => {
                                let plugin_name = path
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("unknown")
                                    .to_string();

                                info!("Successfully removed plugin: {}", plugin_name);
                                let _ = broadcast_tx
                                    .send(BroadcastMessage::PluginRemoved { plugin_name });
                            }
                            Err(e) => {
                                error!("Failed to remove plugin {:?}: {}", path, e);
                            }
                        }
                    }
                }
            }
        });
    }

    /// Start the collector
    pub fn start(&mut self) -> Result<(), Error> {
        // Set running flag
        {
            let mut running = self
                .running
                .try_lock()
                .map_err(|_| Error::General("Failed to lock running flag".to_string()))?;
            *running = true;
        }

        // Clone references for the async task
        let queue = Arc::clone(&self.queue);
        let db = Arc::clone(&self.db);
        let socket = Arc::clone(&self.socket);
        let running = Arc::clone(&self.running);
        let plugin_manager = Arc::clone(&self.plugin_manager);
        let broadcast_tx = self.broadcast_tx.clone();

        // Start the collector task with async socket operations
        let handle = tokio::spawn(async move {
            info!("Collector message loop starting...");

            // Loop while the collector is running
            while *running.lock().await {
                // Receive message using async socket (no blocking!)
                let msg_result = {
                    let mut socket_guard = socket.lock().await;
                    socket_guard.receive(None).await // None = no timeout
                };

                match msg_result {
                    Ok(msg) => {
                        // Convert nng Message to bytes
                        let data = msg.as_slice();

                        // Deserialize the message wrapper
                        let wrapper_result: Result<crate::messaging::MessageWrapper, _> =
                            serde_json::from_slice(data);

                        let (request_id, response_value) = match wrapper_result {
                            Ok(wrapper) => {
                                let request_id = wrapper.request_id.clone();
                                let response = Self::process_message(
                                    &queue,
                                    &db,
                                    &plugin_manager,
                                    &broadcast_tx,
                                    &wrapper.message,
                                )
                                .await
                                .unwrap_or_else(|e| {
                                    error!("Error processing message: {}", e);
                                    None
                                });
                                (request_id, response.unwrap_or(serde_json::json!(null)))
                            }
                            Err(e) => {
                                error!("Error deserializing message wrapper: {}", e);
                                ("unknown".to_string(), serde_json::json!(null))
                            }
                        };

                        // Create response wrapper
                        let response_wrapper = crate::messaging::ResponseWrapper {
                            request_id,
                            response: response_value,
                            timestamp: chrono::Utc::now().to_rfc3339(),
                        };

                        // Serialize response
                        let response_bytes = serde_json::to_vec(&response_wrapper)
                            .unwrap_or_else(|_| b"null".to_vec());

                        // Send response using async socket (no blocking!)
                        let mut socket_guard = socket.lock().await;
                        let response_msg = NngMessage::from(response_bytes.as_slice());
                        if let Err((_, e)) = socket_guard.send(response_msg, None).await {
                            error!("Failed to send response: {}", e);
                        }
                    }
                    Err(e) => {
                        error!("Error receiving message: {:?}", e);
                        // Small delay to avoid tight loop on persistent errors
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                }
            }

            info!("Collector message loop stopped");
        });

        self.task_handle = Some(handle);
        Ok(())
    }

    /// Stop the collector
    pub async fn stop(&mut self) -> Result<(), Error> {
        // Set running flag to false
        {
            let mut running = self.running.lock().await;
            *running = false;
        }

        // Wait for the task to finish if it exists
        if let Some(handle) = self.task_handle.take() {
            // Give the task a moment to stop gracefully
            tokio::time::sleep(Duration::from_millis(100)).await;

            // If the task is still running, abort it
            if !handle.is_finished() {
                handle.abort();
            }
        }

        // Close the queue
        self.queue.close().await?;

        // Close the database
        self.db.close().await?;

        Ok(())
    }

    /// Process a message and add it to the queue
    async fn process_message(
        queue: &Arc<Queue>,
        db: &Arc<Db>,
        plugin_manager: &Arc<PluginManager>,
        broadcast_tx: &Option<broadcast::Sender<BroadcastMessage>>,
        message: &Message,
    ) -> Result<Option<serde_json::Value>, Error> {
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
                // Create trace from message
                let mut trace = Trace {
                    id: id.clone(),
                    tenant_id: DEFAULT_ADMIN_TENANT_ID,
                    name: name.clone(),
                    timestamp: timestamp
                        .as_ref()
                        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                        .map(|dt| dt.with_timezone(&chrono::Utc)),
                    environment: environment.clone(),
                    tags: tags.clone(),
                    bookmarked: *bookmarked,
                    public: *public,
                    release: release.clone(),
                    version: version.clone(),
                    input: input.clone(),
                    output: output.clone(),
                    metadata: metadata.clone().and_then(|m| {
                        m.as_object().map(|obj| {
                            obj.iter()
                                .map(|(k, v)| (k.clone(), Some(v.clone())))
                                .collect()
                        })
                    }),
                    created_at: Some(chrono::Utc::now()),
                    updated_at: Some(chrono::Utc::now()),
                    session_id: session_id.clone(),
                    user_id: user_id.clone(),
                    project_id: project_id.clone(),
                    deleted_at: None,
                    deleted_by: None,
                    deletion_reason: None,
                };

                // Execute plugin hook: BeforeTraceCreate
                if let Err(e) = plugin_manager
                    .execute_trace_hook(HookPoint::BeforeTraceCreate, &mut trace)
                    .await
                {
                    warn!("Plugin hook BeforeTraceCreate failed: {}", e);
                }

                // Execute plugin hook: BeforeTraceStore
                if let Err(e) = plugin_manager
                    .execute_trace_hook(HookPoint::BeforeTraceStore, &mut trace)
                    .await
                {
                    warn!("Plugin hook BeforeTraceStore failed: {}", e);
                }

                // Capture trace_id before moving
                let trace_id = trace.id.clone();

                // Add the trace to the queue
                queue.add_trace(trace).await?;

                // Broadcast trace creation event if broadcast channel is available
                if let Some(tx) = broadcast_tx {
                    let _ = tx.send(BroadcastMessage::TraceCreated { trace_id });
                }

                Ok(None)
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
                // Create observation from message
                let mut observation = Observation {
                    id: id.clone(),
                    tenant_id: DEFAULT_ADMIN_TENANT_ID,
                    trace_id: trace_id.clone(),
                    project_id: project_id.clone().unwrap_or_default(),
                    environment: environment.clone().unwrap_or_default(),
                    observation_type: crate::models::ObservationType::from_str(observation_type)
                        .unwrap_or(crate::models::ObservationType::Span),
                    start_time: start_time
                        .as_ref()
                        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                        .map(|dt| dt.with_timezone(&chrono::Utc))
                        .unwrap_or_else(chrono::Utc::now),
                    end_time: end_time
                        .as_ref()
                        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                        .map(|dt| dt.with_timezone(&chrono::Utc)),
                    name: name.clone(),
                    metadata: metadata
                        .clone()
                        .and_then(|m| {
                            m.as_object().map(|obj| {
                                obj.iter()
                                    .map(|(k, v)| (k.clone(), Some(v.clone())))
                                    .collect()
                            })
                        })
                        .unwrap_or_default(),
                    parent_observation_id: parent_observation_id.clone(),
                    replay_source_id: None,
                    level: level
                        .as_ref()
                        .and_then(|l| crate::models::ObservationLevel::parse(l))
                        .unwrap_or(crate::models::ObservationLevel::Default),
                    status_message: status_message.clone(),
                    version: version.clone(),
                    created_at: chrono::Utc::now(),
                    updated_at: chrono::Utc::now(),
                    model: model.clone(),
                    internal_model_id: internal_model_id.clone(),
                    model_parameters: model_parameters.clone(),
                    input: input.clone(),
                    output: output.clone(),
                    completion_start_time: completion_start_time
                        .as_ref()
                        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                        .map(|dt| dt.with_timezone(&chrono::Utc)),
                    prompt_id: prompt_id.clone(),
                    prompt_name: prompt_name.clone(),
                    prompt_version: prompt_version.as_ref().and_then(|v| v.parse::<i32>().ok()),
                    latency: *latency,
                    time_to_first_token: *time_to_first_token,
                    usage_details: usage_details
                        .clone()
                        .and_then(|v| {
                            v.as_object().map(|obj| {
                                obj.iter()
                                    .filter_map(|(k, v)| v.as_i64().map(|i| (k.clone(), i)))
                                    .collect()
                            })
                        })
                        .unwrap_or_default(),
                    cost_details: cost_details
                        .clone()
                        .and_then(|v| {
                            v.as_object().map(|obj| {
                                obj.iter()
                                    .filter_map(|(k, v)| v.as_f64().map(|f| (k.clone(), f)))
                                    .collect()
                            })
                        })
                        .unwrap_or_default(),
                    provided_cost_details: provided_cost_details
                        .clone()
                        .and_then(|v| {
                            v.as_object().map(|obj| {
                                obj.iter()
                                    .filter_map(|(k, v)| v.as_f64().map(|f| (k.clone(), f)))
                                    .collect()
                            })
                        })
                        .unwrap_or_default(),
                    input_cost: *input_cost,
                    output_cost: *output_cost,
                    total_cost: *total_cost,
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
                    deleted_at: None,
                    deleted_by: None,
                    deletion_reason: None,
                };

                // If the observation doesn't have a trace_id, create a trace for it
                if observation.trace_id.is_none() {
                    use std::collections::HashMap;
                    use uuid::Uuid;

                    // Create a new trace
                    let trace_id = Uuid::new_v4().to_string();

                    let trace = Trace {
                        id: trace_id.clone(),
                        tenant_id: DEFAULT_ADMIN_TENANT_ID,
                        name: observation.name.clone(),
                        timestamp: Some(chrono::Utc::now()),
                        environment: Some(observation.environment.clone()),
                        tags: Some(vec![]),
                        bookmarked: Some(false),
                        public: Some(false),
                        release: None,
                        version: None,
                        input: observation.input.clone(),
                        output: None,
                        metadata: Some(HashMap::new()),
                        created_at: Some(chrono::Utc::now()),
                        updated_at: Some(chrono::Utc::now()),
                        session_id: None,
                        user_id: None,
                        project_id: Some(observation.project_id.clone()),
                        deleted_at: None,
                        deleted_by: None,
                        deletion_reason: None,
                    };

                    // Add the trace to the queue
                    queue.add_trace(trace).await?;

                    // Set the trace_id for the observation
                    observation.trace_id = Some(trace_id);
                }

                // Execute plugin hook: BeforeObservationCreate
                if let Err(e) = plugin_manager
                    .execute_observation_hook(HookPoint::BeforeObservationCreate, &mut observation)
                    .await
                {
                    warn!("Plugin hook BeforeObservationCreate failed: {}", e);
                }

                // Execute plugin hook: BeforeObservationStore
                if let Err(e) = plugin_manager
                    .execute_observation_hook(HookPoint::BeforeObservationStore, &mut observation)
                    .await
                {
                    warn!("Plugin hook BeforeObservationStore failed: {}", e);
                }

                // Capture observation_id before cloning
                let observation_id = observation.id.clone();

                // Add the observation to the queue
                queue.add_observation(observation.clone()).await?;

                // Broadcast observation creation event if broadcast channel is available
                if let Some(tx) = broadcast_tx {
                    let _ = tx.send(BroadcastMessage::ObservationCreated { observation_id });
                }

                // Return the observation as response
                Ok(Some(serde_json::to_value(&observation)?))
            }
            Message::UpdateTrace {
                id,
                name,
                user_id,
                metadata,
                tags,
                public,
            } => {
                // Update trace in database
                info!("Updating trace: {}", id);
                db.update_trace(
                    id,
                    name.clone(),
                    user_id.clone(),
                    metadata.clone(),
                    tags.clone(),
                    *public,
                )
                .await?;
                Ok(None)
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
                // Parse end_time if provided
                let parsed_end_time = end_time
                    .as_ref()
                    .and_then(|t| t.parse::<chrono::DateTime<chrono::Utc>>().ok());

                // Update observation in database
                info!("Updating observation: {}", id);
                db.update_observation(
                    id,
                    parsed_end_time,
                    output.clone(),
                    metadata.clone(),
                    status_message.clone(),
                    usage_details.clone(),
                    cost_details.clone(),
                    *latency,
                    *time_to_first_token,
                )
                .await?;

                // Broadcast observation update event if broadcast channel is available
                if let Some(tx) = broadcast_tx {
                    let _ = tx.send(BroadcastMessage::ObservationUpdated {
                        observation_id: id.clone(),
                    });
                }

                Ok(None)
            }
            Message::CreateScore {
                id,
                trace_id,
                observation_id,
                name,
                value,
                comment,
                timestamp,
            } => {
                // Create a score object and store it
                use crate::models::{Score, ScoreDataType, ScoreSource};
                use std::collections::HashMap;

                let score = Score {
                    id: id.clone(),
                    tenant_id: DEFAULT_ADMIN_TENANT_ID,
                    timestamp: timestamp
                        .as_ref()
                        .and_then(|t| t.parse().ok())
                        .unwrap_or_else(chrono::Utc::now),
                    project_id: "default".to_string(), // TODO: get from context
                    environment: "production".to_string(), // TODO: get from context
                    name: name.clone(),
                    value: Some(*value),
                    source: ScoreSource::Api,
                    author_user_id: None,
                    comment: comment.clone(),
                    trace_id: trace_id.clone(),
                    session_id: None,
                    dataset_run_id: None,
                    metadata: HashMap::new(),
                    observation_id: observation_id.clone(),
                    config_id: None,
                    string_value: None,
                    queue_id: None,
                    created_at: chrono::Utc::now(),
                    updated_at: chrono::Utc::now(),
                    data_type: ScoreDataType::Numeric,
                    deleted_at: None,
                    deleted_by: None,
                    deletion_reason: None,
                };

                info!("Creating score: {} ({})", score.id, score.name);
                db.store_score(&score).await?;
                Ok(None)
            }
            Message::Flush => {
                queue.flush().await?;
                Ok(None)
            }
            Message::HealthCheck => Ok(Some(serde_json::json!({
                "status": "healthy",
                "timestamp": chrono::Utc::now().to_rfc3339()
            }))),
            Message::ProcessMedia {
                id,
                media_data: _,
                media_type,
                options: _,
            } => {
                info!(
                    "Processing observability content: {} (type: {})",
                    id, media_type
                );

                // TODO: Implement media processing
                // For now, just acknowledge receipt
                warn!("Media processing not yet implemented for {}", id);
                Ok(Some(serde_json::json!({
                    "status": "acknowledged",
                    "message": "Media processing not yet implemented"
                })))
            }
            Message::Shutdown => {
                warn!("Shutdown message received");
                Ok(None)
            }
            Message::Response { .. } => {
                // Responses shouldn't be processed by the collector
                Err(Error::General("Unexpected response message".to_string()))
            }
        }
    }
}

impl Drop for LocalCollector {
    fn drop(&mut self) {
        // Abort any running tasks synchronously
        // Note: This doesn't wait for cleanup - use stop() for graceful shutdown
        if let Some(handle) = self.task_handle.take() {
            if !handle.is_finished() {
                handle.abort();
                warn!("LocalCollector dropped without calling stop() - task aborted");
            }
        }
    }
}
