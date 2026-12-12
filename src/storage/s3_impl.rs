//! S3 + Parquet storage implementation for production cloud mode
//!
//! This module provides S3-backed storage with Parquet format, compaction,
//! and tiered storage (hot/warm/cold).

use crate::error::Error;
use crate::models::{Observation, Score, Session, Trace};
use crate::storage::parquet::{ParquetConfig, ParquetObservationWriter, ParquetTraceWriter};
use crate::storage::traits::Database;
use async_trait::async_trait;
use aws_config::BehaviorVersion;
use aws_sdk_s3::Client as S3Client;
use chrono::{DateTime, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;

/// S3 storage configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct S3Config {
    /// S3 bucket name
    pub bucket: String,
    /// S3 region
    pub region: String,
    /// S3 endpoint (for MinIO/LocalStack)
    pub endpoint: Option<String>,
    /// Prefix for all keys (e.g., "llmtrace/")
    pub prefix: String,
    /// Buffer size before flushing to S3
    #[serde(default = "default_buffer_size")]
    pub buffer_size: usize,
    /// Maximum file size before compaction (bytes)
    #[serde(default = "default_max_file_size")]
    pub max_file_size: usize,
    /// Parquet configuration (not serialized, uses defaults)
    #[serde(skip, default)]
    pub parquet_config: ParquetConfig,
}

fn default_buffer_size() -> usize {
    100_000
}

fn default_max_file_size() -> usize {
    512 * 1024 * 1024
}

impl Default for S3Config {
    fn default() -> Self {
        Self {
            bucket: "llmtrace".to_string(),
            region: "us-east-1".to_string(),
            endpoint: None,
            prefix: "".to_string(),
            buffer_size: 100_000,             // 100K records
            max_file_size: 512 * 1024 * 1024, // 512MB
            parquet_config: ParquetConfig::default(),
        }
    }
}

/// S3 + Parquet storage implementation
pub struct S3Storage {
    /// S3 client
    client: S3Client,
    /// Configuration
    config: S3Config,
    /// In-memory buffer for batching
    trace_buffer: Arc<Mutex<Vec<Trace>>>,
    observation_buffer: Arc<Mutex<Vec<Observation>>>,
}

impl S3Storage {
    /// Create a new S3 storage instance
    pub async fn new(config: S3Config) -> Result<Self, Error> {
        // Load AWS config
        let aws_config = aws_config::defaults(BehaviorVersion::latest())
            .region(aws_config::Region::new(config.region.clone()))
            .load()
            .await;

        // Override endpoint if specified (for MinIO/LocalStack)
        let client = if let Some(endpoint) = &config.endpoint {
            S3Client::from_conf(
                aws_sdk_s3::Config::builder()
                    .behavior_version(BehaviorVersion::latest())
                    .region(aws_config::Region::new(config.region.clone()))
                    .endpoint_url(endpoint)
                    .force_path_style(true) // Required for MinIO
                    .build(),
            )
        } else {
            S3Client::new(&aws_config)
        };

        Ok(Self {
            client,
            config,
            trace_buffer: Arc::new(Mutex::new(Vec::new())),
            observation_buffer: Arc::new(Mutex::new(Vec::new())),
        })
    }

    /// Generate S3 key for trace partition
    fn trace_partition_key(&self, project_id: &str, date: &str, hour: u32) -> String {
        format!(
            "{}warm/traces/project={}/date={}/hour={:02}/{}.parquet",
            self.config.prefix,
            project_id,
            date,
            hour,
            Uuid::new_v4()
        )
    }

    /// Generate S3 key for observation partition
    fn observation_partition_key(&self, project_id: &str, date: &str, hour: u32) -> String {
        format!(
            "{}warm/observations/project={}/date={}/hour={:02}/{}.parquet",
            self.config.prefix,
            project_id,
            date,
            hour,
            Uuid::new_v4()
        )
    }

    /// Generate S3 key for large blob
    fn blob_key(&self, entity_type: &str, entity_id: &str, blob_type: &str) -> String {
        format!(
            "{}blobs/{}/{}/{}.json",
            self.config.prefix, entity_type, entity_id, blob_type
        )
    }

