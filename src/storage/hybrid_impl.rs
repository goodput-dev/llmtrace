//! Hybrid S3 + DuckDB storage implementation
//!
//! This module implements a hybrid storage layer that uses S3/Parquet as the primary
//! durable storage and DuckDB as a query cache for fast reads.
//!
//! Architecture:
//! - Writes go to S3 (primary) with async cache population
//! - Reads check cache first, fallback to S3 via DuckDB httpfs
//! - Queries can federate across cache and S3 for complete results

use crate::error::Error;
use crate::models::{DeletionReason, Observation, Score, Session, Trace};
use crate::storage::cache_manager::CacheManager;
use crate::storage::duckdb_cache::DuckDBCacheManager;
use crate::storage::hybrid_config::HybridStorageConfig;
use crate::storage::s3_impl::S3Storage;
use crate::storage::traits::Database;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::sync::Arc;
use tokio::sync::RwLock;

/// Hybrid storage combining S3 (primary) + DuckDB (cache)
pub struct HybridStorage {
    /// S3 primary storage
    s3: Arc<S3Storage>,

    /// DuckDB cache manager
    cache: Arc<DuckDBCacheManager>,

    /// Configuration
    config: HybridStorageConfig,

    /// Whether the system is initialized
    initialized: Arc<RwLock<bool>>,
}

impl HybridStorage {
    /// Create a new hybrid storage instance
    pub async fn new(config: HybridStorageConfig) -> Result<Self, Error> {
        // Create S3 storage
        let s3 = S3Storage::new(config.s3.clone()).await?;

        // Create DuckDB cache manager
        let cache = DuckDBCacheManager::new(config.clone())?;

        Ok(Self {
            s3: Arc::new(s3),
            cache: Arc::new(cache),
            config,
            initialized: Arc::new(RwLock::new(false)),
        })
    }

    /// Initialize the storage (must be called before use)
    pub async fn init(&self) -> Result<(), Error> {
        let mut initialized = self.initialized.write().await;
        if *initialized {
            return Ok(());
        }

        // Initialize S3 extension for DuckDB if enabled
        if self.config.enable_s3_extension {
            self.cache.init_s3_extension().await?;
        }

        *initialized = true;
        Ok(())
    }

    /// Get the cache manager for direct cache operations
    pub fn cache_manager(&self) -> &Arc<DuckDBCacheManager> {
        &self.cache
    }

    /// Get the S3 storage for direct S3 operations
    pub fn s3_storage(&self) -> &Arc<S3Storage> {
        &self.s3
    }

    /// Asynchronously populate cache after S3 write
    async fn async_populate_cache_trace(&self, trace: Trace) {
        if self.config.cache_on_write {
            let cache = self.cache.clone();
            tokio::spawn(async move {
                if let Err(e) = cache.cache_trace(&trace).await {
                    tracing::warn!("Failed to populate cache for trace {}: {}", trace.id, e);
                }
            });
        }
    }

    /// Asynchronously populate cache after S3 write
    async fn async_populate_cache_observation(&self, observation: Observation) {
        if self.config.cache_on_write {
            let cache = self.cache.clone();
            tokio::spawn(async move {
                if let Err(e) = cache.cache_observation(&observation).await {
                    tracing::warn!(
                        "Failed to populate cache for observation {}: {}",
                        observation.id,
                        e
                    );
                }
            });
        }
    }

    /// Build a federated query for S3 Parquet files
    #[allow(dead_code)] // Part of planned hybrid storage implementation
    fn build_s3_parquet_query(&self, table: &str, project_id: Option<&str>) -> String {
        let bucket = &self.config.s3.bucket;
        let prefix = &self.config.s3.prefix;

        let path = if let Some(project) = project_id {
            format!(
                "s3://{}/{}warm/{}/project={}/**/*.parquet",
                bucket, prefix, table, project
            )
        } else {
            format!("s3://{}/{}warm/{}/**/*.parquet", bucket, prefix, table)
        };

        format!("read_parquet('{}')", path)
    }
}

#[async_trait]
impl Database for HybridStorage {
    // ============================================================================
    // Store Operations - Write to S3, async populate cache
    // ============================================================================

    async fn store_trace(&self, trace: &Trace) -> Result<(), Error> {
        // Write to S3 (primary storage)
        self.s3.store_trace(trace).await?;

        // Async populate cache
        self.async_populate_cache_trace(trace.clone()).await;

        Ok(())
    }

