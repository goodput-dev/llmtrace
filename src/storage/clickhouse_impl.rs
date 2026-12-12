//! ClickHouse implementation for LLMTrace

use crate::error::Error;
use crate::models::{Observation, Score, Session, Trace, DEFAULT_ADMIN_TENANT_ID};
use crate::storage::traits::Database;
use async_trait::async_trait;
use clickhouse::{Client, Row};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;

/// ClickHouse database implementation
pub struct ClickHouseDatabase {
    /// ClickHouse client
    client: Arc<Mutex<Client>>,
}

#[derive(Row, Serialize, Deserialize, Debug, Clone)]
struct ClickHouseTrace {
    id: String,
    tenant_id: String,
    name: String,
    timestamp: String,
    environment: String,
    tags: String,
    bookmarked: u8,
    public: u8,
    release: String,
    version: String,
    input: String,
    output: String,
    metadata: String,
    created_at: String,
    updated_at: String,
    session_id: String,
    user_id: String,
    project_id: String,
    deleted_at: Option<String>,
    deleted_by: Option<String>,
    deletion_reason: Option<String>,
}

#[derive(Row, Serialize, Deserialize, Debug, Clone)]
struct ClickHouseObservation {
    id: String,
    tenant_id: String,
    trace_id: String,
    project_id: String,
    environment: String,
    observation_type: String,
    start_time: String,
    end_time: String,
    name: String,
    metadata: String,
    parent_observation_id: String,
    replay_source_id: String,
    level: String,
    status_message: String,
    version: String,
    created_at: String,
    updated_at: String,
    model: String,
    internal_model_id: String,
    model_parameters: String,
    input: String,
    output: String,
    completion_start_time: String,
    prompt_id: String,
    prompt_name: String,
    prompt_version: i32,
    latency: f64,
    time_to_first_token: f64,
    usage_details: String,
    cost_details: String,
    provided_cost_details: String,
    input_cost: f64,
    output_cost: f64,
    total_cost: f64,
    input_usage: i64,
    output_usage: i64,
    total_usage: i64,
    deleted_at: Option<String>,
    deleted_by: Option<String>,
    deletion_reason: Option<String>,
}

#[derive(Row, Serialize, Deserialize, Debug, Clone)]
struct ClickHouseScore {
    id: String,
    tenant_id: String,
    timestamp: String,
    project_id: String,
    environment: String,
    name: String,
    value: f64,
    source: String,
    author_user_id: String,
    comment: String,
    trace_id: String,
    session_id: String,
    dataset_run_id: String,
    metadata: String,
    observation_id: String,
    config_id: String,
    string_value: String,
    queue_id: String,
    created_at: String,
    updated_at: String,
    data_type: String,
    deleted_at: Option<String>,
    deleted_by: Option<String>,
    deletion_reason: Option<String>,
}

#[derive(Row, Serialize, Deserialize, Debug, Clone)]
struct ClickHouseSession {
    id: String,
    tenant_id: String,
    created_at: String,
    updated_at: String,
    project_id: String,
    bookmarked: u8,
    public: u8,
    environment: String,
    deleted_at: Option<String>,
    deleted_by: Option<String>,
    deletion_reason: Option<String>,
}

/// Escape a string for safe use in ClickHouse SQL queries.
/// This handles single quotes, backslashes, and null bytes.
fn escape_clickhouse_string(s: &str) -> String {
    let mut result = String::with_capacity(s.len() + 10);
    for c in s.chars() {
        match c {
            '\'' => result.push_str("\\'"),
            '\\' => result.push_str("\\\\"),
            '\0' => {} // Skip null bytes
            _ => result.push(c),
        }
    }
    result
}

impl ClickHouseDatabase {
    /// Create a new ClickHouse database
    pub fn new(url: &str) -> Result<Self, Error> {
        let client = Client::default().with_url(url);
        let database = Self {
            client: Arc::new(Mutex::new(client)),
        };

        Ok(database)
    }

    /// Initialize the database tables (to be called after creation)
    pub async fn init(&self) -> Result<(), Error> {
        self.create_tables_if_not_exist().await
    }

