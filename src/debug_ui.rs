//! Debug UI for LLMTrace development mode

use crate::debug_controller::{DebugCommand, DebugController};
use crate::error::Error;
use crate::storage::{Database, Db};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    http::StatusCode,
    response::{
        sse::{Event, KeepAlive, Sse},
        Html, IntoResponse, Json, Response,
    },
    routing::{get, get_service, post},
    Router,
};
use futures::stream::Stream;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::broadcast;
use tower_http::services::ServeDir;
use tracing::{error, info, warn};

/// Broadcast channel message for real-time updates
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BroadcastMessage {
    TraceCreated {
        trace_id: String,
    },
    TraceUpdated {
        trace_id: String,
    },
    ObservationCreated {
        observation_id: String,
    },
    ObservationUpdated {
        observation_id: String,
    },
    ScoreCreated {
        score_id: String,
    },
    PluginReloaded {
        plugin_name: String,
        success: bool,
        error: Option<String>,
    },
    PluginAdded {
        plugin_name: String,
    },
    PluginRemoved {
        plugin_name: String,
    },
}

/// Shared application state
#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub tx: broadcast::Sender<BroadcastMessage>,
    pub debug_controller: Arc<DebugController>,
}

/// Debug UI for LLMTrace
pub struct DebugUI {
    /// Axum router
    router: Router,
    /// Port to listen on
    port: u16,
    /// Broadcast sender for real-time updates
    tx: broadcast::Sender<BroadcastMessage>,
}

impl DebugUI {
    /// Create a new debug UI
    pub async fn new(port: u16, db: Arc<Db>) -> Result<Self, Error> {
        // Create broadcast channel for real-time updates (capacity of 1000 messages)
        let (tx, _rx) = broadcast::channel(1000);

        // Create debug controller
        let debug_controller = Arc::new(DebugController::new());

        let state = AppState {
            db: db.clone(),
            tx: tx.clone(),
            debug_controller,
        };

        // Determine the correct assets path based on working directory
        let assets_path = if std::path::Path::new("ui/debugger/dist/assets").exists() {
            "ui/debugger/dist/assets" // Running from project root
        } else if std::path::Path::new("dist/assets").exists() {
            "dist/assets" // Running from ui/debugger
        } else {
            "ui/debugger/dist/assets" // Fallback to default
        };

        // Build the router
        let router = Router::new()
            // WebSocket endpoint for real-time updates
            .route("/ws", get(websocket_handler))
            // Debug control WebSocket endpoint
            .route("/api/debug/control", get(debug_control_handler))
            // SSE endpoint for live tail
            .route("/api/traces/stream", get(sse_handler))
            // API endpoints
            .route("/api/traces", get(get_traces))
            .route("/api/traces/:id", get(get_trace_by_id))
            .route(
                "/api/traces/:id/observations",
                get(get_observations_by_trace_id),
            )
            // Replay endpoints
            .route(
                "/api/observations/:id/replay-config",
                get(get_replay_config),
            )
            .route("/api/observations/compare", get(compare_observations))
            // Search endpoints
            .route("/api/traces/search", get(search_traces))
            .route("/api/observations/search", get(search_observations))
            // Comparison endpoints
            .route("/api/traces/compare", get(compare_traces))
            // Timeline histogram endpoint
            .route("/api/traces/histogram", get(get_traces_histogram))
            // SQL Query endpoints
            .route("/api/schema", get(get_schema))
            .route("/api/query", post(execute_query))
            // Health check endpoint
            .route("/api/health", get(health_check))
            // Serve static files from ui/debugger/dist
            .nest_service(
                "/assets",
                get_service(ServeDir::new(assets_path)).handle_error(|_| async {
                    (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error")
                }),
            )
            // Serve index.html for root and any unmatched routes (SPA routing)
            .route("/", get(serve_index))
            .fallback(serve_index)
            // Add shared state
            .with_state(state);

        Ok(Self { router, port, tx })
    }

    /// Start the debug UI server
    pub async fn start(self) -> Result<(), Error> {
        let addr = format!("127.0.0.1:{}", self.port);
        info!("Debug UI server running on http://{}", addr);
        info!("WebSocket endpoint available at ws://{}/ws", addr);
        info!(
            "SSE live tail endpoint available at http://{}/api/traces/stream",
            addr
        );

        let listener = tokio::net::TcpListener::bind(&addr).await?;
        axum::serve(listener, self.router)
            .await
            .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?;

        Ok(())
    }

    /// Get the broadcast sender for notifying about updates
    pub fn get_broadcast_sender(&self) -> broadcast::Sender<BroadcastMessage> {
        self.tx.clone()
    }
}

/// Serve the index.html file
async fn serve_index() -> Response {
    // Try multiple paths to find index.html (supports running from different working directories)
    let paths = vec![
        "ui/debugger/dist/index.html", // When running from project root
        "dist/index.html",             // When running from ui/debugger
        "../dist/index.html",          // Alternative
    ];

    for path in paths {
        if let Ok(content) = std::fs::read_to_string(path) {
            return Html(content).into_response();
        }
    }

    error!("Failed to read index.html from any expected location");
    (
        StatusCode::NOT_FOUND,
        "UI not found. Run 'npm run build' in ui/debugger/",
    )
        .into_response()
}

/// Handle WebSocket connections
async fn websocket_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.on_upgrade(|socket| handle_websocket(socket, state))
}

