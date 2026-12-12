//! DuckDB implementation for LLMTrace
//!
//! DuckDB operations are blocking and run on spawn_blocking to avoid
//! blocking the async runtime.

use crate::error::Error;
use crate::models::{Observation, Score, Session, ShareLink, Trace, DEFAULT_ADMIN_TENANT_ID};
use crate::storage::traits::Database;
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

use duckdb::{Connection, ToSql};

/// DuckDB database implementation
pub struct DuckDBDatabase {
    /// Database connection (Arc for sharing across spawn_blocking tasks)
    conn: Arc<Mutex<Connection>>,
}

impl DuckDBDatabase {
    /// Create a new DuckDB database
    pub fn new(path: &str) -> Result<Self, Error> {
        let conn = Connection::open(path)?;

        // Create tables if they don't exist
        Self::create_tables(&conn)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Create tables if they don't exist
    fn create_tables(conn: &Connection) -> Result<(), Error> {
        conn.execute(
            "CREATE TABLE IF NOT EXISTS traces (
                id TEXT PRIMARY KEY,
                tenant_id TEXT NOT NULL,
                name TEXT,
                timestamp TEXT,
                environment TEXT,
                tags TEXT,
                bookmarked BOOLEAN,
                public BOOLEAN,
                release TEXT,
                version TEXT,
                input TEXT,
                output TEXT,
                metadata TEXT,
                created_at TEXT,
                updated_at TEXT,
                session_id TEXT,
                user_id TEXT,
                project_id TEXT,
                deleted_at TEXT,
                deleted_by TEXT,
                deletion_reason TEXT
            )",
            [],
        )?;

        // Create index on tenant_id for efficient filtering
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_traces_tenant_id ON traces(tenant_id)",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS observations (
                id TEXT PRIMARY KEY,
                tenant_id TEXT NOT NULL,
                trace_id TEXT,
                project_id TEXT,
                environment TEXT,
                observation_type TEXT,
                start_time TEXT,
                end_time TEXT,
                name TEXT,
                metadata TEXT,
                parent_observation_id TEXT,
                replay_source_id TEXT,
                level TEXT,
                status_message TEXT,
                version TEXT,
                created_at TEXT,
                updated_at TEXT,
                model TEXT,
                internal_model_id TEXT,
                model_parameters TEXT,
                input TEXT,
                output TEXT,
                completion_start_time TEXT,
                prompt_id TEXT,
                prompt_name TEXT,
                prompt_version INTEGER,
                latency REAL,
                time_to_first_token REAL,
                usage_details TEXT,
                cost_details TEXT,
                provided_cost_details TEXT,
                input_cost REAL,
                output_cost REAL,
                total_cost REAL,
                input_usage INTEGER,
                output_usage INTEGER,
                total_usage INTEGER,
                deleted_at TEXT,
                deleted_by TEXT,
                deletion_reason TEXT
            )",
            [],
        )?;

        // Create index on tenant_id for efficient filtering
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_observations_tenant_id ON observations(tenant_id)",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS scores (
                id TEXT PRIMARY KEY,
                tenant_id TEXT NOT NULL,
                timestamp TEXT,
                project_id TEXT,
                environment TEXT,
                name TEXT,
                value REAL,
                source TEXT,
                author_user_id TEXT,
                comment TEXT,
                trace_id TEXT,
                session_id TEXT,
                dataset_run_id TEXT,
                metadata TEXT,
                observation_id TEXT,
                config_id TEXT,
                string_value TEXT,
                queue_id TEXT,
                created_at TEXT,
                updated_at TEXT,
                data_type TEXT,
                deleted_at TEXT,
                deleted_by TEXT,
                deletion_reason TEXT
            )",
            [],
        )?;

        // Create index on tenant_id for efficient filtering
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_scores_tenant_id ON scores(tenant_id)",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                tenant_id TEXT NOT NULL,
                created_at TEXT,
                updated_at TEXT,
                project_id TEXT,
                bookmarked BOOLEAN,
                public BOOLEAN,
                environment TEXT,
                deleted_at TEXT,
                deleted_by TEXT,
                deletion_reason TEXT
            )",
            [],
        )?;

        // Create index on tenant_id for efficient filtering
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_sessions_tenant_id ON sessions(tenant_id)",
            [],
        )?;

        // Share links table for shareable trace URLs
        conn.execute(
            "CREATE TABLE IF NOT EXISTS share_links (
                id TEXT PRIMARY KEY,
                trace_id TEXT NOT NULL,
                tenant_id TEXT NOT NULL,
                created_by TEXT,
                title TEXT,
                highlight_span_id TEXT,
                expires_at TEXT,
                is_active BOOLEAN NOT NULL DEFAULT TRUE,
                access_count INTEGER NOT NULL DEFAULT 0,
                last_accessed_at TEXT,
                created_at TEXT NOT NULL
            )",
            [],
        )?;

        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_share_links_trace_id ON share_links(trace_id)",
            [],
        )?;

        Ok(())
    }

    /// Execute raw SQL (for cache management operations)
    pub async fn execute(&self, sql: &str) -> Result<(), Error> {
        let conn = Arc::clone(&self.conn);
        let sql = sql.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|_| Error::general("Database lock poisoned"))?;
            conn.execute(&sql, [])
                .map_err(|e| Error::database(format!("Execute failed: {}", e)))?;
            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }
}