    /// Check if a value is too large to store inline (> 64KB)
    fn is_large_blob(value: &serde_json::Value) -> bool {
        serde_json::to_string(value)
            .map(|s| s.len() > 64 * 1024)
            .unwrap_or(false)
    }

    /// Store large blob in S3 and return reference
    async fn store_large_blob(
        &self,
        entity_type: &str,
        entity_id: &str,
        blob_type: &str,
        data: &serde_json::Value,
    ) -> Result<String, Error> {
        let key = self.blob_key(entity_type, entity_id, blob_type);
        let body = serde_json::to_vec(data)
            .map_err(|e| Error::General(format!("Failed to serialize blob: {}", e)))?;

        self.client
            .put_object()
            .bucket(&self.config.bucket)
            .key(&key)
            .body(body.into())
            .content_type("application/json")
            .send()
            .await
            .map_err(|e| Error::General(format!("Failed to upload blob to S3: {}", e)))?;

        Ok(format!("s3://{}/{}", self.config.bucket, key))
    }

    /// Retrieve large blob from S3
    #[allow(dead_code)] // Part of planned S3 storage implementation
    async fn get_large_blob(&self, s3_ref: &str) -> Result<serde_json::Value, Error> {
        // Parse S3 reference (s3://bucket/key)
        let parts: Vec<&str> = s3_ref
            .strip_prefix("s3://")
            .unwrap_or(s3_ref)
            .split('/')
            .collect();
        if parts.len() < 2 {
            return Err(Error::General(format!("Invalid S3 reference: {}", s3_ref)));
        }

        let bucket = parts[0];
        let key = parts[1..].join("/");

        let response = self
            .client
            .get_object()
            .bucket(bucket)
            .key(&key)
            .send()
            .await
            .map_err(|e| Error::General(format!("Failed to get blob from S3: {}", e)))?;

        let body = response
            .body
            .collect()
            .await
            .map_err(|e| Error::General(format!("Failed to read S3 response: {}", e)))?;

        serde_json::from_slice(&body.into_bytes())
            .map_err(|e| Error::General(format!("Failed to deserialize blob: {}", e)))
    }

    /// Flush traces to S3 as Parquet
    async fn flush_traces(&self) -> Result<(), Error> {
        let mut buffer = self.trace_buffer.lock().await;

        if buffer.is_empty() {
            return Ok(());
        }

        // Group traces by project and date/hour
        let mut partitions: HashMap<(String, String, u32), Vec<Trace>> = HashMap::new();

        for trace in buffer.drain(..) {
            let project_id = trace
                .project_id
                .clone()
                .unwrap_or_else(|| "default".to_string());
            let timestamp = trace.timestamp.unwrap_or_else(Utc::now);
            let date = timestamp.format("%Y-%m-%d").to_string();
            let hour = timestamp.hour();

            partitions
                .entry((project_id, date, hour))
                .or_default()
                .push(trace);
        }

        // Write each partition to S3
        for ((project_id, date, hour), traces) in partitions {
            let key = self.trace_partition_key(&project_id, &date, hour);

            // Convert to Parquet in memory
            let mut parquet_buffer = Vec::new();
            {
                let mut writer = ParquetTraceWriter::new(
                    &mut parquet_buffer,
                    self.config.parquet_config.clone(),
                    traces.len(),
                )?;

                for trace in traces {
                    writer.write(trace)?;
                }

                writer.close()?;
            }

            // Upload to S3
            self.client
                .put_object()
                .bucket(&self.config.bucket)
                .key(&key)
                .body(parquet_buffer.into())
                .content_type("application/parquet")
                .send()
                .await
                .map_err(|e| Error::General(format!("Failed to upload Parquet to S3: {}", e)))?;
        }

        Ok(())
    }