/// Handle a WebSocket connection
async fn handle_websocket(mut socket: WebSocket, state: AppState) {
    // Subscribe to broadcast channel
    let mut rx = state.tx.subscribe();

    info!("WebSocket client connected");

    // Send initial connection acknowledgment
    if socket
        .send(Message::Text(
            serde_json::to_string(&serde_json::json!({
                "type": "connected",
                "message": "Connected to LLMTrace live updates"
            }))
            .unwrap(),
        ))
        .await
        .is_err()
    {
        warn!("Failed to send connection acknowledgment");
        return;
    }

    // Handle messages from the client and broadcast updates
    loop {
        tokio::select! {
            // Receive broadcast messages and send to client
            msg = rx.recv() => {
                match msg {
                    Ok(broadcast_msg) => {
                        let json = match serde_json::to_string(&broadcast_msg) {
                            Ok(j) => j,
                            Err(e) => {
                                error!("Failed to serialize broadcast message: {}", e);
                                continue;
                            }
                        };

                        if socket.send(Message::Text(json)).await.is_err() {
                            info!("WebSocket client disconnected");
                            break;
                        }
                    }
                    Err(e) => {
                        warn!("Broadcast channel error: {}", e);
                        break;
                    }
                }
            }
            // Handle incoming messages from client
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Close(_))) => {
                        info!("WebSocket client closed connection");
                        break;
                    }
                    Some(Ok(Message::Ping(_))) => {
                        // Axum handles pong automatically
                    }
                    Some(Ok(_)) => {
                        // Ignore other message types for now
                    }
                    Some(Err(e)) => {
                        warn!("WebSocket error: {}", e);
                        break;
                    }
                    None => break,
                }
            }
        }
    }

    info!("WebSocket connection closed");
}

/// Handle debug control WebSocket connections
async fn debug_control_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.on_upgrade(|socket| handle_debug_control(socket, state))
}

/// Handle a debug control WebSocket connection
async fn handle_debug_control(socket: WebSocket, state: AppState) {
    use futures::sink::SinkExt;
    use futures::stream::StreamExt;

    let (mut sender, mut receiver) = socket.split();
    let debug_controller = state.debug_controller.clone();

    // Subscribe to debug events
    let mut event_rx = debug_controller.subscribe_events();

    info!("Debug control client connected");

    // Send initial connection acknowledgment
    let ack = serde_json::to_string(&serde_json::json!({
        "type": "connected",
        "message": "Connected to LLMTrace debug control"
    }))
    .unwrap();

    if sender.send(Message::Text(ack)).await.is_err() {
        warn!("Failed to send debug control acknowledgment");
        return;
    }

    // Task to send events to client
    let send_task = tokio::spawn(async move {
        while let Ok(event) = event_rx.recv().await {
            let json = match serde_json::to_string(&event) {
                Ok(j) => j,
                Err(e) => {
                    error!("Failed to serialize debug event: {}", e);
                    continue;
                }
            };

            if sender.send(Message::Text(json)).await.is_err() {
                info!("Debug control client disconnected (send)");
                break;
            }
        }
    });

    // Task to receive commands from client
    let recv_task = tokio::spawn(async move {
        while let Some(msg) = receiver.next().await {
            match msg {
                Ok(Message::Text(text)) => match serde_json::from_str::<DebugCommand>(&text) {
                    Ok(cmd) => {
                        if let Err(e) = debug_controller.handle_command(cmd).await {
                            error!("Failed to handle debug command: {}", e);
                        }
                    }
                    Err(e) => {
                        error!("Failed to parse debug command: {}", e);
                    }
                },
                Ok(Message::Close(_)) => {
                    info!("Debug control client closed connection");
                    break;
                }
                Ok(_) => {
                    // Ignore other message types
                }
                Err(e) => {
                    warn!("Debug control WebSocket error: {}", e);
                    break;
                }
            }
        }
    });

    // Wait for either task to complete
    tokio::select! {
        _ = send_task => {},
        _ = recv_task => {},
    }

    info!("Debug control connection closed");
}

