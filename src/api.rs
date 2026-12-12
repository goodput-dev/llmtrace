use crate::models::{DeletionReason, Trace};
use crate::storage::Database;
use crate::storage::Db;
use axum::{
    extract::{Extension, Path, Query, State},
    http::StatusCode,
    middleware,
    response::IntoResponse,
    routing::{delete, get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

// ============================================================================
// App State for Multi-Tenancy
// ============================================================================

/// Application state for authenticated routes with quota enforcement
#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub quota_checker: Arc<crate::quota::QuotaChecker>,
}

/// API router creation (non-authenticated mode for local development)
///
/// Note: This creates a simple AppState without quota enforcement
pub fn create_router(db: Arc<Db>) -> Router {
    use crate::quota::QuotaChecker;

    // Create a dummy PgPool connection string for local mode
    // This won't be used since handlers won't check quotas in local mode
    let dummy_pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect_lazy("postgres://localhost/dummy")
        .expect("Failed to create dummy pool");

    let quota_checker = Arc::new(QuotaChecker::new(Arc::new(dummy_pool)));

    let app_state = AppState {
        db: db.clone(),
        quota_checker,
    };

    Router::new()
        // Public endpoints
        .route("/health", get(health_check))
        .route("/metrics", get(metrics_endpoint))
        // Trace endpoints
        .route("/traces", get(get_traces))
        .route("/traces/:trace_id", get(get_trace_by_id))
        // Soft delete endpoints (no quota enforcement in local mode)
        .route("/traces/:trace_id/soft-delete", post(soft_delete_trace))
        .route("/traces/:trace_id/restore", post(restore_trace))
        .route("/traces/deleted", get(get_deleted_traces))
        // Observation soft delete endpoints
        .route(
            "/observations/:observation_id/soft-delete",
            post(soft_delete_observation),
        )
        .route(
            "/observations/:observation_id/restore",
            post(restore_observation),
        )
        .route("/observations/deleted", get(get_deleted_observations))
        // Hard delete endpoints (admin only)
        .route(
            "/admin/traces/:trace_id/hard-delete",
            delete(hard_delete_trace),
        )
        .route(
            "/admin/observations/:observation_id/hard-delete",
            delete(hard_delete_observation),
        )
        // Retention policy endpoints
        .route("/admin/retention/stats", get(get_retention_stats))
        .route("/admin/retention/execute", post(execute_retention_policy))
        // Share API endpoints
        .merge(crate::share_api::create_share_router())
        .with_state(app_state)
}

/// API router creation with authentication (for cloud mode)
#[cfg(feature = "multi-tenancy")]
pub fn create_authenticated_router(db: Arc<Db>, pg_pool: Arc<sqlx::PgPool>) -> Router {
    use crate::admin_api;
    use crate::auth;

    Router::new()
        // Public endpoints (no auth required)
        .route("/health", get(health_check))
        .route("/metrics", get(metrics_endpoint))
        // Protected trace endpoints (requires authentication)
        .route("/traces", get(get_traces_authenticated))
        .route("/traces/:trace_id", get(get_trace_by_id_authenticated))
        .route(
            "/traces/:trace_id/soft-delete",
            post(soft_delete_trace_authenticated),
        )
        .route(
            "/traces/:trace_id/restore",
            post(restore_trace_authenticated),
        )
        .route("/traces/deleted", get(get_deleted_traces_authenticated))
        // Protected observation endpoints
        .route(
            "/observations/:observation_id/soft-delete",
            post(soft_delete_observation_authenticated),
        )
        .route(
            "/observations/:observation_id/restore",
            post(restore_observation_authenticated),
        )
        .route(
            "/observations/deleted",
            get(get_deleted_observations_authenticated),
        )
        // Protected admin endpoints (requires authentication)
        .route(
            "/admin/traces/:trace_id/hard-delete",
            delete(hard_delete_trace_authenticated),
        )
        .route(
            "/admin/observations/:observation_id/hard-delete",
            delete(hard_delete_observation_authenticated),
        )
        .route(
            "/admin/retention/stats",
            get(get_retention_stats_authenticated),
        )
        .route(
            "/admin/retention/execute",
            post(execute_retention_policy_authenticated),
        )
        // Add authentication middleware for all routes except /health
        .layer(middleware::from_fn_with_state(
            pg_pool.clone(),
            auth::authenticate,
        ))
        .with_state(db.clone())
        // Mount admin API (tenant management) - also requires auth
        .nest("/admin", admin_api::create_admin_router(pg_pool))
}

/// Alternative: Simpler authenticated router (without feature flag)
/// Use this if you don't want to use feature flags
pub fn create_router_with_auth(db: Arc<Db>, pg_pool: Arc<sqlx::PgPool>) -> Router {
    use crate::admin_api;
    use crate::auth;
    use crate::quota::QuotaChecker;

    // Create quota checker for enforcing tenant limits
    let quota_checker = Arc::new(QuotaChecker::new(pg_pool.clone()));

    // Create app state that includes both db and quota_checker
    let app_state = AppState {
        db: db.clone(),
        quota_checker: quota_checker.clone(),
    };

    Router::new()
        // Public endpoints (no auth required)
        .route("/health", get(health_check))
        // Main API routes (will have auth added via middleware)
        .nest(
            "/api/v1",
            Router::new()
                // Trace endpoints
                .route("/traces", get(get_traces))
                .route("/traces/:trace_id", get(get_trace_by_id))
                .route(
                    "/traces/:trace_id/soft-delete",
                    post(soft_delete_trace_with_quota),
                )
                .route("/traces/:trace_id/restore", post(restore_trace))
                .route("/traces/deleted", get(get_deleted_traces))
                // Observation endpoints
                .route(
                    "/observations/:observation_id/soft-delete",
                    post(soft_delete_observation_with_quota),
                )
                .route(
                    "/observations/:observation_id/restore",
                    post(restore_observation),
                )
                .route("/observations/deleted", get(get_deleted_observations))
                // Admin data operations
                .route(
                    "/admin/traces/:trace_id/hard-delete",
                    delete(hard_delete_trace),
                )
                .route(
                    "/admin/observations/:observation_id/hard-delete",
                    delete(hard_delete_observation),
                )
                .route("/admin/retention/stats", get(get_retention_stats))
                .route("/admin/retention/execute", post(execute_retention_policy))
                // Add authentication middleware
                .layer(middleware::from_fn_with_state(
                    pg_pool.clone(),
                    auth::authenticate,
                ))
                .with_state(app_state),
        )
        // Admin API for tenant management (also requires auth)
        .nest("/admin", admin_api::create_admin_router(pg_pool))
}

// ============================================================================
// Input Validation Constants
// ============================================================================

/// Maximum length for user identifiers (deleted_by, etc.)
const MAX_USER_ID_LENGTH: usize = 255;

/// Maximum number of results that can be returned in a single query
const MAX_QUERY_LIMIT: i64 = 10_000;

// ============================================================================
// Request/Response Types
// ============================================================================

#[derive(Debug, Deserialize)]
struct SoftDeleteRequest {
    /// User who initiated the deletion
    deleted_by: String,
    /// Reason for deletion
    #[serde(default = "default_deletion_reason")]
    reason: DeletionReason,
}

impl SoftDeleteRequest {
    /// Validate the request and return an error message if invalid
    fn validate(&self) -> Result<(), String> {
        if self.deleted_by.is_empty() {
            return Err("deleted_by cannot be empty".to_string());
        }
        if self.deleted_by.len() > MAX_USER_ID_LENGTH {
            return Err(format!(
                "deleted_by exceeds maximum length of {} characters",
                MAX_USER_ID_LENGTH
            ));
        }
        Ok(())
    }
}

fn default_deletion_reason() -> DeletionReason {
    DeletionReason::UserRequested
}

#[derive(Debug, Serialize)]
struct SoftDeleteResponse {
    success: bool,
    message: String,
    trace_id: String,
}

#[derive(Debug, Serialize)]
struct RestoreResponse {
    success: bool,
    message: String,
    trace_id: String,
}

#[derive(Debug, Deserialize)]
struct DeletedTracesQuery {
    /// Optional limit on number of results
    #[serde(default = "default_limit")]
    limit: i64,
    /// Return traces deleted before this time (ISO 8601)
    #[serde(default = "default_deleted_before")]
    deleted_before: DateTime<Utc>,
}

impl DeletedTracesQuery {
    /// Validate and sanitize the query parameters
    fn validated_limit(&self) -> i64 {
        // Clamp limit to valid range: 1 to MAX_QUERY_LIMIT
        self.limit.clamp(1, MAX_QUERY_LIMIT)
    }
}

fn default_limit() -> i64 {
    100
}

fn default_deleted_before() -> DateTime<Utc> {
    Utc::now() + chrono::Duration::days(1) // Include all deleted traces
}

#[derive(Debug, Serialize)]
struct ErrorResponse {
    error: String,
}

// ============================================================================
// Existing Endpoints
// ============================================================================

async fn get_traces(State(state): State<AppState>) -> Json<Vec<Trace>> {
    let traces = state.db.get_traces().await.unwrap_or_default();
    Json(traces)
}

async fn get_trace_by_id(
    Path(trace_id): Path<String>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    match state.db.get_trace_by_id(&trace_id).await {
        Ok(Some(trace)) => (StatusCode::OK, Json(trace)).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "Trace not found".to_string(),
            }),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Internal server error: {}", e),
            }),
        )
            .into_response(),
    }
}