    /// Flush observations to S3 as Parquet
    async fn flush_observations(&self) -> Result<(), Error> {
        let mut buffer = self.observation_buffer.lock().await;

        if buffer.is_empty() {
            return Ok(());
        }

        // Group observations by project and date/hour
        let mut partitions: HashMap<(String, String, u32), Vec<Observation>> = HashMap::new();

        for observation in buffer.drain(..) {
            let project_id = observation.project_id.clone();
            let timestamp = observation.start_time;
            let date = timestamp.format("%Y-%m-%d").to_string();
            let hour = timestamp.hour();

            partitions
                .entry((project_id, date, hour))
                .or_default()
                .push(observation);
        }

        // Write each partition to S3
        for ((project_id, date, hour), observations) in partitions {
            let key = self.observation_partition_key(&project_id, &date, hour);

            // Convert to Parquet in memory
            let mut parquet_buffer = Vec::new();
            {
                let mut writer = ParquetObservationWriter::new(
                    &mut parquet_buffer,
                    self.config.parquet_config.clone(),
                    observations.len(),
                )?;

                for observation in observations {
                    writer.write(observation)?;
                }

                writer.close()?;
            }

            // Upload to S3
            self.client
                .put_object()
                .bucket(&self.config.bucket)
                .key(&key)
                .body(parquet_buffer.into())
                .content_type("application/parquet")
                .send()
                .await
                .map_err(|e| {
                    Error::General(format!("Failed to upload observation Parquet to S3: {}", e))
                })?;
        }

        Ok(())
    }

    /// List S3 objects with a prefix
    #[allow(dead_code)] // Part of planned S3 storage implementation
    async fn list_objects(&self, prefix: &str) -> Result<Vec<String>, Error> {
        let mut keys = Vec::new();
        let mut continuation_token: Option<String> = None;

        loop {
            let mut request = self
                .client
                .list_objects_v2()
                .bucket(&self.config.bucket)
                .prefix(prefix);

            if let Some(token) = continuation_token {
                request = request.continuation_token(token);
            }

            let response = request
                .send()
                .await
                .map_err(|e| Error::General(format!("Failed to list S3 objects: {}", e)))?;

            if let Some(contents) = response.contents {
                for object in contents {
                    if let Some(key) = object.key {
                        keys.push(key);
                    }
                }
            }

            if response.is_truncated.unwrap_or(false) {
                continuation_token = response.next_continuation_token;
            } else {
                break;
            }
        }

        Ok(keys)
    }
}

#[async_trait]
impl Database for S3Storage {
    async fn store_trace(&self, trace: &Trace) -> Result<(), Error> {
        let mut trace = trace.clone();

        // Handle large blobs
        if let Some(ref input) = trace.input {
            if Self::is_large_blob(input) {
                let s3_ref = self
                    .store_large_blob("traces", &trace.id, "input", input)
                    .await?;
                trace.input = Some(serde_json::Value::String(s3_ref));
            }
        }

        if let Some(ref output) = trace.output {
            if Self::is_large_blob(output) {
                let s3_ref = self
                    .store_large_blob("traces", &trace.id, "output", output)
                    .await?;
                trace.output = Some(serde_json::Value::String(s3_ref));
            }
        }

        // Add to buffer
        let mut buffer = self.trace_buffer.lock().await;
        buffer.push(trace);

        // Flush if buffer is full
        if buffer.len() >= self.config.buffer_size {
            drop(buffer); // Release lock before flushing
            self.flush_traces().await?;
        }

        Ok(())
    }

    async fn store_observation(&self, observation: &Observation) -> Result<(), Error> {
        let mut observation = observation.clone();

        // Handle large blobs
        if let Some(ref input) = observation.input {
            if Self::is_large_blob(input) {
                let s3_ref = self
                    .store_large_blob("observations", &observation.id, "input", input)
                    .await?;
                observation.input = Some(serde_json::Value::String(s3_ref));
            }
        }

        if let Some(ref output) = observation.output {
            if Self::is_large_blob(output) {
                let s3_ref = self
                    .store_large_blob("observations", &observation.id, "output", output)
                    .await?;
                observation.output = Some(serde_json::Value::String(s3_ref));
            }
        }

        // Add to buffer
        let mut buffer = self.observation_buffer.lock().await;
        buffer.push(observation);

        // Flush if buffer is full
        if buffer.len() >= self.config.buffer_size {
            drop(buffer); // Release lock before flushing
            self.flush_observations().await?;
        }

        Ok(())
    }

    async fn store_score(&self, _score: &Score) -> Result<(), Error> {
        // Scores are typically stored in the hot tier (ClickHouse/DuckDB) for querying
        // S3 is used for warm/cold storage of bulk trace/observation data
        Ok(())
    }

