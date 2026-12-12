use super::clickhouse_impl::ClickHouseDatabase;
use super::duckdb_impl::DuckDBDatabase;
use super::hybrid_config::HybridStorageConfig;
use super::hybrid_impl::HybridStorage;
use super::mock_impl::MockDatabase;
use super::traits::Database;
use crate::error::Error;
use crate::models::{Observation, Score, Session, Trace};

pub enum Db {
    DuckDB(DuckDBDatabase),
    ClickHouse(ClickHouseDatabase),
    Hybrid(HybridStorage),
    Mock(MockDatabase),
}

impl Db {
    /// Open a database based on storage type and path
    pub async fn open(storage_type: &str, path: &str) -> Result<Self, Error> {
        match storage_type {
            "duckdb" => {
                let db = DuckDBDatabase::new(path)?;
                Ok(Db::DuckDB(db))
            }
            "clickhouse" => {
                let db = ClickHouseDatabase::new(path)?;
                // Initialize tables
                db.init().await?;
                Ok(Db::ClickHouse(db))
            }
            "hybrid" => {
                // Parse hybrid config from path (expects JSON or use defaults)
                let config = if path.starts_with('{') {
                    serde_json::from_str::<HybridStorageConfig>(path)
                        .map_err(|e| Error::Config(format!("Invalid hybrid config: {}", e)))?
                } else {
                    // Treat path as S3 bucket name
                    HybridStorageConfig::builder().bucket(path).build()
                };
                let db = HybridStorage::new(config).await?;
                db.init().await?;
                Ok(Db::Hybrid(db))
            }
            "mock" => {
                let db = MockDatabase::new();
                Ok(Db::Mock(db))
            }
            _ => Err(Error::General(format!(
                "Unsupported storage type: {}",
                storage_type
            ))),
        }
    }

    /// Open a hybrid storage with explicit configuration
    pub async fn open_hybrid(config: HybridStorageConfig) -> Result<Self, Error> {
        let db = HybridStorage::new(config).await?;
        db.init().await?;
        Ok(Db::Hybrid(db))
    }
}

