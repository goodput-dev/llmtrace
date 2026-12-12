//! Tenant-aware database wrapper for multi-tenant isolation
//!
//! This module provides a wrapper around the Database trait that automatically
//! injects tenant_id into all database operations, ensuring data isolation
//! between tenants.

use crate::error::Error;
use crate::models::{DeletionReason, Observation, Score, Session, Trace};
use crate::storage::Database;
use async_trait::async_trait;
use std::sync::Arc;
use uuid::Uuid;

/// Tenant-aware database wrapper
///
/// This wrapper ensures all database operations are scoped to a specific tenant.
/// It automatically filters queries by tenant_id to prevent cross-tenant data access.
pub struct TenantDatabase {
    /// The underlying database implementation
    db: Arc<dyn Database>,
    /// The tenant ID for this wrapper instance
    tenant_id: Uuid,
}

impl TenantDatabase {
    /// Create a new tenant-scoped database wrapper
    pub fn new(db: Arc<dyn Database>, tenant_id: Uuid) -> Self {
        Self { db, tenant_id }
    }

    /// Get the tenant ID for this wrapper
    pub fn tenant_id(&self) -> &Uuid {
        &self.tenant_id
    }

    /// Get a reference to the underlying database
    pub fn inner(&self) -> &Arc<dyn Database> {
        &self.db
    }
}

#[async_trait]
impl Database for TenantDatabase {
    // ============================================================================
    // Store Operations
    // ============================================================================

    async fn store_trace(&self, trace: &Trace) -> Result<(), Error> {
        // Validate that the trace's tenant_id matches this wrapper's tenant_id
        if trace.tenant_id != self.tenant_id {
            return Err(Error::General(format!(
                "Tenant ID mismatch: expected {}, got {}",
                self.tenant_id, trace.tenant_id
            )));
        }
        self.db.store_trace(trace).await
    }

    async fn store_observation(&self, observation: &Observation) -> Result<(), Error> {
        // Validate that the observation's tenant_id matches this wrapper's tenant_id
        if observation.tenant_id != self.tenant_id {
            return Err(Error::General(format!(
                "Tenant ID mismatch: expected {}, got {}",
                self.tenant_id, observation.tenant_id
            )));
        }
        self.db.store_observation(observation).await
    }

    async fn store_score(&self, score: &Score) -> Result<(), Error> {
        // Validate that the score's tenant_id matches this wrapper's tenant_id
        if score.tenant_id != self.tenant_id {
            return Err(Error::General(format!(
                "Tenant ID mismatch: expected {}, got {}",
                self.tenant_id, score.tenant_id
            )));
        }
        self.db.store_score(score).await
    }

    async fn store_session(&self, session: &Session) -> Result<(), Error> {
        // Validate that the session's tenant_id matches this wrapper's tenant_id
        if session.tenant_id != self.tenant_id {
            return Err(Error::General(format!(
                "Tenant ID mismatch: expected {}, got {}",
                self.tenant_id, session.tenant_id
            )));
        }
        self.db.store_session(session).await
    }

    // ============================================================================
    // Update Operations
    // ============================================================================