    async fn store_session(&self, _session: &Session) -> Result<(), Error> {
        // Sessions are typically stored in the hot tier
        Ok(())
    }

    async fn get_traces(&self) -> Result<Vec<Trace>, Error> {
        // First check in-memory buffer
        let buffer = self.trace_buffer.lock().await;
        if !buffer.is_empty() {
            return Ok(buffer.clone());
        }
        drop(buffer);

        // For S3 storage, querying all traces is expensive and typically not recommended
        // Use search_traces with filters instead, or integrate with DuckDB/ClickHouse
        // Return empty for now - full scan should be done via Hybrid storage
        Ok(Vec::new())
    }

    async fn get_trace_by_id(&self, trace_id: &str) -> Result<Option<Trace>, Error> {
        // First check in-memory buffer
        let buffer = self.trace_buffer.lock().await;
        for trace in buffer.iter() {
            if trace.id == trace_id {
                return Ok(Some(trace.clone()));
            }
        }
        drop(buffer);

        // For S3, we'd need to scan Parquet files which is expensive
        // This should be handled by the hybrid storage layer with DuckDB cache
        Ok(None)
    }

    async fn get_observations_by_trace_id(
        &self,
        trace_id: &str,
    ) -> Result<Vec<Observation>, Error> {
        // First check in-memory buffer
        let buffer = self.observation_buffer.lock().await;
        let results: Vec<Observation> = buffer
            .iter()
            .filter(|o| o.trace_id.as_deref() == Some(trace_id))
            .cloned()
            .collect();
        drop(buffer);

        // For complete results, integrate with hybrid storage
        Ok(results)
    }

    async fn get_observation_by_id(
        &self,
        observation_id: &str,
    ) -> Result<Option<Observation>, Error> {
        // First check in-memory buffer
        let buffer = self.observation_buffer.lock().await;
        for observation in buffer.iter() {
            if observation.id == observation_id {
                return Ok(Some(observation.clone()));
            }
        }
        drop(buffer);

        // For S3, scanning is expensive - use hybrid storage
        Ok(None)
    }

    async fn flush(&self) -> Result<(), Error> {
        self.flush_traces().await?;
        self.flush_observations().await?;
        Ok(())
    }

    async fn close(&self) -> Result<(), Error> {
        self.flush().await?;
        Ok(())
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
        // Update in-buffer traces (Parquet files are immutable once written)
        let mut buffer = self.trace_buffer.lock().await;
        for trace in buffer.iter_mut() {
            if trace.id == id {
                if let Some(n) = name {
                    trace.name = Some(n);
                }
                if let Some(u) = user_id {
                    trace.user_id = Some(u);
                }
                if let Some(m) = metadata {
                    if let Some(obj) = m.as_object() {
                        trace.metadata = Some(
                            obj.iter()
                                .map(|(k, v)| (k.clone(), Some(v.clone())))
                                .collect(),
                        );
                    }
                }
                if let Some(t) = tags {
                    trace.tags = Some(t);
                }
                if let Some(p) = public {
                    trace.public = Some(p);
                }
                return Ok(());
            }
        }
        // Note: Updates to flushed Parquet data not supported (use hybrid storage)
        Ok(())
    }