// ============================================================================
// Soft Delete Endpoints
// ============================================================================

/// Soft delete a trace
///
/// POST /traces/:trace_id/soft-delete
/// Body: { "deleted_by": "user@example.com", "reason": "UserRequested" }
async fn soft_delete_trace(
    Path(trace_id): Path<String>,
    State(state): State<AppState>,
    Json(payload): Json<SoftDeleteRequest>,
) -> impl IntoResponse {
    // Validate input
    if let Err(e) = payload.validate() {
        return (StatusCode::BAD_REQUEST, Json(ErrorResponse { error: e })).into_response();
    }

    // First check if trace exists
    match state.db.get_trace_by_id(&trace_id).await {
        Ok(Some(trace)) => {
            // Check if already deleted
            if trace.deleted_at.is_some() {
                return (
                    StatusCode::OK,
                    Json(SoftDeleteResponse {
                        success: true,
                        message: "Trace is already soft-deleted (idempotent)".to_string(),
                        trace_id: trace_id.clone(),
                    }),
                )
                    .into_response();
            }

            // Perform soft delete
            match state
                .db
                .soft_delete_trace(&trace_id, &payload.deleted_by, payload.reason)
                .await
            {
                Ok(_) => (
                    StatusCode::OK,
                    Json(SoftDeleteResponse {
                        success: true,
                        message: "Trace soft-deleted successfully".to_string(),
                        trace_id,
                    }),
                )
                    .into_response(),
                Err(e) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ErrorResponse {
                        error: format!("Failed to soft delete trace: {}", e),
                    }),
                )
                    .into_response(),
            }
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "Trace not found".to_string(),
            }),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to fetch trace: {}", e),
            }),
        )
            .into_response(),
    }
}

