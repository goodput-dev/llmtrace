//! Share API for creating and managing shareable trace links

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, post},
    Json, Router,
};
use chrono::{Duration, Utc};
use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::api::AppState;
use crate::models::{ShareLink, SharedTraceView};
use crate::storage::Database;

// ============================================================================
// Router
// ============================================================================

/// Create the share API router
pub fn create_share_router() -> Router<AppState> {
    Router::new()
        // Create a share link for a trace
        .route("/traces/:trace_id/share", post(create_share_link))
        // List share links for a trace
        .route("/traces/:trace_id/shares", get(list_share_links))
        // Revoke a specific share link
        .route(
            "/traces/:trace_id/share/:link_id",
            delete(revoke_share_link),
        )
        // Public endpoint - access shared trace (NO AUTH)
        .route("/share/:link_id", get(get_shared_trace))
}

// ============================================================================
// Request/Response Types
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct CreateShareParams {
    /// Expiration option: "1h", "24h", "7d", "30d", "never", or seconds
    #[serde(default)]
    pub expires: Option<String>,
    /// Optional title for the shared view
    pub title: Option<String>,
    /// Optional observation ID to highlight
    pub highlight_span_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ShareLinksResponse {
    pub links: Vec<ShareLink>,
    pub total: usize,
}

#[derive(Debug, Serialize)]
pub struct ShareLinkCreated {
    pub id: String,
    pub url: String,
    pub expires_at: Option<chrono::DateTime<Utc>>,
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Generate a URL-safe random ID for share links
fn generate_share_id() -> String {
    const CHARSET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut rng = rand::thread_rng();
    (0..16)
        .map(|_| {
            let idx = rng.gen_range(0..CHARSET.len());
            CHARSET[idx] as char
        })
        .collect()
}

/// Parse expiration string to Duration
fn parse_expiration(expires: &str) -> Option<Duration> {
    match expires.to_lowercase().as_str() {
        "never" | "" => None,
        "1h" => Some(Duration::hours(1)),
        "24h" | "1d" => Some(Duration::hours(24)),
        "7d" => Some(Duration::days(7)),
        "30d" => Some(Duration::days(30)),
        _ => {
            // Try parsing as seconds
            expires.parse::<i64>().ok().map(Duration::seconds)
        }
    }
}

// ============================================================================
// Handlers
// ============================================================================

/// Create a share link for a trace
async fn create_share_link(
    State(state): State<AppState>,
    Path(trace_id): Path<String>,
    Query(params): Query<CreateShareParams>,
) -> Result<impl IntoResponse, (StatusCode, Json<serde_json::Value>)> {
    // Verify the trace exists
    let trace = state.db.get_trace_by_id(&trace_id).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    let trace = match trace {
        Some(t) => t,
        None => {
            return Err((
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": "Trace not found" })),
            ))
        }
    };

    // Generate share link ID
    let link_id = generate_share_id();

    // Calculate expiration
    let expires_at = params
        .expires
        .as_ref()
        .and_then(|e| parse_expiration(e))
        .map(|d| Utc::now() + d);

    // Create the share link
    let share_link = ShareLink {
        id: link_id.clone(),
        trace_id: trace_id.clone(),
        tenant_id: trace.tenant_id,
        created_by: None, // TODO: Get from auth context
        title: params.title,
        highlight_span_id: params.highlight_span_id,
        expires_at,
        is_active: true,
        access_count: 0,
        last_accessed_at: None,
        created_at: Utc::now(),
    };

    // Store the share link
    state.db.create_share_link(&share_link).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    // Build the response URL
    // TODO: Make base URL configurable
    let base_url =
        std::env::var("LLMTRACE_BASE_URL").unwrap_or_else(|_| "http://localhost:8080".to_string());
    let url = format!("{}/share/{}", base_url, link_id);

    Ok((
        StatusCode::CREATED,
        Json(ShareLinkCreated {
            id: link_id,
            url,
            expires_at,
        }),
    ))
}

/// List all share links for a trace
async fn list_share_links(
    State(state): State<AppState>,
    Path(trace_id): Path<String>,
) -> Result<impl IntoResponse, (StatusCode, Json<serde_json::Value>)> {
    let links = state
        .db
        .get_share_links_for_trace(&trace_id)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
        })?;

    let total = links.len();
    Ok(Json(ShareLinksResponse { links, total }))
}

/// Revoke a share link
async fn revoke_share_link(
    State(state): State<AppState>,
    Path((trace_id, link_id)): Path<(String, String)>,
) -> Result<impl IntoResponse, (StatusCode, Json<serde_json::Value>)> {
    // Verify the link exists and belongs to this trace
    let link = state.db.get_share_link(&link_id).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    match link {
        Some(l) if l.trace_id == trace_id => {
            state.db.revoke_share_link(&link_id).await.map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error": e.to_string() })),
                )
            })?;
            Ok(StatusCode::NO_CONTENT)
        }
        Some(_) => Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Share link does not belong to this trace" })),
        )),
        None => Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "Share link not found" })),
        )),
    }
}

/// Get shared trace view (PUBLIC - NO AUTH REQUIRED)
async fn get_shared_trace(
    State(state): State<AppState>,
    Path(link_id): Path<String>,
) -> Result<impl IntoResponse, (StatusCode, Json<serde_json::Value>)> {
    // Get the share link
    let link = state.db.get_share_link(&link_id).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    let link = match link {
        Some(l) => l,
        None => {
            return Err((
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": "Share link not found" })),
            ))
        }
    };

    // Check if link is valid
    if !link.is_valid() {
        return Err((
            StatusCode::GONE,
            Json(serde_json::json!({ "error": "Share link has expired or been revoked" })),
        ));
    }

    // Record the access
    let _ = state.db.record_share_link_access(&link_id).await;

    // Get the trace
    let trace = state
        .db
        .get_trace_by_id(&link.trace_id)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
        })?;

    let trace = match trace {
        Some(t) => t,
        None => {
            return Err((
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": "Trace not found" })),
            ))
        }
    };

    // Get observations for the trace
    let observations = state
        .db
        .get_observations_by_trace_id(&link.trace_id)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
        })?;

    // Build the shared view
    let shared_view = SharedTraceView {
        trace,
        observations,
        highlight_span_id: link.highlight_span_id.clone(),
        title: link.title.clone(),
        shared_at: link.created_at,
    };

    Ok(Json(shared_view))
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_share_id() {
        let id = generate_share_id();
        assert_eq!(id.len(), 16);
        assert!(id.chars().all(|c| c.is_alphanumeric()));
    }

    #[test]
    fn test_parse_expiration() {
        assert!(parse_expiration("never").is_none());
        assert!(parse_expiration("").is_none());

        assert_eq!(parse_expiration("1h"), Some(Duration::hours(1)));
        assert_eq!(parse_expiration("24h"), Some(Duration::hours(24)));
        assert_eq!(parse_expiration("1d"), Some(Duration::hours(24)));
        assert_eq!(parse_expiration("7d"), Some(Duration::days(7)));
        assert_eq!(parse_expiration("30d"), Some(Duration::days(30)));

        // Seconds
        assert_eq!(parse_expiration("3600"), Some(Duration::seconds(3600)));

        // Invalid
        assert!(parse_expiration("invalid").is_none());
    }
}