    async fn update_observation(
        &self,
        id: &str,
        end_time: Option<DateTime<Utc>>,
        output: Option<serde_json::Value>,
        metadata: Option<serde_json::Value>,
        status_message: Option<String>,
        usage_details: Option<serde_json::Value>,
        cost_details: Option<serde_json::Value>,
        latency: Option<f64>,
        time_to_first_token: Option<f64>,
    ) -> Result<(), Error> {
        // Update in-buffer observations (Parquet files are immutable once written)
        let mut buffer = self.observation_buffer.lock().await;
        for obs in buffer.iter_mut() {
            if obs.id == id {
                if let Some(t) = end_time {
                    obs.end_time = Some(t);
                }
                if let Some(o) = output {
                    obs.output = Some(o);
                }
                if let Some(m) = metadata {
                    if let Some(obj) = m.as_object() {
                        for (k, v) in obj {
                            obs.metadata.insert(k.clone(), Some(v.clone()));
                        }
                    }
                }
                if let Some(s) = status_message {
                    obs.status_message = Some(s);
                }
                if let Some(u) = usage_details {
                    if let Some(obj) = u.as_object() {
                        for (k, v) in obj {
                            if let Some(n) = v.as_i64() {
                                obs.usage_details.insert(k.clone(), n);
                            }
                        }
                    }
                }
                if let Some(c) = cost_details {
                    if let Some(obj) = c.as_object() {
                        for (k, v) in obj {
                            if let Some(n) = v.as_f64() {
                                obs.cost_details.insert(k.clone(), n);
                            }
                        }
                    }
                }
                if let Some(l) = latency {
                    obs.latency = Some(l);
                }
                if let Some(ttft) = time_to_first_token {
                    obs.time_to_first_token = Some(ttft);
                }
                return Ok(());
            }
        }
        // Note: Updates to flushed Parquet data not supported (use hybrid storage)
        Ok(())
    }

    async fn search_traces(
        &self,
        _error: Option<bool>,
        _min_cost: Option<f64>,
        _max_cost: Option<f64>,
        tags: Option<Vec<String>>,
        environment: Option<String>,
        user_id: Option<String>,
        session_id: Option<String>,
        start_time: Option<DateTime<Utc>>,
        end_time: Option<DateTime<Utc>>,
        limit: Option<i64>,
    ) -> Result<Vec<Trace>, Error> {
        // Search in-memory buffer (S3 Parquet search requires DuckDB httpfs)
        let buffer = self.trace_buffer.lock().await;
        let mut results: Vec<Trace> = buffer
            .iter()
            .filter(|t| {
                // Filter by environment
                if let Some(ref env) = environment {
                    if t.environment.as_deref() != Some(env.as_str()) {
                        return false;
                    }
                }
                // Filter by user_id
                if let Some(ref uid) = user_id {
                    if t.user_id.as_deref() != Some(uid.as_str()) {
                        return false;
                    }
                }
                // Filter by session_id
                if let Some(ref sid) = session_id {
                    if t.session_id.as_deref() != Some(sid.as_str()) {
                        return false;
                    }
                }
                // Filter by tags
                if let Some(ref search_tags) = tags {
                    if let Some(ref trace_tags) = t.tags {
                        if !search_tags.iter().all(|st| trace_tags.contains(st)) {
                            return false;
                        }
                    } else {
                        return false;
                    }
                }
                // Filter by time range
                if let Some(ref ts) = t.timestamp {
                    if let Some(ref st) = start_time {
                        if ts < st {
                            return false;
                        }
                    }
                    if let Some(ref et) = end_time {
                        if ts > et {
                            return false;
                        }
                    }
                }
                true
            })
            .cloned()
            .collect();

        // Apply limit
        if let Some(lim) = limit {
            results.truncate(lim as usize);
        }

        Ok(results)
    }