    async fn create_tables_if_not_exist(&self) -> Result<(), Error> {
        let client = self.client.lock().await;

        client
            .query(
                "
                CREATE TABLE IF NOT EXISTS traces (
                    id String,
                    tenant_id String,
                    name String,
                    timestamp String,
                    environment String,
                    tags String,
                    bookmarked UInt8,
                    public UInt8,
                    release String,
                    version String,
                    input String,
                    output String,
                    metadata String,
                    created_at String,
                    updated_at String,
                    session_id String,
                    user_id String,
                    project_id String,
                    deleted_at Nullable(String),
                    deleted_by Nullable(String),
                    deletion_reason Nullable(String),
                    INDEX idx_tenant_id tenant_id TYPE minmax GRANULARITY 4
                ) ENGINE = MergeTree()
                ORDER BY (project_id, timestamp)
            ",
            )
            .execute()
            .await?;

        client
            .query(
                "
                CREATE TABLE IF NOT EXISTS observations (
                    id String,
                    tenant_id String,
                    trace_id String,
                    project_id String,
                    environment String,
                    observation_type String,
                    start_time String,
                    end_time String,
                    name String,
                    metadata String,
                    parent_observation_id String,
                    level String,
                    status_message String,
                    version String,
                    created_at String,
                    updated_at String,
                    model String,
                    internal_model_id String,
                    model_parameters String,
                    input String,
                    output String,
                    completion_start_time String,
                    prompt_id String,
                    prompt_name String,
                    prompt_version Int32,
                    latency Float64,
                    time_to_first_token Float64,
                    usage_details String,
                    cost_details String,
                    provided_cost_details String,
                    input_cost Float64,
                    output_cost Float64,
                    total_cost Float64,
                    input_usage Int64,
                    output_usage Int64,
                    total_usage Int64,
                    deleted_at Nullable(String),
                    deleted_by Nullable(String),
                    deletion_reason Nullable(String),
                    INDEX idx_tenant_id tenant_id TYPE minmax GRANULARITY 4
                ) ENGINE = MergeTree()
                ORDER BY (project_id, trace_id, start_time)
            ",
            )
            .execute()
            .await?;

        client
            .query(
                "
                CREATE TABLE IF NOT EXISTS scores (
                    id String,
                    tenant_id String,
                    timestamp String,
                    project_id String,
                    environment String,
                    name String,
                    value Float64,
                    source String,
                    author_user_id String,
                    comment String,
                    trace_id String,
                    session_id String,
                    dataset_run_id String,
                    metadata String,
                    observation_id String,
                    config_id String,
                    string_value String,
                    queue_id String,
                    created_at String,
                    updated_at String,
                    data_type String,
                    deleted_at Nullable(String),
                    deleted_by Nullable(String),
                    deletion_reason Nullable(String),
                    INDEX idx_tenant_id tenant_id TYPE minmax GRANULARITY 4
                ) ENGINE = MergeTree()
                ORDER BY (project_id, timestamp)
            ",
            )
            .execute()
            .await?;

        client
            .query(
                "
                CREATE TABLE IF NOT EXISTS sessions (
                    id String,
                    tenant_id String,
                    created_at String,
                    updated_at String,
                    project_id String,
                    bookmarked UInt8,
                    public UInt8,
                    environment String,
                    deleted_at Nullable(String),
                    deleted_by Nullable(String),
                    deletion_reason Nullable(String),
                    INDEX idx_tenant_id tenant_id TYPE minmax GRANULARITY 4
                ) ENGINE = MergeTree()
                ORDER BY (project_id, created_at)
            ",
            )
            .execute()
            .await?;

        Ok(())
    }
}

#[async_trait]
impl Database for ClickHouseDatabase {
    /// Store a trace
    async fn store_trace(&self, trace: &Trace) -> Result<(), Error> {
        let client = self.client.lock().await;

        let clickhouse_trace = ClickHouseTrace {
            id: trace.id.clone(),
            tenant_id: trace.tenant_id.to_string(),
            name: trace.name.clone().unwrap_or_default(),
            timestamp: trace.timestamp.map(|t| t.to_rfc3339()).unwrap_or_default(),
            environment: trace.environment.clone().unwrap_or_default(),
            tags: serde_json::to_string(&trace.tags.clone().unwrap_or_default())
                .unwrap_or_default(),
            bookmarked: if trace.bookmarked.unwrap_or(false) {
                1
            } else {
                0
            },
            public: if trace.public.unwrap_or(false) { 1 } else { 0 },
            release: trace.release.clone().unwrap_or_default(),
            version: trace.version.clone().unwrap_or_default(),
            input: serde_json::to_string(&trace.input).unwrap_or_default(),
            output: serde_json::to_string(&trace.output).unwrap_or_default(),
            metadata: serde_json::to_string(&trace.metadata.clone().unwrap_or_default())
                .unwrap_or_default(),
            created_at: trace.created_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
            updated_at: trace.updated_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
            session_id: trace.session_id.clone().unwrap_or_default(),
            user_id: trace.user_id.clone().unwrap_or_default(),
            project_id: trace.project_id.clone().unwrap_or_default(),
            deleted_at: trace.deleted_at.map(|t| t.to_rfc3339()),
            deleted_by: trace.deleted_by.clone(),
            deletion_reason: trace
                .deletion_reason
                .as_ref()
                .map(crate::storage::soft_delete::deletion_reason_to_string),
        };

        // Use the Inserter API for safe, parameterized inserts
        let mut inserter = client.inserter("traces")?;
        inserter
            .write(&clickhouse_trace)
            .await
            .map_err(|e| Error::General(format!("ClickHouse write error: {}", e)))?;
        inserter.end().await?;

        Ok(())
    }