/// GET /api/traces - List all traces
async fn get_traces(State(state): State<AppState>) -> Response {
    match state.db.get_traces().await {
        Ok(traces) => Json(traces).into_response(),
        Err(e) => {
            error!("Failed to get traces: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, "Failed to get traces").into_response()
        }
    }
}

/// GET /api/traces/:id - Get a specific trace by ID
async fn get_trace_by_id(Path(id): Path<String>, State(state): State<AppState>) -> Response {
    match state.db.get_trace_by_id(&id).await {
        Ok(Some(trace)) => Json(trace).into_response(),
        Ok(None) => (StatusCode::NOT_FOUND, "Trace not found").into_response(),
        Err(e) => {
            error!("Failed to get trace {}: {}", id, e);
            (StatusCode::INTERNAL_SERVER_ERROR, "Failed to get trace").into_response()
        }
    }
}

/// GET /api/traces/:id/observations - Get all observations for a trace
async fn get_observations_by_trace_id(
    Path(id): Path<String>,
    State(state): State<AppState>,
) -> Response {
    match state.db.get_observations_by_trace_id(&id).await {
        Ok(observations) => Json(observations).into_response(),
        Err(e) => {
            error!("Failed to get observations for trace {}: {}", id, e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to get observations",
            )
                .into_response()
        }
    }
}

/// Query parameters for SSE stream filtering
#[derive(Debug, Deserialize)]
struct StreamQuery {
    /// Filter by minimum cost (USD)
    #[serde(rename = "min_cost")]
    min_cost: Option<f64>,
    /// Filter by minimum latency (ms)
    #[serde(rename = "min_latency")]
    min_latency: Option<f64>,
    /// Filter only errors
    #[serde(rename = "errors_only")]
    errors_only: Option<bool>,
    /// Follow specific trace ID
    #[serde(rename = "trace_id")]
    trace_id: Option<String>,
}

/// SSE handler for live tail streaming
async fn sse_handler(
    Query(query): Query<StreamQuery>,
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, std::convert::Infallible>>> {
    let mut rx = state.tx.subscribe();
    let db = state.db.clone();

    let stream = async_stream::stream! {
        info!("SSE client connected for live tail");

        loop {
            match rx.recv().await {
                Ok(msg) => {
                    // Fetch full trace/observation data based on the broadcast message
                    let event_data = match &msg {
                        BroadcastMessage::TraceCreated { trace_id } | BroadcastMessage::TraceUpdated { trace_id } => {
                            // Apply trace_id filter if specified
                            if let Some(ref filter_trace_id) = query.trace_id {
                                if filter_trace_id != trace_id {
                                    continue;
                                }
                            }

                            match db.get_trace_by_id(trace_id).await {
                                Ok(Some(trace)) => {
                                    serde_json::to_string(&serde_json::json!({
                                        "type": "trace",
                                        "event": if matches!(msg, BroadcastMessage::TraceCreated { .. }) { "created" } else { "updated" },
                                        "data": trace
                                    })).ok()
                                }
                                _ => None,
                            }
                        }
                        BroadcastMessage::ObservationCreated { observation_id } | BroadcastMessage::ObservationUpdated { observation_id } => {
                            match db.get_observation_by_id(observation_id).await {
                                Ok(Some(observation)) => {
                                    // Apply trace_id filter if specified
                                    if let Some(ref filter_trace_id) = query.trace_id {
                                        if observation.trace_id.as_ref() != Some(filter_trace_id) {
                                            continue;
                                        }
                                    }

                                    // Apply cost filter
                                    if let Some(min_cost) = query.min_cost {
                                        if let Some(cost_val) = observation.metadata.get("cost.total_usd") {
                                            if let Some(cost_json) = cost_val.as_ref() {
                                                if let Some(cost) = cost_json.as_f64() {
                                                    if cost < min_cost {
                                                        continue;
                                                    }
                                                }
                                            }
                                        } else {
                                            continue;
                                        }
                                    }

                                    // Apply latency filter
                                    if let Some(min_latency) = query.min_latency {
                                        if let Some(latency_val) = observation.metadata.get("latency.ms") {
                                            if let Some(latency_json) = latency_val.as_ref() {
                                                if let Some(latency) = latency_json.as_f64() {
                                                    if latency < min_latency {
                                                        continue;
                                                    }
                                                }
                                            }
                                        } else {
                                            continue;
                                        }
                                    }

                                    // Apply errors_only filter
                                    if let Some(true) = query.errors_only {
                                        if let Some(error_val) = observation.metadata.get("error.detected") {
                                            if let Some(error_json) = error_val.as_ref() {
                                                if let Some(error_bool) = error_json.as_bool() {
                                                    if !error_bool {
                                                        continue;
                                                    }
                                                } else if let Some(error_str) = error_json.as_str() {
                                                    if error_str != "true" {
                                                        continue;
                                                    }
                                                }
                                            }
                                        } else {
                                            continue;
                                        }
                                    }

                                    serde_json::to_string(&serde_json::json!({
                                        "type": "observation",
                                        "event": if matches!(msg, BroadcastMessage::ObservationCreated { .. }) { "created" } else { "updated" },
                                        "data": observation
                                    })).ok()
                                }
                                _ => None,
                            }
                        }
                        BroadcastMessage::ScoreCreated { .. } => {
                            // Skip scores for now in live tail
                            None
                        }
                        BroadcastMessage::PluginReloaded { plugin_name, success, error } => {
                            // Send plugin reload notification
                            serde_json::to_string(&serde_json::json!({
                                "type": "plugin_reload",
                                "plugin_name": plugin_name,
                                "success": success,
                                "error": error
                            })).ok()
                        }
                        BroadcastMessage::PluginAdded { plugin_name } => {
                            // Send plugin added notification
                            serde_json::to_string(&serde_json::json!({
                                "type": "plugin_added",
                                "plugin_name": plugin_name
                            })).ok()
                        }
                        BroadcastMessage::PluginRemoved { plugin_name } => {
                            // Send plugin removed notification
                            serde_json::to_string(&serde_json::json!({
                                "type": "plugin_removed",
                                "plugin_name": plugin_name
                            })).ok()
                        }
                    };

                    if let Some(data) = event_data {
                        yield Ok(Event::default().data(data));
                    }
                }
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    warn!("SSE client lagged, skipped {} messages", skipped);
                    let lag_msg = serde_json::json!({
                        "type": "lag_warning",
                        "skipped": skipped
                    });
                    if let Ok(data) = serde_json::to_string(&lag_msg) {
                        yield Ok(Event::default().event("lag").data(data));
                    }
                }
                Err(_) => {
                    info!("SSE stream ended");
                    break;
                }
            }
        }
    };

    Sse::new(stream).keep_alive(KeepAlive::default())
}

/// Response structure for replay configuration
#[derive(Debug, Serialize)]
struct ReplayConfig {
    /// Original observation ID
    observation_id: String,
    /// Input to replay
    input: Option<serde_json::Value>,
    /// Model used
    model: Option<String>,
    /// Model parameters
    model_parameters: Option<serde_json::Value>,
    /// Original prompt details
    prompt_id: Option<String>,
    prompt_name: Option<String>,
    prompt_version: Option<i32>,
    /// Additional context
    name: Option<String>,
    observation_type: String,
}

/// GET /api/observations/:id/replay-config - Get replay configuration for an observation
async fn get_replay_config(Path(id): Path<String>, State(state): State<AppState>) -> Response {
    match state.db.get_observation_by_id(&id).await {
        Ok(Some(observation)) => {
            let config = ReplayConfig {
                observation_id: observation.id.clone(),
                input: observation.input.clone(),
                model: observation.model.clone(),
                model_parameters: observation.model_parameters.clone(),
                prompt_id: observation.prompt_id.clone(),
                prompt_name: observation.prompt_name.clone(),
                prompt_version: observation.prompt_version,
                name: observation.name.clone(),
                observation_type: observation.observation_type.to_string(),
            };
            Json(config).into_response()
        }
        Ok(None) => (StatusCode::NOT_FOUND, "Observation not found").into_response(),
        Err(e) => {
            error!("Failed to get observation {}: {}", id, e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to get observation",
            )
                .into_response()
        }
    }
}

/// Query parameters for observation comparison
#[derive(Debug, Deserialize)]
struct CompareQuery {
    /// Comma-separated list of observation IDs to compare
    ids: String,
}

/// Response structure for observation comparison
#[derive(Debug, Serialize)]
struct ObservationComparison {
    /// The observations being compared
    observations: Vec<crate::models::Observation>,
    /// Comparison metrics
    metrics: ComparisonMetrics,
}

/// Comparison metrics between observations
#[derive(Debug, Serialize)]
struct ComparisonMetrics {
    /// Cost comparison (if available)
    cost: Option<CostComparison>,
    /// Latency comparison (if available)
    latency: Option<LatencyComparison>,
    /// Token usage comparison (if available)
    tokens: Option<TokenComparison>,
}

#[derive(Debug, Serialize)]
struct CostComparison {
    values: Vec<Option<f64>>,
    min: Option<f64>,
    max: Option<f64>,
    avg: Option<f64>,
}

#[derive(Debug, Serialize)]
struct LatencyComparison {
    values: Vec<Option<f64>>,
    min: Option<f64>,
    max: Option<f64>,
    avg: Option<f64>,
}

#[derive(Debug, Serialize)]
struct TokenComparison {
    input_values: Vec<i64>,
    output_values: Vec<i64>,
    total_values: Vec<i64>,
}

/// GET /api/observations/compare?ids=id1,id2,id3 - Compare multiple observations
async fn compare_observations(
    Query(query): Query<CompareQuery>,
    State(state): State<AppState>,
) -> Response {
    // Parse the comma-separated IDs
    let ids: Vec<&str> = query.ids.split(',').map(|s| s.trim()).collect();

    if ids.is_empty() {
        return (StatusCode::BAD_REQUEST, "No observation IDs provided").into_response();
    }

    if ids.len() > 10 {
        return (
            StatusCode::BAD_REQUEST,
            "Maximum 10 observations can be compared at once",
        )
            .into_response();
    }

    // Fetch all observations
    let mut observations = Vec::new();
    for id in ids {
        match state.db.get_observation_by_id(id).await {
            Ok(Some(obs)) => observations.push(obs),
            Ok(None) => {
                return (
                    StatusCode::NOT_FOUND,
                    format!("Observation {} not found", id),
                )
                    .into_response()
            }
            Err(e) => {
                error!("Failed to get observation {}: {}", id, e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Failed to get observations",
                )
                    .into_response();
            }
        }
    }

    // Calculate comparison metrics
    let metrics = calculate_comparison_metrics(&observations);

    let comparison = ObservationComparison {
        observations,
        metrics,
    };

    Json(comparison).into_response()
}

/// Calculate comparison metrics for observations
fn calculate_comparison_metrics(observations: &[crate::models::Observation]) -> ComparisonMetrics {
    // Cost comparison
    let costs: Vec<Option<f64>> = observations.iter().map(|o| o.total_cost).collect();
    let cost_values: Vec<f64> = costs.iter().filter_map(|&c| c).collect();
    let cost = if !cost_values.is_empty() {
        Some(CostComparison {
            values: costs,
            min: cost_values
                .iter()
                .copied()
                .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)),
            max: cost_values
                .iter()
                .copied()
                .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)),
            avg: Some(cost_values.iter().sum::<f64>() / cost_values.len() as f64),
        })
    } else {
        None
    };

    // Latency comparison
    let latencies: Vec<Option<f64>> = observations.iter().map(|o| o.latency).collect();
    let latency_values: Vec<f64> = latencies.iter().filter_map(|&l| l).collect();
    let latency = if !latency_values.is_empty() {
        Some(LatencyComparison {
            values: latencies,
            min: latency_values
                .iter()
                .copied()
                .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)),
            max: latency_values
                .iter()
                .copied()
                .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)),
            avg: Some(latency_values.iter().sum::<f64>() / latency_values.len() as f64),
        })
    } else {
        None
    };

    // Token usage comparison
    let tokens = TokenComparison {
        input_values: observations.iter().map(|o| o.input_usage).collect(),
        output_values: observations.iter().map(|o| o.output_usage).collect(),
        total_values: observations.iter().map(|o| o.total_usage).collect(),
    };

    ComparisonMetrics {
        cost,
        latency,
        tokens: Some(tokens),
    }
}