    async fn store_observation(&self, observation: &Observation) -> Result<(), Error> {
        // Write to S3 (primary storage)
        self.s3.store_observation(observation).await?;

        // Async populate cache
        self.async_populate_cache_observation(observation.clone())
            .await;

        Ok(())
    }

    async fn store_score(&self, score: &Score) -> Result<(), Error> {
        self.s3.store_score(score).await
    }

    async fn store_session(&self, session: &Session) -> Result<(), Error> {
        self.s3.store_session(session).await
    }

    // ============================================================================
    // Read Operations - Check cache first, fallback to S3
    // ============================================================================

    async fn get_traces(&self) -> Result<Vec<Trace>, Error> {
        // Try cache first
        let cached = self
            .cache
            .search_cached_traces(
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(1000),
            )
            .await?;

        if !cached.is_empty() {
            return Ok(cached);
        }

        // Fallback to S3
        self.s3.get_traces().await
    }

    async fn get_trace_by_id(&self, trace_id: &str) -> Result<Option<Trace>, Error> {
        // Check cache first
        if let Some(trace) = self.cache.get_cached_trace(trace_id).await? {
            return Ok(Some(trace));
        }

        // Fallback to S3
        let trace = self.s3.get_trace_by_id(trace_id).await?;

        // Populate cache on read miss (if configured)
        if self.config.cache_on_read {
            if let Some(ref t) = trace {
                self.async_populate_cache_trace(t.clone()).await;
            }
        }

        Ok(trace)
    }

    async fn get_observations_by_trace_id(
        &self,
        trace_id: &str,
    ) -> Result<Vec<Observation>, Error> {
        // Check cache first
        let cached = self
            .cache
            .get_cached_observations_by_trace_id(trace_id)
            .await?;
        if !cached.is_empty() {
            return Ok(cached);
        }

        // Fallback to S3
        self.s3.get_observations_by_trace_id(trace_id).await
    }

    async fn get_observation_by_id(
        &self,
        observation_id: &str,
    ) -> Result<Option<Observation>, Error> {
        // Check cache first
        if let Some(obs) = self.cache.get_cached_observation(observation_id).await? {
            return Ok(Some(obs));
        }

        // Fallback to S3
        let obs = self.s3.get_observation_by_id(observation_id).await?;

        // Populate cache on read miss (if configured)
        if self.config.cache_on_read {
            if let Some(ref o) = obs {
                self.async_populate_cache_observation(o.clone()).await;
            }
        }

        Ok(obs)
    }

    // ============================================================================
    // Update Operations - Update S3 and invalidate cache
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
        // Update in S3
        self.s3
            .update_trace(id, name, user_id, metadata, tags, public)
            .await?;

        // Invalidate cache entry (will be repopulated on next read)
        self.cache.invalidate_trace(id).await?;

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
        // Update in S3
        self.s3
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
            .await?;

        // Invalidate cache entry
        self.cache.invalidate_observation(id).await?;

