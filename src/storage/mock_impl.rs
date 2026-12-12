//! Mock database implementation for testing

use crate::error::Error;
use crate::models::{Observation, Score, Session, Trace};
use crate::storage::traits::Database;
use async_trait::async_trait;

// Mock database for testing
pub struct MockDatabase;

impl Default for MockDatabase {
    fn default() -> Self {
        Self::new()
    }
}

impl MockDatabase {
    pub fn new() -> Self {
        Self {}
    }
}

#[async_trait]
impl Database for MockDatabase {
    async fn store_trace(&self, _trace: &Trace) -> Result<(), Error> {
        // Simulate storing a trace
        println!("Storing trace");
        Ok(())
    }

    async fn store_observation(&self, _observation: &Observation) -> Result<(), Error> {
        // Simulate storing an observation
        println!("Storing observation");
        Ok(())
    }

    async fn store_score(&self, _score: &Score) -> Result<(), Error> {
        // Simulate storing a score
        println!("Storing score");
        Ok(())
    }

    async fn store_session(&self, _session: &Session) -> Result<(), Error> {
        // Simulate storing a session
        println!("Storing session");
        Ok(())
    }

    async fn update_trace(
        &self,
        _id: &str,
        _name: Option<String>,
        _user_id: Option<String>,
        _metadata: Option<serde_json::Value>,
        _tags: Option<Vec<String>>,
        _public: Option<bool>,
    ) -> Result<(), Error> {
        // Simulate updating a trace
        println!("Updating trace");
        Ok(())
    }

    async fn update_observation(
        &self,
        _id: &str,
        _end_time: Option<chrono::DateTime<chrono::Utc>>,
        _output: Option<serde_json::Value>,
        _metadata: Option<serde_json::Value>,
        _status_message: Option<String>,
        _usage_details: Option<serde_json::Value>,
        _cost_details: Option<serde_json::Value>,
        _latency: Option<f64>,
        _time_to_first_token: Option<f64>,
    ) -> Result<(), Error> {
        // Simulate updating an observation
        println!("Updating observation");
        Ok(())
    }

    async fn flush(&self) -> Result<(), Error> {
        // Simulate flushing
        println!("Flushing database");
        Ok(())
    }

    async fn close(&self) -> Result<(), Error> {
        // Simulate closing
        println!("Closing database");
        Ok(())
    }

    async fn get_traces(&self) -> Result<Vec<Trace>, Error> {
        Ok(vec![])
    }

    async fn get_trace_by_id(&self, _trace_id: &str) -> Result<Option<Trace>, Error> {
        Ok(None)
    }

    async fn get_observations_by_trace_id(
        &self,
        _trace_id: &str,
    ) -> Result<Vec<Observation>, Error> {
        Ok(vec![])
    }

    async fn get_observation_by_id(
        &self,
        _observation_id: &str,
    ) -> Result<Option<Observation>, Error> {
        Ok(None)
    }

    async fn search_traces(
        &self,
        _error: Option<bool>,
        _min_cost: Option<f64>,
        _max_cost: Option<f64>,
        _tags: Option<Vec<String>>,
        _environment: Option<String>,
        _user_id: Option<String>,
        _session_id: Option<String>,
        _start_time: Option<chrono::DateTime<chrono::Utc>>,
        _end_time: Option<chrono::DateTime<chrono::Utc>>,
        _limit: Option<i64>,
    ) -> Result<Vec<Trace>, Error> {
        Ok(vec![])
    }

    async fn search_observations(
        &self,
        _trace_id: Option<String>,
        _error: Option<bool>,
        _min_cost: Option<f64>,
        _max_cost: Option<f64>,
        _min_latency: Option<f64>,
        _max_latency: Option<f64>,
        _model: Option<String>,
        _observation_type: Option<String>,
        _environment: Option<String>,
        _start_time: Option<chrono::DateTime<chrono::Utc>>,
        _end_time: Option<chrono::DateTime<chrono::Utc>>,
        _limit: Option<i64>,
    ) -> Result<Vec<Observation>, Error> {
        Ok(vec![])
    }

    // ============================================================================
    // Soft Delete Stub Implementations
    // ============================================================================

    async fn soft_delete_trace(
        &self,
        _trace_id: &str,
        _deleted_by: &str,
        _reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        Ok(())
    }

    async fn soft_delete_observation(
        &self,
        _observation_id: &str,
        _deleted_by: &str,
        _reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        Ok(())
    }

    async fn soft_delete_score(
        &self,
        _score_id: &str,
        _deleted_by: &str,
        _reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        Ok(())
    }

    async fn soft_delete_session(
        &self,
        _session_id: &str,
        _deleted_by: &str,
        _reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        Ok(())
    }

    async fn hard_delete_trace(&self, _trace_id: &str) -> Result<(), Error> {
        Ok(())
    }

    async fn hard_delete_observation(&self, _observation_id: &str) -> Result<(), Error> {
        Ok(())
    }

    async fn hard_delete_score(&self, _score_id: &str) -> Result<(), Error> {
        Ok(())
    }

    async fn hard_delete_session(&self, _session_id: &str) -> Result<(), Error> {
        Ok(())
    }

    async fn get_deleted_traces(
        &self,
        _deleted_before: chrono::DateTime<chrono::Utc>,
        _limit: Option<i64>,
    ) -> Result<Vec<Trace>, Error> {
        Ok(vec![])
    }

    async fn get_deleted_observations(
        &self,
        _deleted_before: chrono::DateTime<chrono::Utc>,
        _limit: Option<i64>,
    ) -> Result<Vec<Observation>, Error> {
        Ok(vec![])
    }

    async fn restore_trace(&self, _trace_id: &str) -> Result<(), Error> {
        Ok(())
    }

    async fn restore_observation(&self, _observation_id: &str) -> Result<(), Error> {
        Ok(())
    }
}