/// Restore a soft-deleted trace
///
/// POST /traces/:trace_id/restore
async fn restore_trace(
    Path(trace_id): Path<String>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    // First check if trace exists
    match state.db.get_trace_by_id(&trace_id).await {
        Ok(Some(trace)) => {
            // Check if trace is actually deleted
            if trace.deleted_at.is_none() {
                return (
                    StatusCode::OK,
                    Json(RestoreResponse {
                        success: true,
                        message: "Trace is not deleted (idempotent)".to_string(),
                        trace_id: trace_id.clone(),
                    }),
                )
                    .into_response();
            }

            // Perform restore
            match state.db.restore_trace(&trace_id).await {
                Ok(_) => (
                    StatusCode::OK,
                    Json(RestoreResponse {
                        success: true,
                        message: "Trace restored successfully".to_string(),
                        trace_id,
                    }),
                )
                    .into_response(),
                Err(e) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ErrorResponse {
                        error: format!("Failed to restore trace: {}", e),
                    }),
                )
                    .into_response(),
            }
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "Trace not found".to_string(),
            }),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to fetch trace: {}", e),
            }),
        )
            .into_response(),
    }
}

/// Get deleted traces
///
/// GET /traces/deleted?limit=100&deleted_before=2024-01-01T00:00:00Z
async fn get_deleted_traces(
    Query(params): Query<DeletedTracesQuery>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    // Use validated limit to enforce maximum
    let limit = params.validated_limit();

    match state
        .db
        .get_deleted_traces(params.deleted_before, Some(limit))
        .await
    {
        Ok(traces) => (StatusCode::OK, Json(traces)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to fetch deleted traces: {}", e),
            }),
        )
            .into_response(),
    }
}