/// Query parameters for trace search
#[derive(Debug, Deserialize)]
struct TraceSearchQuery {
    error: Option<bool>,
    min_cost: Option<f64>,
    max_cost: Option<f64>,
    tags: Option<String>,
    environment: Option<String>,
    user_id: Option<String>,
    session_id: Option<String>,
    start_time: Option<String>,
    end_time: Option<String>,
    limit: Option<i64>,
}

/// Handler for searching traces
async fn search_traces(
    Query(query): Query<TraceSearchQuery>,
    State(state): State<AppState>,
) -> Response {
    // Parse tags if provided
    let tags = query
        .tags
        .map(|t| t.split(',').map(|s| s.trim().to_string()).collect());

    // Parse timestamps if provided
    let start_time = query
        .start_time
        .and_then(|s| s.parse::<chrono::DateTime<chrono::Utc>>().ok());
    let end_time = query
        .end_time
        .and_then(|s| s.parse::<chrono::DateTime<chrono::Utc>>().ok());

    match state
        .db
        .search_traces(
            query.error,
            query.min_cost,
            query.max_cost,
            tags,
            query.environment,
            query.user_id,
            query.session_id,
            start_time,
            end_time,
            query.limit,
        )
        .await
    {
        Ok(traces) => Json(traces).into_response(),
        Err(e) => {
            error!("Failed to search traces: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to search traces: {}", e),
            )
                .into_response()
        }
    }
}

