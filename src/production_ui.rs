//! Production UI for LLMTrace cloud mode
//!
//! Serves the Nuxt-based production UI with authentication, multi-tenancy,
//! and enterprise features.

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
    routing::{get, get_service},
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
    TraceCreated { trace_id: String },
    TraceUpdated { trace_id: String },
    ObservationCreated { observation_id: String },
    ObservationUpdated { observation_id: String },
    ScoreCreated { score_id: String },
}

/// Shared application state
#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub tx: broadcast::Sender<BroadcastMessage>,
    pub pg_pool: Option<Arc<sqlx::PgPool>>,
}

/// Production UI for LLMTrace Cloud Mode
pub struct ProductionUI {
    /// Axum router
    router: Router,
    /// Port to listen on
    port: u16,
    /// Broadcast sender for real-time updates
    tx: broadcast::Sender<BroadcastMessage>,
}

impl ProductionUI {
    /// Create a new production UI (non-authenticated)
    pub async fn new(port: u16, db: Arc<Db>) -> Result<Self, Error> {
        Self::new_internal(port, db, None).await
    }

    /// Create a new production UI with authentication
    pub async fn new_with_auth(
        port: u16,
        db: Arc<Db>,
        pg_pool: Arc<sqlx::PgPool>,
    ) -> Result<Self, Error> {
        Self::new_internal(port, db, Some(pg_pool)).await
    }

    /// Internal constructor
    async fn new_internal(
        port: u16,
        db: Arc<Db>,
        pg_pool: Option<Arc<sqlx::PgPool>>,
    ) -> Result<Self, Error> {
        // Create broadcast channel for real-time updates (capacity of 1000 messages)
        let (tx, _rx) = broadcast::channel(1000);

        let state = AppState {
            db: db.clone(),
            tx: tx.clone(),
            pg_pool: pg_pool.clone(),
        };

        // Build the router - start with base routes
        let mut app = Router::new()
            // WebSocket endpoint for real-time updates
            .route("/ws", get(websocket_handler))
            // SSE endpoint for live tail
            .route("/api/traces/stream", get(sse_handler))
            // API endpoints
            .route("/api/traces", get(get_traces))
            .route("/api/traces/:id", get(get_trace_by_id))
            .route(
                "/api/traces/:id/observations",
                get(get_observations_by_trace_id),
            )
            // Search endpoints
            .route("/api/traces/search", get(search_traces))
            .route("/api/observations/search", get(search_observations))
            // Comparison endpoints
            .route("/api/traces/compare", get(compare_traces))
            // Add shared state
            .with_state(state);

        // If PostgreSQL pool is provided, mount authenticated API routes
        if let Some(pool) = pg_pool {
            info!("Mounting authenticated API routes with multi-tenancy support");

            // Mount the authenticated API router from api.rs
            let api_router = crate::api::create_router_with_auth(db.clone(), pool);
            app = app.merge(api_router);
        }

        // Add static file serving
        let router = app
            // Serve static files from ui/production/.output/public
            .nest_service(
                "/_nuxt",
                get_service(ServeDir::new("ui/production/.output/public/_nuxt")).handle_error(
                    |_| async { (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error") },
                ),
            )
            // Serve other static assets
            .nest_service(
                "/assets",
                get_service(ServeDir::new("ui/production/.output/public/assets")).handle_error(
                    |_| async { (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error") },
                ),
            )
            // Serve index.html for root and any unmatched routes (SPA routing)
            .route("/", get(serve_index))
            .fallback(serve_index);

        Ok(Self { router, port, tx })
    }

    /// Start the production UI server
    pub async fn start(self) -> Result<(), Error> {
        let addr = format!("0.0.0.0:{}", self.port);
        info!("Production UI server running on http://{}", addr);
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

/// Serve the index.html file from Nuxt output
async fn serve_index() -> Response {
    match std::fs::read_to_string("ui/production/.output/public/index.html") {
        Ok(content) => Html(content).into_response(),
        Err(e) => {
            error!("Failed to read index.html: {}", e);
            (
                StatusCode::NOT_FOUND,
                "Production UI not found. Run 'npm run build' in ui/production/",
            )
                .into_response()
        }
    }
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