    /// Store an observation
    async fn store_observation(&self, observation: &Observation) -> Result<(), Error> {
        let client = self.client.lock().await;

        let clickhouse_observation = ClickHouseObservation {
            id: observation.id.clone(),
            tenant_id: observation.tenant_id.to_string(),
            trace_id: observation.trace_id.clone().unwrap_or_default(),
            project_id: observation.project_id.clone(),
            environment: observation.environment.clone(),
            observation_type: format!("{:?}", observation.observation_type),
            start_time: format!("{}", observation.start_time.timestamp()),
            end_time: observation
                .end_time
                .map(|t| format!("{}", t.timestamp()))
                .unwrap_or_default(),
            name: observation.name.clone().unwrap_or_default(),
            metadata: serde_json::to_string(&observation.metadata).unwrap_or_default(),
            parent_observation_id: observation
                .parent_observation_id
                .clone()
                .unwrap_or_default(),
            replay_source_id: observation.replay_source_id.clone().unwrap_or_default(),
            level: format!("{:?}", observation.level),
            status_message: observation.status_message.clone().unwrap_or_default(),
            version: observation.version.clone().unwrap_or_default(),
            created_at: format!("{}", observation.created_at.timestamp()),
            updated_at: format!("{}", observation.updated_at.timestamp()),
            model: observation.model.clone().unwrap_or_default(),
            internal_model_id: observation.internal_model_id.clone().unwrap_or_default(),
            model_parameters: serde_json::to_string(&observation.model_parameters)
                .unwrap_or_default(),
            input: serde_json::to_string(&observation.input).unwrap_or_default(),
            output: serde_json::to_string(&observation.output).unwrap_or_default(),
            completion_start_time: observation
                .completion_start_time
                .map(|t| format!("{}", t.timestamp()))
                .unwrap_or_default(),
            prompt_id: observation.prompt_id.clone().unwrap_or_default(),
            prompt_name: observation.prompt_name.clone().unwrap_or_default(),
            prompt_version: observation.prompt_version.unwrap_or_default(),
            latency: observation.latency.unwrap_or_default(),
            time_to_first_token: observation.time_to_first_token.unwrap_or_default(),
            usage_details: serde_json::to_string(&observation.usage_details).unwrap_or_default(),
            cost_details: serde_json::to_string(&observation.cost_details).unwrap_or_default(),
            provided_cost_details: serde_json::to_string(&observation.provided_cost_details)
                .unwrap_or_default(),
            input_cost: observation.input_cost.unwrap_or_default(),
            output_cost: observation.output_cost.unwrap_or_default(),
            total_cost: observation.total_cost.unwrap_or_default(),
            input_usage: observation.input_usage,
            output_usage: observation.output_usage,
            total_usage: observation.total_usage,
            deleted_at: observation.deleted_at.map(|t| t.to_rfc3339()),
            deleted_by: observation.deleted_by.clone(),
            deletion_reason: observation
                .deletion_reason
                .as_ref()
                .map(crate::storage::soft_delete::deletion_reason_to_string),
        };

        // Use the Inserter API for safe, parameterized inserts
        let mut inserter = client.inserter("observations")?;
        inserter
            .write(&clickhouse_observation)
            .await
            .map_err(|e| Error::General(format!("ClickHouse write error: {}", e)))?;
        inserter.end().await?;
        Ok(())
    }