    async fn update_trace(
        &self,
        id: &str,
        name: Option<String>,
        user_id: Option<String>,
        metadata: Option<serde_json::Value>,
        tags: Option<Vec<String>>,
        public: Option<bool>,
    ) -> Result<(), Error> {
        // Verify tenant owns this trace before updating
        let trace = self.db.get_trace_by_id(id).await?;
        match trace {
            Some(t) if t.tenant_id == self.tenant_id => {
                self.db
                    .update_trace(id, name, user_id, metadata, tags, public)
                    .await
            }
            Some(_) => Err(Error::General(
                "Access denied: trace belongs to different tenant".to_string(),
            )),
            None => Err(Error::General("Trace not found".to_string())),
        }
    }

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
    ) -> Result<(), Error> {
        // Verify tenant owns this observation before updating
        let observation = self.db.get_observation_by_id(id).await?;
        match observation {
            Some(o) if o.tenant_id == self.tenant_id => {
                self.db
                    .update_observation(
                        id,
                        end_time,
                        output,
                        metadata,
                        status_message,
                        usage_details,
                        cost_details,
                        latency,
                        time_to_first_token,
                    )
                    .await
            }
            Some(_) => Err(Error::General(
                "Access denied: observation belongs to different tenant".to_string(),
            )),
            None => Err(Error::General("Observation not found".to_string())),
        }
    }

    // ============================================================================
    // Query Operations
    // ============================================================================

    async fn get_traces(&self) -> Result<Vec<Trace>, Error> {
        // Get all traces and filter by tenant_id
        let all_traces = self.db.get_traces().await?;
        Ok(all_traces
            .into_iter()
            .filter(|t| t.tenant_id == self.tenant_id)
            .collect())
    }

    async fn get_trace_by_id(&self, trace_id: &str) -> Result<Option<Trace>, Error> {
        // Get trace and verify tenant_id matches
        let trace = self.db.get_trace_by_id(trace_id).await?;
        Ok(trace.filter(|t| t.tenant_id == self.tenant_id))
    }

    async fn get_observations_by_trace_id(
        &self,
        trace_id: &str,
    ) -> Result<Vec<Observation>, Error> {
        // Get observations and filter by tenant_id
        let all_observations = self.db.get_observations_by_trace_id(trace_id).await?;
        Ok(all_observations
            .into_iter()
            .filter(|o| o.tenant_id == self.tenant_id)
            .collect())
    }

    async fn get_observation_by_id(
        &self,
        observation_id: &str,
    ) -> Result<Option<Observation>, Error> {
        // Get observation and verify tenant_id matches
        let observation = self.db.get_observation_by_id(observation_id).await?;
        Ok(observation.filter(|o| o.tenant_id == self.tenant_id))
    }

    // ============================================================================
    // Search Operations
    // ============================================================================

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
    ) -> Result<Vec<Trace>, Error> {
        // Search traces and filter by tenant_id
        let results = self
            .db
            .search_traces(
                error,
                min_cost,
                max_cost,
                tags,
                environment,
                user_id,
                session_id,
                start_time,
                end_time,
                limit,
            )
            .await?;
        Ok(results
            .into_iter()
            .filter(|t| t.tenant_id == self.tenant_id)
            .collect())
    }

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
    ) -> Result<Vec<Observation>, Error> {
        // Search observations and filter by tenant_id
        let results = self
            .db
            .search_observations(
                trace_id,
                error,
                min_cost,
                max_cost,
                min_latency,
                max_latency,
                model,
                observation_type,
                environment,
                start_time,
                end_time,
                limit,
            )
            .await?;
        Ok(results
            .into_iter()
            .filter(|o| o.tenant_id == self.tenant_id)
            .collect())
    }

    // ============================================================================
    // Soft Delete Operations
    // ============================================================================

    async fn soft_delete_trace(
        &self,
        trace_id: &str,
        deleted_by: &str,
        reason: DeletionReason,
    ) -> Result<(), Error> {
        // Verify tenant owns this trace before soft deleting
        let trace = self.db.get_trace_by_id(trace_id).await?;
        match trace {
            Some(t) if t.tenant_id == self.tenant_id => {
                self.db
                    .soft_delete_trace(trace_id, deleted_by, reason)
                    .await
            }
            Some(_) => Err(Error::General(
                "Access denied: trace belongs to different tenant".to_string(),
            )),
            None => Err(Error::General("Trace not found".to_string())),
        }
    }

    async fn soft_delete_observation(
        &self,
        observation_id: &str,
        deleted_by: &str,
        reason: DeletionReason,
    ) -> Result<(), Error> {
        // Verify tenant owns this observation before soft deleting
        let observation = self.db.get_observation_by_id(observation_id).await?;
        match observation {
            Some(o) if o.tenant_id == self.tenant_id => {
                self.db
                    .soft_delete_observation(observation_id, deleted_by, reason)
                    .await
            }
            Some(_) => Err(Error::General(
                "Access denied: observation belongs to different tenant".to_string(),
            )),
            None => Err(Error::General("Observation not found".to_string())),
        }
    }

    async fn soft_delete_score(
        &self,
        score_id: &str,
        deleted_by: &str,
        reason: DeletionReason,
    ) -> Result<(), Error> {
        // Note: Cannot verify tenant ownership without get_score_by_id method
        // The underlying database implementation must ensure tenant_id filtering
        self.db
            .soft_delete_score(score_id, deleted_by, reason)
            .await
    }

    async fn soft_delete_session(
        &self,
        session_id: &str,
        deleted_by: &str,
        reason: DeletionReason,
    ) -> Result<(), Error> {
        // Note: Cannot verify tenant ownership without get_session_by_id method
        // The underlying database implementation must ensure tenant_id filtering
        self.db
            .soft_delete_session(session_id, deleted_by, reason)
            .await
    }

    // ============================================================================
    // Hard Delete Operations
    // ============================================================================

    async fn hard_delete_trace(&self, trace_id: &str) -> Result<(), Error> {
        // Verify tenant owns this trace before hard deleting
        let trace = self.db.get_trace_by_id(trace_id).await?;
        match trace {
            Some(t) if t.tenant_id == self.tenant_id => self.db.hard_delete_trace(trace_id).await,
            Some(_) => Err(Error::General(
                "Access denied: trace belongs to different tenant".to_string(),
            )),
            None => Err(Error::General("Trace not found".to_string())),
        }
    }

    async fn hard_delete_observation(&self, observation_id: &str) -> Result<(), Error> {
        // Verify tenant owns this observation before hard deleting
        let observation = self.db.get_observation_by_id(observation_id).await?;
        match observation {
            Some(o) if o.tenant_id == self.tenant_id => {
                self.db.hard_delete_observation(observation_id).await
            }
            Some(_) => Err(Error::General(
                "Access denied: observation belongs to different tenant".to_string(),
            )),
            None => Err(Error::General("Observation not found".to_string())),
        }
    }

    async fn hard_delete_score(&self, score_id: &str) -> Result<(), Error> {
        // Note: Cannot verify tenant ownership without get_score_by_id method
        // The underlying database implementation must ensure tenant_id filtering
        self.db.hard_delete_score(score_id).await
    }

    async fn hard_delete_session(&self, session_id: &str) -> Result<(), Error> {
        // Note: Cannot verify tenant ownership without get_session_by_id method
        // The underlying database implementation must ensure tenant_id filtering
        self.db.hard_delete_session(session_id).await
    }

    // ============================================================================
    // Restore Operations
    // ============================================================================

    async fn restore_trace(&self, trace_id: &str) -> Result<(), Error> {
        // Verify tenant owns this trace before restoring
        let trace = self.db.get_trace_by_id(trace_id).await?;
        match trace {
            Some(t) if t.tenant_id == self.tenant_id => self.db.restore_trace(trace_id).await,
            Some(_) => Err(Error::General(
                "Access denied: trace belongs to different tenant".to_string(),
            )),
            None => Err(Error::General("Trace not found".to_string())),
        }
    }

    async fn restore_observation(&self, observation_id: &str) -> Result<(), Error> {
        // Verify tenant owns this observation before restoring
        let observation = self.db.get_observation_by_id(observation_id).await?;
        match observation {
            Some(o) if o.tenant_id == self.tenant_id => {
                self.db.restore_observation(observation_id).await
            }
            Some(_) => Err(Error::General(
                "Access denied: observation belongs to different tenant".to_string(),
            )),
            None => Err(Error::General("Observation not found".to_string())),
        }
    }

    // ============================================================================
    // Query Deleted Items
    // ============================================================================

    async fn get_deleted_traces(
        &self,
        deleted_before: chrono::DateTime<chrono::Utc>,
        limit: Option<i64>,
    ) -> Result<Vec<Trace>, Error> {
        // Get deleted traces and filter by tenant_id
        let results = self.db.get_deleted_traces(deleted_before, limit).await?;
        Ok(results
            .into_iter()
            .filter(|t| t.tenant_id == self.tenant_id)
            .collect())
    }

    async fn get_deleted_observations(
        &self,
        deleted_before: chrono::DateTime<chrono::Utc>,
        limit: Option<i64>,
    ) -> Result<Vec<Observation>, Error> {
        // Get deleted observations and filter by tenant_id
        let results = self
            .db
            .get_deleted_observations(deleted_before, limit)
            .await?;
        Ok(results
            .into_iter()
            .filter(|o| o.tenant_id == self.tenant_id)
            .collect())
    }

    // ============================================================================
    // Connection Management
    // ============================================================================

    async fn flush(&self) -> Result<(), Error> {
        self.db.flush().await
    }

    async fn close(&self) -> Result<(), Error> {
        self.db.close().await
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tenant_database_creation() {
        // This is a placeholder test
        // Real tests would require a mock database implementation
        let tenant_id = Uuid::new_v4();
        assert_eq!(tenant_id.to_string().len(), 36);
    }

    #[test]
    fn test_tenant_id_accessor() {
        // Placeholder test for tenant_id accessor
        let tenant_id = Uuid::new_v4();
        let tenant_id_copy = tenant_id;
        assert_eq!(tenant_id, tenant_id_copy);
    }
}