    async fn search_observations(
        &self,
        trace_id: Option<String>,
        _error: Option<bool>,
        _min_cost: Option<f64>,
        _max_cost: Option<f64>,
        min_latency: Option<f64>,
        max_latency: Option<f64>,
        model: Option<String>,
        observation_type: Option<String>,
        environment: Option<String>,
        start_time: Option<DateTime<Utc>>,
        end_time: Option<DateTime<Utc>>,
        limit: Option<i64>,
    ) -> Result<Vec<Observation>, Error> {
        // Search in-memory buffer (S3 Parquet search requires DuckDB httpfs)
        let buffer = self.observation_buffer.lock().await;
        let mut results: Vec<Observation> = buffer
            .iter()
            .filter(|o| {
                // Filter by trace_id
                if let Some(ref tid) = trace_id {
                    if o.trace_id.as_deref() != Some(tid.as_str()) {
                        return false;
                    }
                }
                // Filter by environment
                if let Some(ref env) = environment {
                    if o.environment != *env {
                        return false;
                    }
                }
                // Filter by model
                if let Some(ref m) = model {
                    if o.model.as_deref() != Some(m.as_str()) {
                        return false;
                    }
                }
                // Filter by observation_type
                if let Some(ref ot) = observation_type {
                    if o.observation_type.to_string() != *ot {
                        return false;
                    }
                }
                // Filter by latency
                if let Some(min_lat) = min_latency {
                    if o.latency.map(|l| l < min_lat).unwrap_or(true) {
                        return false;
                    }
                }
                if let Some(max_lat) = max_latency {
                    if o.latency.map(|l| l > max_lat).unwrap_or(false) {
                        return false;
                    }
                }
                // Filter by time range
                if let Some(ref st) = start_time {
                    if o.start_time < *st {
                        return false;
                    }
                }
                if let Some(ref et) = end_time {
                    if o.start_time > *et {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect();

        // Apply limit
        if let Some(lim) = limit {
            results.truncate(lim as usize);
        }

        Ok(results)
    }

    // Soft delete methods (not applicable for S3 warm/cold tier - handled by hot tier)
    async fn soft_delete_trace(
        &self,
        _trace_id: &str,
        _deleted_by: &str,
        _reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        Err(Error::General(
            "Soft delete not supported for S3 storage (warm/cold tier)".to_string(),
        ))
    }

    async fn soft_delete_observation(
        &self,
        _observation_id: &str,
        _deleted_by: &str,
        _reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        Err(Error::General(
            "Soft delete not supported for S3 storage (warm/cold tier)".to_string(),
        ))
    }

    async fn soft_delete_score(
        &self,
        _score_id: &str,
        _deleted_by: &str,
        _reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        Err(Error::General(
            "Soft delete not supported for S3 storage (warm/cold tier)".to_string(),
        ))
    }

    async fn soft_delete_session(
        &self,
        _session_id: &str,
        _deleted_by: &str,
        _reason: crate::models::DeletionReason,
    ) -> Result<(), Error> {
        Err(Error::General(
            "Soft delete not supported for S3 storage (warm/cold tier)".to_string(),
        ))
    }

    async fn hard_delete_trace(&self, _trace_id: &str) -> Result<(), Error> {
        // TODO: Implement (delete from Parquet files and rewrite)
        Err(Error::General(
            "Hard delete not yet implemented for S3 storage".to_string(),
        ))
    }

    async fn hard_delete_observation(&self, _observation_id: &str) -> Result<(), Error> {
        // TODO: Implement
        Err(Error::General(
            "Hard delete not yet implemented for S3 storage".to_string(),
        ))
    }

    async fn hard_delete_score(&self, _score_id: &str) -> Result<(), Error> {
        // TODO: Implement
        Err(Error::General(
            "Hard delete not yet implemented for S3 storage".to_string(),
        ))
    }

    async fn hard_delete_session(&self, _session_id: &str) -> Result<(), Error> {
        // TODO: Implement
        Err(Error::General(
            "Hard delete not yet implemented for S3 storage".to_string(),
        ))
    }

    async fn get_deleted_traces(
        &self,
        _deleted_before: chrono::DateTime<chrono::Utc>,
        _limit: Option<i64>,
    ) -> Result<Vec<Trace>, Error> {
        // Not applicable for S3 warm/cold tier
        Ok(Vec::new())
    }

    async fn get_deleted_observations(
        &self,
        _deleted_before: chrono::DateTime<chrono::Utc>,
        _limit: Option<i64>,
    ) -> Result<Vec<Observation>, Error> {
        // Not applicable for S3 warm/cold tier
        Ok(Vec::new())
    }

    async fn restore_trace(&self, _trace_id: &str) -> Result<(), Error> {
        Err(Error::General(
            "Restore not supported for S3 storage (warm/cold tier)".to_string(),
        ))
    }

    async fn restore_observation(&self, _observation_id: &str) -> Result<(), Error> {
        Err(Error::General(
            "Restore not supported for S3 storage (warm/cold tier)".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_s3_config_default() {
        let config = S3Config::default();
        assert_eq!(config.bucket, "llmtrace");
        assert_eq!(config.buffer_size, 100_000);
    }

    #[test]
    #[ignore = "Requires S3 mocking - S3Client cannot be constructed in unit tests"]
    fn test_partition_key_format() {
        // This test is disabled until we have proper S3 mocking
        // TODO: Implement S3 client mocking to test partition key generation
    }
}