    /// Store a score
    async fn store_score(&self, score: &Score) -> Result<(), Error> {
        let client = self.client.lock().await;

        let clickhouse_score = ClickHouseScore {
            id: score.id.clone(),
            tenant_id: score.tenant_id.to_string(),
            timestamp: format!("{}", score.timestamp.timestamp()),
            project_id: score.project_id.clone(),
            environment: score.environment.clone(),
            name: score.name.clone(),
            value: score.value.unwrap_or_default(),
            source: format!("{:?}", score.source),
            author_user_id: score.author_user_id.clone().unwrap_or_default(),
            comment: score.comment.clone().unwrap_or_default(),
            trace_id: score.trace_id.clone().unwrap_or_default(),
            session_id: score.session_id.clone().unwrap_or_default(),
            dataset_run_id: score.dataset_run_id.clone().unwrap_or_default(),
            metadata: serde_json::to_string(&score.metadata).unwrap_or_default(),
            observation_id: score.observation_id.clone().unwrap_or_default(),
            config_id: score.config_id.clone().unwrap_or_default(),
            string_value: score.string_value.clone().unwrap_or_default(),
            queue_id: score.queue_id.clone().unwrap_or_default(),
            created_at: format!("{}", score.created_at.timestamp()),
            updated_at: format!("{}", score.updated_at.timestamp()),
            data_type: format!("{:?}", score.data_type),
            deleted_at: score.deleted_at.map(|t| t.to_rfc3339()),
            deleted_by: score.deleted_by.clone(),
            deletion_reason: score
                .deletion_reason
                .as_ref()
                .map(crate::storage::soft_delete::deletion_reason_to_string),
        };

        // Use the Inserter API for safe, parameterized inserts
        let mut inserter = client.inserter("scores")?;
        inserter
            .write(&clickhouse_score)
            .await
            .map_err(|e| Error::General(format!("ClickHouse write error: {}", e)))?;
        inserter.end().await?;

        Ok(())
    }

    /// Store a session
    async fn store_session(&self, session: &Session) -> Result<(), Error> {
        let client = self.client.lock().await;

        let clickhouse_session = ClickHouseSession {
            id: session.id.clone(),
            tenant_id: session.tenant_id.to_string(),
            created_at: format!("{}", session.created_at.timestamp()),
            updated_at: format!("{}", session.updated_at.timestamp()),
            project_id: session.project_id.clone(),
            bookmarked: if session.bookmarked { 1 } else { 0 },
            public: if session.public { 1 } else { 0 },
            environment: session.environment.clone(),
            deleted_at: session.deleted_at.map(|t| t.to_rfc3339()),
            deleted_by: session.deleted_by.clone(),
            deletion_reason: session
                .deletion_reason
                .as_ref()
                .map(crate::storage::soft_delete::deletion_reason_to_string),
        };

        // Use the Inserter API for safe, parameterized inserts
        let mut inserter = client.inserter("sessions")?;
        inserter
            .write(&clickhouse_session)
            .await
            .map_err(|e| Error::General(format!("ClickHouse write error: {}", e)))?;
        inserter.end().await?;

        Ok(())
    }

    /// Flush any pending writes
    async fn flush(&self) -> Result<(), Error> {
        // The clickhouse client handles batching and flushing automatically,
        // so this is a no-op.
        Ok(())
    }

    /// Close the database connection
    async fn close(&self) -> Result<(), Error> {
        // The clickhouse client handles connection management automatically,
        // so this is a no-op.
        Ok(())
    }

    /// Get all traces
    async fn get_traces(&self) -> Result<Vec<Trace>, Error> {
        let client = self.client.lock().await;
        let mut cursor = client
            .query("SELECT * FROM traces")
            .fetch::<ClickHouseTrace>()?;

        let mut result = Vec::new();
        while let Some(trace) = cursor.next().await? {
            let tags: Option<Vec<String>> = serde_json::from_str(&trace.tags).unwrap_or_default();
            let input: Option<serde_json::Value> =
                serde_json::from_str(&trace.input).unwrap_or_default();
            let output: Option<serde_json::Value> =
                serde_json::from_str(&trace.output).unwrap_or_default();
            let metadata: Option<HashMap<String, Option<serde_json::Value>>> =
                serde_json::from_str(&trace.metadata).unwrap_or_default();

            let tenant_id = Uuid::parse_str(&trace.tenant_id).unwrap_or(DEFAULT_ADMIN_TENANT_ID);

            result.push(Trace {
                id: trace.id,
                tenant_id,
                name: Some(trace.name),
                timestamp: trace.timestamp.parse().ok(),
                environment: Some(trace.environment),
                tags,
                bookmarked: Some(trace.bookmarked == 1),
                public: Some(trace.public == 1),
                release: Some(trace.release),
                version: Some(trace.version),
                input,
                output,
                metadata,
                created_at: trace.created_at.parse().ok(),
                updated_at: trace.updated_at.parse().ok(),
                session_id: Some(trace.session_id),
                user_id: Some(trace.user_id),
                project_id: Some(trace.project_id),
                deleted_at: trace.deleted_at.and_then(|dt_str| {
                    chrono::DateTime::parse_from_rfc3339(&dt_str)
                        .ok()
                        .map(|dt| dt.with_timezone(&chrono::Utc))
                }),
                deleted_by: trace.deleted_by,
                deletion_reason: trace
                    .deletion_reason
                    .and_then(|r| crate::models::DeletionReason::from_str(&r)),
            });
        }

        Ok(result)
    }