        Ok(())
    }

    // ============================================================================
    // Search Operations - Federated query across cache + S3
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
        start_time: Option<DateTime<Utc>>,
        end_time: Option<DateTime<Utc>>,
        limit: Option<i64>,
    ) -> Result<Vec<Trace>, Error> {
        // Check if time range is fully cached
        let use_cache_only = if let (Some(start), Some(end)) = (start_time, end_time) {
            self.cache.is_trace_time_range_cached(start, end).await
        } else {
            false
        };

        if use_cache_only {
            // Query cache only
            return self
                .cache
                .search_cached_traces(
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
                .await;
        }

        // Query cache first
        let mut results = self
            .cache
            .search_cached_traces(
                error,
                min_cost,
                max_cost,
                tags.clone(),
                environment.clone(),
                user_id.clone(),
                session_id.clone(),
                start_time,
                end_time,
                limit,
            )
            .await?;

        // If we have enough results from cache, return
        if let Some(lim) = limit {
            if results.len() >= lim as usize {
                return Ok(results);
            }
        }

        // Query S3 for additional results
        let s3_results = self
            .s3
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

        // Merge and deduplicate
        let seen: std::collections::HashSet<String> =
            results.iter().map(|t| t.id.clone()).collect();
        for trace in s3_results {
            if !seen.contains(&trace.id) {
                results.push(trace);
            }
        }

        // Apply limit
        if let Some(lim) = limit {
            results.truncate(lim as usize);
        }

        Ok(results)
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
        start_time: Option<DateTime<Utc>>,
        end_time: Option<DateTime<Utc>>,
        limit: Option<i64>,
    ) -> Result<Vec<Observation>, Error> {
        // Query cache first
        let mut results = self
            .cache
            .search_cached_observations(
                trace_id.clone(),
                error,
                min_cost,
                max_cost,
                min_latency,
                max_latency,
                model.clone(),
                observation_type.clone(),
                environment.clone(),
                start_time,
                end_time,
                limit,
            )
            .await?;

        // If we have enough results from cache, return
        if let Some(lim) = limit {
            if results.len() >= lim as usize {
                return Ok(results);
            }
        }

        // Query S3 for additional results
        let s3_results = self
            .s3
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

        // Merge and deduplicate
        let seen: std::collections::HashSet<String> =
            results.iter().map(|o| o.id.clone()).collect();
        for obs in s3_results {
            if !seen.contains(&obs.id) {
                results.push(obs);
            }
        }

        // Apply limit
        if let Some(lim) = limit {
            results.truncate(lim as usize);
        }

        Ok(results)
    }

    // ============================================================================
    // Lifecycle Operations
    // ============================================================================

    async fn flush(&self) -> Result<(), Error> {
        self.s3.flush().await
    }

    async fn close(&self) -> Result<(), Error> {
        self.s3.close().await
    }

    // ============================================================================
    // Soft Delete Operations - Delegate to S3 (not applicable for cache)
    // ============================================================================

    async fn soft_delete_trace(
        &self,
        trace_id: &str,
        deleted_by: &str,
        reason: DeletionReason,
    ) -> Result<(), Error> {
        // Invalidate from cache
        let _ = self.cache.invalidate_trace(trace_id).await;

        // Delegate to S3
        self.s3
            .soft_delete_trace(trace_id, deleted_by, reason)
            .await
    }

    async fn soft_delete_observation(
        &self,
        observation_id: &str,
        deleted_by: &str,
        reason: DeletionReason,
    ) -> Result<(), Error> {
        // Invalidate from cache
        let _ = self.cache.invalidate_observation(observation_id).await;

        // Delegate to S3
        self.s3
            .soft_delete_observation(observation_id, deleted_by, reason)
            .await
    }

    async fn soft_delete_score(
        &self,
        score_id: &str,
        deleted_by: &str,
        reason: DeletionReason,
    ) -> Result<(), Error> {
        self.s3
            .soft_delete_score(score_id, deleted_by, reason)
            .await
    }

    async fn soft_delete_session(
        &self,
        session_id: &str,
        deleted_by: &str,
        reason: DeletionReason,
    ) -> Result<(), Error> {
        self.s3
            .soft_delete_session(session_id, deleted_by, reason)
            .await
    }

    async fn hard_delete_trace(&self, trace_id: &str) -> Result<(), Error> {
        // Invalidate from cache
        let _ = self.cache.invalidate_trace(trace_id).await;

        // Delegate to S3
        self.s3.hard_delete_trace(trace_id).await
    }

    async fn hard_delete_observation(&self, observation_id: &str) -> Result<(), Error> {
        // Invalidate from cache
        let _ = self.cache.invalidate_observation(observation_id).await;

        // Delegate to S3
        self.s3.hard_delete_observation(observation_id).await
    }

    async fn hard_delete_score(&self, score_id: &str) -> Result<(), Error> {
        self.s3.hard_delete_score(score_id).await
    }

    async fn hard_delete_session(&self, session_id: &str) -> Result<(), Error> {
        self.s3.hard_delete_session(session_id).await
    }

    async fn get_deleted_traces(
        &self,
        deleted_before: DateTime<Utc>,
        limit: Option<i64>,
    ) -> Result<Vec<Trace>, Error> {
        self.s3.get_deleted_traces(deleted_before, limit).await
    }

    async fn get_deleted_observations(
        &self,
        deleted_before: DateTime<Utc>,
        limit: Option<i64>,
    ) -> Result<Vec<Observation>, Error> {
        self.s3
            .get_deleted_observations(deleted_before, limit)
            .await
    }

    async fn restore_trace(&self, trace_id: &str) -> Result<(), Error> {
        self.s3.restore_trace(trace_id).await
    }

    async fn restore_observation(&self, observation_id: &str) -> Result<(), Error> {
        self.s3.restore_observation(observation_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Note: Full integration tests would require S3 mocking
    // These are basic unit tests for the structure

    #[test]
    fn test_config_builder() {
        let config = HybridStorageConfig::builder()
            .bucket("test-bucket")
            .region("us-west-2")
            .cache_path(":memory:")
            .ttl_hours(24)
            .build();

        assert_eq!(config.s3.bucket, "test-bucket");
        assert_eq!(config.cache_path, ":memory:");
    }
}