// ============================================================================
// Observation Soft Delete Endpoints
// ============================================================================

/// Soft delete an observation
///
/// POST /observations/:observation_id/soft-delete
/// Body: { "deleted_by": "user@example.com", "reason": "UserRequested" }
async fn soft_delete_observation(
    Path(observation_id): Path<String>,
    State(state): State<AppState>,
    Json(payload): Json<SoftDeleteRequest>,
) -> impl IntoResponse {
    // Validate input
    if let Err(e) = payload.validate() {
        return (StatusCode::BAD_REQUEST, Json(ErrorResponse { error: e })).into_response();
    }

    match state
        .db
        .soft_delete_observation(&observation_id, &payload.deleted_by, payload.reason)
        .await
    {
        Ok(_) => (
            StatusCode::OK,
            Json(SoftDeleteResponse {
                success: true,
                message: "Observation soft-deleted successfully".to_string(),
                trace_id: observation_id,
            }),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to soft delete observation: {}", e),
            }),
        )
            .into_response(),
    }
}

/// Restore a soft-deleted observation
///
/// POST /observations/:observation_id/restore
async fn restore_observation(
    Path(observation_id): Path<String>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    match state.db.restore_observation(&observation_id).await {
        Ok(_) => (
            StatusCode::OK,
            Json(RestoreResponse {
                success: true,
                message: "Observation restored successfully".to_string(),
                trace_id: observation_id,
            }),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to restore observation: {}", e),
            }),
        )
            .into_response(),
    }
}

/// Get deleted observations
///
/// GET /observations/deleted?limit=100&deleted_before=2024-01-01T00:00:00Z
async fn get_deleted_observations(
    Query(params): Query<DeletedTracesQuery>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    // Use validated limit to enforce maximum
    let limit = params.validated_limit();

    match state
        .db
        .get_deleted_observations(params.deleted_before, Some(limit))
        .await
    {
        Ok(observations) => (StatusCode::OK, Json(observations)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to fetch deleted observations: {}", e),
            }),
        )
            .into_response(),
    }
}

// ============================================================================
// Hard Delete Endpoints (Admin Only)
// ============================================================================