#[async_trait::async_trait]
impl Database for Db {
    async fn store_trace(&self, trace: &Trace) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.store_trace(trace).await,
            Db::ClickHouse(db) => db.store_trace(trace).await,
            Db::Hybrid(db) => db.store_trace(trace).await,
            Db::Mock(db) => db.store_trace(trace).await,
        }
    }

    async fn store_observation(&self, observation: &Observation) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.store_observation(observation).await,
            Db::ClickHouse(db) => db.store_observation(observation).await,
            Db::Hybrid(db) => db.store_observation(observation).await,
            Db::Mock(db) => db.store_observation(observation).await,
        }
    }

    async fn store_score(&self, score: &Score) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.store_score(score).await,
            Db::ClickHouse(db) => db.store_score(score).await,
            Db::Hybrid(db) => db.store_score(score).await,
            Db::Mock(db) => db.store_score(score).await,
        }
    }

    async fn store_session(&self, session: &Session) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.store_session(session).await,
            Db::ClickHouse(db) => db.store_session(session).await,
            Db::Hybrid(db) => db.store_session(session).await,
            Db::Mock(db) => db.store_session(session).await,
        }
    }

    async fn get_traces(&self) -> Result<Vec<Trace>, Error> {
        match self {
            Db::DuckDB(db) => db.get_traces().await,
            Db::ClickHouse(db) => db.get_traces().await,
            Db::Hybrid(db) => db.get_traces().await,
            Db::Mock(db) => db.get_traces().await,
        }
    }

    async fn get_trace_by_id(&self, trace_id: &str) -> Result<Option<Trace>, Error> {
        match self {
            Db::DuckDB(db) => db.get_trace_by_id(trace_id).await,
            Db::ClickHouse(db) => db.get_trace_by_id(trace_id).await,
            Db::Hybrid(db) => db.get_trace_by_id(trace_id).await,
            Db::Mock(db) => db.get_trace_by_id(trace_id).await,
        }
    }

    async fn get_observations_by_trace_id(
        &self,
        trace_id: &str,
    ) -> Result<Vec<Observation>, Error> {
        match self {
            Db::DuckDB(db) => db.get_observations_by_trace_id(trace_id).await,
            Db::ClickHouse(db) => db.get_observations_by_trace_id(trace_id).await,
            Db::Hybrid(db) => db.get_observations_by_trace_id(trace_id).await,
            Db::Mock(db) => db.get_observations_by_trace_id(trace_id).await,
        }
    }

    async fn get_observation_by_id(
        &self,
        observation_id: &str,
    ) -> Result<Option<Observation>, Error> {
        match self {
            Db::DuckDB(db) => db.get_observation_by_id(observation_id).await,
            Db::ClickHouse(db) => db.get_observation_by_id(observation_id).await,
            Db::Hybrid(db) => db.get_observation_by_id(observation_id).await,
            Db::Mock(db) => db.get_observation_by_id(observation_id).await,
        }
    }

    async fn flush(&self) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.flush().await,
            Db::ClickHouse(db) => db.flush().await,
            Db::Hybrid(db) => db.flush().await,
            Db::Mock(db) => db.flush().await,
        }
    }

    async fn close(&self) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.close().await,
            Db::ClickHouse(db) => db.close().await,
            Db::Hybrid(db) => db.close().await,
            Db::Mock(db) => db.close().await,
        }
    }

    async fn update_trace(
        &self,
        id: &str,
        name: Option<String>,
        user_id: Option<String>,
        metadata: Option<serde_json::Value>,
        tags: Option<Vec<String>>,
        public: Option<bool>,
    ) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => {
                db.update_trace(id, name, user_id, metadata, tags, public)
                    .await
            }
            Db::ClickHouse(db) => {
                db.update_trace(id, name, user_id, metadata, tags, public)
                    .await
            }
            Db::Hybrid(db) => {
                db.update_trace(id, name, user_id, metadata, tags, public)
                    .await
            }
            Db::Mock(db) => {
                db.update_trace(id, name, user_id, metadata, tags, public)
                    .await
            }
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
        match self {
            Db::DuckDB(db) => {
                db.update_observation(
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
            Db::ClickHouse(db) => {
                db.update_observation(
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
            Db::Hybrid(db) => {
                db.update_observation(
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
            Db::Mock(db) => {
                db.update_observation(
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
        }
    }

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
        match self {
            Db::DuckDB(db) => {
                db.search_traces(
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
                .await
            }
            Db::ClickHouse(db) => {
                db.search_traces(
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
                .await
            }
            Db::Hybrid(db) => {
                db.search_traces(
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
                .await
            }
            Db::Mock(db) => {
                db.search_traces(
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
                .await
            }
        }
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
        match self {
            Db::DuckDB(db) => {
                db.search_observations(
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
                .await
            }
            Db::ClickHouse(db) => {
                db.search_observations(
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
                .await
            }
            Db::Hybrid(db) => {
                db.search_observations(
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
                .await
            }
            Db::Mock(db) => {
                db.search_observations(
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
                .await
            }
        }
    }

    // ============================================================================
    // Soft Delete Methods - Delegated to implementations
    // ============================================================================

    async fn soft_delete_trace(
        &self,
        trace_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.soft_delete_trace(trace_id, deleted_by, reason).await,
            Db::ClickHouse(db) => db.soft_delete_trace(trace_id, deleted_by, reason).await,
            Db::Hybrid(db) => db.soft_delete_trace(trace_id, deleted_by, reason).await,
            Db::Mock(db) => db.soft_delete_trace(trace_id, deleted_by, reason).await,
        }
    }

    async fn soft_delete_observation(
        &self,
        observation_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => {
                db.soft_delete_observation(observation_id, deleted_by, reason)
                    .await
            }
            Db::ClickHouse(db) => {
                db.soft_delete_observation(observation_id, deleted_by, reason)
                    .await
            }
            Db::Hybrid(db) => {
                db.soft_delete_observation(observation_id, deleted_by, reason)
                    .await
            }
            Db::Mock(db) => {
                db.soft_delete_observation(observation_id, deleted_by, reason)
                    .await
            }
        }
    }

    async fn soft_delete_score(
        &self,
        score_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.soft_delete_score(score_id, deleted_by, reason).await,
            Db::ClickHouse(db) => db.soft_delete_score(score_id, deleted_by, reason).await,
            Db::Hybrid(db) => db.soft_delete_score(score_id, deleted_by, reason).await,
            Db::Mock(db) => db.soft_delete_score(score_id, deleted_by, reason).await,
        }
    }

    async fn soft_delete_session(
        &self,
        session_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.soft_delete_session(session_id, deleted_by, reason).await,
            Db::ClickHouse(db) => db.soft_delete_session(session_id, deleted_by, reason).await,
            Db::Hybrid(db) => db.soft_delete_session(session_id, deleted_by, reason).await,
            Db::Mock(db) => db.soft_delete_session(session_id, deleted_by, reason).await,
        }
    }

    async fn hard_delete_trace(&self, trace_id: &str) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.hard_delete_trace(trace_id).await,
            Db::ClickHouse(db) => db.hard_delete_trace(trace_id).await,
            Db::Hybrid(db) => db.hard_delete_trace(trace_id).await,
            Db::Mock(db) => db.hard_delete_trace(trace_id).await,
        }
    }

    async fn hard_delete_observation(&self, observation_id: &str) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.hard_delete_observation(observation_id).await,
            Db::ClickHouse(db) => db.hard_delete_observation(observation_id).await,
            Db::Hybrid(db) => db.hard_delete_observation(observation_id).await,
            Db::Mock(db) => db.hard_delete_observation(observation_id).await,
        }
    }

    async fn hard_delete_score(&self, score_id: &str) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.hard_delete_score(score_id).await,
            Db::ClickHouse(db) => db.hard_delete_score(score_id).await,
            Db::Hybrid(db) => db.hard_delete_score(score_id).await,
            Db::Mock(db) => db.hard_delete_score(score_id).await,
        }
    }

    async fn hard_delete_session(&self, session_id: &str) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.hard_delete_session(session_id).await,
            Db::ClickHouse(db) => db.hard_delete_session(session_id).await,
            Db::Hybrid(db) => db.hard_delete_session(session_id).await,
            Db::Mock(db) => db.hard_delete_session(session_id).await,
        }
    }

    async fn get_deleted_traces(
        &self,
        deleted_before: chrono::DateTime<chrono::Utc>,
        limit: Option<i64>,
    ) -> Result<Vec<Trace>, Error> {
        match self {
            Db::DuckDB(db) => db.get_deleted_traces(deleted_before, limit).await,
            Db::ClickHouse(db) => db.get_deleted_traces(deleted_before, limit).await,
            Db::Hybrid(db) => db.get_deleted_traces(deleted_before, limit).await,
            Db::Mock(db) => db.get_deleted_traces(deleted_before, limit).await,
        }
    }

    async fn get_deleted_observations(
        &self,
        deleted_before: chrono::DateTime<chrono::Utc>,
        limit: Option<i64>,
    ) -> Result<Vec<Observation>, Error> {
        match self {
            Db::DuckDB(db) => db.get_deleted_observations(deleted_before, limit).await,
            Db::ClickHouse(db) => db.get_deleted_observations(deleted_before, limit).await,
            Db::Hybrid(db) => db.get_deleted_observations(deleted_before, limit).await,
            Db::Mock(db) => db.get_deleted_observations(deleted_before, limit).await,
        }
    }

    async fn restore_trace(&self, trace_id: &str) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.restore_trace(trace_id).await,
            Db::ClickHouse(db) => db.restore_trace(trace_id).await,
            Db::Hybrid(db) => db.restore_trace(trace_id).await,
            Db::Mock(db) => db.restore_trace(trace_id).await,
        }
    }

    async fn restore_observation(&self, observation_id: &str) -> Result<(), Error> {
        match self {
            Db::DuckDB(db) => db.restore_observation(observation_id).await,
            Db::ClickHouse(db) => db.restore_observation(observation_id).await,
            Db::Hybrid(db) => db.restore_observation(observation_id).await,
            Db::Mock(db) => db.restore_observation(observation_id).await,
        }
    }
}