/// Query parameters for observation search
#[derive(Debug, Deserialize)]
struct ObservationSearchQuery {
    trace_id: Option<String>,
    error: Option<bool>,
    min_cost: Option<f64>,
    max_cost: Option<f64>,
    min_latency: Option<f64>,
    max_latency: Option<f64>,
    model: Option<String>,
    observation_type: Option<String>,
    environment: Option<String>,
    start_time: Option<String>,
    end_time: Option<String>,
    limit: Option<i64>,
}

/// Handler for searching observations
async fn search_observations(
    Query(query): Query<ObservationSearchQuery>,
    State(state): State<AppState>,
) -> Response {
    // Parse timestamps if provided
    let start_time = query
        .start_time
        .and_then(|s| s.parse::<chrono::DateTime<chrono::Utc>>().ok());
    let end_time = query
        .end_time
        .and_then(|s| s.parse::<chrono::DateTime<chrono::Utc>>().ok());

    match state
        .db
        .search_observations(
            query.trace_id,
            query.error,
            query.min_cost,
            query.max_cost,
            query.min_latency,
            query.max_latency,
            query.model,
            query.observation_type,
            query.environment,
            start_time,
            end_time,
            query.limit,
        )
        .await
    {
        Ok(observations) => Json(observations).into_response(),
        Err(e) => {
            error!("Failed to search observations: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to search observations: {}", e),
            )
                .into_response()
        }
    }
}

/// Query parameters for trace comparison
#[derive(Debug, Deserialize)]
struct TraceCompareQuery {
    /// Comma-separated list of trace IDs (2-4 traces)
    ids: String,
}

/// Compare multiple traces side-by-side
async fn compare_traces(
    Query(query): Query<TraceCompareQuery>,
    State(state): State<AppState>,
) -> Response {
    use crate::models::{MetricDiff, TraceComparison};

    // Parse trace IDs
    let trace_ids: Vec<String> = query.ids.split(',').map(|s| s.trim().to_string()).collect();

    // Validate we have 2-4 traces
    if trace_ids.len() < 2 {
        return (
            StatusCode::BAD_REQUEST,
            "At least 2 trace IDs are required for comparison",
        )
            .into_response();
    }

    if trace_ids.len() > 4 {
        return (
            StatusCode::BAD_REQUEST,
            "Maximum of 4 traces can be compared at once",
        )
            .into_response();
    }

    // Fetch all traces
    let mut traces = Vec::new();
    for trace_id in &trace_ids {
        match state.db.get_trace_by_id(trace_id).await {
            Ok(Some(trace)) => traces.push(trace),
            Ok(None) => {
                return (
                    StatusCode::NOT_FOUND,
                    format!("Trace not found: {}", trace_id),
                )
                    .into_response();
            }
            Err(e) => {
                error!("Failed to fetch trace {}: {}", trace_id, e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Failed to fetch trace: {}", e),
                )
                    .into_response();
            }
        }
    }

    // Fetch observations for all traces
    let mut all_observations = Vec::new();
    for trace_id in &trace_ids {
        match state.db.get_observations_by_trace_id(trace_id).await {
            Ok(observations) => all_observations.push(observations),
            Err(e) => {
                error!("Failed to fetch observations for trace {}: {}", trace_id, e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Failed to fetch observations: {}", e),
                )
                    .into_response();
            }
        }
    }

    // Extract baseline and variants
    let baseline = traces[0].clone();
    let variants = traces[1..].to_vec();
    let baseline_observations = all_observations[0].clone();
    let variant_observations = all_observations[1..].to_vec();

    // Calculate metric diffs (comparing first variant to baseline)
    let cost_diff = if variants.is_empty() {
        None
    } else {
        // Get costs from metadata if available
        let baseline_cost = extract_cost(&baseline);
        let variant_cost = extract_cost(&variants[0]);

        if let (Some(bc), Some(vc)) = (baseline_cost, variant_cost) {
            Some(MetricDiff::new_lower_is_better(bc, vc))
        } else {
            None
        }
    };

    let latency_diff = if variants.is_empty() {
        None
    } else {
        // Get latencies from observations if available
        let baseline_latency = calculate_total_latency(&baseline_observations);
        let variant_latency = calculate_total_latency(&variant_observations[0]);

        if let (Some(bl), Some(vl)) = (baseline_latency, variant_latency) {
            Some(MetricDiff::new_lower_is_better(bl, vl))
        } else {
            None
        }
    };

    let token_diff = if variants.is_empty() {
        None
    } else {
        // Get token counts from observations if available
        let baseline_tokens = calculate_total_tokens(&baseline_observations);
        let variant_tokens = calculate_total_tokens(&variant_observations[0]);

        if let (Some(bt), Some(vt)) = (baseline_tokens, variant_tokens) {
            Some(MetricDiff::new_lower_is_better(bt, vt))
        } else {
            None
        }
    };

    let comparison = TraceComparison {
        baseline,
        variants,
        cost_diff,
        latency_diff,
        token_diff,
        baseline_observations,
        variant_observations,
    };

    Json(comparison).into_response()
}