    /// Get a trace by its ID
    async fn get_trace_by_id(&self, trace_id: &str) -> Result<Option<Trace>, Error> {
        let client = self.client.lock().await;
        let escaped_id = escape_clickhouse_string(trace_id);
        let mut cursor = client
            .query(&format!("SELECT * FROM traces WHERE id = '{}'", escaped_id))
            .fetch::<ClickHouseTrace>()?;

        if let Some(trace) = cursor.next().await? {
            let tags: Option<Vec<String>> = serde_json::from_str(&trace.tags).unwrap_or_default();
            let input: Option<serde_json::Value> =
                serde_json::from_str(&trace.input).unwrap_or_default();
            let output: Option<serde_json::Value> =
                serde_json::from_str(&trace.output).unwrap_or_default();
            let metadata: Option<HashMap<String, Option<serde_json::Value>>> =
                serde_json::from_str(&trace.metadata).unwrap_or_default();
            let tenant_id = Uuid::parse_str(&trace.tenant_id).unwrap_or(DEFAULT_ADMIN_TENANT_ID);

            Ok(Some(Trace {
                id: trace.id,
                tenant_id,
                name: Some(trace.name),
                timestamp: trace.timestamp.parse().ok(),
                environment: Some(trace.environment),
                tags,
                bookmarked: Some(trace.bookmarked == 1),
                public: Some(trace.public == 1),
                release: Some(trace.release),
                version: Some(trace.version),
                input,
                output,
                metadata,
                created_at: trace.created_at.parse().ok(),
                updated_at: trace.updated_at.parse().ok(),
                session_id: Some(trace.session_id),
                user_id: Some(trace.user_id),
                project_id: Some(trace.project_id),
                deleted_at: trace.deleted_at.and_then(|dt_str| {
                    chrono::DateTime::parse_from_rfc3339(&dt_str)
                        .ok()
                        .map(|dt| dt.with_timezone(&chrono::Utc))
                }),
                deleted_by: trace.deleted_by,
                deletion_reason: trace
                    .deletion_reason
                    .and_then(|r| crate::models::DeletionReason::from_str(&r)),
            }))
        } else {
            Ok(None)
        }
    }

    /// Update a trace
    async fn update_trace(
        &self,
        _id: &str,
        _name: Option<String>,
        _user_id: Option<String>,
        _metadata: Option<serde_json::Value>,
        _tags: Option<Vec<String>>,
        _public: Option<bool>,
    ) -> Result<(), Error> {
        // TODO: Implement update_trace for ClickHouse
        // ClickHouse doesn't support updates efficiently, might need to use ALTER TABLE UPDATE
        // or implement a delete+insert pattern
        Ok(())
    }