/// Hard delete a trace (permanent removal)
///
/// DELETE /admin/traces/:trace_id/hard-delete
///
/// WARNING: This permanently removes the trace. Only soft-deleted traces should be hard deleted.
async fn hard_delete_trace(
    Path(trace_id): Path<String>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    // Check if trace is soft-deleted first (safety check)
    match state.db.get_trace_by_id(&trace_id).await {
        Ok(Some(trace)) => {
            if trace.deleted_at.is_none() {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(ErrorResponse {
                        error: "Cannot hard delete a trace that is not soft-deleted. Soft delete it first.".to_string(),
                    }),
                )
                    .into_response();
            }

            // Perform hard delete
            match state.db.hard_delete_trace(&trace_id).await {
                Ok(_) => (
                    StatusCode::OK,
                    Json(serde_json::json!({
                        "success": true,
                        "message": "Trace permanently deleted",
                        "trace_id": trace_id
                    })),
                )
                    .into_response(),
                Err(e) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ErrorResponse {
                        error: format!("Failed to hard delete trace: {}", e),
                    }),
                )
                    .into_response(),
            }
        }
        Ok(None) => {
            // Trace not found - might have been already hard deleted
            // Return success for idempotency
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "success": true,
                    "message": "Trace not found (already deleted or never existed)",
                    "trace_id": trace_id
                })),
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to check trace status: {}", e),
            }),
        )
            .into_response(),
    }
}

/// Hard delete an observation (permanent removal)
///
/// DELETE /admin/observations/:observation_id/hard-delete
async fn hard_delete_observation(
    Path(observation_id): Path<String>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    match state.db.hard_delete_observation(&observation_id).await {
        Ok(_) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": true,
                "message": "Observation permanently deleted",
                "observation_id": observation_id
            })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to hard delete observation: {}", e),
            }),
        )
            .into_response(),
    }
}

// ============================================================================
// Retention Policy Endpoints (Admin Only)
// ============================================================================

/// Get retention policy execution statistics
///
/// GET /admin/retention/stats
///
/// Note: This is a placeholder. In production, you'd fetch this from a stats table
/// or return the last execution stats.
async fn get_retention_stats(State(_state): State<AppState>) -> impl IntoResponse {
    // TODO: Implement actual stats storage/retrieval
    // For now, return placeholder data
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "message": "Retention stats endpoint - to be implemented",
            "note": "Store RetentionStats in a separate table for historical tracking"
        })),
    )
}

/// Execute retention policy manually
///
/// POST /admin/retention/execute
///
/// This endpoint allows manual execution of the retention policy.
/// Normally, this would be run by a scheduled job (cron).
async fn execute_retention_policy(State(_state): State<AppState>) -> impl IntoResponse {
    // TODO: Implement retention policy execution
    // This would:
    // 1. Create RetentionExecutor with configured policy
    // 2. Call executor.apply().await
    // 3. Return RetentionStats

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "message": "Retention policy execution endpoint - to be implemented",
            "note": "Will execute retention policy and return stats"
        })),
    )
}

// ============================================================================
// Health Check
// ============================================================================

/// Health check endpoint
///
/// GET /health
///
/// Returns 200 OK if the service is running. This endpoint does not require authentication.
async fn health_check() -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "ok",
            "service": "llmtrace",
            "version": env!("CARGO_PKG_VERSION")
        })),
    )
}

/// GET /metrics
///
/// Returns Prometheus metrics in text format. This endpoint does not require authentication.
async fn metrics_endpoint() -> impl IntoResponse {
    use crate::metrics::encode_metrics;

    let metrics = encode_metrics();
    (
        StatusCode::OK,
        [("content-type", "text/plain; version=0.0.4; charset=utf-8")],
        metrics,
    )
}

// ============================================================================
// Quota-Enforced Endpoints (Multi-Tenant Mode)
// ============================================================================