/// Extract cost from trace metadata
fn extract_cost(trace: &crate::models::Trace) -> Option<f64> {
    trace.metadata.as_ref()?.get("cost")?.as_ref()?.as_f64()
}

/// Calculate total latency from observations
fn calculate_total_latency(observations: &[crate::models::Observation]) -> Option<f64> {
    if observations.is_empty() {
        return None;
    }

    let total: f64 = observations.iter().filter_map(|obs| obs.latency).sum();

    Some(total)
}

/// Calculate total token count from observations
fn calculate_total_tokens(observations: &[crate::models::Observation]) -> Option<f64> {
    if observations.is_empty() {
        return None;
    }

    let total: f64 = observations
        .iter()
        .filter_map(|obs| obs.usage_details.get("total_tokens").map(|&v| v as f64))
        .sum();

    if total > 0.0 {
        Some(total)
    } else {
        None
    }
}

/// Health check response
async fn health_check() -> Response {
    Json(serde_json::json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION")
    }))
    .into_response()
}

/// GET /api/schema - Get database schema
async fn get_schema() -> Response {
    let schema = serde_json::json!({
        "tables": [
            {
                "name": "traces",
                "description": "LLM application traces",
                "columns": [
                    {"name": "id", "type": "TEXT", "description": "Unique trace identifier"},
                    {"name": "tenant_id", "type": "TEXT", "description": "Tenant/organization ID"},
                    {"name": "name", "type": "TEXT", "description": "Trace name"},
                    {"name": "timestamp", "type": "TEXT", "description": "Trace timestamp (ISO 8601)"},
                    {"name": "environment", "type": "TEXT", "description": "Environment (e.g., production, staging)"},
                    {"name": "tags", "type": "TEXT", "description": "JSON array of tags"},
                    {"name": "bookmarked", "type": "BOOLEAN", "description": "Whether trace is bookmarked"},
                    {"name": "public", "type": "BOOLEAN", "description": "Whether trace is public"},
                    {"name": "release", "type": "TEXT", "description": "Application release version"},
                    {"name": "version", "type": "TEXT", "description": "Trace format version"},
                    {"name": "input", "type": "TEXT", "description": "JSON input data"},
                    {"name": "output", "type": "TEXT", "description": "JSON output data"},
                    {"name": "metadata", "type": "TEXT", "description": "JSON metadata"},
                    {"name": "created_at", "type": "TEXT", "description": "Creation timestamp"},
                    {"name": "updated_at", "type": "TEXT", "description": "Last update timestamp"},
                    {"name": "session_id", "type": "TEXT", "description": "Session ID"},
                    {"name": "user_id", "type": "TEXT", "description": "User ID"},
                    {"name": "project_id", "type": "TEXT", "description": "Project ID"}
                ]
            },
            {
                "name": "observations",
                "description": "Individual observations within traces (spans, generations, tools)",
                "columns": [
                    {"name": "id", "type": "TEXT", "description": "Unique observation identifier"},
                    {"name": "tenant_id", "type": "TEXT", "description": "Tenant/organization ID"},
                    {"name": "trace_id", "type": "TEXT", "description": "Parent trace ID"},
                    {"name": "observation_type", "type": "TEXT", "description": "Type: SPAN, GENERATION, TOOL, EVENT"},
                    {"name": "start_time", "type": "TEXT", "description": "Start timestamp (ISO 8601)"},
                    {"name": "end_time", "type": "TEXT", "description": "End timestamp (ISO 8601)"},
                    {"name": "name", "type": "TEXT", "description": "Observation name"},
                    {"name": "model", "type": "TEXT", "description": "LLM model name"},
                    {"name": "latency", "type": "REAL", "description": "Duration in milliseconds"},
                    {"name": "input_cost", "type": "REAL", "description": "Input token cost (USD)"},
                    {"name": "output_cost", "type": "REAL", "description": "Output token cost (USD)"},
                    {"name": "total_cost", "type": "REAL", "description": "Total cost (USD)"},
                    {"name": "input_usage", "type": "INTEGER", "description": "Input token count"},
                    {"name": "output_usage", "type": "INTEGER", "description": "Output token count"},
                    {"name": "total_usage", "type": "INTEGER", "description": "Total token count"},
                    {"name": "level", "type": "TEXT", "description": "Log level: DEBUG, DEFAULT, WARNING, ERROR"},
                    {"name": "status_message", "type": "TEXT", "description": "Status/error message"},
                    {"name": "parent_observation_id", "type": "TEXT", "description": "Parent observation ID"},
                    {"name": "input", "type": "TEXT", "description": "JSON input data"},
                    {"name": "output", "type": "TEXT", "description": "JSON output data"},
                    {"name": "metadata", "type": "TEXT", "description": "JSON metadata"}
                ]
            },
            {
                "name": "scores",
                "description": "Quality scores and evaluations",
                "columns": [
                    {"name": "id", "type": "TEXT", "description": "Unique score identifier"},
                    {"name": "tenant_id", "type": "TEXT", "description": "Tenant/organization ID"},
                    {"name": "trace_id", "type": "TEXT", "description": "Related trace ID"},
                    {"name": "observation_id", "type": "TEXT", "description": "Related observation ID"},
                    {"name": "name", "type": "TEXT", "description": "Score name/type"},
                    {"name": "value", "type": "REAL", "description": "Numeric score value"},
                    {"name": "string_value", "type": "TEXT", "description": "String score value"},
                    {"name": "source", "type": "TEXT", "description": "Score source (API, ANNOTATION, EVAL)"},
                    {"name": "comment", "type": "TEXT", "description": "Score comment"},
                    {"name": "timestamp", "type": "TEXT", "description": "Score timestamp"}
                ]
            },
            {
                "name": "sessions",
                "description": "User sessions grouping multiple traces",
                "columns": [
                    {"name": "id", "type": "TEXT", "description": "Unique session identifier"},
                    {"name": "tenant_id", "type": "TEXT", "description": "Tenant/organization ID"},
                    {"name": "project_id", "type": "TEXT", "description": "Project ID"},
                    {"name": "environment", "type": "TEXT", "description": "Environment"},
                    {"name": "bookmarked", "type": "BOOLEAN", "description": "Whether session is bookmarked"},
                    {"name": "created_at", "type": "TEXT", "description": "Creation timestamp"},
                    {"name": "updated_at", "type": "TEXT", "description": "Last update timestamp"}
                ]
            },
            {
                "name": "share_links",
                "description": "Shareable trace URLs",
                "columns": [
                    {"name": "id", "type": "TEXT", "description": "Unique share link ID"},
                    {"name": "trace_id", "type": "TEXT", "description": "Related trace ID"},
                    {"name": "tenant_id", "type": "TEXT", "description": "Tenant/organization ID"},
                    {"name": "title", "type": "TEXT", "description": "Share link title"},
                    {"name": "highlight_span_id", "type": "TEXT", "description": "Observation to highlight"},
                    {"name": "expires_at", "type": "TEXT", "description": "Expiration timestamp"},
                    {"name": "is_active", "type": "BOOLEAN", "description": "Whether link is active"},
                    {"name": "access_count", "type": "INTEGER", "description": "Number of accesses"},
                    {"name": "created_at", "type": "TEXT", "description": "Creation timestamp"}
                ]
            }
        ],
        "query_templates": [
            {
                "name": "Expensive Traces",
                "description": "Find traces with high cost",
                "sql": "SELECT id, name, timestamp, metadata FROM traces WHERE json_extract(metadata, '$.cost') > 0.10 ORDER BY json_extract(metadata, '$.cost') DESC LIMIT 20"
            },
            {
                "name": "Error Rate by Model",
                "description": "Error rate grouped by model",
                "sql": "SELECT model, COUNT(*) as total, SUM(CASE WHEN level = 'ERROR' THEN 1 ELSE 0 END) as errors, ROUND(100.0 * SUM(CASE WHEN level = 'ERROR' THEN 1 ELSE 0 END) / COUNT(*), 2) as error_rate FROM observations WHERE model IS NOT NULL GROUP BY model ORDER BY error_rate DESC"
            },
            {
                "name": "Slow Generations",
                "description": "Find slow LLM generations (>5s)",
                "sql": "SELECT id, trace_id, name, model, latency, total_cost FROM observations WHERE observation_type = 'GENERATION' AND latency > 5000 ORDER BY latency DESC LIMIT 20"
            },
            {
                "name": "Token Usage by Day",
                "description": "Daily token usage summary",
                "sql": "SELECT DATE(start_time) as day, SUM(input_usage) as input_tokens, SUM(output_usage) as output_tokens, SUM(total_usage) as total_tokens, SUM(total_cost) as total_cost FROM observations WHERE start_time IS NOT NULL GROUP BY DATE(start_time) ORDER BY day DESC LIMIT 30"
            },
            {
                "name": "Recent Traces",
                "description": "Most recent traces",
                "sql": "SELECT id, name, timestamp, environment, user_id FROM traces ORDER BY timestamp DESC LIMIT 50"
            },
            {
                "name": "Model Usage Distribution",
                "description": "Usage by model",
                "sql": "SELECT model, COUNT(*) as count, AVG(latency) as avg_latency, AVG(total_cost) as avg_cost FROM observations WHERE model IS NOT NULL GROUP BY model ORDER BY count DESC"
            }
        ]
    });

    Json(schema).into_response()
}

