//! Abstract database interface for LLMTrace

use crate::error::Error;
use crate::models::{Observation, Score, Session, ShareLink, Trace};
use async_trait::async_trait;

/// Abstract database interface
#[async_trait]
pub trait Database: Send + Sync {
    /// Store a trace
    async fn store_trace(&self, trace: &Trace) -> Result<(), Error>;

    /// Store an observation
    async fn store_observation(&self, observation: &Observation) -> Result<(), Error>;

    /// Store a score
    async fn store_score(&self, score: &Score) -> Result<(), Error>;

    /// Store a session
    async fn store_session(&self, session: &Session) -> Result<(), Error>;

    /// Update a trace (only updates provided fields)
    async fn update_trace(
        &self,
        id: &str,
        name: Option<String>,
        user_id: Option<String>,
        metadata: Option<serde_json::Value>,
        tags: Option<Vec<String>>,
        public: Option<bool>,
    ) -> Result<(), Error>;

    /// Update an observation (only updates provided fields)
    async fn update_observation(
        &self,
        id: &str,
        end_time: Option<chrono::DateTime<chrono::Utc>>,
        output: Option<serde_json::Value>,
        metadata: Option<serde_json::Value>,
        status_message: Option<String>,
        usage_details: Option<serde_json::Value>,
        cost_details: Option<serde_json::Value>,
        latency: Option<f64>,
        time_to_first_token: Option<f64>,
    ) -> Result<(), Error>;

    /// Get all traces
    async fn get_traces(&self) -> Result<Vec<Trace>, Error>;

    /// Get a trace by its ID
    async fn get_trace_by_id(&self, trace_id: &str) -> Result<Option<Trace>, Error>;

    /// Get all observations for a trace
    async fn get_observations_by_trace_id(&self, trace_id: &str)
        -> Result<Vec<Observation>, Error>;

    /// Get an observation by its ID
    async fn get_observation_by_id(
        &self,
        observation_id: &str,
    ) -> Result<Option<Observation>, Error>;

    /// Search traces with filters
    async fn search_traces(
        &self,
        error: Option<bool>,
        min_cost: Option<f64>,
        max_cost: Option<f64>,
        tags: Option<Vec<String>>,
        environment: Option<String>,
        user_id: Option<String>,
        session_id: Option<String>,
        start_time: Option<chrono::DateTime<chrono::Utc>>,
        end_time: Option<chrono::DateTime<chrono::Utc>>,
        limit: Option<i64>,
    ) -> Result<Vec<Trace>, Error>;

    /// Search observations with filters
    async fn search_observations(
        &self,
        trace_id: Option<String>,
        error: Option<bool>,
        min_cost: Option<f64>,
        max_cost: Option<f64>,
        min_latency: Option<f64>,
        max_latency: Option<f64>,
        model: Option<String>,
        observation_type: Option<String>,
        environment: Option<String>,
        start_time: Option<chrono::DateTime<chrono::Utc>>,
        end_time: Option<chrono::DateTime<chrono::Utc>>,
        limit: Option<i64>,
    ) -> Result<Vec<Observation>, Error>;

    /// Flush any pending writes
    async fn flush(&self) -> Result<(), Error>;

    /// Close the database connection
    async fn close(&self) -> Result<(), Error>;

    /// Execute a raw SQL query (read-only, for MCP and debugging)
    /// Returns results as JSON value
    async fn execute_sql(&self, sql: &str) -> Result<serde_json::Value, Error> {
        // Default implementation returns not supported
        Err(Error::NotSupported(format!(
            "execute_sql not implemented: {}",
            sql
        )))
    }

    // ============================================================================
    // Soft Delete Methods
    // ============================================================================

    /// Soft delete a trace (sets deleted_at timestamp)
    async fn soft_delete_trace(
        &self,
        trace_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error>;

    /// Soft delete an observation (sets deleted_at timestamp)
    async fn soft_delete_observation(
        &self,
        observation_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error>;

    /// Soft delete a score (sets deleted_at timestamp)
    async fn soft_delete_score(
        &self,
        score_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error>;

    /// Soft delete a session (sets deleted_at timestamp)
    async fn soft_delete_session(
        &self,
        session_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error>;

    /// Hard delete a trace (permanently removes from database)
    /// WARNING: This is irreversible and used for GDPR compliance
    async fn hard_delete_trace(&self, trace_id: &str) -> Result<(), Error>;

    /// Hard delete an observation (permanently removes from database)
    /// WARNING: This is irreversible and used for GDPR compliance
    async fn hard_delete_observation(&self, observation_id: &str) -> Result<(), Error>;

    /// Hard delete a score (permanently removes from database)
    /// WARNING: This is irreversible and used for GDPR compliance
    async fn hard_delete_score(&self, score_id: &str) -> Result<(), Error>;

    /// Hard delete a session (permanently removes from database)
    /// WARNING: This is irreversible and used for GDPR compliance
    async fn hard_delete_session(&self, session_id: &str) -> Result<(), Error>;

    /// Get traces that were soft-deleted before the cutoff time
    /// Used by retention policies to find candidates for hard deletion
    async fn get_deleted_traces(
        &self,
        deleted_before: chrono::DateTime<chrono::Utc>,
        limit: Option<i64>,
    ) -> Result<Vec<Trace>, Error>;

    /// Get observations that were soft-deleted before the cutoff time
    /// Used by retention policies to find candidates for hard deletion
    async fn get_deleted_observations(
        &self,
        deleted_before: chrono::DateTime<chrono::Utc>,
        limit: Option<i64>,
    ) -> Result<Vec<Observation>, Error>;

    /// Restore a soft-deleted trace
    async fn restore_trace(&self, trace_id: &str) -> Result<(), Error>;

    /// Restore a soft-deleted observation
    async fn restore_observation(&self, observation_id: &str) -> Result<(), Error>;

    // ============================================================================
    // Share Link Methods
    // ============================================================================

    /// Create a share link for a trace
    async fn create_share_link(&self, _share_link: &ShareLink) -> Result<(), Error> {
        Err(Error::NotSupported(
            "create_share_link not implemented".to_string(),
        ))
    }

    /// Get a share link by its ID
    async fn get_share_link(&self, link_id: &str) -> Result<Option<ShareLink>, Error> {
        let _ = link_id;
        Err(Error::NotSupported(
            "get_share_link not implemented".to_string(),
        ))
    }

    /// Get all share links for a trace
    async fn get_share_links_for_trace(&self, trace_id: &str) -> Result<Vec<ShareLink>, Error> {
        let _ = trace_id;
        Err(Error::NotSupported(
            "get_share_links_for_trace not implemented".to_string(),
        ))
    }

    /// Revoke (deactivate) a share link
    async fn revoke_share_link(&self, link_id: &str) -> Result<(), Error> {
        let _ = link_id;
        Err(Error::NotSupported(
            "revoke_share_link not implemented".to_string(),
        ))
    }

    /// Increment access count for a share link
    async fn record_share_link_access(&self, link_id: &str) -> Result<bool, Error> {
        let _ = link_id;
        Err(Error::NotSupported(
            "record_share_link_access not implemented".to_string(),
        ))
    }

    /// Delete expired share links
    async fn cleanup_expired_share_links(&self) -> Result<i64, Error> {
        Err(Error::NotSupported(
            "cleanup_expired_share_links not implemented".to_string(),
        ))
    }
}