#[async_trait]
impl Database for DuckDBDatabase {
    /// Store a trace
    async fn store_trace(&self, trace: &Trace) -> Result<(), Error> {
        let conn = Arc::clone(&self.conn);

        // Prepare all data for the closure
        let id = trace.id.clone();
        let tenant_id_str = trace.tenant_id.to_string();
        let name = trace.name.clone().unwrap_or_default();
        let timestamp = trace.timestamp.map(|t| t.to_rfc3339()).unwrap_or_default();
        let environment = trace.environment.clone().unwrap_or_default();
        let tags =
            serde_json::to_string(&trace.tags.clone().unwrap_or_default()).unwrap_or_default();
        let bookmarked = trace.bookmarked.unwrap_or(false);
        let public = trace.public.unwrap_or(false);
        let release = trace.release.clone().unwrap_or_default();
        let version = trace.version.clone().unwrap_or_default();
        let input = serde_json::to_string(&trace.input).unwrap_or_default();
        let output = serde_json::to_string(&trace.output).unwrap_or_default();
        let metadata =
            serde_json::to_string(&trace.metadata.clone().unwrap_or_default()).unwrap_or_default();
        let created_at = trace.created_at.map(|t| t.to_rfc3339()).unwrap_or_default();
        let updated_at = trace.updated_at.map(|t| t.to_rfc3339()).unwrap_or_default();
        let session_id = trace.session_id.clone().unwrap_or_default();
        let user_id = trace.user_id.clone().unwrap_or_default();
        let project_id = trace.project_id.clone().unwrap_or_default();

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;

            let params: Vec<&dyn ToSql> = vec![
                &id,
                &tenant_id_str,
                &name,
                &timestamp,
                &environment,
                &tags,
                &bookmarked,
                &public,
                &release,
                &version,
                &input,
                &output,
                &metadata,
                &created_at,
                &updated_at,
                &session_id,
                &user_id,
                &project_id,
            ];

            conn.execute(
                "INSERT OR REPLACE INTO traces (id, tenant_id, name, timestamp, environment, tags, bookmarked, public, release, version, input, output, metadata, created_at, updated_at, session_id, user_id, project_id) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params.as_slice(),
            )?;

            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    /// Store an observation
    async fn store_observation(&self, observation: &Observation) -> Result<(), Error> {
        let conn = Arc::clone(&self.conn);

        // Prepare all data for the closure
        let id = observation.id.clone();
        let tenant_id_str = observation.tenant_id.to_string();
        let trace_id = observation.trace_id.clone().unwrap_or_default();
        let project_id = observation.project_id.clone();
        let environment = observation.environment.clone();
        let observation_type = format!("{:?}", observation.observation_type);
        let start_time = observation.start_time.to_rfc3339();
        let end_time = observation
            .end_time
            .as_ref()
            .map(|t| t.to_rfc3339())
            .unwrap_or_default();
        let name = observation.name.clone().unwrap_or_default();
        let metadata = serde_json::to_string(&observation.metadata).unwrap_or_default();
        let parent_observation_id = observation
            .parent_observation_id
            .clone()
            .unwrap_or_default();
        let replay_source_id = observation.replay_source_id.clone().unwrap_or_default();
        let level = format!("{:?}", observation.level);
        let status_message = observation.status_message.clone().unwrap_or_default();
        let version = observation.version.clone().unwrap_or_default();
        let created_at = observation.created_at.to_rfc3339();
        let updated_at = observation.updated_at.to_rfc3339();
        let model = observation.model.clone().unwrap_or_default();
        let internal_model_id = observation.internal_model_id.clone().unwrap_or_default();
        let model_parameters =
            serde_json::to_string(&observation.model_parameters).unwrap_or_default();
        let input = serde_json::to_string(&observation.input).unwrap_or_default();
        let output = serde_json::to_string(&observation.output).unwrap_or_default();
        let completion_start_time = observation
            .completion_start_time
            .as_ref()
            .map(|t| t.to_rfc3339())
            .unwrap_or_default();
        let prompt_id = observation.prompt_id.clone().unwrap_or_default();
        let prompt_name = observation.prompt_name.clone().unwrap_or_default();
        let prompt_version = observation.prompt_version.unwrap_or_default();
        let latency = observation.latency.unwrap_or_default();
        let time_to_first_token = observation.time_to_first_token.unwrap_or_default();
        let usage_details = serde_json::to_string(&observation.usage_details).unwrap_or_default();
        let cost_details = serde_json::to_string(&observation.cost_details).unwrap_or_default();
        let provided_cost_details =
            serde_json::to_string(&observation.provided_cost_details).unwrap_or_default();
        let input_cost = observation.input_cost.unwrap_or_default();
        let output_cost = observation.output_cost.unwrap_or_default();
        let total_cost = observation.total_cost.unwrap_or_default();
        let input_usage = observation.input_usage;
        let output_usage = observation.output_usage;
        let total_usage = observation.total_usage;

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;

            let params: Vec<&dyn ToSql> = vec![
                &id,
                &tenant_id_str,
                &trace_id,
                &project_id,
                &environment,
                &observation_type,
                &start_time,
                &end_time,
                &name,
                &metadata,
                &parent_observation_id,
                &replay_source_id,
                &level,
                &status_message,
                &version,
                &created_at,
                &updated_at,
                &model,
                &internal_model_id,
                &model_parameters,
                &input,
                &output,
                &completion_start_time,
                &prompt_id,
                &prompt_name,
                &prompt_version,
                &latency,
                &time_to_first_token,
                &usage_details,
                &cost_details,
                &provided_cost_details,
                &input_cost,
                &output_cost,
                &total_cost,
                &input_usage,
                &output_usage,
                &total_usage,
            ];

            conn.execute(
                "INSERT INTO observations (
                    id, tenant_id, trace_id, project_id, environment, observation_type, start_time, end_time,
                    name, metadata, parent_observation_id, replay_source_id, level, status_message, version,
                    created_at, updated_at, model, internal_model_id, model_parameters, input, output,
                    completion_start_time, prompt_id, prompt_name, prompt_version, latency,
                    time_to_first_token, usage_details, cost_details, provided_cost_details,
                    input_cost, output_cost, total_cost, input_usage, output_usage, total_usage
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params.as_slice(),
            )?;

            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    /// Store a score
    async fn store_score(&self, score: &Score) -> Result<(), Error> {
        let conn = Arc::clone(&self.conn);

        // Prepare all data for the closure
        let id = score.id.clone();
        let tenant_id_str = score.tenant_id.to_string();
        let metadata = serde_json::to_string(&score.metadata).unwrap_or_default();
        let timestamp = score.timestamp.to_rfc3339();
        let source = format!("{:?}", score.source);
        let data_type = format!("{:?}", score.data_type);
        let created_at = score.created_at.to_rfc3339();
        let updated_at = score.updated_at.to_rfc3339();
        let value = score.value.unwrap_or_default();
        let author_user_id = score.author_user_id.clone().unwrap_or_default();
        let comment = score.comment.clone().unwrap_or_default();
        let trace_id = score.trace_id.clone().unwrap_or_default();
        let session_id = score.session_id.clone().unwrap_or_default();
        let dataset_run_id = score.dataset_run_id.clone().unwrap_or_default();
        let observation_id = score.observation_id.clone().unwrap_or_default();
        let config_id = score.config_id.clone().unwrap_or_default();
        let string_value = score.string_value.clone().unwrap_or_default();
        let queue_id = score.queue_id.clone().unwrap_or_default();
        let project_id = score.project_id.clone();
        let environment = score.environment.clone();
        let name = score.name.clone();

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;

            let params: Vec<&dyn ToSql> = vec![
                &id,
                &tenant_id_str,
                &timestamp,
                &project_id,
                &environment,
                &name,
                &value,
                &source,
                &author_user_id,
                &comment,
                &trace_id,
                &session_id,
                &dataset_run_id,
                &metadata,
                &observation_id,
                &config_id,
                &string_value,
                &queue_id,
                &created_at,
                &updated_at,
                &data_type,
            ];
            conn.execute(
                "INSERT INTO scores (
                    id, tenant_id, timestamp, project_id, environment, name, value, source, author_user_id,
                    comment, trace_id, session_id, dataset_run_id, metadata, observation_id,
                    config_id, string_value, queue_id, created_at, updated_at, data_type
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params.as_slice(),
            )?;

            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    /// Store a session
    async fn store_session(&self, session: &Session) -> Result<(), Error> {
        let conn = Arc::clone(&self.conn);

        // Prepare all data for the closure
        let id = session.id.clone();
        let tenant_id_str = session.tenant_id.to_string();
        let created_at = session.created_at.to_rfc3339();
        let updated_at = session.updated_at.to_rfc3339();
        let project_id = session.project_id.clone();
        let bookmarked = session.bookmarked;
        let public = session.public;
        let environment = session.environment.clone();

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;

            let params: Vec<&dyn ToSql> = vec![
                &id,
                &tenant_id_str,
                &created_at,
                &updated_at,
                &project_id,
                &bookmarked,
                &public,
                &environment,
            ];
            conn.execute(
                "INSERT INTO sessions (
                    id, tenant_id, created_at, updated_at, project_id, bookmarked, public, environment
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                params.as_slice(),
            )?;

            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    /// Update a trace
    async fn update_trace(
        &self,
        id: &str,
        name: Option<String>,
        user_id: Option<String>,
        metadata: Option<serde_json::Value>,
        tags: Option<Vec<String>>,
        public: Option<bool>,
    ) -> Result<(), Error> {
        let conn = Arc::clone(&self.conn);
        let id = id.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|_| Error::general("Database lock poisoned"))?;

            // Build dynamic UPDATE query based on provided fields
            let mut updates = Vec::new();
            let mut params: Vec<Box<dyn ToSql>> = Vec::new();

            if let Some(n) = name {
                updates.push("name = ?");
                params.push(Box::new(n));
            }
            if let Some(uid) = user_id {
                updates.push("user_id = ?");
                params.push(Box::new(uid));
            }
            if let Some(md) = metadata {
                updates.push("metadata = ?");
                params.push(Box::new(serde_json::to_string(&md).unwrap_or_default()));
            }
            if let Some(t) = tags {
                updates.push("tags = ?");
                params.push(Box::new(serde_json::to_string(&t).unwrap_or_default()));
            }
            if let Some(p) = public {
                updates.push("public = ?");
                params.push(Box::new(p));
            }

            if updates.is_empty() {
                return Ok(()); // Nothing to update
            }

            // Always update updated_at timestamp
            updates.push("updated_at = ?");
            params.push(Box::new(chrono::Utc::now().to_rfc3339()));

            // Add id for WHERE clause
            params.push(Box::new(id));

            let sql = format!("UPDATE traces SET {} WHERE id = ?", updates.join(", "));

            let params_refs: Vec<&dyn ToSql> =
                params.iter().map(|b| b.as_ref() as &dyn ToSql).collect();
            conn.execute(&sql, params_refs.as_slice())?;

            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    /// Update an observation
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
        let conn = Arc::clone(&self.conn);
        let id = id.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|_| Error::general("Database lock poisoned"))?;

            // Build dynamic UPDATE query based on provided fields
            let mut updates = Vec::new();
            let mut params: Vec<Box<dyn ToSql>> = Vec::new();

            if let Some(et) = end_time {
                updates.push("end_time = ?");
                params.push(Box::new(et.to_rfc3339()));
            }
            if let Some(o) = output {
                updates.push("output = ?");
                params.push(Box::new(serde_json::to_string(&o).unwrap_or_default()));
            }
            if let Some(md) = metadata {
                updates.push("metadata = ?");
                params.push(Box::new(serde_json::to_string(&md).unwrap_or_default()));
            }
            if let Some(sm) = status_message {
                updates.push("status_message = ?");
                params.push(Box::new(sm));
            }
            if let Some(ud) = usage_details {
                updates.push("usage_details = ?");
                params.push(Box::new(serde_json::to_string(&ud).unwrap_or_default()));
            }
            if let Some(cd) = cost_details {
                updates.push("cost_details = ?");
                params.push(Box::new(serde_json::to_string(&cd).unwrap_or_default()));
            }
            if let Some(l) = latency {
                updates.push("latency = ?");
                params.push(Box::new(l));
            }
            if let Some(ttft) = time_to_first_token {
                updates.push("time_to_first_token = ?");
                params.push(Box::new(ttft));
            }

            if updates.is_empty() {
                return Ok(()); // Nothing to update
            }

            // Always update updated_at timestamp
            updates.push("updated_at = ?");
            params.push(Box::new(chrono::Utc::now().to_rfc3339()));

            // Add id for WHERE clause
            params.push(Box::new(id));

            let sql = format!(
                "UPDATE observations SET {} WHERE id = ?",
                updates.join(", ")
            );

            let params_refs: Vec<&dyn ToSql> =
                params.iter().map(|b| b.as_ref() as &dyn ToSql).collect();
            conn.execute(&sql, params_refs.as_slice())?;

            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    /// Flush any pending writes
    async fn flush(&self) -> Result<(), Error> {
        // DuckDB doesn't require explicit flushing
        Ok(())
    }

    /// Close the database connection
    async fn close(&self) -> Result<(), Error> {
        // The connection will be closed when the Mutex is dropped
        Ok(())
    }

    /// Get all traces
    async fn get_traces(&self) -> Result<Vec<Trace>, Error> {
        let conn = Arc::clone(&self.conn);

        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|_| Error::general("Database lock poisoned"))?;
            let mut stmt = conn.prepare("SELECT * FROM traces")?;
            let traces = stmt.query_map([], |row| {
                let tenant_id_str: String = row.get(1)?;
                let tenant_id = Uuid::parse_str(&tenant_id_str).unwrap_or(DEFAULT_ADMIN_TENANT_ID);

                let tags: String = row.get(5)?;
                let tags: Option<Vec<String>> = serde_json::from_str(&tags).unwrap_or_default();

                let input: String = row.get(10)?;
                let input: Option<serde_json::Value> =
                    serde_json::from_str(&input).unwrap_or_default();

                let output: String = row.get(11)?;
                let output: Option<serde_json::Value> =
                    serde_json::from_str(&output).unwrap_or_default();

                let metadata: String = row.get(12)?;
                let metadata: Option<HashMap<String, Option<serde_json::Value>>> =
                    serde_json::from_str(&metadata).unwrap_or_default();

                let timestamp: String = row.get(3)?;
                let created_at: String = row.get(13)?;
                let updated_at: String = row.get(14)?;

                Ok(Trace {
                    id: row.get(0)?,
                    tenant_id,
                    name: row.get(2)?,
                    timestamp: timestamp.parse().ok(),
                    environment: row.get(4)?,
                    tags,
                    bookmarked: row.get(6)?,
                    public: row.get(7)?,
                    release: row.get(8)?,
                    version: row.get(9)?,
                    input,
                    output,
                    metadata,
                    created_at: created_at.parse().ok(),
                    updated_at: updated_at.parse().ok(),
                    session_id: row.get(15)?,
                    user_id: row.get(16)?,
                    project_id: row.get(17)?,
                    deleted_at: row.get::<_, Option<String>>(18).ok().and_then(|s| {
                        s.and_then(|dt_str| {
                            chrono::DateTime::parse_from_rfc3339(&dt_str)
                                .ok()
                                .map(|dt| dt.with_timezone(&chrono::Utc))
                        })
                    }),
                    deleted_by: row.get::<_, Option<String>>(19).ok().and_then(|s| s),
                    deletion_reason: row
                        .get::<_, Option<String>>(20)
                        .ok()
                        .and_then(|s| s.and_then(|r| crate::models::DeletionReason::from_str(&r))),
                })
            })?;

            let mut result = Vec::new();
            for trace in traces {
                result.push(trace?);
            }

            Ok(result)
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }
    /// Get a trace by its ID
    async fn get_trace_by_id(&self, trace_id: &str) -> Result<Option<Trace>, Error> {
        let conn = Arc::clone(&self.conn);
        let trace_id = trace_id.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|_| Error::general("Database lock poisoned"))?;
            let mut stmt = conn.prepare("SELECT * FROM traces WHERE id = ?1")?;
            let trace = stmt.query_row([&trace_id], |row| {
                let tenant_id_str: String = row.get(1)?;
                let tenant_id = Uuid::parse_str(&tenant_id_str).unwrap_or(DEFAULT_ADMIN_TENANT_ID);

                let tags: String = row.get(5)?;
                let tags: Option<Vec<String>> = serde_json::from_str(&tags).unwrap_or_default();

                let input: String = row.get(10)?;
                let input: Option<serde_json::Value> =
                    serde_json::from_str(&input).unwrap_or_default();

                let output: String = row.get(11)?;
                let output: Option<serde_json::Value> =
                    serde_json::from_str(&output).unwrap_or_default();

                let metadata: String = row.get(12)?;
                let metadata: Option<HashMap<String, Option<serde_json::Value>>> =
                    serde_json::from_str(&metadata).unwrap_or_default();

                let timestamp: String = row.get(3)?;
                let created_at: String = row.get(13)?;
                let updated_at: String = row.get(14)?;

                Ok(Trace {
                    id: row.get(0)?,
                    tenant_id,
                    name: row.get(2)?,
                    timestamp: timestamp.parse().ok(),
                    environment: row.get(4)?,
                    tags,
                    bookmarked: row.get(6)?,
                    public: row.get(7)?,
                    release: row.get(8)?,
                    version: row.get(9)?,
                    input,
                    output,
                    metadata,
                    created_at: created_at.parse().ok(),
                    updated_at: updated_at.parse().ok(),
                    session_id: row.get(15)?,
                    user_id: row.get(16)?,
                    project_id: row.get(17)?,
                    deleted_at: row.get::<_, Option<String>>(18).ok().and_then(|s| {
                        s.and_then(|dt_str| {
                            chrono::DateTime::parse_from_rfc3339(&dt_str)
                                .ok()
                                .map(|dt| dt.with_timezone(&chrono::Utc))
                        })
                    }),
                    deleted_by: row.get::<_, Option<String>>(19).ok().and_then(|s| s),
                    deletion_reason: row
                        .get::<_, Option<String>>(20)
                        .ok()
                        .and_then(|s| s.and_then(|r| crate::models::DeletionReason::from_str(&r))),
                })
            });

            match trace {
                Ok(trace) => Ok(Some(trace)),
                Err(duckdb::Error::QueryReturnedNoRows) => Ok(None),
                Err(e) => Err(e.into()),
            }
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    /// Get all observations for a trace
    async fn get_observations_by_trace_id(
        &self,
        trace_id: &str,
    ) -> Result<Vec<Observation>, Error> {
        let conn = Arc::clone(&self.conn);
        let trace_id = trace_id.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|_| Error::general("Database lock poisoned"))?;
            let mut stmt = conn.prepare(
                "SELECT * FROM observations WHERE trace_id = ?1 ORDER BY start_time ASC",
            )?;

            let observations = stmt.query_map([&trace_id], |row| {
                let tenant_id_str: String = row.get(1)?;
                let tenant_id = Uuid::parse_str(&tenant_id_str).unwrap_or(DEFAULT_ADMIN_TENANT_ID);

                let metadata: String = row.get(9)?;
                let metadata: HashMap<String, Option<serde_json::Value>> =
                    serde_json::from_str(&metadata).unwrap_or_default();

                let model_parameters: String = row.get(19)?;
                let model_parameters: Option<serde_json::Value> =
                    serde_json::from_str(&model_parameters).unwrap_or_default();

                let input: String = row.get(20)?;
                let input: Option<serde_json::Value> =
                    serde_json::from_str(&input).unwrap_or_default();

                let output: String = row.get(21)?;
                let output: Option<serde_json::Value> =
                    serde_json::from_str(&output).unwrap_or_default();

                let usage_details: String = row.get(28)?;
                let usage_details: HashMap<String, i64> =
                    serde_json::from_str(&usage_details).unwrap_or_default();

                let cost_details: String = row.get(29)?;
                let cost_details: HashMap<String, f64> =
                    serde_json::from_str(&cost_details).unwrap_or_default();

                let provided_cost_details: String = row.get(30)?;
                let provided_cost_details: HashMap<String, f64> =
                    serde_json::from_str(&provided_cost_details).unwrap_or_default();

                let observation_type_str: String = row.get(5)?;
                let observation_type =
                    crate::models::ObservationType::from_str(&observation_type_str)
                        .unwrap_or(crate::models::ObservationType::Span);

                let level_str: String = row.get(12)?;
                let level = crate::models::ObservationLevel::parse(&level_str)
                    .unwrap_or(crate::models::ObservationLevel::Default);

                let start_time_str: String = row.get(6)?;
                let end_time_str: String = row.get(7)?;
                let completion_start_time_str: String = row.get(22)?;
                let created_at_str: String = row.get(15)?;
                let updated_at_str: String = row.get(16)?;

                Ok(Observation {
                    id: row.get(0)?,
                    tenant_id,
                    trace_id: row.get(2)?,
                    project_id: row.get(3)?,
                    environment: row.get(4)?,
                    observation_type,
                    start_time: start_time_str
                        .parse()
                        .map_err(|_| duckdb::Error::InvalidParameterCount(0, 0))?,
                    end_time: end_time_str.parse().ok(),
                    name: row.get(8)?,
                    metadata,
                    parent_observation_id: row.get(10)?,
                    replay_source_id: row.get(11)?,
                    level,
                    status_message: row.get(13)?,
                    version: row.get(14)?,
                    created_at: created_at_str
                        .parse()
                        .map_err(|_| duckdb::Error::InvalidParameterCount(0, 0))?,
                    updated_at: updated_at_str
                        .parse()
                        .map_err(|_| duckdb::Error::InvalidParameterCount(0, 0))?,
                    model: row.get(17)?,
                    internal_model_id: row.get(18)?,
                    model_parameters,
                    input,
                    output,
                    completion_start_time: completion_start_time_str.parse().ok(),
                    prompt_id: row.get(23)?,
                    prompt_name: row.get(24)?,
                    prompt_version: row.get(25)?,
                    latency: row.get(26)?,
                    time_to_first_token: row.get(27)?,
                    usage_details,
                    cost_details,
                    provided_cost_details,
                    input_cost: row.get(31)?,
                    output_cost: row.get(32)?,
                    total_cost: row.get(33)?,
                    input_usage: row.get(34)?,
                    output_usage: row.get(35)?,
                    total_usage: row.get(36)?,
                    trace_context: None, // Not stored in DB, only used for API propagation
                    deleted_at: row.get::<_, Option<String>>(37)?.and_then(|dt_str| {
                        chrono::DateTime::parse_from_rfc3339(&dt_str)
                            .ok()
                            .map(|dt| dt.with_timezone(&chrono::Utc))
                    }),
                    deleted_by: row.get::<_, Option<String>>(38)?,
                    deletion_reason: row
                        .get::<_, Option<String>>(39)?
                        .and_then(|r| crate::models::DeletionReason::from_str(&r)),
                })
            })?;

            let mut result = Vec::new();
            for observation in observations {
                result.push(observation?);
            }
            Ok(result)
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn get_observation_by_id(
        &self,
        observation_id: &str,
    ) -> Result<Option<Observation>, Error> {
        let conn = Arc::clone(&self.conn);
        let observation_id = observation_id.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|_| Error::general("Database lock poisoned"))?;
            let mut stmt = conn.prepare("SELECT * FROM observations WHERE id = ?1")?;

            let result = stmt.query_row([&observation_id], |row| {
                let tenant_id_str: String = row.get(1)?;
                let tenant_id = Uuid::parse_str(&tenant_id_str).unwrap_or(DEFAULT_ADMIN_TENANT_ID);

                let metadata: String = row.get(9)?;
                let metadata: HashMap<String, Option<serde_json::Value>> =
                    serde_json::from_str(&metadata).unwrap_or_default();

                let model_parameters: String = row.get(19)?;
                let model_parameters: Option<serde_json::Value> =
                    serde_json::from_str(&model_parameters).unwrap_or_default();

                let input: String = row.get(20)?;
                let input: Option<serde_json::Value> =
                    serde_json::from_str(&input).unwrap_or_default();

                let output: String = row.get(21)?;
                let output: Option<serde_json::Value> =
                    serde_json::from_str(&output).unwrap_or_default();

                let usage_details: String = row.get(28)?;
                let usage_details: HashMap<String, i64> =
                    serde_json::from_str(&usage_details).unwrap_or_default();

                let cost_details: String = row.get(29)?;
                let cost_details: HashMap<String, f64> =
                    serde_json::from_str(&cost_details).unwrap_or_default();

                let provided_cost_details: String = row.get(30)?;
                let provided_cost_details: HashMap<String, f64> =
                    serde_json::from_str(&provided_cost_details).unwrap_or_default();

                let observation_type_str: String = row.get(5)?;
                let observation_type =
                    crate::models::ObservationType::from_str(&observation_type_str)
                        .unwrap_or(crate::models::ObservationType::Span);

                let level_str: String = row.get(12)?;
                let level = crate::models::ObservationLevel::parse(&level_str)
                    .unwrap_or(crate::models::ObservationLevel::Default);

                let start_time_str: String = row.get(6)?;
                let end_time_str: String = row.get(7)?;
                let completion_start_time_str: String = row.get(22)?;
                let created_at_str: String = row.get(15)?;
                let updated_at_str: String = row.get(16)?;

                Ok(Observation {
                    id: row.get(0)?,
                    tenant_id,
                    trace_id: row.get(2)?,
                    project_id: row.get(3)?,
                    environment: row.get(4)?,
                    observation_type,
                    start_time: start_time_str
                        .parse()
                        .map_err(|_| duckdb::Error::InvalidParameterCount(0, 0))?,
                    end_time: end_time_str.parse().ok(),
                    name: row.get(8)?,
                    metadata,
                    parent_observation_id: row.get(10)?,
                    replay_source_id: row.get(11)?,
                    level,
                    status_message: row.get(13)?,
                    version: row.get(14)?,
                    created_at: created_at_str
                        .parse()
                        .map_err(|_| duckdb::Error::InvalidParameterCount(0, 0))?,
                    updated_at: updated_at_str
                        .parse()
                        .map_err(|_| duckdb::Error::InvalidParameterCount(0, 0))?,
                    model: row.get(17)?,
                    internal_model_id: row.get(18)?,
                    model_parameters,
                    input,
                    output,
                    completion_start_time: completion_start_time_str.parse().ok(),
                    prompt_id: row.get(23)?,
                    prompt_name: row.get(24)?,
                    prompt_version: row.get(25)?,
                    latency: row.get(26)?,
                    time_to_first_token: row.get(27)?,
                    usage_details,
                    cost_details,
                    provided_cost_details,
                    input_cost: row.get(31)?,
                    output_cost: row.get(32)?,
                    total_cost: row.get(33)?,
                    input_usage: row.get(34)?,
                    output_usage: row.get(35)?,
                    total_usage: row.get(36)?,
                    trace_context: None, // Not stored in DB, only used for API propagation
                    deleted_at: row.get::<_, Option<String>>(37)?.and_then(|dt_str| {
                        chrono::DateTime::parse_from_rfc3339(&dt_str)
                            .ok()
                            .map(|dt| dt.with_timezone(&chrono::Utc))
                    }),
                    deleted_by: row.get::<_, Option<String>>(38)?,
                    deletion_reason: row
                        .get::<_, Option<String>>(39)?
                        .and_then(|r| crate::models::DeletionReason::from_str(&r)),
                })
            });

            match result {
                Ok(obs) => Ok(Some(obs)),
                Err(duckdb::Error::QueryReturnedNoRows) => Ok(None),
                Err(e) => Err(e.into()),
            }
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn search_traces(
        &self,
        _error: Option<bool>,
        _min_cost: Option<f64>,
        _max_cost: Option<f64>,
        _tags: Option<Vec<String>>,
        environment: Option<String>,
        user_id: Option<String>,
        session_id: Option<String>,
        start_time: Option<chrono::DateTime<chrono::Utc>>,
        end_time: Option<chrono::DateTime<chrono::Utc>>,
        limit: Option<i64>,
    ) -> Result<Vec<Trace>, Error> {
        let conn = Arc::clone(&self.conn);

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;

            // Build WHERE clauses dynamically with inline values
            let mut where_clauses = Vec::new();

            if let Some(env) = environment {
                where_clauses.push(format!("environment = '{}'", env.replace("'", "''")));
            }

            if let Some(uid) = user_id {
                where_clauses.push(format!("user_id = '{}'", uid.replace("'", "''")));
            }

            if let Some(sid) = session_id {
                where_clauses.push(format!("session_id = '{}'", sid.replace("'", "''")));
            }

            if let Some(st) = start_time {
                where_clauses.push(format!("timestamp >= '{}'", st.to_rfc3339().replace("'", "''")));
            }

            if let Some(et) = end_time {
                where_clauses.push(format!("timestamp <= '{}'", et.to_rfc3339().replace("'", "''")));
            }

            // Build the query
            let mut query = "SELECT id, tenant_id, name, timestamp, environment, tags, bookmarked, public, release, version, input, output, metadata, created_at, updated_at, session_id, user_id, project_id, deleted_at, deleted_by, deletion_reason FROM traces".to_string();

            if !where_clauses.is_empty() {
                query.push_str(" WHERE ");
                query.push_str(&where_clauses.join(" AND "));
            }

            query.push_str(" ORDER BY timestamp DESC");

            if let Some(lim) = limit {
                query.push_str(&format!(" LIMIT {}", lim));
            }

            // Using inline values instead of parameters for simplicity
            let result: Result<Vec<Trace>, duckdb::Error> = conn.prepare(&query)
                .and_then(|mut stmt| {
                    let rows = stmt.query_map([], |row| {
                        let tenant_id_str: String = row.get(1)?;
                        let tenant_id = Uuid::parse_str(&tenant_id_str).unwrap_or(DEFAULT_ADMIN_TENANT_ID);

                        let tags_str: String = row.get(5)?;
                        let tags: Vec<String> = serde_json::from_str(&tags_str).unwrap_or_default();

                        let input_str: String = row.get(10)?;
                        let input: Option<serde_json::Value> = serde_json::from_str(&input_str).unwrap_or_default();

                        let output_str: String = row.get(11)?;
                        let output: Option<serde_json::Value> = serde_json::from_str(&output_str).unwrap_or_default();

                        let metadata_str: String = row.get(12)?;
                        let metadata: HashMap<String, serde_json::Value> = serde_json::from_str(&metadata_str).unwrap_or_default();

                        let timestamp_str: String = row.get(3)?;
                        let created_at_str: String = row.get(13)?;
                        let updated_at_str: String = row.get(14)?;

                        Ok(Trace {
                            id: row.get(0)?,
                            tenant_id,
                            name: row.get(2)?,
                            timestamp: Some(timestamp_str.parse().map_err(|_| duckdb::Error::InvalidParameterCount(0, 0))?),
                            environment: row.get(4)?,
                            tags: Some(tags),
                            bookmarked: row.get(6)?,
                            public: row.get(7)?,
                            release: row.get(8)?,
                            version: row.get(9)?,
                            input,
                            output,
                            metadata: Some(metadata.into_iter().map(|(k, v)| (k, Some(v))).collect()),
                            created_at: Some(created_at_str.parse().map_err(|_| duckdb::Error::InvalidParameterCount(0, 0))?),
                            updated_at: Some(updated_at_str.parse().map_err(|_| duckdb::Error::InvalidParameterCount(0, 0))?),
                            session_id: row.get(15)?,
                            user_id: row.get(16)?,
                            project_id: row.get(17)?,
                            deleted_at: row.get::<_, Option<String>>(18)?.and_then(|dt_str| chrono::DateTime::parse_from_rfc3339(&dt_str).ok().map(|dt| dt.with_timezone(&chrono::Utc))),
                            deleted_by: row.get::<_, Option<String>>(19)?,
                            deletion_reason: row.get::<_, Option<String>>(20)?.and_then(|r| crate::models::DeletionReason::from_str(&r)),
                        })
                    })?;

                    rows.collect()
                });

            result.map_err(|e| e.into())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn search_observations(
        &self,
        trace_id: Option<String>,
        _error: Option<bool>,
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
        let conn = Arc::clone(&self.conn);

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;

            // Build WHERE clauses dynamically
            let mut where_clauses = Vec::new();

            if let Some(tid) = &trace_id {
                where_clauses.push(format!("trace_id = '{}'", tid));
            }

            if let Some(env) = &environment {
                where_clauses.push(format!("environment = '{}'", env));
            }

            if let Some(m) = &model {
                where_clauses.push(format!("model = '{}'", m));
            }

            if let Some(ot) = &observation_type {
                where_clauses.push(format!("observation_type = '{}'", ot));
            }

            if let Some(min_c) = min_cost {
                where_clauses.push(format!("total_cost >= {}", min_c));
            }

            if let Some(max_c) = max_cost {
                where_clauses.push(format!("total_cost <= {}", max_c));
            }

            if let Some(min_l) = min_latency {
                where_clauses.push(format!("latency >= {}", min_l));
            }

            if let Some(max_l) = max_latency {
                where_clauses.push(format!("latency <= {}", max_l));
            }

            if let Some(st) = start_time {
                where_clauses.push(format!("start_time >= '{}'", st.to_rfc3339()));
            }

            if let Some(et) = end_time {
                where_clauses.push(format!("start_time <= '{}'", et.to_rfc3339()));
            }

            // Build the query
            let mut query = "SELECT id, tenant_id, trace_id, project_id, environment, observation_type, start_time, end_time, name, metadata, parent_observation_id, replay_source_id, level, status_message, version, created_at, updated_at, model, internal_model_id, model_parameters, input, output, completion_start_time, prompt_id, prompt_name, prompt_version, latency, time_to_first_token, usage_details, cost_details, provided_cost_details, input_cost, output_cost, total_cost, input_usage, output_usage, total_usage FROM observations".to_string();

            if !where_clauses.is_empty() {
                query.push_str(" WHERE ");
                query.push_str(&where_clauses.join(" AND "));
            }

            query.push_str(" ORDER BY start_time DESC");

            if let Some(lim) = limit {
                query.push_str(&format!(" LIMIT {}", lim));
            }

            let result: Result<Vec<Observation>, duckdb::Error> = conn.prepare(&query)
                .and_then(|mut stmt| {
                    let rows = stmt.query_map([], |row| {
                        let tenant_id_str: String = row.get(1)?;
                        let tenant_id = Uuid::parse_str(&tenant_id_str).unwrap_or(DEFAULT_ADMIN_TENANT_ID);

                        let metadata_str: String = row.get(9)?;
                        let metadata: HashMap<String, serde_json::Value> = serde_json::from_str(&metadata_str).unwrap_or_default();

                        let model_parameters_str: String = row.get(19)?;
                        let model_parameters: Option<serde_json::Value> = serde_json::from_str(&model_parameters_str).unwrap_or_default();

                        let input_str: String = row.get(20)?;
                        let input: Option<serde_json::Value> = serde_json::from_str(&input_str).unwrap_or_default();

                        let output: String = row.get(21)?;
                        let output: Option<serde_json::Value> = serde_json::from_str(&output).unwrap_or_default();

                        let usage_details: String = row.get(28)?;
                        let usage_details: HashMap<String, i64> = serde_json::from_str(&usage_details).unwrap_or_default();

                        let cost_details: String = row.get(29)?;
                        let cost_details: HashMap<String, f64> = serde_json::from_str(&cost_details).unwrap_or_default();

                        let provided_cost_details: String = row.get(30)?;
                        let provided_cost_details: HashMap<String, f64> = serde_json::from_str(&provided_cost_details).unwrap_or_default();

                        let observation_type_str: String = row.get(5)?;
                        let observation_type = crate::models::ObservationType::from_str(&observation_type_str)
                            .unwrap_or(crate::models::ObservationType::Span);

                        let level_str: String = row.get(12)?;
                        let level = crate::models::ObservationLevel::parse(&level_str)
                            .unwrap_or(crate::models::ObservationLevel::Default);

                        let start_time_str: String = row.get(6)?;
                        let end_time_str: String = row.get(7)?;
                        let completion_start_time_str: String = row.get(22)?;
                        let created_at_str: String = row.get(15)?;
                        let updated_at_str: String = row.get(16)?;

                        Ok(Observation {
                            id: row.get(0)?,
                            tenant_id,
                            trace_id: row.get(2)?,
                            project_id: row.get(3)?,
                            environment: row.get(4)?,
                            observation_type,
                            start_time: start_time_str.parse().map_err(|_| duckdb::Error::InvalidParameterCount(0, 0))?,
                            end_time: end_time_str.parse().ok(),
                            name: row.get(8)?,
                            metadata: metadata.into_iter().map(|(k, v)| (k, Some(v))).collect(),
                            parent_observation_id: row.get(10)?,
                            replay_source_id: row.get(11)?,
                            level,
                            status_message: row.get(13)?,
                            version: row.get(14)?,
                            created_at: created_at_str.parse().map_err(|_| duckdb::Error::InvalidParameterCount(0, 0))?,
                            updated_at: updated_at_str.parse().map_err(|_| duckdb::Error::InvalidParameterCount(0, 0))?,
                            model: row.get(17)?,
                            internal_model_id: row.get(18)?,
                            model_parameters,
                            input,
                            output,
                            completion_start_time: completion_start_time_str.parse().ok(),
                            prompt_id: row.get(23)?,
                            prompt_name: row.get(24)?,
                            prompt_version: row.get(25)?,
                            latency: row.get(26)?,
                            time_to_first_token: row.get(27)?,
                            usage_details,
                            cost_details,
                            provided_cost_details,
                            input_cost: row.get(31)?,
                            output_cost: row.get(32)?,
                            total_cost: row.get(33)?,
                            input_usage: row.get(34)?,
                            output_usage: row.get(35)?,
                            total_usage: row.get(36)?,
                            trace_context: None, // Not stored in DB, only used for API propagation
                            deleted_at: row.get::<_, Option<String>>(37)?.and_then(|dt_str| chrono::DateTime::parse_from_rfc3339(&dt_str).ok().map(|dt| dt.with_timezone(&chrono::Utc))),
                            deleted_by: row.get::<_, Option<String>>(38)?,
                            deletion_reason: row.get::<_, Option<String>>(39)?.and_then(|r| crate::models::DeletionReason::from_str(&r)),
                        })
                    })?;

                    rows.collect()
                });

            result.map_err(|e| e.into())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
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

        let conn = Arc::clone(&self.conn);
        let trace_id = trace_id.to_string();
        let deleted_by = deleted_by.to_string();
        let now = chrono::Utc::now();
        let timestamp_str = format_timestamp(now);
        let reason_str = deletion_reason_to_string(&reason);

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;
            conn.execute(
                "UPDATE traces SET deleted_at = ?1, deleted_by = ?2, deletion_reason = ?3 WHERE id = ?4 AND deleted_at IS NULL",
                [&timestamp_str, &deleted_by, &reason_str, &trace_id],
            )?;
            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn soft_delete_observation(
        &self,
        observation_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        use crate::storage::soft_delete::{deletion_reason_to_string, format_timestamp};

        let conn = Arc::clone(&self.conn);
        let observation_id = observation_id.to_string();
        let deleted_by = deleted_by.to_string();
        let now = chrono::Utc::now();
        let timestamp_str = format_timestamp(now);
        let reason_str = deletion_reason_to_string(&reason);

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;
            conn.execute(
                "UPDATE observations SET deleted_at = ?1, deleted_by = ?2, deletion_reason = ?3 WHERE id = ?4 AND deleted_at IS NULL",
                [&timestamp_str, &deleted_by, &reason_str, &observation_id],
            )?;
            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn soft_delete_score(
        &self,
        score_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        use crate::storage::soft_delete::{deletion_reason_to_string, format_timestamp};

        let conn = Arc::clone(&self.conn);
        let score_id = score_id.to_string();
        let deleted_by = deleted_by.to_string();
        let now = chrono::Utc::now();
        let timestamp_str = format_timestamp(now);
        let reason_str = deletion_reason_to_string(&reason);

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;
            conn.execute(
                "UPDATE scores SET deleted_at = ?1, deleted_by = ?2, deletion_reason = ?3 WHERE id = ?4 AND deleted_at IS NULL",
                [&timestamp_str, &deleted_by, &reason_str, &score_id],
            )?;
            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn soft_delete_session(
        &self,
        session_id: &str,
        deleted_by: &str,
        reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        use crate::storage::soft_delete::{deletion_reason_to_string, format_timestamp};

        let conn = Arc::clone(&self.conn);
        let session_id = session_id.to_string();
        let deleted_by = deleted_by.to_string();
        let now = chrono::Utc::now();
        let timestamp_str = format_timestamp(now);
        let reason_str = deletion_reason_to_string(&reason);

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;
            conn.execute(
                "UPDATE sessions SET deleted_at = ?1, deleted_by = ?2, deletion_reason = ?3 WHERE id = ?4 AND deleted_at IS NULL",
                [&timestamp_str, &deleted_by, &reason_str, &session_id],
            )?;
            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn hard_delete_trace(&self, trace_id: &str) -> Result<(), Error> {
        let conn = Arc::clone(&self.conn);
        let trace_id = trace_id.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|_| Error::general("Database lock poisoned"))?;
            conn.execute("DELETE FROM traces WHERE id = ?1", [&trace_id])?;
            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn hard_delete_observation(&self, observation_id: &str) -> Result<(), Error> {
        let conn = Arc::clone(&self.conn);
        let observation_id = observation_id.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|_| Error::general("Database lock poisoned"))?;
            conn.execute("DELETE FROM observations WHERE id = ?1", [&observation_id])?;
            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn hard_delete_score(&self, score_id: &str) -> Result<(), Error> {
        let conn = Arc::clone(&self.conn);
        let score_id = score_id.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|_| Error::general("Database lock poisoned"))?;
            conn.execute("DELETE FROM scores WHERE id = ?1", [&score_id])?;
            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn hard_delete_session(&self, session_id: &str) -> Result<(), Error> {
        let conn = Arc::clone(&self.conn);
        let session_id = session_id.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|_| Error::general("Database lock poisoned"))?;
            conn.execute("DELETE FROM sessions WHERE id = ?1", [&session_id])?;
            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn get_deleted_traces(
        &self,
        deleted_before: chrono::DateTime<chrono::Utc>,
        limit: Option<i64>,
    ) -> Result<Vec<Trace>, Error> {
        use crate::storage::soft_delete::format_timestamp;

        let conn = Arc::clone(&self.conn);
        let cutoff = format_timestamp(deleted_before);

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;

            let mut query = "SELECT id, tenant_id, name, timestamp, environment, tags, bookmarked, public, release, version, input, output, metadata, created_at, updated_at, session_id, user_id, project_id, deleted_at, deleted_by, deletion_reason FROM traces WHERE deleted_at IS NOT NULL AND deleted_at < ?1".to_string();

            if let Some(lim) = limit {
                query.push_str(&format!(" LIMIT {}", lim));
            }

            let result: Result<Vec<Trace>, duckdb::Error> = conn.prepare(&query)
                .and_then(|mut stmt| {
                    let rows = stmt.query_map([&cutoff], |row| {
                        let tenant_id_str: String = row.get(1)?;
                        let tenant_id = Uuid::parse_str(&tenant_id_str).unwrap_or(DEFAULT_ADMIN_TENANT_ID);

                        let tags: String = row.get(5)?;
                        let tags: Vec<String> = serde_json::from_str(&tags).unwrap_or_default();

                        let metadata: String = row.get(12)?;
                        let metadata: HashMap<String, Option<serde_json::Value>> = serde_json::from_str(&metadata).unwrap_or_default();

                        let input: String = row.get(10)?;
                        let input: Option<serde_json::Value> = serde_json::from_str(&input).ok();

                        let output: String = row.get(11)?;
                        let output: Option<serde_json::Value> = serde_json::from_str(&output).ok();

                        let timestamp_str: String = row.get(3)?;
                        let created_at_str: String = row.get(13)?;
                        let updated_at_str: String = row.get(14)?;

                        Ok(Trace {
                            id: row.get(0)?,
                            tenant_id,
                            name: row.get(2)?,
                            timestamp: timestamp_str.parse().ok(),
                            environment: row.get(4)?,
                            tags: Some(tags),
                            bookmarked: row.get(6)?,
                            public: row.get(7)?,
                            release: row.get(8)?,
                            version: row.get(9)?,
                            input,
                            output,
                            metadata: Some(metadata),
                            created_at: created_at_str.parse().ok(),
                            updated_at: updated_at_str.parse().ok(),
                            session_id: row.get(15)?,
                            user_id: row.get(16)?,
                            project_id: row.get(17)?,
                            deleted_at: row.get::<_, Option<String>>(18)?.and_then(|dt_str| chrono::DateTime::parse_from_rfc3339(&dt_str).ok().map(|dt| dt.with_timezone(&chrono::Utc))),
                            deleted_by: row.get::<_, Option<String>>(19)?,
                            deletion_reason: row.get::<_, Option<String>>(20)?.and_then(|r| crate::models::DeletionReason::from_str(&r)),
                        })
                    })?;

                    rows.collect()
                });

            result.map_err(|e| e.into())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn get_deleted_observations(
        &self,
        deleted_before: chrono::DateTime<chrono::Utc>,
        limit: Option<i64>,
    ) -> Result<Vec<Observation>, Error> {
        use crate::storage::soft_delete::format_timestamp;

        let _cutoff = format_timestamp(deleted_before);

        let mut _query = "SELECT id, trace_id, project_id FROM observations WHERE deleted_at IS NOT NULL AND deleted_at < ?1".to_string();

        if let Some(lim) = limit {
            _query.push_str(&format!(" LIMIT {}", lim));
        }

        // Return minimal data for deletion candidates
        // Full query would be too complex for this use case
        Ok(Vec::new()) // TODO: Implement if needed
    }

    async fn restore_trace(&self, trace_id: &str) -> Result<(), Error> {
        let conn = Arc::clone(&self.conn);
        let trace_id = trace_id.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;
            conn.execute(
                "UPDATE traces SET deleted_at = NULL, deleted_by = NULL, deletion_reason = NULL WHERE id = ?1",
                [&trace_id],
            )?;
            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn restore_observation(&self, observation_id: &str) -> Result<(), Error> {
        let conn = Arc::clone(&self.conn);
        let observation_id = observation_id.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;
            conn.execute(
                "UPDATE observations SET deleted_at = NULL, deleted_by = NULL, deletion_reason = NULL WHERE id = ?1",
                [&observation_id],
            )?;
            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    // ============================================================================
    // Share Link Methods
    // ============================================================================

    async fn create_share_link(&self, share_link: &ShareLink) -> Result<(), Error> {
        let conn = Arc::clone(&self.conn);
        let link = share_link.clone();

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;
            conn.execute(
                "INSERT INTO share_links (id, trace_id, tenant_id, created_by, title, highlight_span_id, expires_at, is_active, access_count, last_accessed_at, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                duckdb::params![
                    link.id,
                    link.trace_id,
                    link.tenant_id.to_string(),
                    link.created_by,
                    link.title,
                    link.highlight_span_id,
                    link.expires_at.map(|d| d.to_rfc3339()),
                    link.is_active,
                    link.access_count,
                    link.last_accessed_at.map(|d| d.to_rfc3339()),
                    link.created_at.to_rfc3339(),
                ],
            )?;
            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn get_share_link(&self, link_id: &str) -> Result<Option<ShareLink>, Error> {
        let conn = Arc::clone(&self.conn);
        let link_id = link_id.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;
            let mut stmt = conn.prepare(
                "SELECT id, trace_id, tenant_id, created_by, title, highlight_span_id, expires_at, is_active, access_count, last_accessed_at, created_at
                 FROM share_links WHERE id = ?1"
            )?;

            let mut rows = stmt.query([&link_id])?;
            if let Some(row) = rows.next()? {
                Ok(Some(ShareLink {
                    id: row.get(0)?,
                    trace_id: row.get(1)?,
                    tenant_id: row.get::<_, String>(2)?.parse().unwrap_or(DEFAULT_ADMIN_TENANT_ID),
                    created_by: row.get(3)?,
                    title: row.get(4)?,
                    highlight_span_id: row.get(5)?,
                    expires_at: row.get::<_, Option<String>>(6)?
                        .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                        .map(|d| d.with_timezone(&chrono::Utc)),
                    is_active: row.get(7)?,
                    access_count: row.get(8)?,
                    last_accessed_at: row.get::<_, Option<String>>(9)?
                        .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                        .map(|d| d.with_timezone(&chrono::Utc)),
                    created_at: row.get::<_, String>(10)?
                        .parse::<chrono::DateTime<chrono::Utc>>()
                        .unwrap_or_else(|_| chrono::Utc::now()),
                }))
            } else {
                Ok(None)
            }
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn get_share_links_for_trace(&self, trace_id: &str) -> Result<Vec<ShareLink>, Error> {
        let conn = Arc::clone(&self.conn);
        let trace_id = trace_id.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;
            let mut stmt = conn.prepare(
                "SELECT id, trace_id, tenant_id, created_by, title, highlight_span_id, expires_at, is_active, access_count, last_accessed_at, created_at
                 FROM share_links WHERE trace_id = ?1 ORDER BY created_at DESC"
            )?;

            let mut links = Vec::new();
            let mut rows = stmt.query([&trace_id])?;
            while let Some(row) = rows.next()? {
                links.push(ShareLink {
                    id: row.get(0)?,
                    trace_id: row.get(1)?,
                    tenant_id: row.get::<_, String>(2)?.parse().unwrap_or(DEFAULT_ADMIN_TENANT_ID),
                    created_by: row.get(3)?,
                    title: row.get(4)?,
                    highlight_span_id: row.get(5)?,
                    expires_at: row.get::<_, Option<String>>(6)?
                        .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                        .map(|d| d.with_timezone(&chrono::Utc)),
                    is_active: row.get(7)?,
                    access_count: row.get(8)?,
                    last_accessed_at: row.get::<_, Option<String>>(9)?
                        .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                        .map(|d| d.with_timezone(&chrono::Utc)),
                    created_at: row.get::<_, String>(10)?
                        .parse::<chrono::DateTime<chrono::Utc>>()
                        .unwrap_or_else(|_| chrono::Utc::now()),
                });
            }
            Ok(links)
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn revoke_share_link(&self, link_id: &str) -> Result<(), Error> {
        let conn = Arc::clone(&self.conn);
        let link_id = link_id.to_string();

        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|_| Error::general("Database lock poisoned"))?;
            conn.execute(
                "UPDATE share_links SET is_active = FALSE WHERE id = ?1",
                [&link_id],
            )?;
            Ok(())
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn record_share_link_access(&self, link_id: &str) -> Result<bool, Error> {
        let conn = Arc::clone(&self.conn);
        let link_id = link_id.to_string();
        let now = chrono::Utc::now().to_rfc3339();

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;

            // Check if link is active and not expired
            let mut stmt = conn.prepare(
                "SELECT is_active, expires_at FROM share_links WHERE id = ?1"
            )?;
            let mut rows = stmt.query([&link_id])?;

            if let Some(row) = rows.next()? {
                let is_active: bool = row.get(0)?;
                let expires_at: Option<String> = row.get(1)?;

                if !is_active {
                    return Ok(false);
                }

                // Check expiration
                if let Some(exp) = expires_at {
                    if let Ok(exp_time) = chrono::DateTime::parse_from_rfc3339(&exp) {
                        if exp_time < chrono::Utc::now() {
                            // Auto-deactivate expired link
                            conn.execute(
                                "UPDATE share_links SET is_active = FALSE WHERE id = ?1",
                                [&link_id],
                            )?;
                            return Ok(false);
                        }
                    }
                }

                // Record access
                conn.execute(
                    "UPDATE share_links SET access_count = access_count + 1, last_accessed_at = ?1 WHERE id = ?2",
                    [&now, &link_id],
                )?;
                Ok(true)
            } else {
                Ok(false)
            }
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    async fn cleanup_expired_share_links(&self) -> Result<i64, Error> {
        let conn = Arc::clone(&self.conn);
        let now = chrono::Utc::now().to_rfc3339();

        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().map_err(|_| Error::general("Database lock poisoned"))?;
            let count = conn.execute(
                "UPDATE share_links SET is_active = FALSE WHERE is_active = TRUE AND expires_at IS NOT NULL AND expires_at < ?1",
                [&now],
            )?;
            Ok(count as i64)
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }

    // ============================================================================
    // SQL Query Execution (Read-only)
    // ============================================================================

    async fn execute_sql(&self, sql: &str) -> Result<serde_json::Value, Error> {
        let conn = Arc::clone(&self.conn);
        let sql = sql.to_string();

        tokio::task::spawn_blocking(move || {
            // Security: Only allow SELECT statements (read-only)
            let trimmed = sql.trim().to_uppercase();
            if !trimmed.starts_with("SELECT")
                && !trimmed.starts_with("WITH")
                && !trimmed.starts_with("EXPLAIN")
            {
                return Err(Error::general(
                    "Only SELECT, WITH, and EXPLAIN statements are allowed",
                ));
            }

            // Block dangerous keywords that could modify data
            let dangerous_keywords = [
                "INSERT", "UPDATE", "DELETE", "DROP", "CREATE", "ALTER", "TRUNCATE", "GRANT",
                "REVOKE",
            ];
            for keyword in &dangerous_keywords {
                if trimmed.contains(keyword) {
                    return Err(Error::general(format!(
                        "SQL statement contains forbidden keyword: {}",
                        keyword
                    )));
                }
            }

            let conn = conn
                .lock()
                .map_err(|_| Error::general("Database lock poisoned"))?;
            let mut stmt = conn.prepare(&sql)?;

            // Get column names
            let column_count = stmt.column_count();
            let column_names: Vec<String> = (0..column_count)
                .map(|i| {
                    stmt.column_name(i)
                        .map_or("".to_string(), |s| s.to_string())
                })
                .collect();

            // Execute query and collect results
            let mut rows_data: Vec<serde_json::Value> = Vec::new();
            let mut rows = stmt.query([])?;

            let mut row_count = 0;
            const MAX_ROWS: usize = 10000;

            while let Some(row) = rows.next()? {
                if row_count >= MAX_ROWS {
                    break;
                }

                let mut row_obj = serde_json::Map::new();
                for (i, col_name) in column_names.iter().enumerate() {
                    // Try to get value as different types
                    let value: serde_json::Value = if let Ok(v) = row.get::<_, Option<String>>(i) {
                        match v {
                            Some(s) => {
                                // Try to parse as JSON first (for metadata fields)
                                if let Ok(json_val) = serde_json::from_str::<serde_json::Value>(&s)
                                {
                                    json_val
                                } else {
                                    serde_json::Value::String(s)
                                }
                            }
                            None => serde_json::Value::Null,
                        }
                    } else if let Ok(v) = row.get::<_, Option<i64>>(i) {
                        match v {
                            Some(n) => serde_json::Value::Number(n.into()),
                            None => serde_json::Value::Null,
                        }
                    } else if let Ok(v) = row.get::<_, Option<f64>>(i) {
                        match v {
                            Some(n) => serde_json::Number::from_f64(n)
                                .map(serde_json::Value::Number)
                                .unwrap_or(serde_json::Value::Null),
                            None => serde_json::Value::Null,
                        }
                    } else if let Ok(v) = row.get::<_, Option<bool>>(i) {
                        match v {
                            Some(b) => serde_json::Value::Bool(b),
                            None => serde_json::Value::Null,
                        }
                    } else {
                        serde_json::Value::Null
                    };

                    row_obj.insert(col_name.clone(), value);
                }
                rows_data.push(serde_json::Value::Object(row_obj));
                row_count += 1;
            }

            Ok(serde_json::json!({
                "columns": column_names,
                "rows": rows_data,
                "row_count": row_count,
                "truncated": row_count >= MAX_ROWS,
            }))
        })
        .await
        .map_err(|e| Error::general(format!("Task join error: {}", e)))?
    }
}

impl Drop for DuckDBDatabase {
    fn drop(&mut self) {
        // DuckDB Connection automatically closes when dropped
        // This is a best-effort cleanup notification
        tracing::debug!("DuckDBDatabase connection closing");
    }
}