/// Request body for SQL query
#[derive(Debug, Deserialize)]
struct QueryRequest {
    sql: String,
}

/// POST /api/query - Execute SQL query (read-only)
async fn execute_query(
    State(state): State<AppState>,
    Json(request): Json<QueryRequest>,
) -> Response {
    // Rate limiting would go here in production

    match state.db.execute_sql(&request.sql).await {
        Ok(result) => Json(result).into_response(),
        Err(e) => {
            error!("SQL query failed: {}", e);
            (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "error": e.to_string()
                })),
            )
                .into_response()
        }
    }
}

/// Query parameters for histogram
#[derive(Debug, Deserialize)]
struct HistogramQuery {
    /// Start time (ISO 8601)
    from: Option<String>,
    /// End time (ISO 8601)
    to: Option<String>,
    /// Number of buckets (default: 60)
    buckets: Option<usize>,
    /// Environment filter
    environment: Option<String>,
}

/// Histogram bucket data
#[derive(Debug, Serialize)]
struct HistogramBucket {
    /// Bucket start timestamp
    timestamp: String,
    /// Total count of traces
    count: usize,
    /// Count of traces with errors
    error_count: usize,
    /// Average latency in ms
    avg_latency: Option<f64>,
    /// Total cost in USD
    total_cost: Option<f64>,
}