/// Soft delete a trace with quota enforcement
///
/// This handler checks quota before performing the operation and tracks usage.
async fn soft_delete_trace_with_quota(
    Path(trace_id): Path<String>,
    State(state): State<AppState>,
    Extension(tenant): Extension<Arc<crate::auth::TenantContext>>,
    Json(payload): Json<SoftDeleteRequest>,
) -> impl IntoResponse {
    // Validate input
    if let Err(e) = payload.validate() {
        return (StatusCode::BAD_REQUEST, Json(ErrorResponse { error: e })).into_response();
    }

    // Check traces quota before operation
    if let Err(quota_error) = state
        .quota_checker
        .check_traces_quota(&tenant.tenant_id)
        .await
    {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": quota_error.error,
                "quota_type": quota_error.quota_type,
                "limit": quota_error.limit,
                "current": quota_error.current,
                "message": quota_error.message
            })),
        )
            .into_response();
    }

    // First check if trace exists
    match state.db.get_trace_by_id(&trace_id).await {
        Ok(Some(trace)) => {
            // Check if already deleted
            if trace.deleted_at.is_some() {
                return (
                    StatusCode::OK,
                    Json(SoftDeleteResponse {
                        success: true,
                        message: "Trace is already soft-deleted (idempotent)".to_string(),
                        trace_id: trace_id.clone(),
                    }),
                )
                    .into_response();
            }

            // Perform soft delete
            match state
                .db
                .soft_delete_trace(&trace_id, &payload.deleted_by, payload.reason)
                .await
            {
                Ok(_) => {
                    // Increment usage counter (fire and forget)
                    let tenant_id = tenant.tenant_id;
                    let quota_checker = state.quota_checker.clone();
                    tokio::spawn(async move {
                        if let Err(e) = quota_checker.increment_traces(&tenant_id).await {
                            tracing::warn!(
                                "Failed to increment traces quota for tenant {}: {}",
                                tenant_id,
                                e
                            );
                        }
                    });

                    (
                        StatusCode::OK,
                        Json(SoftDeleteResponse {
                            success: true,
                            message: "Trace soft-deleted successfully".to_string(),
                            trace_id,
                        }),
                    )
                        .into_response()
                }
                Err(e) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ErrorResponse {
                        error: format!("Failed to soft delete trace: {}", e),
                    }),
                )
                    .into_response(),
            }
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "Trace not found".to_string(),
            }),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to fetch trace: {}", e),
            }),
        )
            .into_response(),
    }
}

/// Soft delete an observation with quota enforcement
///
/// This handler checks quota before performing the operation and tracks usage.
async fn soft_delete_observation_with_quota(
    Path(observation_id): Path<String>,
    State(state): State<AppState>,
    Extension(tenant): Extension<Arc<crate::auth::TenantContext>>,
    Json(payload): Json<SoftDeleteRequest>,
) -> impl IntoResponse {
    // Validate input
    if let Err(e) = payload.validate() {
        return (StatusCode::BAD_REQUEST, Json(ErrorResponse { error: e })).into_response();
    }

    // Check observations quota before operation
    if let Err(quota_error) = state
        .quota_checker
        .check_observations_quota(&tenant.tenant_id)
        .await
    {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": quota_error.error,
                "quota_type": quota_error.quota_type,
                "limit": quota_error.limit,
                "current": quota_error.current,
                "message": quota_error.message
            })),
        )
            .into_response();
    }

    // Perform soft delete
    match state
        .db
        .soft_delete_observation(&observation_id, &payload.deleted_by, payload.reason)
        .await
    {
        Ok(_) => {
            // Increment usage counter (fire and forget)
            let tenant_id = tenant.tenant_id;
            let quota_checker = state.quota_checker.clone();
            tokio::spawn(async move {
                if let Err(e) = quota_checker.increment_observations(&tenant_id).await {
                    tracing::warn!(
                        "Failed to increment observations quota for tenant {}: {}",
                        tenant_id,
                        e
                    );
                }
            });

            (
                StatusCode::OK,
                Json(SoftDeleteResponse {
                    success: true,
                    message: "Observation soft-deleted successfully".to_string(),
                    trace_id: observation_id,
                }),
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to soft delete observation: {}", e),
            }),
        )
            .into_response(),
    }
}