    /// Update an observation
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
        // TODO: Implement update_observation for ClickHouse
        // ClickHouse doesn't support updates efficiently, might need to use ALTER TABLE UPDATE
        // or implement a delete+insert pattern
        Ok(())
    }

    async fn get_observations_by_trace_id(
        &self,
        _trace_id: &str,
    ) -> Result<Vec<Observation>, Error> {
        // TODO: Implement get_observations_by_trace_id for ClickHouse
        Ok(vec![])
    }

    async fn get_observation_by_id(
        &self,
        _observation_id: &str,
    ) -> Result<Option<Observation>, Error> {
        // TODO: Implement get_observation_by_id for ClickHouse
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
        // TODO: Implement search_traces for ClickHouse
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
        // TODO: Implement search_observations for ClickHouse
        Ok(vec![])
    }

    // ============================================================================
    // Soft Delete Implementation
    // ============================================================================

    async fn soft_delete_trace(
        &self,
        trace_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        use crate::storage::soft_delete::{deletion_reason_to_string, format_timestamp};

        let client = self.client.lock().await;
        let now = chrono::Utc::now();
        let timestamp_str = format_timestamp(now);
        let reason_str = deletion_reason_to_string(&reason);

        let query = format!(
            "ALTER TABLE traces UPDATE deleted_at = '{}', deleted_by = '{}', deletion_reason = '{}' WHERE id = '{}' AND deleted_at = ''",
            escape_clickhouse_string(&timestamp_str),
            escape_clickhouse_string(deleted_by),
            escape_clickhouse_string(&reason_str),
            escape_clickhouse_string(trace_id)
        );

        client
            .query(&query)
            .execute()
            .await
            .map_err(|e| Error::General(format!("ClickHouse soft delete trace error: {}", e)))?;

        Ok(())
    }

    async fn soft_delete_observation(
        &self,
        observation_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        use crate::storage::soft_delete::{deletion_reason_to_string, format_timestamp};

        let client = self.client.lock().await;
        let now = chrono::Utc::now();
        let timestamp_str = format_timestamp(now);
        let reason_str = deletion_reason_to_string(&reason);

        let query = format!(
            "ALTER TABLE observations UPDATE deleted_at = '{}', deleted_by = '{}', deletion_reason = '{}' WHERE id = '{}' AND deleted_at = ''",
            escape_clickhouse_string(&timestamp_str),
            escape_clickhouse_string(deleted_by),
            escape_clickhouse_string(&reason_str),
            escape_clickhouse_string(observation_id)
        );

        client.query(&query).execute().await.map_err(|e| {
            Error::General(format!("ClickHouse soft delete observation error: {}", e))
        })?;

        Ok(())
    }

    async fn soft_delete_score(
        &self,
        score_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        use crate::storage::soft_delete::{deletion_reason_to_string, format_timestamp};

        let client = self.client.lock().await;
        let now = chrono::Utc::now();
        let timestamp_str = format_timestamp(now);
        let reason_str = deletion_reason_to_string(&reason);

        let query = format!(
            "ALTER TABLE scores UPDATE deleted_at = '{}', deleted_by = '{}', deletion_reason = '{}' WHERE id = '{}' AND deleted_at = ''",
            escape_clickhouse_string(&timestamp_str),
            escape_clickhouse_string(deleted_by),
            escape_clickhouse_string(&reason_str),
            escape_clickhouse_string(score_id)
        );

        client
            .query(&query)
            .execute()
            .await
            .map_err(|e| Error::General(format!("ClickHouse soft delete score error: {}", e)))?;

        Ok(())
    }

    async fn soft_delete_session(
        &self,
        session_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        use crate::storage::soft_delete::{deletion_reason_to_string, format_timestamp};

        let client = self.client.lock().await;
        let now = chrono::Utc::now();
        let timestamp_str = format_timestamp(now);
        let reason_str = deletion_reason_to_string(&reason);

        let query = format!(
            "ALTER TABLE sessions UPDATE deleted_at = '{}', deleted_by = '{}', deletion_reason = '{}' WHERE id = '{}' AND deleted_at = ''",
            escape_clickhouse_string(&timestamp_str),
            escape_clickhouse_string(deleted_by),
            escape_clickhouse_string(&reason_str),
            escape_clickhouse_string(session_id)
        );

        client
            .query(&query)
            .execute()
            .await
            .map_err(|e| Error::General(format!("ClickHouse soft delete session error: {}", e)))?;

        Ok(())
    }

    async fn hard_delete_trace(&self, trace_id: &str) -> Result<(), Error> {
        let client = self.client.lock().await;
        let query = format!(
            "ALTER TABLE traces DELETE WHERE id = '{}'",
            escape_clickhouse_string(trace_id)
        );

        client
            .query(&query)
            .execute()
            .await
            .map_err(|e| Error::General(format!("ClickHouse hard delete trace error: {}", e)))?;

        Ok(())
    }

    async fn hard_delete_observation(&self, observation_id: &str) -> Result<(), Error> {
        let client = self.client.lock().await;
        let query = format!(
            "ALTER TABLE observations DELETE WHERE id = '{}'",
            escape_clickhouse_string(observation_id)
        );

        client.query(&query).execute().await.map_err(|e| {
            Error::General(format!("ClickHouse hard delete observation error: {}", e))
        })?;

        Ok(())
    }

    async fn hard_delete_score(&self, score_id: &str) -> Result<(), Error> {
        let client = self.client.lock().await;
        let query = format!(
            "ALTER TABLE scores DELETE WHERE id = '{}'",
            escape_clickhouse_string(score_id)
        );

        client
            .query(&query)
            .execute()
            .await
            .map_err(|e| Error::General(format!("ClickHouse hard delete score error: {}", e)))?;

        Ok(())
    }

    async fn hard_delete_session(&self, session_id: &str) -> Result<(), Error> {
        let client = self.client.lock().await;
        let query = format!(
            "ALTER TABLE sessions DELETE WHERE id = '{}'",
            escape_clickhouse_string(session_id)
        );

        client
            .query(&query)
            .execute()
            .await
            .map_err(|e| Error::General(format!("ClickHouse hard delete session error: {}", e)))?;

        Ok(())
    }

    async fn get_deleted_traces(
        &self,
        deleted_before: chrono::DateTime<chrono::Utc>,
        limit: Option<i64>,
    ) -> Result<Vec<Trace>, Error> {
        use crate::storage::soft_delete::format_timestamp;

        let client = self.client.lock().await;
        let cutoff = format_timestamp(deleted_before);

        let mut query = format!(
            "SELECT * FROM traces WHERE deleted_at IS NOT NULL AND deleted_at != '' AND deleted_at < '{}'",
            escape_clickhouse_string(&cutoff)
        );

        // LIMIT is safe since it's already i64 (numeric type)
        if let Some(lim) = limit {
            // Clamp to reasonable maximum to prevent DoS
            let safe_limit = lim.clamp(0, 10000);
            query.push_str(&format!(" LIMIT {}", safe_limit));
        }

        let mut cursor = client.query(&query).fetch::<ClickHouseTrace>()?;

        let mut result = Vec::new();
        while let Some(trace) = cursor.next().await? {
            let tags: Option<Vec<String>> = serde_json::from_str(&trace.tags).unwrap_or_default();
            let input: Option<serde_json::Value> =
                serde_json::from_str(&trace.input).unwrap_or_default();
            let output: Option<serde_json::Value> =
                serde_json::from_str(&trace.output).unwrap_or_default();
            let metadata: Option<HashMap<String, Option<serde_json::Value>>> =
                serde_json::from_str(&trace.metadata).unwrap_or_default();

            let tenant_id = Uuid::parse_str(&trace.tenant_id).unwrap_or(DEFAULT_ADMIN_TENANT_ID);

            result.push(Trace {
                id: trace.id,
                tenant_id,
                name: Some(trace.name),
                timestamp: trace.timestamp.parse().ok(),
                environment: Some(trace.environment),
                tags,
                bookmarked: Some(trace.bookmarked == 1),
                public: Some(trace.public == 1),
                release: Some(trace.release),
                version: Some(trace.version),
                input,
                output,
                metadata,
                created_at: trace.created_at.parse().ok(),
                updated_at: trace.updated_at.parse().ok(),
                session_id: Some(trace.session_id),
                user_id: Some(trace.user_id),
                project_id: Some(trace.project_id),
                deleted_at: trace.deleted_at.and_then(|dt_str| {
                    chrono::DateTime::parse_from_rfc3339(&dt_str)
                        .ok()
                        .map(|dt| dt.with_timezone(&chrono::Utc))
                }),
                deleted_by: trace.deleted_by,
                deletion_reason: trace
                    .deletion_reason
                    .and_then(|r| crate::models::DeletionReason::from_str(&r)),
            });
        }

        Ok(result)
    }

    async fn get_deleted_observations(
        &self,
        deleted_before: chrono::DateTime<chrono::Utc>,
        limit: Option<i64>,
    ) -> Result<Vec<Observation>, Error> {
        use crate::storage::soft_delete::format_timestamp;

        let client = self.client.lock().await;
        let cutoff = format_timestamp(deleted_before);

        let mut query = format!(
            "SELECT * FROM observations WHERE deleted_at IS NOT NULL AND deleted_at != '' AND deleted_at < '{}'",
            escape_clickhouse_string(&cutoff)
        );

        // LIMIT is safe since it's already i64 (numeric type)
        if let Some(lim) = limit {
            // Clamp to reasonable maximum to prevent DoS
            let safe_limit = lim.clamp(0, 10000);
            query.push_str(&format!(" LIMIT {}", safe_limit));
        }

        let mut cursor = client.query(&query).fetch::<ClickHouseObservation>()?;

        let mut result = Vec::new();
        while let Some(obs) = cursor.next().await? {
            let metadata: HashMap<String, Option<serde_json::Value>> =
                serde_json::from_str(&obs.metadata).unwrap_or_default();
            let model_parameters: Option<serde_json::Value> =
                serde_json::from_str(&obs.model_parameters).unwrap_or_default();
            let input: Option<serde_json::Value> =
                serde_json::from_str(&obs.input).unwrap_or_default();
            let output: Option<serde_json::Value> =
                serde_json::from_str(&obs.output).unwrap_or_default();
            let usage_details: HashMap<String, i64> =
                serde_json::from_str(&obs.usage_details).unwrap_or_default();
            let cost_details: HashMap<String, f64> =
                serde_json::from_str(&obs.cost_details).unwrap_or_default();
            let provided_cost_details: HashMap<String, f64> =
                serde_json::from_str(&obs.provided_cost_details).unwrap_or_default();

            let observation_type = crate::models::ObservationType::from_str(&obs.observation_type)
                .unwrap_or(crate::models::ObservationType::Span);
            let level = crate::models::ObservationLevel::parse(&obs.level)
                .unwrap_or(crate::models::ObservationLevel::Default);
            let tenant_id = Uuid::parse_str(&obs.tenant_id).unwrap_or(DEFAULT_ADMIN_TENANT_ID);

            result.push(Observation {
                id: obs.id,
                tenant_id,
                trace_id: if obs.trace_id.is_empty() {
                    None
                } else {
                    Some(obs.trace_id)
                },
                project_id: obs.project_id,
                environment: obs.environment,
                observation_type,
                start_time: obs
                    .start_time
                    .parse()
                    .map_err(|_| Error::General("Invalid start_time".to_string()))?,
                end_time: if obs.end_time.is_empty() {
                    None
                } else {
                    obs.end_time.parse().ok()
                },
                name: if obs.name.is_empty() {
                    None
                } else {
                    Some(obs.name)
                },
                metadata,
                parent_observation_id: if obs.parent_observation_id.is_empty() {
                    None
                } else {
                    Some(obs.parent_observation_id)
                },
                replay_source_id: if obs.replay_source_id.is_empty() {
                    None
                } else {
                    Some(obs.replay_source_id)
                },
                level,
                status_message: if obs.status_message.is_empty() {
                    None
                } else {
                    Some(obs.status_message)
                },
                version: if obs.version.is_empty() {
                    None
                } else {
                    Some(obs.version)
                },
                created_at: obs
                    .created_at
                    .parse()
                    .map_err(|_| Error::General("Invalid created_at".to_string()))?,
                updated_at: obs
                    .updated_at
                    .parse()
                    .map_err(|_| Error::General("Invalid updated_at".to_string()))?,
                model: if obs.model.is_empty() {
                    None
                } else {
                    Some(obs.model)
                },
                internal_model_id: if obs.internal_model_id.is_empty() {
                    None
                } else {
                    Some(obs.internal_model_id)
                },
                model_parameters,
                input,
                output,
                completion_start_time: if obs.completion_start_time.is_empty() {
                    None
                } else {
                    obs.completion_start_time.parse().ok()
                },
                prompt_id: if obs.prompt_id.is_empty() {
                    None
                } else {
                    Some(obs.prompt_id)
                },
                prompt_name: if obs.prompt_name.is_empty() {
                    None
                } else {
                    Some(obs.prompt_name)
                },
                prompt_version: if obs.prompt_version == 0 {
                    None
                } else {
                    Some(obs.prompt_version)
                },
                latency: if obs.latency == 0.0 {
                    None
                } else {
                    Some(obs.latency)
                },
                time_to_first_token: if obs.time_to_first_token == 0.0 {
                    None
                } else {
                    Some(obs.time_to_first_token)
                },
                usage_details,
                cost_details,
                provided_cost_details,
                input_cost: if obs.input_cost == 0.0 {
                    None
                } else {
                    Some(obs.input_cost)
                },
                output_cost: if obs.output_cost == 0.0 {
                    None
                } else {
                    Some(obs.output_cost)
                },
                total_cost: if obs.total_cost == 0.0 {
                    None
                } else {
                    Some(obs.total_cost)
                },
                input_usage: obs.input_usage,
                output_usage: obs.output_usage,
                total_usage: obs.total_usage,
                trace_context: None, // Not stored in DB, only used for API propagation
                deleted_at: obs.deleted_at.and_then(|dt_str| {
                    chrono::DateTime::parse_from_rfc3339(&dt_str)
                        .ok()
                        .map(|dt| dt.with_timezone(&chrono::Utc))
                }),
                deleted_by: obs.deleted_by,
                deletion_reason: obs
                    .deletion_reason
                    .and_then(|r| crate::models::DeletionReason::from_str(&r)),
            });
        }

        Ok(result)
    }

    async fn restore_trace(&self, trace_id: &str) -> Result<(), Error> {
        let client = self.client.lock().await;
        let query = format!(
            "ALTER TABLE traces UPDATE deleted_at = '', deleted_by = '', deletion_reason = '' WHERE id = '{}'",
            escape_clickhouse_string(trace_id)
        );

        client
            .query(&query)
            .execute()
            .await
            .map_err(|e| Error::General(format!("ClickHouse restore trace error: {}", e)))?;

        Ok(())
    }

    async fn restore_observation(&self, observation_id: &str) -> Result<(), Error> {
        let client = self.client.lock().await;
        let query = format!(
            "ALTER TABLE observations UPDATE deleted_at = '', deleted_by = '', deletion_reason = '' WHERE id = '{}'",
            escape_clickhouse_string(observation_id)
        );

        client
            .query(&query)
            .execute()
            .await
            .map_err(|e| Error::General(format!("ClickHouse restore observation error: {}", e)))?;

        Ok(())
    }
}