/// GET /api/traces/histogram - Get trace counts over time
async fn get_traces_histogram(
    Query(query): Query<HistogramQuery>,
    State(state): State<AppState>,
) -> Response {
    use chrono::{Duration, Utc};

    // Parse time range
    let to = query
        .to
        .and_then(|s| s.parse::<chrono::DateTime<chrono::Utc>>().ok())
        .unwrap_or_else(Utc::now);

    let from = query
        .from
        .and_then(|s| s.parse::<chrono::DateTime<chrono::Utc>>().ok())
        .unwrap_or_else(|| to - Duration::hours(1));

    let buckets = query.buckets.unwrap_or(60).clamp(1, 1440); // Max 1440 buckets (1 per minute for 24h)

    // Get all traces in the time range
    let traces = match state
        .db
        .search_traces(
            None,                      // error
            None,                      // min_cost
            None,                      // max_cost
            None,                      // tags
            query.environment.clone(), // environment
            None,                      // user_id
            None,                      // session_id
            Some(from),                // start_time
            Some(to),                  // end_time
            Some(10000),               // limit
        )
        .await
    {
        Ok(t) => t,
        Err(e) => {
            error!("Failed to get traces for histogram: {}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to get traces: {}", e),
            )
                .into_response();
        }
    };

    // Calculate bucket duration
    let total_duration = to - from;
    let bucket_duration =
        Duration::milliseconds(total_duration.num_milliseconds() / buckets as i64);

    // Initialize buckets
    let mut histogram: Vec<HistogramBucket> = Vec::with_capacity(buckets);
    for i in 0..buckets {
        let bucket_start = from + bucket_duration * i as i32;
        histogram.push(HistogramBucket {
            timestamp: bucket_start.to_rfc3339(),
            count: 0,
            error_count: 0,
            avg_latency: None,
            total_cost: None,
        });
    }

    // Aggregate traces into buckets
    let mut bucket_latencies: Vec<Vec<f64>> = vec![Vec::new(); buckets];
    let mut bucket_costs: Vec<f64> = vec![0.0; buckets];

    for trace in &traces {
        if let Some(ts) = trace.timestamp {
            // Find the bucket for this trace
            let offset = ts - from;
            let bucket_index =
                (offset.num_milliseconds() / bucket_duration.num_milliseconds()) as usize;

            if bucket_index < buckets {
                histogram[bucket_index].count += 1;

                // Check for errors (traces with error tag or bookmarked as error)
                if let Some(ref tags) = trace.tags {
                    if tags.iter().any(|t| t.to_lowercase().contains("error")) {
                        histogram[bucket_index].error_count += 1;
                    }
                }

                // Extract cost and latency from metadata if available
                if let Some(ref metadata) = trace.metadata {
                    if let Some(Some(cost_json)) = metadata.get("cost") {
                        if let Some(cost) = cost_json.as_f64() {
                            bucket_costs[bucket_index] += cost;
                        }
                    }
                    if let Some(Some(latency_json)) = metadata.get("latency") {
                        if let Some(latency) = latency_json.as_f64() {
                            bucket_latencies[bucket_index].push(latency);
                        }
                    }
                }
            }
        }
    }

    // Calculate averages
    for i in 0..buckets {
        if !bucket_latencies[i].is_empty() {
            let sum: f64 = bucket_latencies[i].iter().sum();
            histogram[i].avg_latency = Some(sum / bucket_latencies[i].len() as f64);
        }
        if bucket_costs[i] > 0.0 {
            histogram[i].total_cost = Some(bucket_costs[i]);
        }
    }

    // Return histogram with metadata
    Json(serde_json::json!({
        "buckets": histogram,
        "from": from.to_rfc3339(),
        "to": to.to_rfc3339(),
        "bucket_count": buckets,
        "bucket_duration_ms": bucket_duration.num_milliseconds(),
        "total_traces": traces.len(),
    }))
    .into_response()
}
